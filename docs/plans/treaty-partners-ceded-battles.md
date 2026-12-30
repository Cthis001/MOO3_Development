# Plan: a treaty partner's planet and a ceded battle (rows 7.4 and 8.1)

QA (99c93d67, protocol 119), two players: the host gave Phoelix VI away and left its fleet in orbit. With a trade agreement and no war, the
Combat Scheduler had "Assault Planet" picked, and the ceded battle ended with the planet bombarded, on turn 86 and later. Does a treaty stop
that in the original?

## Steps

1. The original's code: who fights (`0x5be180`, asked by find battles `0x4d0a50`), the computer's mission (`0x634c50`), and the border policy
   it goes by, for a person too (`0x6378f0`).
2. The original's saves: each person's policy against the stance; fleets at the planets of an empire they have an agreement with, and what
   came of it a turn later.
3. QA's saves: the stance, the agreement, the policy and the missions.
4. Where the port differs: fix it behind the next protocol, the old rule kept for older saves. If nowhere: a test that keeps the rule.
5. `driver.sh parity`, the client's `planet_screen` tests, older saves, handoff, one pull request.

## Outcome, 2026-12-30

**The port differed. Fixed with `PROTOCOL` 125.**

| With | Do the two meet in battle? | The computer's mission for a person, original | Port before |
|---|---|---|---|
| Pact, alliance, enforced peace | No | none | the same |
| Trade agreement only | Yes | Defend beside a planet of one's own, else Blockade: called off | Assault where one has a planet and is strong enough |
| Nothing signed | Yes | Assault where one has a planet and is strong enough, else Defend; with no planet there, Blockade | the same |
| War | Yes | Assault what it is strong enough for | as with nothing signed |

**Why.** The mission goes by the side's border policy towards the other (`0x634c50`, step 6: a quiet front assaults nothing). As each turn
opens, a person's own AI player (`0x6378f0`) gives every relation whose stance has changed the stance's `DefaultBorderPolicy`: 1 with nothing
signed, 0 with a treaty, 2 at war. A trade agreement alone counts as a treaty there, though not for who fights (`0x5be180`). The port left
this step out for a person, so their policy stayed at 1.

**In the original's saves.** 20 games with a person who gives no orders: all 602 relations with a noted war are at 2, all 3,629 neutral ones at 1.
In QA's KLACKON saves three wars begin, and each time the policy goes from 1 to 2 a turn later. None of these games has a person sign an
agreement, so the 0 with a partner rests on the code, which takes all four from the same table.

**QA's game** (turn 93, host, a trade agreement in force), played on: the first turn after loading still has the old policy and bombards, as it
was stored. From the second turn the policy is 0, both sides are to defend, the battle is called off and nothing is bombarded.
