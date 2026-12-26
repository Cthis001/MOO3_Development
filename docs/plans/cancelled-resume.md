# A cancelled RESUME GAME (row 4.12)

QA, 2026-12-25, on `a1a52ac`: in MULTI-PLAYER SETUP, RESUME GAME, a save picked, CREATE,
CANCEL, then CREATE GAME still showed the saves with that one picked, and hosted it again.

## What the original does

CANCEL of GAME PARAMETERS is `0x4ef4e0` (set in `0x4ef840`). It unloads the panel, takes
the hosted game down (`0x4a7f10`, `0x4a7f80`), and empties the save's name (network
`+0xfc`), its game's name (`0x958d90`) and its lists of empires (`0x958d5c`, `0x958d74`).
START tells a saved game from a new one by that name alone (`0x4a88d0`), so CREATE GAME
then makes a new game. LAN and IP Address call the same function (`0x4efeb0`). CREATE GAME
by itself (`0x4efa50`) empties nothing. The original does not have the fault.

## Steps

1. A failing test: `setup::tests::cancel_forgets_the_saved_game`. Done.
2. `Setup::forget_save` on CANCEL, LAN and IP Address; `Setup::left_game` for a game that
   was hosted or joined, which also takes GAME PARAMETERS down. Done.
3. Say what the bytes are in which two players' saves differ (QA: offsets 247 and 12174,
   values 1 and 2). Done, no fault: see "Two players' saves of one game" in
   [`save-format.md`](../decisions/save-format.md).
