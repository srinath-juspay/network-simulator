use crate::config::{SimulationConfig, ArrivalProcess, EndPolicy};
use crate::distribution::Distribution;
use crate::metrics::{MetricsCollector, SimulationMetrics};
use crate::operations::{Operation, ExecutionResult, LoopCount};
use crate::scaling::ScalingEngine;
use crate::scheduler::PodScheduler;
use crate::topology::Topology;
use rand::{Rng, SeedableRng};
use rand::rngs::StdRng;
use rand_distr::Distribution as RandDistribution;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum EventPriority {
    Critical = 0,
    Normal = 1,
    Background = 2,
}

pub struct ScheduledEvent {
    pub timestamp: f64,
    pub sequence: u64,
    pub priority: EventPriority,
    pub event: Event,
}

impl PartialEq for ScheduledEvent {
    fn eq(&self, other: &Self) -> bool {
        self.timestamp == other.timestamp 
            && self.priority == other.priority 
            && self.sequence == other.sequence
    }
}

impl Eq for ScheduledEvent {}

impl PartialOrd for ScheduledEvent {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ScheduledEvent {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.timestamp.total_cmp(&other.timestamp)
            .then_with(|| self.priority.cmp(&other.priority))
            .then_with(|| self.sequence.cmp(&other.sequence))
            .reverse()
    }
}

pub enum Event {
    RequestArrival { request_id: u64 },
    RequestTimeout { request_id: u64 },
    HpaEvaluation { timestamp: f64 },
    SimulationEnd,
    HardDeadlineReached,
}

pub struct SimulationEngine {
    config: SimulationConfig,
    event_queue: BinaryHeap<Reverse<ScheduledEvent>>,
    current_time: f64,
    global_sequence: u64,
    topology: Topology,
    metrics: MetricsCollector,
    scaling_engine: ScalingEngine,
    rng: StdRng,
    next_request_id: u64,
    request_count: u64,
    is_running: bool,
    pod_schedulers: Vec<Arc<PodScheduler>>,
}

impl SimulationEngine {
    pub fn new(config: SimulationConfig, seed: Option<u64>) -> Self {
        let seed = seed.unwrap_or_else(|| rand::random());
        let rng = StdRng::seed_from_u64(seed);
        
        let topology = Topology::new();
        
        let metrics = MetricsCollector::new(
            config.simulator.output.time_series_resolution_secs,
            config.simulator.warm_up_secs,
        );
        
        let scaling_engine = ScalingEngine::new(
            config.simulator.pods.min_pods,
            config.simulator.pods.max_pods,
            config.simulator.pods.initial_pods,
            config.simulator.hpa.clone(),
        );
        
        let mut pod_schedulers = Vec::new();
        for _ in 0..config.simulator.pods.initial_pods {
            let scheduler = Arc::new(PodScheduler::new(
                2,
                1024 * 1024 * 1024,
                crate::resource::RuntimeLanguage::Rust,
            ));
            pod_schedulers.push(scheduler);
        }

        Self {
            config,
            event_queue: BinaryHeap::new(),
            current_time: 0.0,
            global_sequence: 0,
            topology,
            metrics,
            scaling_engine,
            rng,
            next_request_id: 1,
            request_count: 0,
            is_running: false,
            pod_schedulers,
        }
    }

    pub fn initialize_topology(&mut self) {
        for component in &self.config.topology.components {
            self.topology.add_component(component.clone());
        }
    }

    pub fn schedule_event(&mut self, timestamp: f64, priority: EventPriority, event: Event) {
        if !timestamp.is_finite() || timestamp < 0.0 {
            return;
        }
        
        self.global_sequence += 1;
        self.event_queue.push(Reverse(ScheduledEvent {
            timestamp,
            sequence: self.global_sequence,
            priority,
            event,
        }));
    }

    pub fn run(&mut self) -> SimulationMetrics {
        self.is_running = true;
        self.initialize_topology();
        
        let start_time = std::time::Instant::now();
        
        self.schedule_initial_requests();
        self.schedule_hpa_evaluations();
        self.schedule_simulation_end();

        while let Some(Reverse(event)) = self.event_queue.pop() {
            self.current_time = event.timestamp;
            
            match event.event {
                Event::SimulationEnd => {
                    match self.config.simulator.end_policy {
                        EndPolicy::Drain => {
                            continue;
                        }
                        EndPolicy::Immediate => break,
                        EndPolicy::Deadline => {
                            let deadline = self.current_time + self.config.simulator.deadline_extension_ms as f64 / 1000.0;
                            self.schedule_event(deadline, EventPriority::Critical, Event::HardDeadlineReached);
                        }
                    }
                }
                Event::HardDeadlineReached => break,
                _ => {
                    self.handle_event(event.event);
                }
            }
            
            if self.request_count >= self.config.simulator.load.duration_secs * self.config.simulator.load.rps as u64 {
                if self.event_queue.is_empty() {
                    break;
                }
            }
        }

        self.is_running = false;
        self.metrics.finalize(start_time.elapsed())
    }

