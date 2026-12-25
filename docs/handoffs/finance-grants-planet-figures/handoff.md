# Handoff: Finance grants and two planet figures (row 7.14), 2026-12-25

Plan and result: [`docs/plans/finance-grants-planet-figures.md`](../../plans/finance-grants-planet-figures.md).
Trace: `docs/reverse-engineering/ui-layouts.md`, "The budget sliders" and the
planet screen's figures.

## What changed

Client only: no rule of the turn, so `PROTOCOL` and the kept saves stand.

* `budget_slider.rs`: the four spending sliders. An arrow is one pixel (4.1
  thousandths); the thumb drags, the track steps, the others give way past 1000.
* `main_screen::slider_orders`: an order for each share or cost that differs. The
  tab gives them as it opens and closes, as the original does, so a look at
  BUDGET sets the four costs anew by what can be spent now.
* `main_screen::ledger`, `balance_estimate` and `view` take the waiting orders.
* `Session::queue`: a budget order replaces the item's last.
* `PlanetScreen::keep_rate` and `standing`: Tax Income, INCOME and ENDING BANK
  stay at the old rate until the planet's screen closes or changes planet.
* `main_screen::productivity_words`: a half is added before `%.0f`.

## Left

* QA's -8,891 for the original's net surplus after five clicks; the sum gives
  -8,091. The QA thread was asked to look again.
* A tax arrow up and down again leaves an order at the old rate, which counts as
  the person's own tax order; the original orders only a rate that differs.
* The original's top bar works its taxes out from the empire rate as it stands
  (`0x678050`), so an empire tax change shows there at once; the port's does not.
* The unrest slider's three cost marks (`0x679950`) are not drawn.
