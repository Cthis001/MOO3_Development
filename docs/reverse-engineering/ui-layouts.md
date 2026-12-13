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
same way), and cuts them at the rect's bottom. Texts like
`<<Insert Colonization On policy description.>>` are editor placeholders
and are left out, as `[bracketed]` ones are.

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

The client opens the panels the same way. The arrows step the sliders by
one (orders 48 and 49), a click on the government box steps through the
series (a right click steps back), and Change sends order 47. Colonization,
zoning and the forced labour radio are not in the sim and only show their
choices.

## Not done

* What the rect's other own fields, the transform's three `u16` and most
  hooks' fields mean. Names will come as the screens of plan 6.4 need them.
* `SMSTTILE` is drawn as one stretched picture; the original probably
  stretches only its middle.
