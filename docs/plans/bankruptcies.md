# Plan: do empires go bankrupt more often than in the original? (row 7.4)

QA played one game of each to the end (Human, Hard, 2 Arm Galaxy Giant, 8 computers, no orders, auto-run). In the port (build 5df7509f) the
player's empire fell to bankruptcy on turn 183 with -522 AU. In the original it was alive on turn 418 with 21,161 AU. One game each is
a lead, not a finding.

## Steps

1. Read the rule again in the original's program: how deep in debt, for how long, and who checks it.
2. Play many games with QA's set-up in the port to turn 200, with other seeds, and note every fall with its reason, treasury and gross product.
3. Compare treasuries turn by turn with the original's games on cthis's PC, for the player's empire and for computers, with the same set-up.
4. Find bankruptcies among those games of the original, play their last turns in the port and compare the money and the turn of the fall.
5. If the money parts: the first turn and the ledger line, and a fix behind protocol 134. If not: these figures and a test.
6. Plan row, handoff, one pull request.

## Outcome (2026-12-30)

**No. The port's empires go bankrupt as rarely as the original's, by the same rule and on the same turn.** No rule was changed.

**The rule** (`0x677e40`, `0x654780`, `0x4ac190`; [breakaway.md](../reverse-engineering/breakaway.md)). An empire that spends more than it takes, and
owes more than one turn's gross product, is marked as its turn opens. If both still hold when that turn ends, it falls. The port does the same.
So a fall at -522 AU means a gross product under 522 AU, where a healthy empire on turn 180 makes over 100,000: QA's empire had lost its planets before.

**The original's own bankruptcies.** Three of its 22 games without orders (Cluster Small, Hard, 8 computers) end that way. Each was played on
from its last five or so saves in the port, with two dice each:

| Game | Last three turns' treasury (gross product), original | Port, from any earlier save | Fell as turn ended, both |
|---|---|---|---|
| r2_4 | -10 (33), -16 (25), -24 (20) | the same | 75 |
| r2_6 | -9 (38), -16 (31), -25 (24) | the same | 78 |
| r4_3 | -12 (37), -22 (23), -34 (17) | the same | 78 |

In all three the empire was down to its last planet, with people dying, before it owed anything. These figures are now a test
(`the_originals_bankrupt_empires_run_dry_on_the_same_turn`).

**How often.** The same set-up without orders, to turn 81:

| | Games | Bankrupt | In debt at some time after turn 30 |
|---|---|---|---|
| Original | 22 | 3 (14%) | 4 (18%) |
| Port | 66 | 5 (8%) | 9 (14%) |

**The treasury's course.** Treasury as a share of gross product, and empires in debt, computers' empires, all turns:

| Turns | Hard: original, 22 games | Hard: port, 30 | Easy: original, 13 games | Easy: port, 30 |
|---|---|---|---|---|
| 2-20 | 11.0%, in debt 1.6% | 10.1%, 1.9% | 12.5%, 1.5% | 12.2%, 2.0% |
| 21-40 | 10.6%, 0.4% | 10.4%, 1.0% | 10.7%, 1.0% | 10.3%, 1.3% |
| 41-60 | 11.3%, 0.1% | 11.2%, 0.1% | 11.1%, 0.2% | 10.9%, 0.3% |
| 61-80 | 11.7%, 0.1% | 11.7%, 0.3% | 11.6%, 0.1% | 11.4%, 0.1% |
| 81-100 | | | 12.0%, 0.1% | 12.0%, 0.2% |
| 101-120 | | | 12.4%, 0.1% | 12.4%, 0.2% |
| 121-142 | | | 12.5%, 0.2% | 12.7%, 0.2% |

(The share is the middle one.) The auto-run empire in the Easy games: 9.7 to 12.1% in the original, 9.8 to 12.0% in the port, and in neither ever in debt after turn 60.

**QA's own set-up in the port** (Hard, 2 Arm Galaxy Giant, 8 computers, auto-run). 40 games, 31 played to turn 200 and 9 won by somebody before (60 were
planned; the run was stopped there, with 9 more under way and no bankruptcy in those either). No empire went bankrupt, neither the player's nor any of the 320 computers'. The player's empire was lost once, on turn 133,
when its last people died. Three empires born of revolts died out as well. The treasury is 10.5% of gross product at turn 50 for the player (computers 11.2%), 10.6% at 100 (11.9%), 12.2% at
150 (12.6%) and 13.2% at 200 (13.6%), and nobody owed money at any of these turns. So a fall like QA's is rare, below 1 game in 13 with 95% certainty; one of them says nothing about the money.

**Not settled here.** In the Easy games the auto-run empire has fewer people from turn 80 on in the port (a game of the original is above one of the
port's 71 to 78% of the time, about 2 spreads) and perhaps fewer planets (66 to 74%, 1.5 to 1.8). Its gross product and treasury do not
differ beyond chance (0.6 to 1.2 and up to 1.1). It is one of many figures looked at, and 13 games are few. The original has no games of QA's own
set-up but the one.

The tools are the ignored tests of `crates/moo3-sim/tests/whole_games.rs`: `whole_games` writes a `fell` line for each empire that dies, with `MOO3_IDLE=1` for a person
without orders, and `debts_played_on` plays saves in debt on.
