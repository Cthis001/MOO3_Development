# The Orion Senate

Plan item 5.4. The senate is one global object at `0x9593e4`; the
functions that use it are at `0x5c0a00` to `0x5c6500`. The port is in
`crates/moo3-sim/src/senate.rs`, its tables in
`crates/moo3-data/src/rules/senate.rs`.

## Pass 51: seats, votes, bills, laws and the presidency

### Tables (`OrionSenate.txt`, loaded by `0x5c52a0`, by position)

* `OrionProposals`, 13 rows of `0x48` bytes at senate `+0x18`: `ID`
  (`+0x00`), the text columns, then `ProposeMods` (`+0x38`), `SecondMods`
  (`+0x3c`), `VoteMods` (`+0x40`) and `VoteAgainst` (`+0x44`).
* `Orion Senate Laws`, 25 rows of `0x48` bytes at `+0x0c`: `ID`, text,
  `Duration` (`+0x40`, a byte; -1 rolls the dice), `Duration Dice`
  (`+0x41`), `Duration Die Size` (`+0x42`), `Modifiers` (`+0x44`).
* `Punishment Lottery`, 7 values at `+0x1c`: the AI's weights for the
  punishments, in the order of the bits below.
* `VoteParams`: `New Orions` then `Everyone Else`, five numbers each
  (`0x959444` to `0x959468`).

### The senate object

| Offset | Global | What |
|---|---|---|
| `+0x00` | `0x9593e4` | open (set by `0x5c1000`) |
| `+0x08`, `+0x0c` | `0x9593ec`, `0x9593f0` | per empire: seat, votes (8 bytes each) |
| `+0x18`, `+0x1c` | `0x9593fc`, `0x959400` | bills before the senate |
| `+0x24`, `+0x28` | `0x959408`, `0x95940c` | laws in force |
| `+0x2e` | `0x959412` | turns a bill is voted on (3) |
| `+0x34`, `+0x38` | `0x959418`, `0x95941c` | per empire: punishment bits |
| `+0x3c` | `0x959420` | turns until the senate puts a law forward (1 at start) |
| `+0x40` | `0x959424` | election under way; also read by `0x5c0ff0` (see stage 1 below) |
| `+0x48`, `+0x4c` | `0x95942c`, `0x959430` | per empire: its presidential ballot (-1 none); after a count, each leader's share in percent |
| `+0x50` | `0x959434` | president (0, the New Orions, at start) |
| `+0x54` | `0x959438` | turns until the next election (20) |
| `+0x58`, `+0x5c` | | the two members with the most votes |

Seats (`0x5c0c40`; `0x5c0ed0` sets one, `0x5c23f0` the raw value): -1
none, 0 an observer (readmitted), 1 a member, 2 the New Orions. Giving a
seat to an empire that had none (`0x5c0ed0`, senate open) makes contact
(`0x5bd720`, level 1) between it and every empire with a seat. Only seats
above 0 can propose, second and vote (`0x5c1750`).

Punishment bits (`0x918d20`, bit `1 << n`): 0 sanctions, 1 embargo, 2
membership reduction, 3 diplomatic isolation, 4 expulsion, 5 limited war,
6 total war. `0x5c1850` sets one, `0x5c18d0` clears one, `0x5c1950`
clears them all, `0x5c2420` tests one.

### Who sits in it

At galaxy creation (`0x405260`) the New Orions take seat 2. Every other
empire goes by its race's `RaceSenateMember` pick (`_Senate`, byte `+5`
of the race-pick record from `0x6ca730`): 2 yes, 1 no, else a coin toss
on the setup generator (`rng[0, 2) != 0`), for the player's empire as for
any other. The members get seat 1 and go
to the inner group of starting positions, the rest to the outer (see
`galaxy-generation.md`, step 3, which this corrects: the byte is the
senate pick, and every shipped race picks random except the Ithkul,
who pick no). An empire with no home loses its seat. When the game is
made (`0x4c62d0` calls `0x5c1000`), the senate opens: every member makes
contact with every other; the election is 20 turns off, the president is
the New Orions, a law comes forward after one turn and ballots are
empty.

**Whose pick it is** (2026-12-25). The record is the empire's own, not the
race's. For a computer `0x4adaf0` has `0x6c9410` draw a race and make the
record, with every pick the race's row marks `0` or `R` (`0x6cb5c0` writes
`+5`); for a person `0x424280` makes it from the picks on RACE PICKS, which
start at the same ones. The Ithkul's row marks `No`, so no Ithkul empire ever
starts in the Senate, a computer's neither. Until 2026-12-25 the port read the
pick only for an empire changed with CUSTOMIZE, and tossed the coin for the
Ithkul too.

