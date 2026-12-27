# Plan: a new game's first turn as the original's (row 7.14)

QA copy B, items 314 and 315 (2026-12-27): on turn 1 the first colony ship takes 0 turns where
the original says 309, and the home planet's productivity from population is 100% where the
original has 111%, so it makes less food, minerals and industry.

## Steps

1. Find what the original works out as a game is made, and in which order. **Done**: it staffs
   every planet before the galaxy ages (`reverse-engineering/ai.md`, "Making a game").
2. Do the same in `GameState::with_empires_by`. **Done** (`economy::first_staffing`).
3. Set the home planets against the original's own first autosaves. **Done**: 93 of 102 the
   same to the last bit, none before. The New Orions' home had every advanced building; it now has
   the original's four (`reverse-engineering/new-orions.md`).
4. The rest of the two items: the colony ship takes 309 turns, then 92, in the new games whose
   budget has a few AU for the military, as in QA's. In the others it has none, and the
   list says 0, as `0x4ca950` does. Tax rate, research funding and research points are chance in
   both games. **Done**.
5. Earlier saves load: `PastRules::starts_unstaffed`, network protocol 56, `rules-56.moo3save`.
   **Done**.
