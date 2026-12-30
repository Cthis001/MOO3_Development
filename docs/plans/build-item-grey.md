# Plan: ships from a planet's build list (row 7.14)

2026-12-30. QA on build 639a41e6: on ITEMIZED BUILD LIST a picked Scout Ship shows its details, but BUILD ITEM stays grey, in a
new Psilon game (turn 19) and on the original's `gs27o.gam` (turn 27). In the original it lights on that save.

## Steps

1. Set QA's pictures side by side; find what greys the button in the port.
2. Read the original's rule from its program.
3. Click the same planets and items in both games.
4. Mend what differs, with a test that clicks through the list.

## What was found

* **The pictures show two planets.** The port's is Rosa II (GDP Local 3805 AU, three entries queued), the original's Rosa IV
  (1074 AU, nothing queued). The Psilon picture has three entries too.
* **The original's rule**: the list greys the button while nothing is picked or three entries are queued (`0x5759d0`), a pick with
  three queued greys it again (`0x5756d0`), and a press then does nothing (`0x5750e0`). It asks nothing about the kind of item, the
  planet or its Econ AI. The port has had this rule since the list was made.
* **Clicked in both games on `gs27o.gam`**, with the same result each time:

| Planet | Clicks | Both games |
|---|---|---|
| Rosa II, three queued | Missile Base; Infantry; Scout Ship x 5 or x 10; Defense Base (an orbital) | details show, BUILD ITEM grey, a press does nothing |
| Rosa II | Infantry in the queue, SCRAP ITEM, Scout Ship | BUILD ITEM lights; a press adds the ship; grey again |
| Rosa IV, none queued | Scout Ship | BUILD ITEM lights; a press adds the ship |

## What changed

Only a test, `build_item_waits_for_room_in_the_queue`: a building, a ground unit, a ship and its numbers, with none to three
queued, and again once an entry is scrapped. The planetary queue goes by the same code; it was not clicked in the original.
