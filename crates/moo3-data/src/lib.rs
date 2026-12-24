//! Loading the original Master of Orion 3 data from a player's install.
//!
//! The rewrite ships no game files. Instead it reads them at runtime from
//! the install the player already owns (for example the GOG release at
//! `C:\GOG Games\Master of Orion 3`).
//!
//! Layers, from the bottom up:
//!
//! * [`mob`]: reader for `.mob` archives, which are plain uncompressed ZIPs.
//! * [`sheet`]: generic parser for the tab-separated "spreadsheet" rule
//!   files. Any of the 86 files parses into tables of rows and cells.
//! * [`modifier`]: parser for the small expression language used inside
//!   cells (`"GndCombt = 3, MeansWar += 2, mPopGrow *= 1.1"`).
//! * [`rules`]: [`RuleSet`] holds every parsed spreadsheet and offers
//!   strongly typed views of the tables the simulation uses so far.
//! * [`ships`]: the premade ship designs (`.shp`) in `Ships.mob`.
//! * [`strings`]: the UTF-16 display-text tables in `wStrings.mob`.
//! * [`assets`]: the asset archives (graphics, fonts, sound) and readers
//!   for their simple formats.
//! * [`layout`]: the screen layouts in `DataTags.mob`.
//! * [`model`]: the 3D models (`.vsx`) in `Objects.mob`.
//! * [`qsm`]: the orbital stations' models (`.QSM`) in `Graphics.mob`.
//! * [`music`]: the music tracks and `.ifl` animation lists.
//! * [`gam`]: the original's saved games (sections, header, empires'
//!   main figures).
//! * [`install`]: finds the files inside an install folder.
//!
//! Nothing here touches a clock, the OS RNG or hash-map iteration order, so
//! loading the same files always gives the same data on every machine. That
//! matters for multiplayer lockstep.

pub mod assets;
pub mod bink;
pub mod error;
pub mod gam;
pub mod install;
pub mod layout;
pub mod mob;
pub mod model;
pub mod modifier;
pub mod music;
pub mod qsm;
pub mod rules;
pub mod sheet;
pub mod ships;
pub mod strings;
pub mod text;

pub use error::{DataError, Result};
pub use install::Install;
pub use mob::MobArchive;
pub use rules::RuleSet;
pub use sheet::{Cell, Row, Spreadsheet, Table};
pub use ships::{ShipDesign, ShipDesigns};
pub use strings::{StringTable, Strings};
