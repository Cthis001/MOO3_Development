# Troop transports after a save is opened (row 7.4)

The lead ([Tania](tania-owners.md)): from the original's save of turn 201 the port's Trghugu land on Tania II on turn 203 and
hold it with 12 million people; the original's do not. The original breaks up the transport under way and forms two new
ones, the port lets it fly on. One run of the original, three dice of the port.

## Plan of execution

1. Read what the original does with transports each turn (`0x630560`, `0x6319c0`) in its machine code.
2. Check what is found against more than one save, and against games never loaded, before changing anything. Runs from one
   unchanged save roll the same dice and count once.
3. If it holds, a test that fails without it, then the rule behind a `PastRules` flag with its own `PROTOCOL`.
4. If it does not, change nothing and write that up.
5. Tests, all kept older saves, parity floors, documents, plan row, handoff, pull request.

The first brief was to change only games opened from original saves. Step 2 showed that the rule acts every turn, so
it is an ordinary turn rule. Bug 104 (every fleet looked at again after a load) stays for original saves only.

## Outcome, 2026-12-31: a rule, and a fault of the original's

**What it means to do.** After the attacks are given out, every transport whose target nothing of the empire attacks goes home.

**What it does.** The loop over the transports' targets (`0x630a50`) looks up `[ebp-0x5e]` in the map of attacked stars.
That is not the transport's target. It was last written at `0x6305d7`, by the loop before, which goes over the groups of free
warships by star. So one question decides for all: is the star of the last group, the one with the highest number, under attack?
If so every transport is kept, else every one goes home. With no group the value is what was left on the stack: half an address, as
far as read, so no star it attacks.

A group whose warships were all sent to defend stays on that list (`0x62ff90` does not take it off, `0x630040` does so for attackers).
A target is drawn for it too, and only its transports go there. The port left such a group out.

Most turns this does not show. The military looks only at task forces made since its last orders, so the attackers of
earlier turns are not on its map and new transports go home anyway. It shows when attackers and
transports are both new, and after a load, when every fleet is looked at again.

**Checked against the original's games.** Transports that would have landed that same turn are left out.

| Sample | Original | Old rule | New rule |
|---|---|---|---|
| Unbroken games: new transports with new attackers bound for the same star | 11 of 11 sent home | keeps all 11 | sends all 11 home |
| First turn after a load, 11 saves of 11 games: 21 empire-turns, 26 transports | 1 kept, 25 sent home | right in 2 of 21 | right in 21 of 21 |

The port's figures after a load are the same with each of three dice. The two empire-turns the old rule also gets right:
in `p3_3` turn 101 empire 8 keeps its transport, which both rules say; in `q5` turn 200 nothing of empire 2 attacks star 28, so
both send its transport home. The unbroken sample is every such case in 23 games; their unbroken turns have 1,864 new
transports in all, nearly all with nothing new attacking their star, where both rules send them home.

**One exception.** `p5_3`, turn 222, empire 3: a new transport bound for star 13 is kept with no free warships about. The
stack held a star the empire attacks, or something else is at work. Not traced.

**Tania.** From the save of turn 201 Tania II is empty on turn 203 with each of 6 dice, and the people on all
four planets are the original's to the hundredth that turn. In 2 of the 6 the Trghugu settle there with 1.1 million on turn 206.