| | Original (8 games' saves) | Port before (240 seeds) | Port now (480 seeds) |
|---|---|---|---|
| The player sits | 5 of 8 | 52% | 53% |
| The Ithkul sit | 0 of 8 | 49% | none |
| Members at the start, with the New Orions | 2 to 7 | 5.5 on average | 5.0 on average |
| Bills on turns 2 to 12, when the player sits | 1, 1, 2 and 5 (QA) | 2.7 on average | 2.2 on average, 1 to 6 or more |

(2 Arm Galaxy, Large, the Psilons and eight computers, no orders. Two of the
original's saves are of later turns, 30 and 196, when seats may have changed.)
A new game with the player outside the Senate is chance, 1 in 2, and so is a
count of bills between 1 and 5: the first is the Senate's own law of turn 1,
and only members are told of any.

The port sets each empire's pick as a game is set up (`start::by_race`), in the
start message a save and a network game keep. A save begun before still starts
as it did.

**The foreign office's ORION SENATE tab** (`0x43bb50`, which builds the
screen): when the player's empire has no seat at all (`0x5c0c40` gives
-1) the tab (`OriSnBtn`, the layout's `OriSBtnR`) is disabled (slot
`+0x8c`) with its words in colour 7 (black, `0x769680`) and given no
click; an observer (0) or member opens it. A remembered senate tab (1)
is set back to DIPLOMACY (0) then. The senate itself is there from the
first turn; an empire whose race did not pick (or lose the coin toss
for) a seat simply has none. In the long-run game (`AutoSave_00100`)
only the New Orions sit, so the tab is greyed for the player, as the
visual QA saw (plan 8.5). The port greys it the same way
(`main_screen::senate_tab_open`).

Every empire's contact pass (`0x67b3b0`) keeps two empires with seats in
contact whatever they have seen. An empire that dies (`0x4ae1b0` calls
`0x5c0670`) loses its seat.

### The senate's turn (`0x5c21e0`)

The first step of the diplomacy turn (`0x5be770`, at the end of ageing
the galaxy), before every relation's turn:

1. **Laws age** (`0x5c2a00`): each law's turns (`+0xa4`) go down by one
   (`0x5c4210`, not below 0); a law at 0 is removed.
2. **Trade** (`0x5c2230`): over every seat above -1, a sanctioned
   empire counts a half, an embargoed one nothing, any other 1. The
   total is squared. Every empire with a seat earns that (half for an
   observer) times the product of its `OSTradAU` modifiers (`0x418440`):
   the whole part to the treasury (slot 276, `+0x9c`) and to `+0x338`
   (slot 304); half of it to this turn's research (slot 307, `+0x110`
   and `+0x13c`).
3. **Votes** (`0x5c27f0`): the New Orions get `Base + PerStar × stars
   in the galaxy + PerSystem × their systems + PerPlanet × their planets
   + PerPop × their population` from their row; every seat-1 member the
   same from `Everyone Else`; everyone else 0. Systems and planets are
   the lengths of the empire's lists (slots 182 and 181), population its
   total (slot 19, kind 1), truncated.
4. **Bills** (`0x5c37c0`): each bill moves on (`0x5c3c50`, below). One
   that fails is deleted (`BillFail`); one that passes takes effect
   (class slot 3, inside `0x5c3c50`), then the bill's own slot 3
   (`0x5c4240`) posts its row's `Start Sitrep` (a law's `LWnnSSIT`, a
   proposal's `OSPxxSRP`, which has no `ReportType` row and is never
   shown but in version 1.3) when the local player has a seat; a law then gets its duration
   (`0x5c4320`) and joins the laws, else it is deleted. The port posts it
   to every seated empire (plan 9.9).
5. **Leaders** (`0x5c2610`): the two seats above 0 with the most votes,
   in slot order, starting from -1. A vote count equal to both leaders'
   is a three-way tie: a roll of 0 to 2 puts that empire in place 0 or 1
   (2 leaves them). When the galaxy keeps rankings (`0x6b9cf0`: a power
   snapshot has been taken), ties go by the places in the last one
   (`0x6ba1b0`, 1 the strongest): placed above the first leader and the
   first above the second, it goes first and the first second; above the
   first and the second above the first, it takes the first's place; above
   the first, the two leaders level, a roll of 0 to 1 picks the place.
   Otherwise placed above the second it takes the second's place; level
   with the first, the roll of 0 to 2 again; else it stays out. Ported
   (`senate::find_leaders`, plan 9.9).
