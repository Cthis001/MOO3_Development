//! Galaxy generation and star systems.

use moo3_core::{Fixed, GameRng, StableHash, StarId, StateHasher, Vec2};
use moo3_data::rules::galaxy::{GalaxyConfiguration, GalaxyMenu};

/// Settings for generating a new galaxy.
#[derive(Debug, Clone)]
pub struct GalaxyConfig {
    pub star_count: u32,
    /// Galaxy radius in parsecs.
    pub radius: Fixed,
}

impl Default for GalaxyConfig {
    fn default() -> Self {
        Self {
            star_count: 64,
            radius: Fixed::from_int(100),
        }
    }
}

impl GalaxyConfig {
    /// Settings from one of the original game's galaxy shapes
    /// (`GalaxyConfigurations.txt`). Uses its star count and the radius of
    /// its random-sprinkle disc. Arms and the central bulge are not modelled
    /// yet, so the stars are still scattered over a disc.
    ///
    /// `None` for rows that are not a galaxy shape (the star-lane density
    /// rows) or lack a star count.
    pub fn from_original(shape: &GalaxyConfiguration) -> Option<Self> {
        if shape.menu != GalaxyMenu::Shape {
            return None;
        }
        let total = u32::try_from(shape.stars?.total).ok().filter(|&n| n > 0)?;
        let d = &shape.distances;
        let radius = d
            .sprinkle_radius
            .into_iter()
            .chain(d.bulge_radius)
            .max()
            .filter(|&r| r > 0)
            .map_or(Self::default().radius, Fixed::from_int);
        Some(Self {
            star_count: total,
            radius,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Star {
    pub id: StarId,
    pub position: Vec2,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Galaxy {
    pub stars: Vec<Star>,
}

impl Galaxy {
    /// Scatter stars uniformly across a disc. A placeholder until real
    /// galaxy shapes are designed.
    ///
    /// Integer-only (rejection sampling in a square), so every platform
    /// places every star at exactly the same spot.
    pub fn generate(config: &GalaxyConfig, rng: &mut GameRng) -> Self {
        let r = config.radius.abs();
        let r2 = r * r;
        let stars = (0..config.star_count)
            .map(|i| {
                let position = loop {
                    let p = Vec2::new(
                        rng.range_fixed(-r, r + Fixed::from_raw(1)),
                        rng.range_fixed(-r, r + Fixed::from_raw(1)),
                    );
                    if p.distance_squared(Vec2::default()) <= r2 {
                        break p;
                    }
                };
                Star {
                    id: StarId(i),
                    position,
                }
            })
            .collect();
        Self { stars }
    }

    pub fn star(&self, id: StarId) -> Option<&Star> {
        self.stars.get(id.0 as usize).filter(|s| s.id == id)
    }
}

impl StableHash for Star {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.id);
        h.value(&self.position);
    }
}

impl StableHash for Galaxy {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.stars);
    }
}
