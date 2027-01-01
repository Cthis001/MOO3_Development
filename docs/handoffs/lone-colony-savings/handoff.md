# Handoff: a lone colony's savings (row 7.4), 2027-01-01

## What this thread did

[Plan, figures and result](../../plans/lone-colony-savings.md). No turn rule changed; protocol 169 was not used.

* A lone colony that saved 45,099 AU and paid out 30,475 at once after a second colony was founded: the original's rules do that
  too. It gets the whole grant each turn, and a planet with a grant sends no gift ([original bug 237](../../original-bugs.md)).
* The savings came from Planet Econ AI switched off on turn 1, with empty build queues after turn 16.
* The LEDGER's beginning balance leaves out the turn's income in the original as well.

## Left

* cthis decides whether 1.3 changes bug 237. The small change: a planet with a good balance of its own gets no grant it did not ask for.

## Traps

* A test player who switches Planet Econ AI off has to keep the queues filled or raise research, or the money figures look wrong.
* Probes and their output: `MOO3_RE/lone_colony` on the PC (`probe.txt`, `save45.txt`, `evon.txt`; tests in `wt`).
