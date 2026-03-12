# Network Service Simulator — High Level Design

**Document Version:** 1.0  
**Author:** Generated from Requirements Specification v0.1.0  
**Date:** March 2026

---

## 1. Executive Summary

The Network Service Simulator is a high-performance event-driven discrete-event simulator for modeling distributed service topologies under configurable load. It enables engineers to reason about latency percentiles, pod scaling behavior, and system bottlenecks before production deployment.

---

## 2. System Architecture

### 2.1 High-Level Components

```
┌─────────────────────────────────────────────────────────────────────────┐
│                        Network Service Simulator                        │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                         │
│  ┌─────────────────┐    ┌─────────────────┐    ┌─────────────────┐    │
│  │   Configuration │    │   Simulation    │    │     Output      │    │
│  │      Parser     │────│     Engine      │────│    Generation   │    │
│  │   (YAML/JSON)   │    │  (Event Loop)   │    │  (JSON/CSV/HTML)│    │
│  └─────────────────┘    └────────┬────────┘    └─────────────────┘    │
│                                  │                                      │
│         ┌────────────────────────┼────────────────────────┐            │
│         │                        │                        │            │
│  ┌──────▼──────┐        ┌────────▼────────┐     ┌────────▼──────┐     │
│  │  Topology   │        │  Request Flow   │     │  Scheduler    │     │
│  │   Engine    │        │   Processor     │     │   Policies    │     │
│  └─────────────┘        └─────────────────┘     └───────────────┘     │
│         │                        │                        │            │
│  ┌──────▼──────┐        ┌────────▼────────┐     ┌────────▼──────┐     │
│  │ Components  │        │   Operations    │     │CPU Scheduling │     │
│  │  (Plugins)  │        │ (Call/Parallel) │     │Memory Model   │     │
│  └─────────────┘        └─────────────────┘     └───────────────┘     │
│                                                                         │
└─────────────────────────────────────────────────────────────────────────┘
```

### 2.2 Core Subsystems

| Subsystem | Responsibility |
|-----------|----------------|
| **Configuration Layer** | Parse and validate YAML/JSON topology, request flow, and simulator configuration |
| **Event Engine** | Discrete-event simulation loop managing time progression and event scheduling |
| **Topology Manager** | Instantiate and manage component lifecycle (pods, load balancers, I/O components) |
| **Request Processor** | Execute request DAGs through the topology with proper latency aggregation |
| **Resource Manager** | CPU scheduling, memory tracking, and node resource allocation |
| **Scaling Engine** | HPA and custom scaling policy evaluation and pod count adjustment |
| **Metrics Collector** | Aggregate latency percentiles, throughput, and resource utilization |
| **Output Generator** | Format and export simulation results in multiple formats |

---

## 3. Component Design

### 3.1 Configuration Layer

```rust
// Configuration validation and parsing pipeline
pub struct ConfigLoader {
    parser: Box<dyn ConfigParser>,
    validator: ConfigValidator,
}

pub trait ConfigParser {
    fn parse_topology(&self, input: &str) -> Result<Topology, ConfigError>;
    fn parse_request_flow(&self, input: &str) -> Result<RequestFlow, ConfigError>;
    fn parse_simulator(&self, input: &str) -> Result<SimulatorConfig, ConfigError>;
}
```

**Key Responsibilities:**
- YAML/JSON parsing with strict schema validation
- Distribution parameter validation (bounds checking, probability sums)
- Cross-reference validation (component IDs in request flow must exist in topology)
- CLI flag override application
- Include mechanism for composable configurations

### 3.2 Event Simulation Engine

The core of the simulator is an event-driven discrete-event simulation:

