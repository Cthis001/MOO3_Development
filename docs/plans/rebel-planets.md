# Rebel planets and one race's two peoples

## Question

A planet that breaks away could join any nearby empire of its owner's race in the
port. Does the original count two empires that start with one race as one people?

## What the original does

No. Confirmed in the code:

* A new game gives every empire a race record of its own, numbered slot + 4
  (`0x4adaf0`, `0x6c9410`, `0x6cb3a0`). Empire `+0x80` is the species and `+0x81`
  that number.
* `0x69d5b0` asks for the people **most of the planet is** (slot 170, `0x6958a0`),
  not its owner's, and looks for another empire whose species and number are
  theirs: first in the system, then one star lane away.
* With none, `0x4adbf0` founds an empire of those people, with their number. Only
  when nobody or natives live there (species above 7 but 19) is it of the old
  owner's. So numbers are shared only by empires that broke away and the people
  they came from.

## Steps

1. Give each empire of a game its own number in the port (`homeworld::Peoples`), and
   remember whose people an empire that broke away is (`Empire::kin`).
2. The heir and the new empire go by the planet's people.
3. Go through every caller of the race number (empire slot 94) for other
   comparisons, and put right those that went by race.
4. Keep the old rule (`PastRules::peoples_by_race`), raise `PROTOCOL`, keep a save.
5. Test, write it up, merge when Windows and Linux pass.
