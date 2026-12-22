# Plan: the star sets trade agreements count (U-10, item 3)

Execution plan for item 3 of U-10 in `docs/parity/re-audit-unresolvable.md`:
`ShareSystem` and `OneJumpAway` add nothing to a trade agreement's size,
because the empire star sets `+0x35c` and `+0x39c` were not identified. The
rest of U-10 is out of scope.

## What the original does

Traced with Ghidra (output in `MOO3_RE/out/u10_*`), then checked against the
saves in `MOO3_RE` and the install (each empire writes both sets).

* Six sets lie in a row from `+0x35c`, `0x10` bytes each, with an add, a
  remove and a read slot each (empire slots 183 to 200).
* `+0x35c`, **shared systems**: star slot 38 (`0x6d5860`) adds the star to
  both empires' sets when an empire gets its first planet at a star where
  another has planets. A new empire's capital is taken without that call
  (`0x675c00` passes 0). Nothing takes a star out.
* `+0x39c`, **one jump away**: empire slot 9 (`0x672960`) empties it every
  turn, and each system's turn (`0x6db9c0`, the pass that marks who has been
  seen) adds each star one lane away where another empire has planets.
  Off-road links do not count, nor do empires past slot 31 (the Guardian).
* The size (`0x5c9d90`) counts the stars of the *receiver's* sets where the
  *sender* has a system (star slot 29), at most 2 and 4. A system is there
  for its regions too, not only for planets.

## Steps

1. `Empire::shared_stars` and `Empire::near_stars`, hashed when not empty.
2. Import both from an original save (`original.rs`).
3. Shared: after each phase, from who owned what before it. Near: in the
   ageing, at the systems' turns.
4. `trade_size` takes the counts; `Party` carries the sets, so the order and
   the computer players' offers to improve use the same rule.
5. Unit tests for each rule; correct `ai.md` and `diplomacy.md`.
6. Check: the sets after one played turn, and the sizes of the agreements
   made in it, against the next save (`autosave_compare.rs`), before and
   after.
7. Update the audit's U-10 row, the plan, `handoff.md`; open the pull request.
