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

## Not ported

Settled since (plan 9.1): `+0x88` holds why the empire's capital left it
(`0x6a2c40`'s reason, `moo3_sim::breakaway::reason`), and `0x6549d0` is
the capital check ([`ai.md`](ai.md), "The capital check";
`moo3_sim::capital`), whose kill of an empire with no planets left the
port makes in `GameState::deaths`. Still different:

* The reason recorded for that death: the port records `NO_PLANETS`
  (`victory::reason`), not the capital's reason from `+0x88`.
* Clearing the dead empire's research and deleting it at once: the port
  does so when its slot is taken again (breakaway.md); until then it keeps it,
  marked not alive.
