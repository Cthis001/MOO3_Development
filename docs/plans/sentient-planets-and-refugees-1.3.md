# Design: sentient planets and refugees in 1.3 (row 10.48)

cthis wants both in 1.3 (2026-12-31, [original-bugs.md](../original-bugs.md) row 16) and wanted to see the design before anything is built. It offers
a recommended version and a simpler one. **cthis chose the recommended version on 2027-01-02. Nothing is built yet.** Games of the original's keep having neither.

"Sheet" marks what the original left behind; "ours" marks our own idea.

## What the original left behind

Read from the original's files on 2027-01-02.

| | Sentient planet | Refugees |
|---|---|---|
| In `Specials.txt` | A whole row of `Planetary Specials`: weight 1 of 46, for the whole planet, `Durable` 100 (terraforming never removes it) | `RefugeeTable`, rows 2 to 8. Rows 2 and 7 bring a leader (the same event as `RescueLeader`), the other five are empty |
| What it does | Government efficiency x 0.8, recreation efficiency x 0.25 | Nothing is said |
| Texts | A name and a description: the planet's life shares one mind and resents outsiders. The readme describes it too | Placeholders only |
| Pictures, sounds, reports | None found | None found |
| Why it never comes | The program doesn't know its class | The same, and no row leads to the table |

So the sentient planet was nearly finished. Of the refugees we know that they were to be *found* on a planet, like a splinter colony, and that some brought a leader.

## Recommended version

### Sentient planets

* **Where.** Where the sheet's draw lands on that row. Today the draw is made and gives nothing, so a galaxy from the same seed is otherwise the same. Homeworlds never have one.
* **Against its owner** (sheet): government x 0.8 and recreation x 0.25 on the planet, so it is harder to keep calm. Terraforming doesn't end it.
* **For its owner** (ours): research efficiency x 1.25 on the planet, as its people study the mind. Without this it would only be a planet to avoid.
* **Against its neighbours** (ours): who lands troops meets the planet too. The owner's side fights at 1.25 times its strength there. Nothing
  reaches other planets or ships.
* **Looks.** The planet's own picture, with the special's name where specials are listed. No new picture.
* **Told** (sheet): the game's usual line for a special found, with its name. Its description gets one sentence of ours for the two rules above.
* **Choice.** To settle it or not, and what to build there.
* **Computer empires** play by the same rules. Their governors already weigh a planet's efficiencies, so they lean to research there. They choose planets
  to settle by climate and room, as now, and neither seek nor avoid it.

### Refugees (all ours, but for the leader)

* **When.** An empire's planet is bombed or fought over after at least five quiet turns, or is conquered. So a long siege sends people away once, and its
  end once more. Random events, revolts and gifts send nobody.
* **How many.** One in five of the people left on the planet. Fewer than a tenth of a population unit don't go.
* **Where to.** Three groups in four go to another planet of their own empire. One in four goes abroad: to the nearest empire theirs has met and isn't at
  war with. If the one has no place the other is tried, and if neither has, they stay. A place is a planet in migrants' reach, struck by nobody
  for five turns, that they can live on, with a region that is empty or their own people's. Planets where Harvesters live are left out, as they
  would be eaten.
* **What they bring.** Themselves: workers, mouths to feed, and abroad their own species, with its own climates and taste in government. One group in five
  that goes abroad brings a leader, if the empire has a free place (the sheet has a leader in two rows of seven).
* **Told.** A SitRep line to who loses them, and to who takes them: how many, who they are, from where and to which planet. A leader has the game's own line.
  The planet screen counts them among those who left and arrived.
* **Choice.** One switch for the whole empire, "Refugees: welcome / turn away", welcome at first. Turned away, they try the next empire. One's own people always may come.
* **Computer empires** always welcome them.
* **Never.** The New Orions' people stay put (cthis, row 10.25), and so do natives. There is no effect on relations between empires.

### How often

Counted in the port with 1.3's rules, six computer-played empires, Fewer specials (the default), before any of this is built. The groups are those that
*would* leave; nobody was moved. Galaxies: 300 of each size. Wars: 12 games of 200 turns each.

| | 50 stars | 100 stars |
|---|---|---|
| Sentient planets in a galaxy | 0.6 (none in 53% of them) | 1.4 (none in 23%) |
| Attacks on a planet after quiet turns, or conquests, in a game | 30 | 34 |
| Of those, with enough people to send some at one in ten | about 18 | about 20 |
| People who would leave in a game, all empires, at one in ten | 14 | 16 |

At the one in five proposed, that is somewhat more than 20 groups a game and about 30 people, 1.5 or so to a group. About five groups
would go abroad and one would bring a leader. One empire of six would see three or four groups leave and about one arrive from abroad. It colours a war and doesn't decide it.
These last figures are worked out from the table, not counted. "Own first, abroad only if there is no room at home" was counted too: two groups went abroad
in twelve games, so a player would never meet them. Hence the one in four.

### The same on every machine

Both run in the turn, in fixed point, with planets walked in one order. Refugees roll on a random stream of their own, so no other roll moves. The switch is an
order like any other, sent with the turn and kept in the save. Each part takes its own protocol number. 1.3 games begun earlier get refugees only if their saves can still be
replayed by the old rule (`PastRules`), and never a sentient planet, for the galaxy is made already.

### What it costs

| Part | Work | Size |
|---|---|---|
| Sentient planet | The class, the two figures of ours, one sentence of text, tests | S |
| Refugees, the rule | Who leaves, where to, the leader, old saves, tests. Most of it is `moo3_sim::migration` as it stands | M |
| Refugees, the screens | The switch and its order, four SitRep lines, a place on the EMPIRE screen | S |
| Afterwards | 12 or more games with and without: population, planets, conquests, leaders. QA on the screens with the original's files | S |

Two pull requests: sentient planets first, then refugees.

## Simpler version

* **Sentient planets** exactly as on the sheet: the two penalties, the game's own name and description, nothing of ours. A planet to think twice about.
* **Refugees are found**, as the original seems to have meant. One splinter colony in three is a refugee camp instead. Its people, as many as the colony would have had,
  move to the finder's nearest planet with room, and if there is none they stay on as natives. Three camps in sixteen bring a leader, the chance
  of a 2 or a 7 with two four-sided dice (our guess at how the table was rolled). One SitRep line, no switch, nothing to do with wars.
* **How often:** sentient planets as above. Worked out from the sheet's weights (12 to 1), 2 to 3 camps in a 50-star galaxy and 5 to 6 in a 100-star one.
* **Cost:** one S pull request, new 1.3 games only.

## Why the first is recommended

A camp that is found is nearly what splinter colonies and abandoned colonies are already. People who flee a war are something the game doesn't have, and both
sides see them. And a sentient planet with penalties alone is one that a careful player leaves empty.

## For who builds it

* `specials::Class::from_id` knows no `SpSenPla`; only a 1.3 game may. The row rolls no dice of its own, so the specials' stream stays in step.
* On a planet nobody owns a special's effects count twice (`specials::copies`). None of these matter there.
* `Standing::struck` runs from 5 down and is also set by random events (14 to 26 strikes a game without a fight): ask for a battle or a landing too.
* Ground strength: the special is no tag the ground battle reads, so the 1.25 is asked for by class.
* Row 10.25 changes how migrants choose. Build refugees after it, or try the trial games again then.
