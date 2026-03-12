const API_BASE = '';

const App = {
  isRunning: false,
  results: null,
  charts: {},

  async init() {
    this.setupEventListeners();
    this.updateLineNumbers();
  },

  setupEventListeners() {
    const yamlEditor = document.getElementById('yaml-editor');
    const exampleSelect = document.getElementById('example-select');
    const fileUpload = document.getElementById('file-upload');
    const validateBtn = document.getElementById('validate-btn');
    const clearBtn = document.getElementById('clear-btn');
    const runBtn = document.getElementById('run-btn');
    const stopBtn = document.getElementById('stop-btn');

    yamlEditor.addEventListener('input', () => this.updateLineNumbers());
    yamlEditor.addEventListener('scroll', () => this.syncScroll());
    yamlEditor.addEventListener('keydown', (e) => this.handleTab(e));

    exampleSelect.addEventListener('change', (e) => {
      if (e.target.value) {
        this.loadExample(e.target.value);
        e.target.value = '';
      }
    });

    fileUpload.addEventListener('change', (e) => this.handleFileUpload(e));
    validateBtn.addEventListener('click', () => this.validateConfig());
    clearBtn.addEventListener('click', () => this.clearEditor());
    runBtn.addEventListener('click', () => this.runSimulation());
    stopBtn.addEventListener('click', () => this.stopSimulation());
  },

  updateLineNumbers() {
    const editor = document.getElementById('yaml-editor');
    const lineNumbers = document.getElementById('line-numbers');
    const lines = editor.value.split('\n').length;
    
    let numbersHtml = '';
    for (let i = 1; i <= lines; i++) {
      numbersHtml += i + '\n';
    }
    lineNumbers.textContent = numbersHtml;
  },

  syncScroll() {
    const editor = document.getElementById('yaml-editor');
    const lineNumbers = document.getElementById('line-numbers');
    lineNumbers.scrollTop = editor.scrollTop;
  },

  handleTab(e) {
    if (e.key === 'Tab') {
      e.preventDefault();
      const editor = e.target;
      const start = editor.selectionStart;
      const end = editor.selectionEnd;
      editor.value = editor.value.substring(0, start) + '  ' + editor.value.substring(end);
      editor.selectionStart = editor.selectionEnd = start + 2;
      this.updateLineNumbers();
    }
  },

  async loadExample(name) {
    try {
      const response = await fetch(`${API_BASE}/api/examples/${name}.yaml`);
      if (!response.ok) throw new Error('Example not found');
      const yaml = await response.text();
      
      const editor = document.getElementById('yaml-editor');
      editor.value = yaml;
      
      this.updateLineNumbers();
      this.hideValidation();
      
      editor.dispatchEvent(new Event('input'));
    } catch (error) {
      this.showValidation('Failed to load example: ' + error.message, false);
    }
  },

  handleFileUpload(e) {
    const file = e.target.files[0];
    if (!file) return;

    const reader = new FileReader();
    reader.onload = (event) => {
      document.getElementById('yaml-editor').value = event.target.result;
      this.updateLineNumbers();
      this.hideValidation();
    };
    reader.readAsText(file);
    e.target.value = '';
  },

  clearEditor() {
    document.getElementById('yaml-editor').value = '';
    this.updateLineNumbers();
    this.hideValidation();
  },

  getYamlContent() {
    return document.getElementById('yaml-editor').value;
  },

  showValidation(message, success) {
    const result = document.getElementById('validation-result');
    result.textContent = message;
    result.className = 'validation-result ' + (success ? 'success' : 'error');
  },

  hideValidation() {
    const result = document.getElementById('validation-result');
    result.className = 'validation-result hidden';
  },

  async validateConfig() {
    const yaml = this.getYamlContent();
    if (!yaml.trim()) {
      this.showValidation('Please enter a YAML configuration', false);
      return;
    }

    try {
      const response = await fetch(`${API_BASE}/api/validate`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ yaml })
      });

      const result = await response.json();

      if (result.valid) {
        this.showValidation('Configuration is valid!', true);
      } else {
        this.showValidation('Validation error: ' + result.error, false);
      }
    } catch (error) {
      this.showValidation('Failed to validate: ' + error.message, false);
    }
  },

  setRunning(running) {
    this.isRunning = running;
    const runBtn = document.getElementById('run-btn');
    const stopBtn = document.getElementById('stop-btn');
    const progressContainer = document.getElementById('progress-container');

    if (running) {
      runBtn.classList.add('hidden');
      stopBtn.classList.remove('hidden');
      progressContainer.classList.remove('hidden');
    } else {
      runBtn.classList.remove('hidden');
      stopBtn.classList.add('hidden');
      progressContainer.classList.add('hidden');
    }
  },

  async runSimulation() {
    const yaml = this.getYamlContent();
    if (!yaml.trim()) {
      this.showValidation('Please enter a YAML configuration', false);
      return;
    }

    const seed = document.getElementById('seed-input').value;
    const duration = document.getElementById('duration-override').value;

    const options = {};
    if (seed) options.seed = parseInt(seed);
    if (duration) options.duration = parseInt(duration);

    this.setRunning(true);
    this.hideValidation();

    const progressFill = document.getElementById('progress-fill');
    const progressText = document.getElementById('progress-text');
    progressFill.style.width = '0%';
    progressText.textContent = 'Starting simulation...';

    let progress = 0;
    const progressInterval = setInterval(() => {
      if (progress < 90) {
        progress += Math.random() * 5;
        progressFill.style.width = Math.min(progress, 90) + '%';
      }
    }, 500);

    try {
      const response = await fetch(`${API_BASE}/api/simulate`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ yaml, options })
      });

      clearInterval(progressInterval);

      if (!response.ok) {
        const error = await response.text();
        throw new Error(error);
      }

      this.results = await response.json();
      progressFill.style.width = '100%';
      progressText.textContent = 'Simulation complete!';

      setTimeout(() => {
        this.setRunning(false);
        this.displayResults();
      }, 500);

    } catch (error) {
      clearInterval(progressInterval);
      this.setRunning(false);
      this.showValidation('Simulation failed: ' + error.message, false);
    }
  },

  stopSimulation() {
    this.setRunning(false);
    this.showValidation('Simulation stopped', false);
  },

  displayResults() {
    if (!this.results) return;

    const container = document.getElementById('results-container');
    const data = this.results;

    const successRate = data.total_requests > 0 
      ? ((data.successful_requests / data.total_requests) * 100).toFixed(2)
      : 0;
    const errorRate = data.total_requests > 0 
      ? ((data.failed_requests / data.total_requests) * 100).toFixed(2)
      : 0;

    let html = `
      <div class="results-header">
        <h2 class="results-title">Simulation Results</h2>
        <div class="export-buttons">
          <button class="btn btn-sm btn-secondary" onclick="App.exportJSON()">
            <svg class="btn-icon-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
              <polyline points="7 10 12 15 17 10"/>
              <line x1="12" y1="15" x2="12" y2="3"/>
            </svg>
            Export JSON
          </button>
          <button class="btn btn-sm btn-secondary" onclick="App.exportCSV()">
            <svg class="btn-icon-sm" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/>
              <polyline points="14 2 14 8 20 8"/>
            </svg>
            Export CSV
          </button>
        </div>
      </div>

      <div class="summary-cards">
        <div class="summary-card">
          <span class="summary-label">Total Requests</span>
          <span class="summary-value">${this.formatNumber(data.total_requests)}</span>
        </div>
        <div class="summary-card">
          <span class="summary-label">Success Rate</span>
          <span class="summary-value success">${successRate}%</span>
        </div>
        <div class="summary-card">
          <span class="summary-label">Error Rate</span>
          <span class="summary-value ${parseFloat(errorRate) > 5 ? 'error' : ''}">${errorRate}%</span>
        </div>
        <div class="summary-card">
          <span class="summary-label">Mean Latency</span>
          <span class="summary-value">${data.mean_latency_ms.toFixed(2)} ms</span>
        </div>
        <div class="summary-card">
          <span class="summary-label">P50</span>
          <span class="summary-value">${data.latency_percentiles.p50.toFixed(2)} ms</span>
        </div>
        <div class="summary-card">
          <span class="summary-label">P99</span>
          <span class="summary-value">${data.latency_percentiles.p99.toFixed(2)} ms</span>
        </div>
        <div class="summary-card">
          <span class="summary-label">Max Latency</span>
          <span class="summary-value">${data.max_latency_ms.toFixed(2)} ms</span>
        </div>
        <div class="summary-card">
          <span class="summary-label">Wall Clock</span>
          <span class="summary-value">${data.wall_clock_duration_secs.toFixed(2)} s</span>
        </div>
      </div>

      <div class="charts-grid">
        <div class="chart-container">
          <h3 class="chart-title">Latency Percentiles</h3>
          <div class="chart-wrapper">
            <canvas id="percentiles-chart"></canvas>
          </div>
        </div>
        <div class="chart-container">
          <h3 class="chart-title">Latency Distribution</h3>
          <div class="chart-wrapper">
            <canvas id="distribution-chart"></canvas>
          </div>
        </div>
        <div class="chart-container">
          <h3 class="chart-title">Component Latency (P99)</h3>
          <div class="chart-wrapper">
            <canvas id="component-chart"></canvas>
          </div>
        </div>
        <div class="chart-container">
          <h3 class="chart-title">Pod Scaling Over Time</span></h3>
          <div class="chart-wrapper">
            <canvas id="scaling-chart"></canvas>
          </div>
        </div>
        ${data.time_series && data.time_series.length > 0 ? `
        <div class="chart-container time-series-chart">
          <h3 class="chart-title">Time Series</h3>
          <div class="chart-wrapper">
            <canvas id="timeseries-chart"></canvas>
          </div>
        </div>
        ` : ''}
      </div>

      <div class="tables-section">
        <div class="table-container">
          <div class="table-header">
            <h3 class="table-title">Component Metrics</h3>
          </div>
          <table class="data-table">
            <thead>
              <tr>
                <th>Component</th>
                <th>Calls</th>
                <th>Mean (ms)</th>
                <th>P99 (ms)</th>
                <th>Errors</th>
              </tr>
            </thead>
            <tbody>
              ${this.renderComponentTable(data.component_metrics)}
            </tbody>
          </table>
        </div>

        <div class="table-container">
          <div class="table-header">
            <h3 class="table-title">Error Breakdown</h3>
          </div>
          <table class="data-table">
            <thead>
              <tr>
                <th>Error Type</th>
                <th>Count</th>
                <th>Percentage</th>
              </tr>
            </thead>
            <tbody>
              ${this.renderErrorTable(data.error_breakdown, data.failed_requests)}
            </tbody>
          </table>
        </div>
      </div>

      <div class="table-container" style="margin-top: 16px;">
        <div class="table-header">
          <h3 class="table-title">Raw JSON Output</h3>
        </div>
        <div class="json-viewer">
          <pre>${JSON.stringify(data, null, 2)}</pre>
        </div>
      </div>
    `;

    container.innerHTML = html;

    this.initCharts(data);
  },

  renderComponentTable(componentMetrics) {
    if (!componentMetrics || Object.keys(componentMetrics).length === 0) {
      return '<tr><td colspan="5" style="text-align: center; color: var(--text-muted);">No component metrics</td></tr>';
    }

    return Object.entries(componentMetrics).map(([id, metrics]) => `
      <tr>
        <td>${id}</td>
        <td>${this.formatNumber(metrics.total_calls)}</td>
        <td>${metrics.mean_latency_ms.toFixed(2)}</td>
        <td>${metrics.p99_latency_ms.toFixed(2)}</td>
        <td class="${metrics.error_count > 0 ? 'error' : ''}">${metrics.error_count}</td>
      </tr>
    `).join('');
  },

  renderErrorTable(errorBreakdown, totalErrors) {
    if (!errorBreakdown || Object.keys(errorBreakdown).length === 0) {
      return '<tr><td colspan="3" style="text-align: center; color: var(--text-muted);">No errors</td></tr>';
    }

    return Object.entries(errorBreakdown).map(([error, count]) => {
      const percentage = totalErrors > 0 ? ((count / totalErrors) * 100).toFixed(1) : 0;
      return `
        <tr>
          <td>${error}</td>
          <td>${this.formatNumber(count)}</td>
          <td>${percentage}%</td>
        </tr>
      `;
    }).join('');
  },

  initCharts(data) {
    this.destroyCharts();

    const chartColors = {
      cyan: '#58a6ff',
      green: '#3fb950',
      orange: '#d29922',
      red: '#f85149',
      purple: '#a371f7',
      grid: 'rgba(255, 255, 255, 0.05)',
      text: '#8b949e'
    };

    const commonOptions = {
      responsive: true,
      maintainAspectRatio: false,
      plugins: {
        legend: {
          labels: { color: chartColors.text, font: { family: 'JetBrains Mono', size: 11 } }
        }
      },
      scales: {
        x: {
          grid: { color: chartColors.grid },
          ticks: { color: chartColors.text, font: { size: 10 } }
        },
        y: {
          grid: { color: chartColors.grid },
          ticks: { color: chartColors.text, font: { size: 10 } }
        }
      }
    };

    const percentilesCtx = document.getElementById('percentiles-chart');
    if (percentilesCtx) {
      this.charts.percentiles = new Chart(percentilesCtx, {
        type: 'bar',
        data: {
          labels: ['P50', 'P90', 'P95', 'P99', 'P99.9'],
          datasets: [{
            label: 'Latency (ms)',
            data: [
              data.latency_percentiles.p50,
              data.latency_percentiles.p90,
              data.latency_percentiles.p95,
              data.latency_percentiles.p99,
              data.latency_percentiles.p999
            ],
            backgroundColor: chartColors.cyan,
            borderRadius: 4
          }]
        },
        options: { ...commonOptions, plugins: { ...commonOptions.plugins, legend: { display: false } } }
      });
    }

    const distributionCtx = document.getElementById('distribution-chart');
    if (distributionCtx) {
      this.charts.distribution = new Chart(distributionCtx, {
        type: 'bar',
        data: {
          labels: ['Min', 'Mean', 'P50', 'P99', 'Max'],
          datasets: [{
            label: 'Latency (ms)',
            data: [
              data.min_latency_ms,
              data.mean_latency_ms,
              data.latency_percentiles.p50,
              data.latency_percentiles.p99,
              data.max_latency_ms
            ],
            backgroundColor: [
              chartColors.green,
              chartColors.cyan,
              chartColors.cyan,
              chartColors.orange,
              chartColors.red
            ],
            borderRadius: 4
          }]
        },
        options: { ...commonOptions, plugins: { ...commonOptions.plugins, legend: { display: false } } }
      });
    }

    const componentCtx = document.getElementById('component-chart');
    if (componentCtx && data.component_metrics) {
      const components = Object.keys(data.component_metrics);
      const p99Values = components.map(c => data.component_metrics[c].p99_latency_ms);
      
      this.charts.component = new Chart(componentCtx, {
        type: 'bar',
        data: {
          labels: components,
          datasets: [{
            label: 'P99 Latency (ms)',
            data: p99Values,
            backgroundColor: chartColors.purple,
            borderRadius: 4
          }]
        },
        options: {
          ...commonOptions,
          plugins: { ...commonOptions.plugins, legend: { display: false } },
          scales: {
            ...commonOptions.scales,
            x: { ...commonOptions.scales.x, ticks: { ...commonOptions.scales.x.ticks, maxRotation: 45 } }
          }
        }
      });
    }

    const scalingCtx = document.getElementById('scaling-chart');
    if (scalingCtx) {
      this.charts.scaling = new Chart(scalingCtx, {
        type: 'doughnut',
        data: {
          labels: ['Min Pods', 'Max Pods', 'Mean Pods'],
          datasets: [{
            data: [data.min_pods_observed, data.max_pods_observed, Math.round(data.mean_pods)],
            backgroundColor: [chartColors.green, chartColors.orange, chartColors.cyan],
            borderWidth: 0
          }]
        },
        options: {
          responsive: true,
          maintainAspectRatio: false,
          plugins: {
            legend: { position: 'bottom', labels: { color: chartColors.text } }
          }
        }
      });
    }

    if (data.time_series && data.time_series.length > 0) {
      const timeseriesCtx = document.getElementById('timeseries-chart');
      if (timeseriesCtx) {
        this.charts.timeseries = new Chart(timeseriesCtx, {
          type: 'line',
          data: {
            labels: data.time_series.map(t => t.timestamp_secs + 's'),
            datasets: [
              {
                label: 'P99 Latency (ms)',
                data: data.time_series.map(t => t.p99_latency),
                borderColor: chartColors.red,
                backgroundColor: 'transparent',
                tension: 0.3,
                pointRadius: 2
              },
              {
                label: 'Active Pods',
                data: data.time_series.map(t => t.active_pods),
                borderColor: chartColors.green,
                backgroundColor: 'transparent',
                tension: 0.3,
                pointRadius: 2,
                yAxisID: 'y1'
              }
            ]
          },
          options: {
            ...commonOptions,
            scales: {
              ...commonOptions.scales,
              y1: {
                position: 'right',
                grid: { drawOnChartArea: false },
                ticks: { color: chartColors.green }
              }
            }
          }
        });
      }
    }
  },

  destroyCharts() {
    Object.values(this.charts).forEach(chart => {
      if (chart) chart.destroy();
    });
    this.charts = {};
  },

  formatNumber(num) {
    return num.toLocaleString();
  },

  exportJSON() {
    if (!this.results) return;
    const blob = new Blob([JSON.stringify(this.results, null, 2)], { type: 'application/json' });
    this.downloadBlob(blob, 'simulation-results.json');
  },

  exportCSV() {
    if (!this.results) return;
    
    const rows = [
      ['Metric', 'Value'],
      ['Total Requests', this.results.total_requests],
      ['Successful Requests', this.results.successful_requests],
      ['Failed Requests', this.results.failed_requests],
      ['Mean Latency (ms)', this.results.mean_latency_ms],
      ['P50 (ms)', this.results.latency_percentiles.p50],
      ['P90 (ms)', this.results.latency_percentiles.p90],
      ['P95 (ms)', this.results.latency_percentiles.p95],
      ['P99 (ms)', this.results.latency_percentiles.p99],
      ['P99.9 (ms)', this.results.latency_percentiles.p999],
      ['Max Latency (ms)', this.results.max_latency_ms],
      ['Wall Clock (s)', this.results.wall_clock_duration_secs]
    ];

    const csv = rows.map(r => r.join(',')).join('\n');
    const blob = new Blob([csv], { type: 'text/csv' });
    this.downloadBlob(blob, 'simulation-results.csv');
  },

  downloadBlob(blob, filename) {
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
  }
};

document.addEventListener('DOMContentLoaded', () => App.init());

window.App = App;
