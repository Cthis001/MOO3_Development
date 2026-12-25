# Handoff: the `m` key, the HISTORY graph and Deploy Expedition (row 7.14), 2026-12-25

Status lives in [`docs/project-plan.md`](../../project-plan.md).
Plan: [`docs/plans/victory-controls-m-key.md`](../../plans/victory-controls-m-key.md).
These are faults 10, 11 and 12 of the controls audit (PR 568).

## What this thread did

* **`m` key** (fault 12). Shows the notes of the screen that asked last, again, and presses the
  box's button while one is up. The DON'T SHOW check now changes NEXT to CLOSE and back.
  Rule: [`masters-notes.md`](../../reverse-engineering/masters-notes.md), "Showing a note", 6 and 7.
* **HISTORY graph** (fault 11). A click picks the turn; both scroll bars work (arrows, track, thumb)
  and the wheel scrolls up and down. The end game screen's HISTORY box has the same.
  Rule: [`ui-layouts.md`](../../reverse-engineering/ui-layouts.md), "The HISTORY graph (QA v14)".
* **The empire list beside it.** Its bar had no thumb and did nothing, and the wheel never reached the
  tab (`main.rs` compared the open frame's name with the screen's). Both work.
* **Deploy Expedition** (fault 10). Nothing was missing after PR 569, so no code changed.
* Quirks of the original kept, and one not copied: end of the list in
  [`original-bugs.md`](../../original-bugs.md).

## What was seen, and what was only read

In the client with the original's files and the KLACKON turn 200 save. Pictures are in
`MOO3_RE/victory-controls/shots`; `before-*` is main d1347ad4.

* In a real window, with posted clicks, keys and wheel: `m` on the SitRep, Victory, HISTORY and the
  map; `m` typed into the save name and ship design name boxes, which opens no note; the check's NEXT and CLOSE; the click on
  the graph; both bars; the wheel over graph and list.
* Drawn offscreen with scripted clicks: the end game screen, and Deploy Expedition. One press and two
  presses add their lines at once (Antaran Task Force 4 and 5, 1 ship each); after END TURN the lines
  are the same. Of 60 presses 40 sent one, and the rest did nothing, as `0x62d0a0` does with no ships.
  The size list and the button do not change, as `0x45e790`.
* The original's side is read from its code. It was not run. (Since watched: clicks on the graph, both
  bars and every arrow, see [`victory-held-arrows`](../victory-held-arrows/handoff.md). The port's
  screen lay a pixel off, so a click could pick the turn before.)

## For the next QA

* On the original, turn 200, Victory, HISTORY: press the left arrow of the bar along the foot once.
  The graph should jump back about 50 turns.
* On the original: open a planet, close it, press `m` on the map. The planet screen's note should show.

## Left

* **STATUS tab, list of expeditions**: its scroll bar is dead, and from about 11 lines the list runs
  over the tabs below. A person sending many one-ship expeditions gets there.
* Arrow and page keys that scroll the bar under the pointer, on any screen.
* Dragging panels about (left out by the brief).
* A window that nobody touches for about 15 seconds came out black in `PrintWindow` pictures, with
  main's build too. Whether a person would see it is not known; it may be only that way of taking
  pictures.