```rust
use std::collections::BinaryHeap;
use std::cmp::Reverse;

pub struct SimulationEngine {
    event_queue: BinaryHeap<Reverse<ScheduledEvent>>,  // Min-heap for earliest-first ordering
    current_time: f64,
    topology: TopologyManager,
    request_generator: RequestGenerator,
    metrics_collector: MetricsCollector,
    global_sequence: u64,  // Monotonic counter for deterministic tie-breaking
}

pub struct ScheduledEvent {
    pub timestamp: f64,
    pub sequence: u64,     // For deterministic ordering of same-timestamp events
    pub priority: EventPriority,
    pub event: Event,
}

impl PartialOrd for ScheduledEvent {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ScheduledEvent {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Use total_cmp for proper f64 comparison (handles NaN correctly)
        self.timestamp.total_cmp(&other.timestamp)
            .then_with(|| self.priority.cmp(&other.priority))
            .then_with(|| self.sequence.cmp(&other.sequence))
    }
}

impl PartialEq for ScheduledEvent {
    fn eq(&self, other: &Self) -> bool {
        self.timestamp == other.timestamp 
            && self.priority == other.priority 
            && self.sequence == other.sequence
    }
}

impl Eq for ScheduledEvent {}

pub enum EventPriority {
    Critical = 0,  // Timeouts, cancellations, errors
    Normal = 1,    // Request processing, completions
    Background = 2, // HPA, GC, metrics collection
}

pub enum Event {
    RequestArrival { request_id: u64 },
    RequestDeadlineCheck { request_id: u64, deadline: f64 },
    CpuJobComplete { job_id: JobId, request_id: u64, pod_id: String },
    IoOperationComplete { operation_id: u64, request_id: u64, component_id: String },
    GcStart { pod_id: String, trigger: GcTrigger },
    GcComplete { pod_id: String, freed_memory: u64 },
    HpaEvaluation { timestamp: f64 },
    ScaleUp { pod_template_id: String, node_id: String },
    ScaleDown { pod_id: String },
}

pub enum GcTrigger {
    ThresholdExceeded,  // Memory > gc_threshold_percent
    Periodic,
}

impl SimulationEngine {
    pub fn schedule_event(&mut self, timestamp: f64, priority: EventPriority, event: Event) {
        // Defensive: ensure timestamp is finite and non-NaN
        if !timestamp.is_finite() || timestamp < 0.0 {
            panic!("Invalid event timestamp: {}", timestamp);
        }
        
        self.global_sequence += 1;
        self.event_queue.push(Reverse(ScheduledEvent {
            timestamp,
            sequence: self.global_sequence,
            priority,
            event,
        }));
    }

    pub fn run(&mut self) -> SimulationResult {
        let start_time = std::time::Instant::now();
        
        // Schedule initial HPA evaluation if enabled
        if let Some(interval) = self.config.hpa_evaluation_interval_secs {
            self.schedule_event(
                interval as f64,
                EventPriority::Background,
                Event::HpaEvaluation { timestamp: interval as f64 }
            );
        }

        // Schedule simulation end event
        self.schedule_event(
            self.config.duration_secs as f64,
            EventPriority::Critical,
            Event::SimulationEnd { policy: self.config.end_policy.clone() }
        );

        while let Some(Reverse(event)) = self.event_queue.pop() {
            self.current_time = event.timestamp;
            
            // Check for simulation termination
            match &event.event {
                Event::SimulationEnd { policy } => {
                    match policy {
                        EndPolicy::Drain => self.drain_in_flight_requests(),
                        EndPolicy::Immediate => break,
                        EndPolicy::Deadline { extension_ms } => {
                            self.schedule_event(
                                self.current_time + *extension_ms as f64,
                                EventPriority::Critical,
                                Event::HardDeadlineReached
                            );
                        }
                    }
                }
                Event::HardDeadlineReached => break,
                _ => {
                    self.handle_event(event.event);
                }
            }
        }

        SimulationResult {
            wall_clock_duration: start_time.elapsed(),
            final_simulation_time: self.current_time,
            metrics: self.metrics_collector.finalize(),
        }
    }
    
    fn drain_in_flight_requests(&mut self) {
        // Allow existing requests to complete
        // New request arrivals are no longer scheduled
        self.request_generator.stop_new_requests();
    }
}

pub enum Event {
    RequestArrival { request_id: u64 },
    RequestDeadlineCheck { request_id: u64, deadline: f64 },
    CpuJobComplete { job_id: JobId, request_id: u64, pod_id: String },
    IoOperationComplete { operation_id: u64, request_id: u64, component_id: String },
    GcStart { pod_id: String, trigger: GcTrigger },
    GcComplete { pod_id: String, freed_memory: u64 },
    HpaEvaluation { timestamp: f64 },
    ScaleUp { pod_template_id: String, node_id: String },
    ScaleDown { pod_id: String },
    SimulationEnd { policy: EndPolicy },
    HardDeadlineReached,
}
```

**Event Loop Semantics:**
1. Pop next event from priority queue (ordered by timestamp)
2. Advance `current_time` to event timestamp
3. Execute event handler (may schedule new events)
4. Repeat until simulation end condition met

### 3.3 Topology & Component Model

```rust
pub struct Topology {
    components: HashMap<ComponentId, ComponentEntry>,  // Single source of truth
    component_id_counter: u64,
}

pub type ComponentId = String;

pub enum ComponentEntry {
    Pod(Arc<RwLock<Pod>>),
    Node(Arc<RwLock<Node>>),
    LoadBalancer(Arc<RwLock<LoadBalancer>>),
    IoComponent(Arc<dyn IoComponent>),
}

impl ComponentEntry {
    pub fn as_pod(&self) -> Option<Arc<RwLock<Pod>>> {
        match self {
            ComponentEntry::Pod(pod) => Some(Arc::clone(pod)),
            _ => None,
        }
    }

    pub fn as_node(&self) -> Option<Arc<RwLock<Node>>> {
        match self {
            ComponentEntry::Node(node) => Some(Arc::clone(node)),
            _ => None,
        }
    }

    pub fn component_type(&self) -> ComponentType {
        match self {
            ComponentEntry::Pod(_) => ComponentType::Pod,
            ComponentEntry::Node(_) => ComponentType::Node,
            ComponentEntry::LoadBalancer(_) => ComponentType::LoadBalancer,
            ComponentEntry::IoComponent(_) => ComponentType::IoComponent,
        }
    }
}

pub trait Component: Send + Sync {
    fn id(&self) -> &str;
    fn component_type(&self) -> ComponentType;
    // Use &self with interior mutability to allow concurrent access
    fn process_request(&self, request: &mut RequestContext, current_time: f64) -> ComponentResult;
}
```

