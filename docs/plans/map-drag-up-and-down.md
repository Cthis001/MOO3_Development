# Dragging the star map up and down (row 7.14)

QA (build 3c23ab27, KLACKON turn 200, 800x600): a right-button drag from
(500, 350) to (400, 300) in 8 steps moves the view 207 pixels across in both
games, but 112 down in the original and 84 in the port.

## What the original does

`0x567c00` cuts each picture's drag to whole steps of a third of a parsec on the
screen. Its third is a little over one, so 6 pixels at the closest zoom are
2.9999999 steps. Across, that is cut to 2. Down, it is first stored as a 32-bit
number, which rounds it to 3. So QA's drag is 44 steps across and 24 down; the
port cut both the same way and had 18 down. Details in
[ui-layouts.md](../reverse-engineering/ui-layouts.md), "Where the map is centred,
and what a press on it does".

## Steps

1. Read the rule in the program. Done.
2. Measure drags in the running original, from its memory: three zooms (6, 4.02
   and 1 pixels a parsec), two places, fast and slow, both ways. Done: 46 drags,
   as the rule has them.
3. `Camera::drag`: the way down goes through 32 bits; tests with the measured
   figures and QA's drag at seven window sizes. Done.
4. The same drags in the port's window (1920x1200, HUMAN turn 5). Done: QA's drag
   moves the view 207 across and 112 down, 146 and 75 at the farthest zoom, as
   in the original.
5. Write-up, bug 204, plan row, handoff; checks; PR.
