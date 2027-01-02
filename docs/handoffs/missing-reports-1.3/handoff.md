# Handoff: the missing reports are shown in 1.3 (row 10.34), 2027-01-02

## What this thread did

[Plan](../../plans/missing-reports-1.3.md), with every text we wrote in one table. Screens only: no protocol number, no `PastRules` entry, no new
kept save. All of it in games of 1.3; a game of the original's says and plays the same as before.

* **New SitRep lines**: an outpost landed, settlers turned away by the Guardian, our bill that nobody seconded, a proposal passed (to every
  member, with what it does), planetary buildings scrapped. The last uses the game's own text.
* **The nine filters hide events too.** Events have no colour box, so one shows while any of Red, Yellow and Green is checked and its
  group's box is, if it has a group.
* **The planet screen** shows who starved, and Growth without them. The net change is as before.
* **A law's panel** ends in what the law does in 1.3, in numbers.

## How it is built

* The turn raises the new reports in every game and drops them from one of the original's as it ends (`reports::kind::NEWER`), so that the
  other lines keep their places, which pick their wordings.
* The starved are in the turn's report (`TurnReport::starved`), not in the state: nothing saved, sent or hashed changes.
* The words are in `moo3_client::missing_words`. A report the game's table has no row for takes the colour, group and picture of one
  like it. A test fails when the plan's table and the code differ.

## QA, in a new 1.3 game, and the same in an Original game

Not yet seen in the game window with the original's files. In the Original game none of the new lines may show.

1. **Outpost.** Send an outpost ship to a free planet of your own system. The turn it lands the SitRep has "Our outpost ship has landed. We
   now have an outpost on ...", and its planet name is a link. Look at the picture and colour: those of a colony ship that landed.
2. **Bill.** As a member of the Senate, propose a bill (ORION SENATE, PROPOSE NEW BILL) until one finds no second, which is most of them. Two
   turns later: "No member of the Orion Senate seconded our bill ...", besides the game's own line that it failed.
3. **Proposal passed.** Play on until a proposal passes, or second and vote for one: "The Orion Senate has passed a proposal: ..." and what it
   does. Check that the bill's name reads well in the sentence.
4. **Law.** Click a law in force. The panel's last lines say what it does; they scroll when they don't fit. Original: empty.
5. **Filters.** On a turn with an event (a large box with a picture), clear all nine boxes: 1.3 shows an empty list, Original the event. In
   1.3 check Green alone: the event is back, if it has no group.
6. **Starvation.** DEMOGRAPHIC INFO, POPULATION CHANGES, on a planet whose people get less than half their food: clear its farms and stop the sharing of
   food, or take a save with a starving planet (the classification Starving). 1.3: a figure above 0 at starvation, and growth 0 on a planet with one people. Original: 0,
   and growth below 0. The last figure, the net change, is the same in both.
7. **Scrapped buildings.** Only a planet deep in debt meets it: look for it in late games. Its line must be a sentence, not a bare name.
8. **Guardian.** Send a colony ship to a planet the Guardian holds once its ships are gone or let you by: a line each turn the ships try.
9. Two players over a network in 1.3: each hears of their own, with no desync.

## Left, as leads

* Laws 3 and 25 say that better spaceports have no effect yet. The thread of row 10.30 changes those two texts.
* A sabotaged project (`TechOverrunRaceUnknown`) has no line either, in both versions. Not in the row.
* What the threads before this one list under "Left" stands.
* The ordered list of what comes next is section 5 of [the plan](../../project-plan.md).

## Traps

* **An added report moves the ones after it**, and a report's place picks which of its row's three texts shows. Anything new must be
  dropped from an original game before the turn hands its reports out.
* **The bills' names are the game's**, so a sentence of ours puts them after a colon.
