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

## Outcome (2026-12-24)

Every item the port listed was a true candidate: the project states read from
the save were right. The port took the wrong ones of them. The original takes
the first two (`0x457ebe`), the port took three; and the original walks the
technologies by their ids' last letters, the port by the sim's own order.

| School | Candidates in the original's order (shown first) |
|---|---|
| Economics | **StockExc, HonyWare** |
| Mathematics | **Plas15M2, ECCM_3**, then ECM_3 and four more |
| Energy | **FtrWpn03, FrcFld04**, then four more, ArmrBtlS (Battle Suits) among them |
| Biology | **RecycleM, CloneCpl**, then two more, PsiSigDp among them |
| Physical | **ImMass10, APWrHd03**, then nine more, ArmrBtlS and RoboFact among them |
| Social | **NonLinTh** |

A second screen of the original, at turn 20 in another game, shows Securities
Board (SecurBrd) over Advanced Policy Theory (PolicyTh): the same order. Its
save is gone, so its other schools could not be checked.
