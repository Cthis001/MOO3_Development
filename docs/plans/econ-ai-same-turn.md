# Plan: the Econ AI's tax change shows the same turn (row 9.8)

QA (2026-12-24, KLACKON): from the original's turn 201 save, its turn 202
screen shows Achird II to IV at 17% tax, the port 18%. The original's autosaves
hold 18.9% on turns 201 and 202 and 17.9% on turn 203.

## Cause

The original runs a person's own AI player as their turn opens (`0x4ac4b0`,
`ai.md`, "When the AI runs"), and the viceroy (`0x6436d0`) is part of it. The
autosave comes from the snapshot taken before that, so it holds the old rate
while the screens show the new one. The person's other advisers run in
`GameState::open_turn` in the port, but the viceroy ran for everyone inside the
economy turn (`homeworld::produce`): the same change, seen a turn later.

## Steps

| Step | What | Done when |
|---|---|---|
| A | Failing tests: unrest at a turn's opening moves a person's rate at once; ending the turn does not move it again; a player who leaves is not stepped twice | they fail for the right reason |
| B | `open_turn` runs the viceroy for people's planets; `produce` runs it only for empires whose turn did not open that way (computers) | tests pass |
| C | It is simulation state, run on every machine for every person, so a network game stays in step. The rules changed: `PROTOCOL` goes up | determinism and network tests pass |
| D | fmt, clippy, all tests; golden hashes if they move | green |
| E | On the PC, with the game's files: the saved-game tests, and Achird I to IV from the original's saves of turns 201 to 205 | 17% on turns 202 and 204, 18% on 201, 203 and 205; computers' rates still equal the saves |
| F | `government-unrest-research.md`, row 9.8, `handoff.md`, PR, merge on green Windows and Linux | merged |
