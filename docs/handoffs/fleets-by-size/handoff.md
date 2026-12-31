# Handoff: FLEETS sorted by Size (row 8.7), 2026-12-31

## What this thread did

[Plan and findings](../../plans/fleets-by-size.md). Drawing only; protocol 139 stands, 140 is free.

* **The FLEETS list by Size ran backwards.** The original goes smallest first: system fleets from the fewest ships up, then task forces from Detach to Armada. On the turn-217 save the rows that show are now the original's, ties included.
* **Choosing Size twice does not turn it round** in the original, and no other list uses that comparison.
* **The ship list beside it** had Size and Number of Ships the wrong way round too: small hulls first, most ships first. Read in the code, not compared with a picture.

## Left, as leads

* A picture of the original's ship list sorted by Size and by Number of Ships would confirm the second part.
* QA's folder `main85_checks/lists` also has pictures of the Planets screen's Sort By boxes; this thread did not look into them.
* What [the thread on the bombed planet](../../handoffs/bombed-only-in-the-port/handoff.md), [the one on carriers](../../handoffs/carriers-launch-at-once/handoff.md), the threads before it and those they name list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* Ghidra's C leaves out which object a comparison reads (`ECX`), so "a below b" can be read either way: look at the machine code (`tools/re/disasm.py`) before writing down a direction.
