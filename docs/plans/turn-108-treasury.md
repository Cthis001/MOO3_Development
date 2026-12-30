# Plan: the treasury's leap on turn 108 (QA, `mid100`)

QA on build 639a41e6, the original's save of turn 100 played on without orders in both games:

| Treasury | Original | Port |
|---|---|---|
| End balance on turn 107 | 370 | 373 |
| Start of turn 108 | 356 | 826 |
| The same, other dice | 316 | 786 |

1. Play QA's saves one turn with many dice and note every change of the treasury.
2. Read what the original does at the step that differs, and check it in the original's own saves.
3. Find what makes the two games differ at that step; correct it with a test.

## Outcome (2026-12-29)

**The money is the Unrest item, not spent.** On turn 107 the empire set 532 AU aside. Its planets' unrest cost 32 to buy off,
27 are lost on the way, and only those 59 leave the treasury. The other 473 stay. It comes out so with each of 12 dice.
Esra II and the military grants have nothing to do with it.

**The original does the same** (`0x679ae0`): it takes off what reached planets, and the loss, not the item. In its own saves
(the long game's turns 30 to 100, KLACKON's 196 to 200, the backups, and QA's) the port's next treasury is the original's to the AU in
535 of 673 cases, and in 60 of those taking the whole item would have been wrong. It was never the other way round. From each of QA's
saves of the original, turns 101 to 113, the port starts the next turn with the original's figure, whatever the dice.

**What differed was the unrest.** From the original's saves of turns 101 to 104 the port gave Urna's planets too little: 0 at Urna III and
VI on turn 102 where the original has 12.05. That is piracy. The player's warships were away on an expedition and the port let
them guard Urna. The money their unrest should have taken went to other planets, and by turn 107 nearly all were calm.
PR 812 (protocol 111, found at Ching) leaves such ships out of the guard.

| 16 dice from the original's turn 101 | Without PR 812 | With it | Original |
|---|---|---|---|
| Treasury leaps by 200 or more on turn 108 | 12 | 2 | no |
| Start of turn 108, those without a leap | 320 to 427 | 311 to 412 | 356 |
| Urna's unrest on turns 103 to 105, one turn from the save | 0 of 7 figures right | 7 of 7 | |

A leap can still come by chance on some turn, as it can in the original.

**Settled since:** on turn 102 Urna's unrest is one point of piracy short with PR 812 too (8.90 for 12.05): a space base at Urna III, five turns in work,
is finished by the military grants in the port, and a building at Urna V in the original. That is chance ([plan](turn-101-military-grants.md)).
