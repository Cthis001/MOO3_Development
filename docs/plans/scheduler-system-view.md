# Plan: the combat scheduler's SYSTEM VIEW (9.29, 9.28)

SYSTEM VIEW for SELECTED BATTLE was always grey. In the original it picks the planet
a side assaults.

1. Read the original (`0x47f0d0` to `0x47f5c8`, `0x48fb00`): written up in
   [combat-and-columns.md](../reverse-engineering/combat-and-columns.md), "SYSTEM VIEW".
2. The order: `Command::BattleTarget` (tag 140), kept in `BattleOrders::aims`, used in
   `battle::plan`, passed on in a network game until the battle starts. Protocol 55 and
   its kept save. No rule of a turn changes without the order.
3. The client: `Phase::system`, `scheduler::system_click`, the star system screen's
   drawing in a rect of its own, the two cursors.
4. Tests, then a try in a running window on the staged KLACKON battle.

## After the first build (2026-12-26)

The view drew the game after the turn, so a planet picked for assault turned the winner's
colour before the battle (seen at Pinell VI on `qaB_landing_orig_t202.gam`), and could not be
picked again.

1. Keep the game before the turn while its battles are to be fought, here and over a network.
2. Draw the view and take its clicks and cursor from that. A star reached this turn is known.
3. Test it; try the same save again.
