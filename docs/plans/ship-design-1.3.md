# Plan: the SHIP DESIGN screen in 1.3 (row 10.42)

cthis chose it for 1.3 on 2026-12-31: [original-bugs.md](../original-bugs.md) rows 91, 137 to 141, 169 to 174, 182, 187 to 189, 208 and 210 to
212. A game of the original's keeps them all.

## What changes in a game of 1.3

| Bug | In 1.3 |
|---|---|
| 91 | The figure under the bar is the hull's whole space: 198 / 200 |
| 137 | ADD SHIELDS opens ticked when the design has shields, on that design's own shield and generator. CONFIRM with it unticked takes them out |
| 138 | Another direct fire technology leaves HOW MANY? as it is, and CONFIRM adds that many |
| 139 | Chassis options still stay on, and their boxes come up ticked |
| 140 | Recharge is the warhead's own delay times the chassis's factor, in the panel and in SELECTED ITEM INFORMATION |
| 141 | A size, class or mission picked writes the details, the picked part and the Stealth box again at once |
| 169 | AUTO-BUILD right after CONFIRM DESIGN shows the design it makes |
| 170 | YES on DISCARD CHANGES? for the tab that is open drops the changes: NEW DESIGN starts again, CURRENT DESIGNS shows the picked design as it was |
| 171, 210 | DISCARD CHANGES? is asked too before FLEETS, a bottom tab and its key, SITREP, the encyclopedia, Escape, `g`, TURN, another design, a filter, Hide Obsolete and MARK OBSOLETE. YES goes on with what was pressed. CONFIRM DESIGN is then grey until something is changed |
| 172 | CONFIRM DESIGN unticks the Stealth box |
| 173 | Over an open item panel the wheel scrolls only what is in the panel |
| 174, 211 | With no design in the list (NONE) no design shows, CONFIRM DESIGN and the item buttons are grey, and CLEAR QUEUED stays away |
| 182 | A design with fewer parts than the picked line has its armor line picked |
| 187, 188 | STATISTICS always shows the engine picked |
| 189 | CONFIRM DESIGN is lit again after going from one item panel to another |
| 208 | A part of the hull or armor the empire has not researched gives way to the best one before it in the list that it has (Very Light Armor to No Armor). CURRENT DESIGNS still shows such a design as it is built; the first change puts in what the empire has |
| 212 | The three filters are grey under an open item panel, as Hide Obsolete and MARK OBSOLETE beside them are |

## Our texts

None. Every question is the game's own DISCARD CHANGES? (`SDSTXT20`) with YES and NO.

## Choices made

* **What counts as a change** stays what it is in the original: parts put in, taken out or counted. A size, class, mission or name alone does
  not ask, nor does a design fresh from AUTO-BUILD. A press that changes nothing (the same armor confirmed again) no longer counts.
* **The turn timer and auto-run do not ask**: the turn ends and the change is lost, or one player could hold up a network game.
* STATISTICS still shows an engine's share of the hull as its space and does not follow the speed box: not among the bugs chosen.

## Only the client: no protocol number

What an empire may put in a design is asked where the screen takes a design up (`designer::Draft::of_known`). The order that adds a design, the
turn, saves and messages stay as they are, and the screen can no longer make a design with armor not researched. The turn itself does not
refuse one: no screen of this build can send it, and computer empires only ever pick from what they know.

## Steps

1. `NewDesign::edition`, set from `GameState::edition` as the screen takes up a design, for what has no game at hand.
2. `designer.rs`: `Draft::of_known`, `as_made`, `remove_shields`. `main_screen.rs`, `design_panels.rs`: the rows above.
3. `main.rs`: one way to ask before leaving (`Hud::leave_asked`), and `DesignLeave` names what was pressed.
4. Tests in both versions with made-up ship parts, so that they run without the original's files.
5. Format, Clippy, all tests. Plan row, bug rows, ui-layouts.md, handoff.
