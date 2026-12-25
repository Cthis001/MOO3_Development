# Plan: the message that comes with a gift (row 8.4)

Source: QA copy B, round 62 (2026-12-25, sections 194 and 198), build 63dc8ac,
two players. A technology given to the other player came with words like
"exchange items with us" and "Will you agree to this?", and nothing to answer
with. QA could not get the original to show a gift it had received.

## What the original does (read in the program, not seen on screen)

* **The words are right.** `0x5cbcb0` calls kinds 31 to 33 (Gift, Demand,
  Exchange) all `Exchange`. `%ITM` then takes that row of `OfferItems`
  (`0x5cd5b0`), whose cell `proq` is a string's id: "exchange items with us".
  The class `Offer`, whose row leads to "a gift of ...", is set for no message.
  "Will you agree to this?" is a closing line any new proposal can get.
* **The answers are missing in the port.** The list of answers shows for a
  message whose status is 2, 3 or 8 (`0x43bf00`, table `0x8f7194`; `+0x44`,
  read at `0x43451c`). A message is made with 8. Reading a pronouncement makes
  it 6 (its slot 2, `0x5c7df0`); reading a gift (`0x5bce20`) does not. So a gift
  lists Refuse, Stall, Counter-offer and Accept, as a proposal does.
* **No answer changes what is given.** A gift's slot 4 (`0x5bcff0`) hands its
  items over without looking at the status, and `0x5b5000` calls it whatever the
  answer. It applies no `AcceptMods` and moves nothing a counter-offer asks for:
  both are in `0x5b5fb0`, which the other proposals call and a gift does not.
* **What an answer does do.** Refuse and Accept go back to the giver, who is
  told the offer was declined or accepted. Stall brings the gift back the next
  turn, and hands it over again. A counter-offer goes to the giver; a computer
  refuses it (slot 7, `0x5b74d0`). Each time the message is read, by either,
  `0x5bce20` works out its warmth again: the worth to the taker (nothing once it
  has the thing) over the taker's product, plus the reader's own `CRLarges`.
* Computers send no answer to a gift (slot 11, `0x5b8100`, gives 6).

## Steps

1. Failing tests: a gift lists the four answers; each answer hands it over
   once; Accept brings no `AcceptMods`; a counter-offer's goods stay; Stall
   comes back; the giver hears the answer; a computer gives none, and refuses a
   counter-offer to its gift.
2. `moo3-sim`: a gift read stays new and takes answers; the settling as above;
   the taker's product whoever reads. `moo3-client`: the list follows.
3. A turn rule changes, so: `PastRules::gifts_take_no_answer`, `PROTOCOL` 41, a
   new kept save.
4. Notes (`diplomacy.md`, `ui-layouts.md`, `original-bugs.md`), row 8.4,
   `handoff.md`, PR, merge once Windows and Linux pass.
