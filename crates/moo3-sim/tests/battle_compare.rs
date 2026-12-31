//! Battle probe: how close the port's space battles come to the
//! original's (plan row 5.11).
//!
//! For every two saves of one game a turn apart (as `autosave_compare`
//! pairs them), the first is loaded, played one turn with no orders, and
//! at every star where a battle may have happened the survivors are set
//! against the next save: each empire's ships there by design, and each
//! planet's bases (`PlnShd01`, `MisBase1`, `BeamBase`, `SpaceBas`). A star
//! counts as a battle star when the port fought there, when two hostile
//! empires stood there in either save, or when a planet there lost a base
//! in the original; only the stars where something changed in either game
//! are printed and counted.
//!
//! It asserts nothing (`parity_floors` does). Run it with
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR=$HOME/MOO3_RE/longrun \
//!   cargo test -p moo3-sim --release --test battle_compare -- --ignored --nocapture
//! ```
//!
//! `MOO3_BATTLE_TURNS=46,47` keeps only pairs starting at those turns
//! (the original's numbering). `MOO3_BATTLE_DICE=8` plays each turn with that
//! many dice and adds up the counts (only the first dice's stars are
//! printed), and `MOO3_BATTLE_PAST=1` by the battle rules until network
//! protocol 54, to compare with; `MOO3_BATTLE_LAST=1` by those until 79, and
//! `MOO3_BATTLE_ROWS=1` by the finding of battles until 101.

#![allow(clippy::unwrap_used)]

mod common;

use common::Counts;

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn battles_against_the_next_save() {
    let saves = common::saves();
    if saves.is_empty() {
        return;
    }
    let only: Option<Vec<u32>> = std::env::var("MOO3_BATTLE_TURNS")
        .ok()
        .map(|v| v.split(',').filter_map(|t| t.trim().parse().ok()).collect());
    let dice: u64 = std::env::var("MOO3_BATTLE_DICE").map_or(1, |v| v.parse().unwrap());
    let past = std::env::var("MOO3_BATTLE_PAST").is_ok();
    let last = std::env::var("MOO3_BATTLE_LAST").is_ok();
    let rows = std::env::var("MOO3_BATTLE_ROWS").is_ok();
    let before_139 = std::env::var("MOO3_BATTLE_COVERS").is_ok();
    let turns = common::each_turn(&saves, &common::config(), |turn| {
        let (mut counts, mut out) = (Counts::default(), Vec::new());
        if only.as_ref().map_or(true, |o| o.contains(&turn.number())) {
            for n in 0..dice {
                let mut played = turn.a.clone();
                played.seed = played.seed.wrapping_add(n);
                let rules = moo3_sim::PastRules {
                    guns_fire_when_ready: past,
                    launches_spare_incoming: past,
                    scouts_attack: past,
                    before_wings: past,
                    fires_at_first_look: past,
                    before_volleys: past,
                    hides_behind_any_planet: past,
                    before_reaches: past,
                    system_ships_first: past,
                    battles_stop_when_decided: past,
                    moons_keep_no_lookout: past,
                    planets_face_north: past,
                    forces_keep_places: past,
                    ways_without_leftovers: past,
                    covers_apart: past || last,
                    covers_before_looks: past || before_139,
                    older_scheduler_rows: past || last || rows,
                    ..Default::default()
                };
                let report = played.advance_by(&[], rules);
                let mut lines = Vec::new();
                common::battles::battles(turn, &played, &report, &mut counts, &mut lines);
                if n == 0 {
                    out = lines;
                }
            }
        }
        (counts, out)
    });
    let mut all = Counts::default();
    for (counts, out) in &turns {
        all.join(counts);
        out.iter().for_each(|l| println!("{l}"));
    }
    let of = |name| all.get(name).0;
    println!(
        "battle stars {}: ships match {}, survivors match {}, bases match {}",
        all.get("battle ships").1,
        of("battle ships"),
        of("battle survivors"),
        of("battle bases")
    );
}
