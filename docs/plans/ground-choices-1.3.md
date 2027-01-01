# Plan: a person's ground battle choices are obeyed in 1.3 (row 10.14)

cthis chose it for 1.3 on 2026-12-31 ([original-bugs.md](../original-bugs.md) rows 67 and 218). How the original does it:
[ground-combat.md](../reverse-engineering/ground-combat.md), "What a side may order" and "The defender's window". A game of the
original's keeps every step of that.

## The rule

* READY orders the battle intensity lit in the window, as well as the plan and the weapons. It counts where the plan the side fights
  leaves the intensity open (`Either`). A plan that fixes its own keeps it, also the one a side falls back on when it
  has no unit for a vertical plan.
* A side without such an order (a computer's, or a person's on AI Control) fights at the intensity it rolled. Every die is still
  drawn, so an order changes only what it is about.
* The battle plan box opens on the plan the side drew, not two lines below it, and lights the intensity that plan fixes.

Chosen here, as the row leaves it open: under a drawn plan that leaves the intensity open, the window opens on Low, as its layout
has it, whatever the side rolled. READY then orders Low: what is lit is what is fought.

## How

* `Command::GroundIntensity { star, orbit, high }`, tag 142. A game of the original's refuses it, so its state never holds one.
* It waits in `Ground::intensities` with the turn's other ground orders and is used up with them. The list is hashed and stored
  only when it holds something, so nothing about an original game's hash or stored state changes.
* No entry in `PastRules`: games of 1.3 begun on protocol 145 to 150 never hold the order, and without it a battle goes as before.
* The window asks the game's version (`GameState::edition`), never the player's setting.

## Steps

1. Tests: the command there and back; both versions, High and Low on an open plan, fixed plans, the fallback plan, no order,
   attacker and defender; a network battle; the window's opening and READY in both versions.
2. The order and the rule (`moo3-sim`), the orders a network battle lets through (`moo3-net`), the window (`moo3-client`).
3. Protocol 151 and the kept saves, with a ground battle in the one of 1.3. `past-battles.txt` and `past-ruins.txt` get no line, as no
   past rule is added.
4. Older saves (`MOO3_RE/saves134/go.txt`), `driver.sh parity`, format, Clippy.
5. Plan row, original-bugs.md, ground-combat.md, ui-layouts.md, handoff.
