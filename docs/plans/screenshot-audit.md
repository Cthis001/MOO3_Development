# Plan: cthis's first play-through audit (plan row 7.14)

cthis played the port from the main menu and set it beside the original
(audit text and 72 screenshots in `docs/Screenshot Audit`, untracked; a
copy is in `C:\Users\c_thi\MOO3_RE\audit1`). The verdict: a person cannot
play the port, because menus, buttons and drop-downs are missing or do
nothing. This plan turns every finding into work, in an order where the
shared fixes come first, since one of them fixes a finding on every
screen.

Rules for every step: keep what the original does (log its own bugs in
`docs/original-bugs.md`), trace in Ghidra where the behaviour is not
known (output in `MOO3_RE/out/audit1_*`), screenshot before and after
(`MOO3_RE/audit1/port/`), write what was learned in
`docs/reverse-engineering/ui-layouts.md`, and keep `driver.sh check`
green. One PR per step, merged on green CI before the next build of the
player zip.

## Causes shared by many screens (found while planning)

1. **Blending in the wrong colour space.** The port blends every picture
   in linear light (an sRGB window and sRGB textures); the original
   (Direct3D 7) blends the stored values. A 25% dark panel over the map
   comes out far more opaque in linear light, so every see-through
   panel is too solid ("transparency too opaque" on Choose Race, Race
   Picks, New Game, SitRep), thin nebula parts vanish ("nebula missing
   half of their drawing"), and the port carries three work-arounds for
   it (star `glow()`, thicker dark text, nebula's own curve).
2. **Text colour ignored.** Each `SRTEXT` hook has a 15-bit RGB colour
   (field 6: `0x7fff` white, 0 black). The port draws all layout text
   light. On the Technology screen every word the original draws black
   (`UPCOMING POSSIBILITIES`, `TURNS REMAINING`, school names, the
   TECHNOLOGY title) has 0, and every white one (`SCHOOL`,
   `CURRENT RESEARCH`, `TOTAL RESEARCH POINTS AVAILABLE`) has `0x7fff`.
   That is most of the "black font" findings on every screen.
3. **Widgets the port does not draw.** Drop-down boxes (blue fill and
   down arrow), tabs, the bottom bar's tab buttons, title bar notches,
   slider tracks and check boxes. Each is a layout hook class or a
   picture the port skips or draws wrongly; find which, draw it once in
   `screen.rs`, and every screen gains it.

## Steps

### A. Shared rendering (one PR each)

| Step | Findings it covers | Work |
|---|---|---|
| A1 | transparency too opaque (all screens); nebula half missing; SitRep map not darkened | Draw into a non-sRGB target with non-sRGB pictures so blending is the original's; drop the work-arounds (star `glow()`, dark text thickening, nebula curve). |
| A2 | "black font" on Race Picks, SitRep filters, Technology, Finance, Empire, Personnel, Victory, Shipyards, System and Planet screens | Use field 6 of `SRTEXT` as the text colour (0 black); keep the run-time colours the port sets (buttons lit by `SRMOVRTX`, tabs, lists). |
| A3 | missing drop-downs, tab graphics, button shapes (galaxy bottom bar), 45-degree notches, slider backgrounds, check boxes | Find each widget's hook or picture in the layouts and draw it in `screen.rs`. |

### B. Front end

| Step | Findings | Work |
|---|---|---|
| B1 | Game menu says v1.25 | Version line reads "alpha based on v1.2.5". |
| B2 | Choose Race: unselected sub-species too opaque; the species list does not change the picks | Clicking a species selects its first sub-species. (Fill: A1.) |
| B3 | Race Picks: header words black (A2); Current Race Picks list misses its last line and the divider | Show every pick line and draw the divider above the total. |
| B4 | Start New Game: drop-downs and spin boxes (A3); Chosen Race box drawn over the panel, its portrait zoomed, its blurb whole; **the player plays the first turn, then auto-run goes on to the turn asked** | Fix the box order and portrait; start auto-run only after the player's first END TURN. |

### C. Galaxy screen

| Step | Findings | Work |
|---|---|---|
| C1 | Resource bar: industry number missing, "Content" word missing, blurry icons | Fill industry and the mood word; draw the icons at their own size. |
| C2 | Bottom bar has no button pictures; top bar notches | (A3) and any screen-specific pictures. |
| C3 | Stars too large and pixelated; scroll zoom moves lanes but not stars; map bleeds into the black border; nebulae | Fix star size and sampling, redraw stars on zoom, clip the map. |
| C4 | No ship icons by stars; moving ships drawn as dots | Draw the race's task force icon beside a star and on a lane, as the original. |
| C5 | No fleet pop-up | Clicking a fleet opens the original's fleet list (owner, task forces with size and destination, details, sliders, Disband Selected Task Force, Clear AI Orders). |
| C6 | System pop-up: ring off centre, no spin, top bar one line, empire inset | Centre and spin the ring (outer anticlockwise, inner clockwise), two-line opaque title (star, class), the inset's flag, race and "Planets: c, o  Ships: n". |

### D. SitRep and Game Options

| Step | Findings | Work |
|---|---|---|
| D1 | SitRep: map darkened (A1), filter words black (A2), the pinstripe runs past the title, slider thumb, filter box notch 45 degrees and its pinstripe width, buttons at the bottom visible | Fix the SitRep's panel pictures. |
| D2 | Game Options: first button wording | Match the original's "BACK TO GAME" from the galaxy screen. |

### E. Star system and planet screens

| Step | Findings | Work |
|---|---|---|
| E1 | System screen: star picture as the galaxy map's, selected planet's spinning ring, resource bar kept, specials' green burst, details text colours, title centred, survey/forces tabs, bottom bar icons | as listed |
| E2 | System economics pop-up: notch, colours, AU on amounts, build queue icons, spending sliders, planetary AI check box, funding bars; survey Specials wrap; Set Migration's blue icon | as listed |
| E3 | Planet screen: spinning planet, resource colours, mood icons, economics block (title bar, AU, sliders, null sign, queues, collapse), classification, military, demographics, infrastructure (icons, region pick), exits | as listed |

### F. Empire-wide screens

| Step | Findings | Work |
|---|---|---|
| F1 | Technology: light blue backing, school tab notch, school names in full, black text, "L3" levels, white bottom lines, expected points number, highlight not arrow | as listed |
| F2 | Finance: tab pictures, black text in the budget boxes and ledger, ledger notches, income box | as listed |
| F3 | Empire: sub-category text, details backing, zoning pick and description, government type list and descriptions, forced labour bullets | as listed |
| F4 | Personnel: title bars and notches, spy type drop-down, tab colours, Agent Insertion button and pop-up | as listed |
| F5 | Foreign Office: one-line button, three tab pictures (Senate dimmed when shut), dimmed actions, matrix line colours, Select Empire and Show Empires drop-downs | as listed |

### G. Planets, Shipyards, Victory

| Step | Findings | Work |
|---|---|---|
| G1 | Planets: tab pictures, Primary/Secondary/View by/Details drop-downs, Send Colony/Outpost Ship and Set Migration buttons and badges, LOCATION ring and opening zoom | as listed |
| G2 | Shipyards design: drop-downs, stealth check box, component menu buttons, item information, Clear Queued, new design on a new game | as listed |
| G3 | Shipyards fleets: task force columns in full, ship selection, disband and scrap, sort drop-down, column lines, reserve buttons | as listed |
| G4 | Victory: text colours (A2), empire for analysis and rules of engagement drop-downs, analysis filled, history text, status drop-down, Antaran X's, expedition type, section boxes | as listed |

### H. Combat scheduler and ground forces

| Step | Findings | Work |
|---|---|---|
| H1 | Combat scheduler: empire names in the first row, the selected battle's system | as listed |
| H2 | Ground forces assembly: the button on the colony menu and the assembly screen | as listed |

### I. Release

| Step | Work |
|---|---|
| I1 | Rebuild the player zip (`tools/package/package.ps1`) from updated main; plan row 7.14 and `handoff.md`. |

## Order and stopping

A1 to A3 first (they change every screen), then B (a new game must
start right), C (the map is where play happens), then D to H in order.
The zip is rebuilt at the end from main, and also after A to C if the
work runs past one session, so cthis has a playable step. What is not
done when the session ends stays listed in row 7.14 and `handoff.md`.