**Component Type Hierarchy:**

```
Component (trait)
├── Compute Components
│   ├── Pod
│   │   ├── CpuScheduler (pluggable)
│   │   │   ├── M/G/c Queue (default)
│   │   │   └── Time-Slice Scheduler
│   │   └── MemoryModel (pluggable)
│   │       ├── RustModel (explicit deallocation)
│   │       └── HaskellModel (GC with pauses)
│   └── Node (resource container for pods)
│       └── ResourceTracker (enforces limits)
├── Network Components
│   └── LoadBalancer
│       ├── Strategy (RoundRobin, LeastConnections, Random, Weighted)
│       └── HealthChecker (monitors target health)
└── I/O Components (trait: IoComponent)
    ├── ConnectionPool (manages connections)
    ├── RequestQueue (handles queue depth)
    └── Implementations:
        ├── RedisCache
        ├── Database
        ├── ExternalService
        └── MessageQueue
```

### 3.4 Request Flow Execution

```rust
pub enum Operation {
    Call {
        component_id: String,
        cpu_ms: Distribution,
        memory: MemorySpec,
        io_latency: Option<Distribution>,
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
        count: Distribution,
        body: Box<Operation>,
    },
    Noop,
}

pub struct RequestExecutor;

impl RequestExecutor {
    pub fn execute(&self, operation: &Operation, context: &mut RequestContext) -> LatencyResult {
        match operation {
            Operation::Call { component_id, cpu_ms, memory, io_latency } => {
                self.execute_call(component_id, cpu_ms, memory, io_latency, context)
            }
            Operation::Parallel { branches } => {
                // Parallel branches share pod memory pool
                // All branches must complete before returning max latency
                // If any branch fails, cancel all others
                let mut results: Vec<Result<f64, ErrorCode>> = Vec::new();
                let mut peak_memory_increase: u64 = 0;

                // Process branches in definition order for memory allocation
                for branch in branches {
                    let branch_context = context.branch_context();  // Shares memory tracker
                    let result = self.execute(branch, &mut branch_context);
                    
                    // Track peak memory across all branches (worst-case concurrent)
                    peak_memory_increase += branch_context.memory_allocated_this_branch;
                    
                    if result.is_err() {
                        // Cancel other branches and propagate error
                        return result;
                    }
                    results.push(result);
                }

                // Update context with peak memory usage from parallel execution
                context.record_parallel_memory_peak(peak_memory_increase);

                // Return max latency of all branches
                results.into_iter()
                    .filter_map(|r| r.ok())
                    .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
                    .unwrap_or(0.0)
            }
            Operation::Sequential { steps } => {
                // Execute steps in order, sum latencies
                let mut total_latency = 0.0;
                for step in steps {
                    let latency = self.execute(step, context)?;
                    total_latency += latency;
                    
                    // Check deadline after each step
                    if context.deadline_exceeded(total_latency) {
                        return Err(ErrorCode::RequestTimeout);
                    }
                }
                Ok(total_latency)
            }
            Operation::Conditional { branches } => {
                // Sample weighted choice
                let total_weight: f64 = branches.iter().map(|b| b.weight).sum();
                let choice = context.rng.random::<f64>() * total_weight;
                let mut cumulative = 0.0;
                
                for branch in branches {
                    cumulative += branch.weight;
                    if choice <= cumulative {
                        return self.execute(&branch.step, context);
                    }
                }
                
                // Fallback to last branch
                if let Some(last) = branches.last() {
                    self.execute(&last.step, context)
                } else {
                    Ok(0.0)  // No branches = Noop
                }
            }
            Operation::Loop { count, body, max_iterations } => {
                let raw_iterations = count.sample(&mut context.rng) as u32;
                let max_iter = max_iterations.unwrap_or(1000);
                let iterations = raw_iterations.min(max_iter);
                
                // Warn if iteration count was clamped
                if raw_iterations > iterations {
                    context.warn(WarningKind::LoopIterationClamped { 
                        requested: raw_iterations, 
                        clamped: iterations 
                    });
                }
                
                let mut total_latency = 0.0;
                
                for i in 0..iterations {
                    // Fresh samples for each iteration
                    let iteration_latency = self.execute(body, context)?;
                    total_latency += iteration_latency;
                    
                    // Check timeout after each iteration
                    if context.deadline_exceeded(total_latency) {
                        return Err(ErrorCode::RequestTimeout);
                    }
                }
                
                Ok(total_latency)
            }
            Operation::Noop => Ok(0.0),
        }
    }
}
```

