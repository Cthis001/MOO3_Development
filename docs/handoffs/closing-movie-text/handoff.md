# Handoff: the closing movie's text (row 6.7), 2026-12-26

Plan and cause: [`docs/plans/closing-movie-text.md`](../../plans/closing-movie-text.md).

* Not a bug in the game. QA's `shot port` cuts the window's sides off, and a movie
  uses them. With `FULL=1` the text is whole, and QA withdrew the finding.
* The guide ([`qa-copies.md`](../../../tools/re/qa-copies.md)) and the script's help
  now say so. The QA PC runs its own copy of the script; its behaviour is the same.
* New test `a_movie_is_whole_in_any_window`. No game code, rule or save changed.

## Left

* QA's original went straight to the end screen, with no closing movie. Its program
  plays `defeat.bik` there when its movie switch is on
  ([`movies.md`](../../reverse-engineering/movies.md)); why it did not on that PC was
  not looked into.
