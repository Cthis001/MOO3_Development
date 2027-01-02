# Screen layouts (`DataTags.mob`)

`GameData/Common/DataTags.mob` holds 43 `.dat` files, one per screen
family. Each is the saved output of the game's own UI editor. The rewrite
reads them with `moo3_data::layout`; `cargo run -p moo3-data --example
layout_ls -- DataTags.mob [FILTER]` prints them as rect trees, and
`moo3-client --layout NAME` draws one over the map.

## Where the game reads them

| Address | What |
|---|---|
| `0x743940` | Load a layout file by name (adds `.dat`), then hand its bytes to `0x6f3370`. |
| `0x6f3370` | File loop: per record an 8-byte type tag, a `u16` of flags, a name, then the type's own read (slot 3). Unknown tags log "Bogus tagTypeID". |
| `0x6f2ef0` | Name: `u32` length, then byte pairs. `0x6f26d0` keeps it scrambled in memory: the character is the XOR of the pair. |
| `0x6f1490` | A `Buffer` record (the only type in the shipped files): checks the tag, builds its nodes with `0x6ee3a0`. |
| `0x6ee3a0` | Node loop: `u32` id, 8-byte class tag, 8-byte name tag, then the class's read (vtable slot 3, reached through slot 7). An unknown class is skipped by its 20-byte header only. Each node is filed by id (`0x6ee0c0`). |
| `0x5d31f0`, `0x6073f0` | Class factories: class tag to constructor. The tags are globals set at start-up (`push dst; push hi; push lo; call 0x6f0c50`, around `0x77b430` to `0x77c200`). |
| `0x6eb550` | Copy 1, 2, 4 or 8 bytes, swapping them on a little-endian machine: every number is big-endian. |

Tags are 8 bytes stored reversed, so the file spells `EUINRECT` as
`TCERNIUE` and `Buffer` as `reffuB  `.

## Nodes

127 classes are registered; 116 distinct read methods. They fall into
three kinds:

* **Node** (`0x6ed190`): five `u32` links and a transform member (its own
  read at `0x6ec750`): scale x, y, z and position x, y, z as `f32`, then
  three `u16`. The links are first child, parent, previous sibling, next
  sibling and first hook. Ids are the addresses the objects had in the
  editor; 0 means none. A parent that is not in the layout is the screen
  the layout is attached to.
* **Rect** (`EUINRECT`, read `0x5d76f0`, and its subclasses `EUIPANEL`,
  `LINETXT`, `FTSTEXT`): a node, then six `u32`, a `u16` and a `u32`. The
  fourth and fifth of the six are the width and height (`f32`). Positions
  are relative to the parent's corner, in the original's 800 by 600
  screen.
* **Hook** (base read `0x6eda80`): three `u32` links (its rect, the
  previous and next hook) and the class's own fields. Hooks give a rect its
  look and behaviour: `SMSTTILE` (a stretched picture, named without
  folder or extension), `BINFODSP` and `BMPDISP` (pictures), `SRTEXT` (a
  text: `u32` byte length and UTF-16LE, stored unswapped), `CALBKATO`
  (a button calling a named handler), `EUINSLCT`, `EUINDRAG`, `EUINRRSZ`
  (select, drag, resize in the editor), `AUTOSIZE`, `AUTOPOS`, scroll
  hooks and so on.

Field kinds used by the read methods: fixed `u8`, `u16`, `u32`, 8-byte
tags, byte strings (`u32` length and bytes), wide strings, a list of tags,
a list of strings, and (sliders) a list of `u16` and string pairs. The
whole table, class by class, is `CLASSES` in `crates/moo3-data/src/layout.rs`.

## Quirks

* 21 nodes in the shipped files were saved before the last one or two
  fields of their class existed (`SDYNHOOK` lacks its last `u32`,
  `SRMOVRTX` its last tag, `SRLINE` its last `u8`, one `SRTXTEDT` and one
  `SRTEXT` their last two). The game's reader would read on into the next
  node; the rewrite's reader instead drops the missing fields when the
  next node would not start with a known class.
* `Test/test.dat` (the editor's own test layouts) has three layouts whose
  `SMRTAPTR` nodes fit neither way. The reader reports those layouts and
  keeps the rest.

## Text flags

`SRTEXT`'s `u16` flags (field 7): the low three bits place the text
across the rect (4 left, 1 right, else centred). The next bits pair up
the same way: `0x80` and `0x100` set where two texts share one rect, one
above the other (`Low:` and `High:` on the oppressometer), so the client
reads them as top and bottom; a rect's only text is centred, which matches
the screens. Almost every text has `0x80` (about 4,000 of 4,700) and some
`0x40` or `0x100`. `0x10` (about 2,300) is set on longer sentences; the
client breaks those between words when the rect has room for two lines
(texts the game gives at run time, like a policy's description, break the
same way), and cuts them at the rect's bottom. The original's own line
breaking is on `0x200` (`0x72d240` breaks to the rect's width less the x
offset), which CHOOSE PLAYER RACE's "CHOOSE YOUR PLAYER FLAG & COLOR:"
(122 wide) has; the client breaks on either flag. A single line wider
than its rect is drawn whole at its own size and runs past the edge: on
the original's START NEW GAME, "Random Event Generator:" is about 145
wide in a 100-wide rect and as big as "Game Difficulty:" beside it. The
client used to shrink such lines, down to 70%; it no longer does. Texts like
`<<Insert Colonization On policy description.>>` are editor placeholders
and are left out, as `[bracketed]` ones are.

Fields 10 and 11 are signed bytes the original adds to the text's x and
y (`0x72d240`, `+0x98` and `+0x99`), whatever the alignment: with
centred text the x offset moves it right of the middle. The main menu's
labels use that to clear their arrows (QUIT 33, OPTIONS 18, LOAD GAME
6), and some right-aligned texts use negative ones (-2, -10) to sit
inside their rect's edge. The low three bits are tested in the order 4
(left), 1 (right), 2 (centred); no layout has none of them. Upright,
`0x80` is the top, then `0x40` the middle and `0x100` the bottom, and
with none the top. For the middle and the bottom a line counts as high as its
point size, whatever the font (`0x72d700` adds up `+0x3e`; `0x72d807`,
`0x72d837`): "- Immigration" on the population changes panel, and the second
lines of the GROUND list. The client counted the font's height and drew them
4 high. The room over the line is then cut to a whole pixel, towards none (the
code sets the x87 to cut before `fistp`, which Ghidra prints as `ROUND`): 18 of
FINANCE's 18.5, 19 of TECHNOLOGY's 19.5, 5 of BILLS' 5.5. The client used to put a rect's only text in the
middle whatever its flags; it now follows them and adds the y offset.
For about 3,280 of the 3,580 top texts that lands within 3 pixels of the
middle anyway (the offset was set by eye to centre them); where it does
not, the offset is what places the text, as GAME OPTIONS' panel titles
(`GenOptsR`, 498 high, top plus 12) in their white bars.

### Text sizes

A text's point size is its em in pixels (`0x75d470`: `FT_Set_Char_Size` with the size
times 64 at 72 dots an inch), in every font. (The client drew every font at 96 pixels
an inch at first, then at measured factors of 1 and 1.2 of the font's height, which
come to the same: the bold condensed font is 1.19 ems high, the others 1.)

**Letter spacing (9.59).** The spaces were too wide, not the letters: "Become the sole
superpower" was 138 wide in the port and 131 in the original, while single words
matched. Two things in the original make up the difference:

* It draws every text at four times its size (`0x75d610`; every caller adds
  `0x20000000` at `0x93f6dc`) and scales it down by four, and steps on by whole pixels
  of the large text. The OpenType widths are cut to a quarter pixel of the shown text;
  the TrueType font's fit when rounded.
* Its FreeType gives an OpenType font's space the font's default width (condensed 204
  units, bold extended 346, extended 272) and not its own (278, 494, 482). In these
  fonts the space is a letter with nothing but a width and an end, and the old decoder
  seems to pass over the width there. This is read from the screenshots, not from the
  decoder's code.

**Line breaks.** A text with flag `0x200` is broken by `0x72c0f0` to the rect's width
less the x offset (`+0x98`) and `+0xa4`. A line may end after a space or a hyphen. It
must be narrower than the room with its last space counted, so a word that would just
fit without the space goes to the next line. A word too long for a line by itself is
cut at the letter. CHOOSE PLAYER RACE's Human text breaks before "claim" by this.
Every line is drawn, past the rect's bottom too (`0x72d240`, `0x72db40`): the
three PLANETARY BASES texts of MILITARY INFO run over each other.

A line's width there (`0x72be70`, `0x778bc0`, `0x75d610`) is its ink from the first
letter's left edge to the last one's right at four times the size, every large pixel an
outline touches counted, brought up to a whole shown pixel, and one more. A centred or
right-hand line is placed by this width too, not by what shows. It fits 330 of the 346
extents the running original kept for its OpenType fonts (`MOO3_RE/small338/ext2.py`); a blank at the end adds the width of "x x" less that of "xx".
All of it is in pixels of the 800 by 600 screen, and the port measures so in any window
(`image::measured`): "This setting ... 33-67% of the empire " is 302, not less than its
box's 302, so "empire" goes to the next line. Measured at a larger window's size it was a
fraction less and stayed.

With both, 13 texts of the original's screenshots come out within 1.75 pixels (a test
in `main.rs` holds them). A letter the font has not (glyph 0) is not drawn but keeps its width
(`0x75d470`). Not carried over: letters past ASCII, drawn as `#`
(`0x75d720`), and layout text with the `0x10` flag being measured at twice the size
instead of four times (`0x72bd40`), which moves a centred line by up to a pixel.

**How a text is put on the screen (its weight).** Read from the code, and the port does
the same (`Image::from_spaced_text`, `image::as_drawn`):

* The letters are drawn four times as large in pixels that are on or off (`0x75d470` asks
  FreeType for its one-bit pictures), in one picture as large as the ink. `0x749b80`
  makes each shown pixel from 4 by 4 of these: it is as solid as the share that is on.
* The squares of 16 are counted from the ink's own left and top edge, and the ink starts
  at the text's x and at the base line less the ink's height cut to whole pixels
  (`0x75e0a0`). The ink is measured by the whole pixels each letter's outline touches
  (`0x75d470`), on or off: at 12 points a round capital is 36 large pixels high and a
  flat one 35, so "Cost" starts a row higher than "ALL". A blank counts as
  ink at its place, which keeps leading blanks.
* `0x75e0a0` draws the text **twice** over itself, so a pixel half covered ends three
  quarters solid. The second time passes over a pixel that is already as high as the
  words' colour, the two compared as 15-bit numbers with red highest (`0x749b80` keeps depth
  and colour in one number). Light words on dark are therefore drawn twice and dark
  words on light once.
* The base line is a point size under the line's top (`0x72d240`), in every font.
* All whole pixels here are those of the 800 by 600 screen. In a larger window the port
  cuts in those too (`Image::lift` keeps what is over): cut in the window's own, words stood
  up to a pixel high or low at 1280 by 800 (QA 336).
* The text's own x and y are cut to whole pixels as well. The port does not do so for x.

Without the second drawing the port's light texts had 10 to 18% less ink than the
original's. In a window larger than 800 by 600 the edges' pixels are smaller, so twice would add
less; the port makes the edges as much more solid as gives the original's gain, up to
twice the size (`image::edge_power`). The original has no such window. Not carried over:
FreeType's hinting of the large letters, a quarter pixel at most.

A picture drawn at its own size is put on whole window pixels, as the linear sampler
blurred one at a fraction. The bold condensed TrueType font's
lines are set 15 apart at 14 point (GAME OPTIONS' two-line sitrep
label), closer than its drawn height, and the client steps them so.

A text whose flags name no side (none of 4, 1, 2) is set on the left
(`0x72d240`'s last case). Only the edit boxes (`SRTXTEDT`) have none:
the empire name and the like start at the left, as the original's
Choose Race shows ("TRILARIAN", in the race's capitals, which is the
original's default empire name).

### Buttons

Every `CALBKATO`, `CALBKI32` and `SMRTAPTR` button draws its picture's
first frame unless the screen lights, presses or greys it; the client
used to draw only the buttons a screen named, so GAME OPTIONS' arrows and
+/- and the pale BACK and CONFIRM buttons were missing everywhere, and
until plan 7.14 it drew no tab (`SMRTAPTR`) at all, so the galaxy
screen's bottom bar and every screen's RESEARCH / MATRIX style tabs were
bare words. Every button strip in the install, and the radio and check
box strips, start with a one-pixel guide column (solid orange where each
frame starts, near-black between) that the original does not show; the
client drops it.

A button that is greyed or held down moves its words, and every rect on it,
right and down by its `+0x38`, always 1, if its flags (the first `U8`) have
`0x10` (`0x734790` and `0x734560` send 7 to `0x734620`, coming back 8). Most
`CALBKATO` and `CALBKI32` buttons have it (20, 21), most tabs not. The
encyclopedia's two buttons move their words by 2 when pressed, by code of
their own (`0x4b7a50`), as ABSTAIN does.

A tab draws its pressed frame (the third) when its panel is open: the
bottom bar's tab turns its screen's colour (TECHNOLOGY cream, FINANCE dark
brown), a screen's left/mid/right tab blue. The client tells the layout
which panels are open each frame (`screen::set_open_tabs`). A screen's
tab (`but_lefttab`, `but_toptab3_i`, `but_bevtab_lt_2pb`...) has white
words when open and black ones when not, whatever its layout copy's
colour (the original's MATRIX and LEDGER tabs are black on grey; the
layouts give them 15855, a mid grey). Any button in its pressed frame has
white words (the chosen species on CHOOSE PLAYER RACE, whose texts are 0).

**A tab under the pointer** draws its second frame, as a button does, while its panel is
shut (`0x7371e0`); in the bottom bar that is the screen's own colour (PLANETS red, VICTORY
green, EMPIRE dark blue), the same as pressed. Nothing else colours a tab: a red PLANETS in
QA's captures was the pointer, parked at 600,600. The port lit no tab until 2026-12-26.

A drop-down (`DDMENUTX`, 156 of them) draws its picture (`pulldn_menu`,
`pulldn_menu_1pb`): seven rows stacked, the box (a fill and a down arrow
square at the right) up, lit, pressed and greyed, then three list rows.
The fill stretches over the rect, the arrow (as wide as a row is high,
scaled to the rect's height) sits at its right end. The port drew none
until plan 7.14, so every drop-down was bare words.

A click opens its list (`0x6fedc0`, placed by `0x6feb60`): under the box,
or above it. The box has a flag for that (`+0xbc`, cleared at `0x6fe153`
when it is made). Without it the list goes above only when it would reach
the screen's foot (box bottom + list >= 600, touching counts) and is lower
than the room above (list < box top). With it the list goes above when it is
lower than that room, or when it would reach the foot. Four stores in the
exe set the flag (`0x4cd1e0`, `0x4cd230`, `0x4cd280`, `0x4cd2d0`), for the
planets screen's four boxes; no layout field does, so no other box opens
above by choice. A list with a scroll bar is ten lines and 2 pixels high.
The list is made of the box's own picture and its words' own type:

* A line is as high as a row of that picture, whatever the box's height:
  17 for `pulldn_menu` (119 high, 7 rows), 20 for `pulldn_menu_1pb` (140).
  START NEW GAME's boxes are 16 high and their lists' lines 17.
* Row 5 (70,138,182 with a dark edge) is a line, row 4 (126,173,204) the
  line under the pointer (`0x6fdb30`), row 6 the scroll bar's cyan thumb.
  In these rows the art is only as wide as the row is high, after the
  guide column.
* The entry the box shows has no mark. Entries flagged hidden (`+0x30`)
  are left out.
* Ten lines show at most. With more, the lines are narrower by a line's
  height and a scroll bar of that width runs down the right, under the
  arrow, with no arrows of its own: a track of row 5, and a thumb whose
  height is the share that shows, half a line at least.
* A click on a line picks it. A left or right press off both the list and
  its box closes it (`tDropDownMenuHook` slot 12, `0x6fde90`, calling
  `0x6fe740`), and also reaches what is under the pointer: a press is never
  used up. A left click on the box closes it too (`0x6feb60`, `+0x78`).
* The right button does nothing on a line, on the box, or on a closed box:
  both use the button code that reads the left button alone (`0x7336d0`).
  Letting it go over a box with a help text opens the help (`0x7085a0`).
* No list code handles Escape. In the game it goes to `0x452620` and
  `0x452160`, which press the close button of the first thing up: the alarm
  box, the save, options and exit boxes, the open screen (`0x9d9254`), the
  system view, the planet window's BACK (`PltBackB`), a planet sub-panel. So
  the screen, or the planet's panel alone, closes and its list with it. All read in the code, not watched.
* The pointer within 9 pixels (`0x934d58`) of a long list's top or bottom
  edge scrolls it, wherever across the list it is: the thumb goes a pixel for
  each picture drawn (slot 18, `0x706950`). A long list on DEVELOPMENT PLANS
  went from end to end in under half a second on this PC, whose menus draw
  hundreds of pictures a second. The port goes 60 pixels a second
  (`dropdown::edge`), and by whole lines as ever.

The port has one list open at a time (`open_list.rs` in the client, drawn
last in `Hud::screens` and `Hud::front_pictures`), drawn and scrolled by
`dropdown::Dropdown`; START NEW GAME, PERSONNEL, the planet, task force and
formation windows, the foreign matrix and the diplomacy exchange keep their
own state and use the same `Dropdown`. It scrolls by whole lines, by the
thumb, the track and the wheel, a notch of which moves the thumb 20 pixels: it
is the bar of the lists that go by pixels (`0x6fedc0` makes it with
`0x706750`), whose lines the original cuts and the port does not. The buttons and Escape do as above
(`dropdown::holds`, `Hud::close_top`), but a press that closes a list does not
reach what is under it, Escape on START NEW GAME, the lobby and the end's
HISTORY closes the list first (the original's there is not traced). What
Escape does on the planet window goes by what opened it ("The main game's hot
keys").

Field 6 of a text hook is its colour in 15-bit RGB (`0x7fff` white, 0
black, `screen::colour_15`). About 1,760 texts are white, 3,020 have 0
and a few dozen other colours. The client drew all of them light until
plan 7.14, as many 0s sit on dark panels; set beside the original's
screens (cthis's audit) the original draws the field as it is: on the
Technology screen UPCOMING POSSIBILITIES, TURNS REMAINING, the school
names and the TECHNOLOGY title (all 0) are black, SCHOOL, CURRENT
RESEARCH and TOTAL RESEARCH POINTS AVAILABLE (`0x7fff`) white. The words
of a button are its text's colour too (CLOSE has 0 and is black on its
pale button; the bottom bar's TECHNOLOGY has `0x7fff` and stays white on
its cream pressed frame), so the client no longer guesses dark words from
a pale picture. Words typed into a text box (`SRTXTEDT`, all 30 of them 0,
in white boxes) are dark, as are titles a view marks as dark.

A picture name ending `-m` is the picture mirrored, `-f` upside down and
`-mf` both, for tiles as for buttons (`b3iii_2pb-m`, the technology
screen's right-hand school box, `b7iii_3_2pb-f`, its CURRENT RESEARCH tab;
the client drew neither, so those panels were dark).

### Colour space (plan 7.14)

The original (Direct3D 7, 16-bit) blends pictures by their stored
values. The client used to draw into an sRGB window, which blends in
linear light: a quarter-dark backing over the map (the SitRep's
`ReprtBkg` at 0.25) comes out far more solid there, the race and new game
screens' see-through panels looked opaque, and the nebulae's faint parts
vanished. It now draws into a plain (not sRGB) target with plain
textures, so every blend is the original's, and the old work-arounds
(the stars' alpha curve, thicker dark words, the nebulae's own curve) are
gone.

### Plain rects and lines (plan 7.14, B)

`SRFRECT` (`0x712d00`) fills its rect with the 15-bit colour in its
`u16` (Start New Game's white number boxes); `CNSRRECT` outlines it, its
first byte the line's width (the boxes' black frame). `CNSRLINE`
(`tContentSRLine`, format `iiihbiiibb`, draw at `0x715cc0`) draws one
line: `u16` colour, then a side byte (0 top, 1 bottom, 2 left, 3 right,
4 down the middle, 5 across the middle), how far right and down the line is
moved, its length (0 for the whole side) and the width; Race Picks'
divider above the points total is `[0x7fff, 0, 0, 0, 0, 1, 0]`. The port left
the shifts and the length out until 2026-12-27, so doubled lines lay on each
other and the white edges right of and under the HISTORY graph on its rim.

Sibling rects are drawn in their file order, except where the original
draws one over the rest: Start New Game's Chosen Race box (`ngoRRace`)
sits over the options panel (`ngoROpts`) listed after it. Its portrait
(`ngoRRaPi`, the 315 by 299 race picture) is shown without the picture's
35-row grey name bar (Race Picks writes the name on it), scaled to the
box's height and cut to its width. Its blurb (`ngoRRPDe`) sits in a plain
rect inside the scrolling box (`SCRRHOOK`), so the list is looked for
below the box's children too; it scrolls and shows nine lines.

The bold condensed TrueType font's lines are one point apart: 14 at 14
point in Game Options' two-line label and in the race blurb (measured on
cthis's 800 by 600 screenshots of the original).

`SRTXTEDT`'s last `u32` is the
most characters the box takes (3 for each address number, 31 for names,
255 for a chat line).

## Empire policies

The empire screen's policy categories (`Emp_Policies_panel`) are handled
by `0x42ad60` (colonization), `0x42af60` (oppressometer), `0x42b370`
(government), `0x42b610` (zoning) and `0x42b950` (labour). On a click
(button event 5) each opens its panel under the categories (`0x42abe0`)
and puts its description, `EMPL1DSC` to `EMPL5DSC` in
`wsEmpireScreen.txt`, in the details box (there is no `EMPL3DSC` or
`EMPL4DSC` in the shipped strings).

* The oppressometer's thumb and its low and high marks sit in the middle
  of the eleventh of the bar their setting falls in (`0x42acb0`:
  `(v + 0.5) × width / 11`; marks are centred plus one). The marks are two
  either side of what the species expects under its government
  (`0x684fc0`), 0 and 10 at the ends; they fill `%oppressLow%` and
  `%oppressHigh%`. Moving the thumb (`0x42ae80`) rounds to a whole setting.
* The labour panel is the same for slave oppression (`0x684fe0`,
  `%laborLow%`, `%laborHigh%`), with an allowed or disallowed radio pair.
* The government box lists the governments of the empire's series
  (empire slot `0x184`: 1 gives 1 to 4, 2 gives 5 to 8, 3 gives 9 and 10)
  by their `GVTYP` names; Change (`0x42b5b0`) orders the one shown through
  empire slot `0x180`.

* The colonization panel (`Emp_Policies_Colonization_Panel`) is a radio
  pair: the hook `ColonRdo` on the rect `Choices`, with the buttons
  `RBtnR001` (On) and `RBtnR002` (Off). Opening it (`0x42ad60`) lights
  the first button when the screen's copy of the policy (`0x957a10`,
  loaded from the game's `+0x48` by `0x42d7f0`) is set, else the second.
  A click (`0x42ad20`) sets the copy to 1 for the first button and 0 for
  the second. Leaving the screen (`0x42d9d0`, from `0x44fd00`) sends
  order 80 with the copy (`0x6244e0` for 1, `0x624590` for 0), along
  with the oppression and the other settings. What the policy does is in
  [`ai.md`](ai.md), "Settling new planets". Both descriptions are editor
  placeholders in the shipped layout.

The client opens the panels the same way. The arrows step the sliders by
one (orders 48 and 49), the government box lists the series'
governments, and Change sends order 47 for the one picked. The
colonization panel's On and Off queue `SetAutoColonize` at the click
(`main_screen::policy_click`), and the panel shows the queued setting
or the empire's (`policy_panel`).

* **Regional zoning** (`0x42b370`, clicks `0x42b2a0`): the screen's copy
  `0x8f4484` is 0 Specialized (`RBtnR001`), 1 Natural (`RBtnR002`) or 2
  Balanced (`RBtnR003`), with the descriptions `EMPL3DE1` to `EMPL3DE3`.
  Opening the screen reads empire setting 4 (slot `0x290`, field
  `+0x208`); leaving it sends order 22 with setting 4 (slot `0x294`),
  changed or not. Every empire starts at 1 (`0x6715b0`) and no computer
  empire was found to change it. Only the planet governor uses it
  ([`planet-governor.md`](planet-governor.md), "Zones"). A save has it
  after the slave oppression (`Empire::field_1fc[3]`). In the port:
  `Empire::zoning`, `Command::SetZoning` (tag 125), queued at the click.
* **Forced labour's Allowed and Disallowed** is empire setting 3, field
  `+0x1fc` (0 allowed, 1 not; copy `0x8f448c`, clicks `0x42b830`), sent
  with order 22 as the screen closes (`0x42d9d0`). Going to 1 frees every
  labourer of the empire ([`forced-labour.md`](forced-labour.md)). In the
  port (2026-12-24): `Empire::no_labourers`, `Command::SetForcedLabour`
  (tag 129), queued at the click. FOREIGN INFO shows an empire's own
  (`SLAVE`, `0x45d679`).

## Finance ledger

The ledger tab (`0x422b30`) fills `budLIncR` with the seven income lines
(`0x420ff0`, names from the string list `BFINC`) and `budLExpR` with the
nine expense lines (`0x421070`, `BFEXP`), each a row (`budLedIE`) with
the line's name and figure, then a total row (`BUDGINCT`, `BUDGEXPT`). A
line whose figure is below 0 is left out. The figures (`0x420b50`,
`0x420c40`; empire vtable `0x926958`, the slot labels two lower):

| Income | From |
|---|---|
| Imperial tax revenue | `+0x30`, the planets' taxes this turn |
| Inter-civilization trade | `+0x334`, trade agreements, when above 0 |
| Orion Senate trade | `+0x338`, the senate's dues |
| Tribute received | `+0x33c` |
| Economic FLU production | the empire's own forced labourers (`+0x5d8`, its `+0x7c`, empire `+0x654`; see forced-labour.md) |
| Scrapped items | `+0x3bc` plus `+0x3c0` |
| Gifts from planets | `+0x330` |

| Expense | From |
|---|---|
| Military maintenance | budget item 9 (empire `+0xb8 + 4n`, slot `0x454`) |
| Military grants | item 1 |
| Spy maintenance | the intelligence office's upkeep, every spy's (office slot 30, `0x689bf0`) |
| Additional research | item 2 |
| Grants to planets | item 0 |
| Unrest | item 3 |
| Tribute paid | `-+0x334` when below 0, plus item 7 |
| Robotic FLU maintenance | `+0x2c4` |
| Interest on debt | `-+0x328` when below 0 (slot 302; paid the next turn as item 4) |

The balances: beginning of cycle is `+0x148`, the treasury the empire's
turn started with (copied at `0x673713`, after the spending and before the
turn's income, so after a large gift it is far below the top bar: 0 against
35,910 in one of the original's saves); end of cycle is that plus the income less the
expenses; the surplus is their difference; available is the beginning
plus the income. The update after the orders (slot 78, `0x6777c0`) pays
items 8, 2, 7, 4, 5, 1 and 9 out of the treasury, adds `+0x334`, then
clears `+0x334`, `+0x338` and `+0x32c`.

The port keeps the figures it has nowhere else in `Empire.ledger`
(starting treasury, taxes, senate trade, debt interest; only the last is
hashed, as the next turn pays it). The
budget's big items other than intelligence (item 8) and tribute (item 7
and the received total, 9.5), scrapping and the economy's robots are not
in the sim yet, so their lines show 0.

### How the ledger is drawn

Each box holds one row template, `budLedIE`, with the line's name at the
left and its figure, right-aligned, at the right; both 14 point, black.
The first line fills it, and `0x5649c0` copies it one row height down for
each line after it. The heights are the layout's own: 30 for the income,
23 for the expenses. A line left out leaves no gap.

* The income's total (`0x420ed0`) gets a `tUINodeRectAutoPosition` (vtable
  `0x937818`, update `0x70ff20`) with both vertical anchors at 1, which
  puts its bottom on the box's bottom, whatever the number of lines.
* The expenses' total (`0x420f80`) moves one row further down, so one
  empty row parts it from the last line.
* The figures are `BUDGXXAU` (`%value% AU`) with the amount in full and a
  comma every three digits (`0x6eb010`; mode 2 of `0x5641b0`). The four
  balances use the same writer. A minus sign comes first.
* The totals (`0x420d70`, `0x420da0`) add up every line, those below 0
  that are left out too, and so do the port's.

Ported in `moo3_client::ledger`. Checked against cthis's turn-20 picture
of the original at 800 by 600: the first and last rows of both boxes and
both totals are within a pixel. The rows keep the full 14 point
(`View::unwrapped`): "TOTAL EXPENSES:" is 94 pixels wide, the original's 93.

### The short number writer

`0x6eb140(out, amount, decimals)` picks a step by the amount without its
sign:

| From | Factor | Letter |
|---|---|---|
| 1,000 | 0.001 | `k` |
| 1,000,000 | 0.000001 | `M` |
| 1,000,000,000 | 1e-9 | `G` |
| 1,000,000,000,000 | 1e-12 | `T` |

and prints `%0.*f%c`, so it rounds and does not cut (`0x7be110`: an exact
half goes to the even digit). Below 1,000 it prints `%2lld`: whole, with a
space before a lone digit. The step is chosen before rounding, so 999,950
to 999,999 come out as `1000.0k` (`original-bugs.md`, 123). The product
passes through the processor's own precision; amounts ending in exactly 50
(for `k`) may round the other way in a few cases (8 of some 30,000 tried
differ between two precisions).

Ported as `moo3_client::amounts::short`, and `0x6eb010` as `grouped`. The
original's other users:

* The system screen's economics figures (`0x576ac0`): short to one place
  from 100,000 up, or from 10,000 for its sums; plain below. Ported
  (`main_screen::amount`, 9.26).
* The planets list (`0x4c9e70`): food, minerals, industry and research
  short with no decimals from 10,000 up. Its AU line is mode 0, plain
  digits with no commas. Ported (9.65).
* The budget tab's slider amounts and TOTAL SPENT (`0x4220a0`, each amount
  at least 0, `0x422220`) have commas. Ported (9.65). So do the Technology screen's two research points figures (`RPAvailT`, `RPExpecT`, `0x45987c`); ported.

## Finance budget tab

The budget tab (`BudgetScreen_BigItems`) has four spending sliders and
three financial policies. When it opens (`0x421de0`) it reads the
empire's settings into globals: the system and empire tax rates (empire
slots 88 and 39, `+0xa8` and `+0xa0`, in thousandths), the war footing
and the spending policy (slot 162, settings 0 and 1: `+0x14c`,
`+0x150`), and each slider's share (`0x421260`, empire `+0xe0 + 4n`).

* **Sliders** (`budSlidR`, cloned four times, `0x421950`): additional
  research, military, unrest and grants to planets, which are budget
  items 2, 1, 3 and 0 (`0x421230`). How they move: "The budget sliders",
  below. Each shows its
  amount in AU (`0x677bd0`: share times empire slot 365 / 1000) and the
  total (`BUDGSLTO`). The unrest slider also places three marks at the
  shares that cost low, medium and high unrest (`0x679950`, `0x677c30`):
  "The unrest slider's marks", below.
  Each move, and all four as the tab opens and closes, sends order 60 (empire
  slot 271, `0x674b70`: item, slot 366, share).
* **Policies** (`Budget_Policy_Item`, cloned three times, `BFPOL`): the
  military-political economy (`Budg_MilPolEco`, five choices, `BFMPE`),
  the general budgetary policy (`Budg_GenBudPol`, three, `BFGBP`) and tax
  levels (`Budg_TaxLevels`). The first two are radio buttons; on close
  they send order 22 with setting 0 (war footing) and 1 (spending
  policy) through empire slot 165 (`0x67d5a0`).
* **Tax levels** (`0x421430`): planet, system and empire spinners that
  step by 1% (10 thousandths), capped at 45%, 20% and 30% (`0x4222b0`).
  The planet one starts at 0 every time and sends nothing. Each press of
  a spinner (`0x4222b0`) gives both other rates at once through `0x4226e0`:
  the system rate as order 4 (`0x4225d0`, `+0xa8`) and the empire rate as
  order 5 (`0x422490`, `+0xa0`), each over 1000. (An earlier note here had
  them go out as the screen closes, and the two orders the other way round.)
  Opening the panel fills the spinners by a press of nought each
  (`0x421430`), from rates rounded to a thousandth (`0x421de0`), so just
  opening it orders both. A rate set by the computer has more places than
  that, so the taxes move: at turn 100 of a HUMAN game the top bar goes from
  +228 to +208 as the panel opens. The port does the same
  (`tax_levels_open`).

The port has the orders: `SetWarFooting`, `SetSpendingPolicy` (the
planets' spending target in `spending_ai`, see `planet-governor.md`),
`SetEmpireTax`, `SetSystemTax` and `SetBudgetShare` (order 60).

### The four budget items (order 60)

Order 60 calls empire slot 280 (`0x677af0`) with the item, the share and
1: it keeps the share at `+0xe0 + 4n` and sets the item's cost (budget
item `n`, `+0xb8 + 4n`, slot 279) to `0x677bd0`: `share x available /
1000`, truncated, 0 when either is not above 0. What is available is slot
349 (`0x677d10`): `min(taxes (+0x30), 2 x gross product (+0x34) +
treasury) + treasury`, less budget items 4 to 9. The cost stays as it was
set until the share is set again. A new empire's shares are 100, 50, 50
and 0 (`0x6714a0`), set when there is nothing to spend, so they cost 0.
Computer empires set theirs through `0x61e5a0` (not ported, so theirs stay
at 0).

The empire's update after the orders (slot 78) pays item 2 (additional
research) and item 1 (military grants) out of the treasury with the
others. Item 1 is then spent on the planets' military queues (`0x633990`,
[`economy-turn.md`](economy-turn.md), "Military grants"). Item 0 (grants
to planets) is handed out last (`0x65d830`, pass 121, below), by every
empire with a territorial administration, a person's too.

**Grants to planets (pass 121).** The autosaves of turns 6 to 10 settle
the treasury to the AU, for the person and for the computers alike:
next treasury = treasury + taxes + the senate's dues - every budget item
as the next save shows it, item 0 included. So item 0 is paid in full.
`0x65d830(item 0)` runs only when the item is above 0 and the empire's
`tAIEmpire` has its territorial administration (`+0x34`):

* The recipients are a list at empire `+0x8c8` (`std::list` of planet
  references, by their governor's id, each with a weight). Slot 259
  (`0x67cb00`) first drops those that no longer exist; slot 260
  (`0x67cba0`) adds up the weights. With a total of 0 the list is filled:
  every planet the empire's sectors hold (slot 52, `0x6b5080`), sorted by
  `0x65d690` below, the first 10 that have a governor (planet slot 13,
  `+0x20`), each with weight 100.
* Each grant goes to the best planet left on the list by `0x65d690`:
  first the larger shortfall (fixed costs, slot 187, less money
  available, slot 246), when either has one; then, when fixed costs are
  above the planet's income (`+0x30`) and its balance is below its
  income, the larger such gap; then the lower planet value (slot 281,
  `+0x168`). The kind of need and its size are those of the last
  comparison made, not of the planet chosen (a quirk).
* A grant is `weight x item / total x (1 + loss)`, truncated, where loss
  is `MoneyTransferInefficiency` row 0 (`0x686ba0(0)`); for a need of
  kind 0 or 1 at least `need x (1 + loss)` rounded up; at least 1; at
  most what is left of the item. Of it `v x loss` (rounded up) is lost,
  counted at empire `+0x10c`, and the rest goes to the planet's `+0x40`
  (slot 24, `0x65dc60`). The planet leaves the list. Grants go on while
  the list has planets and the item is not all given.
* The treasury pays what was given.

**What becomes of them (pass 170).** Slot 25 (`0x6b49f0`), which the
empire's turn runs just before the taxes, moves a planet's `+0x40` to
`+0x3c`, clears `+0x40` and adds the amount to the planet's balance (slot
288). Both are saved with the political unit (its fourth and fifth
figures): `+0x40` is always 0 between turns, and `+0x3c` is last turn's
grant. A person's item 0 of 133 in one autosave shows up as 126 on their
planet in the next. An empire of two planets gave both grants to one in
the saves, most likely because only that one had asked: planets ask for
money when they split their budget ([`planet-governor.md`](planet-governor.md),
"Asking for money"). Nothing clears the list, so a request that gets no
grant waits for a later turn.

In 11,856 of 11,870 turns of empires with one colony in the original's saves,
item 0 less 5% (rounded up) is the planet's `+0x3c` in the same save.

The port does the same (`budget::grants`, `GameState::grant_planets`,
`Empire::asks`, `Budget::granting` and `granted`), and adds up the losses
in `Empire::transfers_lost`. Against the autosaves its grants match to the
AU on 32 of 47 planet turns. The fixed costs (slot 187) are 0 until
pollution clean-up is ported. A save's waiting requests are not imported.

* **Additional research** (`0x6775c0`, from slot 77): the money buys
  research points in the planets' price tiers (`OverDriveRsch` at the
  empire's `OverRsch` level, `0x677440`), on top of what the planets
  bought: tier `t` has room for the planets' research capacity (empire
  `+0x118`, the sum of colony `+0x100`) less what they bought in it
  (`+0x11c + 4t`, the sum of colony `+0x1b0 + 4t`, which `0x6a1490`
  fills); the last tier has no limit. The points are added to the
  empire's research (`+0x110`) before the empire's research share is
  taken off.
* **Unrest** (`0x679ae0`, at the end of slot 78): first
  `MoneyTransferInefficiency` (5%, rounded up) is lost. Each planet with
  unrest (the highest of its regions', at most 100) costs `unrest x
  gross product / 100`, rounded up. Planets at 50 or more come first,
  then 20 or more, then the rest; a group that fits is paid in full,
  otherwise the money is shared by cost. Each planet gets an
  `MdUnrest-` entry of what it got times 100 over its gross product on
  its own modifier list (planet `+0x50`). That list is cleared at the
  start of aging, but the empire keeps the reductions too and puts them
  back (pass 168, [`government-unrest-research.md`](government-unrest-research.md),
  "When unrest is worked out"), so each lowers its planet's unrest once,
  the turn it is paid for (`moo3_sim::budget`). What no planet needs
  stays in the treasury, though the ledger's Unrest line shows the whole
  item ([plan](../plans/turn-108-treasury.md)).

**The budget sliders.** The track is 243 wide and the thumb 15. The thumb is
moved by whole pixels and the share is read from its place.

* *Place* (`0x705b60`): `share / 1005 x 243 - 7`, the fraction kept.
* *Share* (`0x707bc0`, `0x422ab0`): `(x + 7.5) / 243 x 1005`, cut, less 2.
  From x -7 to 235 that is 0 to 1000.
* *Arrows* (`TMADJBTN`, `0x6ff900`, `0x707c20`): one pixel, so 4.1
  thousandths. The fraction stays between steps: from share 5, 9, 13, 17, 21
  and 25. Held (`0x6ffad0`): again after 0.5 s, then every 0.1 s.
* *Track* (`0x705ed0`): 5 pixels towards the pointer, held as the arrows, until
  the thumb is under it. *Drag* (`0x7061a0`): with the pointer, the share
  following all the while.
* *Past 1000* (`0x422a30`): the others give up what is over, first to last,
  never the one moved.
* *Amounts* (`0x422220`): what the shares buy now, not the costs as set.
* *Orders*: drawing a slider's amount orders it (`0x4220a0`, `0x422760`), so
  the tab orders all four as it opens (`0x421ee0`) and again as it closes
  (`0x4228b0`). An order counts at once (`0x677af0`), in place of the item's
  last. So a look at the tab sets every cost anew by what can be spent now,
  and LEDGER shows the new costs when switched to (`0x422ec0`, `0x422b30`).

Ported in `moo3_client::budget_slider` and `main_screen::slider_orders`; the
port gives an order only where the share or the cost differs. The top bar's
estimate follows at once too (`0x4516b0`, called by the game's loop). 
**The unrest slider's marks** (`0x421aa0`, called as the tab opens,
`0x421ee0`, and as a slider gives way to another, `0x422a30`). Three
pictures of 20 by 20, `UnrstCost_High`, `_Med` and `_Low` (a red, a yellow
and a green hand), stand where the slider would pay for the planets in high unrest,
for those and the medium ones, and for all three (`0x679950`). A mark's left
edge is at 243 x part - 10, with part the share for that cost (`0x677c30`)
in thousandths, at most 1. A cost of 0 leaves its mark at the left end; none
is ever hidden there. The other three sliders lose theirs. Ported in
`main_screen::unrest_marks`.

**The top bar's estimate** (`0x4516b0`) is written again whenever empire
slot `0x468` (`0x678030`: `0x678050` less `0x678120`) has changed. Its taxes
are worked out from the rate each time, gross product and trade each times
the rate and each rounded, so a press on the empire rate shows at once. The
product and trade are those the empire kept when its planets last worked
(`+0x34`, `+0x38`), so a planet that has left it since still counts until
the next turn. The port does the same (`main_screen::balance_estimate`).

The finance screen's BUDGET and LEDGER buttons are `SMRTAPTR` hooks whose
seventh field names the layout they open (`BudgetBigItems`,
`BudgetLedger`) and the eighth the rect it goes in (`budDestR`); the first
string is the button's picture. The port shows `BudgetScreen_BigItems` or
`BudgetScreen` whole for the chosen tab. On the budget tab it adds what
the original adds at run time: three more slider rows under `budSlidR`
(36 high), the three policy rows in `budBISDR` (28 high; the chosen one
lit with `c4white_semi`), the chosen policy's picture in `BudgIcnR`, its
description in `budOptIR` (the chosen choice's line of `BFMPE` or `BFGBP`,
or `BUDGTAXD`) and its panel in `budPOHld`. A radio group (`SMRBHOOK`)
draws its picture's frames at each `SMVALBTN` button, in name order: the
picture is four frames high, off then on. A spinner button (`SPCBKI32`:
picture, then the step, -1 or 1) is four frames too (normal, lit,
pressed, greyed). The port sends each choice as it is made instead of on
close.

Text font numbers (field 8 of a text hook) index the font file list at
the top of `fonts.txt`, from 0: condensed, bold condensed, bold extended,
extended, condensed. The layouts agree: number 4 (1649 texts) is mixed
case body text, 2 (704) and 3 (149) are capital headings, 1 (2242) bold
labels. The names under the list are not in that order.

## Shipyards: new design

`ShipDesignScreen` opens on its NEW DESIGN tab (`Tab00006`). Three
drop-down menus (`DDMENUTX`) pick the ship size (`_ddtop`, the empire's
known hulls), class (`_ddmid`, hull styles) and mission (`_ddbot`, the
rows of `MissionShipRules`); their texts are `#~ERROR~#` in the layout and
set at run time. AUTO-BUILD (`_cbauto`) makes a design from them; the
parts list (`SDBucket`) and the details box (`DetlRect`: a name edit box,
then five lines left as `No text set` and `#~ERROR~#`) show it, and
CONFIRM DESIGN adds it (order 54). The handler that builds from the boxes
is not traced.

The picture beside the boxes (`_voxel`, a `VOXLDISP` hook) is the race
family's 3D ship for the picked size, turning
([`3d-models.md`](3d-models.md), pass 201).

The port's boxes list the empire's hulls, the hull styles and the missions
(`main_screen::design_box_list`). AUTO-BUILD runs the computer
empires' designer (`moo3_sim::designer::auto_design`, falling back to
`smallest_design` for colony and outpost ships, see
[`ship-designer.md`](ship-designer.md)); the details lines show its name,
cost, space, speed and armor, or that nothing fits. Parts are named by
their `TA…` code's game string (`TAHULL00` is Lancer), else the
technology's name. Until a design is made the parts list shows the
current designs. CONFIRM DESIGN sends the design as `AddDesign` when it
passes the designer's checks. Adding parts by hand (the WEAPONS, ENGINES,
DEFENSE and SPECIALS panels), the counts, the name box, the Stealth
option and the CURRENT DESIGNS tab came later ("Shipyards: the design tabs
and FLEETS, traced again" and the three Ship Design sections after it).

## Planets screen

`Planets_Screen` lists the planets in `plsDSRct`. Under it, four drop-down
menus (`plsSorRP` PRIMARY, `plsSorRS` SECONDARY, `plsSorRV` VIEW BY,
`plsShowR` DETAILS, all `None` in the layout), eight filter check boxes
(`SMVALBTN`: Revolt, Unrest, Uncontrolled, Owned Planets, No Enemy
Presence, Within Borders, Similar Environment, Blockaded) and three
orders (Send Colony Ship, Send Outpost Ship, Set Migration).

A click on a planet's line opens its information screen; a right click only
shows help ("What the right button does").

BACK (`0x4c7c30`) picks the planet the information screen showed last, also
when the arrows were used there, and brings its line into sight. The line also
stays picked when the player leaves by the PLANETS tab or another screen and comes
back (watched in the original, QA 347), but not through a turn: the game's state as it is entered
(`0x4d0280`) makes the main screen anew and then clears the list and the pick (`0x4c7d10`, `0x958ab0`;
read from the running original's memory over a turn with a battle, 2026-12-28). A pick that is no longer
listed goes too. All four
boxes, DETAILS too (`0x4c8480`), bring the picked line into sight.

### The four boxes (plan `plans/planets-dropdowns.md`)

`0x4cc6b0` fills them, all four with the flag that opens their lists above
(see `DDMENUTX`). Their choices are kept in the interface state (`+0x98` of
`0x9d8d94`): `+0xc` PRIMARY, `+0x10` SECONDARY, `+0x14` VIEW BY (a species,
-1 for Dominant), `+0x18` DETAILS.

**PRIMARY and SECONDARY** (`0x4cd420`, the table at `0x904580`: a number and
a string's key) both list 17 sorts. `0x4cd8e0` compares by PRIMARY, then by
SECONDARY when it is another sort and not None, then by the system's name,
the system and the orbit. `0x4cd940` compares two planets:

| Line | String | Compares | First |
|---|---|---|---|
| None | `PLSONONE` | nothing | |
| Star Name | `PLSONAMA` | the system's name only, so SECONDARY orders a system's planets | A |
| Terraform Zone | `PLSOTERA` | climate class for VIEW BY's species, the viewer's own under Dominant | 0, Paradise |
| Size | `PLSOSIZD` | regions | largest |
| Gravity | `PLSOGRAV` | gravity, 0 to 4 | heaviest |
| Fertility | `PLSOBIOD` | average fertility for the species the line is shown for | best |
| Minerals | `PLSOMIND` | mineral rating | richest |
| Unrest | `PLSOUNRE` | slot 179, rounded | highest |
| Food Production | `PLSOFOOP` | colony `+0x20`, rounded | most |
| Mineral Production | `PLSOMINP` | colony `+0x28`, rounded | most |
| Industry | `PLSOINDU` | slot 181, cut to a whole number | most |
| Test Tubes | `PLSOTETU` | slot 182 (research), cut | most |
| Income | `PLSOINCO` | slot 33, the AU line's figure | most |
| Population | `PLSOPOPU` | all its people, whoever holds it | most |
| Shipyard Capacity | `PLSOSHCA` | slot 205, the largest hull | largest |
| Race | `PLSORACE` | the dominant people's species, then race, by number; no people is 255, 255 | lowest |
| Empire | `PLSOEMPI` | the holder's number; nobody is 255 | lowest |

Unrest to Income and Shipyard Capacity count a planet not the viewer's as
-1, so those come after all of the viewer's. An unknown planet never gets
to the sort: the list holds only planets with a scan view (`0x4cc2b0`), and
every view shows the figures above.

**VIEW BY** (`0x4cd4f0`) lists Dominant (`PLSSVDOM`) and species 0 to 18
(`SPECS`, Humanoid to Gnolam). `0x4c7ed0` gives the species a line is shown
for: the picked one; under Dominant the one most of the planet's people are,
or the viewer's own where nobody lives. It sets

* the habitability arrow (`0x4c8f70`);
* on planets not the viewer's, the fertility word, for the regions nobody
  lives in (below), and the gravity's colour (`0x4c9e70`);
* the species of the empty regions in the most population (`0x4cbc60`, slot
  171; a region with people keeps its own people's limit, `0x6bc420`, but
  only once a turn has been played: `population.md`, "The cache");
* the Fertility sort.

The Terraform Zone sort and the Similar Environment filter (`0x4ce2c0`:
climate class 0 to 3) take the picked species too, but `0x4ce910` puts the
viewer's own in for Dominant before they run (original-bugs row 142).

**DETAILS** (`0x4cd5d0`) lists Build Queue, Special, Economic,
Classification and Military (`PLSSDEBQ`, `SP`, `EC`, `CL`, `MI`).

The port does all this (`planet_sort_key`, `shown_species` and
`judged_species` in `main_screen.rs`, `GameState::planet_room`). The fertility and minerals words are white: their
own colours (`0x4c9e20`, `0x4c9dd0`) wait on a hidden flag (`0x958a58`), off
unless the player types a certain name, and are not ported.

### Fertility and minerals words (plan `plans/planet-ratings.md`)

Traced in the exe; the words and rows QA read in the original on the turn-200
KLACKON save come out the same.

* **Fertility** (planet base slot 26, `0x6aed90`): each region's level
  (`0x6bc3c0`), sorted from the poorest; the average of the lower half of them
  (half the count, rounded up), a half rounding up. A region someone lives in
  goes by its own people's climate class. The species asked for, VIEW BY's or
  the dominant one, counts only for empty regions.
* **Minerals**, on this list alone (slot 28, `0x6aef00`): the same average of
  the regions' mineral levels (`0x6694d0`), the planet's rating with
  `MineralTerrainMod` for the region's people and terrain, 0 to 5; the plain
  rating in an empty region. So most settled planets read lower than their
  rating. The Minerals **sort**, the SURVEY panel (`0x48ea50`), the planet
  screen (`0x572b30`) and ground combat (`0x442050`) use the plain rating.
* SURVEY asks fertility for the viewer's own species, and on the viewer's own
  planets for the dominant one; the planet screen always for the dominant one.
* **Specials** (`0x4ca660`): the planet's two name slots, `+0x138` and
  `+0x140`, in order; the same name twice is written twice. Galaxy making
  (`0x6c8240`) fills them from the regions in order, then the planet's own.
  Taking the first out moves the second up (`0x693ee0`). Saves keep them.

### Filters, details and order buttons (plan `plans/planets-filters-details.md`)

Traced in the exe and watched in the original on the turn-200 KLACKON save,
unless a line says it is only traced.

**The filters** (`0x4ce2c0`, a mask of flags from `0x4c8050`). A planet with
no scan view is not listed at all (`0x4cc2b0`); the tests below read the
planet itself, not that view.

* **How long a tick lasts.** The eight ticks are one word, `+0xa` of the interface state
  ("Which tab a screen opens on"). It is made once, as the program starts, with none
  ticked. Only a click on a box writes it (`0x4c8250` to `0x4c8020`), and the screen shows it
  as it opens (`0x4cc6b0`). No save holds it. So a tick stays over leaving the
  tab, another load and a new game, until the program ends. Read from the running original's memory on
  2027-01-01: 0 with the save of turn 14 just loaded; `0x80` once Owned Planets was ticked; still `0x80`, and the
  box ticked, after the tab was left, after the save of turn 3 was loaded, on the main menu and in a
  new QUICK GAME. Where a loaded save opens with Owned Planets ticked, it was ticked
  earlier in that run. The port does the same, in a network game too since 2027-01-01.
  Looked at again that day, as QA saw the box ticked at every fresh start under Wine: on Windows, with the saves of turns 3, 15,
  30 and 80, each loaded right after the program started, the word was 0 on the main menu, after the load and with
  the Planets screen open, and all eight boxes were empty on the screen. The Master's notes of the Planets screen tick
  nothing either. The word is set to 0 as its object is made (`0x4b2d8c`), before anything reads it, and each box is
  set from it as the screen opens (`0x4c8050`), so nothing was found that could differ between two machines but a click.
* Revolt (`0x1000`) and Unrest (`0x2000`) are one test: `0x4ce5e2` checks
  both flags at once, and with either set keeps a worst unrest state (planet
  slot `0x2c4`, `+0x14c`) of 1 to 4, whoever holds the planet. The tests for
  one flag alone, below it, are never reached (original-bugs row 145). State
  4 passing and state 5 (Subjugated) failing are only traced.
* `+0x14c` is set by the turn (`0x699630`) for planets with a colony, so
  nobody's planet stays at 0.
* No Enemy Presence (`1`, `0x4c7e00`, `0x4c7d30`) asks the planet's star, not
  the planet: it drops all of a system where any other empire has a system
  object (star slots 27 and 28: planets, outposts, people or lost claims
  there), or where a task force of another's waits (slot 57). It asks nothing
  about war, treaties or scans, so an ally's outpost counts. The port:
  `settling::others_at`. On the turn-200 save it keeps 51 of 356 planets, the
  same ones in both; the other filters' counts agree too (`Revolt` and
  `Unrest` 7, `Uncontrolled` 52, `Owned Planets` 43, `Within Borders` 46,
  `Similar Environment` 97, `Blockaded` 0).
* Within Borders (`0x100`, `0x4ce398`) keeps a star where the viewer has a
  system object (slot 29), so its outposts' too, or whose every lane is known
  and enclosed (slot 37, `0x6d5740`): `settling::within_borders`.
* Uncontrolled (`0x800`, `0x4ce599`) and Owned Planets (`0x80`, `0x4ce5b3`)
  read the planet's holder, `+0x14`, as it is now.

**Classification** (`0x4cb8f0`) always writes two lines, `PLSDCLA1` and
`PLSDCLA2`, "Classification 1: %value%" and 2, with the colony's classes
(`+0x10`, `+0x14`) from `PLCLS`; an empty one reads "No Class".

**Military** (`0x4cb5b0`) always writes three lines:

* the kinds of base there, `PLSDMMIS`, `PLSDMBEA`, `PLSDMFIG` (Missile, Beam,
  Fighter) with ", " between them, or `PLSDMNOB`, "No Planetary Bases". Planet
  slot 373 (`0x6a3790`) looks for ` MisBase`, `FireBase` and `FightBas` in the
  buildings not destroyed (`+0x1c`) of the planet, its regions and their
  areas. It passes over a region the planet's owner does not hold and one in
  state 4 or 5 (only traced);
* `PLSDMORB`, "Orbitals: %value%": the planet's orbitals (`0x6ac5e0`, the list
  at `+0x194`) that are not dead (`+9`);
* `PLSDMGRU`, "Ground Units: %value%": the viewer's units (`0x6a1770`).

These lines have no "- " in front, unlike the Build Queue's.

**Economic** (`0x4cb270`), checked against QA's figures of Achird I to IV:

* Mil, Plt, Econ, Terr and Research are categories 1 to 5 by `0x4cb0a0`: the
  category's whole AU (slot `0x3f4`, `0x69b3b0`: budget x share / 1000, cut)
  turned back into thousandths of the budget (slot `0x3f0`, `0x69b2c0`) and
  divided by 10, cut. Mostly that is the share cut to whole per cent; with a
  budget under 1000 AU it can be less.
* Tax Rate: the rate (slot `0x9c`, `0x69da90`, colony `+0x80`) x 1000,
  rounded (`0x6f3b50`), then divided by 10, cut. The planet's own screen
  rounds once, from the rate as kept (`0x578540`: x 100, `%.0f`), so 18.9%
  reads 18% here and 19% there (original-bugs row 166), and 21.5%, kept as
  21.4996%, reads 21% on both.
* Econ AI: `PEconAIR`, a check box (`but_checkbox`), ticked by the viceroy
  byte (slot `0x3c4`, `0x6af2d0`, planet `+0x178`), the same as `BuildAIR`.
  Its callback `0x4cb1e0` calls slot `0x3cc` (`0x6a1a40`), which gives order
  72. Only the viewer's own planets have it: the rest show Special
  (`0x4cbc60`).

The port: `economic_details`, `order_planet_line` (this turn's orders) and
`planet_econ_ai_under` in `main_screen.rs`.

**The order buttons** (`0x4cd6c0`; the answer is `0x4cbe50`: 0 active, 1
active and pressed, 2 grey). All are grey with no planet picked. No ship is
looked for.

| Button | Active |
|---|---|
| Send Colony Ship | the holder's number is 32 or more: 255 is nobody; the Guardian is 32, so its planet counts as free (only traced) |
| Send Outpost Ship | the same, and the outpost there (slot `0x254`) is not the viewer's |
| Set Migration | planet slot 144 (`0x693a30`): the viewer's planet whose regions are under 0.75 full on average, or nobody's planet where the viewer holds a region |

The average is over the regions, not all the people over all the room: on
that save Tarsin I (8 of 11) is grey and Tarsin II (22 of 30) is not.

A press is kept as a pick (`0x4cc020`) and the picks go out together
(`0x4cc0f0`): the colony list's orders 66 and 68, the outpost list's 69 and
71, and 36 for migration. The military sends the ships
([`ai.md`](ai.md), "Three lists").

The port: `planet_passes`, `planet_line`, `planet_bases` and
`planet_order_active` in `main_screen.rs`; `planet_order` switches the lists
(orders of the turn, `Command::SetColonyTarget` and `SetOutpostTarget`).

**What shows a pick** (traced, not watched; `0x4cbfa0` answers for a planet
and a button, clicks not yet sent first).

* The button: `but_radio02_2pb` is 90 by 30, four frames: raised, sunk, and
  both at half opacity. Active is frame 0, active and picked frame 1; greyed
  adds 2. The port does the same (`planet_order_shows`). While picked, the original also
  moves the words 2 right and 2 down (`0x4cc800`); the port does not. A greyed
  button there keeps the value of the planet picked before, so it can stay
  sunk; the port's goes by the planet.
* The line (`0x4c9180`): three 15 by 15 pictures right of the habitability
  bar, at 95, 19 (`_colony`, `ico_plnts_colshipSent`), 95, 39 (`_outpost`,
  `ico_plnts_outshipSent`) and 95, 59 (`_migrat`, `ico_plnts_policset`);
  nothing where the planet is not picked. `mark_planet_line` in the port.

**The star system screen's SEND COLONY and SEND OUTPOST** (`0x589100`,
`0x58a7f0`, traced). With no force picked, or one without the right pods, a
click switches the planet on the list at once, and the button reads CANCEL
COLONY or CANCEL OUTPOST for a listed planet. Ships on their way do not count.
Both are grey on the viewer's own planet, and SEND OUTPOST where anyone has an
outpost; another empire's planet does not grey SEND COLONY. With a force picked
that has the pods, the button reads CREATE COLONY or CREATE OUTPOST and sends
that force itself, or CANCEL and calls it back. The port does this
(`settle_button` in `system_screen.rs`). The marks beside a planet are for
listed planets only too: `0x48de80` asks the viewer's list of colony targets
(`0x625240`, military `+0x1dc`) and of outpost targets (`0x626170`, `+0x1e8`)
whether the planet is there, and nothing about ships, percent, scan or owner.
So a colony ship under way to a planet that is not listed shows no mark, though
the pictures are called "ship sent": Pinell III of the turn-200 KLACKON save,
which another empire owns and a detachment is bound for. The marks
are drawn again as either button is pressed (`0x58ac33`, `0x58ac76`). An
earlier note here, that ships on their way show the mark too, was wrong.

*Calling back* (`0x58a7f0`): a task force gets order 73 with mission -1
(`0x49be50`), at once; nothing when it got away from a battle (`+0x2c`). Its
route stays, unlike with CLEAR AI ORDERS. `0x49bfa0` gives what it had aboard
back to the planet's entry on the list, which stays, so the military may send
the force again as the next turn starts. A system ship gets order 65 with 0.
Sending a task force clears its route first (order 64 with -1), which the port
does not do. The original writes the button's words as a force is picked
(`0x589b60`), not as another planet is; the port keeps them right for both.

## SitRep (QA v4)

`Sitrep_screen` (`0x457690`) lies over the map: the frame's black is not
drawn under it. Its report backing (`ReprtBkg`, `b3iii_2_2pb`) and header
tab (`Tab`, `b13iii_2_2pb`) are tiles whose last field is 0.25, how opaque
the tile is drawn, so the map shows through a dark blue. The other tiles
are 1 (seven `c4…` backings are 0.5; 0, on scroll thumbs and tracks, is
drawn whole). `moo3_client::screen` now applies the field to `SMSTTILE`
and `TRISTILE`.

The header shows `SITRGCYC` with the galactic cycle (`%s %.1f`, 1.5 a
turn) in `GalcCycR` and `SITRGTRN` with the turn (`%s %d`) in
`GameTrnR`. The nine `FilterNR` boxes are bit N-1 of a word in the
player's settings (`+0x4c` of `+0x8c` of `0x9d8d94`); a click
(`0x457470`) sets or clears it and lists the reports again. The list
(`0x457190`, gathered by `0x5880b0`) takes red reports, then events,
yellow and green, each in its template (`Sitrep_Red_Item_template` and
so on: a 755x77 box, `b1black_st_1pb` under the colour's frame, the
row's `Icon` in `EvntIcnR`, a dotted line and the text; events a 755x112
box with a large picture), stacked 5 apart (`AUTOSTCK`). A red, yellow
or green report shows only when its colour's box (`0x1`, `0x2`, `0x10`)
and its group's box are both checked (`0x5881b0`): `TECH_BRKTHRU` `0x20`,
`TF_BUILT` `0x80`, `SPIES` `0x4`, `MILT_CONST` `0x8`, `CONST` `0x40`,
`MIGRATE` `0x100` (`0x587d50` turns `Class` into 1 to 6); other groups
only by colour. Events are never filtered (original-bugs row 89);
in version 1.3 they go by their group's box and any colour's ([missing-reports-1.3.md](../plans/missing-reports-1.3.md)).

The port keeps the word in the client, all boxes checked at the start as
in the original's captures; the wheel and the scroll bar move the list by
pixels, and it ends at its last report ("Lists that scroll by pixels"). Links in the text are underlined and
clickable (sitreps.md, Links).

Behind it: opening the SitRep (`0x44b160`) keeps a picture of the star
display at a quarter of its light (`0x7770a0(8)`), so the stat icons at
the top show faintly through the title row and never over it.

### The SitRep of a loaded save (QA v14)

A save keeps its player's SitRep (`SITREPSV`, written by `0x588270`):
the player's id, a count, then for each report its kind's name, two
8-byte numbers (uninitialised stack in the samples), the args block's
four strings (`+0x10`, `+0x28`, `+0x40`, `+0x58`: `%subject%`,
`%Value1%`, `%Value2%`, `%Value3%`, links in their `<H>#<Kind>id#Name<H>`
form) and the flag byte (`+0x78`). Loading (`0x588430`) clears the
reporter and posts each report again through `0x587b30`, so the loaded
turn's SitRep lists the news the turn brought. The port did not read it
and showed an empty SitRep until a turn was played. It now builds the
list from the save when an original save is loaded and no turn has been
played (`sitrep::from_save`, `Hud::saved_sitrep`); the turn-100 save
shows the stolen Netizenship technology, the leader's offer and the
constructions, as QA saw in the original. The text is picked from the
kind's three by the line's place, where the original calls `rand()`
again.
## Which tab a screen opens on (QA v4)

The Personnel and Foreign Office buttons open the tab shown last. The
original keeps it in its interface state, the object at `+0x98` of
`0x9d8d94`, which `0x4b2d70` sets up when a game starts:

* Field 2, Personnel: `0x4487f0` opens `Leaders_Screen` (LEADERS) when it
  is 0 and `Leaders_Screen_EspOpen` (ESPIONAGE) otherwise. LEADERS
  (`0x448420`) sets it to 0, ESPIONAGE (`0x4484b0`) to 1. It starts at 1,
  so the first opening shows ESPIONAGE.
* Field 8, Foreign Office: `0x43bbc9` loads `ForeignOffice_screen`
  (DIPLOMACY) for 0, `ForeignOffice2_screen` (ORION SENATE) for 1 and
  `ForeignOffice_screen_Matrix` (FOREIGN MATRIX) for 2. It starts at 0.
  When `0x5c0c40` finds no senate (returns -1), a 1 goes back to 0 first.

The port keeps both in the client (`personnel::Picks::first`,
`fo_diplomacy`), so they last while the client runs.

**Through a load.** The same object holds the tabs of Technology (+0), Empire
(+1), Finance (+3) and Victory (+0x29), and Planets' filters and boxes (+0xa to
+0x1c). `0x4b2d70` is called from the game object's constructor (`0x4acc40`),
which runs once a program run. No code was found that sets them back when a
game is loaded (`0x449790`, `0x4ac6c0`, `0x4b0850`), so the original
keeps them, as the port does. QA confirmed it in the running original
(2026-12-25): only a fresh start opens on the first tabs with the filters clear.

The map is kept too. As the playing state ends (`0x4514c0`) its place, zoom,
turn, tilt and switches are copied out, and `0x450220` puts them back while
`0x9eba0f` is set. Only a new game clears that flag (`0x4542f0`). So a new game
and the program's first one open on the home star, and one loaded later where
the map was. Port: `opens_on_home`.

**RECRUIT THIS SPY TYPE.** `0x445140` greys it on a full line, but as the screen
opens on ESPIONAGE it runs before the button is there, so the button is lit.
The tab opened from LEADERS (`0x4484b0`) runs it again and greys it. The port
does the same (`personnel::Picks::open_espionage`).

## Galaxy map stars and the top bar (QA v4)

The original draws each star as a small glow picture on black, with a
faint dust of points. Its pictures are `Graphics/Junk/StarTest1` to `9`
(and `8b`): a red glow, orange, yellow and pale yellow four-pointed
flares, a white and a blue-white star with a halo, a small violet one, a
blue swirl and a cyan burst. `StarTest` is named in the code only by the
star map test states (`tGameStateStarMapTest_v2`/`_v3`, loader
`0x4db3b0`). That loader gives pictures 1 to 7 to random stars with
weights 36, 23, 16, 11, 7, 4 and 3 in 100, the M to O spectral shares, so
the port draws M to O with 1 to 7, black holes with 8 and neutron stars
with 9 (`moo3_client::scene::star_picture`). The real map's drawing code
(`tStarFieldAndLanes`, `StarMapD`) is not traced; the mapping comes from
the pictures and the captures. The window blends in linear light, so the
pictures' soft edges are given linear alpha (`Image::glow`); otherwise
each star shows a grey square. A star an empire holds has its name under
it in that empire's colour (the `GalaxyLevel_SystemInfo` name style).
The dust (`FlotsamTest1` to `3`, `0x566900`) is drawn on both maps (see
"Planets screen's LOCATION tab").

### Lanes, dust and the graphic detail (9.43)

`0x566fd0` gives each link a colour, five bits a channel, and `0x5688c0`
draws it. A lane explored at both ends is (12, 12, 31), a wormhole
(10, 20, 10). One explored at one end only is (31, 31, 31), or
(24, 31, 27) for a wormhole. A link unknown to the player is not drawn.
Off-road links ((15, 15, 10)) are drawn only with the map's `+0xd6` set,
and lanes take their owners' colours only in mode 1 (`+0xd7`). The map
starts with both off, and the key table (`0x41b6d8`) binds no key to
`+0xd6`; `b` turns the owners' colours on (plan 9.22).

A link is a line a pixel wide at 20/32 of its colour, with one at 10/32 on
either side (the depth shade `0x568840` of the mean depth of its two ends,
which is 20 in the map's plane; `+0xda` 0). On
a capture of the first turn the white lanes have 19 and 9 of 31.

`GraphicLevelDetail` (`0x97a048`; 0 Low, 1 Medium, 2 High) sets what moves:

* Low: nothing; the dust is at full brightness.
* Medium: the dust twinkles. Speck `i` reads the cosine table at
  `(i mod 64) / 64` of a turn, moved on by `((i mod 8) + 1) / 8` of 0.22
  turns a second (`0x90f320`): 0.65 up to 0.75 of the table, then 0.65 plus
  twice what is over. A speck below the plane loses 0.005 a parsec, to no
  less than 0.6, on every setting.
* High: the nebulae turn, and links in the three colours other than white
  and off-road's shimmer. Link `i` of all, with `n` half the count of such
  links rounded up, reads the table at `(i mod n) / n`, moved on by 0.125
  turns a second (`0x90f2c8`): the colour times 0.75, or 0.75 plus twice
  what is over 0.75. A channel at 31 stays.

The turn tables are the sine (`0x9d95c4`) and the cosine (`0x9db5c4`);
earlier notes had them the other way round, which put the dust, the
nebulae's cubes and the arms of new galaxies in the wrong places. With
them right, every one of 28 specks read off the capture lies on one of the
port's (`dust_lies_where_the_original_draws_it`).

### Panels that slide open (9.43)

A tab that opens a panel is an `SMRTAPTR` hook
(`tSmartApertureButtonAuto`: step `0x736d10`, geometry `0x735830`, motion
`0x735ea0`). Its flags (the second last field) are 1 start open, 2 a
second click shuts it, 4 and 8 the way it opens, `0x10` centre the strut,
`0x20` open at once and `0x40` change the words' colour. Its last field, a
rate, counts only when the global speed is 0, which it never is. The global
speed (`0x9d9388`, set by `0x41f947` from `globalAnimSpeed`) is 500 for Off,
then 9, 12, 15 and 20.

The panel starts as a slit two pixels high at the edge of its place
nearest the tab, as wide as its strut (22 for the departments), centred on
the tab. It grows to its full height in one over the speed seconds, then to
its full width in as long, and after a few frames shows what is in it.
Shutting hides that first and goes the same way back; another tab of the
same set waits until it is shut. The bottom bar's eight tabs have flag 2
only, so the department frames slide; tabs inside screens have `0x60` and
do not. Ported (`moo3_client::slide`).

**Which way a panel goes** (`0x735830`). The middle of the tab is measured
against the rect the panel goes in: the nearer of its left and right edges
against the nearer of its top and bottom. The panel starts at the nearest of
the four, two pixels along that axis and as long as the strut along the other,
and opens along the first axis first; sideways when the two are equal. Flag 4
makes it sideways whatever is nearer, flag 8 up or down. `0x100`, `0x200` and
`0x400` add 1, 2 and 4 to the strut's size for the slit.

**While any of them moves** a press on any aperture tab is lost (`0x736700`
looks at the count `0x9d8eac`). Only the panel's ground and the whole strut
show; what is in it comes once it is open and goes first when it shuts. The
strut lies over the tab and the panel's edge, so the two run into each other. A tab
with flag 2 shuts its panel on a second press. The sounds come when it is there:
`APRTOPEN` open, `APRTCLSE` shut.

The tabs without `0x20`, besides the eight departments:

| Tab | Panel | Flags | Way |
|---|---|---|---|
| `Planet_information` `PStrBtnR` | `Planetary_structures_panel` | 2 | from the right edge, then up and down |
| `Planet_economics_2` `MiltBQuR`, `PlntBQuR` | `PlanetBuildQueue` | 6 | from the left edge |
| `SystemSurvey_PlanetEcon_Panel`'s two | `SystemSurvey_BuildQueue_Panel` | 6 | the port opens the planet screen's list instead |
| `ShipDesign_Ship`'s four item buttons | `AddWeaponsPanel` and the others | `0x306` | from the left edge, the slit 3 longer |
| `Leaders_Esp_ListSpy` `espRApAI` | `Leaders_Esp_AgtIns` | 2 | from the edge nearest its tab |

Ship Design keeps what its open panel greys until the panel is shut
(`0x51b170` does nothing while one moves). The charts `UnrestByLocation` and
`UnrestByFactors` are on SOCIAL RELATIONS alone, which the original never opens
(row 11.1); the tabs of DEMOGRAPHIC INFO have `0x60` and do not slide.

**The planet screen's headings** (`LSACRBTN`, `0x729190`, step `0x728c60`)
unfold instead. The small panel's ground grows upward from its foot to the
larger one's height in one over the speed seconds, its heading on top. For
ECONOMICS and ENVIRONMENT that is all. For MILITARY INFO, PLANET
CLASSIFICATIONS and DEMOGRAPHIC INFO the background then widens out of that
column in as long (`tAnimateComponentExpansion`, `0x709800`, made in
`0x584060`), and only then the contents come. Shutting goes the same way back.
`ACRDOPEN` or `ACRDCLSE` sounds as it starts. A heading pressed with another
panel open shuts that one first and opens after it (`0x9d8b98`); a press while
one moves is lost. ECONOMICS shuts its build list before itself (`0x578060`).
A screen opened on a panel or a queue presses the heading, then the tab, as it
opens (`0x5723d0`, `0x90fb78`), so these slide too.

**Panels that move in from an edge** (`0x70aec0`, step `0x70af40`) take a
fifteenth of a second whatever the option says: a law's and a bill's, the game
menu (`0x44e98d` down, `0x44e756` up), the chat panel (`0x44f106`) and the trade
pane of a diplomatic exchange (`0x431750`, from its left edge). Each is cut to its
place. In the port the option's Off puts these there at once too.
A new exchange opens with its trade pane already in its place (`0x432480` writes
the place itself); only picking a message moves the pane.

**A panel is empty for a picture at its full size.** The headings' effect finds the
panel is as large as it gets on one picture (state 1) and puts the contents in on
the next (state 2). PROPOSE NEW BILL is such a heading.

**How far from one picture to the next** (`0x76c1e0`): the time since the last
picture, with no limit. The port's clock for slides (`slide::Clock`) goes at most a
thirtieth of a second a picture. A maximised window takes about 60 ms a picture, so
a slide of 67 ms was over by its second picture and looked as if it was not there.

Not ported: a department told to shut, or another tab of its screen, first shuts a
sliding panel open inside it (`0x7356c0`); the port takes it away with its
screen.

### The map's opening view (QA v10)

Measured on a capture of the original's turn-1 map (`HUMAN Turn
0001.gam`, `MOO3_RE/observed/screens/t0.png`) against the save's star
places: the home star Unuk is at the centre of the 800 by 600 screen,
and Zhardan and Dabih lie 320 left and 237 up, and 177 right and 183
up, of it. Their places differ from Unuk's by (-53.0, -39.5) and (29.5,
-30.6) parsecs, so the map shows 6.0 pixels a parsec across and down
alike, straight from above, and a smaller y is higher on the screen.
The home star is at the centre only to within 6 pixels: see "Where the map is
centred" below. The port drew the galaxy the other way up (y growing up the screen);
`Camera` and the map shaders now draw y down. A game opens on the
player's home star at 6.0 pixels a parsec of the 800 by 600 screen
(`Camera::open_on`, times the window's scale). How the view turns is in
"Turning the map, and what cuts it off". Zhardan's and Dabih's names show on the original's turn-1 map
(other empires' home systems); see the next section.

### Where the map is centred, and what a press on it does (7.14)

Read in the program and in the running game's memory (KLACKON turn 200, HUMAN
turn 1; [plan](../plans/map-place-and-presses.md)).

* **A star** (`0x570a70`: a game's opening, `h`, `s`, LOCATION). The map's middle
  is the star's place with its fraction cut off (`0x6f3b30`, a division that cuts
  towards 0). Voross at (43.742, 10.565) gives (43, 10) and is drawn at (404.5,
  303.4); Unuk at (-4.341, 67.891) gives (-4, 67). **A ship picture** (`f`,
  `0x570ea0`) is centred on exactly. Ported (`Camera::look_at_star`, `look_at`).
* **A press** of the left button does it all (`0x567c00`): it opens the star's
  panel or the fleet panel, sends the picked task forces, closes both panels on
  empty space, and as the second within 0.5 s on the picked star opens its
  system. A drag of any length after it and the release change nothing, but that
  a ship picture held since the press is sent to the star under the pointer.
  Only the distance to a star or a ship picture counts, under 16 pixels: a name
  and a lane are empty space. Ported (`Hud::press_map`, `App::map_button`); the
  port used to wait for the release, and took one 4 pixels off for a drag.
* **The right button** drags the map 0.03 x `MapScrollingSpeed` (50) x the fourth
  root of the zoom times as far as the pointer went, 2.35 times at the closest
  zoom. Each picture's part is cut to whole steps of `zoom / 3` pixels
  (`0x90f288`), and the steps go in a signed byte, so more than 127 turn back.
  That third is 0.33333334, so a drag of just n steps is n less a hair. **Across**
  (`0x56851c`) the quotient stays in the processor's wide register and is cut to
  n - 1; **down** (`0x56852a`) it is first stored as a 32-bit number, which rounds
  it up to n. At the closest zoom 6 pixels a picture are 2 steps across and 3
  down, and 2 pixels are none and 1. It shows only where the zoom makes whole
  steps, as the closest and the farthest do. Measured in the running game (HUMAN
  turn 5, 46 drags at zooms 6, 4.02 and 1): all as this rule has it, but for two
  a step longer across, where a picture took two moves. Ported (`Camera::drag`,
  `App::drag_map`, 60 pictures a second).
* **Where it stops** (`0x5678e0`). The box round the stars, 0 in it, is cut to
  whole parsecs (`+0x110` to `+0x116`) and held against the middle's place with
  its sign turned, as `+0x20` of the map's node has it: with stars from (-273,
  -194) to (264, 187) the middle stops at (-264, -187) and (273, 194). Ported
  (`Camera::keep_in`).
* **In 1.3** the port does none of this cutting: a star gone to is in the very
  middle, a drag counts every pixel at the same speed, and the map stops at the
  outermost stars with one always in view (`Camera::keep_on_stars`,
  [plan](../plans/galaxy-map-1.3.md)).

### How close the map gets, and the empires' borders (9.27, 9.22)

`0x567c00` keeps the zoom between 1 and 6 pixels a parsec of the 800 by
600 screen, so a game opens as close as the map goes. Star names, the
selected star's panel and what the borders draw over the stars show only
above 2.5 (`0x90f268`, `+0xe8`). Ported in `camera.rs`; the port used to
zoom from 0.05 to 200. How many notches of the wheel the farthest zoom takes
hangs on the frame rate: 13 for QA's original, 23 on another PC, and it is 1
pixel a parsec in both. The map has no menu on the right button: that
button drags it, and the left one does not.

The `b` key (command `0x2e` of the key table) turns the borders on and off
(`+0xd7`) and builds the map again (`0x566fd0`, mode 1):

* A lane explored at both ends has the colour of the empire that owns the
  most planets at each end, if that is the same one (star slot 30,
  `0x6d7960`: none when two own as many), else grey (15, 15, 15). A lane
  explored at one end stays white and wormholes green. Lanes in these
  colours do not shimmer.
* Every star, black holes and neutron stars too, is drawn as one of class A,
  the white picture, in the colour of that same main owner if it is the player
  or an empire the player has contact with (`0x567229`, `0x5bdf80`). The rest
  stay white. This holds at every zoom.
* Over a star the map names, its foot at the top of the star's picture, is
  the flag (`pflagNN_g`, 20 square) of the empire whose colour the name
  has, in that colour, or `ico_contestedsystem` where the name is grey.
  Nothing over a star nobody holds.
* The flag stands in a frame (32 by 54, the flag 28 up) if a planet there is
  a base: `ico_TFframe_base`, or `_baseseat` if an empire has its capital
  there. The base test is planet slot 27 (`0x6a3770`), which asks `0x6a33a0`
  for `MoblCent`; that says yes for the building and also for its owner's
  capital, built or not. So the third picture, `ico_TFframe_seat` for a
  capital with no base, never shows. The frame is light grey when none of
  the bases is the player's (`0x565380`, `+0x54` of the star's record),
  whoever owns them and whether the player has met them or not.

Ported as `scene::star_mark`, `scene::star_tint` and `Scene::show_borders`; `--borders` turns
them on for a screenshot. Not shown by the original, so not ported:

* The fleet floatie (`FleetFloatieDetails`, `0x44afd0`): a developer's box of
  raw numbers (`Orders`, `Target Civ`, `Ring Sizes`), whose close button
  (`fltBDClo`) its layout does not have.
* The map's other switches (`0x2f` to `0x32`, `0x4c` to `0x4e`): the key table
  has no keys for them.

A department's strut (`MainUI_<name>Panel_Strut`, 22 by 30 at y 525) joins its
frame to its tab in the bottom bar. The port left it out; it now draws it
with the frame (`slide::strut`).

### The main game's hot keys (9.22)

Two key tables are made at `0x41b270`: `SCKeyMap` for space combat (`0x41b2b5`
to `0x41b69c`) and `GMKeyMap` for the main game (`0x41b6d8` to `0x41b99c`). No
entry asks for a modifier or for a key let go. The window procedure (after
`0x6e5040`) sends characters (`WM_CHAR`) to `0x452620` and keys without one to
`0x452c70`, both through `0x4d0020`. Held keys repeat, a letter with Ctrl is a
control character (Ctrl+I is Tab, Ctrl+M Enter), and nothing with Alt
arrives. `0x4d0020` itself takes Ctrl+S and Ctrl+O, the save and the load panel
(`0x44a910`, `0x44a8d0`), and Shift+F4, a PNG picture of the screen
(`0x777a10`). While a text box has the focus only Escape gets through.

The port adds a key of its own, Alt+Enter: full screen and back, on every screen
(`full_screen.rs`, row 7.15). It takes nothing from the original, which gets no key
pressed with Alt.

Shift+F4 is tested by each game state before its other keys: the menus
(`0x4bd870`), the game (`0x4d0020`, so under a Master's note too and never with
F4's department), space combat (`0x4d9070`), the combat schedule (`0x4b6230`),
the multiplayer screen (`0x4eef70`) and the game's end (`0x4b98f0`); not movies
(`0x4c3c60`) or a turn being played (`0x4d22e0`). Ctrl does not matter, and a
held key goes on. The file is `%d%b%Y %H_%M_%S.png` in local time (`0x93f853`),
with no folder: beside the game. One of the same second is written over. It is
the whole screen, without the pointer; nothing is shown or played after, and no
error. The setting `snapshotIndicateCursor` (off) would ring the pointer in red.
Ported as `HotKey::Picture`; the file goes in `Screenshots` beside the port's
`Saves`, for the game's folder may not be writable. The ring is not ported.

The keys that move the map are asked for each frame by the key and not the
character (`0x41b9b0`, `0x6e4ba0`), so Shift changes nothing, and the number
pad's `-` does not zoom.

"Covered" is `0x95846c`: a department, the SitRep, the encyclopedia, an
ASSEMBLY screen or a planet screen not opened from the star system screen.
"The map" is neither that nor the star system screen (map `+0xdc`).

| Key | What it does | Where |
| --- | --- | --- |
| `h`, `H` | home (`0x570e50`) | the map |
| `s`, `S` | the next or last system of the empire's own list (slot `0x2d8`, `0x6763d0`: in the order it gained them), home when no star is picked; from a star not in it the first or last (`0x570ba0`, `0x570d10`) | the map |
| `f`, `F` | the player's next or last ship picture (`0x570f60`, `0x571020`) | the map |
| `c`, `C` | the planet shown last (`0x959008`), or the capital (slot `0x154`); on a planet screen it opened, Back | the map |
| `.` `>` and `,` `<` | the planet screen's arrows; on the star system screen a click on the next or last planet, anyone's, going round, from none the first or last (`0x4918c0`) | those two screens |
| `-` typed | Back on the planet screen (`0x571760`); from the star system screen to the map (`0x491f80`) | those two |
| `b` (no capital) | the borders | the map |
| `g`, `G` | Escape until nothing is left to close, with no question (`0x9eb98b`) | everywhere |
| `m` (no capital) | the last Master's notes again | everywhere |
| `?` | the hot key list | everywhere |
| Space, F1 to F9, Tab | SITREP, the encyclopedia, the departments, the next tab (Shift: the last) | everywhere |
| Enter, Shift+Enter | the map level (`0x5678c0`), unless covered; the turn's end (`0x44f920`) | |
| `` ` `` | the chat panel | a network game |

`h` and `s` both go through `0x570a70`: nothing for the star that is picked
already; else the map goes there as close as it gets, the fleet panel closes
and the star's box opens. `f` (`0x570ea0`) lets the star go, puts the picture in
the middle and opens the fleet panel as a click does. It follows the map's own
list of ship pictures (`+0xb8`): those on lanes, then star by star the player's
own that are to leave and the empires' in their order. It goes on from the
picture last shown (`+0xd0`), which a click on any empire's sets and a click
elsewhere clears. The picture that stands for several empires is nobody's.

**Escape** (`0x452160`) closes the first of these that is up: the alarm's box,
the save panel's question, the save or load panel, the hot key list, GAME
OPTIONS, the questions to quit and to end the game, an item panel on NEW DESIGN
(`0x9d9368`, below), the open department, SitRep or encyclopedia, the star system screen, and a planet
screen by its Back. With none it asks whether to end the game (`0x44e400`). It
never closes the picked star's box, the fleet panel or GAME MENU. A planet
screen from the Planets list goes back to the list (the list's department closed as the
planet opened, `0x5714e0`, so it is Back that is pressed; QA saw it, 2026-12-27);
from the SitRep back to it; from the star system screen back to that. With one
of the planet's panels open it closes that panel alone: the panel turns
everything in `PlntView` into a still picture (`0x571f00`), BACK with it, so
Escape does not find `PltBackB` and presses the button in `0x9e3708`, which each
panel sets to its own once it has opened (`0x584060`, `0x57e790`, `0x583430`,
`0x578540`) and clears as it has shut. ECONOMICS shuts its build list first
(`0x578060`). The RENAME box hides nothing, so with it up Escape leaves the
screen (QA saw both, item 327). A panel on its way takes no Escape in the port.
Each of NEW DESIGN's item panels (weapons, engines, defense, specials) puts its own
tab's button in `0x9d9368` once it has opened (`0x51b5b7`, `0x51bc28`, `0x51c315`,
`0x51cb05`) and clears it as it has shut, so Escape shuts the panel alone, with the
speed box in use or not (QA saw ENGINES, item 333), and a second Escape the screen.
A Master's note takes only Space and `m`, its button, and lets no Escape through
(`0x4ee240`).

The encyclopedia (`0x44e180`) is a screen like the departments: one closes the
other. It covers y 22 to 551, and the bars' buttons work over it: a tab
(`0x44fd00`) and SITREP (`0x44dd80`) press its CLOSE (`0x44e090`) and open, its
own button closes it, GAME MENU (`0x44e8d0`) drops down over it, and TURN
(`0x44f920`) ends the turn.

Ported as `moo3_client::hotkeys`, `Hud::press_key` and `Hud::close_top`. A held
Shift+Enter does not end turn after turn, as the original's would. Read in the
code and not watched there: that GAME MENU stays. The space combat table is not
ported whole (9.22).

**In version 1.3** (plan row 10.45, [plan](../plans/keys-notes-lists-1.3.md)) the list names F6 the foreign office, F7 to F9 planets,
shipyards and victory (`hotkeys::corrected`), and `<` and `>` go to the first and last planet, as it says.

#### Keys behind panels, notes and questions (9.22)

This is the original's. In version 1.3 Escape closes what is on top alone, the map's keys do nothing behind a panel, and Ctrl+S and Ctrl+O
open no panel that is open already ([plan](../plans/keys-notes-lists-1.3.md)).

Each game state has its own key handler: the game `0x4d0020`, the menus
`0x4bd870`, the multiplayer screen `0x4eef70`, the scheduler, bombardment and
ground phases `0x4b6230`, space combat `0x4d9070`, a turn being played
`0x4d22e0`, the game's end `0x4b98f0`, movies `0x4c3c60`. Only the game's has the
key table. It takes a character in this order:

1. Ctrl+S and Ctrl+O open their panels, whatever is up (`0x44a910`,
   `0x44a8d0`).
2. With a text box in use (`0x72f900`, one under a panel too) only Escape goes
   on.
3. `0x452620` (and `0x452c70` for keys without a character) first asks the
   note's gate, `0x4ee240`: with a Master's note up, Space and `m` press its
   button and every other key of the table, Escape too, goes no further.
4. The table, or Escape's own order (`0x452160`).
5. What the table leaves goes to the screen's own parts: Enter is CONFIRM on the
   question whether to end the game (`0x44e390`), the only panel with a key.

`b` and the keys that move the map are none of the table's: the map asks for them
itself (`0x567c00`, `0x41b9b0`), so the gate does not stop them.

A panel takes all that is on the screen out of it and leaves a still picture
of it, a quarter as bright (`0x708ec0`, `0x7092d0`; GAME OPTIONS and Race Picks
not darkened). When it closes that comes back, one level at a time (`0x44b3b0`,
`0x709030`). So behind a panel the map does not run and no button is found. A
note takes nothing away: the map behind it goes on.

In the table below "yes" is as on the map, "no" is nothing at all, and "unseen"
is done but shows only when the panel closes.

| Key | (a) end-game question | (b) quit question | (c) a note | (d) save panel | (d) load, options | (e) key list | (f) GAME MENU |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Ctrl+S, Ctrl+O | on top | on top | on top | on top | on top | on top | yes |
| Shift+F4 | yes | yes | yes | yes | yes | yes | yes |
| Escape | closes it | closes it | no | closes it | closes it | closes it | asks to end the game; the menu stays |
| Enter | CONFIRM | the map level, unseen | no | the text box's | level, unseen | level, unseen | yes |
| Shift+Enter | ends the turn | ends the turn | no | no | ends the turn | ends the turn | yes |
| Space | no | no | the note's button | typed | no | no | yes |
| `m` | the note, on top | the note, on top | the note's button | typed | the note, on top | the note, on top | yes |
| `?` | the list, on top | the list, on top | no | typed | the list, on top | closes it | yes |
| `g`, `G` | closes all | closes all | no | typed | closes all | closes all | yes |
| `h`, `H`, `s`, `S`, `f`, `F` | unseen | unseen | no | typed | unseen | unseen | yes |
| `c`, `C` | lost (below) | lost | no | typed | lost | lost | yes |
| `b` | no | no | yes | typed | no | no | yes |
| the held keys and arrows that move the map | no | no | yes | no | no | no | yes |
| F1 to F9, Tab, `.` `,` `-` typed, `` ` `` | no | no | no | no, or typed | no | no | yes |

* **(g) The front screens** know no key of the table. Escape presses the first
  CANCEL there is, so on the main menu it does nothing (QA, 2026-12-25); on the
  multiplayer screen BACK; at the game's end it leaves. Shift+F4 works.
* **(h) The battle phases** know Shift+F4 alone: no Escape either, so CEDE ALL's
  question has to be clicked. In a turn being played Escape sets the state's
  field `+4` to 4; what that does was not followed and it is not ported.
* **Unseen.** `h` and `s` pick the star and move the map, `f` moves it and lets the
  star go, if no department covers it. The fleet panel is not found and stays as
  it was (`0x44cfc0`).
* **Lost.** `c` sets `0x9d9268` and queues its opening on a planet screen that is
  not there. Nothing opens and `c` is dead, until a planet screen opens another way
  (`0x5714e0`) or the turn ends (`0x584a40`).
* **One panel on another.** The one on top is live; the one below is there again
  when it closes. Escape looks for the kinds in the order above and takes the first
  of the kind in the tree, the lowest one. When that one is covered it finds no
  button and does nothing: SAVE GAME over LOAD GAME, two of a kind, or anything over
  the alarm's box can be closed only by CANCEL. `g` waits for that and then goes on
  (`0x9eb98b`, `0x4516b0`). `?` opens no second list (`0x44f540`).
* **A panel over a note.** The gate looks only whether a note is up, so Escape does
  not close the panel and Space finds no button; CANCEL does, and the note is there
  again.
* **A note over the question** (`m`): Enter is still the question's CONFIRM.
* The development plans' LOAD and SAVE panels have a button named `DelSaveR`, the
  name of the question about deleting: Escape finds it and does nothing there.
* Race Picks opened from GAME MENU is no kind Escape knows: it closes a department
  behind it, or asks over it whether to end the game.
* The alarm's box waits for a note to close (`0x4d0440`).

Watched there by QA: Escape on the main menu, Ctrl+S and Ctrl+O behind the
question with F1, F2, `n`, `f` and `b` doing nothing seen, and `b` behind a note.
The rest is read. Ported as `Hud::under`, `Hud::close_panel` and
`Hud::key_behind_panel`. One difference on purpose: Ctrl+S or Ctrl+O held down opens
one panel, where the original's repeats would pile them up. Not traced: Enter on the
question about saving over a save (the port confirms), and which keys act behind the
questions of SHIP DESIGN and the task force screen (there only Ctrl+S and Ctrl+O).

### Turning the map, and what cuts it off (9.27)

The view has no perspective (`0x6eb780`, `0x6ebb70`, at the start of
`0x5688c0`). With (X, Y, H) a star's place from the middle of the view (H
its own height above the plane), r the turn (`+0x30`), t the tilt (`+0x2c`),
both 8192 to a circle, and Z the zoom:

* across = X cos r - Y sin r, along = X sin r + Y cos r;
* x = 400 + Z across, y = 300 + Z (along cos t - H sin t);
* depth = Z (along sin t + H cos t), which sets a star's size, a ship
  picture's and a lane's light.

Lanes, dust, nebulae (their own spin too) and the places of names and
pictures go through it; the pictures and names stay upright. A game opens at
0 and 0. `0x567c00` moves the map while a key is held:

* Page Up or `]` turns it clockwise, Insert or `[` back; Home or `;` tilts
  its foot towards the player, End or `'` away: 1000 of 8192 a second, all
  the way round. Enter sets both back to 0 (`0x5678c0`).
* The arrows scroll it along the screen's axes, 50 times the fourth root of
  the zoom parsecs a second, as far as the outermost stars (`0x5676f0`,
  `0x5677c0`, `0x5678e0`). Up and down swap for a map seen from behind.
* `=` and `-` change the zoom by twice itself a second, about the middle of
  the screen. The wheel does so for one frame, times `MouseWheelSensitivity`
  (4) and 2/3, so its step hangs on the frame rate. A notch out leaves 0.85
  of the picture's size for QA under Wine and 0.88 in a copy on Windows,
  about 35 and 44 frames a second; the port takes 40, which gives 0.87
  (it took 60 until 2026-12-27, 0.91).
* `h`, `s` and `f` go to a star at zoom 6 and leave the angles.

The map and the star's panel are inside `StarDspR` ((2, 22), 796 by 533),
which cuts them off at the menu bar and the tabs. The panel goes over the
empire's figures (`GalShlfR`, y 22 to 53). Ported in `camera.rs` and
`main_screen::MAP_BOX`; `--turn TURN,TILT` turns a screenshot's map. The port
used to show the whole galaxy for Home, and left the stars where they were
when it did.

### Which stars the map names (QA v14)

`0x565380` builds one `0x70`-byte entry a star for the map
(`tUIMapDisplay` `+0x8c`); the draw (`0x5688c0`) writes the entry's name
(`+0x2c`) under the star in its colour (`+0x44`) when the entry's flag
(`+0x28`) is set and the map's names are on (`+0xe8`). The flag is set
when the star's exploration level for the player (star slot 51, `-1`
unexplored) is 0 or more, or when an empire holding a planet there has
contact with the player (`0x5bdf80`, relation `+0xc` above 0), or always
under a debug flag (`0x97a11e`). The colour starts as white (`0x769680`
colour 6). With one holder it is that empire's colour (and its flag goes
in `+0x48`). With several, it is the owner's if only one planet there has
an owner, else the player's own if the player owns a planet there, else
grey `(15, 15, 15)` and the `ico_contestedsystem` picture. A holder is a
planet's owner or an empire with people on a planet nobody owns (planet
slot `0x25c`: outposts). With several holders, the player among them, the
name is in brackets; with no owned planet at all, only outposts, it is in
small letters (`0x6e9930`; `scene::star_words`). The true
holders count, not what the player has scanned. That is why the turn-1
map names the two neighbours' home stars: the player starts in contact
with them. Ported as `moo3_client::scene::star_label`; the port used to
name only stars whose holder the player had scanned. The port also drew
every empire's planned routes in its colour, which QA took for coloured
lanes; it now draws only the player's own. The map, its star pictures
and names are kept inside the 800 by 600 screen (the bars either side
of it in a wider window stay black).

**A name can go again.** Nothing remembers that a star was once named: a new
turn makes the map anew (`0x450220`, then `0x566fd0`) and asks the two
questions afresh. When contact is lost (`0x5bdb90`, then `0x5b1c20`), the
relation stays but its `+0xc` is 0, so `0x5bdf80` answers 0. A star the player
has explored keeps its name; one known only through its holder loses it until
contact returns. A click on it then gives only the small marker with its class,
"A1 V (White Dwarf)" (`0x56edc0`), and a double click does not open its system,
which needs the star explored, contact or not. Black holes and neutron stars
keep their names on the marker. The port does the same: in QA's PSILON game
Megrez, Khumba and Eider, never explored, lost their names on turn 102 with the
Ithalk and had them back on 115, while Skirnir, Ector and Hydrae, explored,
kept theirs.

The top bar (`0x450220`, refreshed by `0x4516b0`): `EmpBudgT` shows the
treasury (empire slot `0x44c`; green above 0, red below), and `EmpCEstT`
next to it shows `(+%balanceEst%)`, or `(%balanceEst%)` below 0, with
empire slot `0x468` (`0x678030`): income (`0x678050`) less costs
(`0x678120`), neither below 0. It is not quite the finance ledger's net. The
planets' gifts are left out, the taxes are worked out from the rate as it
stands, and the costs have budget item 8, what the intelligence office was
given, where the ledger has the spies' upkeep. Ported
(`main_screen::balance_estimate`).

Every figure of the bar goes through the short number writer ("The short
number writer" above) with one decimal: the treasury, the estimate, food
and minerals (both halves), industry, production points and research. The
treasury is slot `0x44c` (`0x67dd30`), the money the empire has now
(`+0x9c`), and not a balance of the ledger, whose beginning is `+0x148`.
So the two can differ: at turn 200 of the KLACKON game the treasury in the
save is 1,924,463 (`1.9M`), and with that turn's net on top it would be
about 1,958,000, which is the `2.0M` seen at turn 201 while the ledger's
end of cycle read 1,920,765. At exactly 0 the treasury is white
(`0x769680` colour 6). `BudgDspR` stacks the two texts 4 apart, and
`0x450220` makes the treasury's rect as wide as its words
(`ledger::follow_treasury`).

The treasury flashes while it is below 0 (`0x4506ab`). It was meant to only
in deep debt, below minus half of slot `0x448` (twice the gross product), but
the limit is negated as an unsigned number, so every debt is below it. The flash
is text flag `0x1000` (`0x72b960`, drawn by `0x72db40`): every 0.05 seconds
the opacity goes down by a tenth, from 1; below a quarter it is set to a quarter
and goes up again, to 1: 0.8 seconds a pulse. Ported (`main_screen::pulse`).

* `FoodPrdT` and `MinrPrdT` are `%s / %s`: summed over the empire's
  planets, the rounded fields `+0x20` and `+0x00` + `+0x10` of the record
  from planet slot `0x2d0` for food, and `+0x28` and `+0x08` + `+0x18` for
  minerals. The text is red when the first is below the second. Ported
  (`main_screen::production`, `needs`), as is `IndProdT`, which sums
  planet slot `0x2d4` (`0x699570`): each planet's industry cut to a
  whole number (`0x6f3b30`), where food and minerals are rounded
  (`0x6f3b50`). The Evon's 47.78 on turn 1 reads 47.

* `PPntPrdT` sums planet slot `0x30c` (`0x69b4e0`): slot `0x5b4`
  (`0x6a12a0`, build points bought in `OverDriveProd` tiers from the
  planet's industry) of slot `0x2f4` (`0x69a260`, the planned building
  money). Ported as `moo3_sim::spending::production_points`.
* `UnrstLvT` is the integer average over the empire's planets of planet
  slot `0x2c4` (`0x6a6cc0`, `+0x14c`, the worst region's unrest state) as
  a `UNRST` word ("Content", "Unrest Level 1" to 3, "Revolt",
  "Subjugated"), with its icon from the table at `0x8f8da0`:
  `ico_plnts_stable2`, `ico_plnts_unrest2` three times,
  `ico_plnts_revolt2`, `ico_plnts_stable2`. Ported.
* `EmpBudgT` is green (0, 251, 0 on cthis's screenshot), red in debt;
  `EmpCEstT` keeps the layout's black. Ported.

* `RschPrdT` is `RPCOUNTF` with `%rpCount%` (empire slot `0x33c(1)`) and
  `%estRPCount%` (slot `0x340`): the original's `12 (51)`. The estimate
  (`0x6774c0`) comes out high, a bug the port keeps
  (`moo3_sim::spending::research_estimate`, original-bugs.md) and a game of
  version 1.3 does not have.

### What the map draws over what, and pictures in a colour (7.14)

`0x5688c0` only queues what it draws (`0x756490`). The queue has 16 groups,
drawn in turn, and within a group what was queued first is drawn first
(`0x7562e0`, `0x75a5e0`). Everything on the map is in group 2 (`0x933aa0`) but
its words, which are in group 15. So from the bottom:

1. the lanes;
2. star by star, its picture, its banner's frame and the flag;
3. for each ship picture the arrow and the ship, then every ship a second time;
4. the dust, and the light of the nebulae's clouds (mode `0x84`);
5. the dashed route;
6. the stars' names.

**The clouds' light falls on ships, arrows and banners as it does on stars.**
It is added to what is there with no depth test (`0x755110` with depth mode 0,
`0x754590`; the depth of a ship is written and never asked for). A fleet in a
cloud is therefore pale and a banner lighter where the cloud is thicker; no
state of the task force is asked. Names keep their colour. In QA's picture the
Klackon frame is (74, 146, 181) at Tegmine and up to (165, 146, 255) at Achird.

**A picture given a colour gives only its brightness** (`0x747280`, chosen by
`0x759ed0` when the colour is not 0; else `0x7462a0` draws it as it is). On
the map that is the arrow, the flag, the grey frame and, with Borders on, the
stars. The loader (`0x745ed0`) adds 4 to each channel, multiplies a pixel less
solid than 249 by its alpha, and cuts to 5 bits. Then

* a solid pixel is the colour x its blue / 32;
* any other is the colour x ((red OR green OR blue) + 1) / 32, added to what is
  under it x (32 - alpha) / 32. The OR of the bits is the original's own.

The frame (110, 203, 250, alpha 179) in grey (15, 15, 15) comes to 9 OR 18 OR
22 = 31, so (15, 15, 15), and its edge (alpha 176) to 14. Both are what QA's
picture of Quinnipiac's banner shows. Ported as `system_screen::coloured`. The
port blends by alpha alone, so where the added colour is stronger than the
picture's alpha allows it makes the pixel more solid: the same colour on
black, a little less of what lies under it.

**The screens colour their pictures by the same drawer; nothing in them is a
multiply.** A hook keeps its colour at `+0x4c`. `tBitmapInfoDisplay` (the
layouts' `BINFODSP`, drawn by `0x7151c0`) and `tSmartStretchTile` (`SMSTTILE`,
`0x714850`, `0x714b90`) both hand it to `0x775df0`, and so by `0x7789e0` and
`0x778890` to `0x759ed0`, which picks `0x747280` for any colour but 0. White
is a colour too. A solid white picture so comes out at 30 of 31 (246 of 255),
one step under the colour of a name or a line. cthis's pictures of the
original show 30 on the matrix's legend and lines, the flags and the in-box's
frames, and 31 on the frames round the flags, which have no colour.

| Picture | Set by | Colour |
|---|---|---|
| Star system screen: a planet's ring `orbitring%02d` | `0x492190` | the holder's; see "The view" below |
| Star system screen: the flag at the viewer's own seat, `pflagNN_g` | `0x48de80` | the viewer's |
| Planet screen: the rings of the row of planets, `pic_planetpossess` (`PossCirR`) | `0x493c50` | each owner's |
| The picked star's panel: `CivIcon`, `pflagNN_g` | `0x56edc0` | the line's empire's |
| FOREIGN MATRIX: legend `FoMtrxL0` to `L5`, lines, flags | `0x43745c`, `0x4368f0` | the relation's, the empire's |
| DIPLOMACY: a box's frame, `RelBordG` | `0x4355a0` | the relation's |
| ORION SENATE's ballot: `CivIcon1`, `CivIcon2` | `0x43ae20` | the candidate's |
| Victory HISTORY: `EmprFlgG` | `0x460e90` | the empire's |
| Victory OVERVIEW: `OursBBox`, `ThrsBBox`, `pflagNN_cr` | `0x45e1bd` | the empire's |

An empire's colour is `0x6b3a80` of its `+0x1a` in all of them, the port's
`scene::empire_color`. The New Orions are empire 0, with a flag and a colour
like any other. No place asks whether the viewer has met the empire. The
spinning ring of the picked star (`0x56f470`) is the exception: it writes its
colours into the picture itself. The port's `system_screen::in_colour` colours
all of these, and `View::tints` a layout's pictures.

### Ship pictures and the fleet panel (plan 7.14, C)

`0x565150` loads one map picture for each empire: by its race's species
(`+0x174`, below 8) from the table at `0x90f1e0` (`HumNavIcon`,
`EthNavIcon`, `GeoNavIcon`, `CybNavIcon`, `IchNavIcon`, `HarNavIcon`,
`InsNavIcon`, `SauNavIcon`), `OriNavIcon` for species `0x13`,
`FleetIcon_Bogus` for none. `0x566fd0` and `0x570150` place them:

* Every task force the player's scan reached has a picture (`0x5667b0`);
  free ships and orbitals have none, though the star's panel counts them. Nor
  has a task force away on an Antaran expedition. The map asks each sector
  for its task forces (`0x676d00`, `0x6c3b30`) and tests no mark, but order 86
  marks the task force gone (`+0x50`), its ships go to the empire's own list
  ([`antarans.md`](antarans.md)), and a clean-up as the turn is worked out
  (`0x6c3060`) deletes it from the sector's. The port keeps those in
  `Fleets::task_forces`, so lists of them ask `active()`.
* At a star there is one for each empire, in the empires' order, its middle
  (25, -25), (28, 0), (25, 25), (0, -28) and (-25, 25) from the star. With
  more than five empires the fifth is `FleetIcon_Extended`, for the rest. The
  player's own with a route out are apart, at (-25, -25). The distances are
  times the depth shade over 31 (25/31 in the plane), and a quarter of the
  zoom below zoom 4.
* On a lane it is where the task force is, one for all an empire has at that
  very point.
* Its size is its own times the depth shade over 31, at most 0.6, and 0.4 more
  under the pointer or while its panel is open. It is drawn twice.
* `pic_harrowblue` in the owner's colour starts 7 left of and 7 above its
  bottom right corner (`0x97a090`, the setting `showTaskForceCivColorsOnMap`,
  which is on).

The pointer is on what is nearest within 16 pixels, star or ship picture.

**The map's list of ship pictures is kept, not worked out each time.**
`0x566fd0` empties it and asks every empire's sectors for their task forces.
It is called when the main screen is made (`0x450220`, from `0x4d0280`, as the
game's playing state opens: after each turn and a load) and on the `b` key
(`0x567c00`, `0x568136`); the third caller (`0x4cc659`) is the small map of the
PLANETS screen. Zooming, other screens and ACCEPT on SHIP TASK FORCE do not
call it. `0x570150`, also run after a route is given on the map (`0x44d83a`),
only groups what is listed already. So a task force put together this turn is
in the sector's list at once, and on every screen that reads that (a star's
panel that is up already keeps its count, "The selected star's panel"), but has no
picture on the map, no line in the fleet panel and no stop of the `f` key
until END TURN or `b`. As only the map gives a player's route (order 64,
`0x49dea0`, from `0x44d290`, and `0x49de40` for a picture dragged to a star),
**it cannot be sent to another star before that**. COLONY and OUTPOST on the
system screen, for a planet of its own star, go by the star's list and need no
map. Seen by QA in the original, but for `b`, which is read from the code.
Ported (`Hud::list_fleets`); original bug, see
[`original-bugs.md`](../original-bugs.md). In 1.3 the map lists it at once
(`Hud::list_new_fleets`).

A route shows only for task forces picked in the open fleet panel (the map's
`+0xdb`, end of `0x5688c0`): from the ship picture to each star in turn, or to
the star under the pointer the way a click would send them (`0x44cd60`,
`0x44d290`). It is a dashed white line a pixel wide between two grey ones
(`0x7783c0`: 8 drawn, 4 not, moving 10 pixels a second). Ported
(`fleet_spots`, `scene::Route`). Over the ship pictures and under the names, as
in the original ("What the map draws over what").

With it the original writes the turns, 20 pixels right of the star
(`TFrcsETA`, `TFRCSETA`, font 1 at size 12, where the stars' names have font
2): "ETA: 5 turn(s)", or "3 - 5" for the soonest and the latest of the picked
task forces (`0x49d370` for each). With Ctrl held (`0x6e4b60`) the way is the
one star, straight there off the lanes, and so is the order a click gives.
Over the star a task force is at the way holds that star alone and the turns are 0:
"ETA: 0 turn(s)", with Ctrl and without.
Ported (`orders::arrival`, `orders::Way`). Shift, which adds to the route
already planned, is the port's own.

**The panel does not outlast a turn.** `0x450220` makes the main screen and
its map anew after each turn and load and puts back only the map's view and
switches; nothing opens `MainUI_Fleets_Panel` again, whether its task forces
are still there or not. In the port `Hud::turn_done` closes it.

A click on a picture opens `MainUI_Fleets_Panel` (`0x44cfc0`). Traced in the
program for QA's turn-200 pictures; ported in `fleet_box.rs` and `main.rs`:

* **A picture dragged to a star.** The press opens the panel and is kept (`+0xc8`);
  let go over a star, every task force of the picture gets that one star as its way
  (`0x5686fe`, `0x49de40`): straight there off the lanes, as with Ctrl held, and with
  no look at whether an order holds it. The original does not look whose they are
  either; the port sends only the player's own (`Hud::drop_fleet`). QA tried
  it in the running original (KLACKON turn 200, 2026-12-27): the map was normal all
  the way from Drakka to Tegmine, went black as the button was let go, and no send
  was seen. The code does not say why. `0x49de40` only queues order 64 for each task
  force, first with no star (`0x49dfd0`), then with the star (`0x49dea0`), the same
  two a click on the star gives (`0x44d290`), and neither it nor the lines round it
  (`0x568743`) touch the view. The click's steps after that (`0x49be50`, the aim
  `+0xdb` cleared, `0x570150`) are not done for a drop. The port sends the fleet and
  keeps its map.
* **Place.** The layout's own, (15, 15) on the map's rect, whichever picture
  was clicked: (17, 37) of the screen. It can then be dragged:
  "Panels that can be dragged", below.
* **Lines** (`0x44b5f0`, `MainUI_Fleet_Template`). The mission's icon, the
  name, and under it "Dest: Drakka" at the left and "ETA: 0" at the right, all
  at size 12. The player's own give the end of the route, or the star they are
  at; another's the star it is at or comes to next. An unexplored star is
  "Unexplored" (`PLYUNSTR`). A name of the player's is green (0, 15, 0 of 31)
  with an order from the computer (order 73, `+0x20`) or in retreat (`+0x2c`),
  red when it is to be disbanded (`+9`), else black.
* **Picking** (`tToggleRectListHook`, `0x7006c0`; `0x44b500`). All the player's
  lines are picked when it opens; another empire's cannot be. A click picks a
  line alone, or takes the pick off when it was the only one. Ctrl+click
  (key `0x11`, `0x6e4b80`) adds or drops a line.
* **Details** (`0x44c0a0`, `GALTFDET`). Only with exactly one line picked: the
  size, the order (`FLORD`, "None", or "Status: In Retreat"), then the core,
  escort and picket ships, the designs by the alphabet, each on its own line
  with " x 2" when there are more, then the ground forces aboard.
* **Buttons.** DISBAND works when all picked have the same mark, and turns each
  one's round (`0x44bd70`); with the mark on it reads CANCEL TASK FORCE
  DISBAND. CLEAR AI ORDERS works when every one picked has an order, takes
  order and route away and is then grey (`0x44bf10`). An order to settle a
  planet is one of these (kind 1), so `ClearDuty` drops it too.
* **Scroll bars.** The list's shows always (thumb flags 2), the details' only
  when they do not fit (`0x40`). Both boxes give their list and thumb the same
  names, so the port asks each box for its own.
* **Sending** (`0x44d290`). If any picked task force has an order, is in
  retreat or is to be disbanded, the map shows no way and no turns, **and a
  click on a star does nothing**. Otherwise a click sends them all, along
  "A person's way" in [`ai.md`](ai.md), and on their own star drops their
  route. The map is then after no star until a line is picked again (`+0xdb`).
  **Either way the panel then goes**: after each click the map also calls `0x44cfc0`
  with the ship picture under the pointer (`+0xf0`, `+0xc4`), and none, as on a star,
  takes the panel away.

Not the same in the port: with no line picked the original leaves CLEAR AI
ORDERS and the details as they were, where the port greys and empties them; its
list scrolls by lines, not pixels.

Star pictures and names (9.71, `0x5688c0`): a star's picture is drawn at a
share of its size set by its depth, `trunc(0.05 x (depth + 300) + 10)`
kept between 8 and 31, over 31 (`0x568840`). The depth is its height above
the plane in pixels at the map's zoom, so a star in the plane is at 25/31
and one 19 parsecs up at the opening zoom is at 30/31. Below 2 pixels a
parsec the share is also multiplied by half the zoom. Sizes fitted to 14
stars on the capture of the first turn agree to a pixel or two. The name is
12 high, centred, its foot `picture height x (share - 0.4) / 2 + 15` below
the star. The foot is the row the letters stand on: a tail ("Tegmine", "Hapi")
hangs under it. A part of a pixel goes left and down (measured). (QA v15's 0.55 came from the flares' bright part and is gone.)
The star under the pointer (the map's `+0xc0`) is drawn 0.4 of its own size
larger at every zoom, with a name 10 high whose foot is 15 below the larger
picture's; its halo grows with it, and there is no other glow. `0x567c00` finds
it each frame: the nearest within 16 pixels, explored or not and whoever holds
it, unless a ship picture is nearer (`+0xc4`, which grows by the same 0.4). No
button is asked. With the pointer on something over the map the last star stays
lit. The name of the star picked is written too, under its panel. Ported
(`Hud::point_map`, `map_stars`). The Planets LOCATION map keeps its measured size
(`PLANETS_MAP_STAR`).

## Foreign office: diplomacy

The foreign office's tabs are `SMRTAPTR` buttons: DIPLOMACY
(`FO_Diplomacy_panel`, an empty rect the game fills), ORION SENATE
(`FO_Orion_Senate_panel`) and FOREIGN MATRIX (`FO_Foreign_Matrix_panel`).
The diplomacy tab shows `FO_Diplomacy_MsgInbox_panel`: MESSAGES IN-BOX
with the picked empire's name and flag in its header, a box per empire
(`DipEmprR` in `DipEmpsR`: picture, message count `MsgsCntR`, status
icon), and Initiate New Diplomatic Exchange (`InitXchR`, which opens
`FO_Diplomacy_NewMsg_panel`) and View Incoming Messages (`ViewIncR`).

The port draws both in `FODstRct` in place of the matrix (`ForMaRct`), all in
`crates/moo3-client/src/diplomacy_screen.rs` (plan 9.18), traced from the
in-box (`0x4355a0`), a new exchange (`0x432480`) and the incoming messages
(`0x434370`), and measured on cthis's screenshots of the original.

**In-box.** Both buttons are greyed until an empire is picked, and View
Incoming Messages while it has sent nothing. The picked box is lit
(`c4white_semi`). `PndGlowG` (`pic_dipbox_glow`) shows until all of the
empire's messages have been looked at, not on the picked box. `StatIcnG` is
`ico_dip_replied` once every message that wants an answer has one, else
`ico_dip_initiated` when an exchange was sent this turn. A double click opens
the messages while one is unanswered, else a new exchange. A pronouncement is
never marked answered, so it always counts as waiting. A gift takes answers as a
proposal does ([`diplomacy.md`](diplomacy.md), "A gift received").

The boxes are drawn for empires 0 to 31 in id order (`0x4355a0`), whoever is
picked or has written; each frame's colour is that empire's own relation with
the player (`0x42f1d0`), so a declaration of war colours the box of the
empire it was made on.

*Who is picked* (`0x8f5508`) is forgotten (set to 0xff) each time the tab is
built (`0x435b10`): when the foreign office opens, when DIPLOMACY is chosen
again and every turn. Coming back from an exchange keeps it (`0x42fb30`).

*How long mail stays*: a box counts the player's read list with that empire,
all of it (`0x43bf00`): their messages, and the player's own that came back
answered. The list is emptied right after the next orders (`0x5b5000`),
looked at or not and answered or not. Only a message answered Stall comes
back the next turn, being read again. So a message on another box the turn
after is a new one or a stalled one. The port's list lives as long; until
8.4 it left the player's own answered proposals out of the in-box.

**The panel** (`NewDMsgR`):

* `MsgTrRct` holds a tree of the kinds (`MsgTypeHeader`, `MsgTypeText`
  templates) or, for a message, the list of answers (`MsgResponse`). What is
  listed is `moo3_sim::offers`; the table is in
  `docs/plans/9.18-diplomacy-exchange.md`.
* Rows as measured: a header 17 high, its words 8 in from the list with the
  arrow (`but_turndownarrow2`, black `but_turndownarrow` for goods) before
  them; the rows under it 14 in, the kinds 18 apart and the goods 16; a pixel
  under each branch. A goods name too long for its row wraps under it. Whether
  the original then moves the next row down is not seen; the port does not.
* A list with nothing to scroll shows no thumb and greyed arrows.
* `MsgEmphR` is a drop-down of `PREMP` (new) or `RPEMP` (answers). Its rows
  hang under it, over the bottom bar, as every drop-down's do.
* The two flags beside it (`PlrFlag0`, `PlrFlag1`) are both the other
  empire's. In the trade pane `PlyFlag1` is the player's and `PlyFlag3`
  theirs.
* `MsgStffR` is the ambassador (`pic_dip_<race>00`), or the trade pane
  (`TrdeItmR`) over it for Gift, Demand, Exchange Items and a counter-offer.
* The kinds' names are the strings `DP...` that `ForeignRelations`' second
  column names (its own headings say `Exhange Items`).
* A race's name comes from `0x6cae40` (species, race), which reads the race
  table that `0x6c9c00` loads. That sets the name at `0x6ca3ff`: for species
  0 to 7 an item of the string list `RACE0` to `RACE7`, for the others the
  string `RACE_`, the species in two digits and the race in one. The New
  Orions are species 19 race 0: `RACE_190`, "Antaran". The in-box's header
  (`0x435000`) and the exchange's strip (`0x4319d0`, `FODAMRCE`) read it, and
  so do HISTORY (`0x4603d0`), SURVEY's dominant people (`0x48ea50`) and the
  regions' people (`0x5815e0`).

**Rules of use.** One new exchange an empire a turn. What has been sent, new
or answer, opens again locked. Picking another kind clears the items chosen;
three a side. ADD SELECTED turns to REMOVE SELECTED on a chosen item, which
goes back to the end of its category. Adding or removing on one side makes that
side's list afresh, which greys both sides' buttons (`0x430850`); the other's pick stays,
and its button is lit again by the next click on an item there (`0x430010`; QA saw it). Exchange Items (`ViewItmR`) shows what a
message trades and drops the answer picked. After an answer the next
unanswered message shows, else the in-box.

**The ambassador's words** (`MsgTranR`) are in [diplomacy.md](diplomacy.md),
"The ambassador's words".

### The foreign matrix

`0x437380` fills the FOREIGN MATRIX tab, `0x4368f0` its cells; port
`foreign_matrix.rs`.

* **The middle.** Select Empire (`MatrxCnB`) lists the player and the
  empires it is in contact with, by id. Picking one (`0x436f00`) puts it in
  the middle, and the cells then show whom *it* has met, known to the player
  or not. The pick (`0x8f5a88`) outlives a change of tab; opening the
  office sets it back to the player (`0x43bb50`).
* **The cells.** Sixteen, by id. SHOW NEXT and SHOW PREVIOUS turn to the
  empires from the seventeenth and back. A flag of 26 by 26 on black
  (`FlagRect`, made at run time) goes at 76,0 of a cell and 88,4 of the
  middle. The names stand 4 higher than the layout has them.
* **Show Empires That** (`0x436d00`, `0x42f350`) lists names under it by the
  *player's* relations, whoever is in the middle. It goes by the agreements
  held (`0x5b2a90`) and not by the stance: alliance (22, 23), pact (21), trade
  (25 to 30), any contact, and a declaration of war (14, relation `+0x1c`).
  So a war that began with an attack, which nobody declared, has a red line
  but is not listed. "I have enforced peace
  with" looks for an agreement of a kind that does not exist, so it is always
  empty in the original; the port lists them.
* **`FO_DiplomaticInfo`** (`0x435d90`) opens from a cell, at the cell's right
  edge less a pixel and no lower than the black panel's foot. The cell is held
  down, its name white, and both drop-downs are greyed. Pressing the cell
  again or CLOSE closes it. Its rows are At War (`MTXRL`), only for a declared
  war as in the list above, with the middle empire's rules of engagement (`BRDRP`), Trade Agreement with each (`MTXTA`), and
  Non-Aggression Pact with the treaty (`MTXTR`): an alliance stands under that
  heading too. With none, Diplomatic Channels. A row is 19 high and its
  lines, with 5 between rows.
* **Its meters.** Casus Belli gives the middle empire's, then the other's; the
  arrow's middle is at (value + 200) / 400 of the bar. Then the relation.

Checked against a capture of the tab (`foreign_matrix_help.jpg`); there is no
capture of the box, which is from the code and the layout alone. The port
goes back to the first sixteen when another empire is picked; the original
stays on the second page, which can be blank.

## Foreign office: Orion Senate

`FO_Orion_Senate_panel` (`OriSnRct`, 743x423) has LAWS (`LawsLstR`, a
list of `LawTempR` rows) on the left, BILLS (`BllsLstR`) on the right,
and between them two detail panels: a law's (`LawDtlsR`: turns left,
proposer, approvals, the player's vote, an "Ignore this law?" radio pair)
and a bill's (`BillDtlR`). The bill panel has its name (`BillNmeR`), CAST
YOUR VOTE (`CastVteR`, radio buttons `RBtnR001` Postpone Vote, `RBtnR002`
Abstain, `RBtnR003` Nay, `RBtnR004` Yea, and a status text `VteStusR`),
its text and clauses, a vote list (`BlVteRct`: empire, votes, vote
status), CLOSE (`BillClsR`) and SECOND THIS BILL (`CstVoteR`). PROPOSE
NEW BILL (`NwBilRct`) opens another panel.

The port draws it in `senate_screen.rs`, as traced below (QA row 8.5).

**It opens by itself.** When the galaxy map comes up, after each turn and on
a load (`0x450220`), and an election runs in which the player sits as a
member (seat exactly 1) and has cast no ballot, the game sets the foreign
office's remembered tab to the senate and presses its button (`0x4516b0`).
The SitRep does not open that turn, whatever its setting. If it would have
(it has reports its filters let through and the option `checkSitrepEveryTurn` is on), its button blinks: it
changes between its normal and its lit frame once a second, the normal one
first (`0x734c60`), until it is pressed (`0x44dd80`) or the next turn comes.

**A load is no different from a turn.** The same `0x450220` runs, so a loaded
game shows its SitRep first over the map, after the Master's notes, by the
same rule. The port rebuilds the SitRep of its own saves from their last turn
(`SaveGame::replay_to_last`); an original save holds its own (`SITREPSV`).
A network game gone on with does so too, for each player their own news (since
2026-12-30; it opened with none).

**The lists** (`0x43b610`). A law's row is `LawTempR` (`0x43b370`), a
bill's `FO_SenateBill`'s `BillTmpR` (`0x437a30`): 151x24, 12 point, the
name 26 in from the left. A name that wraps makes its row taller (see "Text
heights" below); the icon
(20x20) sits halfway down. There is no header row. After the laws come the
punishments in force (`0x5c1430`: each empire, each of the seven bits), by
the title of the proposal that began each; they take no click. The picked
bill's row shows its white bar (`c4white_semi`, opacity 0 on the others).

| Row | State | Name's colour (5 bits a channel) |
|---|---|---|
| Law | in force | black |
| Law | ignored by the player's empire | red (31, 0, 0) |
| Punishment | | blue (0, 0, 31) |
| Bill | waiting for a second | green (0, 15, 0) |
| Bill | seconded by the player this turn, or being voted on | yellow (15, 15, 0) |
| Bill | last turn of voting (stage 4) | red (15, 0, 0) |
| Any | an election is under way | grey (15, 15, 15), and bills take no click |

A bill's icon (`0x4377c0`), the later rules over the earlier:
`Icon_SenateProposed` at stage 0, or at stage 1 for the player's own;
`Icon_SenateNew` at stage 1; `Icon_SenateSecond` when the player seconded
it; `Icon_SenateAbstain`, `Icon_SenateNea` or `Icon_SenateYea` by the
player's vote; `Icon_SenateClosing` at stage 4. A law has
`Icon_SenateYea`, or `Icon_SenateIgnore` when ignored.

**The bill panel** (`0x438f20`, from the row's click `0x43a4c0`). The
layout has it at x 355 of `LawPnlsR`; the tab parks it at that rect's
right edge. A click slides it in to the parent's width less
its own, 371 - 333 = 38, over the chamber. It is under the BILLS box, which
hides its right strut. CLOSE slides it out again and drops the pick.

* Title: the proposal's or law's `Title` string.
* Stages 0 and 1: the blue box says `FOBLPRP1` ("The %empire% proposed this
  bill and are awaiting ..."), or `FOBLPRP2` with no proposer, and the vote
  buttons are hidden. The button is SECOND THIS BILL (`FOVTE2ND`), greyed
  for the proposer and once pressed.
* Stage 2 and on: the four vote buttons show, on Postpone Vote until the
  player has voted. The button is CAST VOTE (`FOVTECST`), greyed on
  Postpone Vote. A choice sends nothing by itself. A vote once cast locks
  the buttons.
* The two text boxes: the row's `Closing` and `Proposal` strings, with the
  target's name for `%empire%` ("UNKNOWN" without one).
* The table: `FO_BillStatus_Template` rows, 21 high, one for each seat
  above 0 in slot order, with its votes and the `VTSTS` word for its vote
  ("Not specified" until it votes).

The button (`0x438cf0`) sends order `0x26` (second) or `0x27` (vote) and
then presses CLOSE. The orders act on the senate the screen reads at once,
so the row's icon and the vote show straight away; the port shows the
senate with the turn's queued orders carried out (`shown_senate`). The
stage moves on only with the turn.

**Why a click did nothing before:** the port drew the panel where the
layout parks it, so it was behind the BILLS box and its buttons could not be
reached. The members' votes said 0 because the save import left them out;
it now reads them, the punishments and the president.

**The law panel** (`0x438220`, from the same row click). `LawDtlsR` is
parked at x -317 of `LawPnlsR` and slides to 0. Only one of the two panels
is open: a click on a row presses the other's CLOSE first. A punishment's
row opens nothing. Its rows stack in `LawDtLst` and scroll in `LawDtRct`:

| Row | Words |
|---|---|
| `LawTitlR` | the law's `Title` string |
| `TurnsLbl` | `FOTRNLFT` "Effective for %turns% more turns", or `FOLAWPRM` "This law doesn't expire" at 0 |
| `LwSumPnl` | the row's `Summary` string, as tall as its words (15 at least) |
| `PrpByDat` | the proposer's name, or `FOCTZGAL` "Citizens of the Galaxy" |
| `PrpGCDat`, `AppGCDat` | the years it was put forward and came into force |
| `AppByDat` | `FOABYDAT` "%yays% to %nays% votes" |
| `YurVtDat` | `FOVTENON`, `FOVTEABS`, `FOVTENAY` or `FOVTEYAY` |
| `OthVoteR` | a line for each other empire that voted (`FOOTHVTF`, `FOOTHABS`) |
| `LawDescR` | the row's `Law Description` string. The game has none of the 25 (`LQ01LAW` on), and a text set to a key with no string stays as it was (`0x72b6c0`), so the line is empty (`original-bugs.md`, 127). The key between two `#` (`0x72bba0`) is only for a text's own key as its screen is made. In version 1.3 it says what the law does, in our words |

"Ignore this law?" (`IgnrLawR`: Yes, No) sends order `0x28` at once
(`0x4380c0`), and the row turns red with its own icon.

**Text heights** (`0x72d240`, `0x72bb00`). A line is as high as its font's
points, and a text of more than one line asks for one line more. That line is
the gap between a law's summary and "Proposed By", the blank end under the
last voter, and the space between wrapped names in the lists
(`screen::asked_height`). A text is cut at each `/p` after one more is put at
its end (`0x72c000`), so the blank lines a description ends in count too. The
Master's notes box (`0x4ee2f0`) and Technology's Information (`0x458680`: 104
for the picture and heading, then the description) are sized by it as well:
System Stock Exchange's 23 lines of 12 make a list of 392. A line keeps the
blanks it starts with, so the figures under a technology's description stand
two blanks in.

**Scroll bars** (`0x706c10`, `0x706950`). An arrow moves the thumb 5 pixels,
a notch of the wheel 20 ("Lists that scroll by pixels"); the list goes the same part of its way, to its last
pixel. A bar whose `SCRLTHMB` flags have `0x40` (`LawDtRct`, `BlTxtRct`,
`BlClsRct`, `BlDtlRct`) goes when everything fits; the others (`LawsLstR`,
`BllsLstR`, `BlVteRct`, `BlLstRct`) grey their arrows. A press on the
track moves the list by its box's height, and a held thumb goes with the
pointer ("Dragging a thumb", under "Game menu").

**The slides.** A law's and a bill's panel move at a rate of 15.0 a second
(`0x70af40`), which is the whole way in 1/15 of a second, whatever UI
ANIMATION SPEED says. PROPOSE NEW BILL grows up from the tab's foot
(`0x728c60`, `0x729190`) at the rate UI ANIMATION SPEED sets, or 7.0 when it
sets none. With a panel open, a press on another row of the same list fills it
where it is; a press for another panel shuts the open one first and counts when
it is gone (`0x43a4c0`, `0x437eb0`, `0x43a6a0`). PROPOSE NEW BILL takes no
press on its way.

**PROPOSE NEW BILL** (`FO_ProposeNewBill_P2`, `senate_screen/propose.rs`). Its
ground is not in its own layout: it is the tile of the tab's `NwBilRct`
(`b5iii_wb_1pb`), which holds the heading button and grows with it from 20 to
334 high; the panel's own parts come when it is up.

* The list (`0x43a8f0`) is the `OrionProposals` rows in the sheet's order by
  their `Proposal Name` string. Senate Membership (Full) is on it only while a
  living empire has no seat, and a bill that ends a punishment only while an
  empire bears it: nine rows as a rule. It opens on the first, or on the bill
  proposed this turn. Black words, a `c4white_semi` bar on the pick, 20 a row.
* A pick (`0x43a1e0`) sets the details to the row's `Summary` string and
  REGARDING EMPIRE, a drop-down, to its first empire. The lines are
  `FODSELCT`, "%race% Empire - %empireName%". Who is on it goes by the bill:
  the empires without a seat for membership, those that bear the punishment
  for a bill that ends it, those with a seat for expulsion and reduction, else
  every living empire; never the player's own.
* PROPOSE THIS BILL (`0x43a710`) sends the bill and shuts the panel. One a
  turn (`0x9581d0`, cleared at `0x43bf00`): until the next, the button and the
  drop-down are greyed.

**The ballot** (`FO_Orion_Senate_Election`, laid over the chamber in
`OSenateR` while an election runs, `0x43ae20`). Each candidate has a
portrait (102x102 at 18, 44 and 206, 44), the empire's `pflagNN_g` in its
colour (at 4, 154 and 290, 154) and `FOECANDT` "%name% /p%empire% empire"
with its ruler's name. The candidates' buttons are check boxes
(`but_radio_vote`); ABSTAIN (`RBtnR003`, 112x30) has a picture of its own,
the pill `but_radio02_2pb`, stretched over its rect with the word on it.
With no vote given the game chooses ABSTAIN (`0x43ae20` passes button 2), so
the pill shows its pressed frame and the word moves 2 right and down
(`0x43acc0`). A candidate's button sends the ballot (order `0x29`) at once and
locks all three, greyed (`0x43acc0`, `0x701260`); ABSTAIN sends nothing.
PROPOSE NEW BILL is greyed meanwhile, and laws and bills take no click.

A ruler's small portrait (`0x6caf50`) is
`pic_leader_<species>_<race>_<n>_sm`, `n` drawn at each showing from
`rng_range(0, k)`, whose high end is never rolled. The `k`s give just the
pictures the game has: 3 as a rule, 2 for races 0/0 and 4/0, 1 for the
others with one picture. The port shows the same one all turn.

Left out: the tooltips. How the parts of PROPOSE NEW BILL go as it shuts (the
port moves them down with its top edge) was not traced. The blue CAST YOUR
VOTE tab is drawn inside its rect, not measured on the original's screen.

## Game menu

GAME MENU (`GmeMenuR`, a callback) has its list inside it: `GMenuDsp`
holds `GameMnuR`, six items of 18 a line (New Game..., Race Picks...,
Options..., Load Game..., Save Game..., Quit Game...). The list has no
picture of its own. Leaving asks first: `MainUI_ExitGame_Panel` ("Do you
want to exit the game?", `EXITPROG`) or `MainUI_QuitCurrentGame_Panel`
("Do you want to end the current game?", `QUITCURG`), each a 400x200
`pic_errorwindow` with CANCEL (`CncelBtR`) and CONFIRM (`CnfrmBtR`).

The port draws the list over everything on a dark backing. A button going
down off the list closes it (`0x44e820`), and what is under the press works as
well: TURN, a tab, a filter of the SitRep. GAME MENU itself is off while the
list is down (`0x44e8d0`). Quit Game asks with the exit panel. Escape with
nothing open asks the other question, whether to end the current game
(`0x452160` calls `0x44e400`, as New Game does), and a second Escape
cancels; Enter is its CONFIRM (`0x44e390`). The
panel's text is 16 point in a 211x59 rect and wraps to three lines in the
port's wider font. Wrapped text too tall for its rect is now drawn
smaller, down to 70% of its size, before any of it is cut.

**Where the lines are.** In `PlayingGame.dat`, `GmeMenuR` is at 2, 1 and
`GMenuDsp` at 0, 17 in it, so the list starts at 2, 18. Each line is 116 by 18,
in this file order, and no two overlap:

| Rect | Rows (800x600) | Value of its `CALBKI32` |
|---|---|---|
| `NewGameR` | 18 to 35 | 0 |
| `RacePikR` | 36 to 53 | 5 |
| `GenOptsR` | 54 to 71 | 4 |
| `LodGameR` | 72 to 89 | 1 |
| `SavGameR` | 90 to 107 | 2 |
| `QutGameR` | 108 to 125 | 3 |
| `ClsMenuR` (closes the list) | 126 to 134 | none |

**How the original picks one.** The menu's handler `0x44e630` is given the
button's value and switches on it. A rect is under the pointer (`0x6effa0`)
from its left and top edge up to, not including, its right and bottom edge,
its corners cut to whole pixels and clipped to what it is inside. The first
rect found takes the pointer (`0x9eb984`), so only one can have it; the order
they are asked in is not traced. A button acts as the mouse is let go over it
(`0x7336d0`), not as it is pressed; so does the port ("How a button looks while
held", below).

**Dragging a thumb** (`0x7061a0`). The thumb goes to where it was when it was
taken plus how far the pointer has moved since, kept inside its track, so the
grabbed point stays under the pointer. Being off the bar's side does not
matter; it lets go with the button. A press on the track moves the list by
its box's height (`0x706b60`, `0x7067d0`, `0x704350`) and repeats while held.

In the port (`thumb.rs`) a press that lands on a thumb is remembered, and
handled again at the same point each time the pointer moves; the bar
(`screen::bar_step`, the Senate's `Bar::press`) then answers with where the
thumb is now. It does not repeat a held press on the track.

**"Save Game... hits Quit Game"** (reported 2026-12-24) was a false alarm.
Clicks on the top, middle and last row of all six lines, at 800x600 and at
1280x800, each opened their own line; the report had clicked row 110, which is
Quit Game's.

## Combat results

`combatResults` (`CombatSchedulerScreen.dat`) holds one battle's entry,
`resEntry` (745x90 at 21, 292): the system (`SysNameR`, its name in the
text at 0, 5 and a planet picture in `PlntBmpR`), the allied side
(`FriendsR`: "Allied Strength:" and its number at 169, 7, a list
`AllysRct` under a header of icon, name and count), the enemy side
(`HostileR`: "Enemy Strength:" and its number at 173, 7, a list
`HostlRct`), and the result (`ResultR`/`BitmapsR`: `pic_victorycircle`,
`pic_defeatcircle` or `pic_drawcircle` with a word over it).

It is the combat scheduler's row for a finished battle (`0x482a80`), not a
screen of its own. The numbers are ships, left and brought ("0 / 11"; one that
got away is not left), for
the whole side in the heading and for each empire in the lists. The player's
own line is in the header (`AllysBkg`, the name at 21, 1 and the count at
156, 1), the allies and enemies below it from the templates `resAllyEnt` and
`resEnemyEnt`. The badge's words are `SCHVICTR`, `SCHDFEAT`, `SCHDRAW`, or
`SCHNONE` "NO COMBAT" on the draw badge when the battle was never fought
(`+0x1b5`). The picture is the star's, as in the open row. The port draws the
same (`scheduler::result_content`, plan 8.1). Its own list of the results
after the scheduler, which the original does not have, is gone.

## Planet information

`Planet_information` fills the map area. It hangs in the map display
(`0x491d30`), whose corner is (2, 22), and its first rect lies 2 further right, so
the ECONOMICS panel's edge is at 4 (measured on pictures of the original,
panels open and shut; the port had it all 2 pixels too far left). It has Back... (`PltBackR`),
previous and next planet (`PrvPlntR`, `NxtPlntR`), the planet's picture,
a statistics box (`PlntStat`: title, then Controlled by, Planet Size,
Mineral Rating, Biodiversity, Average Fertility, Population, Gravity,
Shipyard Capacity, Specials and RENAME), production (`PlntProd`: food,
minerals and industry produced and needed, production points, test
tubes, research points, DEA employment and productivity, unrest state),
and folding panels for economics, environment, classifications, military
and demographic information, with PLANETARY INFRASTRUCTURE opening
`Planetary_structures_panel`. BACK, the arrows and a black strip over their
place (`BtnMaskR`, 159 by 20 at (16, 16), `c4black_1pb` half see-through) go
as follows (2026-12-25):

- `0x572b30` takes the strip away only where there is no BACK, on the screen
  opened from the star system screen (`0x573fa6`). Nothing else hides it, and
  nothing asks whether a panel or a build list is open.
- What lies over what is depth in the tree: each level is drawn 5 nearer
  (`0x6efba0`, `0x933aa8`), rects of one level in the layout's order. The live
  buttons are a level deeper than the strip and lie over it.
- Opening any panel (`0x57801b` ECONOMICS, `0x583fff` the folding ones,
  `0x583499` PLANETARY INFRASTRUCTURE) calls `0x571f00`, which puts a still
  picture (`tSnapshotUINodeRect`, `0x709360`) in the place of everything in
  `PlntView`; `0x571f90` puts it back. BACK, the arrows and RENAME take no
  click meanwhile, and the strip, now level with their picture and after it,
  darkens them by half.
- ECONOMICS is deeper still, and its heading (374 by 24, at (0, 15)) covers the
  whole strip, with a build list open beside it or not. The other panels lie
  lower or further right and leave BACK and the arrows showing.

So both of QA's sightings hold: BACK shows beside a side panel and not under
ECONOMICS. The still picture and the darkening are read from the code, not
seen in the original's pictures. A food figure short of the need
is yellow (`0x572b30`). The rating words are string lists in
`wsEnumsPlanetary.txt`: `MINER` (six words for ratings 0 to 4, so how
they line up is a guess), `BIODV`, `PlGrv`, `UNRST`, `PLFRT`.

The port's screen is `moo3_client::planet_screen` (plan 9.24); what it shows
and why is under "The planet screen as a whole (9.24)" below.

What fills each field (planets screen, part B, 2026-12-21; `0x572b30`
for the statistics and production, `0x576ac0` for the revenue; the
planet's vtable is `0x92a774`):

- Average Fertility: the `PLFRT` word of the planet's regions' fertility
  levels for the viewer's race, averaged, as SURVEY shows it (body slot
  `0x68` through the race pair of slot `0x2a8`). Shipyard Capacity: the
  `TAHULL%02d` word of the largest hull less one (slot `0x334`, the
  planet's `Hull_Bld` modifiers plus 4; the port takes the empire's
  largest hull). Specials: the planet's and its regions' first two
  specials (slots `0x1c8`, `0x1cc`). Gravity is coloured by how well
  the viewer's race works there, as on the planets list.
- Production Points: what the planet's planned building money buys from
  its industry (slot `0x30c`, `0x69b4e0`); the top bar's figure is these
  summed. Test Tubes: the ledger's research (slot `0x2d8`). Research
  Points: what the research share buys as things stand (slot `0x330`,
  `0x69b510`), not last turn's. Food and minerals are
  rounded, industry and test tubes cut down (slots `0x2d4`, `0x2d8`), here
  and in the Planets list (`0x4c9f3e`, `0x4c9f6b`).
- DEA Employment: `employed / jobs`, each rounded (slots `0x218`, planet
  `+0x170`, and `0x21c`, `0x698770`). DEA Productivity from Population
  (`0x573c4c`): the colony factor (slot `0x220`, `0x698ba0`), or while jobs
  stand empty the employed over the jobs; `x 100 + 0.5`, then `%.0f`, so
  147.2% reads 148% (`original-bugs.md`, row 150).
- REVENUE: GDP Local is the gross product (slot `0x94`, `+0x34`), Tax
  Income the tax the planet would collect as things stand (slot `0x2dc`,
  `0x69d930`), not what came last turn, Trade the
  spaceports' earnings (slot `0x98`, `+0x38`), Grants the grants that
  reached it (slot `0x8c`, `+0x3c`). INCOME is tax plus grants: the
  original leaves trade out. EXPENSES are this turn's planned building
  at the planet's shares (slot `0x304`), its upkeep (slot `0x2ec`), the
  clean-up of the pollution that building brings (slot `0x1fc` of the
  level slot `0x2f8` gives) and its gift (slot `0x2e0`). STARTING BANK
  is the bank now (slot `0x47c`), ENDING BANK that plus income less
  expenses. The larger panel (`Planet_economics_2`) shows the same
  figures one by one.
- Tax Rates: the arrows (`AdjTaxUp`, `AdjTaxDw`, `PVAdjTax` steps of 1
  and -1 at `0x577010`) move the rate a percent, between 0 and 45%
  (`0x910370`), from the whole percent it shows: 18.9% goes to 20%. The
  original only changes the figure in the box, and
  orders the rate (order 4) as the screen closes or goes to another planet
  (`0x578ba0`, from `0x571760` and `0x572210`); the order counts at once. The
  port gives order 4 (`SetPlanetTax`) at each click and keeps Tax Income,
  INCOME and ENDING BANK at the rate from before until then
  (`PlanetScreen::keep_rate`).
- Planet Econ AI (`BuildAIR`, a check box, `PLTBLDAI`) shows the
  planet's viceroy and a click switches it (order 72, `SetViceroy`).

PLANETARY INFRASTRUCTURE (`PStrBtnR`, an `SMRTAPTR` to
`Planetary_structures_panel`) lays that panel in `PStrcDst`. It has
REGIONS AND STRUCTURES (`PlntBldg`, a `StrucTmp` template per region:
terrain, fertility, its areas with their effects, its buildings), a
drop-down of the area to add (`DEA2AddR`), ADD TO REGION (`AddToReg`),
the selected item's name, count and details, and REMOVE THIS ITEM.

How the original fills and works it (planets screen, part C,
2026-12-21; the aperture's callback `0x583430`, a region's block
`0x5815e0`, ADD TO REGION `0x582da0`, REMOVE THIS ITEM `0x57ffe0`, the
drop-down `0x583270`):

- The list is PLANETARY: (`PSTRPLNT`) with the planet's own buildings and,
  under "Planetary Improvements in Progress" (`PLTIMPRP`), every queued
  improvement but the economy areas. A queued spaceport is there too,
  though it names a region: it has no zoned place to stand at. Then for
  each region REGION n: (`PSTRREGN`) with its terrain picture,
  a fertility icon (`ico_fertility00` to `04`) and the `PLFRT` word, its
  people, its buildings and its areas (`DEANM` names, each with its
  output), then the places zoned for it and not built
  (`Planet_DEARequest_Template`, `0x580ff0`, with turns left). The turns
  come from a table of the first four queue entries (slot `0x31c`,
  `0x69b660`: kind, region, the turns of everything up to it, its
  progress). A line takes the first one of its kind and region and strikes
  it out (`0x5815e0`), so a second area of that kind there shows its own
  turns. The original also calls the table's fourth area "Planned", lets a
  place only planned take an entry, and has no turns for a fifth area; the
  port does not copy those. No line
  parts the blocks (Achird I's whole list scrolled through in the original,
  QA 342).
- The drop-down lists `DEATP` 1 to 7 as `PLTDEACF` ("%DEA%, %cost% PP",
  the price from `0x664a70`): spaceports are never zoned.
- ADD TO REGION has three modes by what is picked. On a region: the
  first place with no kind (planet slot `0x384`) is zoned for the
  region with the drop-down's kind (slot `0x350`, order 62 action 0, the
  person's flag set), and a request line is added at once. On a request
  line: its place's kind changes (slots `0x37c`, `0x360`; order 62 action
  1). On a built area of another kind: order 103 (`0x67`) marks it to be
  pulled down with the new kind zoned in its place. The next section has
  when the button works.
- REMOVE THIS ITEM switches on the picked line's kind (economy-turn.md,
  "Marking buildings"); the port marks a built area (order 2) or a
  building (orders 25 to 27) to be pulled down, its name in red, or takes
  the mark off, takes a queued improvement out, and clears a zoned
  place (order 62 action 1 with kind 0, which also takes a queued area
  out of the queue).

**What stands beside an area** (read, 2026-12-25; `0x5815e0`, `switch` on
the area's kind). Nothing is worked out for the screen: an area keeps what
its last turn made and the save holds it, so the panel shows last turn's
labourers, infrastructure and taxes.

| Kind | Left to right | Area |
|---|---|---|
| Farm, mine, research | `+%d` | `+0x40` (written in slot 29); a farm out of its climate's reach keeps its old figure |
| Industry | made `+%d`, minerals `-%d`, food `-%d`, each only when not 0 | `+0x68`, `+0x50`, `+0x60` (slots 29 and 30) |
| Government | `+%.f%` infrastructure, then calming | `+0x48` x 100 - 100 (slot 5), `+0x40` (slot 4) |
| Military, recreation | a picture alone, then calming | `+0x40` (slot 4) |
| Spaceport | `+%d` AU | `+0x60`: local travel plus its share of the planet's trade |

- The first figure added stands furthest right; the calming is put before all.
- **Calming** (`0x583430`): what the planet's areas of the kind take off
  together, rounded, over their number, cut to a whole number; each shows
  the same. An area's own counts all it gives its region, planet and system,
  with the diminishing factors, but not what goes to other systems.
- **Infrastructure** is 1 plus the base, system seat and imperial seat parts.
  It is not the area's gain in tax collection, which the port showed before.
- **A spaceport's share** (`0x66f3a0`): of what each of the planet's entries
  earned at each distance, cut to whole AU (`0x69e7f0`, entry `+0x10`), the
  port's part of the entry's worth.
- **Just loaded** the government figures are worked out anew (`0x4ac6c0`) with
  each area counted twice (`original-bugs.md`, row 148): Voross III of the
  KLACKON turn 200 save shows +7%, +29% and -13, a turn later +10%, +31% and
  -15.

In the port: `Region::kept` (`economy::AreaFigures`), written by the turn and
read from the original's saves; `structures::makes` shows it. The governor's
scrapping of farms and mines reads the same figure (`0x643e30`).

**The foot of REGIONS AND STRUCTURES** (read, 2026-12-25). Its words, its
button's words and what the button does (`+0x68`: 0 add, 1 change, 2
replace) are set together, and only by three kinds of line. The panel opens
(`0x583430`) with "Add the following DEA to selected region:", ADD TO REGION
and both buttons grey. Regions have a handler (`0x57f570`), the other lines
another (`0x5802b0`, by kind, table `0x911a98`); picking one of those lights
its region without the region's handler touching the words (`0x57f617`).

| Picked | Words and button | ADD or CHANGE works | REMOVE works |
|---|---|---|---|
| nothing (the picture is `pic_techwidget`, black with a white edge) | Add, ADD TO REGION | no | no |
| a region, its people | Add, ADD TO REGION | with room for one more area (`0x7c`), and not for Bioharvesting where farms cannot work for the region's people (`0x6c04e0`) | no |
| an area, a spaceport too | Replace, CHANGE TYPE; the box shows the new kind of one marked to be replaced | yes | yes |
| a zoned place | Change, CHANGE TYPE | but for that Bioharvesting | yes |
| a structure, by itself or under an area | as they were (`0x580e32`) | no | yes, but not one that goes with its marked area (`+0xd`) |
| a queued improvement | as they were | no | yes |
| a special | as they were | no | no |

- A kind picked in the drop-down (`0x583270`) works the button out anew,
  whatever line is picked: it wakes after a structure too, where the lit
  region has room. It then does what the words say: with "Add" the area goes
  to the lit region, which becomes the picked line.
- A zoned place taken back leaves its words, both buttons grey and no
  particulars (`pic_techwidget`).
- A click on the PLANETARY: heading (`0x5802b0`) lets the picked line go,
  lights the planet's own block and greys REMOVE THIS ITEM. The particulars,
  the foot's words and its button stay as the last line left them (seen at
  Achird I, after a structure and after an area). CHANGE TYPE then looks
  awake; the port gives no order for it. Where the drop-down wakes the button and the words do not
  fit the line (Replace with a structure picked), the original goes on with
  another line's memory; the port gives no order.
- **Its colours.** The list's ground is `c4xi_2_1pb`, (168, 188, 213), and a lit
  block's `c4vii_2pb`, (110, 203, 250); a region's `highlite` is there or not
  (`0x9100f0`, `0x9100f8`), with no layer over or under it that the port lacks.
  The original shows (173, 195, 222) and (115, 203, 255) because it keeps
  pictures in 16-bit colour, each channel at the nearest of 32 steps; the
  panel's own `c5viii_wb_2pb`, (91, 118, 165) shown as (90, 121, 173), says the
  same. The port shows pictures in their full colours, here as everywhere.

### The planet screen as a whole (9.24)

Traced and set beside cthis's 13 screenshots of the original's screen
(2026-12-22). The layout goes 22 px down, under the top bar. One larger
panel is open at a time; opening one closes the other, and its foot stays
where the small panel's was.

- **Under the boxes** (`0x493c50`): opened from the star system screen, the
  lower right quarter of the star in the corner and the system's planets in
  a row by orbit, each as wide as its size says, with a target on the one
  shown and a ring in its owner's colour round every other planet an empire
  owns, the player's or not (none for nobody's or the Guardian's); a click on another of the player's own goes to it. Opened from
  anywhere else (`0x9d9268` is not 0), neither: the galaxy map as it was,
  darkened (`0x44b160`, `0x7770a0(8)`), and the planet alone (`0x571d10`).
  Round the planet's picture is `ring_00` to
  `ring_20`, a twentieth for each 50 points of the planet's value
  (`0x572dbc`; "The value rings" under "Planets screen lines").
- **Statistics** (`0x572b30`): Planet Size is the size, then its moons
  ("6 / 3"), not regions over size. Population is people over the planet's
  limit, each region by its own people's limit and the empty ones by the
  player's own species' (slot `0x2ac`, `0x573274`).
  What opened the screen (`0x5714e0`, second argument) says what shows:
  previous and next for the planets list (1, 2) and the hot key (6,
  `0x571d80`) alone (`0x573ea8`); Back for all but the star system screen,
  to the planets list, the SitRep (5) or, for the hot key, the map (`0x5717c7`).
- **The arrows to the next and previous planet** (`0x572210`). Opened from
  the Planets list they go through the player's own planets in that list as it
  stands, sorted and filtered, and round at its ends (`0x4c7c30`, over the list
  `0x958a70`); with nothing sorted that is by the system's name. Opened by its
  key they follow the empire's own list (slot `0x2d4`, `0x6763b0`): system by
  system as it first gained one there; with Shift they go to the last or first.
  The keys `.` and `,` (actions `0x45`, `0x46` in `0x452620`) press them. Where
  the arrows are not shown the keys go through the player's planets of that
  system (`0x4918c0`). With the star system screen alone they pick the next
  planet there ("The main game's hot keys").
- **RENAME** (`0x572600`): `Planet_RenameObject` takes the button's place. A
  name with no letter is refused, and its first letter is made a capital.
- **ENVIRONMENT** (`0x57e290`, `0x57e790`): the ground, the rings of a
  species group round its ideal climate, a cross for the climate the planet
  began with and one for what it has, the frame, a dot for each moon. The
  species is at first that of the planet's most numerous people (slot `0x2a8`), not
  the owner's; the drop-down starts there and lists species 0 to 19. Across
  is the temperature index (10 to 100), up the atmosphere (10 to 120). TYPE
  is the climate's `PLTYP`.
- **PLANET CLASSIFICATIONS** (`0x5846d0`): each drop-down offers what the
  game makes of the planet, then the player's own five (DEVELOPMENT PLANS).
- **DEMOGRAPHIC INFO**: the current population's bars, then POPULATION
  CHANGES (growth, arrivals, starvation, departures and the sum, last
  turn's) or UNREST (the points over the regions and the first four causes).
  Starvation always reads 0 (`original-bugs.md`), but in version 1.3, where
  growth leaves it out.
- **MILITARY INFO** (`0x57c750`): the bases, shield and defences, GROUND
  (`0x579cb0`) and SPACE (`0x57b860`) as trees, and the picked force or ship
  (`0x57a6f0`; pictures `0x4b5b30`, `0x4dfe60`). A picked ship's model turns 40
  degrees a second (`0x57affa`), whatever the layout says ([3d-models.md](3d-models.md)).
- **PLANETARY INFRASTRUCTURE** (`0x583430`, `0x5815e0`, `0x5802b0`,
  `0x57f570`): a block for the planet and one for each region, with its
  terrain, fertility leaf, specials (none for one that has lost its name),
  people, buildings and areas. An area's
  picture goes by its kind (`0x90fb7c`). The picked line's name, count and
  words are at the right; the button reads ADD TO REGION or CHANGE TYPE.

#### What the planet screen's figures are

Set beside the original's with KLACKON's turn-200 save, Achird I
(`docs/plans/planet-screen-qa.md`).

- **Short amounts** (`0x5641b0`, `0x6eb140`): INCOME, EXPENSES and the two
  banks from 10,000 AU, their parts from 100,000 AU, in both panels.
- **Tax Income** (`0x69d930`): the planet's gross product and trade at its
  rate, by its own `mTaxColl` and `gTaxColl`; where the planet collects for
  its system, also the system's (`0x6da4c0`), from the product summed in the
  turn (system `+0x34`). A planet conquered in that turn was handed over after
  the sum, so its system's tax leaves it out until the next turn. Right after a load each
  government area is counted twice (`original-bugs.md`, row 148).
  The areas push with the colony factor the turn worked with (colony
  `+0x1f8`, saved), not one for the people there now. After a turn the two
  multipliers are those the turn collected at: ageing (`0x4ac190`) fills the
  lists (`0x4ac140`) before the empires' turns give and take labourers
  (`0x6736f0`), nothing fills them again, and the screen only reads them. So
  a government area's labourer lost in the turn counts from the next one
  ([plan](../plans/planet-tax-income.md)). In the port: `Budget::collected_at`.
  A system rate ordered this turn (order 4) counts at once, for INCOME and
  ENDING BANK too: Celox V on turn 41 of a Trilarian game shows 1172 once
  loaded, 1171 after TAX LEVELS has been opened (its opening rounds 5.919% to
  5.9%) and 1384 at 10.9%. EXPENSES and the Planets list's AU, which is what
  was collected, stay ([plan](../plans/ordered-system-tax.md)).
- **EXPENSES**: production is the building points' price and the research
  money; maintenance the upkeep and the clean-up it starts with
  (`0x69a0f0`, `0x6a0c80`); pollution `0x6a0570` (row 149). What 1.3 shows otherwise of this,
  the next lines, the Planets list and the panels is in its [plan](../plans/planet-screens-1.3.md).
- **Unemployment and Employment** (`0x57d7f5`): the idle and employed shares,
  `x 100 + 0.5`, then `%.0f` (row 150). The **unrest count** (`0x699ae0`)
  adds up the peopled regions' unrest, never under 0; the **factors**
  (`0x6997f0`, region slot 5 `0x6be540`) are the first four causes, without
  the unrest states themselves.
- **The shield** (`0x57c750`): `PlnShd01`'s ` StpPow`, 1 when it has none,
  and the planet's `PlanShld` (row 151).
- **A ground force** goes by the type (`+0x1d`), size (`+0x1e`) and level
  (`+0x1f`) it was formed with, whatever its units are now. The first force
  is picked as the panel opens. Its figures are the means over the units
  whose type's `Class` is under 10, rounded down (`0x59e1a0`), each with the
  ability of the sector's leader (5 for KLACKON; ground-combat.md, "The
  battlefield"); hits are those left, without him (`0x59e280`). Its picture
  is the squad of the viewer's species group (`0x90fbe8`). More... shows for a
  unit only (`0x734960` takes it away), Disband Selected for either; there is
  no Move button.
- **The button under both lists** (`0x57b430` on the SPACE side, words at
  `0x57ac62`, `0x57b1f9` and `0x5792e6`) works both ways. A force of the
  player's reads Disband Selected (`PLNTDSBD`) and, once marked, Cancel
  Disband (`PLTCNDSB`): order 79 for a task force, order 78 for a ground
  force (`0x59d7c0` on, `0x59d870` off). A system ship or orbital of its own
  reads Scrap Selected (`PLTSCRAP`), then Cancel Scrap (`PLTUNSCR`), by the
  scrap order for ships in no task force, and its name turns red (colour 0 of
  `0x769680`). The lines over the system ships and the stations do nothing.
- **SPACE** (`0x57b860`) picks the first task force of the star's list as it is
  filled, whoever's it is, as a click would: row lit, figures, picture, and
  Disband Selected active if it is the viewer's (`0x57a6f0`). It picks
  nothing where only orbital stations or system ships are: those rows are
  added without a press. Picked by hand, such a row has a picture and
  figures. The line over them leaves the button grey; one ship among them,
  the viewer's, makes it active (above).
- **A ship's figures** there (`0x57aca0`): Style is the word for its hull's
  size (`TAHULL01` on, from the design's `+0x20`; `0x57adc5`), for an orbital
  or a system ship as for any other. Speed is the one inside a system
  (`+0x88`), whole (`0x57ae08`). OrbCruIF209 reads Cruiser and 168.
- **A click on the picked row** leaves it picked (`0x700430`: a row turns off
  only with `+0x40` set, which `0x700280` clears).
- **The larger panels' headings**: a panel's foot stays where the small one's
  was (`0x728c60` moves its top by the difference of the heights), and the
  bar is the panel's child, 22 above its top. With the layout's 22 for the
  top bar: MILITARY INFO 466 + 20 - 454 + 22 = 54, PLANET CLASSIFICATIONS 358 +
  83 - 262 + 22 = 201, DEMOGRAPHIC INFO 511 + 20 - 451 + 22 = 102.

On the Planets list (`0x4cd6c0`, `0x4cbfa0`) the three orders are greyed with
nothing picked. Send Colony Ship is greyed on an owned planet; Send Outpost
Ship also at the player's own outpost (`0x6ad7d0`); Set Migration unless the
planet may take migrants (`0x693a30`). A button is down when its order stands.

The larger ECONOMICS panel (`0x576ac0`, `0x577470`):

- **Slider colours** (`0x577160`): the bar fills green, yellow, orange, dark
  orange, red, then dark red, one step each time the value passes another
  whole base. For the three building shares the value is the points bought
  (slots 181 `0x699570`, 190, 365 `0x6a12a0`) and the base the industry; for
  research it is the research points and the test tubes (slot 182, 367
  `0x6a1490`).
- **The funding sliders** hold whole AU, not shares: one object at `0x958fb4`
  with seven values (+8) and their total (+0x18), set up in `0x572b30` from
  the budget to split (slot 245, `0x69f8f0`) and each share's AU (slot
  `0x3f4`, `0x69b3b0`, cut). The seventh is what is left over.
  - *Setting one* (`0x58c5f0`): the rest makes up for it; once that has run
    out the others give an AU each in turn.
  - *Words* (`0x577470`): AU of the total, `%.0f%%`, so share 45 of 114281 AU
    (5142, 4.4995%) reads 4%. While the panel shows AU (`FndViwBy`), the AU
    (`0x5776a1`, `0x5641b0` from 1000 on with no decimals): `0 AU`, `342 AU`,
    `5k AU`, `41k AU`. That choice (`0x958fd0`) is off as the program starts,
    is set only by the radio button (`0x577e70`), is written to no file, and
    so outlives the screen and a loaded game.
  - *Figures*: `0x577470` ends in `0x576ac0(0, 0, 0)`, which works Production,
    Pollution, Expenses and Ending Bank out from the sliders. AU become shares
    first, rounded up (slot `0x3f0`, `0x69b2c0`).
  - *Production and Research Points* (`0x5782c0`) do not follow the sliders.
    `0x572b30` writes them as the screen opens, and `0x578540` has `0x5782c0`
    write them again, two passes later, whenever the small ECONOMICS panel
    (the one with `ToPlEcn2`) is made: as the screen opens, and as the larger
    one closes, also when another panel's opening closes it (`0x577fb0`).
    Nothing else calls it. But a panel that opens makes a still picture of the
    screen under it (`0x571f00`), so when another panel closes ECONOMICS
    `0x5782c0` finds no place to write to, and it looks only once. The old
    figures then stay, also after that panel closes, until ECONOMICS is opened
    and closed by itself. QA's 234 against the port's 712 was that. In the
    port they wait from the first press on the larger ECONOMICS until it
    closes by itself (`PlanetScreen::show`).
  - *INCOME SOURCES* (`0x5780e0`): a list's rows by area kind, 1 to 7, so a
    spaceport (8) never shows. A flag leaves out government and recreation;
    `0x578540` sets it only for the small panel's built list (`DEAsBltR`).
    What is in progress (`DEAsPrgR`) shows whatever its kind in both panels.
  - *Drag* (`0x7061a0`): the bar is 75 wide, the thumb 18; its middle is the
    value, moved by the pointer's whole pixels, cut to AU (`0x577ae0`). The
    figures follow when it is let go.
  - *A press beside the thumb* (`0x705ed0`, `0x707850`) moves it 5 pixels
    towards the pointer, unless that leaves the bar; held (`0x7061a0`), again
    after 0.5 s and then every 0.1 s, until the thumb is under the pointer.
  - *Arrows* (`0x577bf0`): `max(1, total * 0.01 + 0.05)` cut to AU, or 1 AU
    while the panel shows AU; held (`0x700a60`), again after 1 s, then every
    0.1 s.
  - *Pace of both*: one step a pass, and the next is due 0.1 s after that
    pass. The original's passes are short, so it makes ten a second (QA: an
    arrow +1, +11 and +31 after 1, 2 and 4 s; a bar from 4% to 44% after 1 s).
    The port counts from when a step was due and makes all that are
    (`planet_screen::steps_due`), so a slow redraw does not slow it.
  - *Orders*: `0x578ba0`, as the screen closes or changes planet, sends order
    4 for the tax, if the rate is not the planet's own, and order 6 for
    categories 1 to 6, changed or not. An order 6 has `+0x10` 0 when its slider
    has a bit in `0x958fe8`: set by a drag (`0x577bc0`) or an arrow
    (`0x577e52`), cleared as the panel is filled (`0x572c26`). So a slider moved
    and put back, or moved and then pushed by another, is still the person's;
    one only pushed is not (`PushSpendingShare` in the port), and the empire's
    AI does not keep it. Every load of the planet (`0x572b30`, called at
    `0x491e47`, `0x49425d` and `0x571c6e`) clears the bits: the screen opened,
    the next or previous planet, back from a department, the SitRep or the
    encyclopedia, a planet picked in the star system view. Not another panel
    of the screen, nor the system view covered and shown again. So the six
    orders sent at the end of the second visit make the first visit's moved
    slider a pushed one (`Session::planet_loaded`; in
    [`original-bugs.md`](../original-bugs.md)). The tax order always has
    `+0x10` 0, and goes only if the rate differs from the planet's, which by
    then has the first visit's: closed twice it sends nothing more, and the
    old rate put back in a second visit is an order. `0x572060` applies an
    order to the planet at once
    (`0x6faf70`). The port gives the orders as the button is let go and shows
    the planet as they leave it (`main_screen::ordered_planet`).
- **Signs**: `ico_nomorespending` when the money has nowhere to go: an empty
  queue, terraforming that needs less than its money, research without test
  tubes, or a budget under 1 AU. `ico_Fund_exclam` when more than 1 AU is
  left once the queue's whole need is met (slot 202 `0x69a050`, slot 363
  `0x69a410`, third output).
- **Turns left** (slot 198 `0x69b570`, `0x665430`, `0x6651a0`): the larger of
  the minimum turns less those had and what is left over the points a turn,
  rounded up. Improvements are counted one after another (`0x69b7e0`).
- **ITEMIZED BUILD LIST** (`0x574de0`, `0x575f20`): buildings as plain
  lines; ground units and ships as branches of 1, 5 and 10 (`" x %d"`).
  Ground units are technologies too, so they stand among the buildings in
  the order of the technologies' map (`0x55be80`, `0x666020`; the id's last
  letter counts most, so Mobile, Magazine, `AutoAssm`, `SpcMarin`,
  `ComCntr`, Infantry; `main_screen::map_order`), then the designs by
  number (`0x665b60`; an orbital only while the planet has room for one more,
  slots 157 and 158).
  What a queue is not offered (built, queued, not for this planet) is in
  [`planet-governor.md`](planet-governor.md), "The queue's limits"; the port
  asks `GameState::building_offers`. The list is filled again after each
  order, and a picked item no longer in it is dropped.
  An item's line is `Planet_BuildQueueItem` (166 wide, 8 pixels into the box), a
  number's `Planet_BQItem_Branch` (160 wide, 14 in; the first starts at the item's foot).
- **A design's small picture and model** (`0x49f260`, `0x49f2a0`) go by its own number
  (`+0x6c`, the hull size's `UseGraph`, 1 to 7), a Troop Ship's too. 8 would be a
  transport's, but no hull has it.
- **Ground units** go by their technologies' names (`0x665270`, the string of
  the technology's `kUnicode` code) and words (`0x574110`, `kUnicodD`).
  `GCUTSpcM` is in two string files, "Marine" in `wsGroundCombat` and "Space
  Marines" in `wsTechnology`; the original's list shows the first.
  BUILD ITEM works while the queue holds fewer than three (`0x5750e0`).
  With three it is grey whatever is picked, as with nothing picked (`0x5759d0`,
  `0x5756d0`); neither the item's kind nor the Econ AI matters.
- **A building's name, words and picture** (`0x665270`, `0x574110`) come from
  the technology its tag finds in the map of technologies (`0x47b430`, at
  `0x9d9148` `+0x40`, `+0x3f8`). The map's keys are cut to eight letters as
  the tag is, so `PlanetCm` finds `PlanetCmp`, Planetology Complex
  (`Names::tech_id`).
- A picture name's `-i` turns its colours round: the lock `but_lock-i` is
  white on the black heading.
- The side buttons' picture `but_acdn-lg2_2pb` has five frames of 32, not
  four; the guide column's first mark gives the frame's height.

- **A task force's strength** (`TFRCH`, `0x49ad30`) compares its ships with the
  number at `+0x70`, which is only ever set to 1, as it is made (`0x499d20`,
  `0x499e90`). So one with ships always reads Full Strength and an empty one
  Cadre; the port says the same (bug 165 in
  [`original-bugs.md`](../original-bugs.md)).
- **Dragging.** A queue's entry is dropped on another to take its place
  (`0x575b40`), and a spending bar follows the pointer. In the port the bar
  gives one order as the button is let go (`PlanetScreen::drag`, `drop`); the
  dragged entry is not drawn under the pointer.

Where the port differs: a ground force formed in the port keeps no type or
level of its own, so its most common unit's show.

## Technology screen

`Technology_screen` has two tabs: RESEARCH (`Technology_Research_Panel`,
the screen's own `RsrchRct`) and MATRIX (`Technology_Matrix_Panel`, laid
in its place inside `TechnRct`). The research panel has a template line
per school (`SchlFndR`: name, slider, lock, percent), UPCOMING
POSSIBILITIES (`UpPossb0` to `UpPossb2`), an information box, RESEARCH
ITEMS with TURNS REMAINING (`RItmsRct`, a `RschItmR` template line each)
and the selected item's overview. The matrix panel has six school buttons
(`School0R` to `School5R`, labelled in short: Economics, Mathematics,
Energy, Biology Sciences, Physical Sciences, Social Sciences), a list
(`MatrxRct`, named like the panel itself), VIEW BY (by race) and the
selected item's information. Within a level the known ones come first, then
those being researched, then the ghosted: `0x45ad40` goes through the
technologies once for each state, each time in the map's own order (last
letter of the tag first), checked on two schools on turn 200 (QA 341).
In the shipped data each school has one
field named after it, and Energy also has Antaran.

The port draws the schools as a table in `SchoolsR` and the research items
(projects in the available state) in `RItmsRct` with their funding and
the turns the original says they need, which are not the turns they take
([research.md](research.md), "The turns it is said to need"). A click
steps a project's funding up (none, 25%, 50%, 75%, 100%, crash; a right
click down), as order 18; "cancel" is skipped. The MATRIX tab lists the
chosen school's fields in `MatrxBkg` (funding, level, progress) with
order 58 on a click. Upcoming possibilities, the overview, the lock and
VIEW BY are not wired.

## Build list

`PlanetBuildQueue` is a planet's build list: CURRENT BUILD ORDER shows
three entries (`BldItem0` to `BldItem2`, drag-and-drop in the original,
with a lock at `LckMltQR`), SELECTED ITEM DETAILS the picked item's
picture, cost (`BldQCstR`) and description, AVAILABLE ITEMS a tree
(`BItmsTre`) of what can be built, and BUILD ITEM (`BQItmRct`) adds the
picked item. How the original
fills its tree is under "The planet screen as a whole (9.24)" above.

What the controls do (traced 2026-12-21, panel setup at `0x5766a0`):

- An entry is a drop target (`0x575b40`): an item dropped on entry `k`
  that sits at place `i` of the military queue is moved there (`i != k`)
  with order 61's move (`0x666c00(i, k, empire, 0)`).
- A right click on an entry with **Shift** down (`0x575a80`, which
  `0x5767b4` puts on the right-button handlers, `RTMBHDLR`, of `BldItem0` to
  `BldItem2`; it asks `0x6e4b80`, `GetKeyState(VK_SHIFT)`) picks it and
  presses `BQItmBtn` (both slot `0x58`, a click; the button's is `0x734ec0`,
  which calls its callback `0x5750e0`), so it scraps the entry at once.
  Without Shift a right click does nothing, not even pick. (An earlier
  version of this page left the Shift out.)
- A second click on an entry or an available item within half a second
  (`0x7336d0`, the wait at `0x93b0a8`) sets the component's byte `+0x21`
  for that click, and `0x5756d0` then presses `BQItmBtn`: on an entry it is
  SCRAP ITEM, points or not, as below; on an available item BUILD ITEM; on a
  ground unit's or ship's own line it opens or folds the branch of numbers
  instead. The port does the same.
- A group's own line and the numbers 1, 5 and 10 under it are toggles of
  their own (`0x575d60`, `0x575f20`), and `0x5756d0` lights the one that was
  clicked: a click on an open group lights the group, not its 1. Both build
  one.
- Picking an entry or an available item (`0x5756d0`) fills
  SELECTED ITEM DETAILS (`0x5754b0`: name, description, picture,
  `PLTBQCST` cost and turns) and names the button: BUILD ITEM
  (`BQBUILD`) for an available item, SCRAP ITEM or UNSCRAP ITEM
  (`BQSCRAP`, `BQUNSCRP`) for an entry, by the entry's scrap mark.
- The button (`0x5750e0`) builds the picked available item (ships with
  `0x6669f0`, ground units `0x666b00`, others `0x6667e0`, all order 61)
  while fewer than three are queued. Neither it nor SCRAP ITEM writes in
  SELECTED ITEM DETAILS or changes the button's words, so what was picked last
  stays there, the button greyed, until the next pick. On an entry with points in it
  (item `+0x14`) it turns the item's scrap mark (`+0x28`) over: the name
  goes red, the button's word changes, and `pic_builditem_scrapped` lies
  over the entry's picture in ECONOMICS (`ItmScrpG`, `0x574a20`). Other
  entries are taken out at once (`0x666c00(k, end, empire, 0)`, order 61
  with nothing to add). The mark is kept on this machine only: as the
  turn is sent, `0x584a80` gives the same order for every marked item of
  the three queues (`0x6677b0`). REMOVE THIS ITEM marks an improvement
  the same way, points or not.
- The lock `LckMltQR` (`SMVALBTN`, picture `but_lock-i`, help
  `HTPLELOK`, set at `0x5768c6`) sends order 102 with its new state
  (`0x576460`), when the planet is the player's own.

The port opens it with a click on one of your own planets in the system
panel. The entries are the planet's ship queue (count, design or ground
unit, points so far of the cost), then this turn's queued orders marked
"(ordered)". The available items are the empire's designs that are
neither deleted nor obsolete, then the ground units it can recruit (it
knows the unit's technology and the technology has a cost, so not
militia), priced with the empire's `mBuildAU`. A click picks one, and
BUILD ITEM orders one ship of it (`BuildShips`) or one unit
(`RecruitTroops`), both order 61. A click on an entry picks it, and
one dragged onto another takes its place (`MoveBuild`, the same move as the
original's drop); with an entry picked the button reads SCRAP ITEM and takes it out
(`RemoveBuild`), or marks it (`ScrapBuild`, tag 124: `BuildItem::scrap`,
which `zoning::drop_scrapped` acts on once the empire's orders are done).
A right click on an entry with Shift down scraps it at once. When an entry goes
the list of what can be built is made anew, with its groups folded
(`0x57545a`), and so once a building is ordered (`0x5752ac`); an entry only
marked leaves them open (`0x57538e`). The lock sends `SetRepeat` and shows the planet's
repeat as this turn's orders leave it. The list shows this turn's moves
and removals at once.

## System panel buttons

Below the system panel's list (`SInfoRct`) are CREATE GROUND TRANSPORT
(`DspGFBtn`) and DEPLOY TASK FORCE (`DspTFBtn`). DEPLOY TASK FORCE opens
the SHIP TASK FORCE screen and CREATE GROUND TRANSPORT the ground force
screen, whose ACCEPT opens the SHIP TASK FORCE screen for that army (both
below). Both are grey, and take no click, unless the viewer has a system at
the star that gathers their forces (slot 27, `0x6db980`: the capital's, or
one with a Mobilization Center; `main_screen::gathers`).

The panel lists no planets in the original. **No click on a planet gives a
ship an order** there, on the star system screen or in the Planets list: a
colony or outpost ship goes only by SEND COLONY and SEND OUTPOST (`0x58a7f0`
builds orders 73 and 65; that and the Planets tab's buttons, `0x4cc0f0`, list
a planet), and troops land in the bombardment phase. The one click that
completes an order is on the planet a pressed button waits for (`0x9e361c`).
The port once settled a free planet, or landed troops, on a second click; that
was its own and is gone. The word for what is ordered, `Settling`, `Migration`
or an attack's (`Invade`, `Bomb`, `Destroy`), goes after the planet's name.
A task force makes one attack a turn, and a new order replaces the last.

## Ground battle window

`GroundCombat_Phase2_Panel` (`GroundCombat.dat`, 800x600, root `GrdCbtP2`,
filled by `0x442d60`) is where a side orders its ground battle. The
original opens it in the turn's combat step. The port opens it before the
turn ends (pass 195, `ground_window.rs`):

* a click that lands troops on an enemy's planet (see above), or on a
  planet where the player's troops already fight;
* a click on the player's own planet while another empire's troops are on
  it. Once its orders are given, a click opens the build list again.

The star system screen marks a planet with a battle `Battle`.

| Rect | What it shows | In the port |
| --- | --- | --- |
| `BttlGfxR` | the planet's name, the attacker, the defender, a picture of the planet, and a map (`MercatrR`) with the attacker's share of the regions coloured from the left and the defender's from the right (`0x43fda0`) | yes; the picture is a black cover, clear along its lines, over the two colours |
| `AtkPlngR` | the attacker and its main race, battle intensity, the three weapons, collateral damage, battle plan, READY | yes; a click steps the plan on (the original drops a list) |
| `PreBttlR` | the gravity, terrain and battlefield each side's race rates best (`0x5958d0`, `0x595960`, `0x5959f0`), and the turns the planet has been contested | yes; the turns are in the header, as the list does not scroll |
| `GroundCombat_Phase2Overview_Panel` | each side's units by type (`0x43fab0`) | yes; the enemy's show `?` until the two have met |
| `GroundCombat_Phase2Details_Panel` | ORDER OF BATTLE, a tree: each side, its forces, their units (`0x440ef0`) | yes (pass 200). A click on a heading folds away what is under it (`0x440e70`); all start open, and no mark shows which are folded. A force without a name goes by its size and number |
| `UnitInfo` | the picked unit's figures (`0x4407b0`): its type, race, level, equipment, what its race rates best, and its stats before the battlefield (`0x59e690`), with its hits less its wounds (`0x59f280`) | yes (pass 200) |

DETAILS and OVERVIEW (`Go2DtlsR`, `Go2OvrvR`) change tabs. The lists in
the port scroll by clicks on the upper and lower half of their bars.

READY (`0x441970`) reads the weapon boxes and the collateral damage. In the
port it queues orders 17 (plan) and 78 (weapons), which replace earlier
ones for the planet. Escape closes the window with no orders given, and
the side draws its own. The plans are listed by `0x5997a0` under the
strings that `MiscParams`' `Unicode` column names (`0x58de70`). Picking one
of fixed intensity lights High or Low (`0x440690`); the others leave the
light where it is, Low at first. The choice does nothing (original bug 67);
in a game of version 1.3 order 142 carries it, and it is obeyed.

## Ground force screen

`armyBase` (`ArmyScreen.dat`, 796x529) is where a player forms a ground
force (pass 196, `formation_window.rs`). `0x4b4540` sets it up over the
army builder at empire slot `0x3ec` (`0x590ab0`). The file also holds
older versions of the screen (`armySrc`, `armyDSrc`), which are not used.

The original opens it (`0x4b5e90`) in two ways: from GO TO GROUND FORCE
CREATION on the planet screen's military panel (`Military_Info`,
`Go2GFrcR`), and when a ground transport is created. The port has no
military panel, so that button stands beside the planet's build list.

| Rect | What it shows | In the port |
| --- | --- | --- |
| `dsnOrds` | the force's type (infantry to battleoids), size and quality, and AUTO-BUILD (`0x592840`) | yes; the menus open as lists |
| `dsnRules` | the rules (`0x5911b0`), red while broken, or that the force cannot be built | yes |
| `tskFName` | the force's name (`0x590ef0`) | yes; click it to type |
| `FormsBkg` | the force's units | yes |
| `SelStatR` | the picked unit's figures and portrait (`0x4b4d30`) | yes; its empire's equipment since pass 197 |
| `accBase` | the waiting units, by type and species or in the delay box (still regrouping) | yes, as above |

It opens on a division of infantry of recruit quality, filled if it can
be. With `n` the size from `GCArmySize` for the quality and size:

* at least half of `n`, rounded up, at the quality or better. The words
  name the type, but any type counts (original bug 69; in version 1.3 only
  that type does);
* at most `n` combat units, and at most a third of `n` of other types;
* at most 1, 4 or 9 support units for a division, corps or army;
* whether ships can carry the force is asked on the SHIP TASK FORCE screen
  that follows, not here.

A force that cannot be built has one line, red: "Rule 1: this formation
cannot be built from current reserves" (`TFRULEFM`, `ARMCANNT`), and ACCEPT
is grey.

**The lists (`0x4b39f0`, plan 8.2, 2026-12-23).** Under each quality that
has units, from recruits up, comes a heading (`availGrt`, 49 high: its badge
`MilExp01` to `MilExp06` and its name) and a line a unit (`textUnit`, 16
high), "Type (Species)", in the list's own order (below). The reserves list at most 19
units of a quality, name only the species when one type is shown, and add
the turns left in the delay box. The port scrolls by whole lines.

**The lists' order (2026-12-24, plan `plans/ground-recruits.md`), proven from
the program.** The builder holds the force's units at `+0x4c`/`+0x50` and the
reserves at `+0x58`/`+0x5c`; `0x591ea0` deals each out by quality without
sorting.

| What | Force | Reserves |
| --- | --- | --- |
| opening, AUTO-BUILD (`0x592840`) | emptied, then filled in the order the units are picked: half of the type at the quality, the rest of the type, other combat units, support units | read again from the pool, in its order (`0x592420`), less those picked |
| ADD (`0x591070`) | the unit goes last | it leaves |
| REMOVE (`0x5910e0`) | it leaves | the unit goes last, not back to its place in the pool |
| CLEAR (`0x591160`) | emptied | read again from the pool |

So an AUTO-BUILD of infantry shows Infantry, Infantry, Command Center (as QA
saw) wherever the command center stands in the pool.

**The reserves' type menu (`0x4b4540`), proven.** All Reserves, a line for each
unit type, Delay Box. Each line carries the number of its type. The militia's
(`GCUTMili`) is marked by `0x6fe6f0` and left out when the list opens
(`0x6fee91`). All Reserves (`0x591ea0`) and the Delay Box (`0x592250`) leave
militia units out too.

**Read, but not in the port.** The species menu is filled once, as the screen
opens, from the reserves left after AUTO-BUILD; the port lists the species of
the whole pool. While the Delay Box is shown, `0x592250` deals out the reserves
alone, so by the program the force's list should not follow AUTO-BUILD until
another type is picked. Neither was tried in the running original.

**The name.** One more than the ground forces the empire has now, on planets
and aboard ships (empire slot `0x3e0`, `0x676da0`, taken as the screen
opens), then the type and size: "57 Mobile Division". Another type or size
writes it afresh over whatever was typed; another quality does not. The
count goes down when forces are lost, so two can share a number. The port
keeps the name with the force (`GroundForce::name`) and shows it in MILITARY
INFO; forces the computer forms have none there.

**The portrait.** In `IconPicR` the unit's picture is its species group
(`Hum`, `Eth`, `Geo`, `Cyb`, `Ich`, `Har`, `Ins`, `Sau`) and the type's
`UnitIcon`, over the type's name.

A menu only changes what is asked for; AUTO-BUILD fills the force again. A
click picks a unit, and a double click or a right click (`0x4b3160`) moves
one at once. ACCEPT (`0x4b2df0`, `0x591970`) works once
every rule is kept: it gives order `GarrisonTroops` for a planet, or opens
the SHIP TASK FORCE screen for a transport. CANCEL or Escape closes the
screen.

## The game's buttons over the ASSEMBLY screens

GROUND FORCES (`armyBase`) and SHIP TASK FORCE (`taskBase`) fill the space
between the top bar and the tabs, and the game's own buttons go on working
(plan `plans/ground-forces-menus.md`, 2026-12-24).

**Proven from the program.** One pointer, `0x9d9254`, holds the button that
closes the screen on top: CANCEL for these two, set where they open
(`0x44db40`, `0x44d9b0`). A button that opens another screen finds it set,
puts itself in `0x95844c` and presses CANCEL instead; the closer (`0x44da90`,
`0x44d910`) takes the screen down and then presses the button that waits.

| Pressed | What happens | The ASSEMBLY screen |
| --- | --- | --- |
| a tab (`0x44fd00`), SITREP (`0x44dd80`), ENCYCLOPEDIA (`0x44e180`) | CANCEL, then the other screen opens | gone, with its picks |
| TURN (`0x44f920`) | clears the pointer and every screen, the system view and the picked star's panel too, and ends the turn; no order comes from the screen | gone |
| GAME MENU (`0x44e8d0`) and its six items (`0x44e630`) | the list or panel lies over it; none touches the pointer | stays, with its picks |
| the time box (`TimeButn`) | the next way of telling the time | stays |
| the money box (`AUDisply`), the figures | no handler: not buttons | stays |

The hot keys (`0x452620`) for a button do as the button does. `?` shows the
hot key list and leaves the screen; `G` closes every screen. The keys that
move the map do nothing while a screen covers it (`0x95846c`). Escape
(`0x452160`) closes a question or panel on top first, then the screen.

**Seen in the running original** (QA, over GROUND FORCES): GAME MENU, SITREP
and the EMPIRE tab only. TURN and SHIP TASK FORCE were not tried there.

**In the port** `Hud::assembly_click` gives rows 22 to 555 to the screen and
the bars to `Hud::bar_click`. A list that is down, or the box saying why a
ship cannot join, takes the next click wherever it is; that a list does so in
the original too is a guess. Clicks never reach the planet or the map behind.

Two differences are left. The port holds one open screen, so the planet screen
is not there again when the SitRep or EMPIRE closes; in the original it is, if
it was opened from the map or a system (`0x9d9268` is 0). And the original's
keys for the next and previous planet, and Tab, still work the planet screen
behind; the port ignores them.

## SHIP TASK FORCE (ASSEMBLY)

`taskBase` (`TaskForceScreen.dat`, 796x529) is where a player forms a ship
task force (plan `plans/8.7-task-force-assembly.md`, 2026-12-23,
`task_force_window.rs`). The screen's code is `0x4dd6f0` to `0x4e02a0`, and
it works on a task force builder (`0x5a10d0` to `0x5a4270`).

The same file has a second screen, `deplySrc` (TASK FORCE DEPLOYMENT: a galaxy
map, sectors and mobilization points). The program holds its names (`0x907524` to
`0x907567`) but nothing refers to them, so it never opens.

`0x44d9b0` opens it from DEPLOY TASK FORCE, from GO TO TASK FORCE CREATION
(`GoTFCreR` on the system screen), and after the ground force screen for an
army that goes aboard ships. It asks for Master's note 30 ("Creating a Task
Force"). It opens on the size and mission last picked in this run of the
game (`0x958c80`, `0x958c84`, both 0 at first: Detachment, Long Range
Attack) with empty rings. For an army the mission is Transport, the rings
are filled at once (`0x5a3190`, which also picks the size), and what is
picked is not remembered.

**The rules (`0x5a2d70`)**, in this order. Each rect has two texts: the first
is "Rule N:", bold and always black, the second the words, thinner, 37 to the
right, black while the rule is kept and pure red while it is broken. The
ground force screen's are the same. The words are in the program, in English
only:

* with an army, "transport capacity needed: N";
* "minimum ships: N, maximum ships N", from the size;
* "minimum mission ships: N";
* "minimum ships in escort ring: N", if the size asks for any and the mission
  has escort rules;
* "minimum ships in picket ring: N", if the size asks for any.

An army larger than all the ready ships of the reserve can carry leaves one
rule, "insufficient transports available", and empties the rings. ACCEPT works
once every rule is kept. The sim has the same rules (`fleet::ring_rules`).

**The name (`0x5a37b0`):** a number, a space, `*` for a stealth task force, a
space, and the short words of the mission and size (`TSKNLONG`, `TSKNADET`):
"15  Long Det", "15 * Long Det". Task forces the computer or the viceroy forms
get it too (`ships-and-task-forces.md`, "Names and empty task forces"). A new size or mission writes it afresh; AUTO-BUILD does not.
The number is the length of the first sector's list of task forces (`+0x70`),
the empty places too. A new task force takes the first empty place, and the
list grows only without one (`0x6c3710`, `0x6c3640`); it never shrinks. A save
holds the length (`Fleets::places`): the turn-200 save has 15 places for 11
task forces.

**The list (`0x4ddbc0`, `0x5a3a90`, `0x5a3c40`)** has the empire's star ships
in no task force, wherever they were built, the fastest between stars first
and then the fastest in a system. They stand under their hull (`availEnt`,
49 high), the largest hull first, at most 99 a hull, a line a ship
(`textShip`, 14 high). A ship still waiting shows only in the Delay Box, with
its turns; a ship with colony pods adds its race. The Stealth box keeps
designs whose `DefTgtRg` total is above 1. The scroll bar's thumb goes by the
lines' heights.

**The order of ships of one speed** comes from the sort, `0x5a4650`: a
quicksort (selection sort under 21) that does not keep the order of equals.
It takes its pivot from three places moved by a counter (`0x9592cc`, -4 to 4
and round again) that is never set back, two steps a split. The builder sorts
each time it empties the rings: on opening, AUTO-BUILD, CLEAR ALL SHIPS, and
an army it cannot carry. Computer players' builders use the same counter, so
the order depends on all that was sorted since the program started. The port
has the same sort (`quick_sort`) with its own counter, which starts at 2: that
gives the order cthis saw in the original for the Cruisers and Light Cruisers
of the turn-200 save. After other sorts the two will differ among ships of
one speed. In a network game the original uses a sort that keeps the order
(`0x5a4390`); the port does not tell the two apart.

**Clicks on the list.** A plain click lights one line, and so does one with
Ctrl held; Shift lights all from the last one clicked. The figures are those
of the ship last clicked.

**The rings.** Twelve slots each, a design to a slot, the number of ships on
the picture. ADD (`0x4dd900`) takes up to ten lit ships, each to the first of
core, escort and picket its mission may be in (`0x5a19e0`, `0x5a1a90`); one it
cannot take says why in a box with an OK button (`0x7294d0`). A double click
on a line or a ring picture presses ADD or REMOVE, a right click on a ring
picture removes. A removed ship goes to the end of its list.

**AUTO-BUILD (`0x5a2170`)** empties the rings and fills them from the whole
ready reserve (the rules in
[`ships-and-task-forces.md`](ships-and-task-forces.md)).

**The figures:** the design's name, its hull, "(speed between stars) speed in
a system", its ship mission, and its model. `0x4df490` sets the model at -20,
0 and 180 degrees, turning 40 degrees a second about the upright, at each
click. The preview is `pic_` + species group + `Circle` for the first four
missions and `Delta` for the rest, at its own size (130x127) in the middle of
its box.

**Dragging (`0x4dfcb0`).** A ship picture in the rings pressed and moved more
than 2 pixels (across and down together) is dragged; lines of the list are
not. Let go on the list it leaves the rings; on a slot of another ring its
mission may be in, it goes there (`0x5a1ea0`, original bug 114); anywhere else
it stays. The port draws the picture under the pointer and leaves the slot's
as it was; what the original draws meanwhile was not looked at.

**Behind the screen** the bars at the top and the bottom stay as they are, and
the map and the figures between them are dimmed to about 0.22 (measured on
cthis's picture of the ground force screen, y 21 to 555). The port does so for
both screens (`Hud::window_pictures`). The other full screens keep their own
backings.

**A transport formed here has no duty:** `0x49bc30` sets the order kind to
-1, and nothing on this way sets another. The port's has none either.

**ACCEPT (`0x4dd6f0`, `0x5a27d0`)** forms the task force and closes. With
Shift held it starts another, after an army with the ground force screen
again. At a star that does not gather the empire's fleets it closes and forms
nothing. The original sends order 46 and then an order 55 a ship; the port
sends one, `FormChosenTaskForce`, which the sim checks as a whole.

What goes stale on the screen, and other faults kept, are original bugs 111
to 114. In 1.3 the port puts them right, and 119 too: the screen always shows what is in
the rings, a mission other than Transport leaves the army behind, a ship goes to
the slot it is dropped on, and ships of one speed keep the empire's order
([plan](../plans/task-force-screen-1.3.md)).


## Bombardment phase and ORBITAL ATTACK

What they do is in [`ground-combat.md`](ground-combat.md), "The bombardment
phase". The port's are `moo3_client::orbital`.

**The page (`0x484dd0`)** is the combat scheduler's `schedule` with
`CbtPhseR` "BOMBARDMENT PHASE" (`SCHDLR29`), PLANET for SYSTEM
(`SCHPLNET`), no COMBAT ACTION, `title4R` at x 240 and `title5R` at x 470,
and neither combats left nor SYSTEM VIEW. A row is `bmbEntry`, placed as the
space rows are:

| Rect | What it shows |
| --- | --- |
| `SysNameR`, `PlntBmpR` | the planet's name and its globe, 50 across |
| `ParModeR` | AI Control (picked at first) and Control Combat |
| `FriendsR` `@89,6`, `@207,6` | Allied Strength (ships) and Troops (their strength) |
| `AllysBkg`, `AllysRct` | the player and `ico_BSCede` or `ico_BSFight`; the allies |
| `EnemNmeR`, `EnemBldR`, `EnemTrpR`, `EnemPopR` | empire, buildings, troops, population, each a second text |
| `StatusR` | COMMIT, or COMPLETE (`SCHCMPLT`) and a check mark (`EUINRect@27,6`) |

A finished row keeps its layout and shows what is left. The timer starts
afresh; at its end it presses CEDE ALL.

**ORBITAL ATTACK (`GroundCombat_Phase1_Panel`; set up by `0x442050`,
refreshed by `0x43e400`, its buttons `0x43ec70`)** opens for Control Combat.
`CrsAttkR` has DESTROY PLANET (`DstryPlR`), BOMBARD (`BombdPlR`), UNLOAD
(`UnlodPlR`) and the two landings, both named `LndTrPlR` (at 24,106 and
24,131). `StrcIntR` counts "now / at opening"; `GFrcsSld`, `DevelSld` and
`PopulSld` are bars of plain green (`UISLDRBR`, 15-bit colour 992) under
`pic_measuremeter03_outline`; `BtRepLst` is the report, kept at its end. The
planet's explosions and the sounds are in
[`ground-combat.md`](ground-combat.md), "The planet under fire".

## Multi-player setup

`multiPlr` (`MultiPlayerScreen.dat`, 800 x 600, opened with
`--multiplayer`). Its `CONNECTION` box (`ConTypeR`) picks `LAN` or
`IP Address` (`CnTypesR`, buttons `RBtnR001` to `RBtnR003`; `GameSpy`'s
service is gone). The GameSpy logo (`GSpyLgoR`, bottom left) is shown by
the original; the port leaves it off by cthis's choice (2026-12-18). The
address is four boxes named `0` to `3`. `CREATE GAME` (`createR`) brings
up the game parameters panel. The top-right panel goes into `GamePrmR`:

* `upperRT1`, SELECTED GAME INFO: Your Name, the game picked or the
  address typed, and CANCEL, REFRESH SERVERS and REQUEST JOIN (`joinR`).
* `upperRT2`, GAME PARAMETERS: Player Name, Game Name, CANCEL (`closeR`),
  CREATE (`createR`) and LAUNCH (`launchR`). LAUNCH is greyed as the panel
  opens (`0x4ef840`); pressing CREATE greys CREATE, CREATE GAME and RESUME
  GAME and lights LAUNCH (`0x4f0420`). In the code CREATE is called `launch`
  and LAUNCH `startGam`. A panel's heading is its own root's text, 14 across
  and 20 above it.
* `upperRT0`, MASTER SERVERS, was GameSpy's and is not used.

**Room code (the port's own, plan 9.66).** The port writes "Room code" on
GameSpy's button (`RBtnR003`) and adds two boxes beside it, copies of the address
box (`setup::add_room_boxes`): the room's code and the relay's address. Hidden since
2026-12-24 (`setup::ROOM_CODES`): the relay is on hold, see
[internet-play.md](../design/internet-play.md). Also the port's own: once a game is
hosted, the message box says which TCP port to open for players on the internet, and
for a LAN game that the search uses UDP 25711 too. The original says nothing of ports
anywhere (its strings, readme and patch notes; HTMUTCPI only has the host pass on
their IP address).

**Names** (read 2026-12-25). The player's name is `defaultNetworkName` of
`Moo3Prefs.ini`; empty, as in a fresh file, it is `Name` and a random number from 0 to
9999 (`0x4f15e0`), and a new game is `GAME` and such a number (`0x4ef840`). Neither the
Windows account nor a string table is asked. The name typed is kept in
`defaultNetworkName` when a game is made or joined (`0x4f0310`, `0x4f03e0`, `0x4f04a0`),
the made-up one too (an install played over the network has `defaultNetworkName=Name9819`),
so the next start offers it again; the port keeps it as `networkName`. LAUNCH is off while a name is empty. Two
players of one name are listed alike. The port makes up the same names
(`numbered`), and its lobby numbers a name already taken (`Lobby::name_for`: "Ann 2").

**A host answers searches all through the game.** The LAN socket is served by the same
network pump while a game is set up, played, waited for and fought (`0x76ac10`,
`0x6fb3e0`), and START does not close it. The answer is `R` and the game's name; the
rest of its 128 bytes is not set. A found game's row is that name and nothing else
(`0x4f08d0`). There is no way back into a running game, though: a new connection is
taken, but only the setup screen's code gives out seats, and no text speaks of rejoining.
The port's `Listing` answers from the lobby to the game's end, by whoever hosts, with
how many play; the row adds it: `(2 of 16)` in a new game's lobby, `(1 of 2)` for a saved game, `(1 of 2, in
play)` for a running one, which a player who dropped joins (`net::Door`).

**How many people.** 16, the host among them. LAUNCH (`0x4a88d0`) counts the accepted players of the
lobby's list, where the host is player 1 (`0x4a7be0`, `0x4a7350`), and takes one while the count is below
`0x10` (`0x4a898f`); any further one loses the accepted mark and is left out without a word. Before that nobody is
refused: the socket takes 64 connections (`0x76ac10`) and ACCEPT does not count. Computer empires (0 to 16
in a network game, `0x4be370`) take no person's seat: people have the slots from 1 up, computers the last
ones of the 32, from `0x20 - n` (`0x4c62d0`), so that 16 of each would share slot 16. The 8 of the
readme was also sent to GameSpy as `maxplayers` (`0x7699a6`), and nothing compares with it. The port refuses the 17th at
the door ("The game is full.", `lobby::MAX_PEOPLE`), and says so in the host's chat.

**Who comes after LAUNCH** (read 2027-01-01, not played). They are left out, without a word. LAUNCH sends the start once, to
those accepted until then (`tStartUpInfo`, kind 7), and puts the lobby into state 6. The lobby's routine (`0x4a86d0`) makes
the list of players in state 3 alone (`0x4a7be0`, `0x4a7350`) and does nothing in state 6. So the socket takes the connection
(`0x76ac10`), but nobody lists them, sends them anything or waits for them. That much is plain in the code; what their
screen shows meanwhile was not looked at. The port refuses them: "The host has already launched this game. Nobody
new can join it.", and the others' chat says who it was. A player who drops is a chat line in the original
(`0x4c6ac0`, `MLTPLRDC`); nothing was found that the race screen shows. The port writes "Bo left." there too,
in the place of "SELECT A SPECIES:", until the next click.

**How the screen opens** (`0x4f19e0`). The radio starts on LAN (it starts
on IP Address only when `0x9eba73` is set, which BACK clears), and no
panel is loaded, so the top-right box is empty. The four address boxes
are filled from `lastIPAddress` in `Moo3Prefs.ini` (`0x97a0cc`, split at
dots; `...` when empty). Picking IP Address (the radio's callback
`0x4efeb0`, choice 1) loads `upperRT1` with the player's name; picking
LAN (choice 0, `0x4ef4e0`) unloads the panel (`0x4f12c0(-1)`) and looks
for games. The boxes are joined by dots (`0x4ef3f0`) and kept in
`lastIPAddress` (with the preferences written, `0x41e6d0`) by BACK
(`0x4efdf0`) and REQUEST JOIN (`0x4f0350`). The port does the same:
`Setup::new` opens on LAN with no panel, `with_address` fills the boxes
from the settings' `lastIPAddress`, and BACK and REQUEST JOIN keep it.
Escape on this screen presses its BACK button
(`tGameStateMultiPlayerScreen_v2`, `0x4eef70`: key `0x1b` finds
`btnBack` and clicks it).

**Searching** (read, and watched 2026-12-27 in a copy that searched one PC only). From the
screen's opening on, until a game is hosted or joined, the original broadcasts `B` to UDP 25711
every 2.5 seconds, whatever the radio says (`0x4a86d0` state 2, `0x4a72a0`, `0x76b430`), and
listens a tenth of a second. The list is made anew after each search while LAN is chosen
(`0x4ef0e0`: `0x958d34` is 0) and stays as it was on IP Address. A host that misses one search
leaves the list, and once the list is empty the panel goes too (`0x4f08d0`). REFRESH SERVERS does
nothing: its routine (`0x4ef490`) works for GameSpy alone, and on IP Address it has none
(`0x4efeb0`). The port searches as often (`moo3_client::search`), on a thread, and keeps a game's
row and pick from one search to the next.

**The radio and the panel** (watched the same day). Only the radio's own buttons choose the
connection: a click in an address box or on a game leaves it. Picking IP Address puts the cursor in
no box, and greys CREATE GAME and RESUME GAME until LAN or CANCEL (`0x4efeb0`, `0x4ef4e0`). CANCEL
empties the panel and leaves the radio. REQUEST JOIN joins the game picked in the list if the panel
came by a click on it (`0x4f0160`, `0x4f02a0`), also with IP Address chosen, else the address typed.

**Typing the address** (watched the same day). Each box takes three digits. A full box refuses
more, a point is refused anywhere, and neither moves the cursor on; only a click or Tab does. Tab
looks for a text box among the rects beside its own, and round again (`0x730570`, `0x72f7c0`): the
four address boxes are a ring, so are Player Name and Game Name, and Your Name and the chat box keep
it. Enter does nothing but in the chat box: no other has a routine for it (`+0x14c`, `0x72f5f0`). So
over an address already there, "192.168.86.180" changes nothing: each box has to be emptied
first. The port does the same (`Setup::key`).

**The port with 1.3 picked on the main menu** (plan 10.44, `Setup::by`). A point or a fourth digit goes to the next address
box, whose old number is marked and so replaced; Ctrl+V pastes an address; picking IP Address puts the cursor in the
first box; REFRESH SERVERS searches at once and says what it found; Escape closes LOAD GAME. By the version of the save
instead: RESUME GAME leaves the player's name alone, and each player gets the empire of their name
(`moo3_client::net::claim`). [Plan](../plans/saves-and-setup-1.3.md).

**SEND MESSAGE** starts grey (`0x4f19e0` calls its slot `0x8c`). After each change to
the chat box it lights if the box holds more than blanks (`0x731180`) and the network
is up (`+0x12d0`, set by `0x6fc180` on hosting or connecting), and greys otherwise
(`0x4eee30`). Enter presses it when the box is not blank (`0x4eeee0`); sending empties
the box and greys it. The port takes hosting or joining for the network being up
(`Setup::can_send`). The chat pane's thumb has flag `0x40`, so its bar goes while the
lines fit; the games' pane's has not.

The panel's title is drawn above it, level with CONNECTION. The chat box
(`ChatRect`, a typed line in `ChatMsgR` and `SEND MESSAGE`) shows the
lobby's status and chat lines. AVAILABLE GAMES (`GamesRct`) lists the LAN
games found; a click picks one to join. LAUNCH waits until as many players
as a saved game had have joined.

**RESUME GAME** (watched 2026-12-29) opens the LOAD GAME panel of the main menu over the darkened
screen (`0x4f1510`, `0x44a8d0`, `0x44a480`): the saves of `SaveGameFiles`, then the autosaves
(`0x4b0ba0`), none of `LanGame`. The buttons under it are dead, and so is Escape (`0x4eef70`,
[original-bugs.md](../original-bugs.md), 215). CANCEL leaves the screen as it was. LOAD, or a double
click, sees the network flag (`+0x12d0`), keeps the path and reads the save's header (`0x449690`,
`0x4f1da0`, `0x4b0ae0`). A frame later GAME PARAMETERS opens (`0x4f1d40`, `0x4ef840`) with:

* Player Name: the name of the save's first empire, which is the player's name from then on
  (`0x4b1b11`, `defaultNetworkName`; bug 216);
* Game Name: the header's string, or `GAME` and a number from 0 to 9999 if it is empty, as in a
  single-player save.

CREATE then hosts the save. Each opening of GAME PARAMETERS or SELECTED GAME INFO fills the names in
anew: what was typed and not used is gone, and a new game gets another number. No box has the cursor.
CANCEL there (`0x4ef4e0`), and picking LAN or IP Address, forget the save, so that CREATE GAME makes a
new game; CREATE GAME alone does not. The port does the same (`Setup::resume_save`,
`Setup::forget_save`, `saves::network_names`), and keeps the game's name in its own saves
(`StartGame::game`, save version 23). Long lines
of the message box wrap: each row grows with its text (`0x4eeb40`). The screen's state
and its clicks and keys are `moo3_client::setup`. The lobby runs on its
own thread (`moo3_client::net::host_lobby`, `join_lobby`): players are
seated as they come, chat lines are passed to everyone, and LAUNCH starts
the game for all.

**The player list** (`0x4f0d30`, rows `txtSrvEn` in `availGam`). While a
game is hosted, the games box lists its players, the host first. Each
guest's line has the original's empire menu (`PlyrEmpR`, a drop-down
built as `PlyrEmpB`; on a change `0x4f0b10` stores the pick and turns
START on or off) and ACCEPT and DENY buttons (`accept`, `deny`). A line
whose last character is `v` says "Version Mismatch" and ACCEPT is off;
`C` says "Copy Save Game" (the host sends the save, `tGameStateFileCopy`).
ACCEPT (`0x4f1520`) gives the player, when their empire is already taken,
the first of the saved game's empires that nobody has; DENY (`0x4f15c0`)
turns them away. START is off while two players have the same empire
(`0x4a85b0`, only in a saved game). `0x4efbf0` picks the line's icon by its
last letter, which `0x4a8050` writes: `a` accepted (`icon_accept`), `r`
turned away (`icon_reject`); `icon_forming`, `icon_progress`,
`icon_serverIsPlayer` and `icon_serverNotPlayer` were for GameSpy's game
list.

The port draws the games found and the players in the
original's rows (`txtGmEnt`, `txtSrvEn`, 20 pixels each; the
picked one on `c4white_semi`), and the box scrolls (`Setup::rows`). A
guest has the accepted mark at once, so ACCEPT and DENY are left out. In
a saved game the menu shows the empire each will take; a click on a line
gives that player the next one, and LAUNCH says so and waits while two
have the same. The save is part of the start message, so no copy is
needed.

## Game options

`Options_Screen` (`Options.dat`, 800 x 600) has two panels, `GenOptsR`
(GENERAL OPTIONS) and `SpcOptsR` (SPACE COMBAT OPTIONS), whose titles go
in the white bars at their tops. Each volume is a picture, `pic_vol00` to
`pic_vol11` (`UsrVolmR`, `MusVoluR`, `SpcVolmR`), stepped by the arrow
rects beside it (`UIVolDnR` and `UIVolUpR`, and so on). The switches are
radio groups whose `RBtnR002` is On (or Raised) and `RBtnR001` Off (or
Lowered). The combat damage text group is also named `SitrpOnR`, like the
sitrep group, so the client tells them apart by place (`SitrpOnR@85.5,287`;
a `View`'s radio groups now take `name@x,y`). The original keeps these
settings in `Moo3Prefs.ini`; the key names are at `0x4f0e00` in
`moo3.exe` (`UISoundEffects`, `MusicVolume`, `checkSitrepEveryTurn`,
`showCinematics` and the rest), and the port's `Settings.ini` uses the
same names and, since plan 7.4, the same values: a volume is written as
its bars times 9 and read as the value divided by 9, as seen in the
running game (`docs/parity/observed-original.md`, "Options"). The
screen is `moo3_client::options`.

Six value boxes step through string lists from `wsOptions.txt`, in the
order of the table at `0x8f9f70`: REMIND EVERY (`OPTRM`: Don't remind,
30 minutes, 60 minutes), HELP POP-UP SPEED and UI ANIMATION SETTINGS
(`OPTSP`: Off, Normal, Fast, Faster, Lightning), CURSOR (`OPTCR`: System,
High Color) and both graphic details (`OPTDT`: Low, Medium, High). Their
arrows move one item and stop at either end (`0x4556d8` clamps to 0 and
the list's last). The prefs keys are `remindEveryXMinutes`,
`helpTextDelay`, `globalAnimSpeed`, `cursor`, `GraphicLevelDetail` and
`spaceCombatGraphicDetail`, read by `0x41dc40` and written by
`0x41e6d0`; a fresh file has 0, 0, 1, 1, 2 and 2, the items the
original's screen shows. Every box, the reminder too, is kept as its
item: `0x41e6d0` writes `remindEveryXMinutes` from the prefs field at
`+0x5c`, the screen's item `0x97a084`, and `0x41efd0` turns that into
0, 30 or 60 minutes (`0x97a080`). The port wrote 30 a step until the
options fix of 2026-12-17; it now writes the item and reads 30 or 60 as
those minutes.

SCHEDULER TIME LENGTH is the seventh box of the arrow handler
`0x4553e0` (`SchTmDnR`, `SchTmUpR`). It shows `CMNNONE2` ("None") with
no limit, else `OPTSCHTF` ("%minutes% min"). Up from None is 1 minute,
then a minute a press up to 10 (`0x8fa120`); down from 1 minute is None.
CONFIRM OPTIONS (`0x455b70`) keeps it in seconds (minutes times 60, -1
for none) in `MaxTimeAllowedForTheCombatSchedulerInSeconds`. The combat
phases' state (`0x4b63c0`) starts a countdown at that many seconds
(`0x9d9418`) and, a second at a time (`0x9021b0` = 1.0), writes it as
`m:ss` into `TimerT` (the box right of TIME REMAINING on `schedule`,
`rect@740,40` to the port's views) until it has gone past 0:00; then it
presses CEDE CONTROL AND COMMIT ALL REMAINING BATTLES (`CedeAllB`) on
the scheduler, or the ground phase's unload and done buttons. With no
limit `TimerT` is left empty. In a network game the host's setting
travels in the game's settings (`0x4eadb0`), in the port too
(`Settings::scheduler`). The port remembers the time from one start of the program to the next, as it does
DON'T SHOW MASTER'S NOTES; cthis decided to keep both so (2026-12-31).

SET ALARM FOR is two spinners (`AlrmHUpR`, `AlrmHDnR`, `AlrmMUpR`,
`AlrmMDnR`, handler `0x4559f0`) round the time `%d:%02d`: the hour runs
1 to 12 and the minute 0 to 59, each wrapping round. The radio group
`AlrmSetR` (a `SMRBHOOK` of three) is AM (`RBtnR001`), PM (`RBtnR002`)
and Off (`RBtnR003`), kept as `alarmTimeAmPm` 0, 1 or 2 (a fresh file
has 2). Each frame `0x461c50` rings the alarm when the local hour is
AM/PM times 12 plus the hour set and the minute matches, once a day (it
keeps the day of the year at game `+0xe4`; confirming a changed alarm
resets it). The same function brings the play time reminder when the
minutes since the last one (game `+0xec`, set when the game is made),
rounded, reach 30 or 60. The playing state (`0x4d0440`) then shows
`AlarmClock_Reminder` unless its `AlarmRct` is up already: `ALARMACT`
with `%currentTime%` as `%d:%02d %s` (hours past 12 less 12, AM before
noon) from `0x4cfd70`, or `REMNDACT` with `%reminderInterval%` from
`0x4cfef0`; its OK (`CnfrmRct`) closes it. The port does the same in
`moo3_client::options` (`alarm_due`, `reminder_due`) and the client's
`tick_alarm` and `tick_schedule_clock`.

## Main menu

`MainMenu_Screen` (`FirstMenus.dat`, 800 x 600, built by `0x42eaf0`) is
what the game opens on after its movies: NEW GAME (`NewGameR`), LOAD GAME
(`LoadGmeR`), OPTIONS (`OptionsR`), QUICK GAME (`QckGameR`), CREDITS
(`CreditsR`), MULTI-PLAYER (`MulPlyrR`) and QUIT (`QuitGmeR`).

**The race picture** (`QckRaceR`, its graphic `QckRaceG`). The layout
names `mmenu_antaran_off`, but `0x42eaf0` sets the picture of the last
race played: `lastRacePlayed` in `Moo3Prefs.ini` (`0x97a094`, read by
`0x41dc40` with -1 when missing) indexes the 17 names at `0x8f4dc4`,
`mmenu_cynoid_off` to `mmenu_trilarian_off` (the 16 races alphabetically,
as `0x6cb270` numbers them) and `mmenu_antaran_off`; a number below 0 or
above 16 becomes 16, the Antaran. It is the dark blue "off" picture. The
number is set when a single-player game starts (`0x454c40`) and each time
the playing state sees another race for the player (`0x4d0140`), and the
preferences are written then (`0x41e6d0`); the GOG install's file has 4,
the Human, which is the picture the QA run saw.

**Lighting** (`0x42ef20`, set on each button's hover hook). As the pointer
comes onto a button (event 0) its words turn white (colour 6 of
`0x769680`, every channel full) and its bullet (`MnuBlltR`, graphic
`MnuBlltG`) turns `pic_mmbullet_white` (`pic_mmbullet2_white` for QUIT);
on QUICK GAME the race picture turns lit, the same index into the `_on`
names at `0x8f4e08`. As it leaves (event 1) the words go back to
`0x769570(0x54, 0x73, 0xa2)`, a dim blue (84, 115, 162; 10, 14, 20 of 31
in the original's 15-bit colours), the bullet to `_blue` and the picture
to `_off`. The words are dim at rest.

**The version** (`VersNumT`, the text of `MainMnuR`) is set to `v1.2.5`
(the string at `0x8f4dc0`) over the layout's `v1.00`.
The port writes "alpha based on v1.2.5" and has a drop-down box after it, which the original has not (cthis, 2026-12-31,
plan row 10.0): Original or 1.3, the version of the games begun from then on. A click on the line or the box
opens the list above it. The box is a copy of the Policies screen's (`menu::add_version_box`).

**The buttons' clicks**: NEW GAME `0x42e940` (CHOOSE PLAYER RACE),
LOAD GAME `0x42e980`, QUICK GAME `0x42e9b0`, OPTIONS `0x42ea00`, CREDITS
`0x42ea40`, MULTI-PLAYER `0x42ea70`, QUIT `0x42eab0`. QUICK GAME calls
`0x454f80`, which reads `quickgame.dat` (the last single-player game's
settings, race, picks and names, written by `0x454c40` when START GAME
starts one) and, when it holds a game, starts it at once (`0x4542f0`);
with no file, or an empty one, it does what NEW GAME does. The port keeps
the race, empire name, flag, colour and picks with the remembered choices
in `NewGame.ini` (`Race`, `EmpireName`, `Flag`, `Colour`, `Picks`), so
QUICK GAME starts that game again, and opens CHOOSE PLAYER RACE when no
game was started yet. The QA run's install had no game kept there, so it
saw CHOOSE PLAYER RACE.

The port is `moo3_client::menu` (`content(last_race, lit)`); the client
keeps `lastRacePlayed` in its settings file.

The logo (`pic_moo3logo_lg`, 972 wide) runs
past the screen's right edge and is cut there. NEW GAME goes to CHOOSE
PLAYER RACE, and choosing a race goes on to START NEW GAME (the name
`NewGame` is stored scrambled at `0x933e1c`, alternately `+0x5a` and
`+0x5b`). The screen is `moo3_client::menu`; the client opens on it when
no argument says what to play, or with `--menu`.

Each button's `CALBKATO` picture (`but_mainmenu_left`, `_mid`,
`_right`, 144 high) stacks four 36-high frames after a one-pixel guide
column: empty, lit, lit again and greyed. The button under the pointer
shows the lit frame; that is the menu's highlight. The bottom row's
names end `-f`, which is the same picture upside down, so its tabs hang
from the bottom bar.

A `BINFODSP` picture's last byte (`+0x44`, drawn by `0x7151c0`) says how
it sits in its rect: 0 stretches it over the rect; bit 1 keeps the
picture's own size at the rect's top left corner; bit 2 centres it; bit
4 puts it against the right edge and bit 8 against the bottom.
`QckRaceR` has 9, its own size on the bottom edge. Of the 1,047 in the
layouts, 326 have 0 (most of them plain colour fills such as
`c4black_1pb` behind GAME OPTIONS' volume bars), 640 have 1 and 76 have
3. The client drew every one at its own size until now, so the fills
were a pixel in the corner. Where the game sets a rect's picture at run
time (the volume bars' `pic_vol00` to `pic_vol11`), it sets the rect's
last `BINFODSP`; the backing before it stays. Such a picture goes by the byte
too. Until 2026-12-27 the port stretched it over its rect (QA 339): a leader's
98 by 98 portrait hid two sides of its white frame, a 32 by 32 emblem the black
round it in its box of 42, and the SitRep's 36 by 36 icons were 40 wide.

## Choose player race

`ChooseRace_Screen` (and `ChooseRaceMP_Screen` in a network game, chosen
by the flag at `[0x9d8d94]+0x58` `+0x12d0`) is built by `0x4276d0`:

* Eight species buttons, `Specie0R` to `Specie7R`, in the order of the
  rules' `UISpecies` (HUMANOID, CYBERNETIK, SAURIAN, ICHTHYTOSIAN,
  ETHEREAN, GEODIC, INSECTA, HARVESTER). Each button's `CALBKI32` value
  is its species number in the rules (0, 3, 7, 4, 1, 2, 6, 5), and the
  one matching the race picked is drawn pressed. The pictures,
  `but_species` and `but_species_end`, stack four frames (up, lit, down,
  greyed); a name ending `-m` is the picture mirrored.
  A species button only changes whose cards show: the race picked, its
  picture and its name stay until a card is clicked (`0x957860` and
  `0x957862` keep it; `0x424948` draws a card down only if it is that
  one). The line `ConLineR` hangs only from the button that is down.
* Three race cards, `RaceCh0R` to `RaceCh2R` (`CALBKI32` values 0 to 2,
  pictures `but_racebox01` and `02`), one for each race of the species;
  a card whose `RACE{species}_{race}` string is missing has its texts
  hidden and its button switched off (`0x424948`, bit 0 of `+0x20`): the
  empty box still shows, does not light and takes no press (seen in the
  running original; the port's `View::idle`). Each card's name goes in its
  `RaceNmeR`, on a white bar, and its traits in `RceStatR`.
* The traits (`0x423420`): `RacePicks` in `racemodifiers.txt` lists the
  attribute tables (`TableSelect`) with their labels (`kUnicode`, a
  display string key such as `Diplomac`). In each table, a race's row
  marks its own trait with `R`; the column's `kUnicode` row names the
  level (`Superior`). Each makes a line `CHRSTATF`, "%raceMod%:
  %modLevel%/p/p", in the tables' order, so a blank line falls between
  traits (28 pixels apart in the original's own screen). Columns marked `0` (the race's other
  default picks) are not listed. `moo3_data::rules::race::traits` reads
  them.
* The race picked (`0x424c60`): its portrait in `RacePicR` (the table at
  `0x8f3570` names them in alphabetical order, `pic_cynoid` to
  `pic_trilarian`, indexed by `0x6cb270`'s species and race number), its
  name (`RACE{s}_{r}`) and how to say it (`RACE{s}P{r}`) in the two texts
  of the `RaceNmeR` on it, and its description (`RACE{s}D{r}` in
  `wsRaceDesc.txt`) in the scrolling list `RDescLst`.
* The empire name box (`PlyrNmeT` in code), the player flag list
  (`PFlagLst`, `pflag_%02d_cr`, as many as `[0x9d8d94]+0xdc`), and MAIN
  MENU, CUSTOMIZE (the race picks screen, `0x426da0`) and CHOOSE RACE.
* The colour button opens `PlayerColor_Menu` (`0x4256c0`). `AUTOPOS` hangs
  its top right corner from the button's bottom right; the swatches are
  24 by 24, 25 apart, 9.5 in from the menu's edge, each with a black line a
  pixel wide, and the current colour has no mark. A press off the menu
  (either button) closes it as the button goes down (`0x425520`, `0x425550`),
  not as it is let go, and still does what it does on
  what is under it, so a second press on the colour button closes the menu
  and opens it again. The flags' box is a still picture while the menu is
  up (`0x708ec0`, `0x709270`), so a press on a flag only closes the menu.

CHOOSE RACE goes on to START NEW GAME (below) in a single-player game
or for a network game's host (`0x4244c0`: the flag at `+0x12d0` clear,
or the player number at `+0x28` is 1); a guest's choice is sent to the
host (`0x4eaf70`, with the empire name) and the screen shows `waitBuld`
until the game is built. In the port the host's LAUNCH sends everyone
there (`ChooseRace` message), and a guest waits on the setup screen.
The port offers every
race as a race choice: a choice below 8 is the
first race of species group `choice` (as before), and each further 8 the
group's next race (`moo3_sim::empire::race_choice`), so earlier games
and saves keep their races. The screen is `moo3_client::choose_race`.
CUSTOMIZE opens RACE PICKS (below), on the network screen too: there
CONFIRM sends the race and its picks to the host (`LobbyChoice.picks`,
kept in the seat's `Slot.picks` and passed into the game start).

## Scroll bars

A scrolling box is a rect with an `SCRRHOOK` naming its list (`RDescLst`,
`PFlagLst`, `PDescLst`); inside it sit the bar's two arrows (`TMADJBTN`,
pictures `but_scroll_up`/`dn`/`lt`/`rt`, four stacked frames like a
button's), its track (a `c4iii_1pb` tile between them) and, in the track,
the thumb (`SCRLTHMB`, `pic_scrollthumb_2pb`, laid out 0 long: the game
sizes it). The box cuts its list at its edges. In the port
(`moo3_client::screen`) every `TMADJBTN` draws its first frame; a view's
`thumbs` places a thumb by its own name along its track, and its
`scroll` makes a box scroll its list by pixels ("Lists that scroll by
pixels" below): a text (the race description), or a stack of rows
(`AUTOSTCK`), each row as tall as its wrapped texts. What is in the box is
drawn, cut at its edges, and the thumb set; `screen::scrolled` gives the
box's and the list's heights for the clicks.

**Escape.** In the QA runs of 2026-12-18 (the third, measured one) the
original went back to the main menu on Escape from all six front screens
it opens: CHOOSE PLAYER RACE (from NEW GAME or QUICK GAME), LOAD GAME,
OPTIONS, CREDITS and MULTI-PLAYER SETUP. The port does too; checked by
hand on its window (the QA tool's key presses did not reach the port's
window). The menus' state is `0x4bd870`, where Escape presses the first
CANCEL there is; the network screen's `0x4eef70` presses `btnBack`. On the
main menu, which has none, Escape does nothing (9.22).

## Save and load lists

SAVE GAME and LOAD GAME (`LoadSave.dat`) list their saves in `GListRct`, 587 by
176, whose bar's thumb is `GListShk`. The row builder (`0x44a160`) stacks one
`LoadSave_SaveGameEntry` (572 by 30: `NameRect`, `TurnRect`, `RaceRect`) for each
save with no gap, so five whole rows show and most of a sixth. The picked row is
lit across and the arrows are greyed while every row fits.

As the original's pictures have them (QA, 2026-12-24): the player's own saves by
name, capitals before small letters, then the autosaves (`0x4b0ba0`), named
without their folder; the race as the save's header names it (Klackon), the
player being the header's first. Nothing is picked as a panel opens, not even
the save whose name SAVE GAME suggests. DELETE GAME (DELETE PLAN) and LOAD are
grey until something is (`0x44a480`, `0x44a620`); SAVE greys once its name is
rubbed out (`0x44a050`). A click only lights a row; a double click loads it, or
puts its name in the name box. The whole
screen behind, the bars at the top and the bottom too, shows at a quarter of its
light (`0x7092d0` with 12: bit 4 is `0x7770a0(8)`, 8 parts of 32); the
question about deleting darkens everything once more. The same call is made
for the hot key list, the questions to quit and to start another game, the
alarm clock's two boxes and the lost connection's; Options and the race picks
pass 9, whose bit 1 draws nothing. The port also keeps DELETE grey on the original's own saves, and marks
one "(original)" when a save of the port's has the same name.
 The development plans'
panels are the same with `Empire_SavePlanEntry`, a name only. In the port:
`moo3_client::saves::Panel::rows_drawn`.

## Lists that scroll by pixels

**Nothing to scroll.** The bar (`0x706c10`) asks only whether the list is longer than its box. One that fits has
no thumb, and an empty one counts as one that fits (the thumb's length is 0 for a height of 0). Then, with `0x40` in
the flags of its `SCRLTHMB`, the whole bar goes; without it the arrows are greyed. Seen in the original on the saves
of turns 3 and 14:

| Bar | `0x40` | With nothing to scroll |
|---|---|---|
| Personnel's AGENTS IN THE FIELD, LIST OF SPIES and Current Training | no | grey arrows |
| Technology's research items and matrix | no | grey arrows |
| The SitRep, LOAD GAME, Shipyards' parts | no | grey arrows |
| Technology's Selected Item Overview | yes | no bar |
| FOREIGN MATRIX's empires, SHIP DESIGN's information | yes | no bar |

Lists that go by whole lines (`SDYNHOOK`: Planets, FLEETS) grey theirs in the same way. The port does this in one place,
`screen::scroll_box`, also for a box its screen says nothing of (`empty_box`). Until 2027-01-01 such a box, and
Personnel's empty lists, had lit arrows.

`scroll_bar::Bar` is the bar traced for the Senate (`0x706c10`, `0x706950`): an
arrow moves the thumb five pixels, a notch of the wheel 20, the track moves the
list by its box's height, and rows are cut at the box's edges, also where the
list starts a little way into its box: a leader's description starts a pixel
down, and nothing of its sixth line shows below the foot (seen in the original;
the port cut it a pixel too low until 2026-12-28). The list follows
the thumb by its part of its way, so the longer the list the more an arrow
moves it. On the screen a row's place is cut to a whole pixel: a list whose rows
start on one shows 90.1 as 91, and the save list, whose row template starts at 39.5
(`GListTmp`), 155.1 as 155. The port does the same (`Bar::above`; until 2026-12-28 it rounded, except on
CURRENT DESIGNS).

How far the list goes for five pixels of the thumb depends on the bar's track, the rect round the thumb.
The layouts give each its own height: 29 less than the box in most, 28 for HISTORY's graph (down), 27 in a
planet's classifications, the formation window's waiting units and SHIP TASK FORCE, 32 in the encyclopedia and
SHIP DESIGN's two lists and SPECIALS. (`AUTOSIZE` keeps the difference where the box grows, as a Master's
note's does.) With H the box, T the track and L the list, the thumb is `max(T * H / L, 15)` long and the list
is `thumb's place / (T - thumb) * (L - H)` up. Read from the running original's memory after presses of the
down arrow, and equal to this to four places:

| List | H | L | T | After 1 | After 3 |
|---|---|---|---|---|---|
| A Master's note | 168 | 364 | 138 | 13.1884 | 39.5652 |
| Technology's information | 163 | 392 | 134 | 14.6269 | 43.8806 |
| HISTORY's empires | 150 | 200 | 121 | 8.2645 | 24.7934 |
| The SitRep | 401 | 2,525 | 372 | 33.9382 | 101.8145 |
| The encyclopedia's topics | 395 | 3,801 | 363 | 52.3554 | 157.0661 |
| LOAD GAME, 11 saves | 176 | 330 | 147 | 11.2245 | 33.6735 |
| LOAD GAME, 29 saves | 176 | 870 | 147 | 29.5918 | 88.7755 |
| LOAD GAME, 61 saves | 176 | 1,830 | 147 | 62.6515 | 187.9545 |

So an arrow of LOAD GAME moves about a row with 29 saves and two with 61: two games are compared fairly only with
as many saves in both lists. The panel stands on half a pixel (its list at y 221.5) and all of it is cut to the pixel
above (`cut_to_pixels`); the port drew it a pixel low until 2026-12-28.

In the port: `scroll_bar::Fit`, whose track comes from the layout (`Area::track`, `Fit::in_layout`) or from a
figure that a test holds against the layouts. Voross III's REGIONS AND STRUCTURES (KLACKON, turn 200) is 2,263
pixels in a box of 276, whose thumb of 30 has 216 to go: an arrow moves the
list by 46 pixels, a row and a half, and fourteen arrows end in Region 2. A
notch moves it by 184, about six rows, and three by 552, about 18.

The wheel's 20 are the arrow's five times `MouseWheelSensitivity`
(`0x6ed930`), a line of `Moo3Prefs.ini`: `0x41dc40` reads it, 4 when missing,
and `0x4c5272` hands it on as one byte, with no limit; the readme says 1 to 10.
No screen sets it. The port reads and keeps the same line in its
`Settings.ini` (`Options::wheel`, `scroll_bar::notch`), and the map's zoom
takes it too.

Every list with an `SCRRHOOK` goes this way, and all the port shows with a
bar now do: the planet screen's lists and texts, RACE PICKS, CHOOSE RACE, the
new game's blurb, the encyclopedia, the leaders and spies, the Technology
panes, SHIP DESIGN, the treaty matrix, the fleets panel, FORCES, the formation
and SHIP TASK FORCE windows, the network games, HISTORY, Master's notes and
the orbital report, besides the Senate, the save and load panels, the SitRep
and an exchange, which did before. Each keeps a `Bar`; a `Fit` has its box's
height and its rows' together.

The wheel is read once a frame and only its sign counts (`0x706c10`): a turn of
three notches in one frame is one. The port takes one for each turn
the window system reports (`wheel_notch`).

A bar asks only whether the pointer is in its list's box, so every one of these
lists takes the wheel, the text of a Master's note too.

CHOOSE RACE's row of flags is the same bar lying down (`scroll_bar::Across`),
but after an arrow the original takes the thumb's part of the whole track, not
of the way it can go, so the arrows alone never bring the last flag quite into
view; the thumb does.

A list the layout makes with `SDYNHOOK` moves by whole lines instead, and the
layout says how many show: Planets 4, the shipyards' two FLEETS lists 10 and 13, End
Game 3, the Combat Scheduler 4. No line is cut (`0x704d00`). An arrow or a notch
of the wheel, however far it was turned and whatever the setting (it is asked
for and dropped), goes one line (`0x7074f0`, `0x7075a0`), the track a page (`0x707450`), and a dragged thumb gives the line
its place rounds down to and stays where it is (`0x707380`). A new order, view
or filter (`0x4c8760`) keeps the list's place: slot 24 (`0x704fb0`) sets the
first line to 0, but then the thumb (`0x7072d0`) hands its own line back
(`0x704de0`), no further than the new end. The picked line is then brought just
into view, whichever side it is on (`0x705260`). A picked planet that is not
in the new list is let go (`0x4c881b`) and the list keeps its place, no
further than its new end (measured in the running original, 2026-12-28).
The Planets list does so (`scroll_bar::Lines`). The screen makes its list anew each
time it opens and after END TURN (`0x4ccdd0`), so it starts at the top then, or, opened again within a turn,
as far down as shows the picked planet; a turn clears the pick ("Planets screen"). The shipyards' FLEETS lists
still go by `screen::bar_step`, whole lines too, which rounds a dragged thumb
to the nearest line.

The keys go to the list under the pointer (codes `0x105`, `0x107`, `0x100`,
`0x101` in `0x9d90d8`). In a list by pixels Up and Down are a press of an arrow
and Page Up and Page Down a press on the track (`0x706c10`). In a list of whole
lines Page Up and Page Down go a page; Up and Down pick the line before or after
the picked one and bring it into view (`0x705590`, `0x705520`), or scroll a line
while none is picked (`0x7075a0`). The port does so in the lists the wheel turns
(`list_key`). No line of End Game's list is ever picked (`+0x80` starts at -1,
`0x704b3d`, and nothing found sets it), so there they scroll. The Combat
Scheduler's list starts with its first row picked (`0x47fd57`), so there they
move the outline; the row SYSTEM VIEW and the rest go by (`0x958710`) is still
the one pressed last, as nothing tells it. Read in the code, not watched.

In an exchange's lists a name that takes two lines makes its row 36 pixels
high, not 16: a text of more than one line asks for a line more (`0x72bb00`).

## Race picks (CUSTOMIZE)

`RacePicks_Screen` (in `ChooseRace.dat`) is built by `0x426da0` over
`pic_introbkgd`; `0x423940` first reads, for the race being changed,
everything in `racemodifiers.txt` it needs:

* `RacePickPoints`: the race's `RemainingPoints`, the points to spend (0
  for every shipped race). Its rows give the UI species number where the
  pick tables give the species (`MEKLAR 1 0` here, `MEKLAR 3 0` in the
  tables), so through `0x6cb270` each row names another race; with every
  row 0 it makes no difference.
* `RacePicks`: the picks in order, each a table (`TableSelect`), its
  label (`kUnicode`, e.g. `Bioharve`) and `Radio` (take one) or
  `Checkbox` (take any; only the special attributes). `RaceAptitude` and
  `RaceEconomics` follow the table's end and are not read.
* In each pick table, after `Species` and `Race`, one column per option:
  its name and description keys (`kUnicode`, `kUnicodD`), its modifiers,
  and what it costs the race on the race's row. `X` is an option the race
  cannot take (-9999), `R` (the race's marked trait) and anything else
  not a number cost 0. The `Custom` row is no race's.

A one-of pick starts on its option costing 0 (the last such, though
RESET ALL PICKS, `0x426a90`, takes the first; every shipped race has one
each); the special attributes start with every option costing 0 taken.
`0x4258c0` lists the picks in `PicksLst` (`racePick: pickOption`, cost
in `PckPntsT`) and puts the points left, the race's points less the
costs, in `PcksTotT`; CONFIRM is enabled only while that is not below 0
and the empire has a name. Clicking a pick in `RPcksLst` (`0x426650`)
fills `PckOptsR` from `RacePicks_RadioGroup_Rect` (`RBtnR001`-`004`) or
`RacePicks_Checkboxes_Rect` (`CboxR000`-`004`) and the descriptions in
`PDescLst` (`OptDtlR%d`: `OptNameT`, `OptDescT`). It makes each of those rows
its name's 18 pixels and what its description asks for, a line more when that
wraps (slot `0x90`, `0x72bb00`), and the list the sum (`0x42694a`, `0x4269a0`).
The list's bar shows only when that is more than the box's 195 (`0x40` in the
thumb's flags, `0x706c10`): Bioharvesting comes to 204 and has one. The port
counted the lines without the one more and so found that all fitted; it now
sizes the rows the same (`View::flowed`) and moves them five pixels a step.
CONFIRM (`0x426bc0`)
keeps the picks for the player (`0x424280`) and goes on as CHOOSE RACE's
does. BACK TO CHOOSE RACE is `0x426a20`.

The picks' modifiers replace the race's default ones. Some are not
plain modifiers: `_GSeries` sets the government series, `_Senate` the
Orion Senate start (0 either, 1 not a member, 2 a member), `_PMine` and
`_BioD` the homeworld's minerals and biodiversity.

The port reads these as `moo3_data::rules::race::picks`. An empire setup
may carry picks (one number per pick table: the option, or the special
attributes as bits); `RaceRules::customised` checks them against the
race's points and makes the race over with the options' modifiers, its
creativity from `RaceCreativity`, the series from `_GSeries` and the
start from `_Senate`. A new game keeps such races in its race rules, one
per empire (`RaceRules::race_for`); picks the race may not have are
ignored. `_PMine` and `_BioD` set the homeworld's minerals and biodiversity
in place of its template's (plan 9.7; a race nobody customised has neither,
`0x6cb3a0`). The game start message and saves (version 5) carry
the picks.

The screen is `moo3_client::race_picks`: `Book` holds the picks with
their display strings (on `choose_race::Races`), `Screen` the race, the
picks, the selected pick, both lists' scroll and the name. Both lists
draw their row template (`RPickTmp`, found by its parent with
`screen::child_named`) once per row (`Screen::rows`,
`screen::lay_out_node_at`), the pick list lighting the selected pick's
row with the template's `c4white_semi`. The option panel is the radio or
check box layout laid at `PckOptsR` (`Screen::panel`): an option's name
and cost in its two texts, no cost for one the race cannot take, which
does nothing when clicked; hidden radio buttons draw no frame. The
lists scroll with the arrows at their right edge. CONFIRM (or Enter)
goes on to START NEW GAME only with no points overspent and a name; the
picks are kept for that race choice (`Hud.race_picks`) and go into the
player's empire setup. CHOOSE RACE without CUSTOMIZE drops them. The
original greys CONFIRM and the options a race cannot take; the port
draws them as they are.

## Start new game

`NewGame` (`NewGameOptions.dat`) is built by `0x454710` over
`pic_newgamebkgd`. Rects are found by two four-character halves
(`'ngoR'` and `'DDGa'` make `ngoRDDGa`), so the names are not strings in
`moo3.exe`. What it sets lives in three arrays, filled by `0x453a20` from
the game's settings and then from `quickgame.dat` (the last game's), and
written back by `0x4538b0`:

* Four counters at `0x9584b4` (spinner `ngoRSpin`, arrows `_btleft` and
  `_btright`, value `ngoRTxSp`; `0x453e60` steps and clamps them between
  `0x453c40` and `0x453c70`): computer players (`ngoRSpCP`, 1 to 16,
  `0x9c712c`, 8 when nothing was saved), minutes per game turn
  (`ngoRSpGT`, 1 to 20, `0x9c7124`), combats allowed per turn
  (`ngoRSpCA`, 0 to 10, `0x97a038`, 5) and minutes per space combat
  (`ngoRSpCT`, 1 to 10, `0x97a030` in seconds, 10; the 5 in the code is
  only for a stored -1).
* Five lists at `0x9584c4` (`DDMENUTX`, items from the string lists named
  at `0x8f9abc`, counts at `0x8f9ab4`; `0x453cb0` fills them,
  `0x454050` keeps the pick): random events (`ngoRDDEG`, `NGREF`, 3,
  `0x9c711b`, Normal), difficulty (`ngoRDDDi`, `NGDIF`, 4, `0x9c7100`,
  Easy), galaxy (`ngoRDDGa`, `NGSIZ`, 7), star lanes (`ngoRDDSL`,
  `NGSTL`, 7) and specials (`ngoRDDSp`, `NGSPE`, 3, `0x9c7119`, Fewer).
  The galaxy and lanes are kept as the rules' keys: `0x9c7108` and
  `0x9c710c` spell `NGDD01b` and the letter `A` plus the pick (the
  galaxy shape), `0x9c7110` and `0x9c7114` `NGDD03b` and a letter (the
  lanes, which the rules list as `H` to `N`).
* Six flags at `0x9584d8` (check boxes `SMVALBTN` with `but_checkbox`:
  off, on, then greyed; `0x454140`): no space combat limit (`0x97a030` of
  -1), no game turn limit (`ngoRChUG`, `0x9c7128`), unlimited combats
  (`ngoRChUC`, `0x97a038` of -1), the senate win (`ngoRChVO`,
  `0x9c7120`), unused (the sole superpower line, `ngoRChVS`, has no box:
  conquest always wins) and the five X's win (`ngoRChVX`, `0x9c7122`).
* The race panel (`ngoRRace`): the portrait (`ngoRRaPi`), the
  description (`ngoRRPDe`), "Chosen Race: %value%" (`ngoRChoR`) and CHANGE
  RACE (`ngoRBChR`, `0x4544f0`, back to CHOOSE PLAYER RACE).
* BACK TO MAIN MENU (`ngoRBMMu`, `0x454290`) and START GAME (`ngoRBStG`,
  `0x454450`: in a single-player game `0x454c40` writes `quickgame.dat`,
  then `0x4542f0` starts). In single player `AutoRunR` ("Auto-run to
  turn:", with an unnamed four-digit box at `AutoRunR//@4,5`) runs the game
  by itself to that turn; in a network game it is hidden. `0x454450`
  reads the box into `0x9d942c` (0 when the box is empty or in a network
  game, `0x731180`), and `0x4542f0` sets `0x97a0fc` when it is not 0.
  Starting the game with `0x97a0fc` set makes the local player's type 3
  (`0x4aab60`), the computer's. The turn is also kept in `quickgame.dat`; the
  port remembers it as `NumTrnsT` in `NewGame.ini`.

**Auto-run's turns** (read from the code 2026-12-25). The computer's
orders for the local empire are made as each turn opens (`0x4d0140`,
`0x654780`), those of the other computers after END TURN (`0x4ac3c0`). An
order the person gives while the type is 3 is carried out and logged like any
other (`0x6faf70` does not look at the type), and the turn takes the log of
every slot in use (`0x4a6480`). So:

* **The empire is the computer's from before the galaxy is made** (`0x4aab60` runs
  first in `0x4c62d0`). So it gets a computer's own ship designs (`0x672d40`, every
  type but 2), and `0x6242e0` forms no starting task forces for it (type 2 alone).
* **Turn 1** waits for the person's END TURN, and their orders count, on top of
  the computer's. `tGameStatePlayingGame` slot 5 (`0x4d0440`) ends turns by
  itself from turn 2, while the turn counter (`+0xa`) is below `0x9d942c`.
* **At the auto-run turn** (never before turn 2) the computer has made its
  orders once more. Slot 5 clears `0x9d942c` and `0x97a0fc`, gives order 100,
  which makes the type a person's as the turn's orders are carried out
  (`0x61cda0`), and calls `0x624460`: order 73 with mission -1 for every task force
  but those sent to settle. The person plays that turn on top.
* **A save** made meanwhile loads with auto-run off and the empire the person's
  (`0x449690`, `0x4ac6c0`).
* **Ctrl+2** while a turn is processed (`0x4d22e0`, the 2 above the letters, in
  `tGameStateProcessGameTurn` alone) sets `0x9eba3e`. Slot 5 then makes the turn
  that opens the auto-run turn, and the above follows: the person plays it. The turn
  being processed goes on to its end. In the port (`Session::stop_auto_run`) the key
  is also taken between two of the computer's turns.
* **The budget of the turn the person is back for** is set in every case: the
  opening runs the AI player before order 100, and after a load the type is a
  person's before the opening. The port opens a loaded turn for the person as
  `SetController` is carried out (`GameState::open_turn_for`; see
  [`auto-run-stop-losses.md`](../plans/auto-run-stop-losses.md)).

**Which orders** (every order of a new Human game recorded at `0x6faf70` in the running
original, 2026-12-29, auto-run to turn 3 and none):

| Turn | Type | Orders for the person's empire, by kind |
|---|---|---|
| 1, auto-run | 3 | 4, 36, 62, 61, 6, 20, 22, 59, 60, 46, 47, 55, 73, 64, 95, 58, 57, 93, 19, 94: the kinds a computer empire gives. The scouts are formed and sent (55, 73, 64, 95) |
| 1, none | 2 | 4, 62, 61, 6, 20, 59, 60, 46, 47, 55 three times (the starting task forces), 58, 57, 93, 19, 94: no war footing or oppression (22), no 36, nothing sent |
| 3, auto-run | 3 | all a computer gives, then 100, then 73 for each task force |
| 4, after it | 2 | the advisers' alone: 4, 62, 61, 6, 20, 59, 60, 93, 19 |

The autosave of turn 1 is made before the opening's orders: it holds no task force and
three free ships. A save made by hand later is the same but for one byte, whatever was
ordered since (seen 2026-12-29, bug 217), so a game loaded from it has the advisers' orders alone.

**The port** does the same (protocol 90). `menu_game` makes the player's empire the
computer's when auto-run is on, and it stays so until the auto-run turn. On turn 1
and on that turn the system order `Command::ShareTurn` lets the person's orders
follow the computer's, in one numbering of designs and task forces, and says who has
the empire then; `Session` shows the computer's orders carried out from the moment the
turn opens (`GameState::opened_by_computer`). `Command::EndDuties` is the first of the
person's on the auto-run turn. An autosave leaves the orders out, and one of these turns
loaded from it has the advisers' alone. A save made by hand keeps a `ShareTurn` ahead of the
waiting orders, so the computer's stand when it loads, as the player's own do: the
original forgets both. Games begun before play on with
`Command::HandOver`, as they were.

**The turn timer.** Minutes per game turn (`0x9c7124`, 10 by
`0x4c2a70`) apply unless "no game turn limit" (`0x9c7128`) is ticked, in
single player as well as network games. Each turn's opening
(`tGameStatePlayingGame` slot 3, `0x4d0140`) sets the deadline
`0x9d8358` to the microsecond counter (`0x61a820`) plus the minutes
times 60e6 (`0x905348`), or 0 without a limit; slot 5 (`0x4d0440`) ends
the turn through `0x44f920`, as TURN does, once the counter passes it.
Loading a game sets the limit off unless it is a network game
(`0x4bdbd1`, game `+0x12d0`; listed in `original-bugs.md`). Ending a
timed turn also reports how much of the time was used (`0x6b4260`, the
"time value of money"; see `economy-turn.md`, debt interest).

The time display (`TimeDspR`, text `TimeValu`) shows one of four ways,
a click stepping to the next (`0x44f7d0`; three ways without a timer):
`TIMEDSP0` "TURN: %turnNumber%", `TIMEDSP1` "GC: %galCycle:0.1%" (the
game's `+0x28` times the turn; 1.5 a turn as seen), `TIMEDSP2` "TIME:
%currentTime%" (the local time, `%2d:%02d %s` with AM or PM; twelve is
taken off only above 12) and `TIMEDSP3` "TIMER: %timeLeft%" (minutes and
seconds left, `0x4516b0`). The port: `Settings::turn_timer` (START NEW
GAME's counter and box; `None` from `Settings::new`), the client's
`tick_turn_clock` (ends the turn when the time is up, not during
auto-run or while a network turn is out), `main_screen::time_text`,
`next_time_way` and `Hud.time_way`; the local time comes from the `jiff`
crate.

The settings are reset by `0x4c2a70` (difficulty 0, 8 computer players,
events 1, both victory flags on, a limit on the turns). The same menu state
(`0x4bdab0`) then turns the limit off for single player (`0x4bdbe0`) and on
for a network game (`0x4bdbd1`). The combats come from the options file, where
nothing saved means -1 for how many (`0x41dd4f`, which the screen shows as 5
with "Unlimited Combats" ticked) and 600 seconds each (`0x41dcbc`). So a fresh
install shows both boxes ticked, 10 minutes a combat and auto-run 0, as seen
(`../parity/observed-original.md`); `Choices::default` had the boxes clear, 5
minutes and an empty auto-run box until 2026-12-25. The port remembers the last
single-player game's choices in its own `NewGame.ini` (`new_game::path`,
`Choices::load` and `save`), one `key=value` line each keyed by the
screen's rect names; it neither reads nor writes the original's
`quickgame.dat`, which also holds the race and its picks. The screen is `moo3_client::new_game`;
the port draws the check boxes (`View.checks`) and names the counters'
texts by the spinner above them (`ngoRSpCP//ngoRTxSp@4,0`: a text key can
now name any rect above it with `//`).

## Planets screen lines (QA v4)

The original fills each line of the planets list from the template
`PlanStat2` (716 by 79, root `PlanStat`); lines sit 77 apart, so one
line's bottom border is the next one's top. `0x4c9030` builds a line:

* **Name block** (`0x4c9910`): the planet's name and size; its picture,
  a ball drawn from the planet's small map (next section); the ring round it,
  `pic_planetringsm_NN` (`0x4c90c0`, `0x4c9120`: the planet's value over 50,
  none on an empty planet; "The value rings" below); the habitability arrow `plsHBInd` on the
  bar `pic_habindicator`, at y -3, 1, 7, 16, 26, 35 or 44 for climate
  classes 0-1, 2, ... 7 (`0x4c8f70`); and the colony ship, outpost ship
  and migration marks (`0x4c9180`).
* **The value rings.** The planets list's ring (`0x4c9164`) and the planet
  screen's (`0x572dbc`) both ask planet slot `0x45c` (`0x6a6cd0`), which only
  reads `+0x168`: the planet's value ([`ai.md`](ai.md), "The planet's value")
  as the last planet turn (`0x699100`) left it. Nothing is worked out for the
  picture and no scan is asked. A planet nobody owns has no planet turn, so one
  that lost its owner keeps its last value (Alzirr I on the turn-200 KLACKON
  save: 51, one twentieth), and natives have 0, a white ring. The blue share is
  the value over 1000 cut to twentieths, not how full the planet is. No other
  code uses either set of pictures. In the port `planet_value::kept_value`
  (`classes::Standing::worth`, read from the original's saves too).
* **Who it is to the viewer** (`0x4c9340`): 0 the viewer's, 1 another
  empire's, 2 no one's with the viewer's people on it, 3 no one's with
  people, 4 empty.
* **Middle column** (`0x4c9e70`): status 0 lays `PlStInha` in it (food,
  minerals, industry, research, the AU line, and `0x4c9a70`'s
  "Unrest: n" with `ico_plnts_stable` / `_unrest` / `_revolt` for
  states 0, 1-3, 4-5); the rest lay `PlStUnin`: Gravity (`PlGrv`,
  coloured by the race's gravity factor: green from 0.9, yellow from
  0.7, else red, `0x4c9cd0`), Fertility (`PLFRT`) and Minerals
  (`MINER`).
* **Holder** (`0x4ca400`): "Controlled by:" and the empire's name for
  statuses 0-1, "Uncontrolled" for the rest; then the species line and
  "n% of population".
* **Details** (`0x4cbc60`, `0x4cbb20`): the viewer's planets show the
  DETAILS choice, in the order Build Queue, Special, Economic,
  Classification, Military (templates `PlanStat_Det_*`); everyone
  else's show Special (`0x4ca660`: two specials' names). The heading
  is always `PLSRPOPU`, "Population : current / max", the most being
  what the planet holds for the viewer's race.

`PlanSelBig` highlights the picked line: `pic_bluehighlight_1pb`, itself 40%
solid, at full strength, so (41, 81, 99) over black. `0x705590` puts it at the
line's place. In a picture of the original it lies under what the line shows:
the bar, the words and the white lines keep their colours.

The holder column's species and race words, the list's own order, the
money line and Shipyard Capacity are ported since; see "Planets list's
order and words (QA round 15)".

**Clicks on the lines** (`0x4c8930`, `0x4c8a00`). A press anywhere on a line
picks it, whoever owns the planet; on the picked line it picks it again and
does no more. A double click (two releases on it under 0.5 s apart,
`0x7336d0`) on the player's own planet opens its screen; on others' and free
ones it does nothing. With LOCATION showing a double click on any planet closes
the tab instead, and the map goes to its star at the nearest zoom and picks it
(`0x8f8db8`, `0x570b70`, `0x570a70`), not at all if it is picked already, and
only once the star system screen is gone (`0x451b39`). LOCATION and the picked
line stay for the next opening. A right click does nothing.
In the port two presses are timed by Windows' stamps, not as they are seen
(`double_click.rs`): one made during a slow picture is seen only after it.

**Food and minerals colours** (`0x4c9e70`; planet slots `0x400`, `0x404`,
`0x408` for food and `0x40c`, `0x410`, `0x414` for minerals: `0x6a2320`,
`0x6a23e0`, `0x6a24a0`, `0x6a2500`, `0x6a25c0`, `0x6a2680`). With v = the
good's balance after sharing + what the people need + what industry wants:

* v below what the planet makes: green, it gave some away;
* v above it: yellow, it was given some;
* the same: white with a balance of 0 or more (`0x6f4530` is "at least"),
  red below, short with nothing shared.

So the colour is about sharing, not about need: Achird III makes 3 food,
far under its need, and is yellow because others feed it; its 905 minerals
are white because none moved. The figures are rounded (`0x6f3b50`).

Ported as `main_screen::goods_colour`.

Classification (`0x4cb8f0`) is `PLSDCLA1` and `PLSDCLA2` with the planet's two
classes. Military (`0x4cb5b0`) is the kinds of bases the planet has
(`PLSDMMIS`, `PLSDMBEA`, `PLSDMFIG` with ", " between, else `PLSDMNOB`), its
orbital ships (`PLSDMORB`, planet slot `0x274`) and the viewer's ground units
(`PLSDMGRU`). None has a dash before it. Ported (9.65).

### The AU, Unrest and Build Queue lines (plan 9.65)

* **AU** (`0x4c9e70`) is planet slot 33 (`0x420c30`), planet `+0x30`: the
  tax income that came to the planet last turn (`Budget::income`), not the
  AU its economy made (`Ledger::au`, colony ledger `+0x68`), which the port
  showed before. The line is cyan when slot 184 (`0x6995a0`) is not 0: the
  planet sends a gift to the empire (`Budget::transfer`).
* **Unrest** (`0x4c9a70`) is slot 179 (`0x699a20`): the highest of the
  regions' unrest, starting from 0, rounded. The port showed their mean.
* **Build Queue** (`0x4ca950`): both lines are `PLSRBLDQ` with the first
  item's name (`0x665270`: a design's, a ground unit's or a building's,
  and ` x n` for more than one) and its turns, or `PLSRBQME` / `PLSRBQPE`
  for an empty queue. The turns come from slot 198 (`0x69b570`): the
  categories' money (slot `0x3f4`), what it buys (`0x69a2f0`, `0x69b930`)
  and `0x6651a0`, the greater of what the points take and what the item
  must still wait. They are 0 when the category has no money, and
  2147483647 when its money buys no point. The military line is cyan when
  the queue repeats (`+0x18`).
* **Where 2147483647 shows** (bug 235): `0x6651a0` tests its points before it divides and
  returns `0x7fffffff` for none. Nothing on the way asks whether anyone lives on the planet: with
  industry (colony `+0x130`, `0x699570`) under 1, `0x6a12a0` sells no point for any money, and
  `0x69b9c0` has none to share. Slot 198 gives 0 early only when both categories have no money.
  Every place that shows a build time:

  | Place | Code | No money for it | Money, but no points |
  |---|---|---|---|
  | Planets list, Build Queue | `0x4ca950`, slot 198 | 0 | 2147483647 (`%lld`, `0x737c40`) |
  | Planet screen, BUILD QUEUES | `0x577250`, slot 198 | no text | no text (`0x5772f8`: `0x7fffffff` and up) |
  | Improvements under way | `0x581330`, slot `0x320` (`0x69b7e0`) | 0 | the sum so far: 2147483647, then 4294967294 (32 bits, unsigned) |
  | An area asked for in a region | `0x580ff0`, slot `0x31c` (`0x69b660`) | no text (`0x5811b5`) | the same sum, signed: 2147483647, then -2 |

  Improvements: the money is the slider's whole AU (`0x958fb4`, filled from slot `0x3f4` at
  `0x572c50`). PLANETARY's block (`0x5815e0`, at `0x5829e1`) gives `0x581330` every queued one but
  the areas 1 to 7, and nothing drops a row for its turns; an area's turns show while its place is
  queued (`0x581179`). The table holds the queue's first four; what the original shows past them
  (by the code 0 for a building, -1 for an area) the port does not copy.

  The port does all four in Original games (`queue_turns`, `build_queues`, `turns_said`). In 1.3
  the last two say "-- turns" in both cases.

At turn 200 of the KLACKON game the four Achird planets show the
original's AU (11838, 1582, 10447, 1795) and unrest (0). Achird
II's Mass Synthesizer says 1 turn, as the original's: a queue asks for no
more points than it has money for (`economy-turn.md`, "Money for the build
queues").

The arrows at the lines' ends all share `0x4ca4e0`, which sets `0x90fb78` and
opens the planet's screen as from the list (`0x5714e0`); that presses its own
button for the number. `PLANET_JUMPS` in the port.

| Hook | Number | Opens |
|---|---|---|
| `ToMiltQB`, `ToPlntQB` (Build Queue) | 1, 2 | The larger ECONOMICS and the military or planetary build list. They move nothing in a queue |
| `ToPEconB` (Economic) | 4 | The larger ECONOMICS |
| `ToPMiltB` (Military) | 5 | MILITARY INFO, on GROUND or SPACE as the planet's screen always picks |
| `ToClassB` (Classification) | 6 | CLASSIFICATIONS |
| `ToPInfrB` | 0 | Structures; no layout has this arrow, so it is dead in the original too |

### Last turn's ledger from a save (plan 9.65)

The import reads the treasury at the start of the cycle (empire `+0x148`)
and the gifts from planets (`+0x330`), so the LEDGER tab of a game just
loaded shows the original's figures.

The LEDGER tab's NET SURPLUS/DEFICIT counts the gifts; the top bar's
estimate does not. Empire slot `0x468` (`0x678030`) is the income `0x678050`
less the expenses `0x678120`, and `0x678050` never reads `+0x330`. In the
original at turn 200 the ledger's net is 31,331 with gifts of 21,744 and
the bar shows (+9.6k); at turn 201, 33,466, 24,347 and (+9.1k). The
computers' finance adviser reads the same slot, and the port's has the
same terms.

## Technology screen's RESEARCH tab (QA v4)

`0x458de7` fills `Technology_Research_Panel` (also inside
`Technology_screen`):

* **School lines.** One copy of `SchlFndR` (284 by 25) per school, stacked
  in `SchoolsR` 3 apart (`AUTOSTCK` 0,0,3), in the order of the empire's
  school map, the same map order the sim keeps
  (`research::map_key`: Economics & Business, Mathematics & Computers,
  Energy, Biological Sciences, Physical Sciences, Social Arts & Science). Each
  line has the name (`SchlNmeT` in `SchlNmeR@0,0`), the funding slider
  (`FndLvThm`, the `pic_percentarrow` marker over a green bar, with
  `AdjustDn` / `AdjustUp` arrows calling `0x458440`; see "Slider bars"),
  the lock
  (`FndLockB`, `but_lock`, calling `0x458560`; ticked when the school's
  byte `+8` bit 0 is set), the per cent (`FndPercT`) and a level
  (`SchlLevT` in the second `SchlNmeR`, at 261,0). The level loop walks the
  empire's fields and keeps the level of each one in the school, so the
  line shows the last such field's level. `but_lock` stacks six frames of
  18 (off, on, their lit and greyed frames), not the four most check boxes
  have.
* **Upcoming possibilities.** Three `UpPossb%d` boxes, of which the original
  fills two at most (see "What the list holds" below), each a
  technology's small picture (`TechIcnR`) and name. The pictures are the
  `TechApplications` sheet's `IconName` column in `Graphics/UI/Tech`: the
  big one 130 by 82, the small one `<name>_SM` 32 by 32 (`Wonder-SM`, 28
  square, for the wonders).
* **Information pane.** A picked possibility shows its big picture in
  `TechImgR`, its name in the heading and its description in `InfoTxtR`.
  The pane (`UpInfLst`) scrolls a row at a time. Picking a school presses its
  first possibility, so the pane starts at the top again.
* **Selected Item Overview.** The picked research item's big picture
  (`ItemImgR`), name (`ItemNmeR`) and description (`OvervLst`). Filling
  the list (`0x459463`) presses its first row, so the overview shows the
  first item until another is picked (QA v14: the port's stayed empty).
  The row's handler (`0x4588f0`) writes the description, then, when the
  project had news this turn, `TCHPRJST` ("Project status:") and a line
  of `TCHEV` (Visible, Prototype available, Project available, Project
  started, Overrun, Positive overrun, Sabotaged, Completed) for each; it
  lengthens the text's rect to the words and sets the scroll bar. It goes
  through the empire's list for that technology (`+0x41c`) from the newest
  on and stops at the first event of another turn than the last
  (`0x458b40`). A save keeps the lists (`NOSYNCSV`, `0x55df50`), each from
  the oldest on, so a game just loaded shows them too: the turn-15 save's
  first item reads "Project available". No save at hand holds a "Project
  started". All ported; the port takes the lists from the save until a turn
  is played (`main_screen::SavedEvents`), and from the turn's reports after.
* The `TECHNOLOGY` title sits on the pale `pic_titlebar`, so it is in dark
  words as on every screen title.

**Order and first pick (QA v10).** The school map's keys are the ids
right-aligned in eight bytes, compared (`0x45bd30`, `0x45bf70`) as two
32-bit numbers, high one first, so the last letter counts most. The
saves keep that map in its order: `TECHNOSV` lists the areas EB, MC,
EN, BS, PS, SS and the fields SocSc, BioSc, Energ, MthCm, Const, Ecnmy
(read from `longrun/AutoSave_00080.gam`). So the RESEARCH tab lists
Economics & Business, Mathematics & Computers, Energy, Biological
Sciences, Physical Sciences, Social Arts & Science. After the lines
`0x458de7` presses the first one; a school press (`0x457a00`) fills
UPCOMING POSSIBILITIES (`0x55be80` with allowance 5 and status 1: shown,
with a project not yet complete, needing a field of the school) and
presses the first, whose press (`0x458680`) puts its big picture
(`TechAImg`), name (`TCHINFOR`) and description (`InfoTxtT`) in the
information pane; with none the pane is cleared. The port lists the
lines in that order (`main_screen::school_order`), picks the first line
when the screen opens, and shows a school's first possibility until
another is picked. The rules keep the same order
(`research::map_key`).

**What the list holds (7.14).** The school press asks `0x55be80` for the
technologies at status 1 with an allowance of 5. It walks the technology map
in its key order and adds each one at the end of a list, so the list is in key
order too: ids compared from the last letter back, as for the schools (every
save read keeps its technologies in that order). Of those the press takes, in
turn, each one that

* has no `HIDETHIS` among its sort tags (`+0x44`/`+0x48`, `0x457cd3` to
  `0x457d06`), and
* has a field of the school in the empire's own requirement list, in any
  place, not only first (`0x5599a0`, `0x457d40` to `0x457d78`),

and stops after **two** (`0x457ebe`), though it clears three boxes
(`0x457b5c`). `0x55b800` also gives 2 (open) for a technology on the empire's
list at `+0x34` (`0x55d5a0` puts it there when an artifact gives it); its
project is then at 2 as well, so the port needs no list of its own.
The port took the first three in an order that put the last four letters
first but read them forwards (mended since), and looked for
`HIDETHIS` in the id. On the turn-200 KLACKON save the original's rules give
all six lists as its screen shows them (`main_screen::upcoming`).

The port draws the school lines from `SchlFndR` (`Hud::school_lines`):
the name picks the school, the arrows move its slider a point and the others
make room; the orders (57) go out as the screen closes (research.md, "The
RESEARCH tab's sliders").
The lock shows the empire's lock; no order sets one (see research.md), so
clicking it does nothing yet.

## Technology screen's MATRIX tab (QA v5)

`0x45b72c` wires the six school buttons (`School%dB`) to `0x45a4c0` and
presses button 0 (Economics) unless a school was asked for. Button `n`
shows the school at `0x8fa990 + 8n`, in the `TechSchools` sheet's order
(EB, EN, BS, MC, PS, SS); on screen they sit Economics, Mathematics,
Energy, Biology, Physical, Social. `0x45a4c0`:

* moves `FieldBar` (the white tick) under the pressed button and presses
  it;
* finds the school's highest level among its technologies (at most 50)
  and, for every level from 0 up, lays out `Technology_MatrixLevel_Template`
  rows (`0x459f40`) of up to three of the technologies needing that level,
  or one empty row when none does. A row's `LevelTxt` is `TCHLEVLF`
  (`L%levelNum%`). Each `TechApp%d` box has the technology's name, its
  small picture, `ResearcR` ("Researching", red arrows) only while it is
  being researched (state 2), `GhostedR` (`c4white_semi`) while it is only
  visible (state 1), and the `SecReqsI` mark when it needs other fields
  too. Known ones (state 3) are in the other colour;
* scrolls the list so the last row with a known technology is at the top;
* fills SELECTED ITEM INFORMATION with `TCHMSCHF` (school, "Current Level:
  N, Next Level: P% done.", P being 100 less the points still needed over
  the next level's cost, at most 100), the school's description, and the
  field's picture (`IconName` of `TechFields`). A technology clicked in
  the list (`0x4599a0`) shows its own name, description and picture
  there.

The heading uses the tabs' names of the schools, and P is cut, not rounded
(`0x45abaf`). A box not known yet is grey with black words, whitened over by
`GhostedR` while it cannot be studied yet (`0x459f40`).

The boxes' `pic_overlay_grey_2pb` and `c4vi_2_2pb` tiles and `GhostedR`
are stored at opacity 0; the game shows them at run time (`View::unlit`
in the port). The port lights the picked technology's box. VIEW BY shows
the empire's name; its list of other empires is not ported. The school's
description string is not found yet, so that box stays empty until a
technology is picked.

## The Orion Senate chamber picture (QA v8)

`OSenateR`, in the middle of the ORION SENATE tab, has an empty picture
in the layout. The original fills it at `0x43b7ad` with
`pic_senate%02d`, numbered by the byte at `0x9581cc`. That number is set
once, when the foreign office is set up (`0x43c425`), to CRT
`rand() % 5 + 1`, so each session shows one of `pic_senate01` to `05`
(`Graphics/UI/ForeignOffice`). The port picks one the same way when its
interface loads. All five are 329x356, `OSenateR`'s own size, so none is
cut or scaled; `pic_senate04` is the wide view of the tiers, the other four
are closer (QA row 8.5).

## GAME MENU's New Game and Race Picks (QA v8)

The drop-down's rows (`GMenuDsp`) are, from the top:

1. New Game... (`NewGameR`)
2. Race Picks... (`RacePikR`)
3. Options...
4. Load Game...
5. Save Game...
6. Quit Game...

I checked these rows by clicking them in the port.

* **New Game...** opens `MainUI_QuitCurrentGame_Panel` (`0x44e400`):
  "Do you want to end the current game?" (`QUITCURG`). Its CONFIRM
  (`0x44e340`) sets `0x9eba36` and closes the panel, ending the game. In
  the port it goes back to the main menu. CANCEL and Escape close the
  panel.
* **Race Picks...** opens RACE PICKS for the player's race and empire,
  on the picks it was set up with (`0x426da0` with no button, called by
  the menu's handler `0x44e630` for its sixth item). It only shows them:
  `0x95788c` is set, BACK TO CHOOSE RACE and RESET ALL PICKS are taken
  off the screen, CONFIRM reads CLOSE (`CMNCLOSE`), every option is
  greyed (`0x426040`, `0x4262f0`) and the name cannot be typed in. The
  race in play never changes. Outside a game `0x4262f0` greys only the
  options the race cannot take (cost -9999).

## START NEW GAME's race picture

`0x454530` fills `ngoRRaPi` (132 by 201) with `RaceS%c%c` (`0x6caed0`),
the digits the race's species and its number in it. The 16 files are
the `pic_<race>2` portraits (420 by 201, the whole race box) cut to the
picture's place: the same pixels in 15 of them, almost the same in the
Human one. `pic_<race>2` is named nowhere in the exe.

## Computer empires' names

`0x4c62d0` makes the players of a new game. Each computer player gets a
name from `0x640050` with its species and race, the same name a planet's
rebels take for their empire ([`breakaway.md`](breakaway.md)). The New
Orions' is `RACENORI`.

## Shipyards FLEETS rows and the Antaran X list (QA v5)

### FLEETS rows

`0x514950` makes each row of the FLEETS list from `FleetList_ForceItem`
(430 by 34). `0x514d50` fills it by kind:

| Kind | Icon (`Graphics/UI/ShipDesign`) | Middle part |
|---|---|---|
| 0 or 1, reserves | `Fleets_reserves` | `FleetList_VarRes`, blank |
| 2, task force | `Fleets_Starships` | `FleetList_VarTF`: size (`sdfFISiz`), mission (`sdfFIMis`), location (`sdfFILoc`) |
| 3, system ships | `Fleets_systemships` | `FleetList_VarSys`, blank |

The middle part goes at its own `_vari` place (113, 0). Every row also
gets:

* its name (`sdfFINam`);
* its ship count (`sdfFINum`);
* its cost (`sdfFIMaC`).

Every column carries its own small heading.

For a task force, `sdfFISta` is drawn over the location, which still shows, with `SDSRTFOS` or
`SDSRTFOD` on a `c4x_1pb` tile when a flag at `+0x1b` or `+0x1a` is set;
otherwise it is empty on `c4vi_bb_1pb`. The picked row gets
`FleetList_FleetHL` (`c4white_semi`).

Size and mission names run past their 40-wide cells in the port's font.

### FLEETS list, sorting and task force buttons (2026-12-19)

`0x513f70` builds the list's lines, each only when it has ships:

1. kind 0, Reserves (`SDSRFRES`): the empire's reserve ships ready to
   join a task force (`0x512d10`, a ship's wait `+8` at 0);
2. kind 1, Delay Box (`SDSRFDBO`): those still waiting (`0x512c60`);
3. kind 3, a System line for each of the empire's systems with ships of
   its own, named by its star (`0x512e80`);
4. kind 2, each task force (`0x512dc0`), which copies its disband and
   scrap flags (`tFlotilla` `+0x09`, `+0x0a`) into the line.

`0x513a10` sorts them. Reserves and Delay Box come first, in that order.
The rest go by the Sort By drop-down (`sdfDDFle`, string list `FLESO`:
Name, Size, Mission, Location, Number of Ships, Maintenance Cost).
Name, mission and location go A first; ships and cost largest first;
size **smallest** first (`0x513b9f`: the first line's `0x513610` below the
second's), corrected 2026-12-31. A System line sorts by its star's name, the mission "1: System"
and its star. The cost is what the line's ships cost a turn
(`0x5132f0`, `0x4626b0`): reserve rates for the reserve lines, service
rates for the rest, halved for system ships and orbitals.

`0x515dc0` sets the three Show boxes from a settings byte (`sdfCBRes`
bit 2, `sdfCBSys` bit 1, `sdfCBTaF` bit 4) and the two drop-downs: the
list's (setting `+0x20`) and the ship list's (`sdfDDShi`, `SHISO`: Name,
Size, Mission, Number of Ships, Maintenance Cost; setting `+0x24`). The
ship list (`0x5133d0`) groups the line's ships by design; `0x513790`
sorts it: name and mission A first, size smallest first (`0x513861`, the
hull's number `0x49f0f0`), number of ships (`0x5138fe`) and cost largest
first. Before that the rows stand by the design's number (`0x51ebf0`).
Neither list turns round when the same Sort By is chosen again: the
comparisons know no direction, and nothing else in the exe calls them.

A picked task force shows `FleetList_ButtonsTF` (`0x515a70`): DISBAND
TASK FORCE (`SDSRDSTF`) and SCRAP TASK FORCE (`SDSRSCTF`). Once one is
pressed it reads Cancel Disband Order (`SDSRUDTF`) or Cancel Scrap Order
(`SDSRUSTF`) (`0x515940`). A press (`0x515130`, `0x515180`) flips the
line's flag. Setting one clears the other (`0x513390`, `0x5133b0`).
`0x513650` then sends what changed: order 77 (`0x49c300` on, `0x49c3b0`
off) for scrap, order 79 (`0x49c1a0` on, `0x49c250` off) for disband.
The row shows SCRAP or DISBAND over its location while marked.

At the sector's turn (`0x6c34a0`) a task force marked by order 79
disbands (`0x49c460`). One marked by order 77 alone is scrapped
(`0x49c5c0`, `0x49a400`), and anything else moves (`0x49c8b0`). A scrap
goes through each ring, last ship first (`0x499c40`). Each ship not
dead pays its price times `ScrapVal` for ships in service (`0x4625f0`
with 0) into the treasury. Then each unit aboard pays its price times
`ScrapVal` for armies in reserve (`0x59f6d0`), and the task force is
deleted.

**In the port.** `main_screen::fleet_lines`, `fleet_item`,
`fleets_content`, `fleet_marks` and `fleet_button_order`. The list's
marks are the task force's flags with the turn's queued orders given.
`Command::ScrapTaskForce` (tag 93, order 77) and `Command::KeepTaskForce`
(tag 92, order 79 with 0) are the new orders. Marking a scrap also
takes order 79's mark off, as the tab's paired orders do.
`force_cuts::scrap_task_force` scraps, in the turn's disband step. The
drop-downs open a list under the box. The Show boxes start ticked: the
setting's default is not traced, and QA saw all three ticked.

### Antaran X list

On the Victory STATUS tab, each Antaran X row (`AntrnXnR`) holds three
texts in one rect: name, status and description. The description's flags
(`0x2a4`) include `0x200`, so it breaks into lines under the name. The
port now breaks such a text even when it shares a rect with others.

## Personnel on the first turn (QA v5)

On the first turn of a new game the original shows the following.

* LEADERS: "Your High Council is empty." (`LDRSPHCO`). The council
  holds the leaders an empire hires, not its ruler and deputy
  (leaders.md, "The LEADERS tab").
* ESPIONAGE: AGENTS IN THE FIELD lists only empires the player has met.
  `0x4355a0` uses the same test for the in-box: contact above 0
  (`0x5bdf80`). The sim's contact is right here: a new game starts with
  none.
* RECALL AGENTS (`espRReAg`) is greyed until a picked empire holds the
  player's agents.

## Victory OVERVIEW's naval balance flags (QA v4)

`OursBBox` and `ThrsBBox`, beside "Ours" and "Theirs", show the two
empires' flags. `0x45e1bd` calls `0x6b4400` with 0, which gives
`pflag%02d_cr` (`0x6b3aa0`). It is drawn in the empire's colour
(`0x6b3a80` of its `+0x1a`). The counts themselves were already filled
(QA v4's "Theirs 0" does not show on the turn-80 save).

## The Victory screen's figures (row 8.6)

The screen opens in `0x461490`. Checked against the original's screen on the
KLACKON turn-200 save.

**OVERVIEW** (`0x45d2c0`).

* The analysis list (`0x45df20`) is the empire slots in order, each one the
  player has a relation record with, or the player. It picks its first line
  each time the tab opens. The New Orions are slot 0, so the tab opens on
  them once met, and on the player (slot 1 in a new game) before that. Both
  earlier observations come from this one rule.
* Ours and Theirs count live ships in task forces, not the reserve, and not
  those on Antaran expeditions (91 - 12 = 79 on the save). The original walks
  the task forces its sectors hold; whether one in flight is among them is
  not settled, and the port counts it.
* Interest Rates is the surplus rate, 0.06 for a computer empire, printed as
  `%0.2f%%`; an empire in debt shows its debt rate, negative, in red.
* Strongest Allies and Worst Enemies go through power ranks 1 to 6 and take
  the first slot with each rank only (`original-bugs.md`, 121).
* Unrest Level is empire slot 98 (`0x679880`) over planet slot 178
  (`0x699ae0`): the mean unrest of the regions with people, each planet's
  sum no less than 0.
* Current Relations is `RELBR` by band, the state `RELST`, Casus Belli our
  own side's band in `CASBL`; the three read `N/A` for the player's own
  empire, whose Rules of Engagement box is greyed and empty.
* Rules of Engagement is our side's border policy: names `BRDRP` 0 to 2,
  description `BRDRD`. The original sends order 32 when the pick changes or
  the screen closes (`0x4616d0`); the port sends `SetBorderPolicy` on the pick.
* Forced labour is not in the sim and always shows Allowed.

**STATUS** (`0x45ea10`).

* Other civilizations: every other living slot, the New Orions too.
* The Senate share (`0x5c1540`, `0x5c34c0`) is the player's per cent of the
  last count, truncated. It is kept with the Senate and is 0% for an empire
  that did not stand.
* Victory Points is the power score truncated; the position is its place.
* An Antaran X shows only the player's own part: Not Discovered until it is
  taken, then the state of the player's own project (`0x55b800`). The port
  said "Recovered by" because it read the guardians' mark for "nobody"
  (slot 255) as a finder.
* The expedition sizes start at Detachment. Deploy uses the computer
  players' builder (`0x62d0a0`) and order 86.
* Status of Expeditions has one line a task force, numbered over all phases.
  The list (`AnExpLst`, 18 pixels a line) scrolls by the pixel in `AnExpRct`
  (405 by 198) and is cut off at its edge. An arrow moves the thumb 5 pixels,
  the wheel 20 (`0x706c10`), the track a page. Sending one more
  (`0x45e790`) leaves the thumb where it is; opening the tab again starts at
  the top. Ported (`main_screen::scroll_expeditions`).
* Not ported: the Senate's and the X's headings are grey when that victory is
  off (the colour is not traced).

## Victory screen's HISTORY list (QA v5)

`Victory_Powergraph_Panel`'s list (`EmprsLst`) stacks a row of
`EmprsTmp` (171 by 25) for each empire of the power graph's own list
(`0x6cae40`), in the order they appeared on it, that is the viewer or was
ever met. An empire met once and lost since stays (Talauius, turns 108 to
158 on the KLACKON save). Each row has these parts:

* a tick box (`IncEmprB`) that puts the empire on the graph;
* its flag (`EmprFlgG`, `pflagNN_g` in the empire's colour; the frame round
  it is another picture of the same rect and stays white);
* its name.

Clicking a row picks the empire whose turn data the panel shows, apart from
the one picked on OVERVIEW. "Graph Empire History By" (`GraphByB`) lists
`HISTR`: Planets, Technology Level, Population Count, Score.

The flat blue line near the bottom of the KLACKON save's graph is the New
Orions' three planets. The original draws it too (at y = 465). The teal line
that ends highest is Kinokovi's, 72 planets at turn 200, in both games.

### Where the departments' panels lie

The eight departments' panels are 788 by 524, and the original puts each with
its corner at (6, 25), whatever corner its layout gives: 0, 0 for most, 7, 26
for Finance, Personnel and Planets (`0x423160` sets Finance's to 0, 0 before
it goes into its frame), 6, 25 for Ship Design. Measured on pictures of all
eight. The port had the first two kinds at (7, 26), so all but Ship Design was
drawn and clicked a pixel too far right and down: the first of a turn's five
pixels on the HISTORY graph gave the turn before it, and the Scale Y-axis
arrow began at 500, not 499.

An arrow's box takes the pixel past its edge too: that one goes from 499 to
514 and from 391 to 406 (seen). The port's ends a pixel earlier.

### The HISTORY graph (QA v14)

This is the original's. In version 1.3 the graph is one turn wider, its bar goes evenly and the end screen's opens whole
([plan](../plans/keys-notes-lists-1.3.md)).

The power graph keeps one `tPowerGraphEntry` a snapshot (`POWERGSV`):
one as the game is made, one as it ages the galaxy once, and one each turn,
so a turn-100 save holds 101. Its list of empires keeps, for the player,
the first and last turn of contact (`+0x30`, `+0x34`).

* **Graph** (`0x45f4c0`, `PowerGrf` inside `PwGrfRct`). Each empire in the
  list that is ticked gets a line in its colour, a pixel wide and solid, so
  a later empire's hides an earlier's. Turn t stands at x = 5t (the first
  also at x = 0 when it is turn 1), only while t is within the turns of
  contact, and shows the snapshot **after** its own, as the turn data does:
  the loop starts at the list's second entry. Until 2026-12-27 the port drew
  the snapshot before, a turn too late, in light that turned pink or white
  where lines crossed (QA 338). The
  value is the planets (`+0x148`), the fields' average level (`+0x128`),
  the people (`+0x1e8`) or the score (`+8`), as `GraphByR` picks (`HISTR`),
  times 3, 9, 0.02 or 0.0005 pixels and the Y scale. The graph is five
  pixels a turn wide, and as high as its highest point plus 25, but no less
  than its rect. A hidden empire's points count for the height too
  (`0x45f310` hides only its line). Heights are cut to whole pixels. Nothing is
  smoothed: a column of a line runs from its height at the column's left edge to that
  at its right one (`main_screen::graph_steps`, read off the original's picture). In a
  window larger than the original's the port draws a column from its own rounded edge to
  the next one's (`main_screen::draw_graph_line`); until 2026-12-28 it rounded the width
  by itself, which left every fourth pixel empty at 1280 by 800.
* **Axes.** The X axis numbers every 50 turns (250 pixels), the Y axis every
  25 planets, 10 levels, 5,000 people or 500,000 points, 12-point white
  words at the top and at the left (2, row - 14). Across there are only as many
  as there have been turns (5 x turn x 0.004, cut), so none on turn 41 however wide the
  rect; upwards (highest + 25) / step, cut too. The words are in the thin font, the
  lines across a pixel over the number's height and the ones down darker (82 grey, not
  99). A line at each number is
  grey (`0x769330(12,12,12)`) with Show Grid on, black with it off.
  `DspGridB` (`0x460c40`) is on at first.
* **Scale Y-axis by** (`YAxsMulT`, `%2.2f`; `0x460af0`). An arrow adds 0.01,
  0.1 with Shift, 1 with Ctrl; Shift and Ctrl put it back to 1. It stays
  from 0.01 to 6.
* **Turn data** (`0x4603d0`). Showing Turn goes from 1 to this turn: an arrow
  moves 1, 10 with Shift, to the first or last with Ctrl (`0x460860`). The
  figures are the snapshot one after the turn (`0x6b9d90(turn + 1)`):
  planets with the average region count as `%d (%d)`, the average level,
  people and score rounded, and the place. `N/A` (`CMNNOTAP`) before the
  player met the empire. `TurnLine` marks the turn at x = 5 x turn.

The port keeps the snapshots in `Events::history` (not hashed: the turn
never reads them), reads a save's from `POWERGSV` (`original::power_history`)
and draws them as above (`main_screen::history_graph`). `GraphByR` opens its
list.

* **Picking a turn** (`TurnLneB`, `0x460a70`). A press of the left button on
  the graph shows the turn (x / 5, rounded down, at least 1) under the
  pointer. Holding and moving does nothing more. The graph ends at 5 x this
  turn, so a click never picks this turn; the arrows do. The graph does not
  scroll.
  Seen on turn 200 with the graph at its far end, its first pixel at x = 227:
  300 gives turn 111, 404 131, 405 132, 420 135, 500 151, 700 191, and 740
  and 741, by its right edge, 199. The line stands where its turn is drawn.
* **Its two bars.** One along the foot (thumb hook `PwGrfThm`), one down the
  side (`PwGrfTh2`), a pixel from the rect and 15 pixels wide. Both thumbs
  carry the tag `PwGrfShk`, so the port places them by their hooks' names.
  With nothing to scroll a bar has no thumb and grey arrows.
  * Opening the tab puts both at their far ends: the newest turns and the
    foot (`0x460e90`, `0x45f4c0`: `0x705b60` with 1). The Y scale and
    `GraphByR` put the upright one back at the foot. The turn, the grid and
    the empires' ticks move neither.
  * Arrows move the thumb 5 pixels, a press on the track moves the graph by
    its box, and the thumb drags (`0x706950`, `0x706b60`, `0x7061a0`).
  * After an arrow the bar along the foot takes the graph's place from
    thumb / track, not thumb / (track - thumb)
    ([original-bugs.md](../original-bugs.md)).
  * The wheel over the graph scrolls it up and down only: the upright bar is
    asked first and keeps the wheel, also with nothing to scroll.
* The port: `HistoryView::pick_turn`, `across` and `down`,
  `scroll_bar::Across`, `graph_press` and `Hud::history_wheel`. The end game
  screen's HISTORY box shares them. The clicks were watched in the original;
  the wheel and the thumbs' drags were only read from its code.
* Not ported: the arrow and page keys, which in the original scroll the bar
  under the pointer, here and on every other screen.

## Foreign office portraits and the matrix's colours (QA v5)

The DIPLOMACY in-box (`0x4355a0`) clones `DipEmprR`, an 85 by 70 box, for
each empire the viewer is in contact with. The boxes stack across
`DipEmpsR`, five apart. In each box:

* `DipRaceG` is the race's picture, as large as the box and under the frame, which
  covers the white edge painted in it: `pic_<race>_on` while the empire's
  messages wait, otherwise `pic_<race>_off`. The pictures are the
  tables at `0x8f53b0` and `0x8f53f4`, in race order `cyn` to `ant`
  (`0x42f170` gives the race's place).
* `RelBordG`, the frame, takes the relation's colour.
* `MsgsCntT` counts the waiting messages (`FODMSGCF`, `%numMsgs%`).
* `StatIcnG` is `ico_dip_initiated` or `ico_dip_replied` (see "Foreign
  office: diplomacy").

`0x42f1d0` sorts a relation into the legend's six kinds:

| Kind | Relation |
|---|---|
| 0 | Alliance (treaties 0x16 and 0x17) |
| 1 | Non-Aggression Pact (0x15) |
| 2 | Trade Agreement (0x19 to 0x1e) |
| 3 | Diplomatic Channels |
| 4 | Enforced Peace |
| 5 | At War (stance 3, or a declaration of war held) |

War is looked at first, then enforced peace (stance 0), then the agreements.

`0x43bb50` sets their colours at `0x957b18` to:

| Kind | Colour |
|---|---|
| 0 | Player colour 1 |
| 1 | Player colour 2 |
| 2 | Player colour 3 |
| 3 | Player colour 6 |
| 4 | Orange (31, 15, 0) |
| 5 | Player colour 0 |

The FOREIGN MATRIX (`0x4368f0`) works as follows.

* The middle shows the viewer's `pic_mtx_<race>_lg`.
* Each cell shows `pic_mtx_<race>_sm` and the empire's name
  (`EmpNameT`).
* Each line to a cell is tinted in its relation's colour, or left out
  with no relation.
* `0x43745c` tints the legend's lines (`FoMtrxL0` to `L5`) the same way.

The port has these as `View::tints`, which colour a rect's picture as
the original's drawer does ("What the map draws over what, and pictures in a
colour"). A colour under a rect's own name is for its `BINFODSP` picture
only; a stretched tile's is under the rect's and the picture's names.

## Empire screen's DEVELOPMENT PLANS tab (QA v5)

The tab button (`DevPlanR`) opens `Emp_DevelopmentPlans_panel`. The port
shows the whole `Empire_screen_DevPlans` layout, which holds it.
`moo3.exe` fills it as follows.

* `0x42d579` fills the ADD NEW PLAN drop-downs.
  * PLANET CLASSIFICATION (`PltClsDD`) lists string list `PLCLS` entries
    1 to 35, from All Planets to Player Defined5.
  * DEVELOPMENT POLICY (`DevPolDD`) lists every `DevelopmentPlans` row by
    its `kUnicode` name (`TADPMine`, Mine), in the order of a sorted map
    (`0x97a3dc`) and not the sheet's. The map's key is the plan's tag held
    as a number whose last letter is the highest, so the plans go by their
    tags read backwards: Recreation (`PlanRec`), Trade, Mine, Planetary
    Defense, Military, Morale, Farm, Terraforming, Infrastructure,
    Research, Manufacture, Government (`PlanGov`).
  * EMPHASIS (`EmphasDD`) lists `PLNGR`: Primary, Secondary, Tertiary.
* `0x42cb34` is ADD PLAN. It puts the plan in the classification's slot
  (order 45). When the table already holds twelve classifications and
  the chosen one is not among them, it does nothing.
* `0x42c280` writes CURRENT PLANS (`GridsBox`). It has twelve rows of
  `PltCls%02d` and `PlPol%d%02d`; the layout names them `PlntClsR` and
  `PltPol1R` to `PltPol3R`. The rows are the empire's classifications
  that have a plan, in classification order. Each cell is a toggle that
  CLEAR SELECTED reads.

The port's boxes open the same lists (`dev_plans::list`), Recreation
showing first. A plan cell is picked by clicking it. A classification
cell picks every plan in its row. CLEAR SELECTED, CLEAR ROW (the rows of
the picked cells) and CLEAR ALL empty slots with order 45.

LOAD and SAVE (`0x42d300`, `0x42d330`) open `Empire_LoadDevPlan_Panel` and
`Empire_SaveDevPlan_Panel` through the code of LOAD GAME and SAVE GAME
(`0x44a480`, `0x44a620`), with the same questions before overwriting and
deleting. The list is by name, the name box starts empty and nothing is
picked. A plan file is `DevPlans\*.dat`, highest byte first: a u32 count,
then for each classification its u32 number and three u64 tags (0 for an
empty slot; the last letter of a tag comes first in the file). Loading
(`0x42cea0`) clears every plan and sets the file's; saving (`0x42d110`)
writes the table as shown, with this turn's changes. The port reads and
writes the same files, in `DevPlans` beside its `Saves` folder. The
original's install has no such file, so none of its own has been tried.

## Technology screen (9.32)

Compared with a picture of the original at turn 200
(`observed/sec9/technology.jpg`), then with `0x4588f0`, `0x458680`,
`0x458de7`, `0x4594b2`, `0x4599a0`, `0x45a4c0` and `0x45b4f0`:

* The screen opens on RESEARCH with Economics picked and the player's own
  technologies in the MATRIX.
* A school's slider is green up to its thumb, whose middle sits at the
  school's share of the 74-wide track.
* RESEARCH ITEMS are rows of `RschItmR` (`RItmsLst`): the technology's
  small picture, its name and the turns left, the picked one lit. Nothing
  there changes a project's funding, so the port's clicks for it are gone;
  the order (18) stays.
* The information pane keeps the heading `TCHINFOR` (Information) over a
  technology's description, and scrolls by pixels, its picture with it.
* Under an item's overview come last turn's events (`TCHPRJST`, `TCHEV`),
  newest first. An overrun shows here also when no report told of it.
* The MATRIX tab's VIEW BY (`MatRaceB`) lists the player and every empire
  it has relations with. With no technology picked, the box below has the
  picked school's description; with one, its name, level and the other
  fields it needs (`TCHNAMEF`, `TCHREQRS`, `TCHADDRQ`).
* A technology's description has its own column in `TechTables.txt`
  (`kUnicodD`). It is not always the name's code with another letter:
  ground forces' Titanium is `GCAMTitn` and `GDAMTitn`.
* RESEARCH POINTS EXPECTED NEXT TURN is 7,931 on that save, in both games. It
  depends on the spending shares the governors set as the save opens
  ([`planet-governor.md`](planet-governor.md), "The queue's limits").

`Technology_screen2`, `Victory_screen2` and `Victory_screen3` are the same
screens with another tab open first; the port remembers the tab instead.
The history graph leaves out the newest snapshot in the original too: its
saves hold one snapshot more than the turn (201 on turn 200), and each
empire's line ends at the turn (`+0x34`, set by `0x6b9750`).

### A technology followed from the SitRep (8.8)

Checked on the KLACKON save of turn 200 with the link of "Spies have stolen
the Sub-Light Drives technologies from us!":

* The link (`0x456740`) keeps the technology's id (`0x9c2478`) and presses
  the TECHNOLOGY tab, which then opens on MATRIX (`0x45b860`). The MATRIX
  tab's own code (`0x45b4f0`) sets VIEW BY to the player each time.
* The rows are laid out with the followed technology's row at the top
  (`0x45a4c0`: its row wins over the last known one's), as far as the list
  scrolls, whether or not it was already in sight.
* **String keys ignore case.** `0x6e8490` puts the key in capitals
  (`0x6e7760`) before it looks it up. The tech sheet's `TBWrpD03` is
  `TBWRPD03` in `wsTechnology.txt`; about 90 of the sheet's description
  keys differ from the strings in case alone, and the port showed none of
  those texts. The cost, hull space and speed are written out in the
  string; the game fills nothing in.
* **Scroll bars with nothing to scroll** (`0x706c10`). The thumb gets no
  length. With `0x40` in the flags of its `SCRLTHMB` (the first byte: 66,
  not 2) the arrows and the track go too; without it the arrows are only
  greyed. 33 thumbs in the shipped layouts have the mark, `TechDShk` (this
  description) among them; the matrix's rows (`MatrxShk`) do not.
* **Tabs.** Opening a tab puts `Backgrnd` on top of the other parts and
  then the tab on top of that (`0x45b4f0` for MATRIX, `0x458c70` for
  RESEARCH, both by `0x6eccb0`). So the shut tab ends behind the panel's
  top line and the open one runs into the panel. `Technology_screen` and
  `Technology_screen2` list their parts in those two orders.

## Planets screen's LOCATION tab (QA v5)

The Planets screen's tabs (`Planets_Info2` and `Planets_Location`) switch
the lower box between the planet's information and
`Planets_Screen_Location`. That box holds a small galaxy map, `plsLocG1`:

* `0x4cc5e9` builds it as a `tUIMapDisplay` named `plsLocMM`, scaled
  by 0.65;
* `0x4cd640` centres it on the picked planet's star.

The port draws each star's own picture (StarTest) fitted into the box,
a quarter of the 0.65 scale. An owned star gets a dot in its owner's
colour, and the picked planet's star gets a white box. (Superseded by
the "Dust, the picked star's name and no input" note below: the box is
now the map's selection marker, and the original's map takes no input
either.)

QA v10 found the port's box dim and sparse. It now draws the map as the
original's: 0.65 of the galaxy map, so its pictures at 0.65 and 0.65 of
the map's opening 6 pixels a parsec (3.9), centred on the picked
planet's star (on the home star before a pick), with stars past the
box's edge left out.

QA v14 found no lanes on it. Being the galaxy map's own display, it draws
the lanes and wormholes the player knows as the map does. The port
draws them from the galaxy map's scene (`Scene::build_for`) under the
stars, as wide as there (three pixels), cut at the box's edge.

**Scale and place.** `0x4cc5e9` draws at 0.65 pixels a parsec, whatever the
galaxy's size, with the galaxy's middle at the corner of `plsLocRR`;
`0x4cd640` marks the picked star and moves nothing. There are no marks of who
holds a star. The port does the same now; the notes above on a map centred on
the picked star, and on owners' dots, are of older versions.

**Dust, the picked star's name and no input (planets screen, part A).**

* *Dust.* `0x4cc5e9` loads the map display's pictures (`0x565150`:
  StarTest, `FlotsamTest1` to `3`, TestNebula, fleet icons) and builds it
  in mode 2 (`0x566fd0` with 2). The build ends with `0x566900`: a dust
  of specks laid out from the galaxy's own 15 settings (`0x9572bc`,
  saved in the galaxy section, galaxy-generation.md "Settings") and the
  first nebula's roll, with the original's small random numbers seeded
  as for a nebula's clouds. Two specks for each bulge try (angle
  `rng[0, 8192)`, radius `rng[0, bulge radius)`, height as the stars',
  picture `rng[1, 4)`), four for each star place along each arm segment
  (`rng[0, 2M)` either way about the segment's point, height
  `rng[0, 15) - 7`), and, in a galaxy without arms and only while the map
  holds fewer stars than the setting asks, two for each sprinkle try
  (after two numbers drawn and thrown away). No nebula, no dust.
  `tUIMapDisplay_v13` draws each speck at its picture's own size
  whatever the zoom, while nebulae are shown (`+0xd8`, on in this
  display), at brightness 0.65, rising to 1.15 where its entry of a slowly
  turning cosine table is above 0.75 (above Low detail; see "Lanes, dust
  and the graphic detail"). The port (`moo3_client::dust`) makes the same
  specks (`moo3_sim::galaxy::Galaxy::settings`, from the save or from the
  new game's shape row) and draws them under the lanes at the table's
  first moment, no brighter than full.
* *The picked star's name.* `0x4cd640` selects the picked planet's star
  with `0x56edc0(star, 0, 1)`; the last flag makes it lay
  `GalaxyLevel_SystemInfo` (never the sector panel) on the star and fill
  its `StarNmeT` with the star's name. So the original shows the main
  map's selection marker, the target with the name to its left
  ("Barnard" in cthis's `Planets_location.png`). The port draws that
  marker (the main map's `Hud::selection_at`) in place of its white box,
  cut at the map's box.
* *Glow.* The red stars' light in `Planets_location.png` falls off over
  7 pixels from the middle against the port's 6 (median of 15 lone red
  stars, profile 247 215 171 115 73 29 9 against 234 204 156 100 54 19 2),
  so the LOCATION map's star pictures are drawn a tenth larger
  (`PLANETS_MAP_GLOW`), which matches the profile.
* *No drag or zoom.* The display's update (`tUIMapDisplay_v12`,
  `0x567c00`) returns at once in mode 2, before it reads the arrow keys,
  the wheel (`0x9eb986`), a drag (`0x9eba3d` bit `0x20`) or the star
  under the mouse; the planets screen (`0x4ccdd0`) hooks nothing else to
  the map. So the original's LOCATION map cannot be panned, zoomed or
  clicked, and the port's is not either. (In the main map's mode the
  wheel scales the view by `2 x frame time x 2/3` of itself a notch,
  clamped to 1 to 6, and a drag moves it, kept inside the stars' box
  from `0x566fd0` by `0x5678e0`.)

**List order (QA v10).** `0x4c8760` builds the list with `0x4ce910`:
`0x4ce690` walks every system in index order and each orbit from the
first to 12, keeping the planets the viewer knows (`0x4cc2b0`), then
`0x4ce870` partitions by the ticked filters and stable-sorts by PRIMARY
and SECONDARY (none at first). So the list is one run in system and
orbit order, the viewer's planets among the rest: the original's turn-1
list (capture `o_planets.png`) starts Unuk I to IV, its homeworld Unuk
VI further down. The port had put its own planets first. The specials
in the Special details are named from `wsSpecials` (`spVolc`, "Active
Volcanoes"); the port looked them up with the id's padding and showed
the raw id.

## Galactic Encyclopedia (QA v4)

The top bar's ENCYCLOPEDIA button (`ency_rct`) opens `EncyclopediaScreen`
(800 by 529, under the top bar, and 2 pixels to the right of the window's
edge in the running original). All its words are display strings:

* `wsEncyclopediaTitles.txt`: `EGH_nnnn` is the table of contents in
  number order. A line is "Chapter:KEY1,KEY2"; a line with no keys is a
  heading ("Getting Started:", "Race Details:"), and ":" alone is a gap.
  For each topic `KEY`: `EGT_KEY` its title, `EGI_KEY` its picture
  (`EncGalHuman`, `TFEconom`), `EGK_KEY` its search words, `EGR_KEY` its
  related topics.
* `wsEncyclopedia.txt`: `EGC_KEY`, the topic's text, title first.

The window has TABLE OF CONTENTS and SUBJECT INDEX radio buttons
(`RadIndex`), KEYWORD SEARCH with FIND IT, the list (`ListRect`, rows of
`EncyclopediaEntry`, 218 by 21), and the topic: title (`TopicRct`),
picture (`TopicImg`), See Also (`AlsoRect`), and DETAILED DESCRIPTION
(`SR000000`, scrolling).

The port has all of it (`encyclopedia.rs`, plan 9.30), checked beside
the original's screen:

* **The list** (`0x4b7c90`). Every `EGH_` line's title is a row in the wide
  bold font (font 2), its leading blanks kept ("Getting Started" stands in
  the middle by them), and opens nothing. Its topics follow, even a single
  one, 10 from the left (`0x4b7110`; a heading stands at the layout's 5).
  The subject index leaves out the topics whose title starts with "*" (the
  team's jokes, `0x497cd0`), sorts by `UNI_SORT` (`0x6eace0`: letter by
  letter, "Aa" alike, any other character first) and puts a heading at each
  new first letter. The picked row lies on `c4white_semi` (`0x4b7bd0`).
* **Keyword search** (`0x4b7890`, FIND IT or Enter in `TEXTKEYW`, at most 28
  letters). An empty box does nothing. The articles (`UNI_ARTS`: a, an,
  and, is, of, or, the) are taken out of the words, and the topics with
  that very keyword (`0x498860`, `0x498b10`: the whole of a word between two
  commas of `EGK_KEY`, in any letters) are listed, set in like headings,
  jokes too. Neither radio button is pressed then.
  The results are neither ranked nor sorted. The search walks the table of all
  display strings, from its start (`0x498860`) and on from the last hit
  (`0x498b10`), a step at a time (`0x415910`). That table is a tree (`0x6e8970`) in
  the order of its keys' ids, signed 64-bit numbers. An id (`0x6f0960`) is the
  key's first 8 letters with the last letter as the highest byte, a shorter key
  with blanks below its first letter. So the topics stand by key read from its
  end: "klackon" finds `INSB`, `KLAC`, `TACH`, `INSO`, and "ship" finds `SC01`,
  `SD01`, `SC02`, `SD02` and so on. There is no index file; the keys' place in
  `wsEncyclopediaTitles.txt` does not count.
* **See Also** (`0x4b7240`): the related topics by title, each a link
  (`0x4b7a10`) on a line of its own (`/p` after all but the last). No topic
  has more than four, which fit the box.
* **The list's end.** Its `SCRRHOOK` is on `ListRect`, 395 high, not on the
  393 inside the frame, so at its end the list stands 4 pixels into its top
  row (`0x7046c0`). A row's words start 4 down (12 points in the middle of a
  rect of 20), so none is cut.
* **From one list to the other** (`0x4b7af0`) the rows change, but the list
  stays as many pixels down as it was. The index is shorter, so from the end of
  the contents it shows nothing. A thumb past its new way is pulled back
  (`0x706c10`), which does not move the list; an arrow, the wheel or a held
  thumb then puts the list where the thumb says (`0x706950`), and the track
  moves it a box's height from where it stands (`0x704070`). FIND IT goes to
  the top (`0x4b7890`) and lets the lit row go: the topic stays on the right,
  but none is lit until one is picked, not even back in the table of contents
  (`0x4b7af0` lights again only what was lit).
* The screen behind is dimmed, and a text that fits greys its bar's arrows.
* The texts hold the line ends of their files (643 of the strings do); the
  original shows none of them, and the port draws them as a blank
  (`screen::broken_lines`).

Opening it (QA v10, `0x4b7fa0`) sets the table of contents and calls
`0x4b7b60` with the last topic read, kept in the game state at `+0x30`
and `+0x34`. With none, or one the strings lack, it shows topic `EROR`
(`0x4b7540` with `EGT_EROR`): the title "*Welcome" with its leading "*"
dropped (any title's is), the picture `TFMetThe`, and "Please make your
selection.". The port opens on the last topic read, or that one.

## Credits

`0x42a3c0` builds `Credits_Screen` (`credits.dat`): it plays
`Unified Field Modulation.aif` (`Music/Credits`), wires MAIN MENU and
QUIT, and reads `MiscText.mob`'s `credits.txt` (UTF-16; `mcredits.txt`
is the Mac version's). Each page is a picture's name (in
`Graphics/UI/Credits`, `x` for none), then lines up to a `*`; a line is
split at `~` into a title and names (`/p` between names). The timer
`0x429b30` runs each page through five steps: lay the page out (the
picture, and one `Credits_TitleAndNames` entry a line: `TitleT`, `NamesT`
and a dotted line between them), fade in, wait
`creditsShowForXSeconds`, fade out, wait `creditsSecondsInBetween`. The
two settings default to 7 and 2 (set at `0x41be4d` and `0x41be5a`, read
from the preferences at `0x41dad1`). After the last page the screen
stays empty.

The fades: step 1 adds the frame clock's step (`0x9c5d28`, seconds:
the microsecond counter `0x61a820` times 1e-6, each step at most 0.1
second, `0x76c170`) to every text's opacity (`+0x94`) and the picture's
(`+0x40`), up to 1 (`0x8f4104`, `0x8f4108`); when all reach 1
(`0x8f4118`) the wait starts, `creditsShowForXSeconds` times 1e6
(`0x8f4120`) on the microsecond counter. Step 3 takes the step off down
to 0, then the gap starts the same way. So a page fades in over a
second, shows 7, fades out over a second and the screen is empty 2: a
page every 11 seconds.

**A page's layout** (`0x429b30`, step 0). The picture is `CredImgR`'s
graphic (400 x 478 at 20,81), placed by the rect's placement byte, 3: at
its own size in the middle of the rect, not stretched. Each line is a
`Credits_TitleAndNames` entry (336 wide) stacked into `CredDspR` (an
`AUTOSTCK` at 441,138): `TitleT` (14 point, flags `0x94`, on the left)
and `NamesT` (14 point, flags `0x91`, against the right edge); `/p`
breaks either into lines, so names stand one under another and a long
title takes two lines. The entry is as high as the higher of the two
texts (`+0xa8`). The dotted line (`DotLineR`, 12 point in font 0, 2 below
the line's top) starts 10 past the title's width and ends 10 short of the
names', and is hidden when the line has no names (the length check
`0x6e9310`).

The port is `moo3_client::credits`: the pages by the clock (`shown_at`
gives the page and its opacity), the lines as above (`lay_out`), the
picture at its own size, all faded together (`Placed::fade`).

## Chat in a network game

`MainUI_Screen` holds the chat panel, `ChatDspR` (546 by 128 at 127,22,
hidden until asked for). The `` ` `` key opens and closes it (`HOTCHAT1`,
"Open / close chat display" in `wsHotKeys.txt`). Its parts:

* `MsgsRct`, the list of lines (`MsgsLst` rows of `MsgDataR`, 21 high,
  in a 57-pixel box with a scroll bar): the port shows the last three.
* `ChatMsgR`, the box to type in (its text rect at 3,5), and `SendMsgR`
  (SEND).
* `ChatOptR`, "Send To:", a radio group (`but_radio_sm`): `RBtnR001` All,
  `RBtnR002` Allies, `RBtnR003` Enemies, `RBtnR004` one empire, named by
  the drop-down `ChtEmprR` beside it. The help texts (`HTCHSTAL` and so
  on) say allies are those "allied" with the sender and enemies those
  "at war": in the port, a treaty in force and war.
* `ChatTogR`, the tab under the panel (100 by 9, `but_gamemenuend_2pb`, frames: rest,
  lit, pressed, grey).

**Open and shut** (read 2026-12-25). A click on the tab or the key slides the panel
117 pixels (`0x44f0c0`), in a fifteenth of a second. `ChatDspR` clips, so shut only the tab shows, under the
top bar at 350,22, over any screen. The panel starts shut, and each turn's map shuts it
(`0x44f210`); a game for one player has neither. **It never opens by itself**: a line that comes while it
is shut makes the tab blink, a second at rest and a second lit (`0x4516b0`, `0x734c60`,
as the SITREP button), until the panel opens. Escape passes it by
(`0x452620`). The port does the same, without the slide (`Hud::press_chat`, `chat_line`).
The panel opens by itself in two cases, the port's own: the network game stopped, and
the line says how to keep it; or the host has gone and another player hosts the game, which the original
does not have (there the game ends). In the second it opens with the turn if the turn is out or the player is typing.

The empire button offers only the other players' empires. "... has rejoined the game."
is the port's line; the original has none, as nobody can.

### Waiting for the other players (9.33)

`Waiting.dat` has two screens (`0x4c43e0`): `WaitBase`, whose one text is
`PROCTURN` "Processing Turn...", and `WaitPlyr` for a network game, with the
lines `Title1` to `Title10` and the chat (`MpyChatR` at 127,408). `0x4c47a0`
fills it:

* `Title1`, the title, by what is waited for (`0x4c4510`): `waitBuld`
  `GWTITLE1` "Choosing Empires", `waitKeys` 2 "Receiving Command Keys",
  `waitProc` 3 "Empire Turn Commands", `scbtInit` 4 "Space Combat",
  `bombDone` 5 "Space Bombardment", `gcbtDone` 6 "Ground Combat",
  `ageGDone` 7 "Aging Galaxy", else `GWWAITNG` "Waiting for Empires".
* A line for each person's empire (player kind 2), by name: red (15-bit
  `0x6400`) until their machine is done, then green (`0x0320`).
* After them `GWREMAIN` "Remaining computer empires: " and how many computer
  empires are not done, red, or green at 0.

The port shows it from END TURN until everyone's orders are in, with the title
"Empire Turn Commands" (`main_screen::wait_players`). Its computer empires order
only then, so the count stays as it is. The chat panel is drawn where that
screen has its own, and is always up there (the original's set-up of that screen also
calls `0x44f210`, so it may start shut there: not traced). A player who came back is
listed as a person at once, though their empire is theirs only when the turn is played.
A player, the host or another, who has said nothing for 10 seconds is red with "(not answering)" after the name, which is the port's own (4.21, 4.23).
A battle's screens hide the chat panel, so there a line over the screen says it: at the foot of the scheduler, bombardment and
ground screens, and under the clock of a space battle. It says who does not answer, for 10 seconds who answers again, and until the turn is over who has left.

`NetworkDisconnected_Error` (`FirstMenus.dat`) is a box with OK over the main
menu once a game has broken off (`0x4bdc00`): `MMNDISCN` "Network connection
lost.", or `MMNHOLST` "Host empire lost the game!". The port shows the first,
with what happens now and how to join again in a second box under it (4.23),
over the game, which goes on alone, when the host is gone and nobody else is left or when the
others gave this machine up (4.15). Not when the host's empire fell (4.24): then the chat panel says that, and who hosts now. A game that is over for the player (the end
screen, or New Game...) leaves no box; one that is up on a screen before a game
closes by OK, Enter and Escape. A player who leaves is a chat line,
`MLTPLRDC` "has disconnected. Empire is reverting to AI control." after the
empire's name (`0x4c6ac0`).
The port's lines about a game that cannot be hosted, joined or gone on with are its own, but for the
words of `MMNDISCN` and "Version Mismatch" where they fit (`moo3_client::net_words`).

### The titles of a turn (7.14, 2026-12-29)

A game for one player shows them too. The turn (`0x4d2390`) goes through its
steps ([turn-and-multiplayer.md](turn-and-multiplayer.md)), and at most of them puts up the wait
state (`0x4c3e70`, `tGameStateGenericWait`) with the step's tag, which picks
the title (`0x4c4510`), until every empire has sent that tag (`0x4d09c0`):

| Step | Tag | Title |
|---|---|---|
| 1 | none, the state's kind 0 | "Processing Turn...", on `WaitBase` |
| 2 | `waitProc` | Empire Turn Commands |
| 3 | `waitKeys` | Receiving Command Keys |
| 7 | `scbtInit` | Space Combat |
| 8 | the Combat Scheduler, or its `waiting` panel | Resolving Remaining Space Combats |
| 9 | `bombDone` | Space Bombardment |
| 10 | `gcbtInit`, which `0x4c4510` does not know | Waiting for Empires |
| 13 | `gcbtDone` | Ground Combat |
| 14 | `ageGDone` | Aging Galaxy |

Under the title (`0x4c47a0`) the person's empire is green, as is "Remaining computer
empires: 0"; the count is red while it is above 0. It is all of them for the first
moments of a step and falls to 0 within a frame or so, except while the
computers work out their orders; which steps are caught red differs from run to run.
An empire the computer plays (auto-run) has no line and is one of the count.
The New Orions are one of it too (kind 3 in the original's memory).

How long, from END TURN, filmed twice. QA, turn 100: Processing 0.5 s, Commands 0.25,
Keys 0.15, Space Combat 0.2, Resolving 6.5, Bombardment and Waiting a frame or two,
Ground Combat 0.4, Aging 0.3. KLACKON turn 200 on cthis's PC: Processing 1.3 s, Commands 0.13,
Keys 0.15, then the turn's orders behind it for 0.45, Space Combat 0.2, then the scheduler.
Turn 1 takes 1.1 s, with no "Resolving": nobody fights.

The port (`turn_titles.rs`) plays the turn at once on its own thread, so its titles
go by a clock, in the time its one panel took before: 0.36 s for those up to Space
Combat, "Resolving" until the turn is played (left out when it is played by then and
had no battle), and 0.28 s for those after it, so at most 0.8 s once the turn is
played. A battle of the player's brings the scheduler as soon as the turn is
played; after the last phase the last titles come out of the 0.8 s its panel had.
The ground combat phase, which ends by itself, goes to the map with no title, as
that would make it longer. The count is red for part of Commands and of Space Combat.
A network game keeps "Empire Turn Commands" until everyone's orders are in.

### "Resolving Remaining Space Combats" (QA v14, 8.1)

The screen: `CombatSchedulerScreen.dat`'s `waiting` panel, 800 by 600:
the picture `pic_waitingbkgd` (purple sky, a planet), six
rects of 1 to 9 pixels on its stars with hover help (`SRMOVRTX`, the words
`HTCSWNS1` on: "You are here.", "You are not here.") and a text rect at 164,138 (472 by
101). `0x4883d0` closes the scheduler, opens the panel, puts its argument
in the text (`txtLabel`) and sets the waiting cursor (`0x7396d0` is
the cursors' own object; 4 when `0x97a064`, the CURSOR option, is 1, else
0x23). It plays no sound and no movie. The words are `wsCombatSchedulerScreen.txt`'s
`SCHWAIT0` "Resolving Remaining Space Combats"; `SCHWAIT1` and
`SCHWAIT2` say "Bombardments" and "Ground Combats", `SCHWAITG` is
"WAITING FOR ALLIES". The text hook's field 9 (`+0x94`) is 0.65: it is
the text's opacity (`0x72db40` draws the words with it), and flag `0x1000`,
which this text has, pulses it between 0.25 and 1 (filmed 2026-12-29: from
a dim lavender to white and back). So 0.65 is only where the pulse begins. No counts and no
progress bar.

When it shows. The space phase (`0x47f840`, `0x9d8d94+0xac`'s phase byte
`+0x1c` = 1) lists the battles; a battle's state byte `+0x28` is 0 until
it is committed and 7 or more once resolved. The row draws by state
(`0x47fe60`: 0 `0x47ff30` with the radio buttons and COMMIT, 1 to 6
`0x481750`, 7 and up `0x482a80`).

* The scheduler opens with no battle of the player's (`0x9586f0` is 0):
  the panel at once (`0x47fd20`).
* NEXT PHASE (`0x484c60`): when every battle of the player's
  (`0x4742a0`) is resolved, the panel (`0x484cd3`). Otherwise a question,
  `CEDEALL` "Do you wish to cede the rest of your battles?" (`0x729480`);
  yes (`0x484d80`) presses CEDE ALL.
* CEDE ALL (`0x484d20`): `0x475350` sends, for each uncommitted battle,
  a `tCombatSchedulerActions` setting the participation to 2 (cede) and
  one committing it, then the panel (`0x484d71`).

What takes it down: the turn's tick (`0x4b6430`). While the panel is up
(`0x9ebc87`) and every battle of the turn is resolved, the phase moves on
to bombardment (`+0x1c` = 2) and `0x4884d0` closes the panel; the
bombardment phase then shows `SCHWAIT1` (`0x4882ec`) the same way, and
ground combat `SCHWAIT2` where the player has no battle left. Until then a battle newly resolved reopens the
scheduler to redraw it. So the panel stays as long as the other empires'
battles take, a moment on one machine; it has no timer of its own.

The participation radio's default: `0x47ff30` sets `ParModeB` from
`0x4746c0`, which gives 2 (Cede Control) unless the empire's entry in the
battle (`+0x58`, `+0xa8`) holds a choice (its byte `+0xd`); 1 is Watch,
0 Control Combat (pictures `ico_BSCede`, `ico_BSWatch`, `ico_BSFight`).
Choosing one (`0x4841c0`) sends action 2 with the value. The COMBAT
ACTION buttons list the side's open missions (`+0x38`/`+0x88`, five
flags in `SCHACT00` to `04` order) with its current one picked; which are
open is `0x4d0a50` (`moo3_sim::battle_missions::open`): Intercept when
both sides have task forces there, Defend for a side with planets there
and Assault for the other, Blockade for a side without planets against
one with them, Hold when neither has planets. So a meeting of fleets in a
system with no planets of either offers Intercept Fleet and Hold
Position, and an attack on an enemy home Assault Planet, Intercept Fleet
and Blockade Planet; the port's rule is the same. A button with no mission
of its own is hidden, radio and words both.

The port: `Hud::resolving`, drawn from the install's `waiting` layout and
`SCHWAIT0`, for `turn_titles::AFTER` (0.8 seconds, the titles after it included): after a turn with no
battle of the player's, and when the space phase ends (NEXT PHASE with every
battle done, or CEDE ALL). The bombardment phase and a ceded ground combat phase end with
`SCHWAIT1`; ground combat fought to its last battle ends by itself, with no panel
([ground-combat.md](ground-combat.md), "How the last two phases go on"). COMMIT and the `CEDEALL` question are in
[combat-and-columns.md](combat-and-columns.md), "The combat scheduler". The
text's opacity is read for every text (`screen::text_opacity`). The hover
help is noted as every layout's is, and the cursor is `cursors::pick`'s. In a network game the panel stays, with the
phase's words, until everyone is done with the phase.

## Main screens filled out (6.9, 6.10)

How the port lays the original's sub-panels over the main screens
(PRs 372 to 377). A `SMRTAPTR(Panel|Dest|...)` hook names the panel a
button swaps in and the rect it goes in; the port draws that panel at
the rect's place and takes its clicks first.

* **Victory.** HISTORY and STATUS (`Victory_Powergraph_Panel`,
  `Victory_VictoryConditions_Panel`) go at `VcDstRct`, over the
  overview (`EmOvrRct`, hidden). STATUS's `SetAntER` is a drop-down and
  `DployExR` sends the expedition; `ExpStusR`'s rows (`OutbondR`,
  `DstinatR`, `ArcheolR`, `InbondR`) each take their list at
  `TFsListR@100,0`.
* **Shipyards.** FLEETS (`ShipDesign_Forces`) goes at `shde_dst` in
  place of `shipDesi`; its task force buttons (`FleetList_ButtonsTF`)
  at `sdfShBuR`. WEAPONS, ENGINES, DEFENSE and SPECIALS open
  `AddWeaponsPanel` and the rest at `ItemRect` in the original (mounts,
  modifications, missiles, fighters); the port lists the plain parts in
  `SDBucket` instead. The quantity buttons are the two 21 by 21
  `EUINRect`s at 186,206 (+) and 214,206 (-).
* **Planet screen.** The small panels' headings swap in the large ones,
  which place themselves: `ToPF2Btn` opens `Planet_economics_2`
  (`ToPF1Btn` closes it), `ToMlInf2` opens `Military_info_panel2`
  (its `ActivBtn` closes it). The military panel's body is
  `Military_Info` on `Military_Info_background` (both from
  `PlanetLevel.dat`, which the original shows in its planet view); its
  PLANETARY FORCES box (`PlntFrcR`) holds `Planet_GroundForces_Panel`,
  whose `ArmyFRct` tree view the port draws as a list and whose
  `DsbndSlR` is Disband Selected.
* **Planets.** The filter check boxes are keyed by their parent's place
  (`EUINRect@246,12/EUINRect@0,1`); `plsShowR` is the DETAILS box and
  `plsSorRV` VIEW BY.

## Star system screen (QA v11)

A double click on a star zooms the original into that star's system
(`0x4897b0`, case 2, with the `EGC_ZOM2` sound): the map goes black and
the system view (`tSysViewSurveyMode`, made by `0x4919f0`) draws over it.
The live map's test is in `0x567c00` (near `0x56869c`): a press on the star
already picked, under 0.5 s after the last, no Master's Note up, and the
player has explored the star (slot `0xcc`, `0x6d5480`, above 0; `enters` in
the port). Any other star is refused and keeps its popup: Orion is, as long
as it is unexplored; nothing asks about its Guardian. The SitRep's links, the
way back from the planet screen and the one after a battle do not ask.
The port opens it from a second click on the same star
(`--click X,Y,double` in a screenshot run); Escape closes it, after any
screen open over it. The layouts are in `SystemLevel.dat`; every root
below is placed from the map rect's corner (`StarDspR`, 2,22).

**The view (`0x492190`).** Eight orbit slots. A slot with a planet gets
its ring, picture `orbitring%02d` (`Graphics/UI/System`), tinted its
holder's colour (colour 6, white, for no one, grey when contested). A
planet nobody owns takes the colour of the one empire with people there,
its name in small letters; with several, the player's colour and brackets
if it is one of them, else the grey. The Guardian's planet (slot 32) is
white, as nobody's. Neither the viewer's scan of the planet nor having met
the empire is asked, so a ring tells of a holder the survey does not name.
In 1.3 a planet not scanned has a white ring and a plain name
(`moo3_client::found`). Exploring a star scans all its planets, so a player
hardly meets one.
The pictures are quarter circles round their top-left corner: the star sits
in the map's top-left corner, and ring `n` has radius `0x33 + 0x5f * n`
(146 for ring 1, 811 for ring 8; `orbitring08` is the map's size, 800
by 535). Every planet is drawn at the camera's angle (`fpatan` of the
camera's place), so they lie on one line out from the star, each with
its name, size 11, under it. A picked planet has the
`target_sys` marker: `SML` under size 4, `MED` under 8, else `LRG`
(`0x48fb00`). On opening, the player's main planet there is picked
(`tSysViewSurveyMode_v12`, `0x491f80`, the presence's `+0x1c`), or none:
the first planet the empire gained there (slot 74, `0x6d9d60`), until a
system seat is finished on another (slot 14, `0x6d9d30`) or it is lost (slot
15, `0x6d9d00`: then the first of those left). So it is not always the
innermost: V at Drakka and IV at Tania on the turn-200 KLACKON save.

**Clicks (`0x48fb00`).** A planet picks it and refills the shown tab
(SURVEY `0x48ea50` and `0x58bee0`, FORCES `0x48f800`). A double click (two
releases on one planet under 0.5 s apart, `0x7336d0`) on the player's own
planet opens its planet screen (`0x491bc0`); a slow second click does nothing
and another's planet is only picked. The star (`SunButnR`, `0x490db0`) shows
`SystemLevel_SunInfo_Panel`, and a double click on it goes back to the map
(`0x491cb0`).

**The star's box** (`0x490db0`), on SURVEY and FORCES alike while no planet is
picked: the name 15 down in the black bar; `SUNCLS_D`, the class as on the
map's panel; `SUNTMP_D` "%solarTemp% deg K"; `SUNSZE_D` "%solarRadius:0.1%
Solar Radii"; `SUNMSS_D` "%solarMass:0.1% Solar Masses", both rounded to one
place; `SUNAGE_D` "%starAge% Million Years". RENAME is taken away, not greyed,
in a network game or with none of the player's planets there (slot `0x88`,
`0x6d53c0`), and grey while its box is open.

**What the view draws (9.26; checked against `system_voross.jpg`).**

* The planets lie on the map's diagonal: the angle of the rect's corner,
  `atan(533 / 796)`.
* The sun is a small movie, `Movies/Suns/<colour>Sun.bik` (128 by 128, 60
  frames, see-through), played round and round in the corner while GAME
  OPTIONS' diplomacy animations are on (`0x97a062`); else the still of that
  name, its lower right quarter (`Assets::sun`).
* A planet or moon is a ball with two maps (`0x48e3b0`): its surface and
  its clouds, by the names in body `+0x04` and `+0x08`, each with `_s`
  added. Body `+0x3c` is the map's column at the ball's left edge. The
  names are kept in the save and drawn as they are, whatever the climate is
  now; the port reads them (`system::Look`) and picks its own by the climate
  and the planet's number when there are none. They are rolled again ("When a
  planet's pictures change" below). A cloud's
  pixel is as solid as the stronger of its red and blue. The planets list
  draws the same ball; its light and shape are in "The lists' planet
  pictures".
* **When a planet's pictures change** (body slot 2, `0x6b0d50`; the roll is
  `0x6b0e60`). As a body is made, and at each move of the climate
  (`0x694c60`; a turn can make several, the drift back and then the paid
  ones). The old climate **cut** to whole numbers and the new one **rounded**
  are looked up in `TerrainMaps` (the first step not below, else the last);
  only when the cells differ is a row of `TerrainFiles` rolled, then one of
  `AtmosphereFiles` for the clouds, on the turn's dice. So a slow change
  can pass an edge unseen (77.6 rounds to 78, then is cut to 77) and leave a
  planet with its old climate's pictures: 49 of the 1,456 bodies of the
  turn-200 KLACKON save, Chi Caneri III and Klystron III among them. The rule
  gives what the original's autosaves show: over turns 30 to 100 all 248
  moves, over turns 196 to 200 all but 10 or so of 344, whose turns' separate
  moves were not replayed. Five of the 49 have never moved; why their names do
  not fit is not known. The port does the same (`terraform::repaint`) on dice
  of its own, so that pictures change no other roll. The original also keeps
  each drawn ball until that system's screen is opened; the port redraws.
* Moons go on the planet's ring, each past the last (`moon_places`).
* Left of a planet, from its corner down (`0x48de80`): special, seat of the
  government, listed as a colony target, listed as an outpost target, migration
  target (`orbit_marks`; "What shows a pick").
  The first is `Icon_PlanSpec`, the small green picture. It and the SURVEY
  panel's `SpecialR` read the planet's two name slots (`0x6b2a00`, planet
  slot `0x1cc`, `+0x138`), not its specials: a special that lost its name (a
  splinter colony found, a mine run dry, one paid off) shows in neither
  (`named_specials`). Achird V of the turn-200 save has such a splinter colony.
* The bar of the empire's figures (food, minerals, industry; `GalShlfR`,
  `0x958470`) is not there, on either tab. Each frame `0x4516b0` moves it its
  own height above the window while the galaxy map's display (`StarMapD`) is
  covered (`+0xdc`), and back to 0 when it is not. No option changes that, so
  the audit's E1 "resource bar kept" was wrong.
* A planet's name is only its name; the original adds no word for an order. The
  sent and policy marks above say what a colony ship or migration target does.
  The port still adds `(Battle)`, `(Invade)`, `(Bomb)` or `(Destroy)`: no
  counterpart was found in this view for orders the port gives here.
* The ring round the picked planet turns: 15 pictures (`target_sysLRG.ifl` and
  the like). In a still each game shows whichever is due: QA's two pictures of
  Achird I (2026-12-29) are the 6th and the 2nd of `target_sysLRG`, in the same place.
* Black holes and neutron stars keep the map's picture, four times as
  large; the original draws none.

**RENAME** on the star panel opens `SystemSurvey_RenameObject` (`0x490c20`)
and gives order 98 (`0x490660`, `Command::SetStarName`): not in a network
game, and only with a planet there.

**Tab bar.** `SystemLevel_Main_Panel` (root `SystemPl` at 1,480, 796
by 50): `SrveyMdR` SURVEY (`SYSSRVEY`) at 187,7 and `FrcesMdR` FORCES
(`SYSFRCES`) at 435,7. SURVEY is shown first (`0x58bcd0`); the shown
tab is disabled in colour 6, the other in colour 7.

**SURVEY.** `SystemSurvey_PlanetInfo_Panel` (the player's planets and
no one's) or `SystemSurvey_PlanetInfoOther_Panel` (another empire's,
with `CtrldByR` in place of income and shipyard), root `PlntInfo` at
7,263 (207 by 252, `pic_systembox01`), filled by `0x48ea50`:

| Rect | What |
|---|---|
| `DesirabR` | `PLHAB` word for the climate class plus one (`Unknown`, `Paradise`, `Sweet Spot`, `Green 1` ... `Red 2`) |
| `PopulatR` | `%d / %d`: people now and at most for the player's race, each times 1000, rounded; `PIFUNKWN` if not known |
| `DomPopuR` | `%raceName% - %percent%%`, or `CMNNONE2` |
| `MinrRchR` | `MINER` word |
| `AvgFertR` | `PLFRT` word of the average fertility of the poorer half of the regions (`0x6aed90`) |
| `PlntGrvR` | `PlGrv` word, coloured by how well the player's race works there |
| `PlntSzeR` | regions (`MOONS` format with moons) |
| `GrosIncR` | the player's own planets: income, `CMNNONE2` at 0; others `Unknown` |
| `SYrdCapR` | the player's own planets: `TAHULL%02d` of the shipyard's capacity less one (`TAHULL00` Lancer to `TAHULL09` Dreadnought) |
| `SpecialR` | up to two specials, or `CMNNONE2` |

The most people is planet slot `0x2ac` asked for the player's species (on
the player's own planets, for the people most of it are) and for the
planet's owner. So on a planet nobody owns the player's technologies do not
count, unlike in the Planets list ([population.md](population.md)). Income is gross product plus trade. The words are black. `PlGrv`'s
green is the darker one, (0, 123, 0).

The player's own planet also has `SystemSurvey_PlanetEcon_Panel` (root
`SysEconR` at 486,18, 313 by 313; `0x58bee0`). Its tab reads
`SYSECONS` "ECONOMICS OF: " and the planet's name (`PlntNmeR`).
`StrBankR` and `EndBankR` (`0x576ac0`) are the bank at the turn's start
(`+0x47c`) and the start plus tax income and grants less expenses, both
always short here (9.1k AU), not from 10,000 AU on. Each
build queue (`MiltBldQ`, `PlntBldQ`) shows three `BldItem` boxes, its
turns (`MltTurnR`, `PltTurnR`: `BLDQTURN`, `0x577250`), a slider and
`ToMiltQR`/`ToPlntQR` to the queue. `FndLvlsR` has the funding sliders
with `%.0f%%` of each share in tenths of a percent, six spending
categories 1 to 6 (`MiltFndR`, `PlntFndR`, `EconFndR`, `EnvrFndR`,
`RschFndR`, `DebtFndR`; the slider name table at `0x912458` is filled at
run time, so the order is read from the categories). `BuildAIR` is
Planet Econ AI. The shares are cut, not rounded, to whole percents, and
the last is what the others leave of the budget. A queue's ground unit
shows its technology's small picture (`0x574110`). Drawn and clicked by
`planet_screen::system_panel`.

**FORCES (`0x58b6e0`).** Hides the economics panel and lays
`SystemForces_TaskForces_Panel` (root `SysTFrcR` at 579,1, 211 by 454)
with title `SYSTFRCS` "TASK FORCES - %systemName%" (`TFSystmR`). Its box
`TFComndP` (2,39, 207 by 341) holds the tabs `2MyFrcsR` and `2EnFrcsR`
(OTHER FORCES, disabled with no other empire's task forces or ships there;
its planets do not count) and the
shown list panel, MY FORCES first. `ToTFCrte` has `GoGTrnsR` CREATE
GROUND TRANSPORT (`0x44db40` to `0x4b5e90`) and `GoTFCreR` GO TO TASK
FORCE CREATION (`0x44d9b0` to the task force creation screen
`0x4e01c0`); both are disabled unless the player's forces gather at the
star (slot `0x6c`, `0x6db980`: the capital's system, or a Mobilization
Center there), as the map's panel has them. Planets or ships there are not
enough: at turn 200 Drakka, Tania and Jobe have them, Tarsin and Solocka not. The port's task forces are made on the Shipyards FLEETS tab,
so GO TO TASK FORCE CREATION opens that.

`SystemForces_MyForces_Panel` (`MyTFrcsR` at 5,6 in the box, 196 by 330,
`pic_sysbox_lt`, `0x58b060`) and `SystemForces_EnemyForces_Panel`
(`EnTFrcsR`, `pic_sysbox_rt`, `0x58b430`): a heading (`Header`, MY
FORCES at 0,0 or OTHER FORCES at 87,0), the list `TFrcsRct`, the picked
force's details `TFrcInfR`, and on MY FORCES `DsbndTFR` DISBAND
SELECTED TASK FORCE (disabled until one is picked), `CColonyR` SEND
COLONY, `COutpstR` SEND OUTPOST and `SetMigrR` SET MIGRATION
(`0x589100`: colony and outpost disabled on the player's own planet and
read `SYSCNCLY` CANCEL COLONY once one is on its way; migration enabled
where the planet can be a target, reading `SYSCNMIG` CANCEL MIGRATION
once it is). The list (`0x58a290`) has the task forces, then the ships
in none (system ships), two to a row of 79 by 79 entries
(`SystemForces_TaskForce_Template`, icon `TFrcIcnR` 64 by 64 at 7,7).
Every system ship is an entry of its own: they are the system's list
(`tSystemImp` slots `0x14c`, `0x15c`: `0x6dc4b0`, `0x6dc4d0`), so a
planet's orbitals and the empire's reserve are not among them. The box is
174 by 155, so two rows nearly fit and the rest scroll (`ForceRows`; the
port moves a row at a time). The entry's backing (`c4white_semi`) has the
opacity 0 (`+0x40`) until it is picked, and the mission's icon its own size,
32 by 32, at the icon's lower right (placement 13). A button that cannot be
pressed (`0x734790`) shows its strip's fourth picture, with the words in the
disabled colour (`+0x9e`, `0x4e73`: 156, 156, 156 by the bits).
A task force shows its race's formation (`HumCircleCombat` under size
4, else `HumDeltaCombat`; `0x588e50`) and its mission's icon
(`icon_tf_LngRngAtk`, `ShtRngAtk`, `IndrctFire`, `Carrier`, `Recon`,
`Transport`, `Colony`, `Outpost`); a system ship `HumSysShip`
(`0x588ed0`) and `icon_tf_SysShips`. The race prefixes by species group
are Hum, Eth, Geo, Cyb, Ith (`Ich` for the system ship), Har, Ins, Sau;
the New Orions and monsters use `Ori`. Marks over an entry: a task force
to break up `pic_tfdisbanded` (`TFDSBNDD`), one sent to settle
`System_Forc_colon` (`TFCOLNZE`), a ship to be scrapped the first picture
again (`TFSCRAPD`). The button works both ways (`0x58a8ae`): pressed again it
takes the mark off, and a system ship is marked to be scrapped with it. The
details (`0x589460`) are
`SYSTFDET` "Name: %name% /pMission: %mission% /pCore: %numCore%,
Escort: %numEscort%, Picket: %numPicket% /pBelongs to: %empireName%
/pDestination: %dest%" (missions from `TFRCM`) or `SYSSSDET` for a ship
(`MISNL`). The destination of the player's own task force is the planet it is
sent to settle (its order's kind `+0x20` is 1: the planet at `+0x24`, by its
name), else the end of its route or of its lane (`0x49de00`), "Unexplored"
(`PLYUNSTR`) for a normal star not explored yet, and `CMNNONE2` ("None") when that
is the star on show; a system ship names the planet it is to settle, or
"None". Another empire's is `CMNUNKNW`. The COLONY and OUTPOST buttons pick the
entry again (`0x58a7f0`), so the line follows them at once.

`SystemForces_PlanetInfo_Panel` (`PlntInfo` at 7,361, 207 by 154,
`pic_systembox02`, `0x48f800`), "PLANET FORCES": the player's ground
units there (`GrdUnitR`), the planet's missile, beam and fighter bases
(`MslBaseR`, `BemBaseR`, `FgtBaseR`, its ` MisBase`, `FireBase` and
`FightBas` counts) and its orbitals (`OrbitalR`, `+0x274`). The port
counts the bases from the planet's buildings by name and the orbitals
as the holder's orbital-hull ships at that planet (`Ship::guards`).

`SystemOperational_*` (FORCES IN SYSTEM, BOMBARD, INVADE, COLONIZE,
CHANGE COMBAT LOCATION) are the view's panels during a battle; the port
does not draw them. Nothing in `moo3.exe` opens
`SystemOperational_SelectPlanet_Message_BS`,
`SystemOperational_TaskForce_List` or the `SystemSurvey_BuildQueue_Panel`,
and `SystemOperational_SelectPlanet_Message` and
`SystemOperational_TFList_Template` are named but never used.
`SystemOperational_PlanetInformation_Panel` (`0x494f20`: the planet's name
and a target ring) is opened by a click on a planet of a second system view
(`0x4951d0`, vtable `0x8ff870`). The star display and the galaxy map each
make one (`+0xbc`, `+0xe4`) beside the survey view, and neither ever puts it
on the screen, so the panel is never seen.

**The FORCES buttons with no planet picked.** What they are is mostly what
was left of them:

* FORCES as it opens (`0x58b060`): SEND COLONY lit unless a hostile empire's
  force is there (`0x95903c`, `0x5be180`), SEND OUTPOST lit, both grey if
  star slot `0x34` is 0 (probably its planets; not confirmed), SET MIGRATION
  grey. `0x589100` then sets them for the picked planet, if there is one.
* A click on the star (`0x490db0`) greys SET MIGRATION and leaves the other
  two as they are, words too: after the player's own planet both are grey
  (Drakka, Tarsin), after a planet on the list CANCEL COLONY stays.
  `SystemView::kept` in the port.

A press on a lit one (`0x58a7f0`) puts `SystemForces_SelectionPrompt_Text`
(`TFrcMsgR` at 176,60, 407 by 19) over the map: `SYSSLCT0` "SELECT A PLANET TO
COLONIZE" or `SYSSLCT1` "...TO CREATE AN OUTPOST ON", whose last word does not
fit and is not seen (the port cuts the words at the rect's edge; by the code
the prompt is over the panel beside it). `SYSSLCT3`, for migration, can not
come up, and `SYSSLCT2`, to assault, has no button. The button waits in
`0x9e361c`; the next planet clicked (`0x48fa96`) takes the prompt off and
presses it again. A click on the star and a change of mode (`0x588f20`) drop
it. In the port: `SystemView::press_force_button`, `answer` and `prompt`.

## Panels that can be dragged

`SMPLDRAG` (handler `0x709ee0`, drawn by `0x70a380`) makes a panel one the
player can move. Four have it:

| Panel | Place in the map's area | Size |
|---|---|---|
| Fleets (`TFrcComR`) | 15, 15 | 203 x 323 |
| Star system, FORCES (`SysTFrcR`) | 579, 1 | 211 x 454 |
| Star system, ECONOMICS (`SysEconR`) | 486, 18 | 313 x 313 |
| Battle, task force command (`TFrcCmdP`) | - | nothing opens it |

* **Held.** A left press picks the panel up. The panel stays; a copy of it at
  half strength follows the pointer. While one is held no other rect reacts
  (`0x70c630`, count `0x9eba0b`).
* **Let go.** The panel goes to where the copy is, moved back inside its
  parent (`StarDspR`, 796 by 533 at (2, 22) of the screen): first not under 0,
  then not over the parent's size less its own.
* **What picks it up.** The press goes to the topmost rect with an `EUINSLCT`
  of 2; one of 3 lets it through. So buttons, lines, arrows and thumbs work as
  ever, and the ground, the headings and the scroll track pick the panel up.
  The track pages the list as well (`0x7061a0`).
* **ECONOMICS is 3 pixels too wide for its place** (486 + 313 = 799), so any
  press on its ground moves it 3 to the left as it is let go.
* **In 1.3** a press alone leaves ECONOMICS where it is, and a scroll track keeps the press
  for its list ([plan](../plans/planet-screens-1.3.md)).
* **How long it stays there.** Nothing is saved. The fleets panel keeps its
  place when another ship picture is clicked (`0x44cfc0`), and loses it when
  closed. ECONOMICS keeps it for another of the player's planets at the star
  (`0x58bee0`); another's planet, the star, FORCES (`0x58b6e0`) and leaving
  (`0x58be50`) end it. FORCES loses it with SURVEY (`0x588f20`) and leaving.

Ported in `moo3_client::panel_drag`. One difference: the original's copy is
taken off the screen, with whatever shows through the panel's edges; the
port's is the panel's own pictures.

## Not done

* What the rect's other own fields, the transform's three `u16` and most
  hooks' fields mean. Names will come as the screens of plan 6.4 need them.
* `SMSTTILE` is drawn as one stretched picture; the original probably
  stretches only its middle.
* Four small buttons whose picture is not the size of their rect and whose
  kind has neither stretch bit are drawn over the rect; the original draws
  them at their own size (`0x775d30`): `but_scrollthumb` (11 by 10 in 20 by
  10), `but_add` (26 by 42 in 26 by 40), `but_upscroll_sm2` (16 by 8 in 16 by
  10) and `but_acdn-sm2` (19 by 27 in 17 by 20).

## The lists' planet pictures (`0x48e3b0`)

The planets list and the system screen draw their planets with one routine,
`0x48e3b0` (from `0x4c9910`; `0x4872da`, `0x48e870`, `0x48e990`). It is not
the turning globe of the planet screen and the battles. The ball is as tall
as the small map (`<name>_s.png`, 360 by 90 or 368 by 92, four times as wide
as tall), then shrunk into the rect.

* **Maps** (`terrainmaps.txt`): the ground from `TerrainMaps` and
  `TerrainFiles`, the clouds from `AtmosphereMaps` and `AtmosphereFiles` by
  the same steps of climate; `x` is no clouds. When a planet's climate
  changes step the row of each is drawn by lot (`0x6b0e60`) and kept in the
  save. A destroyed planet has `PIANSSFire3`.
* **Turn**: the planet's own number (`+0x3c`) is the map's column at the
  left; one that is 0 or past the map's width gives a random column.
* **A row** (`0x4f3930`) of `W` pixels starts at the turn plus the row's
  inset. Pixel `i` at `t = pi * i / W` has a step of `1.2 - sin(t)`, scaled so
  the steps would sum to `2D`, half the map. A step below 2 is raised to 2 and
  the row moves on by that, so it shows more than half: the middle of a
  90-pixel row has column 112. The pixel is the average of 2 to 4 columns
  round its place (3 at most for the ground, `0x4f4350`). All are cut off to
  whole numbers, not rounded.
* **Light**, in 31 parts: full up to `0.7 pi` (`0x909ea0`), then falling to
  none at `0.9 pi`. The ground never gets less than 20 parts of 32, the
  clouds (`0x4f3e40`) 24, so the right end is a flat, darker band.
* **Clouds** cover by their brightness, the larger of red and blue.
* The two pixels at each end of a row are a quarter and a half as bright, the
  last made from its neighbour. The clouds' pass does this again and mixes a
  quarter of the row's end into the third pixel.

The port (`planet_ball.rs`) does the same in 8 bits a channel, with the maps'
names and the turn from the save (`system::Look`) or, without one, by the
climate and the planet's number. A number past the map's width goes round.

## Slider bars (`UISLDRBR`, `0x713880`)

A bar fills its rect with its colour from the left edge to
`round(value / most * width)`, over the full height. The school line's is in
`FundLvlR` at 16, 1, 74 by 15, in colour 992, pure green; `0x458180` gives it
the share out of 100. Its marker (`UISLDRTM`, kind 5, `0x705b60`) has its
middle where the bar ends: `share * 74 - 7`. The port fills
the bars its view names, in the colour it gives (`View::bars`).

## Interface sounds

`Moo3Sounds.txt` (in the spreadsheets) is a list of `CODE:file` lines. The
code has eight characters, and the file is under `Sound/UI sounds`.
`tGameStateMain_v3` loads the list (`0x72a5f0`), and each code becomes a
64-bit key, its first character in the low byte (`0x6f0960`). A
control's sound comes from its class's vtable slot 44, which turns an
event into a code:

| Event | Buttons (`0x734ad0`) | Panel tabs (`0x736c80`) | Lesser accordion (`0x729340`) | Drop-down menus (`0x6fed60`, `0x725820`) | Drop-down choice (`0x6fdc30`) |
|---|---|---|---|---|---|
| 0, rollover | `BTTNROVR` (`butroll`) | `APRTROVR` (`aperbutroll`) | - | - | `DDWNROVR` (`pulldwnroll`) |
| 2, press | `BTTNDOWN` (`butmsedwn`) | `APRTDOWN` (`aperbutmsedwnA`) | `ACRDDOWN` (`accordmsedwn`) | `DDWNOPEN` (`pulldwnact`) | - |
| 6, open | - | `APRTOPEN` (`aperopen`) | `ACRDOPEN` (`accordrollA`) | `DDWNCLSE` (`pulldwnclose`) | - |
| 7, close | - | `APRTCLSE` (`aperclose`) | `ACRDCLSE` (`accordrollB`) | - | - |

The buttons are `tCallBackButtonInt32`, `tCallBackButtonAuto`,
`tGraphicButtonBase`, `tValueSpinnerButton` (and the spinner,
`0x700ad0`, through it), `tThumbAdjustButton`, `tDropDownMenuBase`,
`tApertureEffectCallBackButtonAuto` and the accordion list and panel
buttons. The panel tabs are `tSmartApertureButtonAuto`. `QLSTSLCT`
(`quelistselect`) is played directly by about 20 screens when a queue
list item is picked. `TEXTENTR` (`0x7309ca`) belongs to the text edit
field, and `RBTNDOWN` (`0x700d81`) to the radio buttons. No code in the
exe uses the slider, arrow, `TEXTDRAW`, department, `DROPTRGT` or
lock codes, so those files never play.

The port (`screen::press_sound`, `Area.press`) plays a press with its
control's sound, and a main-screen tab also plays its panel's open or
close. For the rollovers, every layout drawn keeps its clickable rects
with the frame (moved onto the window as its pictures are), and the
pointer moving onto another of them plays its sound
(`screen::rollover_sound`, `shown_under`): buttons `butroll`, panel tabs
`aperbutroll`; drop-down menus, accordions and radio buttons none.

The radio buttons' sound function (`0x700d50`) gives `RBTNDOWN`
(`radbutselectC`) for event 2 only, so a radio button presses with it
(`SMVALBTN`). The text field plays `TEXTENTR` (`textentryfield`) after
each character it takes (`0x7309c9`, unless the flag at `0x933a90` is
set; the screens that set it are the test screens, the planets screen and
the loading screen). The port plays it whenever a character goes into a
text box (`setup::take_typed`). `QLSTSLCT` (`quelistselect`) is played
by about twenty screens' list callbacks when an item is picked; the
port plays it for a click on any list's row (`Table::row_at`). An open
drop-down list plays `pulldwnroll` as the pointer comes onto a line and
`pulldwnclose` at the click that closes it (`dropdown.rs`).

### The selected star's panel (plan 7.14, C part 2)

`0x56edc0` lays out `SectorLevel_SystemInfo` (a star the player has
explored, at the near zoom) or `GalaxyLevel_SystemInfo` (the small marker)
as one object, placed so that the middle of its own rect (`SystInfo`, 94 by
166; half of `+0xa4` and `+0xa8` taken off the star's place) is on the star,
what is left over a whole pixel cut off.
Its ring (`AnimTarg`, 94 square at 0, 34) so stands 2 above it. The port had
the ring's middle there until 2027-01-01, and its words moved by hand: the
title 2 up, the other lines 4 down, from a time when the text's own drop
(`SRTEXT` field 11) was not applied. They stand where the layout puts them
now: at 800x600 the type line is 9 under the name and ends clear of the icon
box, as seen in the original (T15, Milonni). Which one goes by the map's names being on (`+0xe8`), the
caller's fourth argument being 0 and the star's map entry flag (`+0x28`),
the flag that names the star on the map ("Which stars the map names"
above): an unexplored star no contacted empire holds a planet at gets only
the small marker, as an unexplored neutron star in the
turn-100 save does (plan 8.3). The port shows the panel, with its ring on
the star, when `main_screen::panel_opens` (that flag, `scene::star_label`)
holds, and the small marker otherwise; with no panel its buttons take no
clicks. On a map zoomed far out it is the small marker always (see "How
close the map gets" below).

The small marker has one text (`SystNmeR`): the star's name if that flag is
set, or if it is a black hole or a neutron star (slot 22 is 1), else its
class. So a star the player knows nothing of reads "B2 II (Blue-White Bright
Giant)" and keeps its name (`main_screen::marker_words`).

The panel is part of the map: the bars at the top and the bottom are drawn
over it and take the clicks there.

**What takes a press on it.** Only its two buttons, and the bar of its list
when that shows. A press goes to the frontmost rect whose `EUINSLCT` is 2
(`0x70bdb0`, `0x6effa0`; bit 0 of the value leaves the rect out while a game
runs), and the name, the list and its lines, the frame, the line and the ring
are 3. So the rest lets a press through to the map (`StarDspR`, 2), which
picks a star or a ship picture (`0x567c00`, `+0xc0` and `+0xc4`) only while
the press is its own (bit 0 of the rect's `+0xb0`):

* a star under the panel is picked and the panel goes there; the star picked
  already stays, or opens its system on a double click;
* with task forces picked in the fleet panel, they are sent to it (`+0xdb`,
  `0x56edc0`, `0x44d290`), and the star is not picked;
* an empty spot closes the panel (`0x56edc0` with -1), and so does a ship
  picture, as no star was found: the star's panel and a fleet panel opened by
  a click are never up together;
* a grey button still takes the press and does nothing.

The pointer finds a star by the same test, so what lights up is what a click
takes. The right button is not asked where it is: a drag of the map starts
over the star's panel, the fleet panel and the bars alike (`0x9eba3d` bits 8
and 0x20). The fleet panel's own ground (`TFrcComR`) is 2, so it takes every
left press on it and hides the stars under it from the pointer. Ported
(`Hud::on_panel`, `star_panel_click`, `main_screen::PANEL_BUTTONS`).

* `StarNmeT` is the name (an unexplored star's is its class instead);
  `StarTypT`, the title's second line, is the class from `0x490220`:
  `SUNCLS_D`, "%specClass%%colorClass% %luminClass% (%specClassDesc%
  %luminClassDesc%)", such as "G2 V (Yellow Dwarf)". The colour word goes
  by the spectral letter (O Violet-White, B Blue-White, A White,
  F Yellow-White, G Yellow, K Orange, M Red, `SUNCOL*`), the size word by
  the luminosity class (`SUNCL_IA` Hypergiant to `SUNCL__V` Dwarf). A save's
  stars have only the letter; the digit is the place of the star's
  temperature in the letter's row of ten at `0x8febe0`, 10 if it is in none
  (Orion, 5300, is G7).
* `SInfoLst` takes one `SectorLevel_CivForcesInfo_Template` line for each
  empire there: `CivIcon`, the empire's flag picture in its colour (the
  port colours `pflagNN_g`), `CivNameT`, `NumPlntT` (`PLYPLNTS`, "Planets:
  %numPlanets%, %plntsWOutposts%") and `NumShpsT` (`PLYTFRCS`, "Ships:
  %numShips%"), 37 apart, and nothing else: no planets, no heading, and a
  scroll bar only when the lines need it.
  * The first number is the empire's planets there; the second the planets
    nobody owns on which it holds a region with people (`0x6ad800`). The port
    also counts its own outposts there, whose planets it gives an owner.
  * Ships are the empire's system ships there (`0x6dadb0`) and the ships of
    its task forces at the star (`0x49ca90`); star ships in the reserve are
    not counted.
  * **The lines are written as the panel is made, and not again while it is
    up.** `0x56edc0` returns at once for the star it already shows (`+0x34`),
    so a click on that star changes nothing, and neither does the `b` key
    (`0x566fd0` does not touch the panel). It reads the star's own list of
    task forces (star slot 57, `0x6b8830`, `+0x138`), which is live: ACCEPT on
    SHIP TASK FORCE puts the force there (`0x49bc30`, star slot 55
    `0x6d7a40`) and its ships in it (order 55, `0x5a27d0`) at once. That order
    could only wait if `0x9eba46` were set (`0x5ffaf0`); nothing found writes
    it. So with Achird's panel up (KLACKON, turn 200, "Ships: 14") a force
    formed there leaves it at 14; closed, or another star picked, and opened
    again it says 15. A new turn and a load make the map anew (`0x450220`).
    QA saw the 14; that a panel closed first says 15 is read from the code.
    Every empire's line is of that moment, so foreign ships too. The ship
    pictures on the map are another list ("The map's list of ship pictures is
    kept"). Ported (`Hud::pick_star`, `star_civs`).
  * Up to three empires with the most planets come first, then those with
    only regions, then those with only ships.
  * Nothing asks what the viewer knows (original bug 118). In 1.3 the port
    does: planets found and ships seen only, and "Planets: ?, ?" for an empire met at a star not explored
    (`moo3_client::found`, [plan](../plans/show-only-found-1.3.md)). Orion, Solocka,
    Hapi, Voross, Quinnipiac, Amoont and Algol-A of the turn-200 save read as
    the original's.
* `AnimTarg`'s `ANIMBMP` plays `target_lg_galaxy.ifl` (15 frames) at its
  field 6, 0.05 seconds a frame; the port now plays every `ANIMBMP` so.
* Its list (`SInfoRct`, 159 high) has a bar with a track of 130 once the
  empires' lines, 37 apart, do not fit: from the fifth on (`SCRRHOOK`,
  `SInfoThm`). It takes the clicks on it; the rest of the list leaves them to
  the map. The port's wheel stays the map's there: what the original does with
  a wheel over a long list was not seen, no save at hand has such a star.
* The domination ring (`DomRingR`, `pic_dominationring`) is white, and each of
  those three empires colours its part of the star's planets, from the right
  and clockwise (`main_screen::domination_ring`).

### SitRep and Game Options (plan 7.14, D)

`TRISTILE` (`tTripleSmartStretchTile`) keeps its corners as `SMSTTILE`
does: the port drew it stretched whole, which turned the SitRep's
FILTERS box (`FiltersR`, `b2iii_2pb`) notch into a long slope and widened
its pinstripe. Both are now drawn in nine pieces.

The options screen's back button (`CncelRct`) says BACK TO MAIN MENU from
the main menu and `OPTCNCL2`, BACK TO GAME, from the game menu.

### System and planet screens (plan 7.14, E part 1)

The system screen's survey panels (`SystemSurvey_PlanetInfo_Panel` and
the others) and `SystemSurvey_PlanetEcon_Panel` have black words, as their
layouts say. (This once said light: the audit's `StarSystemScreen_New` and
`_Original` pictures have each other's names. Undone with 9.26.)
The planet's name (`PlntInfo`, flags `0xa2`, 15 down) sits in the middle
of the panel's black bar.

The planet screen's unrest picture (`UrstIcon`, `ico_plnts_revolt2` in the
layout) follows the worst region's state as the top bar's does.


### Screenshot audit F part 1 (Technology, Finance, Empire, Foreign Office)

- The RESEARCH tab names schools with `wsTechScreen`'s short names
  (`SchEconB`, `SchMathm`, `SchEnerg`, `SchBioSc`, `SchPhySc`, `SchSocal`),
  writes levels as `L3`, lights the picked school's line white
  (`c4white_1pb`) and the picked possibility with `c4white_semi`, and names
  the school on the first line of `UpcomngR`. The two research figures go in
  the `EUINRect` at 275, 0 inside `RPAvailR` and `RPExpecR`; next turn's
  estimate is not ported yet (a dash).
- A tab's word colour carries into the rects inside it (Finance's LEDGER,
  whose words sit in a child rect).
- `but_lefttab` and `but_righttab` (127 wide) are drawn smart-stretched over
  wider rects, so their rounded end stays its own width (DEVELOPMENT PLANS).
  It is their kind that says so, as for every button: see G part 1.
- Text flag `0x400` (only the FOREIGN OFFICE title and three others) draws
  one line and drops "/p": the title is `FOREIGN /pOFFICE`, and the original's
  own queue of texts holds it with one blank (QA 340).
- Text flag `0x800` draws the words twice, first a copy in black, half as solid
  (`0x93a6c8`), 1 pixel right and down (`0x72dc40`): the bottom tabs, the top bar, the
  main menu.
- A text's x is cut to a whole pixel of the 800 by 600 screen, as its y is
  (`0x75e161`).
- A rect's `SMSTTILE`/`TRISTILE` goes under its other hooks: the forced
  labour radio group lists its buttons before its tile. One listed after a
  `BINFODSP` goes over the pictures, as a frame: `c4white3_1pb` round each
  ship in the star system's FORCES and in MILITARY INFO's SPACE list.

### Screenshot audit F part 2 (Personnel, Foreign Matrix)

- The relation colours, as the FOREIGN MATRIX legend shows them in five
  bits a channel: Alliance (0, 31, 0), Non-Aggression Pact (0, 0, 31), Trade
  Agreement (31, 31, 0), Diplomatic Channels (31, 31, 31), Enforced Peace
  (31, 14, 0), At War (31, 0, 0). The port's player colours are in another
  order, so the table is written out rather than looked up.
- A greyed button (frame 3) has grey words, 156, 154, 156, and so has a
  greyed tab: one routine turns all the words on a button to their greyed
  colour (`0x734790`). LIST OF SPIES greys AGENT INSERTION so while the picked
  spy is away, and the star system screen OTHER FORCES.
- The espionage lists (`espSRNIA`, `espSRLis`, `espSRRmA`) sit on pale
  panels and take dark words.

### Screenshot audit G part 1 (Planets, Victory)

- A button's first byte holds flags (`+0x39`), whatever its class
  (`CALBKATO`, `CALBKI32`, `SMRTAPTR`, `SMVALBTN`): 2 greyed;
  4 or 8 smart-stretched over the button's rect (`0x734460`, drawn by
  `0x733b80`), else the picture is drawn at its own size. The layouts have
  476 of kind 1, 6 of kind 3, one of kind 5 (the senate election's ABSTAIN)
  and 9 of kind 9. In a radio group (72 in the layouts) only ABSTAIN names
  another picture than the group's.
- The planets screen's order buttons are of kind 9 (the only ones) with `but_radio02_2pb`: a button the size of
  its rect, smart-stretched, greyed (frames 2 and 3, grey words) until a
  planet is picked, then each by the planet ("Filters, details and order
  buttons" in "Planets screen").
- The LOCATION tab's map is 0.65 pixels a parsec whatever the galaxy ("Scale and
  place" under "Planets screen's LOCATION tab").
- The victory overview opens on the first empire of its analysis list ("The
  Victory screen's figures"): the player's own only until it meets the New
  Orions. Military-Political Economy is the empire's war footing,
  forced labour shows Allowed or Disallowed, Heavy Foot one decimal; the
  relation lines read N/A for the empire itself. A policy picked this turn
  (economy, government, labour) shows here at once: `0x6faf70` runs the
  order on the player's own game (seen).

### Screenshot audit G part 2 (Shipyards FLEETS)

- `FleetList_ForceItem`'s root tile `c4disabled_1pb` (grey 110) does not show
  in the original's rows: its cells' `c4black2_1pb` is a border with a clear
  middle, so the list's pale ground (173, 195, 222) shows through. The port
  leaves the root tile off (`View::unlit` by `name@x,y`).
- Each cell cuts its words at its right edge (`View::clip`).
- The ships list's Size column names the hull class, `TAHULL{nn}` with nn
  the design's hull size less one (`TAHULL00` Lancer).
- `FleetList_ButtonsShips` (Scrap Ship, Scrap Design, Scrap Obsolete, Cancel
  One, Cancel Design, Cancel All) shows for the reserve and a system's ships
  (they work since QA round 15, below).

### Screenshot audit E part 2 (planet screen)

- `PlntImgR` (208 square) is filled at run time with the planet: the port
  draws its climate's map on a lit ball (`Canvas::globe`, not the lists' ball) inside
  the value ring, turning with the model clock.
- `LSACRBTN` is a panel's heading bar (the fourth frame, with grey words, when
  disabled, as PROPOSE NEW BILL in an election): `but_vacdnup_1pb`, four frames of 24
  high and a guide column; the port draws the first frame smart-stretched,
  so the ^^ mark keeps its size at the right.
- `PStrBtnR`'s `but_acdn-lg2_2pb-m` is smart-stretched like the side tabs.
- The top bar's treasury piece (`but_au`, 48 wide over 239) and the SHIP
  DESIGN tabs (57 wide over 162) are such buttons too. Stretched whole, their
  45-degree ends ran over the whole piece and let the stars through.
- PLANET CLASSIFICATIONS shows the planet's two classes (`standing.classes`,
  names from `PLCLS`) in `PlClsD1R` and `PlClsD2R`.
- Planet Size reads size over moons (corrected in 9.24), Population people
  over the most the planet holds for them.

## Shipyards: the design tabs and FLEETS, traced again (8.7)

The visual QA of the turn-100 save, and cthis's screenshots of the
original (`docs/Screenshot Audit/Project Screenshots/Shipyard Button`),
showed SHIP DESIGN opening on NEW DESIGN, where the port (QA v16) opened
on CURRENT DESIGNS. The flag was read the wrong way round.

### Which tab is which

`0x51cba0` hooks the design panel's buttons by their run-time names
(two four-character halves, `'SDBu'` + `'tn11'`): `SDButn11` calls
`0x5179f0`, which sets `0x90b084` to 1 and calls `0x517320`; `SDButn12`
calls `0x5182b0`, which sets it to 0, clears `0x958e80` and calls
`0x518200`. `0x518200` hooks `shdChHiO` (Hide Obsolete, `0x518110`) and
`shdBtMaO` (MARK OBSOLETE, `0x518140`), which only CURRENT DESIGNS'
layout (`Tab10006`) has. So **`0x90b084` = 1 is NEW DESIGN**, 0 is
CURRENT DESIGNS, and it starts at 1 in the data: the screen opens on
NEW DESIGN, as the original's screen shows. `Tab10006`'s root rect is
itself named `Tab00006`, which is why `0x517cd0` looks for `Tab00006`
and then its `SR000000` list: only the swapped-in CURRENT DESIGNS layout
has that list, so in NEW DESIGN it returns at once.

### `0x517320`, a tab opened

- NEW DESIGN (flag 1): `0x4ff1e0` starts an empty design, then
  `0x5092b0(0, -1, -1, -1)` lists every design (obsolete ones too) and
  `0x5099a0` copies the **last** one into the work design (its size,
  class, mission, armour and parts), or `0x504480` makes a default when
  there are none. `0x516b40(1, 1)` then shows it: the drop-downs
  (`SDDDMnu0`-`2`) get its size, class and mission, the NAME box the
  last design's name (`SysCorOut098` in cthis's turn-26 screenshot), the bucket its
  parts with the first line picked, and CONFIRM DESIGN (`SDButn06`) is
  shown. CLEAR QUEUED (`ClrQuedB`) is hidden (`+0x9c`).
- **The copy leaves out what the empire has not researched** (`0x5099a0`,
  both tabs, 2026-12-28). Each frame part (hull size, hull style, armor class,
  thickness) is looked up in the catalog by its technology (`+0x10`) and put in
  from there; one not found is dropped, and the totals are worked out without
  it. The other parts are copied as they are. The Evon save of turn 20 knows
  No Armor and Light Armor only, so its "Defense Base" (Very Light) opens as
  "Titanium", 10 AU, 100 points, deflection 2.00, 308 AU; with Very Light known
  (Trilarian turn 41) it is 8 AU, 50, 1.00, 305 AU. SELECTED ITEM INFORMATION
  names the class and thickness last put in any design (`+0x130`, `+0x12c`):
  No Armor on NEW DESIGN, as `0x4ff1e0` puts the first in; on CURRENT DESIGNS
  that of the design picked before (`original-bugs.md`, 208).
  The parts' first line takes the name from the work design's header (`+0x38`),
  which the constructor `0x49e830` does not clear: without a thickness it shows
  what was in that memory. Picked one after the other in the original
  (2026-12-29), the Evon designs read "Titanium No Armor" at first, then
  "Titanium #" and "Titanium # #" for the same designs. The port names the
  thickness last put in, as the pane does (213).
- CURRENT DESIGNS (flag 0): the three drop-downs are the filters (Ship
  Size, Mission, Stealth, all ALL); `0x517cd0` fills `SR000000` with a
  `CurrentDesignEntry` for each design the filters let through
  (`0x5092b0(hide obsolete, size, mission, stealth)`), picks the first
  (`0x517c10`), and shows CLEAR QUEUED. CONFIRM DESIGN is greyed
  (`0x516950` turns `SDButn06` off) until the design's parts are changed; see
  "Ship Design: editing on CURRENT DESIGNS (8.7)".

### What both tabs show (`0x516b40`)

- **Bucket** (`0x5094c0`): first a line with the armour class and
  thickness names ("Titanium Very Light Armor"), then each part from the
  design's second item on as `%02d name` ("01 Life Support"); the first
  item is skipped. At most 24 lines. Each line keeps a kind: 0 for the
  armour line and required systems (`ShReqSys`), 2 for parts that stack
  (`ShWepSys`, `TAMISRAK`, `FtrChass`, `ShpMItem`), 1 for the rest. This is
  the item's category (`+8`): Life Support's class is only `ShipItem`, and
  until 2026-12-29 the port went by that and left REMOVE ITEM lit on it,
  though pressing it did nothing.
- **Picked line** (`0x516630`, `0x958e84`; one for both tabs, see "The
  picked part goes along (8.7)"): lit with `c4white_semi`;
  kind 0 greys +, - and REMOVE ITEM (`SDButn07`-`09`), kind 1 greys + and
  -, kind 2 greys + at 999 and - at 1. It also fills SELECTED ITEM
  INFORMATION (`0x500b80` writes the part's description template with
  `%Unicode%`, `%SystCost%`, `%Speed%` and the rest, `0x516290` lays it
  out as `ShipDesign_ItemInfoLine` rows). Ported; see "SELECTED ITEM
  INFORMATION (QA round 15)".
- **Details** (`0x5006a0`): line 1 the size, class and mission names
  (two spaces apart); line 2 `SDSMCost` and the cost rounded
  (`BUDGXXAU`, "Cost: 470 AU"); line 3 `SDSMSSpd` "System Speed: n Gm/s"
  only when above 0, then `SDSMWSpd` "Warp Speed: n LY/s" only when above
  0, both rounded.
- **Capacity** (`0x516410`, `SDText05`): `"%d / %d"`, the space used and
  the hull's capacity **less one** (198 / 199 where the port said 198 /
  200). The bar fills by used over the whole capacity, red past it.
  Kept as the original shows it (`original-bugs.md`).

### MARK OBSOLETE and Hide Obsolete

`0x518140` flips the picked design's obsolete flag through `0x50a760`:
an AI command of type `0x51` (design index, on or off), which drops any
earlier one for the same design this turn. With Shift held, setting the
mark also calls the empire's slot 69 (`+0x114`, `0x6b5970`, each planet's
`0x6a9430`): of the first three items of every military queue, the design's
ships nothing was put into go, and those begun are marked to be scrapped.
CLEAR QUEUED (`ClrQuedB`, `0x516ac0`) does the same without the mark, the
begun ones only with Shift (`Command::ClearDesignBuilds`). The list is then
built again (`0x517cd0`). Hide Obsolete (`0x518110`) sets `0x90b088` and
builds the list again. The list marks obsolete designs with `SDSCSLOB`.

### FLEETS

- `0x515440` (as the tab opens, `0x5160b0`) keeps the picked line if it
  is still listed, else picks **the first**, so the list always has a
  line picked and its ships listed (`0x515c40`, `0x514770`, which also
  picks the first ship row, `FleetList_ShipHL`).
- Costs are whole numbers: the rows' `sdfFIMaC` (`0x514d50`) and the ship
  rows' `sdfSIMaC` (`0x514310`) take `fx_to_int` of the upkeep, so 11.6
  shows 11.
- A ship row (`FleetList_ShipItem`) shows `SDSRPLIO` (OBSOLETE, red, over
  the name and size) when its design is obsolete (`0x512930`), and
  "SCRAP: n" (`SDSRSICR`) for reserve and system rows with ships marked.
- `0x515a70` puts `FleetList_ButtonsShips` under the ships for the
  reserve (kind 0) and a system (kind 3), `FleetList_ButtonsTF` for a
  task force, nothing for the Delay Box. The six buttons (`0x5157d0`)
  only change marks on the picked ship row: Scrap Ship adds one
  (`0x512a00`), Scrap Design marks every ship of the row (`0x512a20`),
  Scrap Obsolete does that for each obsolete row, Cancel One takes one
  off (`0x512a40`), Cancel Design and Cancel All clear the row's or every
  row's marks (`0x512a60`). The turn scraps what is marked; see "FLEETS:
  short names, rows and scrap marks (QA round 15)".

## Ship Design: the item panels (8.7)

Traced for plan row 8.7 (`docs/plans/8.7-ship-design-panels.md`). The work
design is the designer object at `0x958e7c`; its lists of parts are the
port's `designer::Catalog`.

### Who opens a panel, and who closes it

`0x51cba0` hooks the four buttons: WEAPONS (`SDButn14`) `0x51b4d0`, ENGINES
(`tn15`) `0x51bb30`, DEFENSE (`tn16`) `0x51beb0`, SPECIALS (`tn17`)
`0x51c960`. Each hooks its own CANCEL (`tn19`) and CONFIRM (`tn20`).

- While a panel is open (`0x51b170(1)`) these are greyed: +, -, REMOVE ITEM,
  AUTO-BUILD (`tn21`), CONFIRM DESIGN (`tn06`), the NEW or CURRENT DESIGNS
  tab that is not open, Hide Obsolete and MARK OBSOLETE. `0x51b170(0)` puts
  them back; +, - and REMOVE ITEM go to the states of the picked line
  (`0x958e78` to `0x958e7a`). The Size, Class and Mission boxes are left
  alone.
- CONFIRM DESIGN is put back only if it was lit when the panel opened. Each
  opening (once, as the slide starts: `0x73613e`) notes in `0x958ebd` whether it is
  grey (`+0x39` & 2). A tab pressed with another panel open queues behind it
  (`0x735780`, `0x9d8eac`), and `0x51b170(0)` returns at once while one waits to open.
  So the second panel finds the button grey from the first, and leaves it grey
  once shut (`original-bugs.md`, row 189). `0x516b40` lights it: AUTO-BUILD, +, -,
  REMOVE ITEM, a panel's CONFIRM, the tab opened. The Size, Class and Mission
  boxes (`0x5177e0`, `0x517820`, `0x517860`) do not call it. No code greys the
  button for the capacity. Seen by QA in the running original (KLACKON turn 200):
  WEAPONS, ENGINES, CANCEL leaves it grey through a size, a mission and one more
  WEAPONS and CANCEL, and a press on it does nothing; without going from panel to
  panel it is lit at 814 / 574. What lights it again is read from the code.
- CANCEL (`0x518a80`, `0x51b650`, `0x51bcc0`, `0x51c3b0`) only presses the
  panel's own button shut. CONFIRM does so too, then adds the part, picks the
  armour line (`0x958e84` = 0), marks the design changed (`0x90b080` = 1) and
  shows it again (`0x516b40(0, 0)`).
- The NEW and CURRENT DESIGNS tabs (`0x5175f0`, `0x517630`), CLOSE and
  AUTO-BUILD (`0x5179a0`) ask DISCARD CHANGES? (`SDSTXT20`) while the design
  is marked changed ("Ship Design: naming, confirming and marking").

### What CONFIRM does

| Panel | Code | Adds |
|---|---|---|
| Direct fire | `0x518ac0`, `0x508850` | the weapon, at place 1 (right after the empty space) |
| Missiles | `0x507670` | the rack, at place 1 |
| Fighters | `0x50acc0` | the fighters, at place 1 |
| System Drive | `0x51b690`, `0x506e70`, `0x508810` | the engine at the speed in the box, last |
| Warp Engines | `0x507060` | the warp drive, last |
| Defense | `0x51bd00`, `0x5087c0`, `0x508ae0`, `0x508be0` | the shield if ADD SHIELDS is ticked, last; then always the armour class and thickness |
| Specials | `0x51c3f0`, `0x508880` | the picked special, last; nothing when no line is picked |

`0x506910` adds by the class's `Pick_Limit`: 0 and 1 replace the part of that
class, 3 refuses the same part twice, 2 always makes a new line (the same
weapon twice is two lines). **Nothing refuses a part that does not fit**: the
capacity goes over and red. ADD SHIELDS unticked adds none and does not take
the design's shields out (`original-bugs.md`).

### Weapons

The panel opens on DIRECT FIRE (`0x51afb0`; `0x958ebc` is 2, MISSILES 1
`0x51adb0`, FIGHTERS 0 `0x51abf0`). Every list opens on its first line and
every count on 1. The lists are the catalog's (`+0x530` on), in its order.

- **A technology picked** (`0x5191b0` and `0x5070d0`, `0x519550` and
  `0x507360`, `0x51a000` and `0x50a9c0`) lists the modifications of its kind
  (the modification's `+0x40` against the weapon's row) and clears their
  ticks. Direct fire also goes back to the first mount and to a count of 1,
  without writing the 1 in the box (`original-bugs.md`).
- **Check boxes** (`AddBtn03` to `10`, `AddTxt09` to `16`): direct fire fills
  them in order. Missiles and fighters put up to four modifications in the
  left column and the chassis's options in the right one. With nothing to
  list the first says NO MODIFICATIONS AVAILABLE (`SDSTXT38`). `0x518b50`
  turns one on or off.
- **Chassis options** (`+0x188` missiles, `+0x320` fighters) are never
  cleared, neither by a technology nor by opening the panel again, whose
  boxes come up unticked (`original-bugs.md`).
- **Counts** (`0x51aab0`, `0x51ab00`, `0x51ab50`, `0x51aba0`): 1 to 999. A
  held arrow repeats ("Ship Design: stealth, held buttons and the wheel").
  HOW MANY? is the weapon's
  count; MISSILES PER RACK `+0x16c`, RACK COUNT `+0x170`.

### The figures

`0x5189c0` has `0x500b80` write the part's lines and `0x516290` lay them out
in the panel's `SDIR....` rect. `0x512000` leaves out the name, mount,
modifications, speed, rack size, thickness and weapon, so what is left is:

| Line | From | Shown |
|---|---|---|
| Cost | the part's `+0x18` | rounded |
| Space Used | `+0x38`; a missile's own space, not its rack's | two places, the rest cut off (`0x6f3bf0`) |
| Max Damage | near damage | rounded |
| Max Range (direct fire) | where its damage falls to nothing (`+0x68`) | rounded |
| Recharge | a weapon's fire delay (`+0xb0`); for missiles and fighters the chassis's own factor | two places |

They are for **one** weapon, missile or fighter, whatever the counts. The
recharge of a missile or a fighter is the chassis's factor alone, not the
warhead's delay times it, which is why a Nuclear Warhead shows 0.09 sec.

### Engines

ENGINE TYPE is System Drive or Warp Engines (`SDSTXT62`, `63`) and opens on
the first. The technology opens on the system drive **last put in** (`+0x4b4`)
or the warp drive last put in (`+0x4b0`), else the first (`0x51b9e0`); the
design's own engine does not count (see "What the panels remember"). Picking one
(`0x51b7f0`) writes its best speed, rounded, after MAXIMUM SPEED and into the speed
box. The box (`0x51b780`) turns a number above the best into the best; for a
warp drive it always goes back to the best.
STATISTICS shows Cost and Space Used of the part as listed, so the space is its
share of the hull (`+0x38`) and does not follow the speed box. For a system drive
they are the figures of the engine the designer has made (`+0x108`), and picking
one makes it (`0x506ea0`) only at a speed that is there already (`+0x120`, -1 in a
new design) and is not above its best. So STATISTICS is empty until a system
drive has been put in, and a slower one picked after that keeps the old
engine's figures (`original-bugs.md`). A warp drive's come from the list and
always show.

### Defense

Opens on the design's armour class and thickness (`+0x130`, `+0x12c`), and on the
shield technology and generator last put in (`+0x4ac`, `+0x4a8`), else the first
of each. ADD SHIELDS opens **ticked**. With no shield technology both shield
boxes and ADD SHIELDS are greyed; with no generator the generator box and ADD
SHIELDS are.

### Specials

`0x51c650` lists the catalog's specials with the first picked; the name and
description of the picked one show beside it (`0x51c480`).

### What the panels remember

The parts last put in are kept at `+0x4a8` to `+0x4b4` of the designer, -1 as it
is made (`0x4fa270`). CONFIRM writes them (`0x5087c0`, `0x507060`, `0x508810`),
and so does AUTO-BUILD, which adds its parts by the same functions (`0x504480`),
also when its design does not show. A new or copied design (`0x508d60`) clears
the engine made and its speed but not these. The designer is freed as SHIPYARDS
closes (`0x51d1b0`), and all of it is forgotten then. The WEAPONS and SPECIALS
lists open on their first line and remember nothing but the chassis options.

Seen by QA on the KLACKON turn 200 save, whose last design has Hydrogen Fuel
Cells: ENGINES opens on Thrusters, 1500, with STATISTICS empty.

### The Size, Class and Mission boxes

Size (`0x5177e0`, `0x5088b0`) and class (`0x517820`, `0x5089c0`) replace that
part of the frame and work the totals out again, so engines, warp drives and
shields take their share of the new hull. Then only the ship model and the
capacity are drawn again. Mission (`0x517860`, `0x504400`) sets the mission
and draws nothing. The details lines keep the old words until the design is
next shown whole (`original-bugs.md`). None renames the design or marks it
changed. If the last design was confirmed (`0x958e80` = 0) a box first starts
a new one (`0x517320`).

### CONFIRM DESIGN

`0x5185f0` checks the design (`0x508ea0`) and says THIS DESIGN IS INVALID
(`SDSTXT21`) when it fails or has no name.

It is not greyed on an overfull hull (seen in the running original, 757 / 104
and 872 / 861, both red): pressing it says THIS DESIGN IS INVALID. It can be
grey from the item panels (`original-bugs.md`, row 189). What it does
otherwise is in "Ship Design: naming, confirming and marking".

### Names and order

- **Missions**: the box and the details line show the words of the rules row's
  `Unicode` key (`SHPMLRSS`, Long Range Attack), as the running original does.
  `0x5a0920` returns the first eight bytes of the row in memory. What the
  screen shows means they hold the `Unicode` key and not the row's own
  (`LRSS`, which has no string); the loader was not traced for it.
- **Parts**: by their `TA` code. The strings write most codes in capitals and
  some as the sheet does (`TASensr1`, Focus Detection Array); the port only
  tried capitals and fell back on the sheet's `Sensor I`.
- **Required systems**: a new design (`0x4ff1e0`) puts each in at place 1, so
  they come out in the reverse of the catalog's order: Life Support, Crew
  Quarters, Bridge.
- **The design's name**: `0x5066e0` (the number is the count of designs and
  one) names designs from AUTO-BUILD and the AI only. NEW DESIGN copies the
  last design's **own** name (`0x5099a0`).
- **The count** is of places, deleted designs' too. A save keeps the places:
  on the KLACKON turn 200 save the player has 465, 183 of them held, and the
  last is `OrbBcrCar465`, so AUTO-BUILD makes `StrCruLR466`. The port packs a
  loaded save's designs, so the client reads the count from the names the game
  gave (`designer::design_count`). It is short by the unnamed ones when the
  last designs were named by the player. The computer empires' own names after
  such a load still count the packed list (`StrCruLR184`): keeping the places
  would change the state's hash, so that is left.

## Policies' words (QA round 15)

- The low and high lines of the Oppressometer (`0x42af60`) are the strings
  `EMPL2LOW` and `EMPL2HGH`, of the Labor panel (`0x42b950`) `EMPL5LOW` and
  `EMPL5HGH`. The layout's own words for them are placeholders: the
  Oppressometer's are swapped, and one is misspelt.
- SELECTED ITEM DETAILS describes the government picked in the box
  (`0x42b490`), not the policy line.

## Espionage tab (QA round 15)

- AGENTS IN THE FIELD (`0x446000`) lists only empires that hold an agent of
  the viewer's: inserted and fielded spies count, those in prison do not.
- LIST OF SPIES opens on its first spy (`0x445b70`), whose picture goes by
  its owner's species and race (`0x447c50`).
- The blue square in the spy's description was not the original's: it was
  the port's scroll thumb for text that needs no scrolling. A thumb of no
  length is no longer drawn on any screen.
- With no spy, the original shows 0 for the figures and greys AGENT
  INSERTION and the retire button. The port does too.

## Planets list's order and words (QA round 15)

- The list's own order, which also settles ties in every sort, is the
  system's name A to Z, then the orbit (`0x4cd940`). The sorts are under
  "The four boxes" in "Planets screen".
- A row someone holds names the species and race most of the planet's people
  are, with that people's share (`0x4c9530`, `0x4c96b0`).
- Money reads "10410 AU" beside its icon; Shipyard Capacity names the largest
  hull class.

## SELECTED ITEM INFORMATION (QA round 15)

`0x500b80` writes the picked line of the parts box (`0x511a50`, `0x512210`)
from the `SDEI` strings: for the armour line its cost, thickness, points and
threshold; for a part its cost, space and own figures, its modifications
last. The capacity bar's red part stops short of the top by the space still
free (`0x516410`), and the figures turn red when the parts do not fit.

### The picked part goes along (8.7)

`0x958e84` is one number for both tabs, and the pane's words are written only
when a line is lit (`0x516630`): by a click, or as `0x516b40` lists the parts
and comes to that line.

- It goes back to 0, the armour, when NEW DESIGN opens or starts again after
  CONFIRM DESIGN (`0x517320`), and at an item panel's CONFIRM.
- CURRENT DESIGNS opening (`0x5182b0`), another design (`0x517c10`), the
  filters, Hide Obsolete, MARK OBSOLETE, + and -, and AUTO-BUILD keep it. So
  CURRENT DESIGNS opens on the line that was picked on NEW DESIGN.
- REMOVE ITEM (`0x518960`) keeps it too, so the next part is picked; past the
  end it goes one up.
- A design with fewer lines lights none, its three buttons are grey, and the
  pane keeps the words of the part before.
- CONFIRM DESIGN (`0x5185f0`) leaves `0x516b40` before the parts, so the pane
  keeps its words under DESIGN CONFIRMED.
- The pane's thumb (`SHSDInfo`) has `0x40` in its flags: while the lines fit,
  the whole bar is gone, arrows and all (`0x706c10`).

QA's pictures of the original show the second, the fifth and the last. In the
port: `NewDesign::part_pick`, `NewDesign::pane`, `NewDesign::light`.

## FLEETS: system rows, places and cut words (copy B, KLACKON turn 200)

- **System rows** (`0x512e80`) take the system record's own list (system
  `+0x98`, slots `0x14c` and `0x15c`): its system ships. Orbital ships are
  in their planet's list and show on no row; a system with only those has
  none (`0x513f70`).
- **Location** (`0x512fe0`): the star it is at, or `-> ` and the star its lane
  leads to; ` -> ` and the route's last star when that is another; ` (n)`,
  the turns (`0x49cda0`: what is left of the lane and each later leg over
  the speed, added up, then rounded up once). The arrows are fixed in the exe.
  An unexplored star ahead reads `SDSCDEUX` ("Unexp."). Sort By Location goes
  by the first star's name alone (`0x513560`).
- **Words are not cut** (`0x72d240` to `0x778a80` pass no width). "LR Attack" is
  47 wide in a cell of 40 inside a column of 52. The port lets the words run
  to the column's edge (`View::column`); the ship list's long names stop at their
  cell, which ends with the column.
- **MILITARY STRENGTH** of the diplomacy exchange (`0x4319d0`) counts the live
  ships of the empire's task forces (slot `0x3dc`). Antaran expeditions are in
  another list (`+0x274`) and do not count.

## SHIP DESIGN: the rows of its two lists (2026-12-24)

Both lists are filled from a row template of their own, one row under the other.
The list's rect has an `AUTOSTCK` with a gap of 0 (neither has a `SDYNHOOK`), so
rows stand as far apart as the template is high:

| | CURRENT DESIGNS' designs | The design's parts, on both tabs |
|---|---|---|
| Filled by | `0x517cd0` | `0x516b40`, words from `0x5094c0` |
| Row template | `CurrentDesignEntry`, 115 by **17** | `BucketItem`, 284 by **15** |
| List's rect | `SR000000`, 115 by 89, in `Tab10006` | `SDBucket`, 284 by 194 |
| Box that cuts it | 115 by 89 | 284 by 192 |
| Words (`SRTEXT`) | font 4, 12 points, black, 2 across | font 2 (the wide one), 10 points, white, 2 across and 1 down |
| Rows that show | 5 and the top 4 pixels of a sixth | 12 and the top 12 pixels of a thirteenth |
| Thumb (`SCRLTHMB`) | `SH000000` | `SH000007` |

- The first row starts at the top of the box, with no margin.
- cthis's turn-26 screenshot of the original agrees: designs 17 apart, parts 15.
- **Picked row.** The template's `SMSTTILE` names no picture; a pick sets it to
  `c4white_semi` (`0x517c10`, `0x516630`), so a picked design is a pale grey
  over the list's ground, not light blue.
- **Scrolling.** Both boxes have a `SCRRHOOK`, so they move by pixels ("Lists that
  scroll by pixels") and cut rows at both edges. With everything showing the arrows
  are grey and there is no thumb. `0x516b40` puts the parts back to the top
  only when they all fit, so another part or design leaves them where they are.
- **How far.** The height it scrolls by is that of the rect with the `SCRRHOOK`
  (132 by 91 for the designs), not of the box inside its edge; the track is 59
  high. Measured with 52 designs: an arrow gives 91, 181, 271 pixels, the track 91
  at a time, a notch 361, the end 793 ([plan](../plans/design-list-scrolling.md)).
- **Filled again** (`0x517cd0`, by a filter or Hide Obsolete) it keeps its thumb's
  place. `0x706c10` pulls the thumb back when a longer one would pass the end of
  its track. While everything fits, the list shows from the top, the thumb's
  place is kept, and neither wheel nor arrows change it.
- In the port: `moo3_client::design_lists`. The parts scroll by 194 with a track of 162, by the
  same reading; no design with more than twelve kinds of parts was looked at in the original.

## FLEETS: row spacing and the order of equal names (2026-12-24)

- **Spacing.** The list's hook (`SDYNHOOK` on `sdfFLScr`) puts 3 between rows
  34 high (`0x704c10`), so they stand 37 apart and 10 show. It scrolls by whole
  lines, the last position being the lines less 10; an arrow or a wheel notch
  moves one, the track 10. The ship list has no gap and shows 13.
- **The sort** (`0x51d390`, called from `0x515360`) is a second copy of the ship
  builder's `0x5a4650` and works step by step the same: it does not keep the
  order of equals, and `0x513a10` has no second key. Its counter is its own
  (`0x958ed4`), -4 when the program starts.
- **When.** Once each time `0x515440` runs: as the tab opens, at a click on a
  Show box, and when Sort By changes to another line.
- **What goes in:** Reserves, Delay Box, the systems in the order the empire
  came to have them, then the task forces by their places. By size a system
  counts as its ships less 100,000,000, so systems go first, the one with the
  fewest ships at the top (QA's turn-217 save).
- On the KLACKON turn-200 save the first sort puts Drakka's `10  I.F. Det`
  before Achird's; of the nine counter values only 2 puts Achird's first. The
  port has the same sort and counter (`main_screen::sort_fleets`). It lists
  task forces by id, not by place, so names alike can still differ once a new
  one has taken an empty place.
- The ship list has a third copy of the sort (`0x51d8d0`, counter
  `0x958ecc`, also -4 at the start), run each time the list is filled
  (`0x514770`). The port uses the same sort but does not keep that counter, so
  only equals in a list of 21 designs or more can differ.

## FLEETS: short names, rows and scrap marks (QA round 15)

- **Names.** The task force list takes its sizes from `FLSVS` (Detach, Squad,
  Flot, Wave, Pack, Armada) and its missions from `TFMVS` (`0x513210`); the
  ship list its hull sizes from `SHIVS` (`0x5128d0`, the hull size less one)
  and its missions from `SHMVS` (`0x512880`, by the design's mission). Both
  lists also sort by the short mission word.
- **Rows.** `0x514d50` swaps the grey backing of a `FleetList_ForceItem`
  (`sdfFIBkT`) for `c4vi_bb_1pb`, blue, or for `c4x_1pb` once the task force
  is marked to be scrapped or disbanded. The picked row's `FleetList_FleetHL`
  (`c4white_semi`) lies between that ground and the words, so the picked line
  is light blue with black words. The ship list's `FleetList_ShipHL` does the
  same.
- **Obsolete.** The design's mark is its `+0xba`, in the save the third of
  the bytes at its end; the port reads it (`original.rs`).
- **The buttons.** `0x5157d0` only hooks them (`0x5151d0`, `0x515210`,
  `0x515250`, `0x5152a0`, `0x5152e0`, `0x515320`); nothing greys them.
  `0x512aa0` marks a row's ships from the first unmarked one and takes marks
  off from the first marked one, sending an order per ship: 76 for a reserve
  ship (empire `+0x2ac`), 75 for a system's (system `+0xa4`).
- **The turn.** Marked reserve ships go at the start of the empire's budget
  step (`0x6777c0`, through `0x676c40`), each paying its price times the
  `ScrapVal` of ships in reserve, cut to a whole number; a system's go in
  its own step (`0x6da450`, through `0x6db850`) at the `ScrapVal` of ships
  in service, before its planets spend. No mark outlives the turn.
- **Scrolling.** The bars' thumbs are `sdfFLDSH` (task forces, 11 rows
  shown) and `sdfSLHok` (ships, 13 rows).
- **In the port** both orders are `Command::ScrapShips`, one for each press,
  and the marks are `GameState::scrap_marks`, empty between turns. Marks
  already set in an original save made in mid-turn are not read.

## Help text

1,222 controls of the shipped layouts carry an `SRMOVRTX` hook
(`tSRTextMouseOver`): words of their own (`fHelpText`, set on 14) and a key
(`fHelpTextID`) into `wsHelpText.txt`, which wins.

* **When it opens** (`0x7085a0`). The pointer has to rest on the control for
  the delay. The wait starts again when the pointer has moved both across and
  down since it last did. One box is open at a time.
* **Each control waits for itself** (`+0x20` and `+0x22` the place it last
  noted, `+0x28` since when), and its wait goes on while the pointer is off it.
  Of those under the pointer the topmost whose wait is over opens (`0x6ed770`).
  So HISTORY's tick boxes show their own help when the pointer comes to them
  aslant, but when it comes straight down the list (the same x), the list's wait
  is over and its help opens at once over the next tick box. Watched in the
  running original with a wait of 3 seconds: 2.9 seconds for the first tick box,
  then the list's at once. `help_text::Pointer` does the same.
* **The delay** (`0x41f8ee`, from `helpTextDelay`): 0 is Off, 1 is 3 seconds
  (Normal), 2 is 2 (Fast). The code also knows 3 (1 second) and 4 (half a
  second), which GAME OPTIONS does not offer.
* **Right click.** Letting the right button go on the control opens its box at
  once, even with the option Off (`0x9eba3d` bit 4, set by `0x6ef540`).
  Only the topmost thing under the pointer counts: a question or a side panel
  hides the help of what is under it.
* **When it closes** (`0x70a450`). When the pointer leaves the control, or
  after 15 seconds; the wait is long over by then, so it opens again at once.
* **Where** (`0x41aed0`, `Rollover_HelpText_Template`). It laps 10 pixels over
  the control's corner nearest the middle of the screen: below a control whose
  top is in the upper half, else above; to the right of one whose left edge is
  in the left half, else to the left. It is then moved left and up to stay on
  the screen. Its picture's cut corner is at the top left, and is mirrored
  (`-m`) and flipped (`-f`) to point at the control.
* **How big.** 164 by 51 with room for 139 by 37 of text. Text over 37 high
  makes it that much taller, and text over 74 high makes the room twice as wide
  first. Lines are 11 apart and the box has room for one more than it shows: 44,
  55 and 66 pixels for 3, 4 and 5 lines (measured on the budget sliders' boxes;
  an earlier note had 14.67 a line, which is the same at 3 only). The lines are
  counted as if the text had a little more width than it is drawn in: with 3 to 7
  pixels more, the heights of 26 boxes of the running original all come out; with
  none, 3 are a line too tall (Population, Diplomatic Channels, the ENVIRONMENT
  map). Measured; the cause was not found in the code (`screen::HELP_WIDER`).

The port does the same (plan 9.21, `moo3_client::help_text`,
`screen::help_box`), without closing and opening again every 15 seconds.

**Help the game sets as it runs.** 34 of the hooks are empty in the layouts. All
references to the hook's class in the code were read: these places alone give
one a key (`+0x50`) or words, or put a new hook on a rect.

| Where | What |
|---|---|
| `0x421810` | BUDGET's four sliders, top row first: `HTSLIRES`, `HTSLIMIL`, `HTSLIUNR`, `HTSLIGRA`, on the bar with both its arrows (261 by 15; not on the name or the amount over it) |
| `0x432460`, `0x434370` | The kinds of message to send (the string list `HTFDX`, by kind) and the answers to one (the list `HTFDR`, by answer), on the row's words. The headers have none |
| `0x438f20` | A Senate bill: the box on the vote (`VteStusR`, `HTFOVOTE`; taken off while the bill waits for a second), and the button under it, `HTFOOSEC` to second and `HTFOOCAV` to cast, greyed or not |
| `0x4ca660` | A planet's two specials (`SpecHlp0`, `SpecHlp1`): the description (`UnicodeD`) of the special at the same place in the planet's own list (`+0x12c`), though the names shown put the regions' first (`original-bugs.md`) |
| `0x514310` | FLEETS, the ships of a task force: the design's name in full, over the name's column alone |

The port has them all: a key (`View::helps`) or words (`View::help_words`) for a
rect, with or without a hook in the layout. What the port draws by itself over a
hidden rect keeps the rect's help (`View::drawn`): a planet's picture (`PlntImgR`,
`HTPLUNIV`) and ENVIRONMENT's maps (`EnvrMaps`, `HTPLENRC`; `EnvMapsO`,
`HTPLENRO`). While a side panel of the planet screen is open, all in `PlntView` is
a still picture (`0x571f00`) and has no help (`View::stills`). Help in a list's
rows is met only where the rows show (`screen::clip_helps`): not over the
LOCATION map, which lies on the planets' list. The empty hooks nothing sets (a planet's DEMOGRAPHICS and the build
queue among them) show no help in the original.

The sliders with help in their layout are the foreign office's relation meters
(`FO_DiplomaticInfo`). Those of Policies, Intelligence, State Security and the
War Office have none, nor do most scroll bars; a few lie on a box whose help
counts for them too (Race Picks, HISTORY's list, a planet's classification, FLEETS).

A part of a layout drawn by itself (`screen::lay_out_rect`) has its help like the
rest: the sliders' rows, GAME MENU's list, the chat panel, the relation rows
of the foreign office's info box.

## The mouse cursors (9.28)

`0x41efd0` (and `0x4c5230` as the program starts) loads the 18 files of
`GameAssets/Common/Cursors` when GAME OPTIONS' CURSOR (`0x97a064`) is not System,
and numbers them from 1 in this order: arrow, friend, enemy, waiting, move, patrol,
invalid target, attack, attack (moving), top right, top left, top, left, bottom
right, bottom left, right, bottom, direction. The cursor object is at `0x9d9434`
(vtable `0x93be18`: slot 2 shows a game cursor, slot 3 a system one). Windows shows a
cursor file at the system's size, so the edge arrows, 64 pixels in their files, are
32 on the screen.

| When | Game | System |
|---|---|---|
| Everywhere else | 1 arrow | arrow |
| The turn is worked on, the combat scheduler resolves (`0x4c41a0`, `0x4883d0`) | 4 waiting | wait |
| The right button drags the galaxy map (`0x567c00`) | 18 direction | size all |
| The pointer at the screen's edge on the galaxy map (`0x4516b0`) | 10 to 17 | (no change) |
| Over a text box (`0x72f940`), both ways of the option | | text beam |
| A movie plays (`0x4c3cb0`) | hidden | hidden |
| Picking a planet to attack in the system view (`0x48fb00`, on while `0x9eb9d5`, which only the combat scheduler sets, `0x47f0d0`) | 3 enemy, 7 invalid | cross, no |
| Space combat (`0x4d6d50`, `0x4d9070`, `0x533380`) | 1 to 3, 5 to 17 | arrow; cross for an enemy or an attack; no; up for move; size west-east for patrol |

**The edges scroll the map.** `MainUI_Screen` has eight rects 2 pixels wide round the
800 x 600 screen (`ScrollTL` to `ScrollLf`; the code calls them `ScrlMH0` to `7`,
callbacks `0x44f5d0` on). While the pointer is in one, `0x4516b0` moves the map that
way each frame, unless `galaxyPushScrollingDisabled` (`0x97a088`) is set, by

    MapScrollingSpeed (50) * seconds * zoom ^ 1/4

parsecs on each axis (`0x5676f0` across, `0x5677c0` along), and then keeps the centre
within the outermost stars (`0x5678e0`; mirrored, see "Where the map is
centred"). The zoom (`0x567c00`'s 1 to 6) is taken as
pixels a parsec: star places reach the map display as they are (`0x566fd0`), and the
opening view was measured at 6.0. At that zoom the map moves 78 parsecs, or 470
pixels, a second. The arrow keys use the same two functions.

**The port** (`cursors.rs`, `App::show_pointer`, `App::scroll_at_edge`) does all of
the table; `App::target_cursor` has the two for picking a planet to attack.
In a battle `View::cursor` says which one ("The battle's mouse and keys" in
[combat-and-columns.md](combat-and-columns.md)). The zone is the window's own edge. Cursors grow with the window in
whole steps. Both settings are read from `Settings.ini` under the original's names.

## Personnel: leaders and spies (9.31)

**LEADERS** (`0x4470f0`, `0x444da0`). The council is the four places of the
entourage that hold a leader, in order, two cards abreast (`leaInfSR`,
`AUTOSTCK`, 9 and 13 pixels apart). A card (`Leader_Record`, `0x444290`) has the
portrait `<Picture>SML`, the name, and three signs `<Icon>sm` from the top down.
`EntourageLeaderListb` has the names: column 2 the picture, 4, 6 and 8 the signs, 5, 7
and 9 their words' ids. The card's tile (`0x444130`) says its state:

| | Kept | Told to go |
|---|---|---|
| Not picked | `c4vii_wb_1pb` | `c4black_wb_2pb` |
| Picked | `c4iii_wb_1pb` | `c4x2_1pb` |

The first leader is picked as the tab opens. SELECTED LEADER INFO (`0x4444f0`) shows
`<Picture>LRG`, the signs `<Icon>lg` with their words, and the description
(`%Value1%` is the leader's name). A sign with no words, or `NONE`, is left out with
its black square.

DISMISS SELECTED LEADER, or a double click on a card, marks the leader; pressed again
(CANCEL DISMISS ORDER, `LDRSDISC`) it takes the mark off. The order is AI command 14 to
the leader's job (`0x443cb0`), and `0x68f9b0` empties the place, with no report. The
port's is `Command::DismissLeader`. The leader is not hired again.

**SPY TRAINING** (`0x4457a0`, `0x445680`). A row (`Leaders_Esp_Train`) shows the circle,
what is left to pay (cost x turns left / turns in all, `0x6cd8c0`, without `SpyCost`, also
for one just taken on) and the turns till it
is done, with those of the rows above. DELETE SELECTED marks a row, dark red, and becomes
RESUME TRAINING; a recruit taken on the same turn leaves at once (`0x6ce7d0`). RECRUIT
THIS SPY TYPE is meant to be grey on a full line (`0x446610`, `0x445140`), but the check
runs too early as the screen opens, so it is lit until RECRUIT or DELETE SELECTED is
pressed (`0x446664`, `0x4467df`). DELETE SELECTED, grey with nobody in training, is
checked by `0x4451c0`, too early in the same way. The port
does the same (`personnel::Picks::checked`).

**AGENTS IN THE FIELD, AGENT INSERTION** (`0x446000`). A row (`Leaders_Esp_Empire`) has
the empire's flag in its colour (the 32 pixel picture, `pflagNN_cr`), its name and,
kept to the list's right edge (`AUTOPOS`), the number of agents. The name is red while
agents there are called home; RECALL AGENTS then says CANCEL RECALL (`LDRSECRE`).
AGENT INSERTION lists every empire slot the viewer has had contact with (`0x445fb0`,
`0x5bdf80`) but its own, in slot order, so the New Orions come first.

**LIST OF SPIES** (`0x445990`). Spies abroad come first, then those at home, each from the
office's last to its first (`0x448e30`). The last column is the spy's order, if it has
one, else what it is doing. AGENT INSERTION is grey unless the spy is at home. With no
spy the figures are 0. Cloak, dagger, luck and loyalty are shown with the owner's
modifiers (`0x6ccd10`, `0x6cce70`, 1 to 10; `0x6ccba0`, no limit; `0x6ccb00`, at most 100).
Unticking the retire box gives the spy back its orders.

A double click on a row presses its list's button. A list that fits, or is empty, has a bar
with no thumb and grey arrows ("Lists that scroll by pixels").

**The port** (`personnel.rs`): `Office` holds the game and the orders of the turn,
`List` the five lists, each row drawn from its template. `Session::withdraw` takes an
order back.

**Which list ESPIONAGE opens on.** AGENTS IN THE FIELD, always. Its tab has the "open by
itself" bit (field `+0x88` bit 0; 97 in the layouts, LIST OF SPIES has 96), shutting a tab
destroys its page (`0x735ea0`), and no code opens LIST OF SPIES. The screen remembers only
LEADERS or ESPIONAGE (`0x448420`, `0x4484b0`), and as it opens the first spy is picked
(`0x447240`). A SitRep's link to a spy (`0x457061`) opens ESPIONAGE and leaves its number in
`0x8f7ec8` for LIST OF SPIES to pick when next opened (`0x445b70`). The number is the spy's
first field (`0x5876b0`), its place in the office, but is taken for a line of the list, which
runs from the last place to the first with those abroad on top. So the link can pick another
spy, or none (bug 197). The report of a new spy is written before the spy is given its place
(`0x68a050`), so its link says 0 and picks the first line: QA saw it on KLACKON turn 201,
and in the saves of a long game Checkmate's link says 0 on turn 46 and 3 on turn 47. (The
name's row in `OperativeNames` is `+0x4c`; it was taken for this number here at first.)

**The two tabs** (`espRApAF`, `espRApLS`) lie in `espRRght` beside the slot `espApDst`, not
in the pages. A page's rect starts 20 pixels above the slot, so LIST OF SPIES lies over
them. Clicks on them that the page has no button or list for go to the tabs.

**Two drawing rules**, seen in the capture `personnel_espionage.jpg`:

* A black heading (`b13iii_2pb`) keeps its height in a lower rect, whatever the rect is
  called. Turned over (`-mf`, `-fm`) its empty half hangs below. The port squeezed SPY
  TRAINING's from 20 rows to 17 and cut the words.
* A centred line wider than its rect runs past both edges alike (AGENTS IN THE FIELD
  starts 7 pixels before its rect).

## Ship Design: naming, confirming and marking (8.7)

Traced, and watched in a running copy of the original on the KLACKON turn 200
save. The watched steps are marked (seen).

**Orders count at once.** `0x6faf70` runs an order on the player's own game
and then logs it for the turn (`0x6fbe60`). So a mark or a new design shows
the moment it is given. The port's orders wait for the turn; `Session::view`
is the game with the waiting design orders done, and the screens draw from it. The
names given by a planet's and a star's RENAME (orders 99 and 98) are among them, so
the Planets list has a new name the same turn (QA saw it, item 330).

### The mark

- The list (`0x517cd0`) writes the name, a space and `SDSCSLOB`: `Troop Ship
  (obs)`. The NAME box has the bare name. A second press takes both the mark
  and the words away, the same turn (seen).
- The list is built again on the same **line**, or the first one when that is
  past the end. With Hide Obsolete ticked the marked design leaves at once and
  the one that takes its line is picked (seen).
- With Shift held (`0x6e4b80`) its ships leave the queues at once too: a
  destroyer nothing was put into left Achird I's queue (seen).
- An empty list has one line, NONE (`CMNNONE`), and no CLEAR QUEUED. The
  details and parts of the design shown before stay (seen).

### Text boxes: focus and cursor

`tSRTextEditField` and `tSRTextEditCursor`, on every screen (traced 2026-12-25):

- A box takes keys and shows a cursor only with the focus. A click in it gives it
  that; a click anywhere else takes it away (`0x70bdb0`); Tab hands it to the next
  box (`0x730570`). A box has the focus as it opens on SAVE GAME and SAVE DEV PLAN
  (`0x44a620`), from the menu as by Ctrl+S, and as the RENAME boxes come up
  (`0x490c20`). The cursor is at the end of the words and nothing is marked, so
  typing adds to the name: "KLACKON Turn 0200zz" (QA, item 330). The call after it
  asks for everything to be marked, from -1 to the length, but `0x72f850` puts the
  second figure in both ends (`docs/original-bugs.md`, 200). In a game of 1.3 the port marks it all
  (`TextField::whole`).
- Escape is never the box's (`0x4d0020`): it closes the screen the box is on, and
  what was typed is lost. QA saw it on a planet's RENAME, a design's name and the
  encyclopedia's search (item 330). By the same code it is so for a star's RENAME,
  and the names on the two ASSEMBLY screens. In the ENGINES panel's speed box it shuts
  the panel (QA, item 333). The port has one place for all of them, before the boxes' own
  keys in `main.rs`.
- Typing stops at a number of characters, not at a width: the last `u32` of the box's
  `SRTXTEDT` (`+0x12c`, tested in `0x730570`), with no limit at -1. Words the game
  puts in itself are never cut (`0x72f720`), so a force's own "57 Command Center
  Division" stands in a box of 17 and takes no letter until some are deleted. The
  limits: both ASSEMBLY names 17 (QA measured 17, item 334), an empire's name on CHOOSE
  PLAYER RACE and RACE PICKS 20, a design's, a planet's and a star's 20, the
  encyclopedia's search 28, SAVE GAME and SAVE DEV PLAN 50, the turns to run 4, the
  multiplayer names 31, a chat line 255, the speed box none. The port's are
  the same but the last, 6 digits. QA measured the names and the save too (2026-12-27).
- SAVE GAME and SAVE DEV PLAN refuse `.`, `\`, `/`, `:`, `*`, `?`, `"`, `<`, `>` and `|`
  (`0x44a620`): such a key does nothing, marked letters stay. No other box refuses any.
- Letters are marked with the mouse (layout flag 4, which every box the port uses
  has). The field keeps two ends, `+0xec` and `+0xee`, alike when nothing is marked;
  -1 is before the first letter. A press puts the cursor and both ends at the gap
  nearest the pointer (`0x72f0a0`); while it is held the second end and the cursor
  follow it, -1 and 0 once it is left of the words (`0x72f260`). Let go twice within
  a quarter of a second the word at the cursor is marked with the blank before it, a
  third time everything (`0x72f430`). The ground of marked letters is green (15-bit
  `0x3e0`, `0x72fcf0`) and there is no cursor meanwhile.
- With letters marked, a character that is typed takes their place, and Backspace and
  Delete take them out (`0x730460`). Left puts the cursor after the first of them,
  Right after the last, Home and Up at the start, End and Down at the end, and each
  lets them go (`0x730570`).
- The cursor is a black line (the layout's value 15) as high as the text's rect, at
  the width of the letters before it, one pixel in with none, never past the rect's
  right edge. It changes every half second, lit first (`0x72ea40`).
- Words longer than the box scroll (`0x72fcf0`). With W the rect's width, c the width of
  the letters before the cursor, T that of all and s how far they are scrolled (`+0xcc`,
  kept): c < s makes s = c; else c > s + W - 2 makes s = c - W + 2; else T < s + W - 2
  makes s = T - W + 2; never below 0. So the cursor stands two pixels in from the right
  edge while typing on, and moves alone within what shows (seen in SAVE GAME).
- Whether they are cut at the box's edges is the flag 0x10 of the text's rect (`+0xb0`,
  the layout's last `u16`; "Clipping" in the game's editor, `0x6ef940`, `0x6efba0`). It
  is set for the planet, star and design names, both ASSEMBLY names, the multiplayer names and both
  chat lines. It is not for the encyclopedia's search, an empire's name, SAVE GAME, SAVE DEV PLAN,
  the speed box and the turns to run: their words run out over what is beside them, to the
  left while typing and to the right after stepping back (seen in SAVE GAME, where the
  left side is black on black). The port: `screen::scroll_words`, `Node::clips`.
- Blanks at the words' end count (`0x730e70`). Every race's name ends in one in
  `wStrings` (`RACE4_00 TRILARIAN `), and the empire name box starts with the name
  as it is there (`0x4276d0`), so on CHOOSE PLAYER RACE and RACE PICKS the cursor
  stands a space after it. The original never cuts it off: its saves are
  `KLACKON  Turn 0200.gam`. The port does when the race is chosen.

The port: `screen::caret` draws it where `setup::CARET` stands in the words,
`App::blink_caret` blinks it, and the front screens' `focus` follows the clicks.
`TextField::mark` has the two ends, `screen::mark` draws the ground, and
`App::press_text`, `drag_text` and `drop_text` follow the mouse in whichever box
`Hud::focused_field` gives. A box without the focus shows no mark: from the menu SAVE
GAME opens without one (seen). Traced only, not seen in the original: the green itself.
The relay's address, the port's own box, cannot be marked.

### SAVE GAME's two questions

Watched in the original on 2026-12-27, at 800x600. "Are you sure you want to overwrite this
file?" (`LoadSave_OverwriteSave`, `0x4497d0`) becomes a part of the save panel and is
centred there, at 204,226, not at its layout's 243,164. CANCEL (QA) and Escape (seen) on it
close SAVE GAME as well. "Are you sure you want to delete this file?" (`0x449cc0`) lies over
the whole screen at its layout's place, and Escape closes it alone (seen; CANCEL by the code,
`0x44b3b0`). SAVE DEV PLAN has the same code. The port: `question_origin`,
`saves::Panel::give_up`.

### The NAME box

`tSRTextEditField`, on both tabs. At most 20 characters (`SRTXTEDT`), any
character.

- A click gives it the keys and puts the caret at the letter clicked
  (`0x72f0a0`). Enter does nothing and it keeps the keys. A click anywhere else
  takes them away. Escape closes the whole screen (all seen).
- Size, class, mission and part changes keep the typed name. AUTO-BUILD and
  opening the tab write their own.
- What is typed on CURRENT DESIGNS goes with the next pick (seen). CONFIRM DESIGN
  there gives it to the new design it adds.

### CONFIRM DESIGN

1. A design that may not be built (`0x508ea0`), or an empty NAME box: THIS
   DESIGN IS INVALID (`SDSTXT21`) with OK, and nothing else (seen). Two
   designs may have the same name.
2. The box's words become the design's name (`0x5005e0`) and order 54 adds it
   (`0x508d00`, `0x49ee70`). It is in CURRENT DESIGNS and in the planets'
   AVAILABLE ITEMS the same turn (seen).
3. There is no design to work on any more (`0x958e80` = 0). The strip
   `ShipDesignConfirmedStripe` (DESIGN CONFIRMED, `SDSTXT43`) lies over the
   details, the name and SELECTED ITEM INFORMATION stay, the parts and the
   capacity are empty, and the item buttons, +, -, REMOVE ITEM and CONFIRM
   DESIGN are greyed (`0x516950`; seen).
   The words on the four item buttons go grey as well, (156, 154, 156) (seen).
   Each redraw (`0x516b40`) greys them and lights them again only with a design
   to work on (`0x958e80`). So a size, class or mission picked and opening the
   tab light them, and AUTO-BUILD right after CONFIRM does not (`original-bugs.md`,
   row 169). On CURRENT DESIGNS they are lit (seen).
4. A size, class or mission picked then starts again from the empire's last
   design, the one just confirmed (`0x517320`), and the strip goes. So does
   CURRENT DESIGNS and back.

Two names do something more (`0x517900`): `Shostakovich` rescales the model
and `Tannenbaum` calls `0x4c9db0`. Not ported.

### DISCARD CHANGES?

`0x90b080` is set by +, -, REMOVE ITEM and a panel's CONFIRM, not by a size,
class, mission or name. While it is set (all seen):

| Leaving by | Asks | YES |
|---|---|---|
| CURRENT DESIGNS | yes | opens it; while open it only clears the mark |
| AUTO-BUILD | yes | builds |
| CLOSE | yes | closes |
| NEW DESIGN | yes | opens it; while open it only clears the mark: the design stays |
| FLEETS, a bottom tab, Escape | no | |
| Another design on CURRENT DESIGNS, a filter, Hide Obsolete, MARK OBSOLETE | no | |

In 1.3 all of them ask, and so do SITREP, the encyclopedia, `g` and TURN; YES for
the tab that is open drops the changes (`Hud::leave_asked`,
[plan](../plans/ship-design-1.3.md), which has all that 1.3 does otherwise on
this screen).

Back from FLEETS, NEW DESIGN starts again from the last design, from whichever
tab it was left (seen). NO
leaves everything as it was. YES for AUTO-BUILD was seen too; for CLOSE it is
from the code.

The box (`0x7294d0`, `question.rs`) writes its words at 16 and its buttons at 10,
both in font 2, the bold extended one (byte `+0x90` of the text); a button's
words are in a rect 10 high, 5 under its top. The same box serves the combat
scheduler and SHIP TASK FORCE.

## What the right button does (QA copy B)

Buttons (`0x7336d0`), sliders and lists read the left button only. Letting the
right one go on a control shows its help. It does more only here:

| Where | What | Code |
|---|---|---|
| The galaxy map | drags it | `0x567c00` |
| GROUND FORCES, a line of the lists | moves the unit | `0x4b3160` |
| SHIP TASK FORCE, a ship in a ring | removes it | `0x4de1c0` |
| An entry of a planet's build queue, or its picture, with Shift down | scraps it | `0x575a80`, `0x574880` |
| Off an open drop-down, menu, CHOOSE RACE's colours or GAME MENU | closes it | `0x6fde90`, `0x71d9f0`, `0x7279d0`, `0x425510`, `0x44e7f0` |
| While something is dragged | ends the drag | `0x70d010` |
| Space combat | its own | `0x533380` |

The port keeps to this (`Hud::right_click`). A panel's heading does nothing on
a right press: `SMPLDRAG` (`0x709ee0`) starts on the left button.

## Where the main screen ends

The bottom tabs run past the 800 by 600 screen: VICTORY's (`vict_btn`) is 100
wide at 703, and it and TECHNOLOGY's have their foot at 602. The original's
window cuts them, so the port cuts all of the main screen at 800 by 600 in a
window of any size.

## Where the department screens sit (QA copy B)

The frame round a department's screen goes to `MnusDstR` of `MainUI_Screen`,
(0, 21), not to the map's rect (`StarDspR`, (2, 22)), and the 788 by 524 screen
in it to (6, 25), whatever its own root says. cthis's screenshots of the
original have the frame's edges there. So a frame's tabs take clicks from
y = 63.

## What a key types

The original takes characters from `WM_CHAR` alone (`0x6e5340`). Ctrl with a
letter makes a control character, which shows nothing, and Alt with one comes
as `WM_SYSCHAR`, which it ignores. Backspace, tab and enter work as Ctrl+H, I
and M too. AltGr types. Port: `setup::Key::typed`.

## Ship Design: editing on CURRENT DESIGNS (8.7)

Read in the code and seen in the original on KLACKON turn 200 (2026-12-29). The
two tabs share one design to work on (`0x958e7c`; `0x958e80` says there is one).

- **A pick** (`0x517c10` → `0x5099a0`) copies the design into it, its name into the
  NAME box. +, -, REMOVE ITEM and the four item panels then work as on NEW DESIGN.
  The picked line of the parts and the typed name stay while parts change.
- **Any design listed can be edited**, obsolete ones too with Hide Obsolete off. Its
  size, class and mission cannot be changed there: the boxes are filters, and there
  is no AUTO-BUILD or Stealth box.
- **CONFIRM DESIGN** is lit when the design is drawn (`0x516b40`) with `0x90b080` set:
  after +, -, REMOVE ITEM or a panel's CONFIRM. A name typed does not light it.
- **It adds a new design** (`0x5185f0`, order 54) under the words of the NAME box, the
  same name if they were not changed. The old design stays, so what is queued or flying
  of it does too. The list is then built again and its first design picked, so DESIGN
  CONFIRMED is not seen. Only with nothing in the list (NONE) does the strip stay up,
  with no design to work on, until a filter finds one.
- **Another pick** drops the changes without asking and does not clear `0x90b080`: CONFIRM
  DESIGN stays lit over an unchanged design (`original-bugs.md`, 210).
- **YES for the tab that is open** clears `0x90b080` but draws nothing: CONFIRM DESIGN
  stays lit until the next drawing.
- **An empty list** picks nothing. The design worked on stays and can be changed and
  confirmed. CLEAR QUEUED goes (`0x517cd0`), and the next drawing shows it again with no
  design to clear (211).
- **Under an open item panel** (`0x51b170`, `0x9d9368`) the NEW DESIGN tab, Hide Obsolete,
  MARK OBSOLETE, +, -, REMOVE ITEM and CONFIRM DESIGN are grey, and a click on a design does
  nothing. The filters work, but the list they build has no line lit, the design worked on
  stays, and `0x958e88` keeps the old line's number. MARK OBSOLETE, once the panel is shut,
  marks the design on that line of the new list (212).

Port: `NewDesign::current`, `pick_current`, `show_whole`, `Hud::refill_designs`,
`design_panels::cover_list`. The order is the same `AddDesign`.

## Ship Design: stealth, held buttons and the wheel (8.7)

Plan `docs/plans/ship-design-leftovers.md`. Watched in a running copy of the
original (KLACKON turn 200 and a new game) where marked (seen).

### The Stealth filter

CURRENT DESIGNS' third box: ALL, ON, OFF (`0x5182b0`). Its callback `0x517970`
keeps the line less one (`0x90b094`), and `0x5092b0` reads the design's
`DefTgtRg` total (`0x49ec80`, 1 when no part has one): above 1 for ON, the rest
for OFF. It is the test of SHIP TASK FORCE's Stealth box
(`Design::stealthy()`), and any ECM part passes it. On turn 200 ON shows NONE,
and one design once a design with ECM II is confirmed (seen). Opening the tab
sets all three boxes back to ALL.

### The Stealth box

NEW DESIGN's `SDButn10`. The click (`0x517890`, `0x504460`) sets the
designer's `+0x4c0`; first, with no design to work on, it starts from the last
one (`0x517320`). It changes nothing in the design, does not mark it changed,
and is in no order.

Only AUTO-BUILD (`0x504480`) reads it. After the engine, the armour and the
shields, and before any weapon, it puts in the special with the largest
`DefTgtRg` that fits in all the free space (`0x50b900`). ECM II went in on turn
200 and ECM I in a new game (seen). With none that fits AUTO-BUILD stops there,
and `0x5179a0` does not look at its answer: the design shows with its engine,
armour and shields, and neither a weapon nor the mission's own part (seen for the
four unarmed missions; `original-bugs.md`, 196; the port makes the
design as with the box unticked then). It is the same, ticked or
not, when no weapon for the mission is known or fits. A pod or scanner too large
for the space left goes in before AUTO-BUILD stops, so the design shows over
capacity (`original-bugs.md`; the port takes the smallest hull that holds it
instead, with the best stealth part that fits beside it when the box is ticked,
and the size box names that hull; its engine runs as fast as the room left
allows, up to the mission's speed). The computers' designs pass 0.

| | The setting | The box |
|---|---|---|
| Opening NEW DESIGN | off (`0x508d60`) | drawn, unticked (seen) |
| AUTO-BUILD, +, -, REMOVE ITEM, a panel's CONFIRM | stays | drawn from the setting (seen) |
| Size, class, mission | stays | not drawn (seen) |
| CONFIRM DESIGN | off | not drawn: a tick stays (seen) |
| Size, class, mission after CONFIRM | off | not drawn: a tick stays (seen) |
| A click | what the box then shows | the other way (seen) |

So after CONFIRM a box can show a tick that AUTO-BUILD does not heed (seen;
`original-bugs.md`).

### How a button looks while held

One routine works every button (`0x7336d0`), by a state at `+0x20`:

| State | What happens | Slot | Then |
|---|---|---|---|
| 0, up | the pointer comes on it | 17, `0x7344f0`: second frame, rollover sound | 1 |
| 1, lit | the pointer leaves | 18, `0x734520`: first frame | 0 |
| 1 | the left button goes down | 19, `0x734550`: third frame, what lies on it a pixel right and down (flag `0x10`), press sound | 2 |
| 2, held | the pointer leaves | 21, `0x7345b0`, then 18: up again | 3 |
| 2 | let go on it | 21, then 22: **its work** | 1 |
| 3, held off it | the pointer comes back | 19 again, sound and all | 2 |
| 3 | let go | 23, `0x734600`: nothing | 0 |

So a button does its work as it is let go on it, and nothing if it was dragged
off first. A frame set by the game (`+0x58`: greyed, chosen, its tab open)
stays whatever the mouse does, and a greyed one takes no input at all.

| Class | Lights, looks pressed | Its work |
|---|---|---|
| `CALBKATO`, `CALBKI32`, `LSACRBTN` | yes | let go |
| `SMRTAPTR` | yes, while its panel is shut (`0x7371e0`, `0x737210`, `0x737240`) | let go |
| `SPCBKI32`, `TMADJBTN` | yes | at the press, and on (below) |
| `VLSPNBTN` | yes | its own counts (below) |
| `DDMENUTX` | lights; its list opens before it could look pressed (seen) | at the press (`0x6feb60`) |
| `SMVALBTN` (check boxes, radio buttons) | no such frames | let go (`0x700c80`) |

Seen in the original (KLACKON, turn 200), each held, dragged off, back, and let
go off it: CLOSE, TURN, AUTO-BUILD, GAME MENU, SITREP, the encyclopedia's
button, the shut tab HISTORY, the bottom bar's tabs, the WEAPONS heading,
scroll bars' arrows, the research and spending sliders' arrows, Scale Y-axis.
The words keep their colour: HISTORY pressed is as blue as an open tab, with
black words. PLANETS pressed is as red as lit. Open tabs, check boxes, the
research locks and Finance's radio buttons do not change.

The port: `screen::set_held` for the look, `Area::waits` for the classes that
wait, `App::press_down` and `App::mouse_button` for the work. Still at the press:
everything while a drop-down's list is open, and the entries of a planet's build
queue (a drag starts from them).

### Rows of lists

Which rows wait is not one rule: each kind was held, dragged off, back, and let
go in the original (KLACKON, turn 200).

| Works when let go | Where |
|---|---|
| A school's row, its name, share and level alike | RESEARCH |
| An upcoming possibility; a cell and a school's button of the matrix | TECHNOLOGY |
| A policy line | FINANCE |
| A policy category (its picture lights, 38 by 38) | EMPIRE |
| A spy in training; the empires of AGENT INSERTION | PERSONNEL |
| A portrait of the in-box; an offer, and a branch's fold | DIPLOMACY |
| Laws, bills and what can be proposed | ORION SENATE |
| A race's row and its check box | HISTORY |
| Parts of a ship; CURRENT DESIGNS; the list of SPECIALS (`0x51c480`) | SHIP DESIGN |
| `>>` in the details of a planet | PLANETS |
| REGIONS AND STRUCTURES | the planet screen |
| Planets and FORCES entries; the fleet box's task forces | a star's screen; the star map |
| A saved game; the GAME MENU's items | their panels |
| A race's card, a flag (`0x425360`), a colour | CHOOSE RACE |
| A pick (`tToggleRect`, `0x700430`) | RACE PICKS |
| A ship of SHIP INVENTORY; a ship in the rings (`0x4df490`) | SHIP TASK FORCE |
| A unit of either list (from its hooks) | GROUND FORCES |
| A game found, a saved game (from its hooks) | MULTI-PLAYER SETUP |
| A line of the DETAILS tab, a fold too (`0x440ef0`) | the ground battle |
| A link in a text | SitRep |

| Works at the press | Where |
|---|---|
| A planet's row | PLANETS |
| A task force's row; a line of its ships | FLEETS |
| An entry | the encyclopedia |
| A school's slider | RESEARCH |

AGENT INSERTION is a tab:
its bar stays in the open tab's dark blue-grey while its box is open.

In a space battle the panel's buttons light, look pressed and work when let go
too, and so does its bar, which lights as a whole. The field takes a press on
the panel as well: dragged off it, the pointer draws a selection box from where
it went down, and letting go picks what is in it. With no task force's figures
to show, the panel's right-hand box says what the button under the pointer does
("Moves the Task Force to the selected spot.", `SPBDMOVE` and its like in
`wsSpaceCombat.txt`, not the `HTSC` help the rects name). A picked planet's
picture is the corner of its small map, 32 by 32, under the mask
`ico_planet-tf`; a planet stands before the task forces picked with it, which
in the port follow the order of the battle.

The callback of a hook tells which it is. `tMouseButtonHandler` (`MOUSEHDL`),
run by the button routine `0x7336d0`, calls its own with an event: 0 the pointer
is on it, 1 off it, 2 the press, 3 each frame held, 4 no longer held, 5 let go on
it, 6 let go off it. The flags and the SPECIALS act on 5 alone. The rows with
`LISTSLCT` beside a `CALBKATO` or `CALBKI32` wait as those buttons do; FLEETS'
have `LISTSLCT` alone and act at the press (seen).

Few of the first kind change while held; a race's card does. It lights under the
pointer and has the picked card's colour while the button is down, though the
picked race stays picked until it is let go (seen, 800x600).

**A ship in the rings** is dragged once it has moved more than 2 pixels, and is
then not picked. Let go over nothing, over the list or over a ring, the list and
the rings are drawn anew, so the ship picked before is no longer marked
(`0x4dfcb0`, which clears `0x958c78`); its figures stay, and Remove Selected Unit
still takes it out (`0x958c70`, `0x4e0100`).

The port notes a row with `screen::row` or `row_shown` (cut to its list's box),
or lays out a line that is a layout of its own with `lay_out_line`.
A row gives way to any button on it, and to its list's scroll bar.

### Buttons held down

A button's class says whether it goes on while held. Its vtable has a slot for
the press (19), for each frame it is held (20), for the pointer leaving or the
button let go (21) and for the click (22).

| Class | Held | Steps | Where |
|---|---|---|---|
| `SPCBKI32` (`tSpinnerCallBackButtonInt32`) | `0x700a60` | at the press; after its first wait; then each gap | see below |
| `TMADJBTN` (`tThumbAdjustButton`) | `0x6ffad0` | at the press; after 0.5 s (`0x934d60`); then each 0.1 s (`0x934d80`) | every scroll bar's arrows |
| A scroll bar's track (`SCRLTHMB`, `SDYNTHMB`) | `0x7061a0` | a page at the press; after 0.5 s (`0x9361b0`); then each 0.1 s (`0x9361b8`) | every scroll bar, an open drop-down's too (`0x6fedc0` makes the same thumb) |
| `VLSPNBTN` (`tValueSpinnerButton`) | `0x6fff80` | after 1.0 s; then each 0.04 s; one as it is let go | the WEAPONS counts |
| Every other button | `0x7345a0`, `0x733890`: nothing | one | END TURN, CONFIRM, Deploy, tabs, check boxes |

The last two fields of an `SPCBKI32` hook are its first wait and its gap in
seconds:

| Layout | Arrows | Wait, gap |
|---|---|---|
| `Budg_TaxLevels` | Finance's two tax rates | 1.0, 0.1 |
| `Planet_economics_2` | tax rate, the five funding sliders | 1.0, 0.1 |
| `Planet_economics_1`, `Planet_information` | tax rate on the small panel | 1.0, 0 |
| `Technology_screen`, `Technology_Research_Panel` | the schools' sliders | 1.0, 0 |
| `Victory_Powergraph_Panel`, `Victory_screen3` | Showing Turn, Scale Y-axis | 1.0, 0.1 |
| `NewGame` | the four numbers | 1.0, 0.1 |
| `Options_Screen` | the alarm's hour and minutes | 0.75, 0.1 |

Seen in the original (KLACKON, turn 200):

- Scale Y-axis: steps 0.05, 1.06, 1.17, 1.26... seconds after the press. The
  large panel's tax: 19% to 0% in 2.8 s.
- The small panel's tax, whose gap is 0: a step each time the game draws. From
  0% to 45% took 1.2 s here, some 300 steps a second. On the machines of its
  day that was 30 to 60.
- The graph's left arrow and the PLANETS list's: 0.05, 0.54, 0.64, 0.75...
- **An arrow goes on with the pointer off it**, until the button is let go. As
  the pointer leaves there is a step at once and the first wait starts again
  (slot 21 only sets the "just pressed" flag again: `0x700a40`, `0x6ffac0`).
  Coming back changes nothing.
- A track stands still while the pointer is off it, on the thumb, or on the
  other side of the thumb than at the press, and goes on at once when it is
  back. So a held track stops with the thumb under the pointer.
- With `0x10` in its thumb's flags a track does not page (`0x7061a0`).

**The parts list's + and -** (`tCallBackButtonInt32`) do not repeat. Holding -
for 2.5 s took one away, as it was let go (seen).

**The WEAPONS counts** (all three tabs). The press (`0x6fff50`) only keeps the
time. Held, they make up for steps a slow frame missed. Off the arrow the count
stands still, and back on it the second starts again. Letting go on it makes
one step (`0x6fff20`), off it none. Seen: 1 step for 0.6 s, 13 for 1.5 s, 25
for 2.0 s. The port makes that step at the press and not at the
release: the sum is the same when it is let go on the arrow.

The port: `moo3_client::held`. The painter notes each such button as it draws
it, the window remembers the one a press lands on, and each step is the same
click again, with Shift and Ctrl as they are then. It ends when the button is
let go, when it is no longer drawn at that place or something covers it, and
when the screen, the turn or the note showing changes, a key other than Shift,
Ctrl or Alt goes down, or the window loses the focus. A gap of 0 is a step each
33 ms. The research, spending and funding sliders and the WEAPONS counts keep
their own steps and share the clock; their arrows stand still while the pointer
is off them.

### The wheel

`0x706c10` and `0x7075a0`: every bar looks each frame whether the pointer is
inside its own box, not whether something covers it, and the first one asked
takes the wheel, even with nothing to scroll. Here SELECTED ITEM INFORMATION is
asked first, then an open panel, then the parts list (seen). So with SPECIALS
open:

| Pointer on | Scrolls |
|---|---|
| the list | the list |
| the description, its left fifth | the description |
| the rest of the description, which lies over SELECTED ITEM INFORMATION | that, covered; the description never |
| elsewhere on the panel | the list it covers, parts or item information |

The other three panels have no bars, so the covered lists take it everywhere.
Beside every box nothing scrolls. The port's SPECIALS list and SELECTED ITEM
INFORMATION move by pixels, 20 of the thumb's a notch ("Lists that scroll by
pixels").