6. **Election**: while one is under way (`+0x40`), count it
   (`0x5c34c0`); else (`0x5c24a0`) with the term at 0 or below start one
   (the ballots are emptied), otherwise take a turn off the term.
7. **A law** (`0x5c25c0`, not during an election): when the countdown is
   below 1, the senate puts a law forward (`0x5c2e80`) and the countdown
   is set to `rng[10, 23)`; otherwise it counts down.

### A bill (`tOrionSenateBill`, `0xb8` bytes, `0x5c3aa0`)

`+0x04` 1 for a proposal, 0 for a law; `+0x10` its id; `+0x18`
proposer and `+0x19` seconder (`0xff` none); `+0x1c` stage; `+0x20` a
vote per empire (2 against, 3 for); `+0xa0`, `+0xa2` the votes for and
against when counted; `+0xa4` a law's turns; `+0xb0` the target empire
(`0xff` none); `+0xb8` a membership proposal's seat or a lifting
proposal's punishment.

Each turn (`0x5c3c50`):

* A bill whose target no longer exists is dropped.
* Stage 0 (a member just proposed it): stage 1, and the target reacts to
  the proposer with the row's `ProposeMods` (rolled with the game's
  generator, `0x418960`, then applied by `0x5bec40` to the target's view
  of the proposer, as any modifier on a relation; the dice are rolled
  even when the two have no relation).
* Stage 1: seconded, stage 2 and `SecondMods` towards the seconder;
  not seconded, it fails, unless an election is under way (`0x5c0ff0`,
  `+0x40`): then it waits at stage 1 and can be seconded the next turn.
  The flag is set on the turn an election opens (step 6), so it is still
  set when the bills move on the turn the election is counted. A total war
  bill of the New Orions that no one seconds marks its target for them
  (`0x638610`); they never propose one.
* Stage 2 and on: the stage goes up; once it is 3 above 2 (three turns
  of voting) the votes are counted: each empire's current votes go to
  the side it voted, and the target reacts to each voter with
  `VoteMods` or `VoteAgainst`. More for than against passes.

