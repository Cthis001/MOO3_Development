# The fought planet and its moons in a battle (row 8.1)

Since network protocol 57 a battle's map holds the planet fought at and its moons. The moons
stopped movement and fire unseen, and so did a planet without a base.

1. Read how the original draws them: size, outline, colours, turning, health bar
   (`0x46b480`, `0x5ab040`, `0x537040`, `0x520e80`). Done; in
   [`combat-and-columns.md`](../reverse-engineering/combat-and-columns.md), "Planets".
2. Keep them in the battle's film (`Film::globes`): place, holder, which body. The film is
   neither saved nor sent, so no protocol change. Done.
3. Draw those that are not in the fight with the other pieces, by depth, with an outline and no
   health bar; the pointer and a box do not find them. Balls and outlines take the body's own
   size. Done.
4. Test it, and look at two battles at Pinell on the turn-200 and turn-202 KLACKON saves: V has
   no base, IV has one. Done.

QA did not find the planet in build 4d4040a (2026-12-27):

5. Do QA's steps in a window. The planet is there; the camera had not zoomed out, as it lost
   taps shorter than its step of 40 ms. A tap counts for one step now, on the galaxy map too.
   Done.
6. Set QA's pictures of the original beside the port's. Sizes and distance agree. The outline
   of a planet or moon pointed the wrong way and was all behind the ball: put right. Done.
