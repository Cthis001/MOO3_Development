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

## Outcome, 2027-01-01

**Not a fault of 1.3. No rule changed, protocol 170 was not used.**

* **Why it is offered.** Diplomatic Channels means that nothing is signed, and then ships and a planet at one star fight (`0x5be180`), as in
  the original. BOT3 had another planet at the star (Celtsi III) and five ships, SPIN01 nothing to defend Celtsi VI with. In that case
  the computer's mission for a person is Assault Planet (`0x634c50`). The planet is won without a fight and is open to the orbital attack.
* **Same turn.** The planet changes hands before the battles of the turn in which the other side's yes takes effect.
* **QA's turn played again** from BOT3's save of turn 80, three times: by 1.3, by 1.3 without the rule on called-off battles (#879), and by
  the original's rules. Who owns what, the row at Celtsi, the missions and the attack are the same in all three. Only the relation's
  number (188 in 1.3, 192 by the original's rules) and some news lines differ.
* **The KLACKON game** had no orbital attack because its row stood on Defend Planet, and every battle was ceded. Assault Planet was in
  the list and not picked. So it is no example of the original refusing the attack.
* **"Attacked with ease" without a bombardment** is the report of the space battle, won without a fight. Done on the orbital attack screen adds none.
  A giver who orders nothing has the computer bombard the planet: a ceded battle does in the original too.
* **The two sentences for a standoff** are two of the three texts of one report (`SBNoFight`: `SBATTL22` to `SBATTL24`), drawn by chance in both.
* Any pact, alliance or enforced peace stops it; a trade agreement has the giver defend, so nobody fights.
* The test: `a_giver_without_a_pact_may_attack_the_planet_given`, in both versions of the rules.

**Not seen in the original program.** QA picked Assault Planet at Drakka in the original twice (T218 of the KLACKON game). Once the battle ended
in a retreat and a draw, once no result was shown, so neither could open an attack. The original's side rests on its code, and on its own
saves: in 203 of 210 with a won attack on a planet it was bombarded the same turn (`ground-combat.md`); none was checked for being a gift.

cthis chose on 2027-01-02 that 1.3 proposes to defend instead: [spare-given-planets-1.3.md](spare-given-planets-1.3.md).
