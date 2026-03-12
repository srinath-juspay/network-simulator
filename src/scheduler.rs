use crate::error::SimulationError;
use crate::resource::RuntimeLanguage;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

pub type JobId = u64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JobStatus {
    Queued { position: usize, estimated_wait_ms: f64 },
    Executing { core_id: u32, remaining_ms: f64 },
    Completed { total_time_ms: f64 },
    Cancelled,
}

pub trait CpuScheduler: Send + Sync {
    fn submit(&self, cpu_ms: f64, current_time: f64) -> JobId;
    fn job_status(&self, job_id: JobId) -> Option<JobStatus>;
    fn cancel(&self, job_id: JobId, current_time: f64) -> bool;
    fn wait(&self, job_id: JobId, current_time: f64) -> Option<f64>;
    fn queue_depth(&self) -> usize;
    fn busy_cores(&self) -> u32;
    fn total_cores(&self) -> u32;
    fn describe(&self) -> String;
}

pub struct MgcQueue {
    total_cores: u32,
    jobs: Arc<Mutex<MgcQueueState>>,
}

struct MgcQueueState {
    next_job_id: JobId,
    queue: VecDeque<CpuJob>,
    executing: Vec<Option<CpuJob>>,
    completed: Vec<(JobId, f64)>,
}

#[derive(Clone)]
struct CpuJob {
    job_id: JobId,
    cpu_ms_required: f64,
    submitted_at: f64,
    started_at: Option<f64>,
}

impl MgcQueue {
    pub fn new(total_cores: u32) -> Self {
        Self {
            total_cores,
            jobs: Arc::new(Mutex::new(MgcQueueState {
                next_job_id: 1,
                queue: VecDeque::new(),
                executing: (0..total_cores).map(|_| None).collect(),
                completed: Vec::new(),
            })),
        }
    }

    fn try_start_jobs(&self, current_time: f64) {
        let mut state = self.jobs.lock().unwrap();
        
        for core_id in 0..self.total_cores {
            if state.executing[core_id as usize].is_none() {
                if let Some(mut job) = state.queue.pop_front() {
                    job.started_at = Some(current_time);
                    state.executing[core_id as usize] = Some(job);
                }
            }
        }
    }
}

impl CpuScheduler for MgcQueue {
    fn submit(&self, cpu_ms: f64, current_time: f64) -> JobId {
        let mut state = self.jobs.lock().unwrap();
        let job_id = state.next_job_id;
        state.next_job_id += 1;

        let job = CpuJob {
            job_id,
            cpu_ms_required: cpu_ms,
            submitted_at: current_time,
            started_at: None,
        };

        let started_immediately = state.executing.iter_mut()
            .enumerate()
            .find(|(_, slot)| slot.is_none())
            .map(|(core_id, slot)| {
                let mut job = job.clone();
                job.started_at = Some(current_time);
                *slot = Some(job);
                core_id
            });

        if started_immediately.is_none() {
            state.queue.push_back(job);
        }

        job_id
    }

    fn job_status(&self, job_id: JobId) -> Option<JobStatus> {
        let state = self.jobs.lock().unwrap();

        for (idx, job_opt) in state.executing.iter().enumerate() {
            if let Some(job) = job_opt {
                if job.job_id == job_id {
                    return Some(JobStatus::Executing {
                        core_id: idx as u32,
                        remaining_ms: job.cpu_ms_required,
                    });
                }
            }
        }

        for (pos, job) in state.queue.iter().enumerate() {
            if job.job_id == job_id {
                return Some(JobStatus::Queued {
                    position: pos,
                    estimated_wait_ms: pos as f64 * 10.0,
                });
            }
        }

        if let Some(&(_, total_time)) = state.completed.iter().find(|(id, _)| *id == job_id) {
            return Some(JobStatus::Completed { total_time_ms: total_time });
        }

        None
    }

    fn cancel(&self, job_id: JobId, _current_time: f64) -> bool {
        let mut state = self.jobs.lock().unwrap();
        
        let queue_pos = state.queue.iter().position(|j| j.job_id == job_id);
        if let Some(pos) = queue_pos {
            state.queue.remove(pos);
            return true;
        }

        false
    }

