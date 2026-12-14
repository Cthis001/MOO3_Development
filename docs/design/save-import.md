# Loading the original's saves (plan 7.5)

cthis chose the full import: the port loads one of the original's
`.gam` saves and play goes on from it. This page is the plan. The
layouts found so far are in
[`../reverse-engineering/save-files.md`](../reverse-engineering/save-files.md).

## Why it goes in stages

The original writes every object field by field. There are no lengths
and no field names. A reader that is one byte out reads everything
after it wrong. So each section is read whole, and the check is
exact: the reader has to end on the section's last byte, in every
sample save. That check is strong enough to prove a layout. Each stage
also says what the fields mean where the port needs them.

The samples are the original's own saves. They are kept in the
install's `SaveGameFiles` folder, outside the repository:

* turns 1, 5 and 10 of a Human game against eight computer players;
* the autosaves of turns 6 to 10.

The tests read every `.gam` they find there. A stage that meets a new
kind of object in a new save gets that object added.

## Stages

1. **The small sections** (done here). These are 12 sections:
   * the game state, species and power ratings;
   * foreign relations, with their diplomatic messages, deals and
     leaders;
   * the senate and its laws, the leader history and the Antarans;
   * random events and their effects;
   * the data kept outside the hash, the host's data and the situation
     report.

   `moo3_data::gam::Save::small_sections` reads them.
2. **Technology** (`TECHNOSV`, about 420 KB, done). The game's 516
   technology applications, then each empire slot's research: six
   areas, six fields of study with their levels and points, and the
   applications researched or under way. `Save::technology` reads it.
3. **The galaxy** (`GALAXYSV`, about 500 KB, done). The map's
   settings, then every star with its lanes and planets. Each planet
   has its regions, economic activities, specials, what each empire
   knows of it, its colony and its moons. `Save::galaxy` reads it.
4. **The players** (`PLAYERSV`, about 670 KB, done). Each empire and
   its units: the empire record, sectors and systems as political units,
   ships, designs, task forces, groups, leaders, spies and the AI's
   memory. `Save::players` reads it.
5. **Building the game.** A `GameState` is made from what the stages
   read. The original's ids and objects map to the port's. The port's
   own fields that the original has no counterpart for get the values
   a new game would give them.

   Saves in the port are replays: the start and each turn's orders. A
   game loaded from the original has no such start. So its save starts
   from the loaded state, not from a seed.
6. **In the client.** LOAD GAME lists the original's saves beside the
   port's. A loaded game plays on.

Each stage is its own PR or several. Each is proved on the samples
before the next starts. Stage 5 is checked by loading a sample, then
comparing what the port shows with the original's own screens for that
save:
* each empire's treasury, taxes and planets;
* the turn;
* the map.
