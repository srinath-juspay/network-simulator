use crate::distribution::Distribution;
use crate::resource::{MemorySpec, CpuSpec};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "PascalCase")]
pub enum Operation {
    Call {
        component: String,
        #[serde(default)]
        cpu_ms: Distribution,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        memory_allocated: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        memory_deallocated: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        latency_distribution: Option<Distribution>,
    },
    Parallel {
        branches: Vec<Operation>,
    },
    Sequential {
        steps: Vec<Operation>,
    },
    Conditional {
        branches: Vec<WeightedBranch>,
    },
    Loop {
        #[serde(flatten)]
        count: LoopCount,
        step: Box<Operation>,
    },
    Noop,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LoopCount {
    Fixed { count: u32 },
    Distributed { count: Distribution },
}

impl LoopCount {
    pub fn as_distribution(&self) -> Distribution {
        match self {
            LoopCount::Fixed { count } => Distribution::Fixed { value: *count as f64 },
            LoopCount::Distributed { count } => *count,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeightedBranch {
    pub weight: f64,
    pub step: Operation,
}

impl Operation {
    pub fn referenced_components(&self) -> Vec<String> {
        let mut components = Vec::new();
        self.collect_components(&mut components);
        components
    }

    fn collect_components(&self, components: &mut Vec<String>) {
        match self {
            Operation::Call { component, .. } => {
                components.push(component.clone());
            }
            Operation::Parallel { branches } => {
                for branch in branches {
                    branch.collect_components(components);
                }
            }
            Operation::Sequential { steps } => {
                for step in steps {
                    step.collect_components(components);
                }
            }
            Operation::Conditional { branches } => {
                for branch in branches {
                    branch.step.collect_components(components);
                }
            }
            Operation::Loop { step, .. } => {
                step.collect_components(components);
            }
            Operation::Noop => {}
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExecutionResult {
    pub latency_ms: f64,
    pub cpu_time_ms: f64,
    pub memory_allocated: u64,
    pub memory_deallocated: u64,
    pub success: bool,
    pub error: Option<String>,
}

impl ExecutionResult {
    pub fn success(latency_ms: f64) -> Self {
        Self {
            latency_ms,
            cpu_time_ms: 0.0,
            memory_allocated: 0,
            memory_deallocated: 0,
            success: true,
            error: None,
        }
    }

    pub fn failure(error: String) -> Self {
        Self {
            latency_ms: 0.0,
            cpu_time_ms: 0.0,
            memory_allocated: 0,
            memory_deallocated: 0,
            success: false,
            error: Some(error),
        }
    }
}
