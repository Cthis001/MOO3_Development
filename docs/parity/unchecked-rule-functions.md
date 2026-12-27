# The rule functions nobody had checked (plan row 9.94)

cthis asked (2026-12-24) for the 377 rule functions the structure chart counted
as unchecked to be settled: in the port, not needed, or a rule the port is
missing. Plan: [`../plans/unchecked-rule-functions.md`](../plans/unchecked-rule-functions.md).
Status lives in [`../project-plan.md`](../project-plan.md). No game code was
changed by this row; the gaps below are for cthis to choose from.

## Result

387 functions got a verdict in [`function-verdicts.tsv`](function-verdicts.tsv)
(row column `9.94`): the 377, and the 10 the chart called partial. With the
port at `081bbff` the chart now has no unchecked rule function.

| Verdict | Functions |
|---|---|
| Covered: the port does it | 239 |
| N/A: not a rule | 125 |
| Gap: the port lacks it or does it differently | 23 |

| Area | Covered | N/A | Gap |
|---|---|---|---|
| Space combat | 74 | 32 | 13 |
| Economy and population | 71 | 23 | 6 |
| Galaxy and specials | 22 | 17 | 0 |
| Diplomacy | 22 | 10 | 0 |
| Victory and reports | 11 | 11 | 0 |
| Ground combat | 9 | 9 | 0 |
| Leaders | 4 | 9 | 0 |
| Ships and task forces | 7 | 4 | 0 |
| Events, Antarans, New Orions | 7 | 1 | 1 |
| AI | 5 | 2 | 0 |
| Senate | 5 | 2 | 0 |
| Research | 0 | 2 | 3 |
| Turn, orders, tables, espionage | 2 | 3 | 0 |

The N/A ones are destructors and constructors, screen and drawing code, save
and network copying, developer test screens, and code nothing in a shipped game
reaches.

## How it was done

* **146 with thin or no notes** were decompiled with Ghidra on cthis's PC and
  read with their callers. Their detail, the reasons for each N/A and the
  limits of that reading are in
  [`unchecked-rule-functions-from-code.md`](unchecked-rule-functions-from-code.md).
* **241 that a write-up already explains** were judged from the write-up's
  passage and the port's code, not from the decompiler again. A write-up that
  is wrong about one would carry over. Fourteen of the 146 above were first in
  this group and were moved because their write-up said too little; two of
  those write-ups turned out to be wrong.

## The gaps outside battles, ranked

Ratings: 1 changes most turns, 2 common situations, 3 rare or only what a
screen shows, 4 unreachable. Nothing rated 1 was found.

| # | Rating | The original | The port | Function | Plan row |
|---|---|---|---|---|---|
| 1 | 2 | A region that is lost (its planet conquered, broken away or given away, or the region taken in a ground battle) has its system seat and imperial seat buildings destroyed. A seat never changes hands | The buildings stay, so whoever takes a capital gets its seat, and the new owner's governor never builds one | `0x6a2eb0` | 9.95 |
| 2 | 2 | Each turn the planet AI empties every zoning place marked queued whose area is not among the first four items of the improvement queue, and takes that area out of the queue. An area queued fifth or later is gone next turn, on a person's planets too | No such step: long queues stay as they are | `0x6aea70` | 9.96 |
| 3 | 3 | A finished system seat on another planet makes that the system's main one; the old main planet gives up its system seat and `System` buildings and gets their cost back | The main planet moves; the old one's buildings stay | `0x6a53e0` | 9.95 |
| 4 | 3 | When an empire dies, each region it held on another empire's planet goes back to the planet's owner, at Unrest2 | The regions stay in the dead empire's name until its slot is used again | `0x6a56f0` | 9.97 |
| 5 | 3 | Research tab: a click on a school's lock toggles it | The lock is kept and shown, and a click does nothing | `0x458560` | 9.98 |
| 6 | 3 | Research tab: a press on a slider's track moves the thumb 5 pixels towards the pointer, and goes on while held; the share on release is `trunc((left + 7) / 74 x 100)` | `research.md` says neither is ported | `0x458320` | 9.98 |
| 7 | 3 | A project whose funding is set to 0 after an overrun gets a new cost, share and overrun roll | Zeroed, nothing rolled again | `0x55fe20` | 9.98 |
| 8 | 3 | A removed special's name is taken out of the planet's two name slots; a ruin's is not, so its mark stays (original bug 136) | The port keeps no name slots and shows the specials still there. Left out on purpose | `0x693ee0` | none |
| 9 | 3 | The planet AI's spending split gives up when what is left after pollution clean-up is under 1 | It tests the budget alone; differs only for a budget of about 1 AU | `0x69f350` | 9.98 |

