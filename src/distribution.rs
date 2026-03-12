use rand::Rng;
use rand_distr::{Distribution as RandDistribution, Normal, LogNormal, Exp, Uniform as RandUniform};
use serde::{Deserialize, Serialize};
use crate::error::ConfigError;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "PascalCase")]
pub enum Distribution {
    Fixed { value: f64 },
    Uniform {
        min: f64,
        max: f64,
    },
    Normal {
        mean: f64,
        std_dev: f64,
    },
    LogNormal {
        mu: f64,
        sigma: f64,
    },
    Exponential {
        rate: f64,
    },
    Bimodal {
        mode1: Mode,
        mode2: Mode,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Mode {
    pub mean: f64,
    pub std_dev: f64,
    pub weight: f64,
}

impl Distribution {
    pub fn validate(&self) -> Result<(), ConfigError> {
        match self {
            Distribution::Fixed { .. } => Ok(()),
            Distribution::Uniform { min, max } => {
                if max <= min {
                    Err(ConfigError::InvalidDistribution {
                        distribution: "Uniform".to_string(),
                        message: format!("max ({}) must be greater than min ({})", max, min),
                    })
                } else {
                    Ok(())
                }
            }
            Distribution::Normal { std_dev, .. } => {
                if *std_dev < 0.0 {
                    Err(ConfigError::InvalidDistribution {
                        distribution: "Normal".to_string(),
                        message: "std_dev must be non-negative".to_string(),
                    })
                } else {
                    Ok(())
                }
            }
            Distribution::LogNormal { sigma, .. } => {
                if *sigma <= 0.0 {
                    Err(ConfigError::InvalidDistribution {
                        distribution: "LogNormal".to_string(),
                        message: "sigma must be positive".to_string(),
                    })
                } else {
                    Ok(())
                }
            }
            Distribution::Exponential { rate } => {
                if *rate <= 0.0 {
                    Err(ConfigError::InvalidDistribution {
                        distribution: "Exponential".to_string(),
                        message: "rate must be positive".to_string(),
                    })
                } else {
                    Ok(())
                }
            }
            Distribution::Bimodal { mode1, mode2 } => {
                let total_weight = mode1.weight + mode2.weight;
                if (total_weight - 1.0).abs() > 1e-6 {
                    return Err(ConfigError::InvalidDistribution {
                        distribution: "Bimodal".to_string(),
                        message: format!("weights must sum to 1.0, got {}", total_weight),
                    });
                }
                if mode1.std_dev < 0.0 || mode2.std_dev < 0.0 {
                    return Err(ConfigError::InvalidDistribution {
                        distribution: "Bimodal".to_string(),
                        message: "std_dev values must be non-negative".to_string(),
                    });
                }
                Ok(())
            }
        }
    }

    pub fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> f64 {
        match self {
            Distribution::Fixed { value } => *value,
            Distribution::Uniform { min, max } => {
                rng.gen_range(*min..*max)
            }
            Distribution::Normal { mean, std_dev } => {
                if *std_dev == 0.0 {
                    *mean
                } else {
                    let normal = Normal::new(*mean, *std_dev).unwrap();
                    normal.sample(rng)
                }
            }
            Distribution::LogNormal { mu, sigma } => {
                let log_normal = LogNormal::new(*mu, *sigma).unwrap();
                log_normal.sample(rng)
            }
            Distribution::Exponential { rate } => {
                let exp = Exp::new(*rate).unwrap();
                exp.sample(rng)
            }
            Distribution::Bimodal { mode1, mode2 } => {
                let choice: f64 = rng.gen();
                if choice < mode1.weight {
                    let normal = Normal::new(mode1.mean, mode1.std_dev).unwrap();
                    normal.sample(rng)
                } else {
                    let normal = Normal::new(mode2.mean, mode2.std_dev).unwrap();
                    normal.sample(rng)
                }
            }
        }
    }

    pub fn min_value(&self) -> f64 {
        match self {
            Distribution::Fixed { value } => *value,
            Distribution::Uniform { min, .. } => *min,
            Distribution::Normal { .. } => f64::NEG_INFINITY,
            Distribution::LogNormal { .. } => 0.0,
            Distribution::Exponential { .. } => 0.0,
            Distribution::Bimodal { mode1, mode2 } => {
                mode1.mean.min(mode2.mean)
            }
        }
    }

    pub fn max_value(&self) -> f64 {
        match self {
            Distribution::Fixed { value } => *value,
            Distribution::Uniform { max, .. } => *max,
            Distribution::Normal { .. } => f64::INFINITY,
            Distribution::LogNormal { .. } => f64::INFINITY,
            Distribution::Exponential { .. } => f64::INFINITY,
            Distribution::Bimodal { mode1, mode2 } => {
                mode1.mean.max(mode2.mean)
            }
        }
    }

    pub fn mean(&self) -> f64 {
        match self {
            Distribution::Fixed { value } => *value,
            Distribution::Uniform { min, max } => (min + max) / 2.0,
            Distribution::Normal { mean, .. } => *mean,
            Distribution::LogNormal { mu, sigma } => (mu + sigma * sigma / 2.0).exp(),
            Distribution::Exponential { rate } => 1.0 / rate,
            Distribution::Bimodal { mode1, mode2 } => {
                mode1.mean * mode1.weight + mode2.mean * mode2.weight
            }
        }
    }
}

impl Default for Distribution {
    fn default() -> Self {
        Distribution::Fixed { value: 0.0 }
    }
}
