# The ship designer and the AI's designs

Plan item 5.8. Addresses are in the GOG v1.25 `moo3.exe`. The file format
of a design is in [`ship-designs.md`](ship-designs.md). Ported so far in
`crates/moo3-sim/src/designer.rs` (the totals) and
`moo3_data::ships` (reading and writing `.shp`).

## How a computer empire gets new designs

Every 16 turns a computer empire runs `0x6378a0`: when the game's turn
counter is a multiple of 16 and the slot is not a person's, after the
border policies (`0x6378f0`). It calls `0x637da0` and then the empire's
slot `0x110` (`0x6b59c0`). The turn is counted from 1, so the port's test is
`(turn + 1) % 16 == 0`.

Slot `0x110` (plan 9.36) clears out what the redesign replaced. `0x6a9510`
takes ships of outdated designs that nobody has worked on out of the first
three places of each military queue (`Command::DropOldBuilds`). Then every
design still in use is marked (`0x678ff0`: ships `0x6a95d0`, queues `0x6c3250`
and `0x6dc380`), and `0x6790d0` deletes the outdated ones without a mark.

Ported in pass 83: `ai.rs` `redesign`, `designer::redesign`, and the
orders `Redesign` (tag 39) and `ForgetRefits` (tag 40).

The list is filled as technologies are learned: the end of `0x55ec90`
(at `0x55f3fa`) adds the technology's class (application `+0x20`) to the
list of the empire's AI military (`0x62d040`) through `0x6382f0`, when
the empire has one. The port keeps it on `Research::refits`, as the
group of missions each class marks (the same class or group twice
changes nothing), for every empire. Technologies known at game start go
through the same code.

**At game setup** (`tEmpire` slot 76, `0x672d40`) every empire that is not a
person's designs its ships for missions 0 to 9 in that order (`0x6380d0`,
mode 0), whatever it learned: a computer empire's own 45 designs, by mission,
come before its 8 starting ones in the turn 1 save. This leaves the list of
learned parts alone: in the saves of turns 1 and 5 every empire's list still
marks carriers, indirect fire and defence, everything, armour, then beams.
So **on turn 16 each computer empire redesigns for every mission**, in the
order 4, 5, 3, 0, 1, 2, 6 to 9. The port emptied the list at setup until
2026-12-24, so its computers kept their first designs until they learned
something for the mission.

`0x637da0` walks the technologies the empire learned since the last
time (AI empire `+0x274` count, `+0x278` items, 8-byte class tags). Each
class marks some missions for a redesign, once each:

| Class | Missions redesigned |
|---|---|
| `ShWepMod`, `WpnMntOp`, `ShWepSys` | 0, 1, 2 (the beam ships) |
| `ShEngine`, `ShpMItem`, `ShipItem`, `ShipWarp` | 0 to 9 (all) |
| `ShldTech`, `ArmorThk`, `ArmorCls` | 0 to 5 |
| `WarhdMod`, `Warheads`, `MslChass`, `MslChOpt` | 5 and 3 |
| `FtrWpMod`, `FtrWeapn`, `FtrChass`, `FtrChOpt` | 4 |

For each marked mission it issues order 53 (`0x638020`: a two-argument
command with the mission). After the list it issues order 33
(`0x638320`), which only empties the list (`0x6383a0`).

The missions are the rows of `TaskForceRules` `MissionShipRules`:

