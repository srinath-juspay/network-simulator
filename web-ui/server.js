const http = require('http');
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');
const { randomUUID } = require('crypto');

const PORT = process.env.PORT || 3000;
const HOST = process.env.HOST || 'localhost';

// Path to the Rust CLI binary
const SIMULATOR_PATH = path.join(__dirname, '..', 'target', 'release', 'network-service-simulator');

// MIME types for static file serving
const MIME_TYPES = {
  '.html': 'text/html',
  '.css': 'text/css',
  '.js': 'application/javascript',
  '.json': 'application/json',
  '.yaml': 'text/yaml',
  '.yml': 'text/yaml',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
  '.ico': 'image/x-icon',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2'
};

// Store for active simulations
const activeSimulations = new Map();

// Serve static files
function serveStatic(filePath, res) {
  const fullPath = path.join(__dirname, filePath);
  
  fs.readFile(fullPath, (err, data) => {
    if (err) {
      res.writeHead(404, { 'Content-Type': 'text/plain' });
      res.end('Not Found');
      return;
    }
    
    const ext = path.extname(filePath);
    const contentType = MIME_TYPES[ext] || 'application/octet-stream';
    res.writeHead(200, { 'Content-Type': contentType });
    res.end(data);
  });
}

// Validate YAML configuration
function validateConfig(yamlContent) {
  return new Promise((resolve, reject) => {
    const tempDir = path.join(__dirname, 'temp');
    if (!fs.existsSync(tempDir)) {
      fs.mkdirSync(tempDir, { recursive: true });
    }
    
    const tempFile = path.join(tempDir, `validate_${Date.now()}.yaml`);
    
    fs.writeFile(tempFile, yamlContent, (err) => {
      if (err) {
        reject(err);
        return;
      }
      
      const process = spawn(SIMULATOR_PATH, ['--config', tempFile, '--dry-run']);
      
      let stdout = '';
      let stderr = '';
      
      process.stdout.on('data', (data) => {
        stdout += data.toString();
      });
      
      process.stderr.on('data', (data) => {
        stderr += data.toString();
      });
      
      process.on('close', (code) => {
        // Clean up temp file
        fs.unlink(tempFile, () => {});
        
        if (code === 0) {
          resolve({ valid: true, message: stdout });
        } else {
          resolve({ valid: false, error: stderr || stdout });
        }
      });
      
      process.on('error', (err) => {
        fs.unlink(tempFile, () => {});
        reject(err);
      });
    });
  });
}

// Run simulation
function runSimulation(yamlContent, options = {}) {
  return new Promise((resolve, reject) => {
    const tempDir = path.join(__dirname, 'temp');
    if (!fs.existsSync(tempDir)) {
      fs.mkdirSync(tempDir, { recursive: true });
    }
    
    const id = randomUUID();
    const configFile = path.join(tempDir, `config_${id}.yaml`);
    const outputFile = path.join(tempDir, `result_${id}.json`);
    
    fs.writeFile(configFile, yamlContent, (err) => {
      if (err) {
        reject(err);
        return;
      }
      
      const args = ['--config', configFile, '--output', outputFile, '--format', 'json'];
      
      if (options.seed) {
        args.push('--seed', options.seed.toString());
      }
      if (options.duration) {
        args.push('--duration', options.duration.toString());
      }
      if (options.rps) {
        args.push('--rps', options.rps.toString());
      }
      
      const simulationProcess = spawn(SIMULATOR_PATH, args);
      
      activeSimulations.set(id, simulationProcess);
      
      let stdout = '';
      let stderr = '';
      
      simulationProcess.stdout.on('data', (data) => {
        stdout += data.toString();
      });
      
      simulationProcess.stderr.on('data', (data) => {
        stderr += data.toString();
      });
      
      simulationProcess.on('close', (code) => {
        activeSimulations.delete(id);
        
        // Clean up config file
        fs.unlink(configFile, () => {});
        
        if (code !== 0) {
          // Clean up output file if it exists
          fs.unlink(outputFile, () => {});
          reject(new Error(stderr || stdout || `Process exited with code ${code}`));
          return;
        }
        
        // Read the output JSON
        fs.readFile(outputFile, 'utf8', (err, data) => {
          // Clean up output file
          fs.unlink(outputFile, () => {});
          
          if (err) {
            reject(err);
            return;
          }
          
          try {
            const results = JSON.parse(data);
            resolve(results);
          } catch (e) {
            reject(new Error('Failed to parse simulation results'));
          }
        });
      });
      
      simulationProcess.on('error', (err) => {
        activeSimulations.delete(id);
        fs.unlink(configFile, () => {});
        fs.unlink(outputFile, () => {});
        reject(err);
      });
    });
  });
}

