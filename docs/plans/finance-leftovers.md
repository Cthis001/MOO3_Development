# Plan: the Finance figures that still differ (part of row 7.4)

Each difference on the list was checked on main (`c11e0a3b`) first.

## Already right

* **A tax arrow pressed up and down leaves an order at the old rate**: not for a
  planet since #598. For the system and empire rates the original itself orders
  both rates at every press (`0x4222b0`, `0x4226e0`).
* **Short figures** on the star system screen's economics panel (9.26) and in the
  Planets list (9.65), and the **research estimate in brackets**.
* **36 against 13 on the surplus line**: the senate's 25 AU of trade was missing
  (#433). The LAN save of that turn now gives +36 as the original does, with the
  same budget items as the original's next save, and a treasury of 177 one turn on.

## Wrong, and fixed here

1. **Ledger totals** (`0x420d70`, `0x420da0`): every line counts, those below 0
   that are not shown too. The four balances follow.
2. **Top bar estimate** (`0x678030`): its costs (`0x678120`) have budget item 8,
   what the intelligence office was given, where the ledger has the spies' upkeep.
   Trade and interest go to the side their sign says, and neither side is below 0.
   `GameState::cash_flow` has the same sum already.
3. **Research estimate**: the game's loop (`0x4516b0`) writes it anew as it changes,
   so budget and planet spending orders of this turn count.
4. **The treasury flashes** (`0x450220`): text flag `0x1000`, opacity down by a tenth
   every 0.05 s, turned at a quarter, and back. It was meant for a debt of the gross
   product, but the limit's sign is lost, so any debt will do
   ([original-bugs.md](../original-bugs.md)).
5. **Military maintenance on turn 1** was 7 AU in new games against the original's 1.
   The people's starting task forces were formed while the game was made. The
   original forms them in the military's turn step (`0x6383b0`), after the turn's
   costs are kept, when the ships still cost what they do in the reserve. Loaded
   turn-1 saves did this right already. A rule of the game's start: `PROTOCOL` 47 and
   `PastRules::starts_in_task_forces`, so that older saves start as they did.

## Checks

Tests for each; older saves of games with a person loaded with this build and the
one before; `driver.sh parity`; `driver.sh check` and `soak`.