| Row | Mission | Mandatory | Recommended | Maximize | Defense | Speed |
|---|---|---|---|---|---|---|
| 0 | long range | `InfoWeap` | `UniSpace` | `AccDisEn` | 3 | 100 |
| 1 | short range | `InfoWeap` | `UniSpace` | `NearDamg` | 3 | 100 |
| 2 | planet destroyer | `InfoWeap` | `UniSpace` | `PntDstWp` | 3 | 100 |
| 3 | indirect fire | `InfoMisl` | `InfoMisl` | `FarDamag` | 1 | 80 |
| 4 | carrier | `InfoFWpn` | `InfoFWpn` | `UniSpace` | 1 | 100 |
| 5 | flotsam defense | `InfoWeap` | `UniSpace` | `FireDlay` | 2 | 100 |
| 6 | recon | `OffTgtRg` | `UniSpace` | `UniSpace` | 1 | 100 |
| 7 | transport | `TrpCap` | `UniSpace` | `UniSpace` | 1 | 60 |
| 8 | colony | `Colony` | `UniSpace` | `UniSpace` | 0 | 60 |
| 9 | outpost | `Outpost` | `UniSpace` | `UniSpace` | 0 | 60 |

(`0x5a0990` reads columns 0 to 4 of a row: mandatory, recommended,
maximize, defense, speed.)

## Order 53: redesign a mission

The empire's order handler (`0x674c30`, case `0x35`) calls `0x6380d0`
with the mission and mode 2:

1. A designer is made for the empire (`0x4fa270`, 0x618 bytes) and it
   builds its catalog of parts (below).
2. `0x62b550` gives the hull rows to design for, from the largest hull
   the empire can build (`h`, empire slot `0x384`):

   | Missions | First row | Last row |
   |---|---|---|
   | 0, 3, 4 | `ceil(2h/3) + 1` | `h` |
   | 1, 5, 6 | `ceil(h/2)` | `h` |
   | 2 | `h` | `h` |
   | 7 | `ceil(h/4)` | `ceil(h/2)` |
   | others (8, 9) | none | |

   Both are then lowered by one (rows count from 0).
   Hull styles are numbered by `0x49f150`: 2 `Starship`, 1 `Systship`,
   0 `Orbital`.
3. Mode 2 first drops the empire's designs of that mission with style 2,
   and with style 1 unless the mission is 7 (`0x6790d0`, any hull size;
   it does nothing for a person's empire, and a design still in use is
   only marked, `+0xba`). The port marks every one (`Design::obsolete`):
   orders given for it this turn still stand, and the AI no longer picks
   it.
4. With no rows (colony and outpost ships) it designs once for style 2
   and once for style 1 with `0x506130`, which picks the smallest hull
   that fits the mandatory part (below).
5. Otherwise it walks the hull sizes `0x49f540` names (`  Hull00` to
   `  Hull13` for rows 0 to 13, which it is passed plus one), each known
   when the empire knows that technology (`0x55be00`). Sizes before the
   first row that the empire does not have shift the count down; from the first row to the
   last, each size the empire has gets a design for style 2 and, unless
   the mission is 7, style 1 (`0x5060b0`: mission, hull, style, then the
   auto-design `0x504480`).
6. For missions below 5 it also drops its style-0 designs and designs a
   base (style 0) from the largest hull down, keeping the first that
   works.
7. Each design that works is added (`0x508d00`): its totals are checked
   (`0x508ea0`: a warp drive if and only if the style needs one, the
   parts fit the hull, a sub-light engine, every required system), the
   design is written to a buffer (`0x5f6cb0`) and sent as order 54
   (`0x49ee70`, `AddDesign` in the port).

## The catalog of parts (`0x4fb980`)

