# Plan: screens show only what the player has found in 1.3 (row 10.24)

cthis chose it for 1.3 on 2026-12-31: [original-bugs.md](../original-bugs.md) rows 118 and 152, "Exchange Items lists planets the
player has never seen" and "The rings of the star system screen give away who holds a planet". A game of the original's keeps all four.

## What counts as found

The game already keeps it, for each empire ([fog-of-war.md](../reverse-engineering/fog-of-war.md)). No new state is needed.

* **A planet** is found once the empire's scan shows its surface. Exploring a star scans all its planets, and from then on the scan tells
  who holds each, whether the two empires have met or not. SURVEY and the Planets list already go by it.
* **A task force** is found when the last turn's scan saw it, as on the galaxy map (`moo3_sim::sight::seen_by`).
* **A system's own ships** (not in a task force) are in no scan. They count as seen where that scan would see a task force at their star now:
  where the player has a planet or a task force, or in reach of a colony's sensors unless the design is cloaked.
* A player who watches without an empire sees everything, as before.

## What changes in a game of 1.3

1. **The star's panel** counts planets found and ships seen. The map names an unexplored star when an empire the player has met holds a
   planet there, so such an empire keeps its line, with "Planets: ?, ?". An empire the player has not met has no line there.
   The ring round the star stays white for planets not found.
2. **The star system screen:** a planet's ring and name take a holder's colour, brackets and small letters only if the planet is found.
   OTHER FORCES lists only ships seen; else what the panel hides would be one click away.
3. **Exchange Items** lists the other empire's planets only if found. One that was in an offer and was taken out can be put back.
4. **Send Colony Ship and Send Outpost Ship** stay lit for a planet whose holder is not known.

## Only screens: no protocol number

All of it is read by the client for its own player. No rule, order, message, save or hash changes, so every machine of a network game
plays the same. All ask `GameState::edition`, never the player's setting.

## Steps

1. Tests in both versions for each of the four, and one that exploring leaves no planet of the star unscanned in a played game.
2. `found.rs` in the client, which answers the questions above, and the four screens asking it.
3. Format, Clippy, all tests. The panels need the original's files, which the cloud does not have: looking at them is left to QA.
4. Plan row, bug rows, ui-layouts.md, what colony ships do on finding a planet taken (ai.md), handoff.
