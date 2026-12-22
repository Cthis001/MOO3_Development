# Handoff: the diplomacy exchange screens (plan 9.18), 2026-12-22

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](docs/project-plan.md). The previous handoff (U-10's
agreements and star sets, cthis's answers to U-01 to U-30) is
`git show fd7f77f:handoff.md`; its open points still stand.

## What this thread did

Branch `claude/project-thread-3fy5nd`, one pull request, not merged (merging
needs cthis's yes). No player build. Plan:
[`docs/plans/9.18-diplomacy-exchange.md`](docs/plans/9.18-diplomacy-exchange.md).

* **`crates/moo3-sim/src/offers.rs`** lists what a player is offered to send,
  by the original's conditions. It is read-only: `can_send`, the orders and
  the turn are as they were.
* **`crates/moo3-client/src/diplomacy_screen.rs`** holds the whole DIPLOMACY
  tab: in-box, new exchange, items to trade, incoming messages. It draws and
  takes clicks, and gives back a `Command`. The old one-list screens are gone
  from `main_screen.rs`.
* The window and `--click X,Y,double` now tell the hud of a double click
  (`Hud::double`). `--size WxH` sets the size `--screenshot` draws at, so
  `800x600` can be laid over cthis's screenshots of the original.
* `View::fades` (how opaque a rect's pictures are) and `View::still` (a scroll
  bar with nothing to scroll) are new in `screen.rs`.
* A relation's name (here and in the FOREIGN MATRIX) goes by the agreements
  held, as `0x42f1d0`, not by the stance: some saves hold stance 1 with no
  treaty, and the port called that a Non-Aggression Pact.
* The write-up is in `ui-layouts.md`, "Foreign office: diplomacy".

## Not done

* The ambassador's words: the message's name shows instead (row 9.58).
* `FO_DiplomaticInfo` (row 9.57). Tooltips, which the port has nowhere.
* **Not seen in the original:** View Incoming Messages (no screenshot of it is
  on this PC, so it follows the traced code and the layout only), and whether
  the row after a goods name that wraps moves down (the port's does not, so
  the two overlap). QA row 8.4 can settle both.

## Gotchas

* `driver.sh check` with `MOO3_INSTALL_DIR` set stops at six tests of
  `moo3-sim/tests/original.rs`. They fail on main too: the install's autosaves
  were overwritten (row 9.55). Run the rest with `--no-fail-fast`.
* `chat_runs_beside_the_turns` (`moo3-net/tests/loopback.rs`) failed once with
  a connection reset, then passed 38 times running; it also passed 39 times on
  main. This work does not touch `moo3-net`.
* To see an incoming message: `--load MOO3_RE\longrun\AutoSave_00054.gam
  --play --turns 1`, then click FOREIGN OFFICE and double click the box.
* Traces, pictures and screenshots are in `C:\Users\c_thi\MOO3_RE\fo918`
  (`shots`, `shot.sh`).

## Next

Section 5 of the plan ("Next up") is unchanged. 9.19 (the ambassadors' clips)
builds on this screen.
