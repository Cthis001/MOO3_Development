# Plan: buildings whose code is not eight letters show their name (row 7.14)

Client only: no turn rule, order, protocol or save change.

## Cause

QA (build af87294, turn 92) saw planets building `PlanetCm`, with no picture and no words. It is
the Planetology Complex, `PlanetCmp` in `TechTables.txt`.

A building is kept as a tag of eight letters, padded with spaces on the left, in the original as in the
port. The original looks a tag up in its map of technologies, whose keys are cut and padded the same way
(`0x47b430`), and reads the name, words and picture from the technology it finds (`0x665270`, `0x574110`).
It shows "Planetology Complex". The port looked the tag's letters up among the sheet's whole ids, which only
finds ids of exactly eight letters.

So it was more than one building: the ids of nine letters (`PlanetCmp`, `PlanetCon`, `PlantComm`,
`CloneCplx`, `SubTerFrm`, `OrientCom`) and those of seven or fewer (`Weather`, `Mints`, `BioBots`,
`GovBots`, `SciBots` and others).

The rules look a tag up as the original does (`planet_buildings::rule`), so the building is built, stands
and works; only what the screens say was wrong.

## Steps

1. `Names::tech_id`: the whole id a building's tag, or its letters in a report, stands for.
2. Use it wherever a building is named, described or pictured: the build lists and queues, REGIONS AND
   STRUCTURES, the PLANETS list, the SitRep (and its link to a technology).
3. Tests: ids of nine, eight and seven letters by themselves; every building of the install's sheet has its
   name, and no two technologies share a tag; the Planetology Complex, once built, cleans up pollution.
4. QA's save opened before and after, with a picture of the build list.
5. Plan row, handoff, pull request, merge on green Windows and Linux.
