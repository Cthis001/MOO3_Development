# Plan: hot keys as the original has them, and stars in their owners' colours

QA found keys that do something else in the port (KLACKON, turn 200), and stars
that keep their own colours while Borders is on.

1. Read the original's whole key table (`0x41b270`), what each command does, and the
   screens' own key handlers.
2. List every entry that differs, with the screens each key works on.
3. A failing test for each, then the fix. No turn rule and no state hash changes.
4. Every key pressed in the running client on the KLACKON save, with Borders on and off.
5. fmt, clippy, the tests with the install; notes, plan row, handoff.

## What the original does

The window procedure (`0x6e5040`) passes on key downs (`WM_KEYDOWN`, for keys that are
not characters) and characters (`WM_CHAR`), repeats too, and nothing pressed with Alt.
`0x4d0020` gives the first to `0x452c70` and the second to `0x452620`. Keys that move
the map are asked for by themselves each frame (`0x41b9b0`, `0x6e4ba0`), by the key and not
the character, so Shift does not matter to them.

"Covered" is `0x95846c`: a department, the SitRep, the encyclopedia or a planet screen
lies over the map. The map also stands still (`+0xdc`) under the star system screen.

| Key | Original | Port before | |
|---|---|---|---|
| `f`, `F` | the player's next or last ship picture on the map (`0x570f60`, `0x571020`): goes there as close as the map gets, drops the picked star, opens the fleet panel (`0x570ea0`); nothing when covered | the next task force's star | fix |
| `s`, `S` | the next or last system in the empire's own list (slot `0x2d8`), home when no star is picked (`0x570ba0`, `0x570d10`); nothing when covered | by star number; closed the screen | fix |
| `h`, `H` | home (`0x570e50`); nothing when covered, or when home is picked already (`0x570a70`) | closed the screen | fix |
| `c`, `C` | the planet shown last, or the capital (`0x571d80`); on a planet screen it opened, Back; else nothing when covered | nothing before a planet was seen; on any planet screen, the planets list | fix |
| `.` `,` `>` `<` | the planet screen's arrows; on the star system screen the next or last planet there, anyone's (`0x4918c0`) | nothing on the star system screen | fix |
| `-` typed | Back on the planet screen (`0x571760`); leaves the star system screen (`0x491f80`) | nothing | fix |
| Escape | never closes the picked star's box, the fleet panel or GAME MENU: asks to end the game (`0x452160`). Closes the encyclopedia. From a SitRep's planet, back to the SitRep. Nothing under a Master's note | closed the box and the menu, left the encyclopedia, closed all | fix |
| F1 | the encyclopedia is a screen like the departments: one closes the other (`0x44e180`) | both stayed open | fix |
| Ctrl+S, Ctrl+O | the save and the load panel (`0x4d0020`, `0x44a910`, `0x44a8d0`) | none | fix |
| Ctrl and a letter | a control character: Ctrl+I is Tab and Ctrl+M Enter, the others nothing | the letter's key | fix |
| Alt and a key | nothing | the key | fix |
| `=` `-` `;` `'` `[` `]` held | by the key, so with Shift too; not the number pad's `-` | not with Shift; the number pad's too | fix |
| a held key | repeats | once | fix, but not for the turn's end |
| `n` | no entry | nebulae on and off | remove |
| `b`, `m`, `g`, `?`, Space, Tab, Enter, Shift+Enter, F2 to F9, arrows, Home, End, Page Up, Insert | | the same | |

With Borders on (`0x566fd0` in mode 1) each star, black holes and neutron stars too, is
drawn as a star of class A, the white one, in the colour of the empire with the most
planets there (star slot 30) if that is the player or one the player has contact with.
Others stay white.

## Left out

* Space combat has a table of its own (`SCKeyMap`, `0x41b2b5` to `0x41b69c`, done by
  `0x4d9070`). It differs in many keys and is a task of its own. Read so far:
  Tab, `f` next task force; `a` attack; `m` move; `p` patrol; `h` halt; `r`
  retreat; `v`, `x`, `g`, `t` turn displays on and off (`0x915d0c`, `0x905d90`,
  `0x915d08`, `+0x28`); Enter the camera as it was; digits pick a group and Ctrl
  with one makes it. The port has Tab, `m`, `a`, `p`, `h`, `r`; its `g` (all
  retreat), Space (pause) and Home are its own.
* Shift+F4 saves a picture of the screen as a PNG file (`0x777a10`).
