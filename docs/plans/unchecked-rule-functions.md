# Plan: verdicts for the rule functions nobody has checked

cthis asked (2026-12-24) for the 377 game-rule functions that the structure
chart still counts as unchecked to be gone through. This thread reads and
classifies; it writes no game code. Missing rules are reported, ranked by how
much they change play, and cthis decides what is ported next.

## The list

From the chart's data for main at `d1347ad` (made with
`structure-chart/sync.sh` in the project files):

| Chart status | Functions | Size |
|---|---|---|
| Unchecked (nothing points at it) | 132 | read from the decompiler |
| Unchecked, explained (a write-up describes it) | 245 | read from the write-up and the port, the decompiler where the write-up is thin |
| Partial (cited, the comment says part is not ported) | 10 | looked at again |
| Missing (verdict Gap) | 2 | already settled, listed for completeness |

By area: space combat 119, economy and population 100, galaxy 39, diplomacy
32, victory and reports 23, ground combat 18, leaders 13, the rest 45. Only 11
of them are in `function-links.tsv`, so that file settles none.

## Steps

1. Make the list (done, above).
2. The 132 with no write-up: decompile on cthis's PC (Ghidra, output stays in
   `MOO3_RE\unchecked377`), read each with its callers, find the port code.
3. The 245 with a write-up: read the write-up's passage and the port code it
   should match. Any whose write-up does not say enough goes on step 2's list.
4. Verdict for each, as rows 8.9 to 8.12 and 9.39 did:
   * **Covered**: the port does it; the row names the port file.
   * **N/A**: not a rule (drawing, screens, save and network copying,
     constructors and destructors, test screens, code nothing calls).
   * **Gap**: the port does not do it, or does it differently. The note says
     what differs.
5. Record: rows in `docs/parity/function-verdicts.tsv` (the chart reads it, so
   the daily sync shows them), a findings file
   `docs/parity/unchecked-rule-functions.md` with every Gap ranked, a plan row,
   and `handoff.md`.
6. No game code and no comments in the port's code here: Covered rows are cited
   by `tools/re/cite_verdicts.py` in a later PR if wanted, so this PR cannot
   break a build.

## Rules

* Space combat (row 8.1) is set aside until cthis's playthrough: its functions
  get a verdict, and their Gaps are listed apart, not ranked for work now.
* Keep the original's broken behaviour; anything found broken goes to the
  findings file as a candidate for `original-bugs.md`.
* Decompiler output never enters the repo or the project files.

## Ranking a Gap

1. Changes what happens in a game every turn or most turns.
2. Changes it in common situations (war, colonising, trade).
3. Changes it rarely, or only what a screen shows.
4. Cannot be reached in a shipped game (kept for the record).

## Result (2026-12-25)

All 387 have a verdict: 239 Covered, 125 N/A, 23 Gap. Step 2's list grew from
132 to 146, since fourteen write-ups said too little. Findings and the ranked
gaps: [`../parity/unchecked-rule-functions.md`](../parity/unchecked-rule-functions.md).
