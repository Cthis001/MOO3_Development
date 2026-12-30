# Plan: three small drawing faults of the Itemized Build List (row 7.14)

2026-12-30. Noted while BUILD ITEM was looked into ([plan](build-item-grey.md)), on `gs27o.gam` (QA's turn 27 save).

## Steps

1. Measure each on the same planet and save in both games, at 800 by 600.
2. Read the original's rule from its program and layouts.
3. Mend what differs; leave and note what the original does too.
4. Tests, and the same pictures again.

## What was found

| Seen | The original | The port before |
|---|---|---|
| Place of the lines | an item is a `Planet_BuildQueueItem`, 166 wide, 8 pixels into the box, so its light bar ends at the scroll bar; its numbers are `Planet_BQItem_Branch`, 160 wide, 14 in, and start at the item's foot (18 down, the lines 19 apart) (`0x575f20`) | the branch's template for all, at 10 and 22, the numbers a pixel low |
| Arrows | closed 3 pixels in, open at the box's edge | 1 and 2 pixels further right |
| QA's design "\u{1}QAFrig1" | a letter the font has not is glyph 0, which is never drawn but keeps its width (`0x75d470`) | the font's crossed box |
| Troop Ship's small picture | every small picture and model of a design goes by the number kept with it (design `+0x6c`, `UseGraph` of its hull size, 1 to 7; `0x49f260`, `0x49f2a0`). 8 would be a transport's (`GuiIco...ShpTran`, `trn01`), but no hull has it | a transport's for any ship that carries troops |

## What changed

The list's lines (`planet_screen/economics.rs`), unknown letters in every text (`image.rs`), and `military::graphic`, used by the
build list, MILITARY INFO and the task force window. No turn rule. Measured again on Rosa II (full queue) and Rosa IV (empty), the lines, arrows, light bars and
names start in the original's own columns. Tests: `build_lines_stand_where_the_originals_do`, `an_unknown_letter_is_a_gap`,
`a_troop_ship_has_its_hulls_picture`.
