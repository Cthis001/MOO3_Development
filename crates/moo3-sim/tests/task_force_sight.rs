//! Sight probe: which empires see each task force, in the port and in the
//! original's saves (plan row 7.14).
//!
//! The original keeps a bit for each empire that sees a task force (task force
//! `+0x1c`), set by the scan at the end of the turn. For every save this works
//! out what each empire's scan would reach in the port and sets it against
//! those bits. The scan ran before the turn's last steps, so where an empire
//! explored or settled a star later in the same turn the port sees more here;
//! in its own turns it scans when the original does.
//!
//! It asserts nothing. Run it with
//!
//! ```text
//! MOO3_INSTALL_DIR=... MOO3_COMPARE_DIR="$HOME/MOO3_RE/longrun" \
//!   cargo test -p moo3-sim --release --test task_force_sight -- --ignored --nocapture
//! ```

#![allow(clippy::unwrap_used)]

mod common;

use common::Counts;
use moo3_sim::sight;

#[test]
#[ignore = "measuring tool: needs MOO3_INSTALL_DIR with autosaves; run with --ignored --nocapture"]
fn sight_against_the_saved_bits() {
    let saves = common::saves();
    let config = common::config();
    let mut all = Counts::default();
    for path in &saves {
        let state = common::load(path, &config);
        let name = path.display().to_string();
        for e in &state.empires {
            let now = sight::of_empire(&state, e.id, false);
            for (tf, bits) in state.fleets.task_forces.iter().zip(&state.fleets.seen) {
                if tf.owner == e.id || !tf.active() {
                    continue;
                }
                let original = bits >> e.id.0 & 1 != 0;
                let port = now.sees(tf, sight::cloaked(&state, tf));
                let place = if tf.travel.is_some() { "lane" } else { "star" };
                let what = if original { "seen" } else { "not seen" };
                all.count(&format!("at a {place}, {what}"), original == port);
                if original != port {
                    let (star, to) = (tf.star.0, tf.travel.map(|l| l.to.0));
                    println!(
                        "{name} turn {}: empire {} and {} of empire {} at star {star} to {to:?}: original {original}, port {port}",
                        state.turn + 1, e.id.0, tf.name, tf.owner.0
                    );
                }
            }
        }
    }
    for (what, (same, of)) in &all.0 {
        println!("{what}: {same} of {of} agree");
    }
}
