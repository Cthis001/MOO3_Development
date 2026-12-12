# Ship design files (`.shp`)

Plan item 2.11. The premade designs live in
`GameDataSets/Classic_01/GameData/Common/Ships.mob` (19 files: 8 under
`Ships/General/`, 11 under `Ships/New Orions/`). Each is one serialized
`tShipDesignStencil`. The reader is `moo3_data::ships`; all 19 files parse
with no bytes left over.

Addresses are in the GOG v1.25 `moo3.exe`.

## Encoding

The game's serializer is shared with save games and network messages:

| Value | Encoding |
|---|---|
| integers | big-endian |
| class level | each level of an object (base class, then subclass) begins with a `0xC1` byte |
| tag | 8 ASCII bytes stored reversed (`ShipHull` is stored `lluHpihS`); padded with spaces or NULs, sometimes on the left (`"  Hull13"`) |
| fixed-point number | `i64` in 48.16 format (`0x10000` = 1.0) |
| string | `u32` count of UTF-16 units, then UTF-16BE |

## Design (`tShipDesignStencil`, reader `0x5f7130`)

Loaded by `0x49f070`, constructed at `0x49e830`.

| Field | Type | Example (Guardian) |
|---|---|---|
| marker | `C1` | |
| name | string | `Guardian` |
| hull size tech application | tag | `TAHULL13` |
| hull style tech application | tag | `TASYSTSH` |
| hull style code | tag | `Systship` |
| armor thickness tech application | tag | `TAUHVARM` |
| armor class tech application | tag | `TAARMR10` |
| mission (`+0x48`) | u32 | 0: a row of `TaskForceRules` `MissionShipRules` (0 long range, 1 short range, 3 indirect fire, 4 carrier, 6 recon, 7 transport, 8 colony, 9 outpost) |
| (unknown) | u8 | 0 |
| items | u8 count, then items | weapons and systems |
| frame | u8 count, then items (`0x49e7e0`) | always 4: armor class, armor thickness, hull size, hull style |
| (unknown) | u8, u8, u16, u32 | 0, 1, 18, 7 |
| cached totals (`+0x70` to `+0xb0`) | 9 fixed | 2 hull points, 4 warp speed, 5 armor points, 6 armor threshold, 8 cost; the rest not mapped |
| (unknown) | 3 × u8 | 0, 0, 0 |

## Items

An item is an 8-byte class tag, then the fields read by that class's
virtual `read` method (vtable slot 7). The factory `0x5fc120` maps the tag
to a class; the tag table is filled at `0x401d30` (`0x91de30`, 23 entries,
in factory order).

Every `read` method skips its own `C1` marker and then calls its parent's
reader, which skips the next one. So a `tShipEmptySpace` item is
`C1 C1 C1 <base fields> <standard fields>`.

Shared parts:

* **base** `tShipDesignItem` (`0x5f7080`): `C1`, tag category, tag code,
  fixed value, tag tech application (`TA…`), tag tech (`TB…`), u32 number.
* **standard** `tShipDesignItemStandard` (`0x5fae60`): `C1`, base, fixed
  amount, u32 count, u8 n, then n `tTagValueOperator` (tag target, fixed
  value, u8 operator character such as `*`).

