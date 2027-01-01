# Plan: the build time of a planet that builds nothing (row 9.65, bug 235)

QA, 2027-01-01: in a game with the 1.3 rules, turn 155, the Planets list says "Space Environment Module,
2147483647 trn." for Nobi III, a colony with nobody on it. What would the original say?

## Steps

1. Trace the original from the Planets list's line (`0x4ca950`) down to the division, and its text.
2. Find every caller of those functions, and every place the port shows a build time; compare them.
3. If the original would not show the number, correct the port, test first. If it would, change no code:
   record it in [`original-bugs.md`](../original-bugs.md) and leave 1.3 to cthis.
4. Picture Nobi III and Achird III ("0 trn." in both programs) in the port.

Screen text only: no turn rule, no protocol number.

5. The planet screen's improvements under way (added later the same day): check the whole path. In
   Original games show what the original shows, in 1.3 keep "-- turns". Test first.

## Outcome

The original would show it, so the Planets list stays as it is. The full trace is in
[`ui-layouts.md`](../reverse-engineering/ui-layouts.md), "The AU, Unrest and Build Queue lines".

| | Money for the queue | Industry | Both programs say |
|---|---|---|---|
| Nobi III, military queue | 21% | none | 2147483647 (the original: from its code) |
| Nobi III, planetary queue | none (0%) | none | 0 (the original: from its code) |
| Achird III, both queues | none (0%) | 2 | 0 (seen in both) |

Nobi III's planet screen, in the port, leaves the time empty, as the code of the original's does.
So it is the money that tells the two planets apart, not the people or the industry.

Improvements under way, where the port said "-- turns" in every case:

| | The original, and Original games now | 1.3 |
|---|---|---|
| Money, no industry | 2147483647, then the sum in 32 bits (a building's next 4294967294, an area's -2) | -- |
| No money, a building | 0 turns | -- |
| No money, an economy area | nothing | -- |
