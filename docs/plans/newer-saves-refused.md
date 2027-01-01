# Plan: a save from a newer version is refused at once (row 7.1)

A build that gets a save of a later one tries the last turn by every older build's rules, then plays the game from its start by each of them,
before it says "COULD NOT LOAD THAT GAME". Measured on the Windows PC: half a minute for a turn 60 game, about 27 minutes for a turn 341
one. Builds already out stay so. Since #908 a save notes how many entries `PastRules::ALL` had in the build that played its last turn, so
a build can see that it knows too few.

## What the note can and cannot tell

* It counts rule entries, not protocols. A number never used (165) or used for messages alone (164) changes nothing.
* A higher count does not mean that the save cannot open: the newer rules need not have changed its last turn. So that turn is played first.
* A branch's number given up, and taken by another rule since, is the same count here: the save is not newer, and opens or stops as today.
* **What is left:** the last turn comes out by an older rule and not by today's, though the count is higher. That takes a build of a branch that
  had several new rules and lacked some of main's, or a newer build that took a rule back. Only trying every rule finds
  out, which is the long wait. So the window refuses such a save, and `moo3-client --load` and `moo3-headless --load` still try everything.
* Where this build cannot read the stored state, every turn would have to be played to know. A state has a new layout when it holds something
  new, which its hash nearly always covers too, so the turns would not fit either. The window refuses, `--load` tries.

## Steps

1. `SaveGame::is_newer`: a whole note with more entries than this build has. `SaveGame::open`: such a save's last turn is played once, by today's
   rules, from its stored state; else the error says `NEWER`. Any other save goes through `replay_started` as before.
2. The same words for a file this build cannot read because of a newer format or a kind of order it does not know.
3. LOAD GAME, RESUME GAME, hosting and joining say that the save comes from a newer version and that the game needs an update.
4. Tests; `save-format.md`; handoff; pull request.

No protocol number, no turn rule and nothing a save holds changes.

## The two smaller findings

* **A late save of df588ca1 (153) opens 4 s slower than before (11 s against 7).** 4 s is one turn played once more. Not measured again here. Most
  likely it is the rule of protocol 160, which changes most turns: a build before it got the turn right at the first try, one with it needs a
  second. Trying two rules at once from the start would hide it, at the cost of a turn played for nothing on every older save.
  Left as it is: a save with a note tries its own rules first.
* **QA's turn 205 save of 582bcf55 gains nothing.** It most likely is of a format before 22, which keeps no state, so all its turns are played again.
  Saved once more by today's build, it opens quickly.

## Outcome (2027-01-01)

* A refusal makes one first state and plays one turn at most (none where the state cannot be read), so it takes no longer than opening a good save.
  The tests count that. The minutes above were not measured again with this build.
* **Found on the way:** a file with a newer format or an unknown order was not in the LOAD GAME list at all. It is listed by its name now,
  without turn and race, so that LOAD can say what is wrong.