For each technology the empire knows (state 3, in the tech map's order),
the class of its row in `ApplicationsClasses` decides the list it joins
and the class of the part:

| Class | Part | Designer list |
|---|---|---|
| `ShipHull` | `tShipHullSize` | `+0x08` |
| `ShHulOpt` | `tShipHullStyle` | `+0x14` |
| `ArmorThk` | `tShipArmorThickness` | `+0x20` |
| `ArmorCls` | `tShipArmorClass` | `+0x2c` |
| `ShldTech` | `tShipShieldGenerator` | `+0x38` |
| `ShdGenSz` | `tShipShieldGeneratorSize` | `+0x44` |
| `ShEngine` | `tShipEngine` | `+0x50` |
| `ShipWarp` | `tShipWarpEngine` | `+0x5c` |
| `ShpMItem`, `ShipItem` | standard parts | `+0x68` |
| `ShReqSys` | standard parts (required) | `+0x74` |
| `ShWepSys` | `tShipWeapon` | `+0x80` |
| `WpnMntOp` | `tShipWeaponMountOption` | `+0x8c` |
| `ShWepMod` | `tShipWeaponModification` | `+0x98` |
| `WarhdMod` | `tMissileWarheadModification` | `+0xa4` |
| `Warheads` | `tMissileWarhead` | `+0xb0` |
| `MslChOpt` | `tMissileChassisModification` | `+0xbc` |
| `MslChass` | `tMissileChassis` | `+0xc8` |
| `FtrWpMod` | `tFighterWeaponModification` | `+0xd4` |
| `FtrWeapn` | `tFighterWeapon` | `+0xe0` |
| `FtrChOpt` | `tFighterChassisModification` | `+0xec` |
| `FtrChass` | `tFighterChassis` | `+0xf8` |

Each part reads its values from the technology's `Tag_Values` (virtual
slot 1). Every part keeps the class (`+0x08`), the technology's id
(`+0x10`), `SystCost` as its cost (`+0x18`), the `TA…` and `TB…` codes
and the technology's row. The rest, by class:

* hull size: `ShpCpcty` (capacity, default 1), `UseGraph`;
* hull style: `ShpCpcty`, and whether it needs a warp drive (unless
  `ShipWarp` is given as 0);
* armor class and thickness: `ArmorVal`, `Deflects` (default 1);
* sub-light engine: `MaxSpeed`, `UniSpace` (its share of the hull);
* warp drive: `MaxWarp`, and its `UniSpace` modifier;
* shield: `UniSpace`, `Recharge`, `  ShdStr`, `  StpPow`;
* standard parts: `UniSpace` (kept as a modifier when it is `*=`) and
  every other tag as a modifier;
* weapon: its `InfoWeap` row of `WeaponsTable` (columns 0 to 13 fill its
  stats, cost and space);
* mount options and weapon modifications: `UniSpace`, `SystCost`,
  `MaxAccry`, `AccDisSt`, `AccDisEn`, `NearDamg`, `FarDamag`, `DmgDisSt`,
  `DmgDisEn`, `DmgDelta`, `FireDlay` (modifications also `MultFire`,
  `ArmrPier`, ` ShldPen` and the `InfoWeap` row they fit);
* missile and fighter chassis: `UniSpace`, `NearDamg`, `FarDamag`,
  `FireDlay`, `UseGraph`; warheads and fighter weapons: an `Info…` row.

`ApplicationsClasses` `Pick_Limit` decides how a part joins a design
(`0x506910`): 0 or 1 replace the part of that class already there, 3
refuses a second copy of the same technology, 2 adds freely.

Ported in pass 78 as `designer::Catalog` (hulls through required systems;
weapons, missiles and fighters wait for their auto-design) and
`designer::part`, which builds a technology's part: every part of the 19
premade designs comes out the same from its technology, once the choices
the designer makes are put back (counts, an engine's speed, a shield's
generator size). The lists are sorted by the technology's place in
`TechApplications` (`0x49f0d0` compares `+0x30`), which is also the
part's number in a `.shp`. `TechApplication` now keeps `kUnicode` and
`kUnicodD` (the `TA…` and `TB…` codes), and `TechTree::classes` the
`ApplicationsClasses` rows.

### Choices a design makes

* **Sub-light engine** at a chosen speed (`0x506ea0`, ported as
  `designer::engine_at`): refused above the engine's `MaxSpeed`. The part
  takes the speed, and its `UniSpace` and second value are scaled by the
  speed over `MaxSpeed`.
* **Shield** of a technology and a generator size (`0x506c20`,
  `designer::shield_of`): cost, the share of the hull, strength
  (`+0x58`) and recharge (`+0x60`) are the technology's times the size's;
  the part keeps the size's `TA…` code and its share, and its space is
  the share times the hull's capacity.

