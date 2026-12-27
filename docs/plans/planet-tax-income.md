# Plan: a planet's Tax Income the turn after loading (row 7.14)

QA (2026-12-27, build 7a10c4e), the KLACKON turn 200 save, END TURN. Tax Income on turn 201,
original / port: Achird I 11927 / 11578 with no orders, 12537 / 12170 with its tax at 21%,
12519 / 12152 with Achird III's at 21% too, and Achird III 11823 / 11388. Gross product and trade
of Achird I are the same in both. Turn 200 matches.

The product and the rate agree, so what differs is the collection multiplier (`gTaxColl`), which
the system's government areas push, or the system's tax that Achird I collects.

## Steps

1. A probe (`crates/moo3-sim/tests/tax_income_spread.rs`): play the turn over many seeds with QA's
   three sets of orders, and list Tax Income with the labourers in the system's government areas.
2. The same figure for every planet of the original's own turn 201 saves against the port's: as
   played, and with the original's labourers put in the port's areas.
3. If the misses go with the labourers, it is chance: write it up, change nothing. If any is left
   where labourers, product, trade and rate agree, trace that rule, with a failing test first.
4. Notes, the plan row, `handoff.md`, one pull request.

## Outcome (2026-12-27): a rule of the screen, and the rest is chance

**The rule.** Ageing (`0x4ac190`) fills the modifier lists (`0x4ac140`) before the empires' turns
give and take labourers (`0x6736f0`), and nothing fills them again. The screen (`0x69d930`) only reads
them. So Tax Income goes on at the rates the turn collected at. The port worked them out again with
the labourers left after the turn. The original's own turn 201 save shows it: Achird I collected 11927
AU, as its screen said, though its government area had just lost a labourer.

The turn now keeps the two rates it collected at (`Budget::collected_at`), and `tax_income` reads them.
A just loaded original save and a planet with a new owner have none, and are worked out as before.
No turn rule and no network protocol changed.

| Turn 201 | Original | Port before | Port now |
|---|---|---|---|
| Achird I, no orders | 11927 | 11578 | 11937 |
| Achird I at 21% | 12537 | 12170 | 12547 |
| Achird I, with III at 21% too | 12519 | 12152 | 12529 |
| Achird III, both at 21% | 11823 | 11388 | 11741 |

Achird III's 82 AU are its product (47385 / 47050). With other dice the port gives 12537 and 12519 too.

**All planets.** Where product, trade and rate agree with the original's turn 201 save, 52 of 54
planets collected the same to the AU, and two are 1 AU off. The empires' planets together collected
1,999,614 AU against 2,000,259.

**What is left is chance**, as far as one game of the original can tell (`what_is_left_is_the_dice`,
120 dice):

* 131 of 132 figures of KLACKON's planets on turn 201 (people, tax, unrest) lie inside the port's
  spread. Voross III's tax is just outside: 10458, the port's most 10434.
* Achird I's people: 52.7 in the save, 52.0 to 52.8 in the port, usually 52.4. It is near the top
  (one of 120 dice reaches it). QA's runs agree as they share their dice.
* The ledger's taxes, trade (4247; 4195 to 4771) and gifts (24347; 21950 to 29753) lie inside too, and
  turn 202's taxes and gifts (37549; 1413 to 87475).
* Unrest 2 on Achird II to IV on turn 202 comes where Achird I's government area lost a labourer on
  turn 201, in 7 of 60 dice (9 to 13 points a planet, about 2 a region). The original's save has that
  labourer lost ([9.8-unrest-turn-202.md](9.8-unrest-turn-202.md)).

PR 702 (planets build before the battles) does not change it: on its branch the old figure is still
11578.
