# Plan: what an original save's diplomatic messages hold is loaded (rows 7.5, 8.4)

QA (build 9372b843): an original save of turn 201 in which KLACKON has given Tegmine III to the Kinokovi. In the original the planet
changes hands at the end of the turn and a battle at Tegmine follows; in the port neither happens. QA took a declaration of war to be
waiting in the save too.

## What the original's save holds (looked up first)

* **Sent the turn before**: each message sits in its reader's list (`+0x50`) or in-box (`+0x5c`), with its answer. The next turn settles it, so
  this is what "pending" means in a save. The port read the kind, both empires, emphasis, status, rolled lists, trade figures and tribute, and
  dropped **the items**: what a gift (31), a demand (32) and an exchange (33) give and ask for, and what a counter-offer to any proposal wants
  besides. Such a message was settled and nothing moved.
* **Sent this turn, before SAVE GAME**: not in the file, of any kind ([bug 217](../original-bugs.md)). No message of kind 14 stands between KLACKON
  and the Kinokovi in QA's save. Played on in the original it brings no war either: the stance on turn 202 is a trade agreement still.

## Steps

1. Read QA's save, and play it on in the original on this PC, as the measure.
2. Count the kinds of item and their fields over the original saves at hand.
3. `original::message` takes the items over: planets, technologies, promises and promises about a third empire. Money moves nothing
   in either game (`0x5b9500`) and the port has no such item, so it is left out.
4. A game begun from an original save by an older build must start as it did there: `PastRules::loads_without_items`, protocol 130, the
   kept save and the lines in `past-battles.txt` and `past-ruins.txt`.
5. Tests: the reader on made-up messages of each kind; the turn after on QA's save against the original's own next save.
6. On this PC: parity, the client's `planet_screen` tests, older saves. Then `diplomacy.md`, `save-files.md`, plan rows, handoff, one pull request.

## Outcome

* QA's save: Tegmine III goes to the Kinokovi at the end of turn 201 and the two empires fight there, as in the original; before, it stayed.
* 65 pairs of the original's own saves: given technologies 12 of 12 (before 0), given planets 3 of 3 (before 0). Of 185 technologies in
  exchanges and counter-offers 48 moved in the original and 40 here (before 2), of 34 planets 8 and 9 (before 0): whether an offer is taken is dice.
* No order of the turn being played is in an original save, so there is nothing else of that kind to carry over.
