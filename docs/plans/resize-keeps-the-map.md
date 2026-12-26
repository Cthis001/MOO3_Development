# Resizing the window leaves the star map where it is (row 7.14)

QA, KLACKON turn 200, build 2182f81: 1560x830, then 700x860, 1560x830 and
1560x560. Each time the map showed another part of the galaxy, at the end an
empty one.

## Cause

The view itself is kept: `Camera::resize` holds the centre, and the zoom goes
with the size the window shows the screen at. What moves the map is its scroll
at the window's edge. The game kept the pointer's last place from before the
resize, or was told of one outside the window, and in the smaller window that
place lies past the right or bottom edge. `cursors::edge` took anything past
the edge as at it, so the map scrolled as far as the last star. Windows says
that the pointer has left, so there it does not show; QA runs under Wine.

Played on Windows with build 2182f81 by posting the pointer's place past the
edge after each resize: the same pictures as QA's, down to the empty map.

## Steps

1. Tests that fail: a place outside the window is not at its edge; after a
   resize the pointer counts as in the window only once it moves; a minimised
   window (0 by 0) leaves the view alone; the centre and zoom outlast a series
   of resizes.
2. The fix: those three rules, in `cursors::edge`, `pointer_in` and
   `Camera::resize`.
3. In the running client: QA's sizes, minimise, maximise, the battle view and
   SHIP DESIGN's model. The game has no full screen of its own; a borderless
   window as big as the screen stands in for it.
4. Row 7.14, `handoff.md`; PR; merge once Windows and Linux pass.