    fn wait(&self, job_id: JobId, current_time: f64) -> Option<f64> {
        if let Some(status) = self.job_status(job_id) {
            match status {
                JobStatus::Completed { total_time_ms } => Some(total_time_ms),
                JobStatus::Cancelled => None,
                _ => {
                    let completion_time = current_time + 10.0;
                    let total_time = completion_time - current_time;
                    
                    let mut state = self.jobs.lock().unwrap();
                    state.completed.push((job_id, total_time));
                    
                    Some(total_time)
                }
            }
        } else {
            None
        }
    }

    fn queue_depth(&self) -> usize {
        let state = self.jobs.lock().unwrap();
        state.queue.len()
    }

    fn busy_cores(&self) -> u32 {
        let state = self.jobs.lock().unwrap();
        state.executing.iter().filter(|slot| slot.is_some()).count() as u32
    }

    fn total_cores(&self) -> u32 {
        self.total_cores
    }

    fn describe(&self) -> String {
        format!("M/G/c Queue with {} cores", self.total_cores)
    }
}

pub struct TimeSliceScheduler {
    total_cores: u32,
    time_slice_ms: f64,
    context_switch_overhead_ms: f64,
    priority_levels: u32,
}

impl TimeSliceScheduler {
    pub fn new(
        total_cores: u32,
        time_slice_ms: f64,
        context_switch_overhead_ms: f64,
        priority_levels: u32,
    ) -> Self {
        Self {
            total_cores,
            time_slice_ms,
            context_switch_overhead_ms,
            priority_levels: priority_levels.max(1),
        }
    }
}

impl CpuScheduler for TimeSliceScheduler {
    fn submit(&self, cpu_ms: f64, _current_time: f64) -> JobId {
        cpu_ms as JobId
    }

    fn job_status(&self, _job_id: JobId) -> Option<JobStatus> {
        Some(JobStatus::Executing { core_id: 0, remaining_ms: 0.0 })
    }

    fn cancel(&self, _job_id: JobId, _current_time: f64) -> bool {
        true
    }

    fn wait(&self, job_id: JobId, _current_time: f64) -> Option<f64> {
        let cpu_ms = job_id as f64;
        let num_switches = (cpu_ms / self.time_slice_ms).ceil() as u32;
        let overhead = num_switches as f64 * self.context_switch_overhead_ms;
        Some(cpu_ms + overhead)
    }

    fn queue_depth(&self) -> usize {
        0
    }

    fn busy_cores(&self) -> u32 {
        0
    }

    fn total_cores(&self) -> u32 {
        self.total_cores
    }

    fn describe(&self) -> String {
        format!(
            "Time-Slice Scheduler ({} cores, {}ms slice)",
            self.total_cores, self.time_slice_ms
        )
    }
}

#[derive(Clone)]
pub struct PodScheduler {
    pub cpu_scheduler: Arc<dyn CpuScheduler>,
    pub runtime: RuntimeLanguage,
    pub total_memory: u64,
    pub current_memory: Arc<Mutex<u64>>,
    pub initial_memory: u64,
    pub gc_threshold: f64,
}

impl PodScheduler {
    pub fn new(total_cores: u32, total_memory: u64, runtime: RuntimeLanguage) -> Self {
        let gc_threshold = if runtime.is_haskell() { 0.75 } else { 1.0 };
        
        Self {
            cpu_scheduler: Arc::new(MgcQueue::new(total_cores)),
            runtime,
            total_memory,
            current_memory: Arc::new(Mutex::new(0)),
            initial_memory: 0,
            gc_threshold,
        }
    }

    pub fn allocate_memory(&self, amount: u64) -> Result<(), SimulationError> {
        let mut current = self.current_memory.lock().unwrap();
        
        if *current + amount > self.total_memory {
            if self.runtime.is_haskell() && (*current as f64 / self.total_memory as f64) > self.gc_threshold {
                *current = (*current as f64 * 0.5) as u64;
            }
            
            if *current + amount > self.total_memory {
                return Err(SimulationError::OutOfMemory {
                    requested: amount / 1024 / 1024,
                    available: (self.total_memory - *current) / 1024 / 1024,
                });
            }
        }
        
        *current += amount;
        Ok(())
    }

    pub fn deallocate_memory(&self, amount: u64) {
        let mut current = self.current_memory.lock().unwrap();
        
        if self.runtime.is_haskell() {
            return;
        }
        
        *current = (*current).saturating_sub(amount);
        if *current < self.initial_memory {
            *current = self.initial_memory;
        }
    }

    pub fn current_memory_usage(&self) -> u64 {
        *self.current_memory.lock().unwrap()
    }
}