Orders (made by `0x5c1d30`, `0x5c1e80`, `0x5c1f80` for the AI; read by
`0x5c1750`, which checks the issuer's seat is above 0):

* `0x25` propose (`0x5c3060`): a bill of the class for the id, at stage
  0, with proposer and target.
* `0x26` second: a bill (found by id and target, `0x5c1280`) at stage 1
  with no seconder.
* `0x27` vote: on a bill past stage 1 or seconded; a later vote replaces
  an earlier one.
* A presidential ballot (`0x5c1600`, from the empire's command slot 1):
  any time; only an election's count reads it.

The senate's own laws (`0x5c2e80`): a random row of the law table; if
that law is not in force, a law bill with no proposer at stage 1 is
added, so a member must second it by the next turn. Laws never have a
target. When the local player has a seat (`0x5c0c40`), it is told:
`BillProposed`, "a new bill ... has been proposed". The port tells every
member.

The senate opens (`0x5c1000`) with the law countdown at 1 and the term
at 20. A new game's first turn has already run when its first save is
made: the turn-1 save holds countdown 0 and term 19, so the original puts
its first law forward in turn 1 and the turn-2 SitRep tells of it. The
port now reads the countdown (`+0x3c`), the election flag (`+0x40`) and
the term (`+0x54`) from a loaded original save. Before that, the port
started them over, and its first law came a turn late (QA v8). Duration (`0x5c4320`): `Duration`, or when it is -1 the sum of
`Duration Dice` rolls of 1 to `Duration Die Size`.

### What passing does (class slot 3)

| Class | Id | Effect on the target |
|---|---|---|
| `tMembershipProposal` | `OSPFLMBR` | seat `+0xb8` (1) |
| `tCommendation` | `OSPCOMND` | all punishments lifted |
| `tCondemnation` | `OSPCONDM` | slot 325 marks it (`+0x348` the turn, `+0x34c` the proposer); nothing found reads the mark |
| `tEconomicSanctions` | `OSPECSAN` | bit 0 |
| `tEconomicEmbargo` | `OSPECEMB` | bit 1 |
| `tMembershipReduction` | `OSPMREDC` (no row) | seat -1 (it looks the seat up and drops the result), bit 2 |
| `tDiplomaticIsolation` | `OSPDIPIS` | bit 3 |
| `tSenateExpulsion` | `OSPEXSEN` | seat -1, bit 4 |
| `tDeclareLimitedWar` | `OSPLIMWR` | bit 5 |
| `tDeclareTotalWar` | `OSPTOTWR` | seat -1, bit 6 |
| `tCeasePunishment` | `OSPCSECS`, `OSPCSECE`, `OSPCSRDC` (no row), `OSPCSLWR`, `OSPCSTWR` | clears its bit; lifting the embargo sets sanctions; lifting the reduction raises the seat (-1 to 0, 0 to 1; the New Orions to 2) |

Only the senate's trade reads sanctions and embargoes; the other bits
are read by the AI and the interface (and copied to the interface's list
by `0x5c1430`).

### Laws in force (`0x5c2a70`)

Run by `0x4ac140`, after the orders and at the start of ageing. For
every empire with a seat and every law whose target it is not: if the
empire does not ignore the law (slot 323, a map at `+0x6b8`), the law's
`Modifiers` are read into an `EvEmpMod` effect; if it ignores it, every
other empire with a seat takes `CasusBel += -5` (tag `IgnorLaw`) against
it. From a casus belli of 0 the damping makes each -5 a -1.

**The modifiers never reach the empire.** The senate calls the effect's
slot 4 (`0x67ebc0`), which only tells the player, and deletes it. The slot
that puts the modifiers on the empire is slot 5 (`0x67ecd0`), which the
random events' step calls (`0x6baf20`). The saves agree: on turns 196 to
200 of the KLACKON game Orion Database Standardization is in force
(`HFofGovt *= 0.95, ManufEff *= 0.98, SPortEff *= 1.05`), and only without
it do the members' Heavy Foot and planets' industry match (original bug
125).

Version 1.3 puts them there (plan row 10.2, `GameState::apply_laws`, right after
the events'): what each law does, and why some entries count another way, is in
[senate-laws-1.3.md](../plans/senate-laws-1.3.md). Had the original called slot 5,
some of its laws would still do nothing or the reverse of their text: no code
compares a tag with `FltMaint`, `OpprCost` or `UnresNBC`, `SpInsert` helps the
member's own spies, and `PolluCln` makes cleaning up cheaper.

Only the interface ignores a law (the law's panel): order `0x28`
(`0x6755d9`) sets the empire's flag for that law, on or off, and asks for
no seat. No computer empire sends it. The flags are in the save (the
empire's `+0x6b8`).

A law carries two years, when it was put forward (`+0xa8`) and when it
came into force (`+0xac`): the game's years a turn (`+0x28`, 1.5 in every
save seen) times the turn, rounded down. The saves' laws of turns 37, 41,
61, 65, 191 and 195 say 55, 61, 91, 97, 286 and 292.

### The election (`0x5c34c0`)

Over the seats above 0: each one's votes count for the leader it chose
(if it chose one of the two), and all of them count in the total. The
ballots are then reset. A leader with more than half the total becomes
president (the first leader checked first); otherwise the president
stays. The shares in percent go to the ballot array for the interface;
the term is set to 20 and the election ends. A president other than the
New Orions is passed to `0x4ae400(president, 2)`: when the game's
victory settings include it, the president wins the game (plan 5.7).

A save does not hold the two leaders. Loading one saved during an election
finds them again (`0x5c1a50` calls `0x5c2610`). The list at the senate's
`+0x48` holds the ballots during an election and the last one's shares
otherwise.

### What the port does

The senate, its seats, votes, trade, bills, laws, punishments, leaders
and elections as above, run first in the diplomacy turn, with the orders
`SenatePropose`, `SenateSecond`, `SenateVote` and `SenateBallot`. Laws
pass, last and lapse, but change nothing, as in the original. Members come from the starting
positions' inner group and make contact at game start.

A loaded save brings the members' votes, the ballots cast in an election
(and its two leaders, found again), the laws' years and the laws each
empire ignores. The order `IgnoreLaw` is the original's `0x28`.

Not ported: a law's `End Sitrep` (each law's turn, `0x5c4210`, not
traced), and the condemnation mark, which nothing found reads.

## The AI in the senate (pass 68)

A computer empire's AI player, after its ministries, runs the foreign
office's senate step (`0x6202b0` calls `0x620620`). In order:

1. **Proposals** (when `0x5c0d00`, which reads `OSMayILB`, lets it):
   for itself, lifting its own punishments (`0x621af0`); for each other
   empire it has met, by the foreign office's view of the relation
   (`0x6210b0`, which also decides its diplomacy messages): a
   commendation, a condemnation, a punishment, or lifting one
   (`0x621a70` to `0x6220a0`), and membership for an empire without a
   seat (`0x621de0`, `OSMembLB`); one is drawn (`0x622180`). The view
   and its messages are ported (pass 69, `diplomacy.md`), the proposals
   in pass 70 (below). The loop runs `0x6210b0` whether or not
   proposals are allowed.
2. **Seconds** (`0x622210`), with a seat above 0. Every bill at stage 1
   that the empire did not propose and wants goes into a weighted list
   (`0x4201c0` mode 0, squared, `"0.2"` of the average) at weight 10,
   then nothing at weight 20; one draw (`0x420760`, the AI stream), and
   order `0x26` for the bill drawn. It wants:
   * a bill about itself unless it goes against it (bill slot 1);
   * a law: a roll of `[0, 100)` of 60 or less;
   * as the New Orions, any proposal but a commendation or lifting a
     punishment whose target is placed first or second in the last power
     snapshot with its power plus a third at least theirs;
   * with no relation with the target, nothing more. Otherwise, a bill
     without a punishment (slot 2 is -1) when the relation is 50 or
     more and its relation with the proposer above 49; a punishment when
     it holds its own sanctions on the target (a kept message of kind 6
     from it, `0x5b2fb0`) and the bill is sanctions, its own embargo
     (kind 8, `0x5b2f20`) and the bill is sanctions or an embargo, or it
     is at war with the target; failing those, when the relation is -80
     or less and its relation with the proposer above 49.
3. **Votes or a ballot** (`0x622840`), with seat 1 or 2.
   * During an election (`0x5c0ff0`), a ballot (`0x5c1670`) for one of
     the two leaders that is the empire itself or holds an alliance with
     it (treaty 22 or 23 in force, `0x5be280`); if both, the one placed
     higher (the second on a tie). No votes on bills that turn.
   * Otherwise, every bill at stages 2 to 6 it has not voted on: for its
     own or one it seconded, against one that goes against it, else a
     draw (order `0x27` with the result) from a list of 0 (wait) at 20,
     or 5 in the last voting turn, and:

| Bill | Entries |
|---|---|
| A law | against 10, abstain (1) 10, for 40 |
| An expulsion, voted by the New Orions | against 20, abstain 10 |
| At war with the target | for 20 if it goes against the target, else against 30 |
| Allied with the target (`0x5be220`: in contact and an alliance in force) | against 30 if it goes against the target, else for 20 |
| The New Orions, the target as above a rival | for if it goes against the target, else against, 20 |
| Relation `a` with the target (200 for itself) above 80 | `a - 70` against a bill against it, else for |
| Exactly 80 | abstain 20 |
| Below 80 | `90 - a` for a bill against it, else against |

Bill slot 1 (goes against the target) is true for condemnation and the
seven punishments; slot 2 is the punishment, -1 for the rest. `+4` is
the bill's class: 0 a law (and the president and punishment bases), 1
membership, 2 commendation, 3 condemnation, 4 a punishment, 5 lifting
one. The vote order stores any value; only for (3) and against (2)
count, and a member with a vote above 0 is not asked again.

**In the port** (`senate_ai.rs`, `ai.rs` `senate`): seconds, votes and
ballots as above, from the empire's AI stream. The vote order now
carries the vote (`vote` 1 abstain, 2 against, 3 for). Proposals are the
next section.

**A bill QA saw seconded in the port only** (2026-12-25, KLACKON turn 200
save: the Devin's isolation of the Trghugu). It is chance. Read again in the
program, the seconds are as above. Of the members only the Kinokovi want it:
they are at war with the Trghugu. The New Orions are at -78 with the target (-80
is needed) and it is no rival; the Hoririosio have not met it; the Muror hold a
treaty with it. One willing member seconds 1 time in 5 (10 squared against 20
squared). None of 26 turn 201 saves of the original has it seconded, but the
computers' messages in them show only about five different sets of dice, and
five misses in a row come up 1 time in 3. The port's turn 200 has one set of
dice.

## The AI's proposals (pass 70)

`0x620620` builds one list for the turn (`0x4201c0` mode 0, squared,
`"0.2"` of the average, the same as the seconds) and walks the empire
ids 0 to 31.

**Whether to propose** (`0x5c0d00`, drawn first, only with a seat above
0): a plain list of yes at (20 + `OSMayILB` added) x `OSMayILB`
multiplied, rounded down, against no at 100 when the New Orions exist
and the empire is not them, plus 2 for every member (seats 1 and 2,
`0x5c0cc0(1)`), 1 for every observer (`0x5c0c60(0)`), and 1 for every
seated empire whose empire slot 93 (`+0x80`, the species family) is 0.

**For itself:** lifting each of its own punishments (`0x621af0`).

**For every other empire in contact**, after the view (`0x6210b0`) picks
its message (`0x621a70`, by the kind sent):

* `Attaboy`: a commendation (`0x621c20`) at 20, unless one about that
  empire is pending (`0x5c1280`).
* `Warning`, `Threat`: a condemnation (`0x621cf0`) at 20, unless one is
  pending or a treaty other than a non-aggression pact is in force.
* `Impose Sanctions` (6), `Increase Sanctions to Embargo` (7), `Declare
  Embargo` (8), `End All Trade Agreements` (9), `End All Treaties` (10)
  and `Declare War` (14): a punishment (`0x6220a0`), isolation, isolation
  (expulsion when the empire has a seat), limited war, sanctions, an
  embargo and total war, unless the empire is already under it, at its
  `Punishment Lottery` weight (`0x5c5210`).
* `End Embargo`, `Ease Embargo`, `End Sanctions`: lifting its
  punishments (`0x621af0`).
* Then membership (`0x621de0`) for an empire without a seat and with no
  membership bill pending: when the proposer is the New Orions and the
  empire is placed first or second (`0x6ba1b0`) with twice its power at
  least theirs, or when the two are allies (`0x5be220`). The weight is a
  roll of 1 to 20 times the proposer's `OSMembLB` multiplier, rounded
  down, times the empire's, rounded down. The bill gives seat 1.

**Lifting** (`0x621af0`): for every punishment bit the empire is under
(`0x5c2e30`), the proposal that ends it (`0x5c1b20`; isolation and
expulsion have none) at (punishment + 1) x 20 when it is the proposer
itself, x 5 when they hold a treaty (x 10 a full alliance, `0x5be280`),
0 at war, x 1 otherwise. No check for one already pending.

**The draw** (`0x622180`): one entry; order `0x25` proposes it
(`0x5c1e50`). Adding an entry of weight 0 does nothing (`0x4201c0` returns
at once), and a draw from a list with nothing in it answers 0
(`0x420760`), which `0x622180` takes as the place of the first candidate.
So when every candidate weighs 0, the first is proposed. Isolation's
`Punishment Lottery` weight is 0, and this is the only way it comes up
(`original-bugs.md`, 121).

The New Orions send no proposals about other empires: `0x6210b0` answers -1
for empire 0.

### What the port does

`senate_ai::may_propose`, `lift`, `about` and `pick`, run from the AI's
`foreign_office` step with its messages, and `SenatePropose` orders.
Empire slot 93 is read as the race's species family, and the place and
power come from the last power snapshot.

### Measured over turns (2026-12-23, row 8.5)

QA's turn-2 save, played to turn 20 with no orders, 50 stream seeds:

| | Before the weight-0 fix | After |
|---|---|---|
| Members' bills, all seeds | 115 | 141 |
| A seed's bills: mean, range | 2.3, 0 to 5 | 2.82, 0 to 7 |
| Seeds with 4 or more | 13 | 18 |
| Seconded | 10 | 12 |
| Passed, voted down | 2, 7 | 4, 7 |
| Isolations | 0 | 28 |

After the fix the bills are 58 commendations, 33 total wars, 28 isolations,
14 condemnations, 5 expulsions and 3 limited wars. The election opens at
turn 21 in every seed.

Few bills are seconded, in the original too: its own saves of turns 30 to
100 hold 8 members' bills, 4 of them isolations and none seconded, and 3 of
4 laws seconded. The port over the same turns (16 seeds) had 17 of 148
seconded. One watched run of the original (turns 2 to 25) had 4 members'
bills in its SitRep lines. That is one sample and says nothing of a rate.

