const TopologyManager = {
  canvas: null,
  selectedComponent: null,
  isDragging: false,
  dragOffset: { x: 0, y: 0 },
  dragComponent: null,
  connectionStart: null,
  scale: 1,

  init() {
    this.canvas = document.getElementById('topology-canvas');
    this.setupEventListeners();
    this.render();
  },

  setupEventListeners() {
    this.canvas.addEventListener('dragover', (e) => {
      e.preventDefault();
    });

    this.canvas.addEventListener('drop', (e) => {
      e.preventDefault();
      const type = e.dataTransfer.getData('component-type');
      if (type) {
        const rect = this.canvas.getBoundingClientRect();
        const x = (e.clientX - rect.left) / this.scale;
        const y = (e.clientY - rect.top) / this.scale;
        this.addComponent(type, x, y);
      }
    });

    this.canvas.addEventListener('mousedown', (e) => this.handleMouseDown(e));
    this.canvas.addEventListener('mousemove', (e) => this.handleMouseMove(e));
    this.canvas.addEventListener('mouseup', (e) => this.handleMouseUp(e));
    this.canvas.addEventListener('click', (e) => this.handleClick(e));

    document.getElementById('auto-layout-btn').addEventListener('click', () => {
      this.autoLayout();
    });

    document.getElementById('clear-topology-btn').addEventListener('click', () => {
      if (confirm('Clear all components?')) {
        AppState.topology.components = [];
        AppState.topology.connections = [];
        this.render();
      }
    });

    const componentItems = document.querySelectorAll('.component-item');
    componentItems.forEach(item => {
      item.addEventListener('dragstart', (e) => {
        e.dataTransfer.setData('component-type', item.dataset.type);
      });
    });
  },

  addComponent(type, x, y) {
    const component = AppState.addTopologyComponent(type, x, y);
    this.render();
    this.selectComponent(component.id);
  },

  render() {
    const components = AppState.topology.components;
    const connections = AppState.topology.connections;

    let html = '';
    
    if (components.length === 0) {
      html = `
        <div class="topology-placeholder">
          <i data-lucide="mouse-pointer-2" class="placeholder-icon"></i>
          <p>Drag components from the sidebar to build your topology</p>
        </div>
      `;
    } else {
      const connectionsSvg = this.renderConnections(connections, components);
      const componentsHtml = components.map(c => this.renderComponent(c)).join('');
      
      html = `
        <svg class="connections-layer" style="position: absolute; top: 0; left: 0; width: 100%; height: 100%; pointer-events: none; z-index: 1;">
          ${connectionsSvg}
        </svg>
        <div class="components-layer" style="position: relative; z-index: 2;">
          ${componentsHtml}
        </div>
      `;
    }

    this.canvas.innerHTML = html;
    lucide.createIcons();
    this.attachComponentListeners();
  },

  renderConnections(connections, components) {
    return connections.map(conn => {
      const source = components.find(c => c.id === conn.source);
      const target = components.find(c => c.id === conn.target);
      if (!source || !target) return '';

      const x1 = source.x + 60;
      const y1 = source.y + 30;
      const x2 = target.x + 60;
      const y2 = target.y + 30;

      return `
        <line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" 
              stroke="rgba(0, 212, 255, 0.4)" stroke-width="2" 
              marker-end="url(#arrowhead)"/>
      `;
    }).join('');
  },

  renderComponent(component) {
    const icons = {
      pod: 'container',
      node: 'server',
      loadbalancer: 'share-2',
      database: 'database',
      rediscache: 'layers',
      externalservice: 'globe',
      messagequeue: 'list'
    };

    const colors = {
      pod: 'var(--accent-green)',
      node: 'var(--accent-green)',
      loadbalancer: 'var(--accent-orange)',
      database: 'var(--accent-purple)',
      rediscache: 'var(--accent-purple)',
      externalservice: 'var(--accent-purple)',
      messagequeue: 'var(--accent-purple)'
    };

    const isSelected = this.selectedComponent === component.id;
    const borderColor = isSelected ? 'var(--accent-cyan)' : colors[component.type];

    return `
      <div class="topology-component ${isSelected ? 'selected' : ''}" 
           data-id="${component.id}"
           style="position: absolute; left: ${component.x}px; top: ${component.y}px; 
                  width: 120px; background: var(--bg-tertiary); 
                  border: 2px solid ${borderColor}; border-radius: var(--radius-md); 
                  padding: 12px; cursor: move; box-shadow: ${isSelected ? 'var(--shadow-glow)' : 'none'};">
        <div style="display: flex; align-items: center; gap: 8px; margin-bottom: 6px;">
          <i data-lucide="${icons[component.type]}" style="width: 18px; height: 18px; color: ${colors[component.type]};"></i>
          <span style="font-size: 0.6875rem; font-weight: 600; text-transform: uppercase; color: var(--text-muted);">${component.type}</span>
        </div>
        <div style="font-family: var(--font-mono); font-size: 0.75rem; color: var(--text-primary); overflow: hidden; text-overflow: ellipsis;">${component.id}</div>
        <div class="connection-handle" style="position: absolute; right: -6px; top: 50%; transform: translateY(-50%); width: 12px; height: 12px; background: ${colors[component.type]}; border-radius: 50%; cursor: crosshair; z-index: 10;"></div>
      </div>
    `;
  },

  attachComponentListeners() {
    const components = this.canvas.querySelectorAll('.topology-component');
    components.forEach(comp => {
      const id = comp.dataset.id;
      
      comp.addEventListener('mousedown', (e) => {
        if (e.target.classList.contains('connection-handle')) {
          this.startConnection(id);
          e.stopPropagation();
        } else {
          this.startDrag(e, id);
        }
      });

      comp.addEventListener('mouseup', (e) => {
        if (this.connectionStart && this.connectionStart !== id) {
          AppState.addConnection(this.connectionStart, id);
          this.connectionStart = null;
          this.render();
        }
      });
    });
  },

  startConnection(componentId) {
    this.connectionStart = componentId;
  },

  startDrag(e, componentId) {
    this.isDragging = true;
    this.dragComponent = componentId;
    this.selectComponent(componentId);
    
    const component = AppState.topology.components.find(c => c.id === componentId);
    this.dragOffset = {
      x: e.clientX - component.x,
      y: e.clientY - component.y
    };
  },

  handleMouseMove(e) {
    if (this.isDragging && this.dragComponent) {
      const component = AppState.topology.components.find(c => c.id === this.dragComponent);
      if (component) {
        component.x = e.clientX - this.dragOffset.x;
        component.y = e.clientY - this.dragOffset.y;
        this.render();
      }
    }
  },

  handleMouseUp() {
    this.isDragging = false;
    this.dragComponent = null;
    this.connectionStart = null;
  },

  handleClick(e) {
    if (e.target === this.canvas) {
      this.deselectComponent();
    }
  },

  selectComponent(id) {
    this.selectedComponent = id;
    this.render();
    this.showProperties(id);
  },

  deselectComponent() {
    this.selectedComponent = null;
    this.render();
    this.hideProperties();
  },

  showProperties(componentId) {
    const component = AppState.topology.components.find(c => c.id === componentId);
    if (!component) return;

    const panel = document.getElementById('properties-panel');
    const config = component.config;

    let fieldsHtml = '';
    
    switch (component.type) {
      case 'pod':
        fieldsHtml = `
          <div class="form-group">
            <label class="form-label">Node ID</label>
            <input type="text" class="form-input" name="node_id" value="${config.node_id || ''}">
          </div>
          <div class="form-group">
            <label class="form-label">CPU Cores</label>
            <input type="number" class="form-input" name="total_cpu_cores" value="${config.total_cpu_cores}" step="0.1">
          </div>
          <div class="form-group">
            <label class="form-label">Memory</label>
            <input type="text" class="form-input" name="total_memory" value="${config.total_memory}">
          </div>
          <div class="form-group">
            <label class="form-label">Runtime</label>
            <select class="form-select" name="runtime_language">
              <option value="Rust" ${config.runtime_language === 'Rust' ? 'selected' : ''}>Rust</option>
              <option value="Haskell" ${config.runtime_language === 'Haskell' ? 'selected' : ''}>Haskell</option>
            </select>
          </div>
          <div class="form-group">
            <label class="form-label">Initial Memory</label>
            <input type="text" class="form-input" name="initial_memory_usage" value="${config.initial_memory_usage}">
          </div>
          ${config.runtime_language === 'Haskell' ? `
            <div class="form-group">
              <label class="form-label">GC Threshold (%)</label>
              <input type="number" class="form-input" name="gc_threshold_percent" value="${config.gc_threshold_percent}">
            </div>
          ` : ''}
        `;
        break;
        
      case 'loadbalancer':
        fieldsHtml = `
          <div class="form-group">
            <label class="form-label">Targets (comma-separated)</label>
            <input type="text" class="form-input" name="targets" value="${(config.targets || []).join(', ')}">
          </div>
          <div class="form-group">
            <label class="form-label">Strategy</label>
            <select class="form-select" name="strategy">
              <option value="RoundRobin" ${config.strategy === 'RoundRobin' ? 'selected' : ''}>Round Robin</option>
              <option value="LeastConnections" ${config.strategy === 'LeastConnections' ? 'selected' : ''}>Least Connections</option>
              <option value="Random" ${config.strategy === 'Random' ? 'selected' : ''}>Random</option>
              <option value="Weighted" ${config.strategy === 'Weighted' ? 'selected' : ''}>Weighted</option>
            </select>
          </div>
          <div class="form-group form-check">
            <input type="checkbox" class="form-check-input" name="health_check_enabled" ${config.health_check_enabled ? 'checked' : ''}>
            <label class="form-check-label">Health Check Enabled</label>
          </div>
        `;
        break;
        
      default:
        fieldsHtml = `
          <div class="form-group">
            <label class="form-label">Connection Pool Size</label>
            <input type="number" class="form-input" name="connection_pool_size" value="${config.connection_pool_size}">
          </div>
          <div class="form-group">
            <label class="form-label">Max Queue Depth</label>
            <input type="number" class="form-input" name="max_queue_depth" value="${config.max_queue_depth}">
          </div>
          <div class="form-group">
            <label class="form-label">Queue Timeout (ms)</label>
            <input type="number" class="form-input" name="queue_timeout_ms" value="${config.queue_timeout_ms}">
          </div>
        `;
    }

    panel.innerHTML = `
      <div style="padding: 4px;">
        <div style="display: flex; align-items: center; gap: 8px; margin-bottom: 20px; padding-bottom: 16px; border-bottom: 1px solid var(--border-color);">
          <span style="font-family: var(--font-mono); font-size: 0.875rem; font-weight: 600; color: var(--accent-cyan);">${component.id}</span>
          <span style="font-size: 0.6875rem; text-transform: uppercase; color: var(--text-muted);">(${component.type})</span>
        </div>
        <div style="display: flex; flex-direction: column; gap: 16px;">
          ${fieldsHtml}
        </div>
        <div style="display: flex; gap: 8px; margin-top: 20px; padding-top: 16px; border-top: 1px solid var(--border-color);">
          <button class="btn btn-primary" style="flex: 1;" onclick="TopologyManager.saveProperties('${componentId}')">Save</button>
          <button class="btn btn-secondary" style="flex: 1;" onclick="TopologyManager.deleteComponent('${componentId}')">Delete</button>
        </div>
      </div>
    `;
  },

  saveProperties(componentId) {
    const panel = document.getElementById('properties-panel');
    const inputs = panel.querySelectorAll('.form-input, .form-select');
    const config = {};
    
    inputs.forEach(input => {
      if (input.type === 'checkbox') {
        config[input.name] = input.checked;
      } else if (input.type === 'number') {
        config[input.name] = parseFloat(input.value);
      } else if (input.name === 'targets') {
        config[input.name] = input.value.split(',').map(s => s.trim()).filter(s => s);
      } else {
        config[input.name] = input.value;
      }
    });

    AppState.updateComponentConfig(componentId, config);
    this.showProperties(componentId);
  },

  deleteComponent(componentId) {
    AppState.removeTopologyComponent(componentId);
    this.selectedComponent = null;
    this.render();
    this.hideProperties();
  },

  hideProperties() {
    const panel = document.getElementById('properties-panel');
    panel.innerHTML = `
      <div class="empty-state">
        <i data-lucide="mouse-pointer-click" class="empty-icon"></i>
        <p>Select a component to edit its properties</p>
      </div>
    `;
    lucide.createIcons();
  },

  autoLayout() {
    const components = AppState.topology.components;
    const gridSize = 140;
    const cols = Math.ceil(Math.sqrt(components.length));
    
    components.forEach((component, index) => {
      const col = index % cols;
      const row = Math.floor(index / cols);
      component.x = 50 + col * gridSize;
      component.y = 50 + row * gridSize;
    });
    
    this.render();
  }
};

window.TopologyManager = TopologyManager;