    fn schedule_initial_requests(&mut self) {
        let rps = self.config.simulator.load.rps;
        let duration = self.config.simulator.load.duration_secs;
        
        let mut t = 0.0;
        while t < duration as f64 && self.request_count < (duration as f64 * rps) as u64 {
            let interarrival = match self.config.simulator.load.arrival_process {
                ArrivalProcess::Poisson => {
                    let exp_dist = rand_distr::Exp::new(rps).unwrap();
                    exp_dist.sample(&mut self.rng)
                }
                ArrivalProcess::Uniform => 1.0 / rps,
            };
            
            t += interarrival;
            
            self.schedule_event(
                t,
                EventPriority::Normal,
                Event::RequestArrival { request_id: self.next_request_id }
            );
            
            self.next_request_id += 1;
            self.request_count += 1;
        }
    }

    fn schedule_hpa_evaluations(&mut self) {
        if !self.config.simulator.hpa.enabled {
            return;
        }
        
        let interval = self.config.simulator.hpa.evaluation_interval_secs as f64;
        let duration = self.config.simulator.load.duration_secs as f64;
        
        let mut t = interval;
        while t < duration {
            self.schedule_event(t, EventPriority::Background, Event::HpaEvaluation { timestamp: t });
            t += interval;
        }
    }

    fn schedule_simulation_end(&mut self) {
        let end_time = self.config.simulator.load.duration_secs as f64;
        self.schedule_event(end_time, EventPriority::Critical, Event::SimulationEnd);
    }

    fn handle_event(&mut self, event: Event) {
        match event {
            Event::RequestArrival { request_id } => {
                self.process_request(request_id);
            }
            Event::RequestTimeout { request_id } => {
                self.metrics.record_request(
                    self.config.simulator.load.request_timeout_ms as f64,
                    false,
                    Some("REQUEST_TIMEOUT"),
                    self.current_time
                );
            }
            Event::HpaEvaluation { timestamp } => {
                self.evaluate_scaling(timestamp);
            }
            _ => {}
        }
    }

    fn process_request(&mut self, request_id: u64) {
        let deadline = self.current_time + self.config.simulator.load.request_timeout_ms as f64 / 1000.0;
        let timeout_ms = self.config.simulator.load.request_timeout_ms as f64;
        
        let result = self.execute_operation(&self.config.request_flow.root.clone(), deadline);
        
        self.metrics.record_request(
            result.latency_ms,
            result.success,
            result.error.as_deref(),
            self.current_time
        );
        
        self.metrics.maybe_record_time_series(self.current_time);
    }

    fn execute_operation(&mut self, operation: &Operation, deadline: f64) -> ExecutionResult {
        match operation {
            Operation::Call { 
                component, 
                cpu_ms, 
                memory_allocated, 
                memory_deallocated,
                latency_distribution 
            } => {
                self.execute_call(
                    component,
                    *cpu_ms,
                    memory_allocated.as_ref().map(|s| self.parse_bytes(s).unwrap_or(0)),
                    memory_deallocated.as_ref().map(|s| self.parse_bytes(s).unwrap_or(0)),
                    *latency_distribution,
                    deadline
                )
            }
            Operation::Parallel { branches } => {
                self.execute_parallel(branches, deadline)
            }
            Operation::Sequential { steps } => {
                self.execute_sequential(steps, deadline)
            }
            Operation::Conditional { branches } => {
                self.execute_conditional(branches, deadline)
            }
            Operation::Loop { count, step } => {
                self.execute_loop(count, step, deadline)
            }
            Operation::Noop => ExecutionResult::success(0.0),
        }
    }

    fn execute_call(
        &mut self,
        component_id: &str,
        cpu_ms: Distribution,
        memory_allocated: Option<u64>,
        memory_deallocated: Option<u64>,
        io_latency: Option<Distribution>,
        deadline: f64,
    ) -> ExecutionResult {
        if self.current_time > deadline {
            return ExecutionResult::failure("REQUEST_TIMEOUT".to_string());
        }

        let service_time_ms = cpu_ms.sample(&mut self.rng);
        
        let total_latency_ms = if let Some(io_lat) = io_latency {
            let io_time = io_lat.sample(&mut self.rng);
            service_time_ms + io_time
        } else {
            let arrival_rate = self.config.simulator.load.rps / self.config.simulator.pods.initial_pods as f64;
            let mean_service = cpu_ms.mean();
            let service_rate = 1000.0 / mean_service;
            
            if service_rate > arrival_rate && mean_service > 0.0 {
                let rho = arrival_rate / service_rate;
                let mean_wait_ms = (rho / (1.0 - rho)) * mean_service;
                let exp_dist = rand_distr::Exp::new(1.0 / mean_wait_ms.max(0.1)).unwrap();
                let wait_time = exp_dist.sample(&mut self.rng);
                service_time_ms + wait_time
            } else {
                service_time_ms
            }
        };

        self.metrics.record_component_latency(component_id, total_latency_ms);

        ExecutionResult {
            latency_ms: total_latency_ms,
            cpu_time_ms: service_time_ms,
            memory_allocated: memory_allocated.unwrap_or(0),
            memory_deallocated: memory_deallocated.unwrap_or(0),
            success: true,
            error: None,
        }
    }