**Latency Aggregation Rules:**
- Sequential: `sum(child_latencies)`
- Parallel: `max(child_latencies)` — with early cancellation on failure
- Conditional: latency of chosen branch
- Loop: sum of N iterations (fresh samples each iteration)

### 3.5 Resource Management

#### 3.5.1 CPU Scheduling (Pluggable)

```rust
pub struct CpuJob {
    pub job_id: JobId,
    pub request_id: u64,
    pub cpu_ms_required: f64,
    pub cpu_ms_remaining: f64,
    pub submitted_at: f64,
    pub started_at: Option<f64>,
    pub priority: u32,  // For priority scheduling
}

pub trait CpuScheduler: Send + Sync {
    fn submit(&self, job: CpuJob, current_time: f64) -> JobId;
    fn job_status(&self, job_id: JobId) -> Option<JobStatus>;
    fn cancel(&self, job_id: JobId, current_time: f64) -> bool;
    fn wait(&self, job_id: JobId, current_time: f64) -> Option<f64>;
    fn queue_depth(&self) -> usize;
    fn busy_cores(&self) -> u32;
    fn total_cores(&self) -> u32;
    fn next_completion_time(&self) -> Option<f64>;  // For event-driven scheduling
}
```

**Built-in Implementations:**

1. **M/G/c Queue (Default)**
   - FIFO queue for waiting jobs
   - `c` parallel execution slots (matching pod CPU cores)
   - Non-preemptive execution
   - Cancellation supported for queued jobs only

2. **Time-Slice Scheduler**
   - Round-robin with configurable time quantum
   - Context switch overhead accounting
   - Priority queue support
   - Preemptive execution with boundary cancellation

#### 3.5.2 Memory Model

```rust
pub struct PodMemory {
    total_memory: Bytes,
    current_usage: Bytes,
    peak_usage: Bytes,
    runtime: RuntimeLanguage,
    gc_config: Option<GcConfig>,
}

pub enum RuntimeLanguage {
    Rust,  // Explicit deallocation
    Haskell { gc_threshold: f64, gc_latency: Distribution },  // Garbage collection
}

impl PodMemory {
    pub fn allocate(&mut self, amount: Bytes) -> Result<(), OomError> {
        if self.current_usage + amount > self.total_memory {
            if self.runtime.is_haskell() {
                // Trigger GC, retry allocation
                self.run_gc()?;
            }
            return Err(OomError);
        }
        self.current_usage += amount;
        self.peak_usage = self.peak_usage.max(self.current_usage);
        Ok(())
    }

    pub fn deallocate(&mut self, amount: Bytes) {
        match self.runtime {
            RuntimeLanguage::Rust => {
                self.current_usage -= amount.min(self.current_usage);
            }
            RuntimeLanguage::Haskell { .. } => {
                // Mark for GC, deallocate on next GC cycle
                self.gc_pending += amount;
            }
        }
    }
}
```

**Memory Invariants:**
1. Per-action: `deallocated ≤ allocated`
2. Global: `current_usage ≥ initial_memory_usage` (pod baseline)
3. Haskell GC triggers at threshold (default 75%)

### 3.6 Horizontal Pod Autoscaler (HPA)

```rust
pub trait ScalingPolicy: Send + Sync {
    fn desired_pods(
        &self,
        current_pods: u32,
        metrics: &SimulatorMetrics,
        config: &ScalingConfig,
    ) -> u32;
}

pub struct HpaPolicy {
    target_metric: MetricTarget,  // CPU % or RPS per pod
    scale_up_cooldown: Duration,
    scale_down_cooldown: Duration,
    scale_up_step: u32,
    scale_down_step: u32,
    last_scale_up: Option<f64>,
    last_scale_down: Option<f64>,
}

impl ScalingPolicy for HpaPolicy {
    fn desired_pods(&self, current_pods: u32, metrics: &SimulatorMetrics, config: &ScalingConfig) -> u32 {
        // HPA formula with guardrails:
        // desired = ceil(current_pods * current_metric / target_metric)
        // Apply: 10% hysteresis tolerance
        // Clamp: min_pods ≤ desired ≤ max_pods
        // Respect: cooldown periods and step limits
    }
}
```

---

## 4. Data Flow

### 4.1 Request Lifecycle

