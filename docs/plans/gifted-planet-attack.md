# Plan: the giver is offered an attack on a planet just given away (rows 8.1, 9.65)

QA (2027-01-01, build df588ca1, a 1.3 network game, GAME1686): on turn 81 BOT3 gave Celtsi VI to SPIN01. With the same END TURN
BOT3 had Celtsi in the Combat Scheduler on Assault Planet and then the orbital attack screen, while the two stood at Diplomatic
Channels. In another game played by the original's rules (KLACKON, turn 217) neither the original nor the port offered an orbital
attack on a given planet.

## Steps

1. The code: who fights, the mission proposed, what opens the orbital attack, and what of it asks the game's version.
2. A test of the same situation in both versions of the rules.
3. QA's own turn played again from its saves, by both versions' rules; the same with the KLACKON game.
4. Where 1.3 differs from the original by accident: fix it with protocol 170. If nowhere: keep the test, change no rule, and say so.
5. The two wordings for a standoff ("neither side engaged in battle", "no fight took place"): one report or two?
6. Handoff, pull request.
