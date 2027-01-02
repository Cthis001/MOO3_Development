# Plan: in 1.3 no assault is proposed on a planet you gave away (row 10.51)

cthis, 2027-01-02, asked how 1.3 should treat such a planet: "Suggest defending instead". Why the assault comes up at all, in the
original too: [gifted-planet-attack.md](gifted-planet-attack.md).

## The rule

* A planet handed over, as a gift or in an exchange, is remembered with its giver and taker (`GameState::given_planets`).
* Before each turn's battles it is forgotten once the taker no longer has it, or the two are at war. A later peace does not bring it back.
* In a battle at its star the mission proposed to the giver's side is Defend Planet, or Blockade Planet without a planet of their own
  there, when the other side has nothing there but such planets. With others there too, only those can be proposed for an assault.
* A battle left to the computer goes by what is proposed, so the planet is not bombarded. The giver may still pick Assault Planet.
* It is for people, and for a person's empire under auto-run. A computer empire chooses as before. The taker's side chooses as before, too.
* A game of the original's remembers nothing and keeps its hashes.

Own choices: an exchange counts like a gift, and the taker's fleet there is not proposed for an interception either.

## Steps

1. The rule (`given_planets.rs`, `battle_missions::choose`), `PastRules::given_planets_assaulted`, protocol 182.
2. Tests: the mission, the attack, the choice, war and peace, a computer giver, the original's version, an earlier build; a 1.3 game of
   before loads.
3. Kept saves. They are written again when the protocols before 182 are on main.
4. The older saves (`go13`) and parity on the Windows PC, when it is this row's turn. Then merge.