```
┌─────────────┐     ┌──────────────┐     ┌───────────────┐
│   Request   │────▶│   Arrival    │────▶│   Load        │
│  Generator  │     │   Process    │     │   Balancer    │
└─────────────┘     └──────────────┘     └───────┬───────┘
                                                 │
                    ┌────────────────────────────┼────────────────────────────┐
                    │                            │                            │
              ┌─────▼─────┐                ┌─────▼─────┐                ┌─────▼─────┐
              │   Pod 1   │                │   Pod 2   │                │   Pod N   │
              │ (CPU/Mem) │                │ (CPU/Mem) │                │ (CPU/Mem) │
              └─────┬─────┘                └─────┬─────┘                └─────┬─────┘
                    │                            │                            │
           ┌────────┼────────┐          ┌────────┼────────┐          ┌────────┼────────┐
           │        │        │          │        │        │          │        │        │
      ┌────▼───┐ ┌──▼───┐ ┌──▼───┐ ┌───┴───┐ ┌──▼───┐ ┌──▼───┐ ┌───┴───┐ ┌──▼───┐ ┌──▼───┐
      │  Redis │ │  DB  │ │ Ext  │ │ Redis │ │  DB  │ │ Ext  │ │ Redis │ │  DB  │ │ Ext  │
      │        │ │      │ │ API  │ │       │ │      │ │ API  │ │       │ │      │ │ API  │
      └────────┘ └──────┘ └──────┘ └───────┘ └──────┘ └──────┘ └───────┘ └──────┘ └──────┘
           │
           ▼
    ┌─────────────┐
    │   Metrics   │
    │  Collector  │
    └─────────────┘
```

### 4.2 Event Scheduling Flow

```
Time 0:     RequestArrival (id=1)
            ├── Schedule: CpuJob (pod=app-1, cpu_ms=25)
            └── Schedule: Next RequestArrival (t + interarrival)

Time 5:     CpuJobComplete (job=1, pod=app-1)
            └── Schedule: IoOperation (component=redis, latency=0.5ms)

Time 5.5:   IoOperationComplete (op=1, component=redis)
            └── Schedule: IoOperation (component=db, latency=7.4ms)

Time 12.9:  IoOperationComplete (op=2, component=db)
            └── Request Complete → Record metrics
```

---

## 5. Extension Architecture

### 5.1 Plugin System

The simulator supports three extension points as separate crates/modules:

```rust
// Extension point 1: Custom Distributions
pub trait DistributionPlugin: Send + Sync {
    fn sample(&self, rng: &mut dyn RngCore) -> f64;
    fn validate(&self) -> Result<(), ValidationError>;
}

pub trait Distribution: Send + Sync {
    fn sample(&self, rng: &mut dyn RngCore) -> f64;
    fn validate(&self) -> Result<(), ValidationError>;
    fn min_value(&self) -> f64;  // Minimum possible sample value
    fn max_value(&self) -> f64;  // Maximum possible sample value (or f64::INFINITY)
}

pub struct BoundedDistribution {
    inner: Box<dyn Distribution>,
    min: f64,
    max: f64,
}

impl Distribution for BoundedDistribution {
    fn sample(&self, rng: &mut dyn RngCore) -> f64 {
        let raw = self.inner.sample(rng);
        raw.clamp(self.min, self.max)
    }
    
    fn validate(&self) -> Result<(), ValidationError> {
        self.inner.validate()?;
        if self.min < 0.0 {
            return Err(ValidationError::new("min value must be non-negative"));
        }
        if self.max < self.min {
            return Err(ValidationError::new("max must be >= min"));
        }
        Ok(())
    }
    
    fn min_value(&self) -> f64 { self.min }
    fn max_value(&self) -> f64 { self.max }
}

// Extension point 2: Custom Component Types
pub trait ComponentPlugin: Send + Sync {
    fn create_component(&self, config: &ComponentConfig) -> Box<dyn Component>;
    fn component_type_name(&self) -> &'static str;
}

// Extension point 3: Custom Scaling Policies
pub trait ScalingPolicyPlugin: Send + Sync {
    fn create_policy(&self, config: &PolicyConfig) -> Box<dyn ScalingPolicy>;
    fn policy_name(&self) -> &'static str;
}
```

### 5.2 Plugin Registration

```rust
pub trait Plugin {
    fn name(&self) -> &str;
    fn version(&self) -> &str;
    fn dependencies(&self) -> Vec<&str>;
    fn initialize(&mut self, context: &PluginContext) -> Result<(), PluginError>;
    fn shutdown(&mut self) -> Result<(), PluginError>;
}

pub struct PluginRegistry {
    distributions: HashMap<String, Box<dyn DistributionPluginFactory>>,
    components: HashMap<String, Box<dyn ComponentPlugin>>,
    scaling_policies: HashMap<String, Box<dyn ScalingPolicyPlugin>>,
    initialized: bool,
}

impl PluginRegistry {
    pub fn register_distribution(&mut self, name: &str, factory: Box<dyn DistributionPluginFactory>) -> Result<(), PluginError> {
        if self.initialized {
            return Err(PluginError::RegistryAlreadyInitialized);
        }
        self.distributions.insert(name.to_string(), factory);
        Ok(())
    }
    
    pub fn register_component(&mut self, plugin: Box<dyn ComponentPlugin>) -> Result<(), PluginError> {
        if self.initialized {
            return Err(PluginError::RegistryAlreadyInitialized);
        }
        self.components.insert(plugin.component_type_name().to_string(), plugin);
        Ok(())
    }
    
    pub fn register_scaling_policy(&mut self, plugin: Box<dyn ScalingPolicyPlugin>) -> Result<(), PluginError> {
        if self.initialized {
            return Err(PluginError::RegistryAlreadyInitialized);
        }
        self.scaling_policies.insert(plugin.policy_name().to_string(), plugin);
        Ok(())
    }
    
    pub fn initialize_all(&mut self, context: &PluginContext) -> Result<(), PluginError> {
        // Check dependencies first
        for (name, plugin) in &self.components {
            for dep in plugin.dependencies() {
                if !self.components.contains_key(dep) {
                    return Err(PluginError::MissingDependency { 
                        plugin: name.clone(), 
                        dependency: dep.to_string() 
                    });
                }
            }
        }
        
        // Initialize in dependency order
        self.initialized = true;
        Ok(())
    }
}
```

