# Handoff: the Antaran portrait and name (row 8.8), 2026-12-23

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The handoff before (a staged
invasion that is always won, PR 491) is `git show dcc64b0:handoff.md`: its
"For the next QA" still stands. So do "What is next", "Leads" and "For the
next QA" in `git show 7327b75:handoff.md` (section 9 discovery, PR 488), and
the "Not done" list in `git show 5a93319:handoff.md` (bombardment phase).

## What this thread did

Branch `claude/project-thread-8tm2kv`. Plan:
[`docs/plans/8.8-antaran-portrait.md`](docs/plans/8.8-antaran-portrait.md).

* The New Orions (species 19) have the race picture code `ant`
  (`main_screen::race_code`): the in-box, the FOREIGN MATRIX and the
  ambassador in an exchange.
* Race names come from the string the original reads (`0x6cae40`):
  the lists `RACE0` to `RACE7`, and for other species `RACE_190` and the
  like ("Antaran"). `system_screen::race_name` and `empire_race` do it, for
  the Foreign Office, SURVEY and the planet screen.

No game rule changed.

## Left

* The Victory screen's HISTORY reads the same name in the original
  (`0x4603d0`); the port shows the rules' row name there.
* SURVEY and the planet screen changed source but were not screenshotted:
  SURVEY should now say "Human" where it said "HUMAN".
* The ambassadors' talking clips are row 9.19, their words row 9.58.
