# Network Service Simulator - Web Interface

A modern web-based interface for the Network Service Simulator with drag-and-drop topology editing, real-time simulation, and interactive charts.

## Features

- **Visual Topology Editor**: Drag-and-drop interface to build network topologies
- **YAML Configuration**: Edit configurations directly or through the visual editor
- **Simulation Control**: Run simulations with customizable parameters
- **Interactive Charts**: View latency distributions, percentiles, and component metrics
- **Example Configurations**: Pre-built examples (Simple API, Microservices, High Load DB, Jackson Network)
- **Export Results**: Download simulation results as JSON

## Quick Start

### Prerequisites

- Node.js (v18 or later)
- Rust toolchain (for building the simulator)

### Installation

1. **Build the Rust simulator** (if not already built):
```bash
cd /Users/srinath.g/work/source/tryout/rust-network-service-similator
source $HOME/.cargo/env
cargo build --release
```

2. **Start the web server**:
```bash
cd web-ui
node server.js
```

3. **Open your browser**:
Navigate to: http://localhost:3000

### Alternative: Using the Web UI

If you have a web browser available, you can:

```bash
cd web-ui
node server.js &
```

Then open http://localhost:3000 in your browser.

## Using the Interface

### 1. Topology Tab

**Build your network visually:**
- Drag components from the right sidebar onto the canvas
- **Available Components:**
  - Load Balancer (Round Robin, Least Connections)
  - Pod (Rust/Haskell runtimes)
  - Redis Cache
  - Database (PostgreSQL)
  - External Service
  - Message Queue
- Connect components by clicking and dragging between them
- Double-click a component to edit its properties
- Use "Auto Layout" to automatically arrange components

### 2. Request Flow Tab

**Define request processing flow:**
- Select from operation types:
  - **Sequential**: Steps execute in order
  - **Parallel**: Branches execute concurrently
  - **Conditional**: Weighted branching (e.g., cache hit/miss)
  - **Loop**: Repeated execution
  - **Call**: Single component invocation
- Configure latency distributions:
  - Fixed: Constant value
  - Uniform: Range [min, max]
  - Normal: Mean and standard deviation
  - Exponential: Rate parameter (1/mean)
  - LogNormal: Mu and sigma parameters
  - Bimodal: Two modes with weights (cache hit/miss patterns)

### 3. Simulator Tab

**Configure simulation parameters:**
- **Load Settings:**
  - RPS (Requests Per Second)
  - Duration (seconds)
  - Arrival Process (Poisson or Uniform)
  - Request Timeout (milliseconds)
  - Warm-up Period (seconds)

- **Scaling Settings:**
  - Min/Max Pods
  - Initial Pod Count
  - HPA (Horizontal Pod Autoscaler) settings
  - Target CPU/RPS per pod

- **Advanced Options:**
  - Random seed (for reproducibility)
  - End policy (Drain, Immediate, Deadline)
  - Time series resolution

### 4. Results Tab

**View simulation results:**

**Summary Cards:**
- Total requests processed
- Success/error rates
- Mean latency
- Wall clock time

**Charts:**
- Latency Distribution Histogram
- Latency Percentiles (p50, p90, p95, p99, p99.9)
- Component Latency Comparison
- Pod Scaling Timeline

**Tables:**
- Component metrics (mean/p99 latency, call counts)
- Error breakdown
- Raw JSON output

### 5. Monitor Tab

**Real-time monitoring (during simulation):**
- Live request counter
- Current RPS
- Active pods
- Recent errors

## API Endpoints

The web server provides the following REST API:

### POST /api/validate
Validate YAML configuration without running simulation.

**Request:**
```json
{
  "yaml": "topology:\n  components: [...]"
}
```

**Response:**
```json
{
  "valid": true,
  "message": "Configuration validated successfully!"
}
```

### POST /api/simulate
Run simulation with provided configuration.

**Request:**
```json
{
  "yaml": "topology:...",
  "options": {
    "seed": 42,
    "duration": 60,
    "rps": 100
  }
}
```

**Response:**
```json
{
  "total_requests": 6000,
  "successful_requests": 6000,
  "mean_latency_ms": 45.2,
  "latency_percentiles": {
    "p50": 38.5,
    "p99": 125.3
  },
  ...
}
```

### GET /api/examples
List available example configurations.

