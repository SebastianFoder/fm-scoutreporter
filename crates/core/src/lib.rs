//! Scout Reporter's pure logic (port of packages/core): CSV parsing, scoring, FM27 roles and
//! potential, Best XI, squad, staff, scouting and the scan file format. No UI, no I/O: it builds for
//! wasm32 (the website) and native (the desktop app, the reader, tests and benchmarks).
//!
//! Where to start:
//! - [`parser::csv_parser::parse_players_csv`] turns an FM export (any FM language) into rows, and
//!   [`fm27::potential::build_players`] turns rows into [`Player`]s with their projection at PA.
//! - [`fm27::player_scores::fm27_player_scores`] and [`scoring::compute_weighted_average`] score them.
//! - [`best_xi::solver::solve_best_xi`], [`squad::analysis::analyse_squad`] and
//!   [`staff::backroom::pick_backroom`] build line-ups and backrooms.

pub mod attributes;
pub mod best_xi;
pub mod desktop;
pub mod fm27;
pub mod grades;
pub mod parser;
pub mod player;
pub mod position_slots;
pub mod scan;
pub mod scan_scope;
pub mod scoring;
pub mod scouting;
pub mod settings;
pub mod squad;
pub mod staff;
pub mod storage;
pub mod text;
mod text_tables;
pub mod url_params;
pub mod util;
pub mod view_files;
pub mod weights;

pub use attributes::{AttrMap, AttributeGroup, AttributeKey, Attributes};
pub use player::{Player, PlayerAttributes};
pub use scan_scope::ScanScope;
pub use weights::{AttributeWeights, WeightEmphasis, WeightProfile};
