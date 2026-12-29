# Plan: the last turn's battles before the game ends (rows 5.7, 9.20)

QA, 2026-12-29, `kl206.gam` (KLACKON, turn 206), after END TURN:

* the original: "Resolving Remaining Space Combats", the SPACE COMBAT PHASE with 10 battles, the BOMBARDMENT PHASE, a short
  dark film, "Your empire has fallen: Revolt";
* the port: the film and the same end screen at once, no scheduler.

## Steps

1. Find in the original's code when the fall is decided, and what reads it.
2. Find what the port does otherwise: the turn's order, or only what is shown.
3. Fix it for every end of the game, and test it with a turn played again.
4. A network game in which a player falls: both machines the same, and the other plays on.
5. QA's save in a client window, before and after.

## Outcome (2026-12-29)

**The original** (`tGameStateProcessGameTurn`, `0x4d2390`): the space battles are step 8, the bombardments 9, the ground battles
10 to 13. Unrest, revolts, the election and the deaths come in step 14, the ageing (`0x4ac190`). An end only sets a flag
(`0x9eb991`; `0x4ae1b0` a death, `0x4ae400` a win), and the one reader is the playing state as it comes back after the turn
(`0x4d0280`), which then gives way to the end game. So no end of any kind, not even an artifact won in a ground battle, skips a battle.

**Can the battles change the end?** Yes. The revolt is rolled after them, on planets and unrest as they left them.

**The port** played the turn in the same order. It opened the film and the end screen as soon as the turn was worked out, over the
scheduler, for every end. Now they wait until the player is done with the phases, and go by the turn as last played. The film of a
Senate or an Antaran X waits too: it belongs to the turn's end.

**A network game** gave the turn's result only after its phases, so its order was right. Test
`a_player_who_falls_fights_the_turns_battles_first`: a falling guest goes through all three phases, both machines have the same
state, the guest leaves, and the host plays on.