### A new design (`0x4ff1e0`)

`designer::Draft::new`: a design named `Untitled n` (n is the empire's
design count plus one, `0x90a83c`) owned by the empire, with the empty
space part, every required system (`ShReqSys`), then the first armor
class and thickness. The hull size and style are chosen from their lists
(`0x5088b0`, `0x5089c0`; armor `0x508ae0`, `0x508be0`): each replaces the
frame part of its class and names it in the design's header. The hull's
`UseGraph` becomes the design's graphic number (the last `u32` of the
tail).

Designs the AI makes are named by `0x5066e0`: hull style (`Orb`, `Sys`,
`Str`, by the style's number), hull (`Lan` to `Lev` by its place in the
hull list), mission (`LR`, `SR`, `Plt`, `IF`, `Car`, `PtD`, `Rec`, `Trn`,
`Col`, `Out`) and the design count plus one in three digits, such as
`StrFriCol009` (`???` for anything unknown).

### Checks before a design is added (`0x508ea0`)

`designer::check`: a warp drive exactly when the hull style needs one,
the parts fit the hull, a sub-light engine gives some speed, and every
required system is there.

## What a design adds up to (`0x49eaf0`)

Ported as `designer::recompute`; it gives exactly the totals and part
sizes stored in all 19 premade designs.

1. The totals start at 1 for the hull cost, armor cost, capacity, armor
   and deflection, and 0 for speed, warp, space used and cost.
2. The frame, in order: hull size and style multiply the capacity by
   their `ShpCpcty` and the hull cost by their `SystCost`; the style
   says whether a warp drive is needed. Armor class and thickness
   multiply armor by `ArmorVal`, deflection by `Deflects` and the armor
   cost by `SystCost`.
3. Cost starts at the hull cost plus the armor cost, truncated.
4. Each part after the first, by class: a standard part with a
   `UniSpace *` modifier takes that share of the capacity; a sub-light
   engine its chosen share (`+0x60`), and it sets the speed; a warp drive
   the share its `UniSpace` modifier gives (1 without one), and it sets
   the warp speed; a shield its `+0x70` share. Every part adds its space
   times its count to the space used and its cost times its count to the
   cost (weapons, missile racks and fighter bays too).
5. If the parts fit, the first part (empty space) is given what is left.

## The auto-design (`0x504480`)

Ported in pass 79 as `designer::auto_design` for the unarmed missions
(recon, transport, colony, outpost); the armed branches (step 7's first
three) are still a first reading. With the mission, hull and style set
(`0x5060b0`; the AI passes 0 for the maximizing flag):

1. A new design (`0x4ff1e0`) gets every required system (`ShReqSys`),
   then the first armor class and thickness.
2. Mission, hull style and hull size are set (the last style and hull
   of the catalog when none was given), and the design is named.
3. The mission's row of `MissionShipRules` gives the mandatory tag, the
   defense and the speed (`0x5a0990`, columns 0, 3 and 4; column 1 is
   the maximize column, `NearDamg`, `AccDisEn` or `FireDlay`).
4. A style that needs a warp drive gets the newest one (`0x507060`).
5. The newest sub-light engine goes in at the mission's speed: its top
   speed (a tenth of it on the first style in the list) times the speed
   column, over 100 (`0x506e40`, `0x506e70`, `0x508810`). Whether the
   engine went in is what the auto-design returns.
6. The newest armor class (`0x508ae0`). Armor thickness (`0x508be0`):
   the first for a mission with defense 0, otherwise the hull's place
   plus the defense minus 2 (plus 1 on the first style), over the number
   of hulls, times the number of thicknesses, truncated, between 1 and the
   last.
7. A mission with defense gets the newest shield with generator size
   defense − 1 (at most the largest), `0x506b80`, `0x506bd0`, `0x5087c0`.