// Stop simulation
function stopSimulation(id) {
  const process = activeSimulations.get(id);
  if (process) {
    process.kill('SIGTERM');
    activeSimulations.delete(id);
    return true;
  }
  return false;
}

// Parse JSON body from request
function parseBody(req) {
  return new Promise((resolve, reject) => {
    let body = '';
    req.on('data', (chunk) => {
      body += chunk.toString();
    });
    req.on('end', () => {
      try {
        resolve(body);
      } catch (e) {
        reject(e);
      }
    });
    req.on('error', reject);
  });
}

// HTTP Server
const server = http.createServer(async (req, res) => {
  // CORS headers
  res.setHeader('Access-Control-Allow-Origin', '*');
  res.setHeader('Access-Control-Allow-Methods', 'GET, POST, OPTIONS');
  res.setHeader('Access-Control-Allow-Headers', 'Content-Type');
  
  // Handle preflight
  if (req.method === 'OPTIONS') {
    res.writeHead(204);
    res.end();
    return;
  }
  
  const url = new URL(req.url, `http://${HOST}:${PORT}`);
  const pathname = url.pathname;
  
  try {
    // API Routes
    if (pathname === '/api/validate' && req.method === 'POST') {
      const body = await parseBody(req);
      const data = JSON.parse(body);
      const result = await validateConfig(data.yaml);
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify(result));
      return;
    }
    
    if (pathname === '/api/simulate' && req.method === 'POST') {
      const body = await parseBody(req);
      const data = JSON.parse(body);
      const result = await runSimulation(data.yaml, data.options || {});
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify(result));
      return;
    }
    
    if (pathname === '/api/stop' && req.method === 'POST') {
      const body = await parseBody(req);
      const data = JSON.parse(body);
      const stopped = stopSimulation(data.id);
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ stopped }));
      return;
    }
    
    if (pathname === '/api/examples' && req.method === 'GET') {
      const examplesDir = path.join(__dirname, 'examples');
      fs.readdir(examplesDir, (err, files) => {
        if (err) {
          res.writeHead(200, { 'Content-Type': 'application/json' });
          res.end(JSON.stringify([]));
          return;
        }
        
        const examples = files
          .filter(f => f.endsWith('.yaml') || f.endsWith('.yml'))
          .map(f => ({
            name: f.replace(/\.(yaml|yml)$/, ''),
            file: f
          }));
        
        res.writeHead(200, { 'Content-Type': 'application/json' });
        res.end(JSON.stringify(examples));
      });
      return;
    }
    
    if (pathname.startsWith('/api/examples/') && req.method === 'GET') {
      const filename = pathname.replace('/api/examples/', '');
      const examplePath = path.join(__dirname, 'examples', filename);
      
      fs.readFile(examplePath, 'utf8', (err, data) => {
        if (err) {
          res.writeHead(404, { 'Content-Type': 'application/json' });
          res.end(JSON.stringify({ error: 'Example not found' }));
          return;
        }
        res.writeHead(200, { 'Content-Type': 'text/yaml' });
        res.end(data);
      });
      return;
    }
    
    // Static file serving
    if (pathname === '/' || pathname === '/index.html') {
      serveStatic('index.html', res);
      return;
    }
    
    // Try to serve the file as-is
    serveStatic(pathname, res);
    
  } catch (error) {
    console.error('Server error:', error);
    res.writeHead(500, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify({ error: error.message }));
  }
});

// Clean up temp files on startup
const tempDir = path.join(__dirname, 'temp');
if (fs.existsSync(tempDir)) {
  fs.rmSync(tempDir, { recursive: true, force: true });
}

server.listen(PORT, HOST, () => {
  console.log(`
╔═══════════════════════════════════════════════════════════════╗
║     Network Service Simulator - Web Interface                 ║
╠═══════════════════════════════════════════════════════════════╣
║  Server running at: http://${HOST}:${PORT}                        ║
║  API endpoints:                                               ║
║    POST /api/validate  - Validate YAML config                 ║
║    POST /api/simulate  - Run simulation                       ║
║    POST /api/stop      - Stop running simulation              ║
║    GET  /api/examples  - List example configs                 ║
║    GET  /api/examples/:name - Get example config              ║
╚═══════════════════════════════════════════════════════════════╝
  `);
});

// Graceful shutdown
process.on('SIGTERM', () => {
  console.log('Shutting down...');
  // Kill all active simulations
  activeSimulations.forEach((proc, id) => {
    proc.kill('SIGTERM');
  });
  server.close(() => {
    process.exit(0);
  });
});
