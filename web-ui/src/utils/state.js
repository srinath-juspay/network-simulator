const AppState = {
  currentTab: 'topology',
  
  topology: {
    components: [],
    connections: [],
    nextId: 1
  },
  
  requestFlow: {
    root: null,
    operations: []
  },
  
  simulator: {
    rps: 500,
    duration_secs: 300,
    arrival_process: 'poisson',
    warm_up_secs: 30,
    ramp_up_secs: 30,
    ramp_down_secs: 30,
    request_timeout_ms: 30000,
    per_operation_timeout_ms: null,
    end_policy: 'drain',
    deadline_extension_ms: 5000,
    min_pods: 2,
    max_pods: 50,
    initial_pods: 5,
    hpa_enabled: true,
    target_cpu_utilization: 70,
    target_rps_per_pod: 100,
    scale_up_cooldown_secs: 15,
    scale_down_cooldown_secs: 300,
    scale_up_step: 5,
    scale_down_step: 2,
    evaluation_interval_secs: 15,
    metric_window_secs: 60,
    percentiles: [50, 90, 95, 99, 99.9],
    time_series_resolution_secs: 10,
    output_format: ['json', 'csv', 'html']
  },
  
  simulation: {
    isRunning: false,
    startTime: null,
    elapsedTime: 0,
    progress: 0,
    results: null,
    metrics: {
      totalRequests: 0,
      successfulRequests: 0,
      errorRate: 0,
      meanLatency: 0,
      p50Latency: 0,
      p90Latency: 0,
      p95Latency: 0,
      p99Latency: 0,
      p999Latency: 0,
      currentRPS: 0,
      activePods: 0,
      cpuUtilization: 0,
      memoryUtilization: 0
    },
    timeSeriesData: {
      timestamps: [],
      latencies: [],
      podCounts: [],
      rpsValues: [],
      errorRates: []
    },
    logs: []
  },

  addTopologyComponent(type, x, y) {
    const id = `${type}_${this.topology.nextId++}`;
    const component = {
      id,
      type,
      x,
      y,
      config: this.getDefaultComponentConfig(type)
    };
    this.topology.components.push(component);
    return component;
  },

  removeTopologyComponent(id) {
    this.topology.components = this.topology.components.filter(c => c.id !== id);
    this.topology.connections = this.topology.connections.filter(
      c => c.source !== id && c.target !== id
    );
  },

  addConnection(source, target) {
    const exists = this.topology.connections.some(
      c => c.source === source && c.target === target
    );
    if (!exists) {
      this.topology.connections.push({ source, target });
    }
  },

  updateComponentConfig(id, config) {
    const component = this.topology.components.find(c => c.id === id);
    if (component) {
      component.config = { ...component.config, ...config };
    }
  },

  getDefaultComponentConfig(type) {
    const configs = {
      pod: {
        node_id: '',
        total_cpu_cores: 2.0,
        total_memory: '1GiB',
        runtime_language: 'Rust',
        initial_memory_usage: '100MB',
        gc_threshold_percent: 75,
        gc_latency_ms: { kind: 'Uniform', min: 5, max: 15 }
      },
      node: {
        total_cpu_cores: 8.0,
        total_memory: '32GiB',
        max_pods: 10
      },
      loadbalancer: {
        targets: [],
        strategy: 'RoundRobin',
        health_check_enabled: true
      },
      database: {
        connection_pool_size: 20,
        max_queue_depth: 100,
        queue_timeout_ms: 5000
      },
      rediscache: {
        connection_pool_size: 50,
        max_queue_depth: 0,
        queue_timeout_ms: 1000
      },
      externalservice: {
        connection_pool_size: 100,
        max_queue_depth: 500,
        queue_timeout_ms: 30000
      },
      messagequeue: {
        connection_pool_size: 10,
        max_queue_depth: 1000,
        queue_timeout_ms: 10000
      }
    };
    return configs[type] || {};
  },

  updateSimulatorConfig(key, value) {
    this.simulator[key] = value;
  },

  startSimulation() {
    this.simulation.isRunning = true;
    this.simulation.startTime = Date.now();
    this.simulation.progress = 0;
    this.simulation.logs = [];
    this.addLog('info', 'Simulation started');
  },

  stopSimulation() {
    this.simulation.isRunning = false;
    this.addLog('info', 'Simulation stopped');
  },

  updateSimulationProgress(progress, metrics) {
    this.simulation.progress = progress;
    if (metrics) {
      Object.assign(this.simulation.metrics, metrics);
    }
    this.simulation.elapsedTime = Date.now() - this.simulation.startTime;
  },

  addTimeSeriesPoint(timestamp, data) {
    this.simulation.timeSeriesData.timestamps.push(timestamp);
    this.simulation.timeSeriesData.latencies.push(data.latency);
    this.simulation.timeSeriesData.podCounts.push(data.podCount);
    this.simulation.timeSeriesData.rpsValues.push(data.rps);
    this.simulation.timeSeriesData.errorRates.push(data.errorRate);
  },

  addLog(level, message) {
    const timestamp = new Date().toLocaleTimeString();
    this.simulation.logs.push({ timestamp, level, message });
    if (this.simulation.logs.length > 100) {
      this.simulation.logs.shift();
    }
  },

  setResults(results) {
    this.simulation.results = results;
    this.addLog('info', 'Simulation completed successfully');
  },

  exportConfig() {
    return {
      topology: {
        components: this.topology.components,
        connections: this.topology.connections
      },
      requestFlow: this.requestFlow,
      simulator: this.simulator
    };
  },

  importConfig(config) {
    if (config.topology) {
      this.topology.components = config.topology.components || [];
      this.topology.connections = config.topology.connections || [];
      this.topology.nextId = Math.max(
        ...this.topology.components.map(c => 
          parseInt(c.id.split('_')[1]) || 0
        ),
        0
      ) + 1;
    }
    if (config.requestFlow) {
      this.requestFlow = config.requestFlow;
    }
    if (config.simulator) {
      Object.assign(this.simulator, config.simulator);
    }
  },

  reset() {
    this.topology.components = [];
    this.topology.connections = [];
    this.topology.nextId = 1;
    this.requestFlow.root = null;
    this.requestFlow.operations = [];
    this.simulation.isRunning = false;
    this.simulation.results = null;
    this.simulation.metrics = {
      totalRequests: 0,
      successfulRequests: 0,
      errorRate: 0,
      meanLatency: 0,
      p50Latency: 0,
      p90Latency: 0,
      p95Latency: 0,
      p99Latency: 0,
      p999Latency: 0,
      currentRPS: 0,
      activePods: 0,
      cpuUtilization: 0,
      memoryUtilization: 0
    };
    this.simulation.timeSeriesData = {
      timestamps: [],
      latencies: [],
      podCounts: [],
      rpsValues: [],
      errorRates: []
    };
    this.simulation.logs = [];
  }
};

window.AppState = AppState;
