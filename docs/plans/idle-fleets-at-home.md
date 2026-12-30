# Plan: computer fleets that stay at a player's home star without a fight (rows 7.4 and 7.8)

QA, build 366b56f0 (protocol 115): in a new game with 8 computers and no orders, enemies stood at the player's home on 11 turns up to turn
80, on eight of them in a row with "no combat occurred". The original's game of the same set-up had battles there on 5 turns and no such
line. A two-player game showed the same at turn 82. One game each, so chance is not ruled out.

## Steps

1. A measuring test, `crates/moo3-sim/tests/home_visits_compare.rs`: for every turn, the task forces of other empires at each home star, with
   whose they are, how they stand to the owner, their duty, how long they have been there, and what the battle there came to. For the
   original's saves, the port played on from them, and new games of the port.
2. QA's save of turn 80 on the newest main: who is there, why they came and why they do not fight.
3. The 13 saved games of the original against new games of the port (13 against 48), and the original's first turns played on.
4. If stays or fights differ beyond chance: find the step that decides it (sending out, calling home, the mission in the battle), read it in
   the original's program and port it behind protocol 121, the old rule kept in `PastRules`. If not: the figures here and no rule changed.
5. `driver.sh parity`, the client's `planet_screen` tests, old saves, plan row, handoff, one pull request.

## Outcome, 2026-12-30

**The stay is the original's own rule. No rule about it was changed.** One fault was found on the way, in games on auto-run, and is fixed
(`PROTOCOL` 121).

**Why they stay.** A computer empire need not be at war to attack: it is enough that the two fight when they meet (`0x5be180`) and that its
border policy is not a quiet front. A task force sent to attack keeps that duty until its star is taken or nothing is left to attack. Each
turn its side chooses a mission: Assault when it is strong enough for the planet, else Blockade or Intercept. The planet's side chooses
Defend, and those two are called off ("no combat occurred"). QA's fleet of seven at turns 72 to 86 and both fleets of the two-player save do
exactly this on the newest main.

**The original does the same.** `attackers_stay` takes the 3,878 attacking task forces in the saves of 13 games of the original, a turn on:

| Where the attacker stands | Attackers | Still there, original | Still there, port |
|---|---|---|---|
| Star of a computer empire it fights | 1,741 | 1,634 | 1,644 |
| Star of the player | 262 | 251 | 253.6 |
| Home stars of computers | 316 | 304 | 303.2 |
| Home star of the player | 150 | 147 | 148.4 |

The player's home is one game's alone, the only one of the 13 with a long siege there; the computers' homes are seven, in five games. Some of
the original's stand there for 40 to 60 turns. Nine of its fleets attacked a home star with no war (relation Neutral), and three with
no contact.

**How often it is seen.** New games as QA plays them (Human, Hard, Cluster Small, 8 computers, no orders, battles ceded), up to turn 80: 22 of
the original, played by a script, and 96 of the port. The error is that of the mean. Two of the original's games stopped early, at turns 52 and
73, and count for what they had.

| At the player's home star, a game | Original (22) | Port (96) |
|---|---|---|
| Turns with attackers | 21.3 ± 3.6 | 25.8 ± 1.5 |
| of which from an empire that is only Neutral | 14.1 ± 3.6 | 18.6 ± 1.6 |
| of which from one at war | 9.4 ± 3.2 | 6.6 ± 1.3 |
| Turns the home is bombarded | 15.0 ± 3.1 | 13.6 ± 1.5 |
| of which with only Neutral attackers there | 5.9 ± 1.9 | 7.4 ± 1.1 |
| Longest stay of one Neutral fleet, turns | 13.0 ± 3.5 | 16.9 ± 1.5 |
| The longest of all | 45 | 48 |
| Games with no attacker | 3 | 7 |

All within chance. The games of the original had attackers on 0 to 45 turns: seven on 4 or fewer, six on 35 or more. So one game each says
nothing: QA's 11 and 5 turns are at the low end, its 43 at the high end.

**No war is declared by it.** Of 20 empires that came to the player's home as Neutral in the original, one was at war with the player later, by
turn 80; in the port 10 of 97. The others attacked and bombarded, some for 40 turns, and stayed Neutral.

**PR 825 did not change it.** By the rules before it (protocol 117) the same 96 games have attackers on 27.0 ± 1.6 turns.

**The fault under auto-run.** Pairing the missions, which calls a battle off, was done only with a person in the battle. Under auto-run the
original cedes its player's battles (`0x4da610`, `0x475350`), and a ceded battle is paired too. The port took that empire for any other
computer's: it fought every battle, and told the player of none at a planet. The lines about battles, a turn on from each of the original's
saves, with auto-run on (`battle_reports`, 4 dice):

| Line | Original | Port before | Port now | The same line |
|---|---|---|---|---|
| No combat occurred | 203 | 0 | 207.5 | 200.2 |
| System battle lost | 51 | 314.2 | 49.8 | 46.8 |
| System battle won | 51 | 184.2 | 45.2 | 44.0 |
| Planet attacked, won or lost | 51 | 0 | 50.7 | 47.0 |
| Planet defended, won or lost | 59 | 0 | 56.3 | 54.5 |
| Planet without defences, ours or theirs | 118 | 0 | 117.7 | 116.2 |

Also from the code (`0x630d20`): above Medium, computers weigh the player's empire as a target by the difficulty, and that counts under
auto-run too. The port now does so. All the original's games at hand are at Easy, where it changes nothing, so this rests on the code.

**Left.** Six late turns of one game have the original's planet defended and lost where the port says it had no defences: the planet's list
at slot `0x27c` is not read. The port also has 8 draws where the original has 2.
