# Plan: the Victory screen has a policy the turn it is picked

Row 7.14 of [`project-plan.md`](../project-plan.md), from QA's Ithkul report (item 1). Client only: no turn rule, order,
protocol or save change.

| What QA saw | Why |
|---|---|
| Victory > OVERVIEW says "Peace And Prosperity", the original "Limited War", and the port's Finance says Limited War | Limited War had been picked that turn. The original does the order at once on the player's own game (`0x6faf70`), the port's Victory screen read the game without it |
| Klackon turn 200 and Trilarian turn 41 agree | No pick had changed the lines read there (the Klackon save opens on the New Orions, at Holy War), so both show what the save holds |

## Steps

1. Read the original: OVERVIEW (`0x45d2c0`) shows the empire's `+0x14c` as it stands, and Finance orders it as it closes.
2. Watch it: on the Ithkul turn 10 save, Victory before a pick, after Limited War, after Monarchy, and after Disallowed.
3. Military-Political Economy, Government Type and Forced Labor Policy go by the player's waiting orders, for the player's own
   empire only. Test them.
4. The same clicks in the port on the Ithkul turn 1 and 10 saves, and none on the Klackon and Trilarian ones.