---

## 6. Configuration Schema

### 6.1 File Structure

```yaml
# topology.yaml — Infrastructure components
topology:
  components:
    - id: api_lb
      type: LoadBalancer
      strategy: RoundRobin
      targets: [api-pod-1, api-pod-2]
    - id: api-pod
      type: Pod
      resources:
        total_cpu_cores: 2.0
        total_memory: "1GiB"
        runtime_language: Rust
    - id: redis
      type: RedisCache
      connection_pool_size: 50
      max_queue_depth: 0

# request_flow.yaml — Request behavior definition
request_flow:
  root:
    type: Sequential
    steps:
      - type: Call
        component: api_lb
      - type: Parallel
        branches:
          - type: Call
            component: redis
            latency_distribution:
              kind: Bimodal
              mode1: { mean: 0.5, std_dev: 0.1, weight: 0.85 }
              mode2: { mean: 12.0, std_dev: 3.0, weight: 0.15 }

# simulator.yaml — Execution parameters
simulator:
  load:
    rps_profile:
      type: Constant  # or Ramp, Sawtooth, Spike
      rps: 500.0
      duration_secs: 300
      ramp_up_secs: 30       # Optional: gradual increase
      ramp_down_secs: 30     # Optional: gradual decrease
    arrival_process: Poisson
    warm_up_secs: 60         # Don't record metrics during warm-up
    request_timeout_ms: 30000
  pods:
    min_pods: 2
    max_pods: 50
    initial_pods: 5
  hpa:
    enabled: true
    evaluation_interval_secs: 15
    target_rps_per_pod: 100.0
    scale_up_cooldown_secs: 15
    scale_down_cooldown_secs: 300
  end_policy: Drain  # or Immediate, Deadline
  deadline_extension_ms: 5000  # For Deadline policy
```

### 6.2 CLI Interface

```bash
# Run simulation with single config file
network-simulator --config simulation.yaml --output results.json

# Run simulation with separate files (merged with --config as base)
network-simulator \
  --config base.yaml \
  --topology topology.yaml \
  --request-flow request_flow.yaml \
  --output results.json

# Override specific parameters
network-simulator --config simulation.yaml --rps 1000 --duration 600

# Select output format
network-simulator --config simulation.yaml --output results.json --format json
network-simulator --config simulation.yaml --output results.csv --format csv
network-simulator --config simulation.yaml --output report.html --format html

# Dry-run mode for validation
network-simulator --config simulation.yaml --dry-run

# Reproducible execution with seed
network-simulator --config simulation.yaml --seed 42

# Override specific parameters
network-simulator \
  --config simulation.yaml \
  --rps 1000 \
  --duration 600 \
  --min-pods 5 \
  --max-pods 100

# Dry-run mode for validation
network-simulator --config simulation.yaml --dry-run

# Reproducible execution with seed
network-simulator --config simulation.yaml --seed 42
```

---

## 7. Metrics & Output

### 7.1 Metrics Collection Strategy

To meet the performance requirement (1M requests in <30s), the simulator uses streaming aggregation:

```rust
pub struct MetricsCollector {
    latency_histogram: HdrHistogram,  // HDR Histogram for accurate percentiles
    error_counters: HashMap<ErrorCode, u64>,
    pod_metrics: HashMap<String, PodMetrics>,
    io_metrics: HashMap<String, IoMetrics>,
    time_series: Option<TimeSeriesAggregator>,
    warm_up_end_time: f64,
    is_warming_up: bool,
    total_requests: u64,
    successful_requests: u64,
}

impl MetricsCollector {
    pub fn record_request(&mut self, latency_ms: f64, result: RequestResult, current_time: f64) {
        // Skip recording during warm-up period
        if self.is_warming_up && current_time >= self.warm_up_end_time {
            self.is_warming_up = false;
        }
        
        self.total_requests += 1;
        
        if !self.is_warming_up {
            match result {
                Ok(_) => {
                    self.latency_histogram.record(latency_ms);
                    self.successful_requests += 1;
                }
                Err(error_code) => {
                    *self.error_counters.entry(error_code).or_insert(0) += 1;
                }
            }
        }
    }
    
    pub fn error_breakdown(&self) -> HashMap<String, u64> {
        self.error_counters
            .iter()
            .map(|(code, count)| (format!("{:?}", code), *count))
            .collect()
    }
}
```

