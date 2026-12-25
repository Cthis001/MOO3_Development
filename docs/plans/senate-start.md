# Who starts in the Orion Senate

## Question

In QA's new Psilon games the player sat in the Senate in both of the
original's games seen, and in one of the port's two. How does the original
decide, and does the port do the same? Are bills proposed as often?

## Steps

1. Trace the starting seats in the program: `0x405260`, and where the race
   record's Senate pick (`+5`) comes from, for a person and for a computer.
2. Set the port's rule against it, and count seats over many seeds.
3. Look at the seats in the original's own saves.
4. If they differ: fix it, keep the earlier rule for older saves, test it.
5. Compare the bills of the first 12 turns, over seeds, with what QA counted.
6. Write it up in `docs/reverse-engineering/senate.md`, the plan and
   `handoff.md`; merge when Windows and Linux pass.

## Outcome (2026-12-25)

* The original tosses a coin for each empire, the player's too, unless its race
  picks yes or no. The port did the same, so a start outside the Senate is
  chance: 53% of 480 port games have the player in, 5 of 8 of the original's.
* One difference: the Ithkul's own pick is no. The port read it only for an
  empire changed with CUSTOMIZE, so computer Ithkul sat in 117 of 240 games.
  They sit in none of the original's 8. Fixed.
* The fix is in the set-up of a game (`moo3_sim::start::by_race`), not in how a
  state is made from it. A save keeps each empire's start, so older saves and
  the turn's rules are untouched and `PROTOCOL` stays.
* Bills on turns 2 to 12 with the player a member: 2.2 on average in the port
  now (2.7 before, the Ithkul proposing too). QA counted 5, 1, 1 and 2 in the
  original. Nothing in that count shows a difference.
* Table and trace: `docs/reverse-engineering/senate.md`, "Who sits in it".

## Seen on the way, not changed

The original draws each computer empire's race at random among the species used
least so far (`0x6c9410`). The port hands them out in a fixed order: each
species' first race, then the next (`menu_game`).
