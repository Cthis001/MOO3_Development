# Handoff: the Victory screen has a policy the turn it is picked (part of row 7.14), 2026-12-28

Status lives in [`docs/project-plan.md`](../../project-plan.md).

## What this thread did

[Plan](../../plans/victory-policies-at-once.md). Client only: no turn rule, order, protocol or save change.

* **Victory's OVERVIEW has the player's own policies the turn they are picked.** QA saw "Peace And Prosperity" there after
  picking Limited War on Finance, where the original says "Limited War". The original does an order at once on the
  player's own game (`0x6faf70`); the port's screen read the game without the waiting orders.
* Government Type and Forced Labor Policy had the same fault and are right now too. All three were watched in the running original on
  the Ithkul turn 10 save.
* The Ithkul saves hold Peace And Prosperity (turns 1 and 10 read), and both games show that until a policy is picked. The
  Klackon turn 200 save opens on the New Orions, whose Holy War is in the save, so it agreed all along.

## Left

* The other items of QA's Ithkul report are not looked at here: Nasak IV's Government DEA on turn 5, the "Government x1 IP"
  source on turn 6 and an Industry DEA's turns left on turn 4, and the research split on turn 1.
* Other lines that a waiting order should change at once may exist on other screens; only Victory's OVERVIEW was gone through.

## Traps

* When QA says a screen differs, ask what was clicked before it: the save alone showed the same words in both games.
* `MOO3_RE/mpe91`: `orig.py start`, `s0.py` to `s5.py` pick the policies in the original and picture Victory after each;
  `port.sh` does the same in the port without a window.
