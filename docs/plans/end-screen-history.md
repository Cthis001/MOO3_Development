# Plan: the end screen's HISTORY box opens as the original's (row 8.6)

QA (2026-12-31): after a loss the port's HISTORY opens on our own empire at the last turn, the original's on turn 1 with the New Orions picked.

## Steps

1. **Read the code**: `0x4b93c0` opens the box, `0x460e90` fills the panel, `0x461490` opens Victory. What starts the turn, the empire, the scale, what is graphed,
   the grid and the two bars, and does it depend on how the game ended?
2. **Watch the running original** on `kl206.gam` (falls to a revolt at the end of turn 206): once with Victory never opened, once with another empire, turn, scale and
   graph picked there first. Then every control of the box, as it opens and once touched.
3. **Port** what differs, a test for each rule, the original's faults kept and listed in `original-bugs.md`. Victory during play stays as it is.
4. **Compare** the same clicks in both games, and QA's pictures.
5. `victory.md`, `ui-layouts.md`, plan row 8.6, `handoff.md`, one pull request. No turn rule changes, so no new protocol.

## Outcome (2026-12-31)

How the game ended plays no part: the box keeps what Victory last showed. The same clicks give the same pictures in both games, with Victory never opened
and opened before. The rules are in [victory.md](../reverse-engineering/victory.md).
