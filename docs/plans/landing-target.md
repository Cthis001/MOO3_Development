# Which planet a landing goes to (row 8.2)

QA played KLACKON's save of turn 202 in both games on 2026-12-26. The original
showed 57 against 1 at Pinell, with Assault and Blockade only, and attacked
Pinell IV. The port showed 57 against 15, offered Intercept too, and attacked
Pinell VI.

## Found

* **The 14 extra ships.** Trghugu formed them at Pinell that turn to defend it.
  The original first calls task forces to a threatened system, and does not
  leave out those on a lane (`0x62ef00`); the port did. An armada called back
  counts as defending it, only larger ones may then be formed, and none can.
  Over 50 turns of the original's own saves the rule for when to form defenders
  already agreed in all but 8 of 229 cases, and still does.
* **When threats arrive.** The original adds them up turn by turn as they
  reach the end of their lane (`0x62f990`); the port took them all as there.
* **The dice.** The planet is drawn with a small generator seeded by the turn,
  the star and the two sides' slots (`0x634c50`), over the owner's planets in
  the order it came to have them. All of that is in a save, so the same draw
  can be made.
* **Shots.** The original counts shots on the shooter's side (`0x59ee20`); the
  port used the target's for the collateral damage and the radio.

## Steps

1. `Plan::try_send`, `Plan::defend`: task forces under way, threats by turn.
2. `Dice::of_battle`, `Empire::slot`, planets in the owner's order.
3. `Tally::fired` on the shooter's side.
4. `PastRules::older_landings`, protocol 50, `rules-50.moo3save`; tests.
5. QA's save again: 57 against 1, Assault and Blockade, Pinell IV. Parity floors.
6. Docs, row 8.2, `handoff.md`; PR; merge once Windows and Linux pass.
