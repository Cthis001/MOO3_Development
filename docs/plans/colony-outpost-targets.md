# Colony and outpost target lists (8.10)

In the original, Send Colony Ship and Send Outpost Ship on the Planets tab
switch a planet on and off the empire's target list, and the military sends
ships there later, even when none is free now. The port sends the first idle
colony task force at once, or does nothing.

Goal: the lists, the military's sending, and the two buttons, as the
original's; the same on every machine of a network game.

## What the original does (read in `moo3.exe`, not watched in play)

* Two lists on the empire's military: colony `+0x1dc`, outposts `+0x1e8`. An
  entry is a planet and a byte.
  * Colony byte: how much of the settlers wanted is covered, in percent
    (meant to stop at 250, but it wraps past 255); below 100 more are wanted. Adding starts it from the empire's
    people there and colony ships on their way.
  * Outpost byte: 0 wanted, 1 served. Adding starts it at 1 when any outpost
    is there or an outpost ship is on its way.
* Orders (`0x674c30`): 66 adds a colony target, 67 sets its percent, 68
  removes it; 69, 70 and 71 the same for outposts. Order 36 (migration target)
  runs on into 67 and sets that planet's percent to 0 (an original fault).
* A planet may be on both lists. Taking one off calls no ship back.
* Each turn (`0x626900`), before the AI's own list:
  1. `0x626980` drops entries: owned planets from both, and planets with the
     empire's own outpost from the outposts.
  2. `0x626ad0`, `0x626fa0`: at a listed planet's own star, the empire's
     system ships with the right pods and no target, then its task forces with
     no mission and the right pods, are sent to it (orders 65, 73).
  3. `0x6274c0`, `0x627e30`: each free ship with the right pods becomes a task
     force and goes. The target is drawn (`0x625a70`, `0x626210`) by the
     planet's worth among entries still wanted and in reach, first from stars
     where the empire has no populated system, else from its own. Ships go
     until the percent reaches 100; an outpost gets one.
* A person's lists work with the Colonization policy off, and do not ask
  whether the empire may settle yet. With it on, the lists come before the
  AI's draw, which skips planets on the colony list.
* A task force disbanded or given other orders gives its share back
  (`0x49bfa0`). A destroyed one opens its outpost target again but gives
  nothing back for a colony; a blocked one still counts as sent. A colony ship that fails to settle clears both entries, a
  failed outpost its own (`0x49aef0`).
* Saves keep both right after the AI's targets: `marks[0]` colony, `marks[1]`
  outposts, `field_07` the byte. All 100 saves at hand have both empty.

## Steps

1. **Settle what is open.** Where new entries go; what `0x69d3a0` belongs to;
   an empire's death; the exact percent sum; whether the free outpost ships
   (`+0x29c`) are really counted only once, since that would stop later
   outpost ships going at all.
2. **Sim, tests first.** Both lists on `Empire`, hashed only when not empty so
   other games hash as before. Two orders, add or remove a colony or outpost
   target, checked for the issuer and the planet. The clean-up, re-aiming and
   sending in `ai.rs` beside `settle`, drawing nothing from the AI stream when
   the lists are empty. Shares given back wherever a task force's target ends.
3. **Saves and network.** Command encoding, original-save import, the next
   free save version, protocol and command tags at merge time.
4. **Client**, after the Planets tab fix merges. The two buttons toggle the
   lists, counting orders queued this turn; when a button is active stays that
   fix's rule.
5. **Prove it.** Tests: ship built later goes; none idle now; several ships
   until 100; one outpost ship; removal keeps a ship going; a lost
   outpost ship is replaced, a lost colony ship is not; owned planet dropped; two machines agree; save round trip; golden
   hashes unchanged. Then format, clippy, tests of the crates changed, soak.
6. **Record.** `ai.md` (its claim that 66 and 68 fill both lists is wrong),
   `function-verdicts.tsv`, `original-bugs.md`, the plan row, `handoff.md`.

## Changed on the way

* The percent has no working cap: it wraps past 255 (original-bugs).
* The star system screen's two buttons share the lists, so they were done too,
  as were the marks on the Planets tab's lines.
* Nothing was compared with the running original; the saves at hand have no
  target to compare with.
