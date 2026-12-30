# Plan: five battles that come out otherwise in the long game (row 9.99)

2026-12-29. In the long game's saves (`MOO3_RE/longrun`), one turn played from each and set against the next save, five planets
[were left over](ching-revolts.md) that a battle seemed to strike in one game and not in the other: Sol and Werawaug on turn 37, Proxima 46,
Barnard 59, Ladon 95. Goal: say for each whether it is chance or a rule, and port the rule.

## Plan

1. For each: owners, people, troops, ships and their orders before the turn, after it in the port, and in the next save.
2. Play the turn with 300 other dice and see how often the original's outcome comes.
3. Where it never does, read the original's program; port the rule with protocol 112, older games keeping the old one.
4. Parity floors, notes, handoff, merge on green.

## Outcome

No planet has another owner in either game: "struck" (a planet hit this turn) is what differs. Three are chance and not battles
at all; two share one rule the port had wrong.

| Star, turn | What it is | The original's outcome in the port |
|---|---|---|
| Sol, 37 | A random event such as an earthquake; no enemy there | Each of the three planets struck in 43 to 46 of 300 dice; the next save exactly, people and ships too, in 23 |
| Werawaug, 37 | The same empire's, the same turn: the port's dice had an earthquake there | Not struck in 261 of 300 |
| Ladon, 95 | An earthquake; no enemy there | Each of the seven struck in 10 to 25 of 300, the original's in 11; the next save exactly in 5 |
| Proxima, 46 | The New Orions' punishment strike | One of the three struck in 299 of 300, the original's in 77; which one is dice (struck in about half before) |
| Barnard, 59 | A strike of theirs on its way to Ching | The next save exactly in 299 of 300 (never struck in 60 before) |

**The rule** (`0x637080` for empire 0, called for every won assault by `0x475bd0`). The New Orions bombard the planet of a battle they won:

* when they are at war with the empire their first task force there was sent against, **wherever the planet is**. The port did it only at the
  star they were sent to, so a strike held up on its way won its battle and did nothing;
* or when it is the very planet they were sent to and still that empire's.

At that planet the strike is over: its ships go home **at once** (`0x5a6e10` calls `0x49c460` itself), not a turn later. And the battle
is fought at the planet they were sent to; the port took the first of that empire's at the star, and so met its unbroken bases at the other.

In the port the strike is now a branch of `bombardment::phase` like any computer's step (`Place::strike`), and
`military_ai::smackdown_arrival` only breaks up a strike with no planet left to strike. `PastRules::strikes_at_target_only` keeps the old rule.

## Left

(Settled since: [the even battle at Ching](ching-even-battle.md).) **Ching on turns 92 and 93**, the battle the port adds. Not this rule, and not chance: empires 6 and 7 meet there with even
forces (hull 864 and 765). In the original 6 loses nothing and wins on both turns; in the port 7 wins in 60 of 60 dice, stays, and then takes
on and bombards Ching II. Why the port's battle turns out the other way was not looked into. Three ships against four, away from the planets:
`SysLcrCar196`, `StrDesSR113`, `StrLcrCar147` against `StrDesSR140`, two `StrFriPtD157`, `StrLcrLR183`.
