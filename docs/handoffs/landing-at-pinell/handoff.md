# Handoff: ground landings (row 8.2), 2026-12-26

This file holds only the last thread's notes for the next one. Each thread
replaces it; it is not a log. Status lives in
[`docs/project-plan.md`](../../project-plan.md). The handoffs before
([when CONFIRM DESIGN is grey](../confirm-design-grey/handoff.md),
[Stealth designs](../stealth-auto-build/handoff.md),
[what the item panels open on](../engines-panel-opening/handoff.md),
[landing with no troops left](../landing-without-troops/handoff.md),
[the Senate's percent signs](../senate-percent-signs/handoff.md),
[the long game's money](../long-game-money/handoff.md),
[FOREIGN MATRIX](../matrix-declared-wars/handoff.md),
[an empire fallen to revolt](../empire-fallen-to-revolt/handoff.md),
[AUTO-BUILD](../auto-build-capacity/handoff.md),
[the Finance figures](../finance-figures/handoff.md),
[the computers' wars and spies](../computer-wars-and-spies/handoff.md),
[CREATE GAME after a cancelled resume](../cancelled-resume/handoff.md),
[the turning cruiser](../turning-cruiser/handoff.md),
[rebel planets](../rebel-planets/handoff.md),
[sliding panels](../sliding-panels/handoff.md),
[the menu screens](../menu-small-differences/handoff.md),
[parity floors](../parity-floors/handoff.md),
[the weight of the text](../text-weight/handoff.md),
[the encyclopedia's lists](../encyclopedia-lists/handoff.md),
[late saves](../late-saves/handoff.md),
[the opening movies](../startup-movies/handoff.md),
[resizing the window](../window-resize/handoff.md),
[the turning ship](../ship-design-preview/handoff.md),
[a planet taken by invasion](../conquered-planet/handoff.md),
[os error 997](../net-os-error-997/handoff.md),
[computer players' races](../computer-players-races/handoff.md),
[attacks and relations](../attacks-and-relations/handoff.md),
[scrolling panes](../scroll-pane-heights/handoff.md),
[building names](../building-tag-names/handoff.md),
[the Senate's start](../senate-start/handoff.md),
[orbital stations](../orbital-details/handoff.md),
[a lost defence](../lost-defence-sitrep/handoff.md),
[star names](../star-names-lost-contact/handoff.md),
[stray marks](../diplomacy-stray-marks/handoff.md),
[the gift's message](../gift-message/handoff.md),
[battles called off](../called-off-battles-network/handoff.md),
[the wheel](../wheel-distance/handoff.md),
[first contact](../first-contact/handoff.md),
[DEA figures](../dea-output-figures/handoff.md)) still stand for
what they list under "Left", as do the older ones they name.

## What this thread did

Three pull requests, the first two from QA's comparison of one save (KLACKON, turn 202, the landing at
Pinell) in both games.

* **The ground battle's screen and report** (#649,
  [`ground-battle-report.md`](../../plans/ground-battle-report.md)): intensity on Low, all
  seven kinds of unit, the whole of BATTLE INFORMATION, the map's colours along its lines.
* **Which planet a landing goes to** (protocol 50,
  [`landing-target.md`](../../plans/landing-target.md)): computer empires call back task
  forces under way before forming new ones, threats count from the turn they arrive, and
  the planet is drawn with the original's own dice. The port now shows 57 against 1 at
  Pinell with Assault and Blockade only, and attacks Pinell IV, as the original does.
* **A ground battle between two people** (protocol 52,
  [`ground-battle-two-players.md`](../../plans/ground-battle-two-players.md)): from QA's
  network game. The defender saw a result before the attacker pressed READY; now nobody
  does until both have committed.
* **The SitRep's line for a ground battle:** the attacker and the defender each hear how
  it ended. The text is in the program, not the report table, so look there too
  before saying the original has no such line.
* Shots count on the side that fires them, for the collateral damage and the radio.
* "Troops: 38" with the transports lost is the original's own (bug 186). Bugs 190 to 193
  are kept.

## Left

* **Tania, the same turn:** the original's scheduler says 11 for our side, the port 10
  (9 ships and 1 for the planets); 180 for the enemy in both. The changes here do not
  move it, so it has another cause.
* The New Orions' dice and each roll of 100 before a battle: the first now uses the
  original's dice too, the second still a stream of the port's own.
* An empire that breaks away in a game loaded from the original takes its own number as
  its slot, not the original's next free one. It only seeds battles' dice.
* The wait for the other player was tested with two connected players and no window.
  QA has yet to play it in two windows, and never compared a network game of the original.
* To picture a landing without the window: `--battle undefended --battle-time 600` at
  800x600 with clicks 750,9 183,566 400,400 120,150 718,168 665,324 753,576 690,566
  120,150 718,168 opens GROUND COMBAT: PHASE 2; 739,387 fights it. 739,387 690,566 5,300 more
  end the phase and open the SitRep with its line.
