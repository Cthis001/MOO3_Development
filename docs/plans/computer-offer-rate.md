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

**Out of scope:** `FailMods` of a failed war roll. If offers are still too few
after the fix, the next cause is named with numbers, not guessed at.
