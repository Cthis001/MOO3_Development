# Handoff: weapons of a ground battle cost relations in 1.3 (row 10.16), 2027-01-01

**Draft: not merged.** Open: whether the chance goes by the people living on the planet or by those killed, the protocol number, the heavy checks.

## What this thread did

[Plan, with the figures](../../plans/ground-weapons-1.3.md).

* In a game of 1.3 a side that used nuclear, chemical or biological weapons in a ground battle may anger every empire in contact: `ground::anger`,
  by `MoralOutrage` rows 2 to 4, one roll a weapon. Half the chance and half the cost on its own planet.
* A game of the original's is as it was: same hashes, same dice. Earlier 1.3 games load by `PastRules::weapons_anger_nobody`.
* Our notes on `0x5bed30` were wrong: it takes the people who live on the planet, not those killed. Corrected in `ground-combat.md`.
* Between computers it changes next to nothing: about one use a game, nuclear only.

## Before the merge

1. cthis's answer. `ground::CHANCE_BY_PEOPLE_KILLED` is the one line; `people_living_there_count_not_people_killed` in `tests/ground_weapons.rs`
   fails by design when it is true. Then remove the way not taken, and the field of `Used` with it.
2. `PROTOCOL`, `rules-N.moo3save` and `rules-N-v13.moo3save`, a test that an earlier 1.3 game loads, and lines in `past-battles.txt` and
   `past-ruins.txt`. The kept 1.3 game already meets the rule: a side of its first battle draws nuclear weapons. Until then three tests of
   `moo3-net/tests/saves.rs` fail, as they should (`a_changed_rule_or_layout_raises_the_protocol`, and two with "rules 106 have no line").
   Put the number into the comment on `weapons_anger_nobody`.
3. The older saves, `driver.sh parity` and the client's planet screen tests, when it is this row's turn. Then `save-format.md`, the plan row, root `handoff.md`.

## For the next 1.3 threads

* **Dice of its own** (`streams::OUTRAGE`) keep a game the same turn for turn until the rule first acts, so one pair of games shows its effect.
* A test that takes `PastRules::ALL[0]` for a certain build breaks with the next rule: look for the field instead.

## Left, as leads

* `MoralOutrage` has a third column, `SenateBanned`, dearer by half. Nothing in the original reads it. In 1.3 the Senate's bans on
  these weapons act (row 10.2), so it could count there. Not built: cthis has not been asked.
* Nobody is told that the weapons angered anyone; the original has no report for it.
