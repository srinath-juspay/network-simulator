use crate::error::ConfigError;
use crate::operations::Operation;
use crate::resource::Bytes;
use crate::scaling::HpaConfig;
use crate::topology::Component;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationConfig {
    pub topology: TopologyConfig,
    pub request_flow: RequestFlowConfig,
    pub simulator: SimulatorConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopologyConfig {
    pub components: Vec<Component>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestFlowConfig {
    pub root: Operation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulatorConfig {
    #[serde(default)]
    pub load: LoadConfig,
    #[serde(default)]
    pub pods: PodScalingConfig,
    #[serde(default)]
    pub hpa: HpaConfig,
    #[serde(default)]
    pub output: OutputConfig,
    #[serde(default)]
    pub end_policy: EndPolicy,
    #[serde(default)]
    pub deadline_extension_ms: u64,
    #[serde(default)]
    pub warm_up_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum EndPolicy {
    Drain,
    Immediate,
    Deadline,
}

impl Default for EndPolicy {
    fn default() -> Self {
        EndPolicy::Drain
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadConfig {
    #[serde(default = "default_rps")]
    pub rps: f64,
    #[serde(default = "default_duration")]
    pub duration_secs: u64,
    #[serde(default)]
    pub arrival_process: ArrivalProcess,
    #[serde(default)]
    pub ramp_up_secs: u64,
    #[serde(default)]
    pub ramp_down_secs: u64,
    #[serde(default = "default_request_timeout")]
    pub request_timeout_ms: u64,
    #[serde(default)]
    pub per_operation_timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum ArrivalProcess {
    Poisson,
    Uniform,
}

impl Default for ArrivalProcess {
    fn default() -> Self {
        ArrivalProcess::Poisson
    }
}

fn default_rps() -> f64 {
    100.0
}

fn default_duration() -> u64 {
    60
}

fn default_request_timeout() -> u64 {
    30000
}

impl Default for LoadConfig {
    fn default() -> Self {
        Self {
            rps: default_rps(),
            duration_secs: default_duration(),
            arrival_process: ArrivalProcess::default(),
            ramp_up_secs: 0,
            ramp_down_secs: 0,
            request_timeout_ms: default_request_timeout(),
            per_operation_timeout_ms: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PodScalingConfig {
    #[serde(default = "default_min_pods")]
    pub min_pods: u32,
    #[serde(default = "default_max_pods")]
    pub max_pods: u32,
    #[serde(default = "default_initial_pods")]
    pub initial_pods: u32,
}

fn default_min_pods() -> u32 {
    1
}

fn default_max_pods() -> u32 {
    10
}

fn default_initial_pods() -> u32 {
    2
}

impl Default for PodScalingConfig {
    fn default() -> Self {
        Self {
            min_pods: default_min_pods(),
            max_pods: default_max_pods(),
            initial_pods: default_initial_pods(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputConfig {
    #[serde(default = "default_percentiles")]
    pub percentiles: Vec<f64>,
    #[serde(default = "default_time_series_resolution_secs")]
    pub time_series_resolution_secs: u64,
    #[serde(default = "default_report_format")]
    pub report_format: Vec<ReportFormat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportFormat {
    Json,
    Csv,
    Html,
}

fn default_percentiles() -> Vec<f64> {
    vec![50.0, 90.0, 95.0, 99.0, 99.9]
}

fn default_time_series_resolution_secs() -> u64 {
    10
}

fn default_report_format() -> Vec<ReportFormat> {
    vec![ReportFormat::Json]
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            percentiles: default_percentiles(),
            time_series_resolution_secs: default_time_series_resolution_secs(),
            report_format: default_report_format(),
        }
    }
}

impl SimulationConfig {
    pub fn from_yaml(yaml_str: &str) -> Result<Self, ConfigError> {
        let config: SimulationConfig = serde_yaml::from_str(yaml_str)
            .map_err(|e| ConfigError::YamlParseError(e.to_string()))?;
        
        config.validate()?;
        Ok(config)
    }

    pub fn from_json(json_str: &str) -> Result<Self, ConfigError> {
        let config: SimulationConfig = serde_json::from_str(json_str)
            .map_err(|e| ConfigError::YamlParseError(e.to_string()))?;
        
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        self.validate_topology()?;
        self.validate_request_flow()?;
        self.validate_scaling()?;
        Ok(())
    }

    fn validate_topology(&self) -> Result<(), ConfigError> {
        let component_ids: HashSet<_> = self.topology.components
            .iter()
            .map(|c| c.id.clone())
            .collect();

        for component in &self.topology.components {
            if let crate::topology::ComponentType::LoadBalancer { targets, .. } = &component.component_type {
                for target in targets {
                    if !component_ids.contains(target) {
                        return Err(ConfigError::InvalidReference {
                            reference: target.clone(),
                            context: format!("load balancer '{}' targets", component.id),
                        });
                    }
                }
            }
        }

        Ok(())
    }

    fn validate_request_flow(&self) -> Result<(), ConfigError> {
        let component_ids: HashSet<_> = self.topology.components
            .iter()
            .map(|c| c.id.clone())
            .collect();

        let referenced = self.request_flow.root.referenced_components();
        for ref_id in referenced {
            if !component_ids.contains(&ref_id) {
                return Err(ConfigError::InvalidReference {
                    reference: ref_id,
                    context: "request flow".to_string(),
                });
            }
        }

        Ok(())
    }

    fn validate_scaling(&self) -> Result<(), ConfigError> {
        if self.simulator.pods.min_pods > self.simulator.pods.max_pods {
            return Err(ConfigError::InvalidHpaConfig(
                "min_pods cannot exceed max_pods".to_string()
            ));
        }

        if self.simulator.pods.initial_pods < self.simulator.pods.min_pods || self.simulator.pods.initial_pods > self.simulator.pods.max_pods {
            return Err(ConfigError::InvalidHpaConfig(
                "initial_pods must be between min_pods and max_pods".to_string()
            ));
        }

        if self.simulator.hpa.enabled {
            if self.simulator.hpa.target_cpu_utilization == 0.0 && self.simulator.hpa.target_rps_per_pod == 0.0 {
                return Err(ConfigError::InvalidHpaConfig(
                    "HPA must have positive target_cpu_utilization or target_rps_per_pod".to_string()
                ));
            }
        }

        Ok(())
    }
}

pub fn parse_bytes(s: &str) -> Result<Bytes, ConfigError> {
    let s = s.trim().to_uppercase();
    
    if let Some(num_str) = s.strip_suffix("MIB") {
        let num: f64 = num_str.parse().map_err(|_| {
            ConfigError::InvalidConfiguration(format!("Invalid memory value: {}", s))
        })?;
        return Ok(Bytes::from_mb(num as u64));
    }
    
    if let Some(num_str) = s.strip_suffix("MB") {
        let num: f64 = num_str.parse().map_err(|_| {
            ConfigError::InvalidConfiguration(format!("Invalid memory value: {}", s))
        })?;
        return Ok(Bytes::from_mb(num as u64));
    }
    
    if let Some(num_str) = s.strip_suffix("GIB") {
        let num: f64 = num_str.parse().map_err(|_| {
            ConfigError::InvalidConfiguration(format!("Invalid memory value: {}", s))
        })?;
        return Ok(Bytes::from_gb(num as u64));
    }
    
    if let Some(num_str) = s.strip_suffix("GB") {
        let num: f64 = num_str.parse().map_err(|_| {
            ConfigError::InvalidConfiguration(format!("Invalid memory value: {}", s))
        })?;
        return Ok(Bytes::from_gb(num as u64));
    }
    
    let num: f64 = s.parse().map_err(|_| {
        ConfigError::InvalidConfiguration(format!("Invalid memory value: {}", s))
    })?;
    Ok(Bytes::from_mb(num as u64))
}
