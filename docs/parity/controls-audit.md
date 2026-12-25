# Controls audit: what looks right but does not work

Asked for by cthis on 2026-12-25 after the Shipyards screen turned out to
show the original's buttons without doing what they do. This is the list of
such controls across the client, worst first. It finds and reports only;
no fix is in it. Plan: [`docs/plans/controls-audit.md`](../plans/controls-audit.md).

Checked against `origin/main` at `d1347ad`. The text below describes the
port as it was then.

## Status on 2026-12-25: all twelve faults are fixed

| Fault | Fixed by |
|---|---|
| 1. New task force only after END TURN | #569 |
| 2. Confirmed design shows nowhere | #572 |
| 3. MARK OBSOLETE | #572 |
| 4. Design name box | #572 |
| 5. CLEAR QUEUED | #572 |
| 6. Planets tab jump arrows | #570 |
| 7. Research locks | #570 |
| 8. Research slider thumbs | #570 |
| 9. Calling a colony ship back | #570 |
| 10. Deploy Expedition | #569 (checked again in #574) |
| 11. History graph click and scroll bars | #574 |
| 12. The `m` key | #574 |

The root cause has its general fix too: `Session::view()` (#569, widened
in #572) is the game with the waiting orders that show at once already
carried out, and screens draw from it.

Of the table of smaller differences (13): "DISCARD CHANGES?" is done
(#572). Panels can be dragged about (row 7.14, 2026-12-25,
[plan](../plans/panel-dragging-and-last-controls.md)). Ship Design's Stealth
filter and held arrows are still open (said so in #574 and #572). The
table's other rows were not looked at again after the fixes.

## How it was done

1. Every control was listed from the original's own layout files
   (`DataTags.mob`): 2,579 controls in 43 screen files (buttons, tick boxes,
   radio groups, drop-downs, sliders, spinners, text boxes, lists, drag and
   right-click hooks). The port draws 234 of the 497 layouts.
2. Each control's rect name was looked up in the client, and the handler
   read down to the order (`Command`) or the client state it changes.
3. Every `Command` the client gives was checked for a read-back: does any
   screen show the order while it waits for END TURN?
4. The original's handler was found through the control's hook name (the
   original attaches callbacks by that name) and read in a disassembler.

Sorting, as asked: **dead** (does nothing), **silent** (takes effect only
at END TURN and nothing on screen says so), **differs** (does something
else than the original), works.

Confidence: **read both** means the port's code and the original's handler
were both read. **Port only** means the port's side is certain and the
original's side comes from the layout, its help text or an earlier note.

## The root cause behind most of the list

In the original a click acts on the player's own copy of the game at once
and also records an order for the turn. The port only records the order
(`Session::queue`) and applies it at END TURN. Each screen therefore has to
fold the waiting orders into what it draws, one order at a time, by hand.
Where a screen does that, the control feels as in the original (planet
screen, budget, policies, personnel, fleet moves, colony targets, build
queues). Where it does not, the control looks dead. There is no general
"game as it will be after my orders" view; the only one
(`main_screen::fleets_after`) is used by the task force window alone.

A single fix of that kind (draw every screen from the game with the
player's waiting orders already applied) would clear faults 1, 2, 3, 5 and
10 below together and stop new ones of the kind.

## Faults, worst first

### 1. A new task force does not exist until END TURN (silent)

- **Port**: ACCEPT gives `Command::FormChosenTaskForce`
  (`task_force_window.rs:773`). Only the task force window itself counts the
  waiting order (`task_force_window.rs:304`, `main_screen.rs:902`). The
  galaxy map, the system's FORCES list, the FLEETS tab and the planet's
  military panel show nothing, so the new force cannot be picked or sent
  anywhere on the turn it is made. Every new force loses a turn.
- **Original**: ACCEPT (`0x4dd6f0`, set up in `0x4deef0`) makes the task
  force at once through `0x5a27d0` (the reserve's slot `+0x148` returns the
  new force, then one order per ship is recorded). It is in SHIPYARDS and in
  the star's lists at once. (Corrected after QA, 2026-12-25: it is not on the
  star map, and cannot be sent, before END TURN or the `b` key.)
- The same holds for ground forces put on transports or in a garrison from
  the GROUND FORCES window (`formation_window.rs:551`).
- Confidence: read both.

### 2. A confirmed ship design shows nowhere until END TURN (silent)

- **Port**: CONFIRM DESIGN gives `Command::AddDesign`
  (`main_screen.rs:4888`). No screen reads that order back: the design is
  not on CURRENT DESIGNS, not on any planet's build list, and no stripe
  says it was confirmed. This is why a custom ship "cannot be built".
- **Original**: `0x5185f0` checks the design and its name, adds it at once
  (`0x508d00`), draws the `ShipDesignConfirmedStripe` over the details and
  builds the CURRENT DESIGNS list again (`0x517cd0`).
- Confidence: read both. Belongs to the thread "Make Ship Design screen
  usable".

### 3. MARK OBSOLETE cannot be seen or taken back (silent)

- **Port**: the button gives `Command::SetDesignObsolete` worked out from
  the saved game only (`main_screen.rs:5590`, pressed at `main.rs:7221`).
  Nothing reads the waiting order, so nothing changes on screen, and a
  second press the same turn gives the same order again instead of taking
  it back. After END TURN the design is hidden (Hide Obsolete starts
  ticked), and the list never adds the original's mark to a name.
- **Original**: `0x518140` flips the flag at once (`0x50a760`, which also
  drops an earlier order for the same design that turn) and builds the list
  again. With Hide Obsolete off, an obsolete design's name ends in the
  game text `SDSCSLOB`, "(obs)" (`0x517cd0`). A second press clears it.
  Hide Obsolete starts ticked in the original too.
- Shift with MARK OBSOLETE clears the design's queued builds in both, so
  it starts working once the mark does.
- Confidence: read both. Ship Design thread.

### 4. A new design cannot be named (dead)

- **Port**: the name in the details box is only drawn
  (`main_screen.rs:5300`, `DESIGN_NAME`). No key reaches it; the only text
  box on the screen that takes keys is the speed box
  (`main.rs:14575`).
- **Original**: the details box holds an edit box (hook `EditText`).
  CONFIRM DESIGN reads the name from it and refuses a design with no name
  ("THIS DESIGN IS INVALID", `0x5185f0`).
- Confidence: read both. Ship Design thread.

### 5. CLEAR QUEUED shows no effect until END TURN (silent)

- **Port**: gives `Command::ClearDesignBuilds` (`main_screen.rs:5619`,
  pressed at `main.rs:7237`); the planets' queues go on showing the ships.
- **Original**: `0x516ac0` takes them off the queues at once.
- Confidence: read both. Ship Design thread.

### 6. Three of the Planets tab's jump arrows do nothing (dead)

- **Port**: only the Build Queue detail's two arrows are handled
  (`main_screen.rs:7349`, `TO_BUILD_LISTS`). The arrows on the
  Classification (`ToClassR`), Economic (`ToPEconR`) and Military
  (`ToPMiltR`) details are drawn, and a click on one just picks the line.
- **Original**: all share one callback, `0x4ca4e0`: it opens the planet's
  screen on its Classifications, economics or military panel (help texts
  `HTPSIDJC`, `HTPSIDJE`, `HTPSIDJF`: "Jump directly to this planet's …
  panel").
- Confidence: read both.

### 7. The research lock buttons do nothing (dead)

- **Port**: each school's lock is drawn from the save
  (`main_screen.rs:302`, `FndLockR`) but a click is not handled, and there
  is no order to set a lock. The rules do honour a lock that a loaded save
  carries (`moo3-sim/src/research.rs:522`).
- **Original**: `0x458560` (set up in `0x458c70`) sets or clears the
  school's lock at once (`0x58c580`), so the other sliders stop taking from
  it.
- Confidence: read both.

### 8. The research sliders move by their arrows only (differs)

- **Port**: the two arrows step a school's share (`main.rs:7388` to
  `7418`). The thumb cannot be dragged and a press on the track does
  nothing.
- **Original**: each line has a slider bar with a thumb (`FndLvThm`), so
  it drags.
- Confidence: port only (the thumb is in the layout; its handler was not
  read).

### 9. A colony or outpost ship cannot be called back (differs)

- **Port**: `system_screen.rs:1238`: "The port has no order that calls a
  task force back." Pressing SEND COLONY / SEND OUTPOST for a ship already
  sent does not recall it.
- **Original**: the button then reads CANCEL and calls the ship back
  (traced earlier, `docs/reverse-engineering/ui-layouts.md`, "calls it
  back").
- Confidence: read both (the original's side by the earlier trace).

### 10. A deployed Antaran expedition shows nothing until END TURN (silent)

- **Port**: Deploy Expedition on Victory's STATUS tab gives
  `Command::FormExpedition` (`main.rs:6715`). The table of expeditions is
  drawn from the saved game only (`main_screen::expedition_rows`), so the
  press shows nothing.
- **Original**: `0x45e790` sends the expedition at once (`0x62d0a0`) and
  builds the outbound list again, so its line is there at once.
- Confidence: read both.

### 11. The history graph cannot be clicked or scrolled (dead)

- **Port**: on Victory's HISTORY tab the turn arrows, the Y scale, the grid
  box, the empires' tick boxes and the "graph by" list work
  (`main.rs:15440` to `15503`). A click on the graph itself and the
  graph's two scroll bars (`PwGrfThm`, `PwGrfTh2`) do nothing.
- **Original**: a click on the graph (`TurnLneB`, `0x460a70`) moves the
  turn line to the turn under the pointer (pointer's place across the
  graph, 5 pixels a turn); the bars scroll a graph wider or taller than its
  box.
- Confidence: read both for the click; port only for the bars.

### 12. The `m` key does nothing (dead)

- **Port**: `hotkeys::character` (`hotkeys.rs:120`) has no `m`.
- **Original**: `m` is command `0x4a` of the key table (`0x41b270`). With
  no note up it shows the Master's note of the screen that is open again
  (`0x4ee2b0`); with a note up it presses the note's button, as Space
  does. Every other key of the table is in the port.
- Confidence: read both.

### 13. Smaller differences

| Control | Port | Original | Confidence |
|---|---|---|---|
| Ship Design: leaving a changed design | No question | Asks "Discard changes?" | Port only; Ship Design thread |
| Ship Design: Stealth filter | Always empty, the port has no stealth designs | Filters | Port only; Ship Design thread |
| Ship Design: arrows held down | One step a press | Repeat | Port only; Ship Design thread |
| Panels that can be moved: the fleets panel on the map (`TFrcComR`), the system's forces and economics panels (`SysTFrcR`, `SysEconR`) | Stay where they open | Can be dragged about (`SMPLDRAG`) | Fleets panel read both (earlier trace); the system's two by the layout |
| `.` and `,` with only the star system screen open | Nothing (`main.rs:13720`) | Pick the next or previous planet of the system | Read both (earlier trace) |
| A long drop-down list | Scrolls by its bar and the wheel | Also scrolls while the pointer is within 9 pixels of its top or bottom edge | Read both (earlier trace) |
| Combat scheduler: SYSTEM VIEW | Always grey (`scheduler.rs:320`) | Opens the system | Port only; battle work is set aside |
| Combat scheduler list | No thumb to drag | Has one | Port only |
| Chat panel's open/close button (`ChatTogR`) | Only the \` key opens it (`main.rs:14473`) | Button and key (`0x44efd0`; key `0x48` presses the button) | Read both; network games only |
| Planet screen after a SitRep or tab opened over it closes | Does not come back | Comes back | Port only (older note) |
| Scroll bars: press held on the track | One step | Repeats | Port only (older note) |
| GROUND FORCES window: right click on a unit | Moves it, as a double click does | Only the double click does | Read both (earlier trace); harmless extra |
| MULTI-PLAYER SETUP: third way to connect | "Room code" through a relay | "GameSpy" | The port's own choice; the relay has since been put on hold, so this button leads nowhere useful |

## The five candidates, settled

- **Panels that can be dragged about**: a real difference, small. In the
  table above.
- **Drag and drop on the planet's military lists**: nothing to port. The
  only places on the planet screen that take a drop are the build queue's
  entries, and the port already handles those.
- **Right click on a ship in the task force window**: same in both. It
  takes the ship out of its ring (`0x4dfcb0`; the port's
  `task_force_window.rs`). The ground force window has the harmless extra
  in the table.
- **The FLEETS rows' mouse handler**: nothing more than picking the row
  (`0x5146e0`, set up in `0x515c40`), which the port does.
- **Hot key `0x4a`**: the `m` key, fault 12.

## Screens compared control by control

For these the original's layout was gone through one control at a time.
For each, the callback its hook name is tied to in the program was looked
up and matched against the port's handler, which in nearly every case was
written from a trace of that same callback (the address is cited in the
code or in `docs/reverse-engineering/ui-layouts.md`). Controls without a
callback of their own are the parts of a radio group, a scroll bar or a
list, which were checked through their group.

| Screen | Controls | Result |
|---|---|---|
| Foreign Office: diplomacy exchange | 26 | All work: inbox buttons, message list with its folding headers, item lists, ADD SELECTED, chosen items, emphasis list, previous and next message, RETURN TO PREVIOUS, SEND OFFER |
| Foreign Office: foreign matrix | 23 | All work: the sixteen cells open the relations box, both lists, next and previous empires, the list's bar |
| Foreign Office: Orion Senate, with the election and the propose panel | 27 | All work: PROPOSE NEW BILL, the empire list, PROPOSE THIS BILL, SECOND THIS BILL, the four votes, the ballot, "ignore this law", both CLOSE buttons, six bars |
| Victory | 23 | Faults 10 and 11; the rest work |
| Technology | 28 | Faults 7 and 8; the rest work, the matrix's VIEW BY list too |
| SitRep | 12 | All work |
| Encyclopedia | 12 | All work |
| Options | 40 | All work, and every setting is used somewhere in the client (volumes, SitRep each turn, movies, diplomacy animations, Master's notes, help delay, animation speed, cursor, both graphics details, reminder, alarm clock, scheduler time, control shelf, damage text) |
| Save, load and delete | 8 | All work |
| Main menu | 8 | All work |
| Game menu and the main screen's own buttons | 51 | The chat button in the table above; the money box has no handler in the original either |
| New game | 17 | All work; the five lists open as lists |
| Choose race, colour menu, race picks | 37 | All work |
| Multi-player setup and the waiting screen | 39 | All work but for the third way to connect, in the table above |

## Screens read earlier and judged working

With the waiting orders shown on screen: planet screen (all panels, rename,
classification, build queue with its double click and Shift + right click,
spending sliders, viceroy, gift, tax); star system screen (its ECONOMICS
sliders are display-only in the original too: the layout gives them no
thumb); galaxy map orders and routes; FLEETS tab buttons, filters and
sorts; Finance budget (radios, tax spinners, sliders); Empire policies and
development plans; Personnel leaders and spies; Planets tab filters, sorts,
order buttons and Build Queue arrows; combat scheduler NEXT PHASE and CEDE
ALL; task force window clicks and name box; text boxes for star, planet,
task force, ground force, save, race and player names, encyclopedia search
and chat.

Left out on purpose: the battle screens (set aside until cthis's
playthrough), quirks kept on purpose (`docs/original-bugs.md`), and the
Ship Design screen's own faults beyond what is noted above (its own thread
has them).

What "works" means here: the control has a handler that does what the
original's callback does, by reading both. None of it was watched running
beside the original in this pass.

## Orders the rules know that no control gives

For whoever fixes the above: the client never gives `DeleteDesign`,
`SetDuty`, `SetFieldSlider`, `SetResearchFunding`, `SetResearchGoal`,
`SetPressFreedom`, the five `Spy…` budget orders, `BuildArea`,
`SplitResearch`, `IntelligenceBudget`, `MaintenanceBudget`,
`TributeBudget`, `NoteStance`, `FormTaskForce`, `FormTaskForceFor` or
`Redesign`. Most are the computer empires' own. No control in the layouts
the port draws was found that should give one of them. Fault 7 (research
locks) has no order at all and needs a new one.
