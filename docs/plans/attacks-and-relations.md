# Attacks and diplomatic relations (rows 8.1 and 8.4)

Question from QA (build af87294): the port lets the player take a planet of an
empire it only has Diplomatic Channels with, and an empire with a Trade
Agreement bombards the player every turn. Is that the original's rule?

## Plan

1. Check the hostility rule (`0x5be180`) in the listing, and who asks it.
2. The player's missions: does finding battles (`0x4d0a50`) or the scheduler
   look at the relation beyond that?
3. Computer empires: at which relations their military picks targets and
   missions.
4. Effects: every writer of the stance, and what a battle, a bombardment and an
   invasion do to relations.
5. Compare the port point by point, and against QA's saves.
6. Fix what differs; else record it. Tests, plan row, handoff, merge.

## Outcome

| Question | The original | The port |
|---|---|---|
| Who may the player attack? | Anyone without a treaty or enforced peace (`0x5be180`); Diplomatic Channels and a Trade Agreement do not count | Same |
| Who may a computer attack? | The same, if its border policy is not a quiet front; a trade agreement makes it a quarter as likely (`0x630d20`) | Same |
| Do they keep attacking a trade partner? | Yes: seen in its own saves, turns 86 to 99 | Same |
| Does an attack declare war or break an agreement? | Never: only a declaration read does (`0x5b34a0`) | Same |
| Does it lower the relation? | Losses lower the victim's casus belli and add to its "means war" | Same |
| Does it keep a war going? | Yes: every battle puts the quiet turns back to 0 (`0x5bec80`) | **No, fixed** |

QA's game (saves 86, 87 and 92, played again): the Githi's war was declared on
turn 60 and lapsed on 69, because the battles of 63 to
65 did not count. The rest of what QA saw is the original's rule. Saves of older
builds play their turns by the old rule (`PastRules::battles_let_wars_lapse`).
How battles are fought is untouched.
