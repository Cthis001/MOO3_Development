# Plan: landing with no troops left (part of row 8.2)

QA, PSILON turn 176 on main 3fcf69d: the defences destroyed the only troop transport in the
space battle. ORBITAL ATTACK still offered LAND TROOPS and said "All ground forces have been
deployed.", and a ground battle opened with 0 units on PSILON's side.

## Found

Played again from QA's turn 175 save (Assault Planet at Khumba, Control Combat, LAND ALL
TROOPS): the same.

| Question | The original | The port before |
|---|---|---|
| When a lost ship's troops go | When the sectors clear their lists (`0x49cb30`, `0x49ba50`): before the space battles (turn step 8) and at the turn's end (step 14). The battle's results only mark the ship dead (`0x4622b0`), so its troops are aboard through the landings | Right after the battle, leaving an empty force |
| When LAND TROOPS and LAND ALL TROOPS are lit (`0x442050`) | As the screen opens: a task force of the side with forces aboard that the battle did not destroy (`+0x1e`, `0x46cde0`) | Any task force with a force, even an empty one |
| What a press lands (`0x43ec70`) | Every task force that came with forces, the destroyed too | The same, the forces empty |
| What it says | `BTRTROOP` after every LAND ALL TROOPS | The same |
| AI Control (`0x637080`, `0x637770`) | Weighs and lands every force, those of destroyed transports too | Those left |
| Whether a battle opens | For any landed force; no rounds with 0 units on a side (`0x599260`) | The same |
| The defender's list (`0x441480`) | Every unit type in one order, militia sixth, below the five rows in view | The same: the 9 units are militia |

So the fault is the port's early loss of the troops, and its offer not asking who survived.

## Steps

1. Failing tests: the buttons after a battle that destroyed the only transport, and
   what lands by AI Control.
2. Take a lost ship's troops away where the original does, and light the buttons by the
   survivors.
3. Protocol 49 (48 is another thread's), the old rule kept in `PastRules`, a
   `rules-49.moo3save`.
4. QA's save again, the parity floors, a soak.
