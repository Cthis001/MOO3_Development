//! The game's window (plan phase 6).
//!
//! The library half holds everything that does not need a GPU, so it can
//! be tested: the map camera, the scene built from the simulation's state,
//! and the session that queues the player's orders and ends turns. The
//! binary (`main.rs`) opens the window and draws the scene with wgpu.
//!
//! The client only reads [`moo3_sim::GameState`] and sends
//! [`moo3_sim::Command`]s, as a remote machine would: nothing measured
//! from frames or floats ever goes back into the simulation.

pub mod ambassador;
pub mod ambassador_v13;
pub mod amounts;
pub mod assets;
pub mod battle_canvas;
pub mod battle_controls;
pub mod battle_panel;
pub mod battle_view;
pub mod budget_slider;
pub mod camera;
pub mod chat;
pub mod choose_race;
pub mod clips;
pub mod credits;
pub mod cursors;
pub mod design_lists;
pub mod design_panels;
pub mod dev_plans;
pub mod diplomacy_screen;
pub mod double_click;
pub mod dropdown;
pub mod dust;
pub mod encyclopedia;
pub mod end_game;
pub mod fleet_box;
pub mod foreign_matrix;
pub mod formation_window;
pub mod found;
pub mod frame;
pub mod full_screen;
pub mod ground_window;
pub mod held;
pub mod help_text;
pub mod hotkeys;
pub mod image;
pub mod invasion;
pub mod ledger;
pub mod locate;
#[cfg(test)]
mod made_up_yard;
pub mod main_screen;
pub mod masters_box;
pub mod menu;
pub mod missing_words;
pub mod mixer;
pub mod model;
pub mod movie;
pub mod nebula;
pub mod net;
pub mod net_words;
pub mod new_game;
pub mod options;
pub mod orbital;
pub mod orders;
pub mod panel_drag;
pub mod personnel;
pub mod planet_ball;
pub mod planet_screen;
pub mod question;
pub mod race_picks;
pub mod ranks;
pub mod saves;
pub mod scene;
pub mod scheduler;
pub mod school_slider;
pub mod screen;
pub mod scroll_bar;
pub mod search;
pub mod seeds;
pub mod senate_screen;
pub mod session;
pub mod setup;
pub mod siege_globe;
pub mod sitrep;
pub mod slide;
pub mod station;
pub mod swarm;
pub mod system_screen;
pub mod task_force_window;
pub mod thumb;
pub mod turn_titles;
pub mod turning;
pub mod volleys;
pub mod wrecks;

pub use assets::Assets;
pub use camera::Camera;
pub use image::{Image, Placed, Spacing};
pub use scene::{Scene, Shape};
pub use session::Session;
