# Handoff: the encyclopedia's search results in the original's order (row 9.30), 2027-01-01

Plan and cause: [`plan.md`](plan.md). How the original orders them:
[`ui-layouts.md`](../../reverse-engineering/ui-layouts.md), "Galactic Encyclopedia",
"Keyword search".

## What this thread did

* A KEYWORD SEARCH lists its topics by key read from its end, as the original's table
  of strings holds them. `Book::from_strings` now keeps the topics in that order
  (`stored`), and `find` walks them as before, so the same topics are found.
* The lists of QA's pictures of the original are in a test on a real install
  (`a_search_of_the_install_lists_as_the_original_does`): "ship", "fleet", "FLEET",
  "klackon", "ship design", "antaran", and two searches that find nothing.
* "ship" finds eleven topics, not ten: Ship Specials is the last, under Military.
  QA's side-by-side picture was cut off above it; the full one shows it.

## What QA should look at

ENCYCLOPEDIA, KEYWORD SEARCH, beside the original: "ship", "fleet" and "klackon".

## Left

* Read, not changed: `wsEncyclopediaTitles.txt` has search words for a topic `PLA`
  that has no title, so the port has no such topic and never lists it. What the
  original shows for it was not looked at.
* On purpose not as the original: blanks round a keyword do not count in the port
  (bug 133), so a few words find topics here that they do not find there.