8. Missions that maximize a value pick parts by the `DefTgtRg` tag
   (`0x50b900`); only a person's designs ask for it.
9. Then by the mandatory column:
   * `InfoMisl` (ported in pass 81): see "Missiles" below;
   * `InfoFWpn` (ported in pass 82): see "Fighters" below;
   * `InfoWeap` (ported in pass 80, `designer::auto_design`): see
     "Beam weapons" below;
   * otherwise (recon, transport, colony, outpost): the special parts
     from the newest, with a modifier of the mandatory tag (`Colony`,
     `Outpost`, `TrpCap`, `OffTgtRg`). The first one found goes in: if it
     is larger than the free space it goes in anyway and the design
     fails; if its class has `Pick_Limit` 2 it goes in as many times as
     whole copies fit.

### Beam weapons

Ported in pass 80. A weapon part (`0x49fa20`, `designer::weapon_part`)
reads its `InfoWeap` row of `WeaponsTable`: columns 0 to 13 are fire
delay (`+0xb0`), shots (`+0xa8`), near and far damage (`+0x70`, `+0x78`),
damage falloff start and end (`+0x80`, `+0x88`), damage delta (`+0x90`),
accuracy (`+0x58`), accuracy falloff start and end (`+0x60`, `+0x68`),
cost, space, shield penetration (`+0xa0`) and armor piercing (`+0x98`).
The technology's other values (such as `PntDstWp`) stay as modifiers.
Mount options (`0x4a0d90`) and modifications (`0x4a1060`) keep factors,
1 unless the technology sets them; a modification also keeps the weapon
row it fits (`InfoWeap`, -1 for none). `0x509f10` (`designer::arm`) multiplies
the weapon's space, stats, fire delay and cost by the mount's factors and
then by each chosen modification's (in the order of the catalog's list;
shots are truncated to whole numbers), and the weapon keeps the mount's
and the modifications' `TA…` codes. Every weapon of the premade designs
comes out exactly so, except those on the point defense mount: the New
Orions' files were saved with an older row for it (near damage × 0.33,
damage falloff end × 0.75, no accuracy bonus).

The AI's choice (the `InfoWeap` branch of `0x504480`):

1. The budget is eight tenths of the free space. The value is the
   maximize column: largest near damage or accuracy falloff end, or
   smallest fire delay (`FireDlay`, which starts the best at 9999); any
   other column is read from the weapon technology's own modifiers
   (-1 without one, so only weapons with `PntDstWp` arm a planet
   destroyer).
2. For each weapon from the newest, on the first mount: each modification
   that fits it, from the newest, is applied when it improves the value
   (a factor over 1, or under 1 for fire delay) or keeps it and makes the
   weapon smaller, unless it makes the weapon larger than the budget and
   grows it.
3. The mount: the last one in the list that leaves the weapon smaller than
   the budget (the first mount when none does, and always the first when
   minimizing fire delay).
4. A weapon smaller than the budget with a better value is kept (the value
   of near damage, falloff end and fire delay is read again with the mount
   and modifications).
5. The best one goes in as many times as fit in the budget (at least 1),
   at place 1 among the parts.
6. With room left: the part with the smallest `OffTgtRg` that fits in half
   the free space (`0x50b900`); for `FireDlay` missions, more copies of
   the weapon to fill the space (`0x506ad0`); then point defense: the
   weapon with the shortest fire delay on the first mount (modifications
   that shorten fire delay or keep it and shrink the weapon, never one
   that grows it), as many as fit, also at place 1.

The first mount in the catalog's list is the point defense mount when the
empire knows it (it comes first in `TechApplications`).

### Missiles

Ported in pass 81.

