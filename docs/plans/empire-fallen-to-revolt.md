# Plan: an empire that fell to "Revolt" in three turns (rows 5.7, 9.20)

QA's Sakkra game (2026-12-26, build `07de6f0`): on turn 87 the tax went to 45% on
one planet, 20% on the systems and 30% on the empire, and the unrest budget to 0.
On turn 90 the game was over: "Your empire has fallen: Revolt".

1. **Is that the original's rule?** Read the code of the tax unrest, the unrest
   check, the ownership check and the death again, and replay QA's save turn by
   turn beside it. **Yes, all of it**; nothing changed
   ([`government-unrest-research.md`](../reverse-engineering/government-unrest-research.md),
   "How fast high taxes end an empire").
2. **What is the player told?** The same lines in the same order: 8 planets with
   wrecked buildings on turn 88, and each planet that left. They stand below the
   turn's research, building and battle lines, which is why QA did not see them.
   Nothing warns of the end itself, in the original either.
3. **The end game screen**: wrong, and fixed. It showed the player's figures from
   before the last turn (52 people, 567 production points, turn 90). The original
   takes them as the empire dies, when its planets have left: 0, 0 and turn 91,
   with the treasury and place of that moment
   ([`victory.md`](../reverse-engineering/victory.md), "The end game screen").

No turn rule changed, so `PROTOCOL` stays and saves play on.
