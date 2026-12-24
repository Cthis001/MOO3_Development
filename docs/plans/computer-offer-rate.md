# Plan: computer empires' offers as often as the original's (8.4)

**Goal:** computer empires write to other empires as often as in the original.

**Known before starting**

* QA, turns 3 to 9 of one save: messages to the player on 6 of 7 turns in the
  original, 3 of 7 in the port.
* The port keeps the last kind of message an empire sent another
  (`Side::last_sent`) for good. That kind is never sent twice running, and its
  group's wait (`proposal_turns`) stays at 0. The original is read as clearing it
  in step 4 of every turn (`0x5b4b06`).

## Tasks

1. **Confirm in the original.** What `0x5b4b00` writes to `+0x64`, who calls it,
   every other writer and reader of `+0x64`, and whether the computer's choice
   (`0x6210b0`) and answers (`0x620a70`) run before or after the clearing. Then
   the saves: is `+0x64` ever set in a save on a turn after which nothing was sent?
2. **Fix.** A failing test first, then clear it at the traced place.
3. **Measure.** Messages sent per pair in contact per turn, by kind, over the
   same span of turns: the original's consecutive saves, the port before, and the
   port after, over several seeds.
4. **Check and record.** Tests, docs, plan row, `handoff.md`, pull request, merge
   on Windows and Linux green.

## Result (2026-12-24)

Traced: `diplomacy.md`, "What a turn forgets". The last kind sent is cleared
after the computers choose and before the orders. Found on the way and fixed:
the four waits start at 5; flags above the low four last one turn; a demand
reads two turns' losses; an exchange is listed though its weight is blank.

Messages by computer empires, per ordered pair in contact per turn, turns 31 to
100 (`crates/moo3-sim/tests/offer_rates.rs`; the port over 6 seeds):

| | Original (2,188) | Before | Fixed, no exchanges | All fixes |
|---|---|---|---|---|
| All | 0.098 | 0.075 | 0.107 | 0.114 |
| Pronouncements | 0.0288 | 0.0251 | 0.0349 | 0.0332 |
| Peace | 0.0018 | 0.0004 | 0.0030 | 0.0017 |
| Treaty | 0.0133 | 0.0100 | 0.0193 | 0.0179 |
| Trade | 0.0480 | 0.0392 | 0.0497 | 0.0536 |
| Exchange | 0.0059 | 0.0004 | 0.0002 | 0.0077 |
| Wars, per pair not at war | 0.0123 | 0.0104 | 0.0189 | 0.0170 |

One turn from each of the original's saves of turns 30 to 99 (6 seeds), which
leaves out how the games drift apart: 0.102 against 0.098 in all, exchanges 81
against 78, wars 0.0134 against 0.0123. So the computers choose about as often
as the original's. Over 70 turns wars (14 in the original, a small sample) and
treaties run high; that comes from the relations drifting, not from the choice.
Turns 2 to 10: 0.152 before, 0.164 after, 0.135 in the original (13 messages).

**Out of scope:** `FailMods` of a failed war roll. If offers are still too few
after the fix, the next cause is named with numbers, not guessed at.
