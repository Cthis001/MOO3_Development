# Random events and the power ranking

Plan item 5.6, first part. The port is in `crates/moo3-sim/src/events.rs`,
the tables in `crates/moo3-data/src/rules/events.rs`. The notes are in our
own words; no decompiled code is kept in the repo.

## Pass 53: random events (`0x6baba0`)

### The tables (`0x6ba4c0`, `RandomEvents.txt`)

The `RandomEvents` table is read by column name, a `0x28`-byte record a
row: `Good` (`+0`, must read as 0 or 1), `Deck` (`+4`, 0 to 2, never used
after), `Duration` as `NdS` (`+8` dice, `+0xc` sides, split at the `d`
and read with `atoi`), `LotteryBalls` (`+0x10`), `Class` (`+0x18`, an
8-character tag), `Modifiers` (`+0x20`, with every quote and space taken
out) and `Sitrep`. A row whose `Good`, `Deck`, `Duration`,
`LotteryBalls` or `Class` cell is missing or does not read is left out;
all 48 shipped rows load.

`Frequency` gives turns per event per empire for each value of the game's
"random events" setting (`0x9c711b`, set by the new-game screen's
`06A_`, `06B_`, `06C_` buttons; 1 by default): 20, 10 and 6. `0x6bb040`
copies the row into `0x92c2a8`, keeping 5 when the setting is past the
table. `Misc` gives `pGraphMult` (`0x92c2a0`) and `IFPMult` (`0x92c2a4`,
never read), both 5 unless the table says.

### A turn of events

The aging step (`0x4ac190`) calls `0x6baba0` before the empires' turns.

1. **Events under way**, last first: each runs its effects' slot 4 (with
   its "first turn" flag, which only the reports read; the flag is then
   cleared), loses a turn, and is deleted at none left.
2. **How many new ones** (`0x6bb140`): for each slot in the game a roll of
   `[0, turns per event)`; each 0 is an event.
