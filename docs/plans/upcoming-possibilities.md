# Technology screen: UPCOMING POSSIBILITIES (7.14)

Goal: each school's RESEARCH tab lists the same upcoming items as the
original, in the same order. The case is the KLACKON save of turn 200.

| School | Original | Port (acfa810) |
|---|---|---|
| Economics | System Stock Exchange, Honeycomb Warehousing | the same two, swapped |
| Mathematics | Hellfire Cannon Miniaturization II, ECCM III | also ECM III (second) |
| Energy | Fighter Graviton Beam, Class IV Shield | Battle Suits, Continuous Hellfire Cannon, Iridium Fuel Cells |
| Biology | Recycling Microbes, Cloning Complex | also Psi-signature Dampening Field |
| Physical | Improved Rail Gun, Armor Piercing Neutronium Warhead | Battle Suits, Robotic Factories, Armor Piercing Neutronium Warhead |
| Social | Nonlinear Thinking | the same |

## Steps

1. Read the original's code: the school press (`0x457a00`), the list it
   asks for (`0x55be80`, then `0x55b800`), and anything that sorts, picks
   or cuts it. The port's `main_screen::upcoming` takes the first three in
   sheet order whose requirements touch the school at all; that is a guess.
2. Read the save: for every item above, its tree bit, the empire's own
   requirement list, the project's state, and the empire's field levels.
   Explain every item in or out of the original's lists.
3. A failing test with invented rules for each rule found, and one on the
   save itself, skipped without it.
4. The fix at its cause.
5. Compare the six lists again on the turn 200 save, and check at least one
   other save against the original.
6. fmt, clippy with `-D warnings`, tests. `ui-layouts.md`, the plan row,
   `handoff.md`; pull request, merge when Windows and Linux pass.
