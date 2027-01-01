# Victory and defeat (pass 56)

Plan item 5.7. Ported in `crates/moo3-sim/src/victory.rs` and the game's
side in `state.rs` (`antaran_victory`, the election check in
`diplomacy_turn`, `deaths`).

## A win (`0x4ae400(game, empire, kind)`)

Nothing happens unless the game's setting byte `+0x30 + kind` is set. A
win records whether the winner is someone else than the local player
(`0x9c04a4`: 0 won, 1 lost), sets the game-over flag (`0x9eb991`) and
keeps the kind (`0x9c04a8`). A second win in the same turn replaces the
first. Kinds:

| Kind | What | Caller |
|---|---|---|
| 0 | conquest: one empire left | `0x4ae1b0`, after a death |
| 1 | the five Antaran technologies known | `0x464dd0`, from the research turn (step 4) and from taking an Antaran X or Guardian planet |
| 2 | the senate's presidency | `0x5c34c0`, after every election whose president is not the New Orions (slot 0), a re-election included |

The port keeps the settings as `GalaxyConfig::victories` (all on) and
the result as `Victory::outcome` (winner, kind, turn). There is no local
player in the simulation, so "lost" is each client's own view.

## A death (`0x4ae1b0(game, empire, reason)`)

At the end of the turn (`0x4ac190`, after the relations, the statistics
and the local player's slot `0x37c`), for each empire in order:

* If its home planet (slot 85, `+0x84`) is still its own: when its
  bankruptcy flag (slot 283, `+0x8c`) is set and slot 281 (turns until the
  treasury runs dry: expenses over income, rounded up; -1 when income
  covers them) gives 0, all its planets break away (slot 284: each
  planet's slot 140 with reason 3) and it dies with reason 3. See
  [`breakaway.md`](breakaway.md).
* Otherwise, if it has nothing left in its list (slot 181), it dies with
  the reason in its `+0x88` (slot 87).

Another caller, `0x6549d0`, kills an empire from the AI side.

Dying: an `EmpireDied` report; the senate seat goes (`0x5c0670`); the
empire leaves every artifact's list, and an artifact nobody holds is free
again (`0x464c70`); its research is cleared; its slot in the empire table
is emptied and the empire deleted. If it was the local player the game is
lost (`0x9c04a4 = 2`, reason kept at `0x9c04ac`). Otherwise, if one empire
is left in the 32 slots (`0x4ae100`; the New Orions' slot 0 counts), it
wins by conquest; `0x6b4050` names it.

The port: an empire that owns no planet dies (owning its homeworld means
owning one, so the two branches agree), and so does one that resigned;
both are recorded in `Victory::deaths` with the turn. Without race rules
no homeworlds are made, so then only resigning kills. The senate seat
goes at the senate's next turn, as before.

The port now follows the two branches: an empire holding its capital
dies only of bankruptcy, one that lost it when it has no planets left.

**Its forces and the regions it holds** (plan 9.97; `0x676df0`, `0x6c4120`,
`0x6a56f0`, after the artifacts): on each planet not its own where ground forces
of the dead empire stand, the regions it holds go to the planet's owner, or to
nobody, at Unrest2. Nobody is told. The forces go with the empire, to no pool. A
region on a planet where none of them stands stays in the dead empire's name.
Port: `GameState::end_occupations`. In version 1.3 they all go (plan row 10.31).

## Not ported

Settled since (plan 9.1): `+0x88` holds why the empire's capital left it
(`0x6a2c40`'s reason, `moo3_sim::breakaway::reason`), and `0x6549d0` is
the capital check ([`ai.md`](ai.md), "The capital check";
`moo3_sim::capital`), whose kill of an empire with no planets left the
port makes in `GameState::deaths`. Still different:

* Clearing the dead empire's research and deleting it at once: the port
  does so when its slot is taken again (breakaway.md); until then it keeps it,
  marked not alive.

## The end game screen

**When**: only the playing state reads `0x9eb991`, as it comes back once
the turn is over (`0x4d0280`), so the turn's space battles, bombardments
and ground battles (steps 8 to 13) are all gone through first, whatever the
game ends by. The deaths are found in step 14, after them. Ported as
`Hud::end_of_turn` in the client (2026-12-29).

The local player's end, by death (`0x9c04a4 = 2`), its own win (0) or
another's (1), sets `0x9eb991`; the playing state then gives way to
`tGameStateEndGame` (`0x4b9970`). A fallen player leaves a network game
there and then. It loads `HelpText`, `EndGame` and `Victory`, plays the
ending's movie (`0x4b9830`; tables `0x902700` and `0x90270c`) and two
frames later opens `Screen_EndGame` (`0x4b94e0`). Leaving it, by OK, QUIT
or Escape, leads to the main menu: the game is over.

* **Title** (`endRTitl`): `ENDGUWIN` with `ENDGVISS`, `ENDGVIXS` or
  `ENDGVIOS` by the kind of win; `ENDGLOOE` with "A rival empire", words
  in the code, never the winner's name; `ENDGLOYO` with `ENDGLOPL`
  (conquered or resigned), `ENDGLORE`, `ENDGLOSH` or `ENDGLOBA` by the
  reason.
* **The figures** (`0x4b8790`, kept at `0x9c0490`; the player's own are
  taken as it dies, before its things are cleared): the place in the
  newest power snapshot, the race's name, the turn, the Antaran Xs held,
  the treasury (`BUDGXXAU`), the planets' production points, the level of
  the first field of each school in the order `EB`, `EN`, `BS`, `MC`,
  `PS`, `SS` (static table filled by `0x4b9cf0`), and the people, whole.
  Amounts have no separators (`0x6e9b40`). The death is the last thing in the
  turn (`0x4ac190`), after the count of turns went up (`0x4a66e0`) and the
  planets left (`0x403a50`), and the people and production points are summed
  over the planets it has then (empire slots 19 and `0x2d4`). So an empire that
  revolted, went bankrupt or was conquered ends with 0 of both, on the new turn
  and in its newest place; only a resigned one still has planets. (Until
  2026-12-26 the port showed the figures from before the turn.) The portrait is
  `endgame_<race>`, 17 of them (`0x902750`, numbered by `0x6cb270`).
* **The others** (`EndGame_OtherEmp`): every other empire left, the New
  Orions too, by place, equal ones in slot order (`0x4b8a80`). The list
  shows three, 142 apart (`SDYNHOOK`); PAGE UP and PAGE DOWN go three.
* **HISTORY** opens `EndGame_History` with the Victory screen's own
  `Victory_Powergraph_Panel` in it, told to show every empire whether met
  or not (`0x460e90` with 1, `0x958654`); its CONFIRM closes the box. What is
  behind it goes dark, to a quarter of its light (`0x7092d0` with 12).
  * **It sets no turn and no empire** (`0x4b93c0`). Turn (`0x95864c`), empire
    (`0x958650`, by slot), what is graphed (`0x958648`), Y scale (`0x8fb5c8`)
    and grid (`0x8fb5cc`) are as they were last left. Only opening the Victory
    screen sets the first two, to that turn and the player's empire
    (`0x461490`); nothing sets any of them back, not even another game. In a
    program where Victory was never opened they are 0, so the box opens on
    turn 1 and slot 0, the New Orions. How the game ended plays no part.
    Every opening ticks all empires and puts their list at its top.
  * **The graph starts wrong.** The panel is filled before it is on the
    screen, and what is looked for from the screen's root is not found. The
    graph stands at its top left (turn 1) though both thumbs are at their far
    ends, the line of the turn is at the left edge, and neither axis has
    numbers or grid lines. A press on a bar, or the wheel, brings the graph to
    that bar; the Y scale and "Graph Empire History By" number the Y axis and
    show the foot; a turn or an empire picked puts the line right. The turns
    are never numbered in this box. Closed and opened again it starts so again.
  * Watched on 2026-12-31 in the original (`kl206.gam`, which ends by a revolt), with
    Victory never opened, opened before, and in a second game of one run.

The port: `moo3_client::end_game`. A screenshot of it: `--open
Screen_EndGame`.