**Streaming Algorithms:**
- **Latency Percentiles:** HDR Histogram (high dynamic range, configurable precision)
- **Means and Sums:** Welford's online algorithm for numerical stability
- **Time Series:** T-Digest or sliding window aggregates

### 7.2 Output Schema

```json
{
  "metadata": {
    "version": "1.0.0",
    "seed": 42,
    "start_time": "2026-03-10T12:00:00Z",
    "duration_secs": 300
  },
  "summary": {
    "total_requests": 150000,
    "successful_requests": 149850,
    "error_rate": 0.001,
    "error_breakdown": {
      "OOM": 12,
      "RequestTimeout": 45,
      "QueueFull": 3,
      "ConnectionTimeout": 0
    },
    "tp50_ms": 45.2,
    "tp90_ms": 89.5,
    "tp95_ms": 120.3,
    "tp99_ms": 245.8,
    "tp999_ms": 580.1,
    "mean_latency_ms": 52.4,
    "max_latency_ms": 890.0,
    "min_pods_observed": 5,
    "max_pods_observed": 23,
    "mean_pods": 12.5,
    "scale_up_events": 8,
    "scale_down_events": 3
  },
  "components": {
    "api-pod": {
      "mean_latency_ms": 25.0,
      "tp99_latency_ms": 45.0,
      "cpu_utilization_percent": 68.5,
      "peak_memory_usage": "512MB",
      "oom_events": 0
    }
  },
  "time_series": [
    {
      "timestamp": 10,
      "rps": 500,
      "active_pods": 8,
      "p50_latency": 42.0,
      "p99_latency": 180.0
    }
  ]
}
```

---

## 8. Non-Functional Design

### 8.1 Performance Targets

| Metric | Target | Strategy |
|--------|--------|----------|
| Throughput | 1M requests in <30s | Event-driven architecture, O(1) event scheduling |
| Memory | Bounded | Streaming aggregation, no per-request storage |
| Scalability | Multi-threading (stretch) | Shard by request ID, lock-free queues |

### 8.2 Reproducibility

- **Deterministic RNG:** Seeded random number generator (XorShift or ChaCha8)
- **Event Ordering:** Events at same timestamp processed by request ID for determinism
- **Configuration Embedding:** Full config hash in output metadata

### 8.3 Observability

```rust
pub struct SimulatorLogger;

impl SimulatorLogger {
    pub fn log_event(&self, level: LogLevel, event: &Event, context: &SimulationContext) {
        // Structured JSON logging
        // {"timestamp": 123.45, "level": "INFO", "event": "RequestArrival", "request_id": 42}
    }
}
```

**Log Levels:**
- ERROR: Configuration errors, runtime failures
- WARN: Resource exhaustion, timeouts
- INFO: Major events (simulation start/end, scaling events)
- DEBUG: Per-request flow details
- TRACE: Event scheduling details

---

## 9. Error Handling Strategy

### 9.1 Error Classification

| Error Type | Handling |
|------------|----------|
| **Configuration Errors** | Parse-time validation, fail-fast with detailed messages |
| **Runtime Errors** | Propagate through request DAG, record in metrics |
| **Resource Exhaustion** | Queue or fail based on component configuration |
| **Timeouts** | Cancel in-flight operations, propagate REQUEST_TIMEOUT |

### 9.2 Error Propagation

```
Sequential Flow:    Op1 → Op2 → Op3
                    Fails at Op2
                    Result: Skip Op3, return Op2 error

Parallel Flow:      ┌─ Op1a ─┐
                    ├─ Op1b ─┤ → Op2
                    └─ Op1c ─┘
                    Fails at Op1b
                    Result: Cancel Op1a, Op1c, propagate Op1b error

Loop Flow:          Repeat(Op, N=3)
                    Fails at iteration 2
                    Result: Skip iteration 3, return iteration 2 error
```

---

## 10. Testing Strategy

### 10.1 Unit Testing

- Per-component behavior (Pod, LoadBalancer, Scheduler)
- Distribution sampling correctness
- Request flow execution (latency aggregation)
- Configuration validation

### 10.2 Integration Testing

- End-to-end simulation runs
- Determinism verification (same seed → same results)
- Performance benchmarks
- HPA scaling behavior validation

### 10.3 Property-Based Testing

- Latency aggregation: `sequential(ops).latency == sum(op.latencies)`
- Memory accounting: `allocated - deallocated == net_change`
- Pod limits: `min_pods ≤ current_pods ≤ max_pods`

---

## 11. Technology Stack

| Layer | Technology | Rationale |
|-------|-----------|-----------|
| Language | Rust | Performance, type safety, concurrency |
| Serialization | Serde (YAML/JSON) | Zero-copy deserialization, derive macros |
| RNG | rand + rand_distr | Statistical distributions, seeded RNG |
| Histograms | hdrhistogram | Accurate percentile calculation |
| CLI | clap | Argument parsing, help generation |
| Logging | tracing | Structured, async-aware logging |

---

## 12. Development Phases

