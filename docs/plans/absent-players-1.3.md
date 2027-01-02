# Plan: a player who is away, in 1.3 (row 4.25, protocol 184)

**Paused 2027-01-02 after reading the code; nothing is built, and the design below is a draft not yet tried.**
Chosen by cthis: see "Chosen by cthis" in `defeats-and-absences.md` (PR 948). 1.3 games only; Original games stay as they are.

## Found in the code

* The host makes the change: `host_turn_fought` (`moo3-net/src/turn.rs`) sends `SetController` for `unseated` (a person's empire with no seat) and
  `reseated` (a computer's empire with a seat). Every machine, and a save, plays that order.
* `GameState::apply_orders` carries it out before the computers' orders are made. `ai::advisers` runs a person's own settings each turn
  (viceroys, their sliders, settlers by their own policy and target lists) and no fleet orders, diplomacy or new designs.
* A battle without a person's orders is led by the computer's missions; `bombardment.rs` takes `Act::Auto` when nobody ordered.
* The computer's budget is `finance_ai::plan`. It passes its policy's `target` when maintenance is over the cap (`t = avail`), and spy money is paid again per recruit (bug 239, left alone).

## Draft design

1. `Empire` gets an optional record of an absence: turns played away, and the budget sliders and war footing as the player left them.
   Left out of the hash and the stored state while empty, so Original games and older saves are unchanged.
2. `SetController` to the computer in 1.3 starts the record and leaves the empire a person's. Each turn played counts one. From the sixth the computer has it.
   The host is treated like anyone: the next host sends the same order.
3. `unseated` and `reseated` must read the record: an empire already away is not handed over again, and one away with a seat is back.
4. From the sixth turn `plan` is held to the policy's target and the turn's taxes, whatever is less.
5. `SetController` to a person puts sliders and war footing back and clears the record. Leaving again after a turn played starts a new five.
6. The record is in the state, so a save, a rejoin and every machine agree.

## To check before building

* Places that read `Controller::Human` for an empire that is away: `battles.rs` and `net.rs` must not wait for it; the waiting list and "reverting to AI control" need true words.
* A network save opened alone, or hosted again, while somebody is away.
* Fixed costs above the turn's taxes: what still gets paid.

## Steps

- [ ] Settle the checks above, finish this plan
- [ ] The five turns, with tests (simulation, then network: leave, return, leave again, host away, save)
- [ ] The limited budget, with tests
- [ ] One `PastRules` entry (also in `in_a_turn`), protocol 184, kept saves, rows in `project-plan.md` and `original-bugs.md`
- [ ] Draft PR; long checks and merge on the coordinator's word, after protocols 175 to 182
- [ ] `docs/handoffs/absent-players-1.3/handoff.md` with QA steps for two windows
