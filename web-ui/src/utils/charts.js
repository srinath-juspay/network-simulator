const ChartManager = {
  charts: {},
  chartColors: {
    cyan: '#00d4ff',
    green: '#00ff88',
    orange: '#ff9500',
    red: '#ff4444',
    purple: '#a855f7',
    grid: 'rgba(255, 255, 255, 0.05)',
    text: '#a0a0b0'
  },

  commonOptions: {
    responsive: true,
    maintainAspectRatio: false,
    interaction: {
      mode: 'index',
      intersect: false
    },
    plugins: {
      legend: {
        labels: {
          color: '#a0a0b0',
          font: { family: 'JetBrains Mono', size: 11 },
          usePointStyle: true,
          pointStyle: 'circle'
        }
      },
      tooltip: {
        backgroundColor: '#1a1a24',
        titleColor: '#ffffff',
        bodyColor: '#a0a0b0',
        borderColor: 'rgba(255, 255, 255, 0.1)',
        borderWidth: 1,
        padding: 12,
        titleFont: { family: 'Space Grotesk', size: 13 },
        bodyFont: { family: 'JetBrains Mono', size: 12 }
      }
    },
    scales: {
      x: {
        grid: { color: 'rgba(255, 255, 255, 0.05)' },
        ticks: { 
          color: '#6a6a7a',
          font: { family: 'JetBrains Mono', size: 10 }
        }
      },
      y: {
        grid: { color: 'rgba(255, 255, 255, 0.05)' },
        ticks: { 
          color: '#6a6a7a',
          font: { family: 'JetBrains Mono', size: 10 }
        }
      }
    }
  },

  initLatencyChart(canvasId) {
    const ctx = document.getElementById(canvasId).getContext('2d');
    this.charts.latency = new Chart(ctx, {
      type: 'bar',
      data: {
        labels: ['p50', 'p90', 'p95', 'p99', 'p99.9'],
        datasets: [{
          label: 'Latency (ms)',
          data: [0, 0, 0, 0, 0],
          backgroundColor: [
            'rgba(0, 212, 255, 0.8)',
            'rgba(0, 212, 255, 0.7)',
            'rgba(0, 212, 255, 0.6)',
            'rgba(0, 212, 255, 0.5)',
            'rgba(0, 212, 255, 0.4)'
          ],
          borderColor: '#00d4ff',
          borderWidth: 1,
          borderRadius: 4
        }]
      },
      options: {
        ...this.commonOptions,
        plugins: {
          ...this.commonOptions.plugins,
          legend: { display: false }
        },
        scales: {
          ...this.commonOptions.scales,
          y: {
            ...this.commonOptions.scales.y,
            beginAtZero: true,
            title: {
              display: true,
              text: 'Latency (ms)',
              color: '#6a6a7a'
            }
          }
        }
      }
    });
  },

  initScalingChart(canvasId) {
    const ctx = document.getElementById(canvasId).getContext('2d');
    this.charts.scaling = new Chart(ctx, {
      type: 'line',
      data: {
        labels: [],
        datasets: [{
          label: 'Active Pods',
          data: [],
          borderColor: '#00ff88',
          backgroundColor: 'rgba(0, 255, 136, 0.1)',
          fill: true,
          tension: 0.4,
          pointRadius: 2,
          pointHoverRadius: 4
        }]
      },
      options: {
        ...this.commonOptions,
        scales: {
          ...this.commonOptions.scales,
          y: {
            ...this.commonOptions.scales.y,
            beginAtZero: true,
            title: {
              display: true,
              text: 'Pod Count',
              color: '#6a6a7a'
            }
          }
        }
      }
    });
  },

  initRPSChart(canvasId) {
    const ctx = document.getElementById(canvasId).getContext('2d');
    this.charts.rps = new Chart(ctx, {
      type: 'line',
      data: {
        labels: [],
        datasets: [
          {
            label: 'RPS',
            data: [],
            borderColor: '#00d4ff',
            backgroundColor: 'transparent',
            tension: 0.4,
            pointRadius: 0,
            pointHoverRadius: 3
          },
          {
            label: 'Error Rate (%)',
            data: [],
            borderColor: '#ff4444',
            backgroundColor: 'transparent',
            tension: 0.4,
            pointRadius: 0,
            pointHoverRadius: 3,
            yAxisID: 'y1'
          }
        ]
      },
      options: {
        ...this.commonOptions,
        scales: {
          x: this.commonOptions.scales.x,
          y: {
            ...this.commonOptions.scales.y,
            beginAtZero: true,
            title: {
              display: true,
              text: 'RPS',
              color: '#6a6a7a'
            }
          },
          y1: {
            position: 'right',
            grid: { drawOnChartArea: false },
            ticks: { 
              color: '#ff4444',
              font: { family: 'JetBrains Mono', size: 10 }
            },
            title: {
              display: true,
              text: 'Error %',
              color: '#ff4444'
            }
          }
        }
      }
    });
  },

  initBreakdownChart(canvasId) {
    const ctx = document.getElementById(canvasId).getContext('2d');
    this.charts.breakdown = new Chart(ctx, {
      type: 'doughnut',
      data: {
        labels: ['Pod', 'Database', 'Redis', 'External', 'LoadBalancer'],
        datasets: [{
          data: [0, 0, 0, 0, 0],
          backgroundColor: [
            '#00d4ff',
            '#00ff88',
            '#ff9500',
            '#a855f7',
            '#ff4444'
          ],
          borderColor: '#111118',
          borderWidth: 2
        }]
      },
      options: {
        responsive: true,
        maintainAspectRatio: false,
        plugins: {
          legend: {
            position: 'right',
            labels: {
              color: '#a0a0b0',
              font: { family: 'JetBrains Mono', size: 11 },
              padding: 15
            }
          }
        }
      }
    });
  },

  initRealtimeChart(canvasId) {
    const ctx = document.getElementById(canvasId).getContext('2d');
    this.charts.realtime = new Chart(ctx, {
      type: 'line',
      data: {
        labels: [],
        datasets: [
          {
            label: 'Latency (ms)',
            data: [],
            borderColor: '#00d4ff',
            backgroundColor: 'rgba(0, 212, 255, 0.1)',
            fill: true,
            tension: 0.4,
            pointRadius: 0
          },
          {
            label: 'RPS',
            data: [],
            borderColor: '#00ff88',
            backgroundColor: 'transparent',
            tension: 0.4,
            pointRadius: 0,
            yAxisID: 'y1'
          }
        ]
      },
      options: {
        ...this.commonOptions,
        animation: { duration: 0 },
        scales: {
          x: {
            grid: { color: 'rgba(255, 255, 255, 0.05)' },
            ticks: { 
              color: '#6a6a7a',
              font: { family: 'JetBrains Mono', size: 10 },
              maxTicksLimit: 10
            }
          },
          y: {
            ...this.commonOptions.scales.y,
            beginAtZero: true,
            title: {
              display: true,
              text: 'Latency (ms)',
              color: '#00d4ff'
            }
          },
          y1: {
            position: 'right',
            grid: { drawOnChartArea: false },
            ticks: { 
              color: '#00ff88',
              font: { family: 'JetBrains Mono', size: 10 }
            },
            title: {
              display: true,
              text: 'RPS',
              color: '#00ff88'
            }
          }
        }
      }
    });
  },

  updateLatencyChart(percentiles) {
    if (this.charts.latency) {
      this.charts.latency.data.datasets[0].data = [
        percentiles.p50,
        percentiles.p90,
        percentiles.p95,
        percentiles.p99,
        percentiles.p999
      ];
      this.charts.latency.update('none');
    }
  },

  updateScalingChart(timestamps, podCounts) {
    if (this.charts.scaling) {
      this.charts.scaling.data.labels = timestamps;
      this.charts.scaling.data.datasets[0].data = podCounts;
      this.charts.scaling.update('none');
    }
  },

  updateRPSChart(timestamps, rpsValues, errorRates) {
    if (this.charts.rps) {
      this.charts.rps.data.labels = timestamps;
      this.charts.rps.data.datasets[0].data = rpsValues;
      this.charts.rps.data.datasets[1].data = errorRates;
      this.charts.rps.update('none');
    }
  },

  updateBreakdownChart(breakdown) {
    if (this.charts.breakdown) {
      this.charts.breakdown.data.datasets[0].data = [
        breakdown.pod,
        breakdown.database,
        breakdown.redis,
        breakdown.external,
        breakdown.loadbalancer
      ];
      this.charts.breakdown.update('none');
    }
  },

  updateRealtimeChart(timestamp, latency, rps) {
    if (this.charts.realtime) {
      const chart = this.charts.realtime;
      
      chart.data.labels.push(timestamp);
      chart.data.datasets[0].data.push(latency);
      chart.data.datasets[1].data.push(rps);
      
      const maxPoints = 60;
      if (chart.data.labels.length > maxPoints) {
        chart.data.labels.shift();
        chart.data.datasets[0].data.shift();
        chart.data.datasets[1].data.shift();
      }
      
      chart.update('none');
    }
  },

  clearRealtimeChart() {
    if (this.charts.realtime) {
      this.charts.realtime.data.labels = [];
      this.charts.realtime.data.datasets[0].data = [];
      this.charts.realtime.data.datasets[1].data = [];
      this.charts.realtime.update('none');
    }
  },

  destroyAll() {
    Object.values(this.charts).forEach(chart => {
      if (chart) chart.destroy();
    });
    this.charts = {};
  }
};

window.ChartManager = ChartManager;
