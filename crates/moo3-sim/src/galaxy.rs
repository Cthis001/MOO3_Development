//! Galaxy generation and star systems.

use moo3_core::{GameRng, StarId, Vec2};

/// Settings for generating a new galaxy.
#[derive(Debug, Clone)]
pub struct GalaxyConfig {
    pub star_count: u32,
    /// Galaxy radius in parsecs.
    pub radius: f64,
}

impl Default for GalaxyConfig {
    fn default() -> Self {
        Self {
            star_count: 64,
            radius: 100.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Star {
    pub id: StarId,
    pub position: Vec2,
}

#[derive(Debug, Clone, Default)]
pub struct Galaxy {
    pub stars: Vec<Star>,
}

impl Galaxy {
    /// Scatter stars uniformly across a disc. A placeholder until real
    /// galaxy shapes are designed.
    pub fn generate(config: &GalaxyConfig, rng: &mut GameRng) -> Self {
        let stars = (0..config.star_count)
            .map(|i| {
                let r = config.radius * rng.next_f64().sqrt();
                let theta = rng.range_f64(0.0, std::f64::consts::TAU);
                Star {
                    id: StarId(i),
                    position: Vec2::new(r * theta.cos(), r * theta.sin()),
                }
            })
            .collect();
        Self { stars }
    }

    pub fn star(&self, id: StarId) -> Option<&Star> {
        self.stars.get(id.0 as usize).filter(|s| s.id == id)
    }
}
