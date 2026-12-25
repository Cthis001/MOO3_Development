# Handoff: the missing rules outside battles (rows 9.95, 9.97, 9.98), 2026-12-25

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoff before (Planets
arrows, research sliders) is in
[`docs/handoffs/planets-research-controls/`](../../handoffs/planets-research-controls/handoff.md):
its "Left" still stands, and so do the older handoffs it names.

## What this thread did

Plan: [`docs/plans/missing-non-battle-rules.md`](../../plans/missing-non-battle-rules.md).
Gaps 1, 3, 4, 7 and 9 of
[`docs/parity/unchecked-rule-functions.md`](../../parity/unchecked-rule-functions.md):

* A region its owner loses has its system and imperial seats destroyed
  (`planet_buildings::lose_seats`).
* A system seat finished on another planet: the old main planet gives up its own
  seat for half its cost and its `System` buildings for all of it
  (`demolition::give_up_seat`, `homeworld::move_main`).
* A dead empire's troops on others' planets go with it, and the regions it held
  there are the owner's again (`GameState::end_occupations`).
* A project killed after an overrun is rolled again (`Project::kill`).
* The spending split gives up when the clean-up takes all the money
  (`Pollution::spendable`).

`PROTOCOL` is 26. `PastRules::before_lost_seats` keeps all five off for turns of
older saves.

## Left

* **Row 9.96**, places left queued when a planet changes hands (`0x6aea70`): not
  ported until a gift in the original shows it. The QA steps were given to the
  coordinator: gift Tarsin V and Que II on the KLACKON turn 200 save, and keep
  the autosaves. The same saves should show Que II's seat gone. The step runs in
  every planet's AI run, a person's too, after the scrapping and before the
  queue is checked. When ported it needs its own `PastRules` field and protocol.
* An imperial seat finished on a planet that is not the capital moves the capital
  in the original and pays for the old seat (`0x675d10`). The port does not look
  for it; the build rules offer that seat only to the capital, so it should not
  come up.
* When a region goes to an empire that keeps slaves, or to nobody, the original
  drops something from its areas' lists (`0x6c16a0`), perhaps forced labourers.
  Not read.
