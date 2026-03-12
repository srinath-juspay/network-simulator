use crate::distribution::Distribution;
use crate::error::{ConfigError, ConfigResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum RuntimeLanguage {
    Rust,
    Haskell,
}

impl Default for RuntimeLanguage {
    fn default() -> Self {
        RuntimeLanguage::Rust
    }
}

impl RuntimeLanguage {
    pub fn is_haskell(&self) -> bool {
        matches!(self, RuntimeLanguage::Haskell)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bytes(pub u64);

impl Bytes {
    pub fn from_mb(mb: u64) -> Self {
        Bytes(mb * 1024 * 1024)
    }

    pub fn from_gb(gb: u64) -> Self {
        Bytes(gb * 1024 * 1024 * 1024)
    }

    pub fn as_mb(&self) -> f64 {
        self.0 as f64 / (1024.0 * 1024.0)
    }

    pub fn as_gb(&self) -> f64 {
        self.0 as f64 / (1024.0 * 1024.0 * 1024.0)
    }
}

impl std::ops::Add for Bytes {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Bytes(self.0 + rhs.0)
    }
}

impl std::ops::Sub for Bytes {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        Bytes(self.0.saturating_sub(rhs.0))
    }
}

impl std::ops::AddAssign for Bytes {
    fn add_assign(&mut self, rhs: Self) {
        self.0 += rhs.0;
    }
}

impl std::ops::SubAssign for Bytes {
    fn sub_assign(&mut self, rhs: Self) {
        self.0 = self.0.saturating_sub(rhs.0);
    }
}

impl std::cmp::PartialOrd for Bytes {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        self.0.partial_cmp(&other.0)
    }
}

impl std::cmp::Ord for Bytes {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GcConfig {
    #[serde(default = "default_gc_threshold")]
    pub threshold_percent: u8,
    #[serde(default = "default_gc_latency")]
    pub latency_ms: Distribution,
}

fn default_gc_threshold() -> u8 {
    75
}

fn default_gc_latency() -> Distribution {
    Distribution::Uniform { min: 5.0, max: 15.0 }
}

impl Default for GcConfig {
    fn default() -> Self {
        Self {
            threshold_percent: default_gc_threshold(),
            latency_ms: default_gc_latency(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PodResources {
    pub total_cpu_cores: f64,
    #[serde(with = "bytes_serde")]
    pub total_memory: Bytes,
    pub runtime_language: RuntimeLanguage,
    #[serde(with = "bytes_serde")]
    pub initial_memory_usage: Bytes,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gc_config: Option<GcConfig>,
}

mod bytes_serde {
    use super::{Bytes, parse_bytes};
    use serde::{self, Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(bytes: &Bytes, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let s = format!("{}MB", bytes.as_mb() as u64);
        serializer.serialize_str(&s)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Bytes, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        parse_bytes(&s).map_err(serde::de::Error::custom)
    }
}

pub fn parse_bytes(s: &str) -> ConfigResult<Bytes> {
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
    
    if let Some(num_str) = s.strip_suffix("KB") {
        let num: f64 = num_str.parse().map_err(|_| {
            ConfigError::InvalidConfiguration(format!("Invalid memory value: {}", s))
        })?;
        return Ok(Bytes((num * 1024.0) as u64));
    }
    
    let num: f64 = s.parse().map_err(|_| {
        ConfigError::InvalidConfiguration(format!("Invalid memory value: {}", s))
    })?;
    Ok(Bytes::from_mb(num as u64))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeResources {
    pub total_cpu_cores: f64,
    #[serde(with = "bytes_serde")]
    pub total_memory: Bytes,
    pub max_pods: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IoResources {
    pub connection_pool_size: u32,
    #[serde(default)]
    pub max_queue_depth: u32,
    #[serde(default = "default_queue_timeout")]
    pub queue_timeout_ms: u64,
}

fn default_queue_timeout() -> u64 {
    5000
}

impl Default for IoResources {
    fn default() -> Self {
        Self {
            connection_pool_size: 10,
            max_queue_depth: 0,
            queue_timeout_ms: default_queue_timeout(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemorySpec {
    #[serde(with = "bytes_serde")]
    pub memory_allocated: Bytes,
    #[serde(with = "bytes_serde")]
    pub memory_deallocated: Bytes,
}

impl MemorySpec {
    pub fn validate(&self) -> ConfigResult<()> {
        if self.memory_deallocated.0 > self.memory_allocated.0 {
            return Err(ConfigError::MemoryValidationError(
                format!(
                    "Cannot deallocate more memory than allocated: {} > {}",
                    self.memory_deallocated.as_mb(),
                    self.memory_allocated.as_mb()
                )
            ));
        }
        Ok(())
    }

    pub fn net_change(&self) -> Bytes {
        Bytes(self.memory_allocated.0.saturating_sub(self.memory_deallocated.0))
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CpuSpec {
    #[serde(flatten)]
    pub cpu_ms: Distribution,
}

impl Default for CpuSpec {
    fn default() -> Self {
        Self {
            cpu_ms: Distribution::Fixed { value: 0.0 },
        }
    }
}
