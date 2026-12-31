# Handoff: how often spies sabotage (row 7.4), 2026-12-30

## What this thread did

[Plan and outcome](../../plans/spy-sabotage.md). Protocol 127.

* **Spies wreck buildings as often as in the original.** QA's 18 against 9 lines was chance: over 1,479 turns of the original's own saves the
  player loses 137 buildings there and 139 in the port. Scientists, projects, thefts and frightened citizens agree as well.
* Two rules did differ and are the original's now. An assassin, or a random event of the same kind, strikes one of the target's four
  leaders (luck and ability); it did nothing to the target before. Training Depots, Support Disrupted and Mobilization Center do nothing at all
  in the original ([bug 224](../../original-bugs.md)), so the target is no longer told of them.
* A leader named in "was killed" is plain text in the SitRep, not a link, as in the original.

## Checked

* `spy_reports` over the original's 1,479 turns with the new rules: leaders killed 36 in both, none of the three false reports, the rest as before.
* In the original's saves 35 of 36 leaders named as killed had left in that same save.
* `driver.sh parity`: no figure under its floor. The client's `planet_screen` tests pass.
* New lines in `past-battles.txt` and `past-ruins.txt`, and `rules-127.moo3save`. How many older saves of this PC were loaded is in the pull request.

## Left

* A lead, not looked into: over six Easy games the original's computer spies get into the field a little more often (764 of 1,043 sent, against 719 of
  1,046) and out of prison less often (35 against 53), and in the SitReps fewer of those caught kill themselves. The code of these
  dice was read again and is the same.
* What [the thread before](../planets-build-up/handoff.md) lists under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* The original's saves keep the player's SitRep, so `spy_reports` in `crates/moo3-sim/tests/autosave_compare.rs` counts every kind of
  report against it without running the original. Compare kinds the player suffers; their own spies differ, as the original's games were auto-run.
* `LeaderDied` is told only for a leader whose luck is -5 or more: one who is struck down is told as killed instead.
* Old rules are in `PastRules::leaders_untouched`, true for every build before 127.
* Output and scripts are in `MOO3_RE/sabotage127`.
