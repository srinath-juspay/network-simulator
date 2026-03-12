use crate::distribution::Distribution;
use crate::resource::{PodResources, NodeResources, IoResources, MemorySpec, RuntimeLanguage};
use crate::error::SimulationError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub type ComponentId = String;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "PascalCase")]
pub enum ComponentType {
    LoadBalancer {
        #[serde(default = "default_lb_strategy")]
        strategy: LoadBalancerStrategy,
        targets: Vec<String>,
        #[serde(default = "default_true")]
        health_check_enabled: bool,
    },
    Pod {
        #[serde(flatten)]
        resources: PodResources,
        #[serde(skip_serializing_if = "Option::is_none")]
        node_id: Option<String>,
    },
    Node {
        #[serde(flatten)]
        resources: NodeResources,
    },
    RedisCache {
        #[serde(flatten)]
        resources: IoResources,
    },
    Database {
        #[serde(flatten)]
        resources: IoResources,
    },
    ExternalService {
        #[serde(flatten)]
        resources: IoResources,
    },
    MessageQueue {
        #[serde(flatten)]
        resources: IoResources,
    },
}

fn default_lb_strategy() -> LoadBalancerStrategy {
    LoadBalancerStrategy::RoundRobin
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum LoadBalancerStrategy {
    RoundRobin,
    LeastConnections,
    Random,
    Weighted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Component {
    pub id: ComponentId,
    #[serde(flatten)]
    pub component_type: ComponentType,
}

impl Component {
    pub fn is_io_component(&self) -> bool {
        matches!(
            self.component_type,
            ComponentType::RedisCache { .. }
                | ComponentType::Database { .. }
                | ComponentType::ExternalService { .. }
                | ComponentType::MessageQueue { .. }
        )
    }

    pub fn is_pod(&self) -> bool {
        matches!(self.component_type, ComponentType::Pod { .. })
    }

    pub fn is_load_balancer(&self) -> bool {
        matches!(self.component_type, ComponentType::LoadBalancer { .. })
    }

    pub fn is_node(&self) -> bool {
        matches!(self.component_type, ComponentType::Node { .. })
    }

    pub fn get_io_resources(&self) -> Option<&IoResources> {
        match &self.component_type {
            ComponentType::RedisCache { resources } => Some(resources),
            ComponentType::Database { resources } => Some(resources),
            ComponentType::ExternalService { resources } => Some(resources),
            ComponentType::MessageQueue { resources } => Some(resources),
            _ => None,
        }
    }

    pub fn get_pod_resources(&self) -> Option<&PodResources> {
        match &self.component_type {
            ComponentType::Pod { resources, .. } => Some(resources),
            _ => None,
        }
    }
}

pub struct Topology {
    components: HashMap<ComponentId, Arc<Mutex<ComponentState>>>,
    load_balancers: HashMap<ComponentId, Arc<Mutex<LoadBalancerState>>>,
    io_components: HashMap<ComponentId, Arc<Mutex<IoComponentState>>>,
}

pub struct ComponentState {
    pub component: Component,
    pub current_memory_usage: u64,
    pub peak_memory_usage: u64,
    pub total_requests: u64,
    pub failed_requests: u64,
    pub queue_depth: u64,
    pub busy_until: f64,
    pub total_service_time: f64,
    pub total_wait_time: f64,
}

pub struct LoadBalancerState {
    pub component: Component,
    pub current_index: usize,
    pub active_connections: HashMap<String, u32>,
}

pub struct IoComponentState {
    pub component: Component,
    pub active_connections: u32,
    pub queued_requests: Vec<IoQueueEntry>,
    pub total_processed: u64,
    pub total_queue_full: u64,
    pub total_timeouts: u64,
}

pub struct IoQueueEntry {
    pub request_id: u64,
    pub queued_at: f64,
}

impl Topology {
    pub fn new() -> Self {
        Self {
            components: HashMap::new(),
            load_balancers: HashMap::new(),
            io_components: HashMap::new(),
        }
    }

    pub fn add_component(&mut self, component: Component) {
        let id = component.id.clone();
        let state = ComponentState {
            component: component.clone(),
            current_memory_usage: 0,
            peak_memory_usage: 0,
            total_requests: 0,
            failed_requests: 0,
            queue_depth: 0,
            busy_until: 0.0,
            total_service_time: 0.0,
            total_wait_time: 0.0,
        };

        if component.is_load_balancer() {
            let lb_state = LoadBalancerState {
                component: component.clone(),
                current_index: 0,
                active_connections: HashMap::new(),
            };
            self.load_balancers.insert(id.clone(), Arc::new(Mutex::new(lb_state)));
        }

        if component.is_io_component() {
            let io_state = IoComponentState {
                component: component.clone(),
                active_connections: 0,
                queued_requests: Vec::new(),
                total_processed: 0,
                total_queue_full: 0,
                total_timeouts: 0,
            };
            self.io_components.insert(id.clone(), Arc::new(Mutex::new(io_state)));
        }

        self.components.insert(id, Arc::new(Mutex::new(state)));
    }

    pub fn get_component(&self, id: &str) -> Option<Arc<Mutex<ComponentState>>> {
        self.components.get(id).cloned()
    }

    pub fn get_load_balancer(&self, id: &str) -> Option<Arc<Mutex<LoadBalancerState>>> {
        self.load_balancers.get(id).cloned()
    }

    pub fn get_io_component(&self, id: &str) -> Option<Arc<Mutex<IoComponentState>>> {
        self.io_components.get(id).cloned()
    }

    pub fn select_target(&self, lb_id: &str) -> Option<String> {
        let lb = self.load_balancers.get(lb_id)?;
        
        let targets = {
            let lb_state = lb.lock().unwrap();
            if let ComponentType::LoadBalancer { targets, .. } = &lb_state.component.component_type {
                if targets.is_empty() {
                    return None;
                }
                targets.clone()
            } else {
                return None;
            }
        };

        let mut lb_state = lb.lock().unwrap();
        
        let target = match &lb_state.component.component_type {
            ComponentType::LoadBalancer { strategy, .. } => {
                match strategy {
                    LoadBalancerStrategy::RoundRobin => {
                        let idx = lb_state.current_index % targets.len();
                        lb_state.current_index += 1;
                        targets.get(idx).cloned()
                    }
                    LoadBalancerStrategy::Random => {
                        use rand::Rng;
                        let idx = rand::thread_rng().gen_range(0..targets.len());
                        targets.get(idx).cloned()
                    }
                    LoadBalancerStrategy::LeastConnections => {
                        targets.iter()
                            .min_by_key(|t| lb_state.active_connections.get(*t).unwrap_or(&0))
                            .cloned()
                    }
                    LoadBalancerStrategy::Weighted => {
                        targets.first().cloned()
                    }
                }
            }
            _ => None
        };

        if let Some(ref t) = target {
            *lb_state.active_connections.entry(t.clone()).or_insert(0) += 1;
        }

        target
    }

    pub fn release_connection(&self, lb_id: &str, target: &str) {
        if let Some(lb) = self.load_balancers.get(lb_id) {
            let mut lb_state = lb.lock().unwrap();
            if let Some(count) = lb_state.active_connections.get_mut(target) {
                *count = count.saturating_sub(1);
            }
        }
    }

    pub fn acquire_io_connection(&self, io_id: &str, current_time: f64) -> Result<(), SimulationError> {
        if let Some(io) = self.io_components.get(io_id) {
            let mut io_state = io.lock().unwrap();
            io_state.total_processed += 1;
        }
        Ok(())
    }

    pub fn release_io_connection(&self, io_id: &str) {
        if let Some(io) = self.io_components.get(io_id) {
            let mut io_state = io.lock().unwrap();
            io_state.active_connections = io_state.active_connections.saturating_sub(1);
            
            if !io_state.queued_requests.is_empty() {
                io_state.queued_requests.remove(0);
                io_state.active_connections += 1;
            }
        }
    }

    pub fn all_components(&self) -> &HashMap<ComponentId, Arc<Mutex<ComponentState>>> {
        &self.components
    }

    pub fn get_queue_delay_estimate(&self, component_id: &str, arrival_rate: f64) -> f64 {
        if let Some(comp) = self.components.get(component_id) {
            let state = comp.lock().unwrap();
            let total_requests = state.total_requests.max(1) as f64;
            let mean_service_time = state.total_service_time / total_requests;
            
            if mean_service_time > 0.0 {
                let service_rate = 1000.0 / mean_service_time;
                if arrival_rate < service_rate {
                    let rho = arrival_rate / service_rate;
                    let theoretical_delay_ms = (rho / (1.0 - rho)) * mean_service_time;
                    return theoretical_delay_ms;
                }
            }
        }
        0.0
    }
}

impl Default for Topology {
    fn default() -> Self {
        Self::new()
    }
}