| # | Tag | Class | `read` | Fields after its marker |
|---|---|---|---|---|
| 0 | `ShWepSys` | tShipWeapon | `0x5faf20` | standard, u32, 10 fixed, u8, fixed, tag mount, tag, u32 n, n tags (modifications) |
| 1 | `tShipEmt` | tShipEmptySpace | `0x5fb0f0` | standard |
| 2 | `ShipHull` | tShipHullSize | | base, fixed, u32 |
| 3 | `ShHulOpt` | tShipHullStyle | | base, fixed, u8 |
| 4 | `ArmorThk` | tArmorThickness | | base, 3 fixed |
| 5 | `ArmorCls` | tArmorClass | | base, 2 fixed |
| 6 | `ShEngine` | tShipEngine | | standard, 3 fixed |
| 7 | `ShldTech` | tShieldGenerator | | standard, 3 fixed, 8 raw bytes (a tag), fixed |
| 8 | `ShdGenSz` | tShieldGeneratorSize | | standard, 2 fixed |
| 9 | `ShipWarp` | tWarpEngine | | standard, fixed |
| 10 | `ShipItem` | tShipDesignItemStandard | | (no own marker) standard |
| 11 | `ShpMItem` | ctor `0x4a28d0` | | standard |
| 12 | `WpnMntOp` | tWeaponMountOption | | base, 10 fixed |
| 13 | `ShWepMod` | tShipWeaponModification | `0x5fb400` | base, fixed, u32, 13 fixed |
| 14 | `WarhdMod` | tMissileWarheadModification | `0x5fb4e0` | base, fixed, u32, 13 fixed |
| 15 | `Warheads` | tMissileWarhead | `0x5fb5c0` | base, u32, 14 fixed, u32 n, n tags |
| 16 | `MslChOpt` | tMissileChassisModification | `0x5fb750` | base, fixed, u8 n, n tag-value-operators |
| 17 | `MslChass` | tMissileChassis | `0x5fb7f0` | base, 4 fixed, u32, embedded warhead, 6 fixed, u32 n, n tags |
| 18 | `TAMISRAK` | tMissileRack | `0x5fb960` | standard, u32, embedded missile chassis |
| 19 | `FtrWeapn` | tFighterWeapon | `0x5fb9b0` | same as `Warheads` |
| 20 | `FtrWpMod` | tFighterWeaponModification | `0x5fbb40` | same as `WarhdMod` |
| 21 | `FtrChass` | tFighterChassis | `0x5fbc20` | standard, 3 fixed, u32, embedded fighter weapon, 6 fixed, u32 n, n tags |
| 22 | `FtrChOpt` | tFighterChassisModification | `0x5fbd80` | same as `MslChOpt` |

The embedded objects (missile rack → chassis → warhead, fighter chassis →
weapon) are read through a vtable call on a member the constructor already
set, so they carry no class tag of their own. Which class each member is
was confirmed by the data: with these choices every shipped design parses
exactly.

Classes 12 to 17, 19, 20 and 22 do not occur as top-level items in the
shipped designs (counts over all 19 files: `ShipItem` 64, `ShWepSys` 35,
`ShpMItem` 24, 19 each of `tShipEmt`, `ShEngine`, `ArmorCls`, `ArmorThk`,
`ShipHull`, `ShHulOpt`, then `ShipWarp` 12, `ShldTech` 11, `TAMISRAK` 5,
`FtrChass` 3). Their readers are implemented from the decompiled code alone.

## Still open

* Names for the unknown integers and most arrays of fixed values. The
  weapon's are known (pass 14): its u32 is the `WeaponsTable` row
  (`Weapon#`), and its ten values are, in order, `MaxAccry`, `AccDisSt`,
  `AccDisEn`, `NearDamg`, `FarDamag`, `DmgDisSt`, `DmgDisEn`, `DmgDelta`,
  `ArmrPier` and `ShldPen`, after the design's modifications. An
  unmodified Laser or Mass Driver carries its row unchanged, a Mass
  Driver tells the two fall-offs apart (accuracy 4500 to 5733.33, damage
  5732 to 5733.33), and a Mauler and a Particle Beam tell the last two
  apart. `DmgDelta` is never modified. Fire delay and shots are not
  stored; they come from the row.
* What cached totals 0, 1, 3 and 7 are (likely space, mass and similar
  totals the design screen shows). Totals 5 and 6 are the armor class's
  values times the thickness's (checked on every shipped design); the
  combat ship builder reads 2, 5 and 6 (pass 15).
* The shield generator's tag (`TALGSHDG`, `TASMSHDG`) and last value.
