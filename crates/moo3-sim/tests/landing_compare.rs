//! Landing probe: whether another empire's ships keep a colony task
//! force from landing as they do in the original (plan row 5.11).
//!
//! For every two saves of one game a turn apart (as `autosave_compare`
//! pairs them), each colony task force that has reached the free planet
//! it was sent to settle is listed when another empire's task force or
//! system ships are at that star, with their treaty, the guards at the
//! star before, after the port's turn and in the next save, and whether
//! the planet was settled in the port and in the original. The last line
//! counts every such landing and how many agree.
//!
//! It asserts nothing (`parity_floors` does). Run it with
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR="$HOME/MOO3_RE/longrun;$HOME/MOO3_RE/savegames_backup" \
//!   cargo test -p moo3-sim --release --test landing_compare -- --ignored --nocapture
//! ```

#![allow(clippy::unwrap_used)]

mod common;

use common::Counts;

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn landings_against_the_next_save() {
    let saves = common::saves();
    if saves.is_empty() {
        return;
    }
    let turns = common::each_turn(&saves, &common::config(), |turn| {
        let mut played = turn.a.clone();
        played.advance(&[]);
        let (mut counts, mut out) = (Counts::default(), Vec::new());
        common::landings::landings(turn, &played, &mut counts, &mut out);
        (counts, out)
    });
    let mut all = Counts::default();
    for (counts, out) in &turns {
        all.join(counts);
        out.iter().for_each(|l| println!("{l}"));
    }
    let ((agree, of), (beside, others)) = (all.get("landings"), all.get("landings beside others"));
    println!(
        "landing task forces {of}: agree {agree}; with another empire's ships there {others}: agree {beside}"
    );
}
