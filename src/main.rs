use network_service_simulator::config::SimulationConfig;
use network_service_simulator::engine::SimulationEngine;
use std::fs;
use clap::Parser;

#[derive(Parser, Debug)]
#[command(name = "network-service-simulator")]
#[command(about = "A pluggable, topology-aware latency and scaling simulator for distributed systems")]
struct Args {
    #[arg(short, long, help = "Path to configuration YAML file")]
    config: String,
    
    #[arg(short, long, help = "Output file path")]
    output: Option<String>,
    
    #[arg(long, help = "Random seed for reproducibility")]
    seed: Option<u64>,
    
    #[arg(long, help = "Override RPS")]
    rps: Option<f64>,
    
    #[arg(long, help = "Override duration in seconds")]
    duration: Option<u64>,
    
    #[arg(long, help = "Dry run - validate configuration only")]
    dry_run: bool,
    
    #[arg(long, help = "Output format (json, csv, html)", default_value = "json")]
    format: String,
}

fn main() {
    let args = Args::parse();
    
    let config_str = fs::read_to_string(&args.config)
        .expect(&format!("Failed to read configuration file: {}", args.config));
    
    let mut config: SimulationConfig = match SimulationConfig::from_yaml(&config_str) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Configuration error: {}", e);
            std::process::exit(1);
        }
    };
    
    if let Some(rps) = args.rps {
        config.simulator.load.rps = rps;
    }
    
    if let Some(duration) = args.duration {
        config.simulator.load.duration_secs = duration;
    }
    
    if args.dry_run {
        println!("Configuration validated successfully!");
        println!("Simulation would run with:");
        println!("  RPS: {}", config.simulator.load.rps);
        println!("  Duration: {} seconds", config.simulator.load.duration_secs);
        println!("  Components: {}", config.topology.components.len());
        return;
    }
    
    println!("Starting Network Service Simulator");
    println!("=================================");
    println!("RPS: {}", config.simulator.load.rps);
    println!("Duration: {} seconds", config.simulator.load.duration_secs);
    println!("Components: {}", config.topology.components.len());
    println!();
    
    let mut engine = SimulationEngine::new(config, args.seed);
    let metrics = engine.run();
    
    println!("\nSimulation Complete!");
    println!("====================");
    println!("Wall clock time: {:.2} seconds", metrics.wall_clock_duration_secs);
    println!("Total requests: {}", metrics.total_requests);
    println!("Successful: {}", metrics.successful_requests);
    println!("Failed: {}", metrics.failed_requests);
    
    if metrics.total_requests > 0 {
        let error_rate = metrics.failed_requests as f64 / metrics.total_requests as f64 * 100.0;
        println!("Error rate: {:.2}%", error_rate);
    }
    
    println!("\nLatency Percentiles:");
    println!("  p50: {:.2} ms", metrics.latency_percentiles.p50);
    println!("  p90: {:.2} ms", metrics.latency_percentiles.p90);
    println!("  p95: {:.2} ms", metrics.latency_percentiles.p95);
    println!("  p99: {:.2} ms", metrics.latency_percentiles.p99);
    println!("  p99.9: {:.2} ms", metrics.latency_percentiles.p999);
    println!("  Mean: {:.2} ms", metrics.mean_latency_ms);
    println!("  Max: {:.2} ms", metrics.max_latency_ms);
    
    println!("\nPod Scaling:");
    println!("  Min pods observed: {}", metrics.min_pods_observed);
    println!("  Max pods observed: {}", metrics.max_pods_observed);
    println!("  Mean pods: {:.2}", metrics.mean_pods);
    println!("  Scale up events: {}", metrics.scale_up_events);
    println!("  Scale down events: {}", metrics.scale_down_events);
    
    if !metrics.component_metrics.is_empty() {
        println!("\nComponent Metrics:");
        for (component_id, comp_metrics) in &metrics.component_metrics {
            println!("  {}:", component_id);
            println!("    Total calls: {}", comp_metrics.total_calls);
            println!("    Mean latency: {:.2} ms", comp_metrics.mean_latency_ms);
            println!("    p99 latency: {:.2} ms", comp_metrics.p99_latency_ms);
            if comp_metrics.error_count > 0 {
                println!("    Errors: {}", comp_metrics.error_count);
            }
        }
    }
    
    if let Some(output_path) = args.output {
        let output_json = serde_json::to_string_pretty(&metrics)
            .expect("Failed to serialize metrics");
        
        fs::write(&output_path, output_json)
            .expect(&format!("Failed to write output to {}", output_path));
        
        println!("\nResults written to: {}", output_path);
    }
}
