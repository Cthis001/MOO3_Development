# Scrolling text panes are as tall as the original's (row 7.14)

QA, build af87294: the Master's note "Your Home Solar System" has a scroll bar
and a line cut off, where the original shows it all without one. Technology's
Information pane scrolls about a line less than the original after 3 notches of
the wheel, about two after 6.

## What the original does (read from the program)

* A text says it is as tall as its lines, each as high as the font's points,
  and one line more when there are two or more (`0x72bb00`). It is cut into
  lines at each `/p` after one more `/p` is put at its end (`0x72c000`), so the
  blank lines at the end count. Most descriptions and notes end in `/p/p`.
* `0x4ee2f0` makes the note's text and its box by that height. A note is so
  never taller than its box until the box is at its most, 165.
* `0x458680` makes a technology's description (`InfoTxtR`) that tall, and the
  list (`UpInfLst`) as tall as its rows together: 104 for the picture and the
  heading, and the description.

## The port's faults

* The note's box was sized without the line more, but its scroll bar counted
  it. So every shorter note had a bar and could lose a line. "Your Home Solar
  System" asks for 168: the original's box at its tallest shows just that.
* The description's row was its drawn lines, without the line more. System
  Stock Exchange, 23 lines: 383 where the original has 392, which is also what
  the thumb in QA's picture of the original gives (60 of a track of 144).
* Found beside it: the figures under a description start with two blanks in
  the strings, and the original sets them in by that. The port cut them off.

Every other scrolling text already goes by the original's height
(`screen::text_rows`). The two panes are the last that measured for themselves.

## Steps

1. Size the note's box by `screen::asked_height`; drop `text_height`.
2. A row of words in a stack is as tall as it asks (`screen::stack_rows`).
3. Keep the blanks a line starts with (`screen::broken_lines`).
4. Tests for all three; pictures and the wheel's distance in the running client,
   beside QA's pictures of the original.
5. `ui-layouts.md`, `masters-notes.md`, row 7.14, `handoff.md`; PR; merge once
   Windows and Linux pass.
