# Plan: the ordered share test asks for one dice (row 7.14)

2026-12-30. `planet_screen::tests::an_ordered_share_is_spent_and_kept_when_the_turn_is_played` fails on main since PR 819, by chance.

## Steps

1. Play the test's turn with 24 dice and note the bank, the points and the share on each.
2. Ask for one dice that gives both of the original's figures; keep the checks of the share on every dice.
3. Look for the same weakness in the other tests of the file.
4. Run the planet screen tests on this PC, with the original's files.

## What was found

The original opens turn 201 with 55.5k AU and 3777 Production Points. Over 24 dice the port gives:

| | Dice |
|---|---|
| 55.5k AU and 3777 | 5 |
| 55.5k AU and another figure, 3775 to 3779 | 15 |
| 55.6k AU, 3779 to 3781 | 4 |
| Share kept at 512 of 1,024, military money over 5 times that without the order | 24 |

## What changed

* One dice must give both figures. Before, every dice up to the first with 3777 had to give 55.5k.
* The share and the military money are checked on every dice played, not on the first alone.
* Up to 40 dice instead of 8: at 5 in 24, eight miss about one time in seven.
* No other test in the file asks for a figure over several dice, so none was changed.
