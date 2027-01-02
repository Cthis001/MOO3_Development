# Handoff: no assault proposed on a planet you gave away, in 1.3 (row 10.51), 2027-01-02

Paused as a draft. [Plan and rule](../../plans/spare-given-planets-1.3.md). Protocol 182.

* Done: the rule (`given_planets.rs`, `battle_missions::choose`), its tests, kept saves for 182, all of `moo3-sim`'s tests and `saves.rs`.
* To do, once the rules with protocols before 182 are on main: take main in, set `given_planets_assaulted: false` in every other
  entry of `PastRules::ALL` with this rule's entry first, take main's `past-battles.txt` and `past-ruins.txt`, delete both
  `rules-182*` saves, write them again (`cargo test -p moo3-net --test saves -- --ignored`).
* Then the older saves and parity (shared with the other rules), this handoff and the plan row, merge.
* QA afterwards: in a 1.3 game give a planet away with ships and another planet of yours at the star and no pact. The row stands on Defend
  Planet, nothing is bombarded; Assault Planet can still be picked; after a declaration of war it is proposed again.
