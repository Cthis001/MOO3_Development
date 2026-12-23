# Handoff: a staged invasion that is always won (row 8.2, G1), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before
(section 9 discovery, PR 488) is `git show 7327b75:handoff.md`: **its "What
is next", "Leads" and "For the next QA" still stand.** The bombardment
phase's is `git show 5a93319:handoff.md`, with its "Not done" list.

## What this thread did

Branch `claude/project-thread-vcegnu`. Plan:
[`docs/plans/8.2-undefended-invasion.md`](docs/plans/8.2-undefended-invasion.md).

* `moo3-client --battle undefended`: an invasion with the defender's ships
  (everywhere), other empires' ships at or bound for the star, the ships
  being built there and the planets' shield, missile, beam and space bases
  taken away. People, other buildings and garrison stay. The escort is ten
  ships, so one bombardment leaves something for the next.
* `stage_battle` takes a `Staging` (`Space`, `Invade`, `Undefended`).
  `--battle space` and `invade` do what they did. No game rule changed; a
  staged game still cannot be saved or networked.

## For the next QA

    moo3-client --load KLACKON_Turn_0200.gam --battle undefended --turns 1

In the scheduler pick Assault Planet for the staged star (the program prints
its name), then CEDE CONTROL AND COMMIT ALL. The BOMBARDMENT PHASE follows:
AI Control, or Control Combat for ORBITAL ATTACK. Only an assault opens it:
a blockade won does not, as in the original.