**Since then** (2026-12-25): gaps 1, 3, 4, 7 and 9 are ported
([plan](../plans/missing-non-battle-rules.md)), and gaps 5 and 6 (#570). A seat
pays back half its cost, not all of it (gap 3).

Gap 2 is read from the code and was not seen in play, and half of it cannot be:
no improvement queue gets a fifth item. The build window takes three, ADD TO
REGION only zones a place (and is grey when every empty slot is built on or
zoned already), and the governor stopped at two in all the original saves
looked at. The other half does not come up either: a planet given away in the
original had its queued place opened by the handover itself (`0x6a2c40`), so no
queued place is left without its item. The port did not open it, and now does
(row 9.96). The seat a lost region loses (gap 1) was seen in the same tests.

## The gaps in battles (in progress with row 8.1)

Fourteen, all known to the plan already except the last two.

| The original | The port | Functions | Plan row |
|---|---|---|---|
| The shooting AI fires what is ready on ticks 1.5 s apart with jitter (5 s in a battle nobody plays) | Each weapon fires the instant it is ready, so battles are over sooner | `0x54e730` | 9.12 |
| A shot waits while something lies on the line of fire | Nothing blocks a line of fire | `0x54e3e0`, `0x5aef10` | 9.12 |
| Detection: every few seconds each ship and base looks for each enemy; one not seen is hidden | Both sides see everything | `0x552740`, `0x5522b0`, `0x53cf90` | 9.68 |
| Ships of a task force stand in three rings, each with a shape and spacing | A task force moves as one point; only the picture draws formations | `0x530c60`, `0x53dd20` | 9.13 |
| Other task forces are obstacles for the path finder | Planets only | `0x5b0680` | 9.13 |
| The camera's follow key, next task force key and group number key | None of them | `0x4d7f00`, `0x4d8020`, `0x4d8250` | 9.29 |
| A battle ends at once when neither side can do harm | It runs on until its time is up | `0x542a40` | 8.1 |
| A star's system ships (up to 18) fight as one pseudo task force | Each fights as a ship with no task force | `0x525970` | 8.1 |

Already Gaps before this row, and unchanged: the order sort (`0x61ca30`, kept
out on purpose) and the battle's debris models (`0x4d94e0`, row 9.15).

## Found on the way

* **The chart's "partial" can be a false alarm.** It marks a cited function
  partial when a comment near the address says "the port has no ...". The
  finance adviser (`0x61e6d0`) and the scheduler (`0x47f840`) are fully
  ported.
* **Possible bug in the original**, not yet in `original-bugs.md`: a player who
  drops out of a network game has their planets bombarded again, committed or
  not (`0x4b6c80`), the same fault as row 106. The port does not do this.
* **Four slips in the write-ups** were corrected: the region reference
  `0x6c1990` does not read the blockade mark; the two callers of `0x475bd0`
  are now read; `0x6964d0` is never called; the governor's run lacked the call
  of gap 2. One is left: the comment on `ScrapShips` in `command.rs` gives
  order 75 for an orbital, where the original uses 74.