**Response:**
```json
[
  {"name": "simple_api", "file": "simple_api.yaml"},
  {"name": "microservices", "file": "microservices.yaml"}
]
```

### GET /api/examples/:name
Get example configuration content.

## Example Workflows

### 1. Simple Cache Test

1. Go to **Topology** tab
2. Drag "Load Balancer" onto canvas
3. Drag "Pod" (name it "api")
4. Drag "Redis Cache"
5. Connect: Load Balancer → Pod → Redis
6. Go to **Request Flow** tab
7. Create conditional flow: 90% cache hit, 10% cache miss
8. Go to **Simulator** tab
9. Set RPS: 100, Duration: 60
10. Click **Run Simulation**

### 2. Jackson Network Validation

1. Load example: **Jackson Network**
2. Observe the 3-node sequential topology
3. Note the exponential service times (10ms, 20ms, 15ms)
4. Run simulation with RPS: 20
5. Compare results with theoretical M/M/1 values

### 3. Microservices Stress Test

1. Load example: **Microservices**
2. Observe the complex topology with:
   - 3 Gateway pods
   - User service and Order service
   - Payment gateway (30% of requests)
3. Increase RPS to 500
4. Enable HPA scaling
5. Run simulation and observe pod scaling

## Configuration Reference

### Topology Components

**Load Balancer:**
```yaml
- id: api_lb
  type: LoadBalancer
  strategy: RoundRobin  # or LeastConnections, Random, Weighted
  targets: [api_pod_1, api_pod_2]
```

**Pod:**
```yaml
- id: api_pod_1
  type: Pod
  total_cpu_cores: 2.0
  total_memory: "512MB"
  runtime_language: Rust  # or Haskell
  initial_memory_usage: "50MB"
```

**Database:**
```yaml
- id: postgres_db
  type: Database
  connection_pool_size: 20
  max_queue_depth: 50
  queue_timeout_ms: 10000
```

### Latency Distributions

**Exponential (M/M/1 service time):**
```yaml
cpu_ms:
  kind: Exponential
  rate: 0.1  # mean = 1/rate = 10ms
```

**Bimodal (Cache hit/miss):**
```yaml
latency_distribution:
  kind: Bimodal
  mode1: { mean: 0.5, std_dev: 0.1, weight: 0.9 }  # 90% cache hit
  mode2: { mean: 10.0, std_dev: 2.0, weight: 0.1 } # 10% cache miss
```

## Troubleshooting

### "Cannot find module" error
Ensure you're running `node server.js` from the `web-ui` directory.

### Simulator binary not found
Build the Rust project first:
```bash
cargo build --release
```

### Port already in use
Change the port:
```bash
PORT=3001 node server.js
```

### YAML validation fails
Check the YAML syntax in the **Topology** or **Request Flow** tabs. Look for:
- Proper indentation (2 spaces)
- Required fields (id, type for components)
- Valid distribution parameters

## Development

### File Structure
```
web-ui/
├── index.html              # Main UI
├── server.js               # Node.js backend
├── examples/               # Example configurations
│   ├── simple_api.yaml
│   ├── microservices.yaml
│   ├── high_load_db.yaml
│   └── jackson_network.yaml
├── src/
│   ├── components/         # UI components
│   │   └── topology.js    # Topology editor
│   ├── utils/
│   │   ├── charts.js      # Chart rendering
│   │   └── state.js       # Application state
│   └── styles/
│       └── main.css       # Styling
└── temp/                   # Temporary files (auto-created)
```

### Adding New Features

1. **New Component Type:**
   - Add to `ComponentType` enum in Rust
   - Add icon and styling in `main.css`
   - Add drag-drop handler in `topology.js`

2. **New Distribution:**
   - Add to `Distribution` enum in Rust
   - Add input fields in the Request Flow tab
   - Update validation in `server.js`

3. **New Chart Type:**
   - Add Chart.js configuration in `charts.js`
   - Add canvas element in `index.html`
   - Wire up to results data

## Performance Tips

- Use `--release` flag when building the Rust simulator
- For large simulations (100K+ requests), increase memory limit:
  ```bash
  node --max-old-space-size=4096 server.js
  ```
- Clear browser cache after updating the UI

## Browser Compatibility

- Chrome/Edge 90+
- Firefox 88+
- Safari 14+

Requires ES6+ and Chart.js support.
