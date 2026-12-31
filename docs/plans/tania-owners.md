# Plan: the Tania planets fall in the original, not in the port (row 7.4)

QA, 2026-12-31: from the original's turn-200 KLACKON save the original loses Tania II, III, I and IV on turns 203 to 206
in three runs of three, all to the Trghugu. The port loses none. From the original's own save of turn 201 the port
loses them on the same turns. So the difference is made in the turn from 200 to 201.

## Steps

1. A probe outside the repository: play the save one turn in the port with several dice, and set the Trghugu's task
   forces (place, way, duty, troops) beside those in the original's saves of turn 201, seven of them, each with other dice.
   What all seven share and no port run has is a rule; the rest is chance.
2. Follow the first step that differs back to its inputs: the orders, the lists the military reads, what the load keeps.
3. Read that rule in the original's code before changing anything.
4. Fix it behind a `PastRules` flag with the next free `PROTOCOL`, with a test that fails without it.
5. Replay the save to turn 210; load older saves; parity floors; all tests; documents, plan row, handoff; merge on green
   Windows and Linux.

Who owns Tania II after it falls (the port: Trghugu at once, the original: nobody until turn 206) is looked at only if
it has the same cause.

## Outcome (2026-12-31): chance, no rule changed

**What decides it.** Fourteen of the Trghugu's armadas stand at Pinell on turn 200. Loading the save makes their
military look at all of them again (original bug 104), and it draws one target for the whole group. If that is Tania
the four planets fall; if not, the group goes elsewhere. QA loaded the same unchanged save in all its runs, and the original
then rolls the same dice, so its three runs were one roll seen three times. The port has dice of its own, which gave Juza.

**The same turn with other dice:**

| Target of the armadas at Pinell | Weight's share | Port, 200 dice | Original, 18 dice |
|---|---|---|---|
| Tania (KLACKON) | 26% | 46 (23%) | 6 (33%) |
| Drakka (KLACKON) | 26% | 70 (35%) | 3 (17%) |
| Juza (empire 10) | 16% | 34 (17%) | 3 (17%) |
| Alsafi (empire 10) | 16% | 21 (10%) | 2 (11%) |
| Proxima (empire 10) | 16% | 29 (14%) | 4 (22%) |

Two smaller groups, at Firma and Ket, draw the same way: Tania 25% and 26% in the port. In the original the three groups
together drew Tania 21 of 54 (all five stars set against the shares: chi-square 7.1, p 0.13) times.

**With dice that pick Tania the port does what the original did.** Seven of seven such games lose Tania II, III, I and IV on
turns 203, 204, 205 and 206, and on turns 203 and 204 the people left on the other planets are the original's to the
hundredth but for IV on turn 204 (18.15 million, 18.79 in the original with two different dice; not looked at).

**And the original keeps Tania when its dice say so.** Played on to turn 206 in the original with dice that sent the armadas to Juza,
all four planets stay KLACKON's, with the people the port has on the same turns to within 0.01 million. With other dice that picked Tania
it lost II, III, I and IV on turns 203 to 206 again.

**PR 870** (the fastest ships leave the reserve first) changes nothing here: the same targets with each of 60 dice, and with
the save as it is no planet at Tania falls by turn 210.

**Not proved:** the original's draw was not replayed roll by roll. Its generator is known, but how many rolls the empire makes
before this one varies too much this late in a game to find the place.

## Tania II with 12 million people: another cause, not corrected here

Played on from turn 200 the port leaves Tania II to nobody and then to the Trghugu with 1.1 million on turn 206, as the
original does. The 12 million come only when the original's save of turn **201** is loaded: then the port's Trghugu land on
turn 203 and keep the planet (3 of 3 dice). The original with that save loaded does not: II is empty on turn 203 (one run).

What differs is one troop transport. On turn 201 it is on its way from Pinell to Tania. After the load both games look at
every task force again and both send ten of the twelve armadas on. The original then breaks up the transport and forms
two new ones at Pinell, a turn behind; in the port the first flies on and lands with the armadas. The rule is
`0x630560` and `0x6319c0` (transports and troops for the attacks) after a load, when the save's own list holds the transport
already, so that it is listed twice. Not traced.

## Another lead: the way round

The Trghugu's small forces at Firma and Ket that head for Tania or Drakka go by Juza, Wazn and Hapi in the original, every
time (61 of 61), and by Psi Caneri, Jotunhe and Alahain-B in the port, every time. The target is the same, the turn they arrive is not.
Not traced.