3. **For each new event**, from the galaxy's generator:
   * the empire: a roll of `[0, players)`, counted along the slots in the
     game;
   * good or bad (`0x6bb0a0`): an empire not in the game gets good luck.
     Otherwise, with `rank` its place in the last power snapshot (1 for
     the strongest), `x = (2 rank - players - 1) x pGraphMult`, `p = 10^8
     / (|x| + 20)` and a roll `r` of `[0, 10^7)`: when `x < 0` the event
     is good if `r < p`, otherwise if `r >= p`. At the middle of the
     table it is even; the leaders mostly get bad events and the
     stragglers good ones;
   * the row: the rows of that luck, walked from the last row down to the
     second (the first row, `DriftingDebris`, can never come), their
     balls summed as they go; a roll of `[0, total)` picks the first
     whose running sum is above it, or the last. No row of that luck
     ends the turn's events;
   * the effect, made by its class (`0x67eac0`, a table of 20 classes at
     `0x9274d8`; an unknown class makes no event, though its rolls were
     made) and reading the row's `Modifiers` (slot 7);
   * the duration: N rolls of `[0, S)` plus 1 each, or just N when S is 1;
   * the target (event slot 3, effects' slot 6 and slot 9): the empire,
     or for planet modifiers one of its planets, a roll of `[0,
     planets)`.
4. Later in the aging step (`0x4ac140`, after the senate's laws) every
   event's effects apply their modifiers (slot 5) for this turn.

So an event lasting one turn applies its modifiers on the turn it
strikes and ends at the start of the next; research and collateral
effects act in step 1, the turn after they strike.

### The classes used

| Class | Effect | What it does |
|---|---|---|
| `EvEmpMod` | `tEmpireModifiersEffect` | Its modifiers on the empire each turn. Modifiers read as comma-separated items, each rolled (`0x418560`: a `(low:high)` range never rolls `high`) |
| `EvPltMod` | `tPlanetModifiersEffect` | Its modifiers on the planet picked when it struck |
| `EvLdrMod` | `tLeaderModifiersEffect` | `M;LeadLuck-=100`: the part after `;` read as modifiers for a leader drawn from the empire's entourage (slot 322, `0x67c450`; nothing when it has none). The leader's slot 25 (`0x68f3c0`) changes its luck, so it is gone as the next turn starts ([leaders.md](leaders.md), "Ageing"). On the first turn the empire is told, with the leader's name as plain text |
| `EvResApp` | `tResearchEffect` | That many times: the empire's projects shown or being researched and not known (`0x55bd10` with an allowance of 5 for the first field), a roll among them, and the pick completes at once (`0x55fdf0`, with the completion bonus if it overran) |
| `EvResSab` | `tResearchSabotageEffect` | The same with an allowance of 1, and the pick costs half as much again (`0x55fd80`) |
| `EvCollat` | `tCollateralDamageEffect` | `strength,class`: one of the empire's planets (a roll), one of its regions (a roll), and the region's collateral damage (region slot 64) with that strength, as in a bombardment |

Region slot 64 (`0x6c0620`) is described in `ground-combat.md`; with no
buildings in the port only its toll on the region's people is ported.
The other classes (sector, system, building, ship, ground unit,
technology and leader effects) are never used by the shipped table and
are not ported.

### Who is rolled for, and who is told (QA item 328)

A dead empire's place in the table is empty (`0x4ae1b0`), and the first loop
of `0x6baba0` counts only the places that are not. So dead empires are not
rolled for, not struck, and not among the `players` of the luck formula. The
port rolled for them until network protocol 61 (`PastRules::
events_strike_the_dead`).

`tEmpireModifiersEffect` (table at `0x927f04`) shares slot 4 with
`tPlanetModifiersEffect` (`0x67ebc0`): on the first turn it posts the row's
report to the unit's owner. The port had taken it for the planets' alone.

Which events come was counted against this code: see "Which events come" in
[random-event-reports.md](../plans/random-event-reports.md). `SysEntStar` is two
rows, on a planet and on an empire, with one text.

### From a save (pass 176)

`EVENTSSV` holds the setting as its turns per event, then each event: the
turns left (`+0x04`), the table row (`+0x08`), the empire's slot (`+0x0c`),
its effects, and the first-turn flag (`+0x1c`). A planet effect's target
keeps the star in its lowest byte and the orbit in the top half of the
next; its high half is left over from memory. An effect that does not have
its row's name came from a planet special, which names its own and leaves
the row at 0. Ported as `original::events`; events under way in one
autosave are there a turn later with a turn less, in the port as in the
original.

### Ported later

The reports are raised since the situation reports' first part, those of
empire modifiers since QA item 328 ([sitreps.md](sitreps.md)). Collateral damage reaches buildings and areas
since pass 95 (`planet_buildings::collateral`, aimed at the event's
class).

## Pass 53: the power ranking (`0x6b9750`)

At the end of the aging step, after diplomacy (and once when the game is
set up, `0x4c62d0`), a `tPowerGraphEntry` snapshot is added to the list
at `[0x9d9148] +0x44`; `0x6b9cf0` returns the newest. Per slot it keeps
the power (`+8`), the place (`+0x108`), the fields' average level
(`+0x128`), the planet count (`+0x148`), the planets' average region
count (`+0x1c8`) and a planet sum (`+0x1e8`). The contact history in the
same function is described in `diplomacy.md`.

**Place** (`0x6ba140`): one more than the number of the 32 slots with
strictly more power (an empty slot has 0).

**Power** (`tEmpire` slot 255, `0x67bf30`), with `PowerGraph.txt`
(`0x6b9ed0`; `PowerGraphMods` into `0x97ee50`, the `UnitValues` `Own`
column into `0x9c5f08`, a missing cell reading as 1):

* people, through a list kept by species and race (planet slot 175,
  `0x695b10`; a region with any unrest, `+0x1c` above 0, is left out).
  Two bugs decide what they count:
  * the list is not emptied between planets, and is added up again after
    each one, so a planet's people count once for it and once for every
    planet after it, in the order the empire came to have them;
  * people whose race number is the empire's own are meant to count
    `RacePopMult` (4), those of its species too `SpeciesPopMult` (2)
    more, and others `NonRacePopMult` (1). But the empire's pair is read
    from its capital (`0x6958a0`) the wrong way round, so its species is
    compared with their race number. Race numbers are an empire's own
    (natives' are 0), so an empire's own people count as others, 1 each.
    Only natives under a Human empire (species 0) count 4. Without a
    capital the pair comes from the empire and is right;
* the fields of the schools `PS`, `EN` and `MC`: their `+0x11` byte (the
  highest level needed), added up. No empire has the `Antar` field in any
  of the saves (0 of 774 empires), so it is left out;
* the treasury over `TreasuryDiv` (100);
* the hull numbers (`0x49f0f0`) of its ships with a mission under 7, in
  task forces and in reserve, ready or waiting (`+0x488`, `+0x49c`,
  `+0x4ac`, counted by slot 112, `0x679470`, and sector slot 78). System
  ships and orbitals are not counted;
* its ground units by type, in forces and in its pool (`+0x3d4`,
  `+0x400`, `+0x42c`): the chain multiplies the running total by each
  type's value instead of each count by its own, `(((((n0 u1 + n1) u2 +
  n2) u3 + n3) u4 + n4) u5 + n6 + n7 + n10) u6` (Infantry to Battleoid,
  then Support);
* how many buildings its planets have with `PlanShld` (times 4), and with
  ` MisBase`, `FireBase` or `FightBas` (times 1): each counts once,
  whatever its value (planet slot 373, `0x6a3790`), on the planet, its
  regions and their areas.

**The fields' average level** (`+0x128`) leaves the lowest field out.

A loaded save's newest entry gives the port its power and places
(`Events::keep_history`); they are not worked out again until a turn is
played.

**Checked (plan 9.35).** Worked out from the original's saves of turns 30
to 100, the port's power is the saved one to the last digit for 738 of 744
empires (the other six are 1 or 2 over), and the place and the average
field level are right for all 744.

The rankings also settle ties in the senate and feed the spies' risk
(`spies.md`).

A game of version 1.3 counts each planet's people once and the empire's own as
its own ([`count-power-right-1.3.md`](../plans/count-power-right-1.3.md)).
