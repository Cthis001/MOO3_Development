# Plan: a second QA copy of the original and the port, 2026-12-24
Rule: never touch copy A (~/.wine-moo3, ~/.wine-moo3-port64, display :0, its saves, its scripts).
1. Check copy A's games are closed, then copy both Wine prefixes to ~/.wine-moo3-b and ~/.wine-moo3-port64-b.
   Replace links to the shared Desktop/Documents folders with real folders. Checksum A's saves before and after.
2. One script, tools/re/qa_copy.sh (COPY=b, c, ...): own Xvfb screen (:101 for b), own window manager,
   commands start / orig / port / shot / click / key / stop. It never uses :0 and only kills its own processes.
3. Prove on B: menu, load a save, reach the map, click and key change the screen, screenshots are not black.
4. Prove side by side: run copy A's original on :0 while B is driven; both must respond; B's input must not reach A.
   Only if the desktop is free. Close A's game after.
5. Same proof for the port client on B, renamed exe so copy A's `pkill moo3-client.exe` cannot kill it.
6. Write docs in tools/re, update handoff.md. No original game files in the repo.
Done when: a QA thread can drive copy B with the written commands only.

## Outcome
All six steps done; commands in [`tools/re/qa-copies.md`](../../tools/re/qa-copies.md).
Changes to the plan: each game has its own screen (`:101` original, `:102` port), not one
for both, and in step 4 copy A ran on a spare invisible screen instead of `:0`.
