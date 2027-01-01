# Handoff: an empire that breaks away has what its technologies give in 1.3 (row 10.32), 2026-12-31

## What this thread did

[Plan](../../plans/breakaway-technologies-1.3.md), with what a technology gives and which of it was missing. Network protocol 155.

* In a game of 1.3 the empire a planet founds as it breaks away has the effects of every technology it knows
  (`GameState::found_empire`, `projects::effects_of_known`). They are worked out anew, not copied from the old empire.
* The five Antaran technologies stay with the New Orions: an empire from them does not know them in 1.3. The original does the
  same; our notes had read its call the wrong way round.
* A game of the original's is as it was. 1.3 games begun on protocol 145 to 154 load by `PastRules::breakaways_lack_effects`. An empire
  that broke away in one of them before stays without the effects.

## For the next 1.3 threads

* The kept 1.3 game has one more empire after turn 1, which breaks away from the last one (`rebel` in `crates/moo3-net/tests/saves.rs`).
  Only one region there has people: each region has its own chance to calm down before the planet is asked.
* What a planet makes in the turn it breaks away was made by the old empire and counts for the new one a turn later, so a test
  of the new empire's figures has to play two turns on.

## Left, as leads

Both are parity faults of games of the original's (`self.edition.is_original()`). Both change how such a game goes on, so each needs a
protocol number, a `PastRules` field set in every entry of `ALL`, kept saves, and new lines in `past-battles.txt` and `past-ruins.txt`. No
dice are drawn in either. They can share one number if they are built together. Until then a New Orions breakaway is rare enough that
no kept save has one.

### 1. A breakaway from the New Orions keeps the five Antaran technologies

* **The original.** `0x4adbf0`, which founds the empire, copies what the old one knows (`0x559b70`, each project by `0x55e300`). When the old
  empire is number 0 it then calls `0x55d3c0(new, "AntarX01" to "AntarX05", 0, 0)`. With a state other than 3, `0x55d3c0` writes it to the
  project's `+0x58`, and with its last argument 0 it tells nobody. So the project stays, in state 0: not known, no funding, its
  points still at its cost.
* **The port.** `GameState::found_empire` (`crates/moo3-sim/src/breakaway.rs`) copies `tech` whole. The five are dropped only inside the
  `breakaways_have_effects` block, by `rule.antaran_x` and `parent == NEW_ORIONS`.
* **A fix.** Do it in an original game too, under its own past rule; leave 1.3 as it is. 1.3 sets `project = None`. The original keeps the
  project in state 0 with its points, and that shows if an artifact gives the technology later: `projects::make_available` would
  find it all but done, where a new one starts from nothing. For parity set the state to 0 and keep the rest. `projects::turn` and `open` leave a
  project in state 0 with no funding alone; `ai.rs` asks `project.is_some()` for an artifact's technology, so look at that one.
* **Tests.** `the_antaran_technologies_stay_with_the_new_orions` in `crates/moo3-sim/tests/breakaway_technologies.rs` says what an original
  game does today (`(true, 0)` for the rebels) and has to change. `it_has_the_effects_of_what_it_brings_in_1_3_only` must go on passing.

### 2. A breakaway's ground troops start with the lowest equipment

* **The original.** An empire keeps a record of its best rows (`+0x2d4`, slot `0x3e4`, `0x67dcf0`): armour level `+0`, armour material
  `+4`, shield `+8`, weapon `+0xc`. The constructor (`0x6714a0`) sets it up (`0x59fab0`). Only the end of `0x55ec90` raises it, as a technology that is not
  an `Achieve` one is finished (`InfoGdAL`, `InfoGdAM`, `InfoGdSh`, `InfoGdWp`; set by `0x59fae0`, `0x59fb00`, `0x59fb20`, `0x59fb40`), and only to a
  higher row. `0x4adbf0` calls none of these, so a new empire has row 0 of each until it finishes a better technology of its own.
* **Not checked yet.** This is read from `0x4adbf0` and not seen in a save. `0x676e40` (slot 340, which copies the designs) was not decompiled:
  see that it leaves the record alone. Better still, find the record in a save of the original's with a breakaway (Variaiale, KLACKON game, turns
  196 to 201, `longrun`) and compare it with what that empire knows. The port's save reader does not read the record.
* **The port.** `Research::gear` (`crates/moo3-sim/src/research.rs`) works the rows out from all that is known; `ground::equipment` (`ground.rs`)
  hands them out to battles, bombardment, the AI and the screens. `ground_window.rs` in the client calls `gear` itself.
* **A fix.** The port has to remember what was known at the founding, for example a mark on the empire's research that leaves those
  technologies out of `gear`. That is new state: hashed and stored only when set, so other games keep their hash and their bytes. Games begun from
  the original's saves need it from the save, or every breakaway in them starts with too much. In 1.3 it should stay as it is: such an empire has what
  its technologies give.
* **Tests.** A breakaway in an original game has `Gear::default()`, gets a row when it learns a better one itself, and has all of it in 1.3
  and by the rule before. Real saves with breakaways in ground battles are what `driver.sh parity` could move on.
