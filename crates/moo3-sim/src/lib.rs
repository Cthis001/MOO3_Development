//! The game simulation.
//!
//! Everything that decides what happens in a game lives here and runs
//! without a window. A frontend (whatever graphics library is eventually
//! chosen) reads [`GameState`] to draw it and submits [`CommandBuffer`]s
//! back; it never mutates the state directly.
//!
//! The simulation is deterministic: the same seed and the same commands give
//! bit-identical states on every platform. The rules that keep it so are in
//! `docs/design/multiplayer-protocol.md`.

pub mod ai;
pub mod antarans;
pub mod battle;
pub mod battle_map;
pub mod battle_missions;
pub mod battle_orders;
mod battle_ways;
pub mod blockade;
pub mod bombardment;
pub mod breakaway;
pub mod budget;
pub mod building;
pub mod capital;
pub mod classes;
pub mod colonize;
pub mod combat;
pub mod command;
pub mod demolition;
pub mod designer;
pub mod destroy;
pub mod desync;
pub mod diplomacy;
pub mod economy;
pub mod edition;
pub mod empire;
pub mod events;
pub mod exchange;
pub mod film;
pub mod finance_ai;
pub mod fleet;
pub mod fog;
pub mod force_cuts;
pub mod foreign_ai;
pub mod frontier;
pub mod galaxy;
pub mod gifts;
pub mod given_planets;
pub mod gov_areas;
pub mod government;
pub mod governor;
pub mod ground;
pub mod guardian;
pub mod harvesters;
pub mod homeworld;
pub mod improvements;
pub mod labour;
pub mod lanes;
pub mod leaders;
pub mod local_defence;
pub mod masters_notes;
pub mod migration;
pub mod military_ai;
mod military_grants;
pub mod modifiers;
pub mod names;
pub mod offers;
pub mod original;
pub mod piracy;
pub mod planet_buildings;
pub mod planet_combat;
pub mod planet_value;
pub mod pollution;
pub mod population;
pub mod presence;
pub mod projects;
pub mod radio;
pub mod reports;
pub mod research;
pub mod research_requests;
pub mod scrapping;
pub mod senate;
pub mod senate_ai;
pub mod settling;
pub mod shared;
pub mod sharing;
pub mod shipyard;
pub mod sight;
mod snapshot;
pub mod spaceports;
pub mod specials;
pub mod spending;
pub mod spending_ai;
pub mod spies;
pub mod staging;
pub mod start;
pub mod state;
pub mod system;
pub mod targets;
pub mod terraform;
pub mod trade_stars;
pub mod travel;
pub mod upkeep;
pub mod victory;
pub mod zoning;

pub use command::{Command, CommandBuffer, Issuer};
pub use edition::Edition;
pub use empire::{Controller, Empire, EmpireSetup};
pub use fleet::{FleetRules, Fleets};
pub use galaxy::{Galaxy, GalaxyConfig, Star, StarKind};
pub use homeworld::RaceRules;
pub use lanes::{Lane, LaneConfig};
pub use start::{StartPreference, Starts};
pub use state::{
    GameState, PastRules, Phase, Rejected, Rejection, Skip, Starved, StateHash, TurnReport,
};
pub use system::{StarMass, StarSystem};
