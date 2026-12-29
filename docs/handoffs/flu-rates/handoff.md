# Handoff: how often planets get FLUs (part of row 7.4), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan and numbers](../../plans/flu-rates.md). Notes and a measuring tool only: no rule, protocol or save change.

* **QA saw FLUs in the original where the port had none** (turn 6: two areas; turn 38: 20 AU of Economic FLU Production). **It is
  chance**: the port's rule is the one in the original's code, and its dice give the same in 1.4% and 2.1% of turns from those saves.
* **The original's saves hold its own count** of the planets that gave labourers each turn. Over 1,275 empire turns 1,169 gave,
  and the port's odds say 1,218: if anything the original gives slightly fewer, within chance.
* Where the labourers go, and the empires' own lists, match over the long game too.

## Left

* Nothing here. QA's note that Tiam II's population cap is 76 against 80 after turn 6 was not looked into: done since in
  [the young colony's figures](../../plans/young-colony-figures.md).

## Traps

* A save of the original holds its dice: the same save played again with the same orders is one sample, not another.
* `Accounts::field_c8` and `field_00[20]` in a save are counts of the turn just played, so set them against the save before.
* The tools are in `crates/moo3-sim/tests/flu_rates.rs`; QA's two saves are in `MOO3_RE/flu/qa`.
