use hdrhistogram::Histogram;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationMetrics {
    pub total_requests: u64,
    pub successful_requests: u64,
    pub failed_requests: u64,
    pub error_breakdown: HashMap<String, u64>,
    
    pub latency_percentiles: LatencyPercentiles,
    pub mean_latency_ms: f64,
    pub max_latency_ms: f64,
    pub min_latency_ms: f64,
    
    pub min_pods_observed: u32,
    pub max_pods_observed: u32,
    pub mean_pods: f64,
    pub scale_up_events: u32,
    pub scale_down_events: u32,
    
    pub component_metrics: HashMap<String, ComponentMetrics>,
    pub time_series: Option<Vec<TimeSeriesPoint>>,
    
    pub wall_clock_duration_secs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyPercentiles {
    pub p50: f64,
    pub p90: f64,
    pub p95: f64,
    pub p99: f64,
    pub p999: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentMetrics {
    pub total_calls: u64,
    pub mean_latency_ms: f64,
    pub p99_latency_ms: f64,
    pub error_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeSeriesPoint {
    pub timestamp_secs: u64,
    pub rps: f64,
    pub active_pods: u32,
    pub p50_latency: f64,
    pub p90_latency: f64,
    pub p99_latency: f64,
    pub cpu_utilization_percent: f64,
    pub memory_utilization_percent: f64,
}

pub struct MetricsCollector {
    histogram: Arc<Mutex<Histogram<u64>>>,
    pub total_requests: Arc<Mutex<u64>>,
    successful_requests: Arc<Mutex<u64>>,
    failed_requests: Arc<Mutex<u64>>,
    error_breakdown: Arc<Mutex<HashMap<String, u64>>>,
    component_metrics: Arc<Mutex<HashMap<String, ComponentMetricsCollector>>>,
    time_series: Arc<Mutex<Vec<TimeSeriesPoint>>>,
    last_time_series_update: Arc<Mutex<f64>>,
    time_series_resolution_secs: u64,
    
    pods_history: Arc<Mutex<Vec<(f64, u32)>>>,
    current_pods: Arc<Mutex<u32>>,
    is_warming_up: Arc<Mutex<bool>>,
    warm_up_end_time: Arc<Mutex<f64>>,
}

struct ComponentMetricsCollector {
    latencies: Vec<f64>,
    error_count: u64,
}

impl MetricsCollector {
    pub fn new(time_series_resolution_secs: u64, warm_up_secs: u64) -> Self {
        let histogram = Histogram::new_with_bounds(1, 60_000, 3)
            .expect("Failed to create histogram");

        Self {
            histogram: Arc::new(Mutex::new(histogram)),
            total_requests: Arc::new(Mutex::new(0)),
            successful_requests: Arc::new(Mutex::new(0)),
            failed_requests: Arc::new(Mutex::new(0)),
            error_breakdown: Arc::new(Mutex::new(HashMap::new())),
            component_metrics: Arc::new(Mutex::new(HashMap::new())),
            time_series: Arc::new(Mutex::new(Vec::new())),
            last_time_series_update: Arc::new(Mutex::new(0.0)),
            time_series_resolution_secs,
            pods_history: Arc::new(Mutex::new(Vec::new())),
            current_pods: Arc::new(Mutex::new(0)),
            is_warming_up: Arc::new(Mutex::new(warm_up_secs > 0)),
            warm_up_end_time: Arc::new(Mutex::new(warm_up_secs as f64)),
        }
    }

    pub fn record_request(&self, latency_ms: f64, success: bool, error: Option<&str>, current_time: f64) {
        let is_warming_up = {
            let warmup = self.is_warming_up.lock().unwrap();
            let end_time = self.warm_up_end_time.lock().unwrap();
            *warmup && current_time < *end_time
        };

        if is_warming_up {
            return;
        }

        *self.total_requests.lock().unwrap() += 1;

        if success {
            *self.successful_requests.lock().unwrap() += 1;
            
            let latency_micros = (latency_ms * 1000.0) as u64;
            self.histogram.lock().unwrap().record(latency_micros).ok();
        } else {
            *self.failed_requests.lock().unwrap() += 1;
            
            if let Some(err) = error {
                let mut errors = self.error_breakdown.lock().unwrap();
                *errors.entry(err.to_string()).or_insert(0) += 1;
            }
        }
    }

    pub fn record_component_latency(&self, component_id: &str, latency_ms: f64) {
        let mut metrics = self.component_metrics.lock().unwrap();
        let collector = metrics.entry(component_id.to_string()).or_insert(ComponentMetricsCollector {
            latencies: Vec::new(),
            error_count: 0,
        });
        collector.latencies.push(latency_ms);
    }

    pub fn record_component_error(&self, component_id: &str) {
        let mut metrics = self.component_metrics.lock().unwrap();
        let collector = metrics.entry(component_id.to_string()).or_insert(ComponentMetricsCollector {
            latencies: Vec::new(),
            error_count: 0,
        });
        collector.error_count += 1;
    }

    pub fn update_pod_count(&self, pod_count: u32, current_time: f64) {
        *self.current_pods.lock().unwrap() = pod_count;
        self.pods_history.lock().unwrap().push((current_time, pod_count));
    }

    pub fn maybe_record_time_series(&self, current_time: f64) {
        let mut last_update = self.last_time_series_update.lock().unwrap();
        
        if current_time - *last_update >= self.time_series_resolution_secs as f64 {
            let histogram = self.histogram.lock().unwrap();
            
            let point = TimeSeriesPoint {
                timestamp_secs: current_time as u64,
                rps: *self.total_requests.lock().unwrap() as f64 / current_time.max(1.0),
                active_pods: *self.current_pods.lock().unwrap(),
                p50_latency: histogram.value_at_percentile(50.0) as f64 / 1000.0,
                p90_latency: histogram.value_at_percentile(90.0) as f64 / 1000.0,
                p99_latency: histogram.value_at_percentile(99.0) as f64 / 1000.0,
                cpu_utilization_percent: 0.0,
                memory_utilization_percent: 0.0,
            };
            
            self.time_series.lock().unwrap().push(point);
            *last_update = current_time;
        }
    }

    pub fn finalize(&self, wall_clock_duration: std::time::Duration) -> SimulationMetrics {
        let histogram = self.histogram.lock().unwrap();
        
        let pods_history = self.pods_history.lock().unwrap();
        let (min_pods, max_pods, mean_pods) = if pods_history.is_empty() {
            (0, 0, 0.0)
        } else {
            let min = pods_history.iter().map(|(_, p)| *p).min().unwrap_or(0);
            let max = pods_history.iter().map(|(_, p)| *p).max().unwrap_or(0);
            let mean = pods_history.iter().map(|(_, p)| *p as f64).sum::<f64>() / pods_history.len() as f64;
            (min, max, mean)
        };

        let component_metrics_final: HashMap<String, ComponentMetrics> = self.component_metrics
            .lock()
            .unwrap()
            .iter()
            .map(|(id, collector)| {
                let mean_latency = if collector.latencies.is_empty() {
                    0.0
                } else {
                    collector.latencies.iter().sum::<f64>() / collector.latencies.len() as f64
                };
                
                let mut sorted = collector.latencies.clone();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let p99_idx = ((sorted.len() as f64) * 0.99) as usize;
                let p99 = sorted.get(p99_idx).copied().unwrap_or(0.0);
                
                (id.clone(), ComponentMetrics {
                    total_calls: collector.latencies.len() as u64,
                    mean_latency_ms: mean_latency,
                    p99_latency_ms: p99,
                    error_count: collector.error_count,
                })
            })
            .collect();

        SimulationMetrics {
            total_requests: *self.total_requests.lock().unwrap(),
            successful_requests: *self.successful_requests.lock().unwrap(),
            failed_requests: *self.failed_requests.lock().unwrap(),
            error_breakdown: self.error_breakdown.lock().unwrap().clone(),
            
            latency_percentiles: LatencyPercentiles {
                p50: histogram.value_at_percentile(50.0) as f64 / 1000.0,
                p90: histogram.value_at_percentile(90.0) as f64 / 1000.0,
                p95: histogram.value_at_percentile(95.0) as f64 / 1000.0,
                p99: histogram.value_at_percentile(99.0) as f64 / 1000.0,
                p999: histogram.value_at_percentile(99.9) as f64 / 1000.0,
            },
            mean_latency_ms: histogram.mean() / 1000.0,
            max_latency_ms: histogram.max() as f64 / 1000.0,
            min_latency_ms: histogram.min() as f64 / 1000.0,
            
            min_pods_observed: min_pods,
            max_pods_observed: max_pods,
            mean_pods,
            scale_up_events: 0,
            scale_down_events: 0,
            
            component_metrics: component_metrics_final,
            time_series: Some(self.time_series.lock().unwrap().clone()),
            
            wall_clock_duration_secs: wall_clock_duration.as_secs_f64(),
        }
    }
}
