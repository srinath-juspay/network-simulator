use thiserror::Error;

#[derive(Error, Debug, Clone, PartialEq)]
pub enum SimulationError {
    #[error("Out of memory: requested {requested} MB, available {available} MB")]
    OutOfMemory { requested: u64, available: u64 },
    
    #[error("Queue full: component {component_id} has no available connections")]
    QueueFull { component_id: String },
    
    #[error("Connection timeout waiting for {component_id}")]
    ConnectionTimeout { component_id: String },
    
    #[error("Request timeout after {elapsed_ms} ms")]
    RequestTimeout { elapsed_ms: f64 },
    
    #[error("Node resource exhausted: {node_id}")]
    NodeResourceExhausted { node_id: String },
    
    #[error("Invalid configuration: {0}")]
    InvalidConfiguration(String),
    
    #[error("Component not found: {0}")]
    ComponentNotFound(String),
    
    #[error("Request cancelled")]
    RequestCancelled,
    
    #[error("Maximum loop iterations exceeded")]
    MaxLoopIterationsExceeded,
}

#[derive(Error, Debug, Clone, PartialEq)]
pub enum ConfigError {
    #[error("Failed to parse YAML: {0}")]
    YamlParseError(String),
    
    #[error("Invalid distribution parameters: {distribution} - {message}")]
    InvalidDistribution { distribution: String, message: String },
    
    #[error("Missing required field: {field}")]
    MissingField { field: String },
    
    #[error("Invalid reference: {reference} not found in {context}")]
    InvalidReference { reference: String, context: String },
    
    #[error("Resource overcommit on node {node}: available {available}, requested {requested}")]
    ResourceOvercommit { node: String, available: f64, requested: f64 },
    
    #[error("Invalid HPA configuration: {0}")]
    InvalidHpaConfig(String),
    
    #[error("Memory validation error: {0}")]
    MemoryValidationError(String),

    #[error("Invalid configuration: {0}")]
    InvalidConfiguration(String),
}

pub type Result<T> = std::result::Result<T, SimulationError>;
pub type ConfigResult<T> = std::result::Result<T, ConfigError>;