* A warhead (`0x4a1480`, `designer::warhead_part`) reads its `InfoMisl`
  row of the missile table, columns 0 to 13 as a weapon's, laid out like
  a weapon modification: space `+0x40`, accuracy `+0x48`, accuracy
  falloff `+0x50`, `+0x58`, damage `+0x60`, `+0x68`, damage falloff
  `+0x70`, `+0x78`, delta `+0x80`, armor piercing `+0x88`, shield
  penetration `+0x90`, shots `+0xa0`, fire delay `+0xa8`.
* Warhead modifications (`0x4a17f0`) are weapon modifications for an
  `InfoMisl` row.
* A chassis (`0x4a1ba0`) keeps factors for space, damage and fire delay (1
  by default), its cost (0 by default) and `UseGraph`.
* A chassis option (`0x4a1db0`) keeps its cost and its other values as
  modifiers.

A missile (`0x507d40`, `designer::missile`) multiplies the warhead's near
and far damage and fire delay by the chassis's factors, then every stat by
each chosen modification's (and its cost), then its space by the
chassis's; that is also the missile's space. The chassis costs its own
cost times the warhead's, plus each option's cost. The options set the
missile's armor, deflection, shield stopping power, strength and recharge,
which are then multiplied by the newest armor class's armor and deflection
and the newest shield's three values. The premade racks agree in every
field but cost: they were saved when the options' cost was added to the
warhead's before multiplying.

A rack (`0x507670`, `designer::rack`) of n missiles takes the missile's
space n + 1 times and costs n missiles; it is named after the chassis
and the warhead's codes.

The AI (the `InfoMisl` branch of `0x504480`) takes the newest warhead in
the newest chassis whose missile fits in a sixth of the free space (none:
no design), switches on each chassis option and warhead modification
from the newest that keeps it there, and adds as many racks of 5 as fit
in the free space at place 1. With 2 or more missiles of the first
warhead in the first chassis still fitting, it adds racks of those too:
of 5 when 6 or more fit (a sixth as many racks), otherwise one rack of
one fewer than fit.

### Fighters

Ported in pass 82.

* A fighter weapon (`0x4a1f30`, `designer::fighter_weapon_part`) reads
  its `InfoFWpn` row of the fighter weapon table, laid out as a warhead.
* Fighter weapon modifications (`0x4a2280`) are weapon modifications for
  an `InfoFWpn` row.
* A fighter chassis (`0x4a25f0`) keeps its space share and cost as a
  standard item's, factors for near and far damage and fire delay (1 by
  default), and `UseGraph`.
* Its options (`0x4a27e0`) are read as missile chassis options.

A fighter (`0x50acf0`, `designer::fighter`) multiplies the weapon's cost
and every stat by each chosen modification's. The chassis's space is its
share times the weapon's space, its cost its own times the weapon's; it
multiplies the weapon's near and far damage and fire delay by its
factors. Options add their cost and set the armor and shield values,
which the newest armor class and shield multiply, as for missiles. The
three premade fighters agree in every field, cost included.

The AI (the `InfoFWpn` branch of `0x504480`) takes the newest weapon in
the newest chassis whose fighter fits in the free space (none: no
design), switches on each chassis option and weapon modification from
the newest that keeps it fitting, and adds as many as fit at place 1.
Fighters of the first weapon in the first chassis then fill what is left,
when one or more fit.

### Colony and outpost ships (`0x506130`)

`designer::smallest_design`: for missions with no hull rows. It takes
the newest special part with the mandatory tag, and the shares of the
hull that the required systems, the newest warp drive (if the style
needs one) and a tenth of the newest engine's share take. With those at
1 or more it gives up; otherwise the part's space over what is left is
the capacity needed, and the first hull in the list with a larger
`ShpCpcty` is used (the style's own capacity is not counted). The design
gets the warp drive, one copy of the part and the engine at a tenth of
its top speed, and must pass the checks (`0x508ea0`).

For a starting empire this gives a colony ship on `Hull05` (star ship)
or `Hull04` (system ship), outposts on `Hull03` or `Hull02`, scouts on
every hull, and transports from `Hull02` up.
