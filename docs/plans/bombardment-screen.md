# Plan: the bombardment screen against the original (part of row 8.2)

QA set the bombardment screens at Pinell IV side by side, from `qaB_landing_orig_t202.gam`
at 800 by 600, and found three differences.

## Steps

1. Count the planet's buildings in the save, and after the battle in the port.
2. Read how the original writes the report's numbers.
3. Picture the planet in orbit with today's main.
4. Tests, the test suite, pictures; write up, handoff, merge on green Windows and Linux.

## What was found

* **24 buildings against 23.** The save has 24, by the original's own count (`0x43e140`), and
  marks none of them destroyed. The port still has 24 when the bombardment starts. Between the
  save and that screen only the space battle touches them, and it destroys nothing but a beaten
  planet's shields and bases (`0x468970`). Pinell IV has exactly one, a `SpaceBas`. So the
  original's fleet beat Pinell IV and the port's did not: in the port's battle (13.8 seconds,
  57 ships against none) only the empty planet beside it was beaten. Seen by QA in the
  original: Pinell IV's FORCES tab has "Fighter bases 1" before the battle and 0 after it,
  with nothing bombarded or landed. It is row 8.1's; the count itself is right.
* **"79.2%" against whole numbers.** The report's text asks for `0.0`, which the original puts
  into C's `%0.0f` (`0x737d20`): whole and rounded, not cut. The bars do the same. The falling
  counts beside them are cut to whole numbers (`0x43e6cc`); the port rounded those.
* **The planet's dark side.** Already there: ORBITAL ATTACK and the ground battle draw the same
  planet, so PR 658 gave it to both. Pictures of today's main show it on Pinell IV
  from the same save, and on another planet before and after a bombardment. QA's own
  two pictures of the port (build b65fa31, 800 by 600) show it as well: the right rim is 0.40
  as bright as the left half in them and in ours, 0.37 in the original's.
