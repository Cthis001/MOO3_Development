# Plan: an empire that breaks away starts as in the original (rows 7.4, 10.32)

Two parity faults of games of the original's, left as leads by plan row 10.32
([handoff](../handoffs/breakaway-technologies-1.3/handoff.md)). Network protocol 158. Games of 1.3 stay as they are.

## What the original does (checked 2027-01-01)

**Ground equipment.** An empire keeps the best row of four tables (`+0x2d4`: armour level, armour material, shield, weapon).

* The constructor (`0x6714a0`, `0x59fab0`) sets all four to 0. The setters (`0x59fae0`, `0x59fb00`, `0x59fb20`, `0x59fb40`) have one other
  caller, the end of `0x55ec90`, as a technology that is not an `Achieve` one is finished.
* `0x4adbf0`, which founds the empire, calls none of them, and `0x676e40` (slot 340) copies the list of designs (`+0x2cc`, `+0x2d0`) and nothing else.
* The save has the record right behind the designs. The port read it all along, as `field_2dc`.

| Empire that broke away | Saved record | What it knows would give |
|---|---|---|
| Variaiale (KLACKON game, turns 196 to 218) | 0, 0, 0, 0 | 1, 2, 1, 2 |
| Neea (`longrun`), turns 67 to 72 | 0, 0, 0, 0 | 0, 1, 1, 1 |
| Neea, from turn 73, when it knows a better material | 0, 2, 0, 0 | 0, 2, 1, 1 |

No other empire's record differs from what it knows.

**The Antaran technologies.** When the old empire is the New Orions (slot 0), `0x4adbf0` calls `0x55d3c0` with state 0 for each of `AntarX01` to
`AntarX05`. The project stays with its cost and points. `0x55ba30` opens a project that is missing or in state 1, so one in state 0 is left
alone. An artifact (`0x55d5a0`) sets it to 2, with its points still there. Read from the code: no save at hand has such an empire.

## The change

1. `Research::own_gear`: the record, kept only where it differs from what the technologies known give. `Research::gear` gives it
   when it is there, and `projects::learn` raises it. Hashed and stored only when it is there, so no other game's hash or bytes change. Where the two
   are equal they stay equal, for both rise by the same technologies.
2. `GameState::found_empire`, in a game of the original's: an empty record, and for a parent in slot 0 state 0 for the five.
3. A game begun from one of the original's saves takes the record from the save.
4. `ai.rs` asks whether an artifact brought a project: one in state 0 is not that.
5. `PastRules::breakaways_fully_equipped`: all of it as before, founding and loading. Neither way draws dice.

**1.3 is left alone.** That troops never get the armour and weapons their empire knows is plainly a fault, the same missed step as original
bug 130, which 1.3 mends. It goes into [`original-bugs.md`](../original-bugs.md) as a bug of its own.

## Steps

1. Tests first: founding, raising, loading, the past rule, hash and bytes (`crates/moo3-sim/tests/breakaway_technologies.rs`), the record
   in the original's own saves (`crates/moo3-sim/tests/original.rs`), and a game of the build before (`crates/moo3-net/tests/saves.rs`).
2. The rule, `PastRules` and `PROTOCOL` 158.
3. New kept saves, and the lines in `past-battles.txt` and `past-ruins.txt`.
4. The crates' own tests, formatting and clippy. Draft PR.
5. In turn with other threads: the older saves and `driver.sh parity`.
6. Write-ups, bug and plan rows, handoff.
