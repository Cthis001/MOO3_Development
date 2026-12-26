# The text of the closing movie is whole (row 6.7)

QA on build cc35d1f (copy B, section 286): after the empire fell, the white text of
the closing movie was cut at the left and right edges of the picture.

## Why

The game is right; the picture was cut. The text is part of `defeat.bik` (800 x 450).
The game's window is 1280 x 800 and shows the movie at 1280 x 720. `qa_copy.sh shot
port` keeps the window's middle 1066 pixels, where the 4:3 screens are, so it lost
about 67 of the movie's 800 columns on each side. The text runs from column 37 to 750.

## Steps

1. Look at the four endings' files: the text is clear of both sides in all. Done on
   the Windows PC, with the port's offscreen pictures whole at six window sizes.
2. Take the same moment with `FULL=1`, the whole window. Done by QA: both ends of
   every line are there, and the finding is withdrawn.
3. Say in the QA tool's guide and help to take movies with `FULL=1`.
4. A test that `movie::fit` keeps every movie size whole in windows of many shapes.
