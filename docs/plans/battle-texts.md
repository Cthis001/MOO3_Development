# Three battle texts QA found odd (rows 8.1, 8.2)

Read in the original's program, not watched in it. Texts only: no turn rule, saved state or network message changes.

1. **"6 / 5" on a finished row of the Combat Scheduler.** Find when the original counts "began" (`+0x130`) and "left"
   (`+0x158`), and by which mission. Compare `battle::strengths` and its callers.
2. **A lost defence told in other words** (kl217, Achird VI). Look both texts up with `sitrep_ls`: one report or two.
3. **"We pounded them relentlessly, sir." for the loser.** Find the table and column in `0x599f00`, and whether hits count.

Where ours differs: a failing test, then the fix. Where it does not: write down the evidence, and a fault of the original
in `docs/original-bugs.md`. Small tests only (`battle`, `scheduler`, `radio`, `sitrep`), clippy, fmt, pull request.

## Found

1. The original counts "began" once, as the battles are found, by the computer's missions. Picking Assault Planet does not
   count again, so the planet is in "left" only: "6 / 5" is the original's. But RETURN TO COMBAT SCHEDULER, out of SYSTEM
   VIEW, counts "began" again (`0x47f2ad`), and ours did not. **Fixed**: `Scheduled::recount`, `Row::count_again`.
2. Two texts of one report, `SBDefendLost`. Nothing to change.
3. The line goes by the battle plan and by whether ground moved, not by hits or by who won. Ours does the same. Nothing to
   change; noted as a fault of the original.
