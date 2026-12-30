# Handoff: the titles while a turn is worked out (row 7.14), 2026-12-29

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/turn-titles.md); what the original does and for how long is in
[ui-layouts.md](../../reverse-engineering/ui-layouts.md), "The titles of a turn". Client only: no turn rule, no message, `PROTOCOL` stays.

* From END TURN the port shows the original's titles in its order: Processing Turn..., Empire Turn Commands, Receiving Command Keys,
  Space Combat, Resolving Remaining Space Combats, Space Bombardment, Waiting for Empires, Ground Combat, Aging Galaxy, with the
  empire's name and "Remaining computer empires" (`turn_titles.rs`).
* **No turn is longer for it.** The port plays the turn at once, so the titles share the 0.8 seconds its one panel had.
* "Resolving Remaining ..." pulses, as its layout says; it stood still before.

## Checked

* All client tests, clippy and formatting pass. New tests: the titles' order and lengths, and texts that pulse by their place.
* Filmed at 800x600 against films of the original: turn 100 shows all nine titles in the original's order, and the map is back in
  0.92 s (1.19 s in a film of the build before). Turn 1 has no "Resolving", as in the original. KLACKON turn 200: the first titles,
  the scheduler, then after CEDE CONTROL the last ones and the SitRep.
* "Remaining computer empires" counts the New Orions, as the original does: 10 at turn 100, where QA's film has 9 or 10.
* Not tried in a window: network games, auto-run, and the end of a ground combat phase.

## Left

* The titles are not the port's own steps: it has no such steps to show, and the last ones come when the turn is already played.
* After the ground combat phase the map comes at once, with no title, where the original has Ground Combat and Aging Galaxy for a moment.
* A network game says "Empire Turn Commands" until everyone's orders are in, then goes to its battles or the map. The original goes
  through the same titles there.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Two texts can pulse on one screen, but all go by one figure (`Assets::pulse`): the treasury waits while the planet picture is up.
* `MOO3_RE/turntitles`: `film.py` films the original's window and reads its wait tag from memory (`0x97edd8`), `pfilm.py` films the port's.
