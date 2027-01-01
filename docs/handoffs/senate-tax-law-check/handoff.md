# Handoff: the Senate's tax law does last its term in 1.3 (row 10.2), 2027-01-01

Checked, no fault, no rule changed. QA had seen the tax income of a 1.3 game dip only on the turn the Galactic Relief Fund
(`gTaxColl *= 0.95, MdUnrest += -10, DiploPts += 1`) passed.

## Plan, as followed

1. Read who uses `gTaxColl`. 2. Play QA's save `v13_T28_bill` on main (`ecea1457`, protocol 151) with the law, without it, and with
the player ignoring it. 3. Replay each turn once more without the law, so that chance doesn't blur the cost. 4. Fix only if real.

## What came out

* **The law acts on each of its nine turns** (T30 to T38, from the turn after it passes): 5.0% less of the planets' own tax and
  the systems' tax, 691 of 13,798 AU in all, and 10 less unrest. Both end with it. Who ignores it is spared both.
* **The Imperial Tax line of FINANCES never feels it**, nor does the treasury: `empire_taxes` takes no collection
  multiplier, as in the original (`0x678350`). Leaders and government areas with `gTaxColl` leave that line alone too.
  A planet's own tax and the system's go to planets' budgets, so look at the planets' tax income for a law's effect.
* **QA's dip** on T29 was the gross product of that turn. Its turns 28 to 31 were played on `0d6185e2` (protocol 145), before
  laws did anything (147). Later turns, on `c4b4bf7b`, were compared by the Imperial Tax line only.
* The other laws on taxes (8, 9, 13) go on the same list for the same turns. The test
  `a_law_acts_as_long_as_it_lasts` covers the term.

## Left

* The relations point a turn can't be told from chance in one game; the test `members_who_heed_it_come_closer` covers it.
* Whether a law should also cut the Imperial Tax in 1.3 is a choice for cthis, not a fault.
