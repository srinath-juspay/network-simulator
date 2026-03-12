use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HpaConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_target_cpu")]
    pub target_cpu_utilization: f64,
    #[serde(default)]
    pub target_rps_per_pod: f64,
    #[serde(default = "default_scale_up_cooldown")]
    pub scale_up_cooldown_secs: u64,
    #[serde(default = "default_scale_down_cooldown")]
    pub scale_down_cooldown_secs: u64,
    #[serde(default)]
    pub scale_up_step: Option<u32>,
    #[serde(default)]
    pub scale_down_step: Option<u32>,
    #[serde(default = "default_evaluation_interval")]
    pub evaluation_interval_secs: u64,
    #[serde(default = "default_metric_window")]
    pub metric_window_secs: u64,
}

fn default_target_cpu() -> f64 {
    70.0
}

fn default_scale_up_cooldown() -> u64 {
    15
}

fn default_scale_down_cooldown() -> u64 {
    300
}

fn default_evaluation_interval() -> u64 {
    15
}

fn default_metric_window() -> u64 {
    60
}

impl Default for HpaConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            target_cpu_utilization: default_target_cpu(),
            target_rps_per_pod: 0.0,
            scale_up_cooldown_secs: default_scale_up_cooldown(),
            scale_down_cooldown_secs: default_scale_down_cooldown(),
            scale_up_step: None,
            scale_down_step: None,
            evaluation_interval_secs: default_evaluation_interval(),
            metric_window_secs: default_metric_window(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScalingEngine {
    pub current_pods: Arc<Mutex<u32>>,
    pub min_pods: u32,
    pub max_pods: u32,
    pub hpa_config: HpaConfig,
    pub last_scale_up: Arc<Mutex<f64>>,
    pub last_scale_down: Arc<Mutex<f64>>,
    pub scale_up_events: Arc<Mutex<u32>>,
    pub scale_down_events: Arc<Mutex<u32>>,
}

impl ScalingEngine {
    pub fn new(min_pods: u32, max_pods: u32, initial_pods: u32, hpa_config: HpaConfig) -> Self {
        Self {
            current_pods: Arc::new(Mutex::new(initial_pods)),
            min_pods,
            max_pods,
            hpa_config,
            last_scale_up: Arc::new(Mutex::new(-1000.0)),
            last_scale_down: Arc::new(Mutex::new(-1000.0)),
            scale_up_events: Arc::new(Mutex::new(0)),
            scale_down_events: Arc::new(Mutex::new(0)),
        }
    }

    pub fn get_current_pods(&self) -> u32 {
        *self.current_pods.lock().unwrap()
    }

    pub fn evaluate_scaling(&self, current_rps: f64, current_time: f64) -> Option<ScalingAction> {
        if !self.hpa_config.enabled {
            return None;
        }

        let current_pods = self.get_current_pods();
        let target_metric = if self.hpa_config.target_rps_per_pod > 0.0 {
            self.hpa_config.target_rps_per_pod
        } else {
            self.hpa_config.target_cpu_utilization
        };

        if target_metric <= 0.0 {
            return None;
        }

        let current_metric = if self.hpa_config.target_rps_per_pod > 0.0 {
            current_rps / current_pods as f64
        } else {
            50.0
        };

        let ratio = current_metric / target_metric;
        let raw_desired = (current_pods as f64 * ratio).ceil() as u32;

        let tolerance = 0.1;
        let ratio_diff = (raw_desired as f64 / current_pods as f64 - 1.0).abs();
        
        if ratio_diff < tolerance {
            return None;
        }

        let mut desired = raw_desired.clamp(self.min_pods, self.max_pods);

        let last_scale_up = *self.last_scale_up.lock().unwrap();
        let last_scale_down = *self.last_scale_down.lock().unwrap();

        if desired > current_pods {
            let cooldown_elapsed = current_time - last_scale_up;
            if cooldown_elapsed < self.hpa_config.scale_up_cooldown_secs as f64 {
                return None;
            }

            if let Some(step) = self.hpa_config.scale_up_step {
                desired = (current_pods + step).min(desired).min(self.max_pods);
            }

            return Some(ScalingAction::ScaleUp { 
                from: current_pods, 
                to: desired 
            });
        } else if desired < current_pods {
            let cooldown_elapsed = current_time - last_scale_down;
            if cooldown_elapsed < self.hpa_config.scale_down_cooldown_secs as f64 {
                return None;
            }

            if let Some(step) = self.hpa_config.scale_down_step {
                desired = current_pods.saturating_sub(step).max(desired).max(self.min_pods);
            }

            return Some(ScalingAction::ScaleDown { 
                from: current_pods, 
                to: desired 
            });
        }

        None
    }

    pub fn apply_scaling(&self, action: ScalingAction, current_time: f64) {
        match action {
            ScalingAction::ScaleUp { to, .. } => {
                *self.current_pods.lock().unwrap() = to;
                *self.last_scale_up.lock().unwrap() = current_time;
                *self.scale_up_events.lock().unwrap() += 1;
            }
            ScalingAction::ScaleDown { to, .. } => {
                *self.current_pods.lock().unwrap() = to;
                *self.last_scale_down.lock().unwrap() = current_time;
                *self.scale_down_events.lock().unwrap() += 1;
            }
        }
    }

    pub fn get_scale_events(&self) -> (u32, u32) {
        (
            *self.scale_up_events.lock().unwrap(),
            *self.scale_down_events.lock().unwrap()
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ScalingAction {
    ScaleUp { from: u32, to: u32 },
    ScaleDown { from: u32, to: u32 },
}