### Phase 1: Core Foundation
- [ ] Configuration parsing and validation
- [ ] Event loop and time management
- [ ] Basic topology (Pod, LoadBalancer)
- [ ] Sequential and Call operations
- [ ] M/G/c CPU scheduler
- [ ] Basic memory model (Rust runtime)

### Phase 2: Flow Complexity
- [ ] Parallel and Conditional operations
- [ ] Loop operation
- [ ] All I/O component types
- [ ] Error handling and propagation

### Phase 3: Advanced Features
- [ ] HPA scaling engine
- [ ] Haskell GC memory model
- [ ] Time-slice CPU scheduler
- [ ] Custom plugin system

### Phase 4: Polish
- [ ] Multi-format output (JSON, CSV, HTML)
- [ ] Time series aggregation
- [ ] CLI and documentation
- [ ] Performance optimization

---

## 13. Appendix: Data Models

### 13.1 Core Types

```rust
// Time and latency
type Milliseconds = f64;
type Timestamp = f64;

// Resource quantities
struct Bytes(u64);
struct CpuCores(f64);

// Identifiers
struct RequestId(u64);
struct JobId(u64);
struct ComponentId(String);

// Distributions
enum Distribution {
    Uniform { min: f64, max: f64 },
    Normal { mean: f64, std_dev: f64 },
    LogNormal { mu: f64, sigma: f64 },
    Exponential { rate: f64 },
    Bimodal { mode1: Mode, mode2: Mode },
    Fixed(f64),
}

struct Mode {
    mean: f64,
    std_dev: f64,
    weight: f64,
}
```

### 13.2 Request Context

```rust
pub struct RequestContext {
    request_id: RequestId,
    start_time: Timestamp,
    deadline: Timestamp,
    current_pod: Option<ComponentId>,
    error: Option<ErrorCode>,
    metrics: RequestMetrics,
}

pub struct RequestMetrics {
    component_latencies: HashMap<ComponentId, Vec<Milliseconds>>,
    cpu_time_ms: f64,
    memory_peak: Bytes,
}

### 13.3 Configuration Validation

```rust
pub struct ConfigValidator;

impl ConfigValidator {
    pub fn validate(&self, config: &SimulatorConfig) -> Result<(), Vec<ValidationError>> {
        let mut errors = Vec::new();
        
        // Validate distribution parameters
        for component in &config.topology.components {
            if let Some(latency_dist) = &component.latency_distribution {
                if let Err(e) = latency_dist.validate() {
                    errors.push(ValidationError::DistributionError {
                        component: component.id.clone(),
                        error: e,
                    });
                }
            }
        }
        
        // Validate topology references
        let component_ids: HashSet<_> = config.topology.components.iter()
            .map(|c| c.id.clone())
            .collect();
        
        for flow_step in &config.request_flow.steps {
            self.validate_flow_references(flow_step, &component_ids, &mut errors);
        }
        
        // Validate resource constraints
        for node in &config.topology.nodes {
            let assigned_pods: Vec<_> = config.topology.components.iter()
                .filter(|c| c.node_id == node.id)
                .collect();
            
            let total_assigned_cpu: f64 = assigned_pods.iter()
                .map(|p| p.total_cpu_cores)
                .sum();
            
            if total_assigned_cpu > node.total_cpu_cores {
                errors.push(ValidationError::ResourceOvercommit {
                    node: node.id.clone(),
                    available: node.total_cpu_cores,
                    requested: total_assigned_cpu,
                });
            }
        }
        
        // Validate HPA configuration
        if let Some(hpa) = &config.hpa {
            if hpa.min_pods > hpa.max_pods {
                errors.push(ValidationError::InvalidHpaConfig {
                    message: "min_pods cannot exceed max_pods".to_string(),
                });
            }
            if hpa.target_rps_per_pod <= 0.0 && hpa.target_cpu_utilization <= 0.0 {
                errors.push(ValidationError::InvalidHpaConfig {
                    message: "HPA must have positive target_rps_per_pod or target_cpu_utilization".to_string(),
                });
            }
        }
        
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}
```

### 13.4 Determinism Verification

```rust
pub struct DeterminismVerifier {
    expected_hashes: Vec<u64>,
}

impl DeterminismVerifier {
    /// Run the same simulation multiple times and verify identical results
    pub fn verify_determinism(
        &self,
        config: &SimulatorConfig,
        seed: u64,
        iterations: usize
    ) -> Result<(), DeterminismError> {
        let mut hashes = Vec::new();
        
        for i in 0..iterations {
            let result = run_simulation(config, seed)?;
            let hash = result.compute_hash();
            
            if i > 0 && hash != hashes[i - 1] {
                return Err(DeterminismError::NonDeterministicResult {
                    iteration: i,
                    expected_hash: hashes[i - 1],
                    actual_hash: hash,
                });
            }
            
            hashes.push(hash);
        }
        
        Ok(())
    }
}
```

---

*This document provides the architectural foundation for implementing the Network Service Simulator as specified in the requirements document.*
