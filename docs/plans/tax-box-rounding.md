# Plan: Rosa IV's Tax Rates, 21% or 22% (row 7.14)

2026-12-30. On `gs27o.gam` (QA's turn 27 save), just loaded, ECONOMICS at Rosa IV read 21% in the original and 22% in the port.

## Steps

1. Read the kept rate, unrest and kept orders in the port, with other dice from before the save loads.
2. Tell a different rate from a different way to draw it.
3. Mend it if it is a fault, with a test; else note it and change nothing.

## What was found

| | Rate |
|---|---|
| In the save | 205.994 thousandths |
| After the viceroy, as the turn opens (at most 10 more, no kept order, unrest under 1) | 215, kept as 214.996 |
| The original's box | 21% |
| The port's box before | 22% |

* **Not chance:** all eight dice tried gave the same rate.
* **Not a rule:** the original's Tax Income is 230 AU of 1,074, as the port's. That is the moved rate; the saved one gives 221.
* **Drawing:** the original multiplies the kept rate by 100 and prints it with `%.0f` (`0x578540`), so 21.4996 is 21%. The port
  rounded to thousandths (215) and then to per cent, half up: 22%. Every rate that ends in 5 thousandths was drawn 1% high,
  but for 37.5%, which is kept exactly and goes up in both.

## What changed

`planet_tax_percent` (`main_screen.rs`), for the box on both ECONOMICS panels and for the arrows beside it, which go from the
figure in the box (`0x577010`). Test: `the_tax_box_rounds_once`. The Planets list was right: it rounds to thousandths and cuts.
