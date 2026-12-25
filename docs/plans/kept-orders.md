# Plan: hand-set taxes and spending are kept as the original keeps them (row 9.8)

Two faults found by `early-unrest.md`:

1. Loading a save from the original drops the tax and spending orders the
   person set by hand (`tAICommerce` `+0x1c`), so the viceroy moves them at once.
2. When one spending slider pushes others down, the port keeps those too as the
   person's orders. The original keeps only the one that was moved.

Steps:

1. **Confirm** both in the original's code, and settle when in the turn the
   records are aged against the autosave and the viceroys: a record read one
   turn off holds the viceroy a turn too long or too short.
2. **Load** the records of orders 4 and 6 (`original::empires`). A failing test
   first. A port game begun from such a save must still load: its turns were
   played from a start without them.
3. **Only the moved slider** is the person's. A failing test first. Orders in
   existing saves must play as they did, so the new meaning needs a new order.
4. `PROTOCOL`, a kept save and `PastRules` as `docs/decisions/save-format.md` says.
5. Tests here and the save-gated ones on the PC; then the KLACKON turn 200 to 207
   stretch again, against QA's bank figures (T205 1.5-2.5k against 3.2-5.1k).
6. Notes, plan row, handoff, one pull request.

Known before the fix: KLACKON's turn 200 save and the original's autosaves of
turns 201 to 205 hold no record of order 4 or 6 at all (only order 61), so fault
1 cannot be what lowers the port's tax revenue there.

## Result (2026-12-25)

**In the original's code.** Both faults confirmed, and a third found.

| | Original | Port before |
|---|---|---|
| Records in a save | used as saved (`0x5cd8e0`) | dropped |
| Which sliders are the person's | those with a bit in `0x958fe8`, set by a drag or an arrow, also if put back or pushed later | every share that changed |
| When the records age | after the turn's orders, before the autosave (`0x6737c4` in `0x4ac190`) | as the next turn was played, so a tax order was read one turn too young |

Details: [`orders-espionage-aging.md`](../reverse-engineering/orders-espionage-aging.md),
[`government-unrest-research.md`](../reverse-engineering/government-unrest-research.md),
[`ui-layouts.md`](../reverse-engineering/ui-layouts.md).

**Against the original's saves.** The turn 5 save of `early-unrest.md` played on in the
port: the home tax after each opening is 248, 246, 244, 242, 231 and 220 thousandths, the
rates in the original's own saves of turns 6 to 11 exactly. The build before opened it at
240.

**KLACKON turn 200.** No turn differs with the change, as the save holds no such order, so it
does not explain QA's lower tax revenue (that is the dice: [`food-turn-202.md`](food-turn-202.md)).
Played with no orders (`kept_orders.rs`), the
port's bank and taxes against two runs of the original:

| Turn | Port bank | Original's bank | Port taxes | Original's taxes |
|---|---|---|---|---|
| 201 | 1,955,718 | 1,955,852 | 47,192 | 47,306 |
| 202 | 1,990,813 | 1,988,895 | 47,541 | 46,911 |
| 203 | 2,029,068 | 2,033,847 and 2,034,227 | 47,785 | 46,127 and 46,500 |
| 204 | 2,071,695 | 2,099,916 and 2,089,748 | 47,855 | 45,325 and 46,185 |
| 205 | 2,147,943 | 2,157,779 and 2,142,724 | 48,200 | 45,896 and 46,594 |
| 206 | 2,195,160 | 2,192,300 | 50,996 | 46,423 |
| 207 | 2,249,948 | 2,235,714 | 52,677 | 45,753 |

Here the port's taxes are not lower than the original's; from turn 206 they are higher.

## Follow-up: a slider forgotten when the planet is opened again (2026-12-25)

QA saw both games on turn 200: with Achird I's screen closed and opened again the original
is back at 4% on turn 201, the port kept 9%. The original's fault is to be kept.

Steps: read when the marks are cleared and which other orders are forgotten so; a failing
test; the port's change; notes; one pull request.

**Which orders.** Forgetting takes an order with `+0x10` not 0 that replaces a waiting one.
Of the seven callers of `0x6fbc80` only two send such: the planet's spending (6) and the
Technology screen's school sliders (57). Nothing in play reads whose 57 is for a person after
turn 1. The planet's, empire's and systems' taxes, the regions' orders and the finance
screen's are always the person's. Not settled: a few senders take the order's type from a
variable and were not followed.

**In the port.** `Hud::planet_loads` tells when a screen takes a planet's figures in, and
`Session::planet_loaded` then turns this turn's `SetSpendingShare` for it into
`PushSpendingShare`. Orders and turns are as they were, so `PROTOCOL` stays. A tax rate put
back in a later visit is now an order, as in the original.
