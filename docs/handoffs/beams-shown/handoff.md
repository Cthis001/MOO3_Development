# Handoff: as many beams in a space battle as the original's (row 8.1), 2026-12-27

Status lives in [`docs/project-plan.md`](../../project-plan.md). The last thread's
notes are in the root [`handoff.md`](../../../handoff.md) (enemy fighters arrive when
the original's do); what it and the handoffs it names list under "Left" still stands,
apart from "a few more beams at once", which is done here.

## What this thread did

[Plan and measurements](../../plans/8.1-beams.md). How the original does it: "Which
shots are shown" in
[`combat-and-columns.md`](../../reverse-engineering/combat-and-columns.md).

* The original does not fire more; it draws more for the same shots. It counts shots
  by the design that fired and the design hit, and each count shows at least one. The
  port counted a whole ring of a task force as one.
* A fighter wing has two counts for each kind in a bay, and every ship or fighter
  destroyed shows all the shots that did it.
* At Tania the port now shows 1328 shots a battle, the original 1379, the port before
  519.
* Only drawing changed. Battles, dice, saves and the network protocol (72) are as they
  were, and 12 battles before and after are the same.

## Left

* When the enemy starts straight east, south or north of Tania the port's fleet is
  gone 5 to 15 seconds sooner than the original's, so the shooting stops sooner. There
  the enemy's big ships fire 200 to 300 shown beams at it (none to 100 in the
  original), and fewer than half as many at our fighters. From the corners the times
  match. That is how the battle goes, not how it is drawn, and it needs its own look:
  losses at Tania match as they are.
* `CombatShip::launches_first` works out which fighter is a bay's first from its
  neighbour in the list, so two alike bays side by side count as one.
* Shots at missiles are not drawn as volleys; the original counts those too. Not
  looked at.
* Ships do not close up after losses.

## The recordings

On the PC with the original, outside the repository in `MOO3_RE/beams81`:

* `s3.jsonl` to `s8.jsonl`: six battles at Tania from the running original, one for
  each seed. Each line is a volley (`v` its time, `a` and `b` who fires at whom,
  `look`, `res` the result bits), the task forces' stacks, or a count of effects.
  The enemy starts north in 4, south in 3 and 7, east in 5 and 6, at a corner in 8.
  `MOO3_RE/arrive81` has the same seeds with the fighters' places.
* `port0.txt` and `port1.txt`: the port's 12 battles before and after the change.
* `once.py PORT.txt s*.jsonl` prints who shoots at whom and from when to when,
  `cmp.py` the counts.
* `runs.py SEEDS` records more. It needs a copy of the original's folder at
  `beams81/orig`, which was deleted to save space; in its `Moo3Prefs.ini` turn the
  movies off and keep the CRLF line ends, or the original starts on a black screen.
* `tac_probe.rs` prints the port's side (`BEAMS=1 HELD=1`, as an example of
  `moo3-headless`).