    fn execute_parallel(&mut self, branches: &[Operation], deadline: f64) -> ExecutionResult {
        let mut max_latency: f64 = 0.0;
        let mut total_cpu = 0.0;
        
        for branch in branches {
            let result = self.execute_operation(branch, deadline);
            if !result.success {
                return result;
            }
            max_latency = max_latency.max(result.latency_ms);
            total_cpu += result.cpu_time_ms;
        }
        
        ExecutionResult {
            latency_ms: max_latency,
            cpu_time_ms: total_cpu,
            memory_allocated: 0,
            memory_deallocated: 0,
            success: true,
            error: None,
        }
    }

    fn execute_sequential(&mut self, steps: &[Operation], deadline: f64) -> ExecutionResult {
        let mut total_latency = 0.0;
        let mut total_cpu = 0.0;
        
        for step in steps {
            if self.current_time + total_latency / 1000.0 > deadline {
                return ExecutionResult::failure("REQUEST_TIMEOUT".to_string());
            }
            
            let result = self.execute_operation(step, deadline);
            if !result.success {
                return result;
            }
            total_latency += result.latency_ms;
            total_cpu += result.cpu_time_ms;
        }
        
        ExecutionResult {
            latency_ms: total_latency,
            cpu_time_ms: total_cpu,
            memory_allocated: 0,
            memory_deallocated: 0,
            success: true,
            error: None,
        }
    }

    fn execute_conditional(&mut self, branches: &[crate::operations::WeightedBranch], deadline: f64) -> ExecutionResult {
        let total_weight: f64 = branches.iter().map(|b| b.weight).sum();
        let choice = self.rng.gen::<f64>() * total_weight;
        
        let mut cumulative = 0.0;
        for branch in branches {
            cumulative += branch.weight;
            if choice <= cumulative {
                return self.execute_operation(&branch.step, deadline);
            }
        }
        
        if let Some(last) = branches.last() {
            self.execute_operation(&last.step, deadline)
        } else {
            ExecutionResult::success(0.0)
        }
    }

    fn execute_loop(&mut self, count: &LoopCount, body: &Operation, deadline: f64) -> ExecutionResult {
        let iterations = match count {
            LoopCount::Fixed { count } => *count,
            LoopCount::Distributed { count } => count.sample(&mut self.rng) as u32,
        };
        
        let iterations = iterations.min(1000);
        
        let mut total_latency = 0.0;
        let mut total_cpu = 0.0;
        
        for _ in 0..iterations {
            if self.current_time + total_latency / 1000.0 > deadline {
                return ExecutionResult::failure("REQUEST_TIMEOUT".to_string());
            }
            
            let result = self.execute_operation(body, deadline);
            if !result.success {
                return result;
            }
            total_latency += result.latency_ms;
            total_cpu += result.cpu_time_ms;
        }
        
        ExecutionResult {
            latency_ms: total_latency,
            cpu_time_ms: total_cpu,
            memory_allocated: 0,
            memory_deallocated: 0,
            success: true,
            error: None,
        }
    }

    fn evaluate_scaling(&mut self, timestamp: f64) {
        let current_rps = if self.current_time > 0.0 {
            *self.metrics.total_requests.lock().unwrap() as f64 / self.current_time
        } else {
            0.0
        };
        
        if let Some(action) = self.scaling_engine.evaluate_scaling(current_rps, timestamp) {
            self.scaling_engine.apply_scaling(action, timestamp);
            let current_pods = self.scaling_engine.get_current_pods();
            self.metrics.update_pod_count(current_pods, timestamp);
            
            while self.pod_schedulers.len() < current_pods as usize {
                let scheduler = Arc::new(PodScheduler::new(
                    2,
                    1024 * 1024 * 1024,
                    crate::resource::RuntimeLanguage::Rust,
                ));
                self.pod_schedulers.push(scheduler);
            }
        }
    }

    fn parse_bytes(&self, s: &str) -> Option<u64> {
        let s = s.trim().to_uppercase();
        
        if let Some(num_str) = s.strip_suffix("MB") {
            num_str.parse::<f64>().ok().map(|n| (n * 1024.0 * 1024.0) as u64)
        } else if let Some(num_str) = s.strip_suffix("GB") {
            num_str.parse::<f64>().ok().map(|n| (n * 1024.0 * 1024.0 * 1024.0) as u64)
        } else {
            s.parse::<f64>().ok().map(|n| (n * 1024.0 * 1024.0) as u64)
        }
    }
}
