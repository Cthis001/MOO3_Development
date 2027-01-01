# Handoff: Senate laws take effect in 1.3 (row 10.2), 2026-12-31

## What this thread did

[Plan](../../plans/senate-laws-1.3.md), with what each of the 25 laws does and which figures are our own choice (A to G there).
Network protocol 147, save version 24 as before.

* In a 1.3 game every empire with a seat, observers too, gets each law in force that is not aimed at it and that it does not
  ignore. `GameState::apply_laws` puts the law's figures on the empire's list of event effects, pays, and brings members closer.
* A game of the original's is as it was: same hashes, same dice, same saves.
* No text changed: the laws' own texts already say what they now do.

## For the next 1.3 threads

* **Ask both.** `self.edition.is_original()` decides the version. Once a 1.3 rule is on main, changing it needs a `PastRules` field
  asked with it, as `laws_act` does. Ask in the game's rules only, never the player's setting.
* **The hash.** An empire's lists of effects (`event_effects` and its neighbours) are filled anew each turn and not hashed, so a
  rule that fits there adds nothing to the state. Anything kept between turns must stay out of an original game's hash and
  stored state (`serde(default, skip_serializing_if)`, and hashed only when set). Something needed only within a turn can be
  `#[serde(skip)]`, if it is empty when the turn ends (`weapons_used`).
* **Tests.** `crates/moo3-sim/tests/senate_laws.rs` plays one start with and without the thing tested, in both versions, and
  compares `state_hash().parts`: in the original only the part that holds the law may differ. The made-up rules have no
  race for the New Orions, no laws and no ship costs, and empires meet only after a turn.
* **Saves.** `rules-N-v13.moo3save` is written beside `rules-N.moo3save`. `past-battles.txt` and `past-ruins.txt` are original
  games, so a 1.3 rule only repeats their last line; if it does not, it has leaked into the original.
* **Protocol.** Every 1.3 rule needs a new number, even if no original game changes: two builds would play a 1.3 game apart.
* **Computer players** know nothing of a new rule by themselves. They never ignore a law, and vote as in the original, not
  by what a law now does.
* **Read a tag's readers before using a sheet's figure.** Several entries of `OrionSenate.txt` have none in the original, or
  ones that do the reverse of the text.

## Left, as leads

* Law 3 and the spaceport part of law 25 wait for spaceport efficiency (original bug 52). When it counts, they do by themselves.
* Laws 14, 16 and 19 speak of the cost of oppression, which the original never charges. Left out.
* Technologies, leaders and governments have `FltMaint` too, which the original never reads. Only the laws' counts.
* FINANCES and the unrest window name what a law adds as an event's ("Empire Event"), for the list is the events'.
* Six laws last 25 to 1,250 turns, most of a game.
