# Plan: check the open rows of sections 7 to 9 (2026-12-29)

Notes only, no game code. The open rows were mostly written between 21 and 27 December, and
much of what they call left has been done since.

1. Read `handoff.md`, the "Left" lists under `docs/handoffs/`, the plans the rows link to and
   `docs/original-bugs.md`.
2. For 7.4, 7.8, 7.14, 8.1 to 8.12, 9.10, 9.12 and 9.13: list what each still asks for and look for it in
   the code, the merged PRs and the QA reports.
3. Done only with evidence. Otherwise the row says exactly what is left.
4. Differences that are chance or kept on purpose are not open work (AUTO-BUILD's bigger hull,
   rows 185 and 196 of `original-bugs.md`, among them).
5. Correct the Gap verdicts in `docs/parity/function-verdicts.tsv` that were closed since.
6. Write what is left as section 5 of the project plan, in the order a player would notice it,
   each piece small enough for one thread. Row 9.67 and sections 10 and 11 stay as they are.

How it was checked: the function lists of 8.1 to 8.8 in `docs/parity/function-cut-sheet.md` were set
against `function-verdicts.tsv`. All but 24 have a verdict there, and each of the 24 is named in the
port's code. The rest was looked up by searching the code and the PRs; no game was played and no test run for it.
