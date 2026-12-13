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

## Not done

* What the rect's other own fields, the transform's three `u16` and most
  hooks' fields mean. Names will come as the screens of plan 6.4 need them.
* `SMSTTILE` is drawn as one stretched picture; the original probably
  stretches only its middle.
