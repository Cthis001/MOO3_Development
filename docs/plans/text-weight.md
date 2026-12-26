# Plan of execution: the weight of the text (2026-12-25)

Goal: the port's letters look as bold as the original's on every screen, with text widths,
line breaks and places kept.

1. **Read** the measurements of the thread before (PR 628) and the exe's text drawing from
   `0x75d610` on, up to the pixels on the screen.
2. **Port** what it does, in the one place all texts are drawn.
3. **Compare** several screens, sizes and colours with the original's 800 by 600
   screenshots, before and after, and at twice the size.
4. **Check**: tests, fmt, clippy; `ui-layouts.md`, the plan's row, `handoff.md`; one PR,
   merged once Windows and Linux pass.

## Result (2026-12-25)

The original draws each text twice over itself when it is lighter than what is under it
([ui-layouts.md](../reverse-engineering/ui-layouts.md), "How a text is put on the screen").
The port drew it once, so light text was too thin; its edges also fell anywhere in a
pixel where the original's start on one, which made it soft.

Ink as a share of the original's (its screenshot of the same screen):

| Text | Before | After | Before, 1600 by 1200 | After, 1600 by 1200 |
|---|---|---|---|---|
| GAME OPTIONS (white, 24) | 0.93 | 1.00 | 0.93 | 1.00 |
| GENERAL OPTIONS: (black on white, 14) | 0.97 | 0.99 | 0.98 | 0.98 |
| MUSIC VOLUME: (white, 14) | 0.87 | 1.00 | 0.88 | 1.03 |
| SITUATION REPORT... (white, two lines) | 0.82 | 0.95 | 0.82 | 0.96 |
| Don't remind (black on white, 12) | 0.95 | 0.94 | 0.89 | 0.90 |
| IMPERIAL ECONOMIC ADJUSTMENTS | 0.86 | 0.99 | 0.86 | 1.00 |
| MILITARY-POLITICAL ECONOMY (black on blue) | 0.98 | 0.98 | 0.98 | 0.99 |
| Peace & Prosperity (white, thin) | 0.83 | 1.02 | 0.77 | 1.02 |
| CHOOSE PLAYER RACE | 0.94 | 1.02 | 0.94 | 1.02 |
| ENTER YOUR EMPIRE NAME: | 0.87 | 1.01 | 0.88 | 1.03 |

The main menu's blue words measure 1.15 to 1.18 (1.03 before), but its only screenshot is
a JPEG, which spoils edges; set side by side they look alike. A text's picture is as wide
and high as before, so lines break and columns stand where they did; the ink moved by up
to a pixel up and left, to where the original has it.
