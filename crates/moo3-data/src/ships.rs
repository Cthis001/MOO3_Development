//! Reader for the premade ship designs (`.shp`) in `GameData/Common/Ships.mob`.
//!
//! A `.shp` file is one `tShipDesignStencil` written by the game's own
//! serializer. The layout was read out of the original executable (design
//! reader at `0x5f7130`, item class factory at `0x5fc120`, one `read` method
//! per item class); `docs/reverse-engineering/ship-designs.md` has the
//! addresses and the field-by-field notes.
//!
//! Encoding rules shared by every field:
//!
//! * integers are big-endian;
//! * every class level of an object starts with a `0xC1` marker byte;
//! * a tag is 8 ASCII bytes stored in reverse order (so `"ShipHull"` is
//!   stored as `"lluHpihS"`), padded with spaces or NULs;
//! * numbers with a fraction are 48.16 fixed point in an `i64`, kept here as
//!   [`Fixed`] so loading stays bit-exact on every machine;
//! * strings are a `u32` character count followed by UTF-16BE.
//!
//! Many numeric fields are read and kept but their meaning is not mapped
//! yet. They are exposed as plain arrays so nothing in the file is lost and
//! later passes can name them without changing the reader.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{Read, Seek};
use std::path::Path;

use crate::error::{DataError, Result};
use crate::mob::MobArchive;

/// Marker byte that opens each class level of a serialized object.
const MARKER: u8 = 0xC1;

/// A 48.16 fixed-point number, exactly as the game stores it.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct Fixed(pub i64);

impl Fixed {
    pub const ONE: Fixed = Fixed(1 << 16);

    pub const fn from_int(v: i64) -> Self {
        Fixed(v << 16)
    }

    /// The raw 48.16 value.
    pub const fn raw(self) -> i64 {
        self.0
    }

    /// For display and tools only; simulation code should stay in fixed point.
    pub fn to_f64(self) -> f64 {
        self.0 as f64 / 65536.0
    }
}

impl fmt::Display for Fixed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_f64())
    }
}

/// An 8-byte identifier, in reading order (already un-reversed).
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct Tag(pub [u8; 8]);

impl Tag {
    /// A tag from its text, padded on the right with NULs. Longer text is cut
    /// to 8 bytes.
    pub fn new(text: &str) -> Self {
        let mut b = [0u8; 8];
        for (d, s) in b.iter_mut().zip(text.bytes()) {
            *d = s;
        }
        Tag(b)
    }

    /// True when every byte is NUL (an unset tag).
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&b| b == 0)
    }

    /// The text with surrounding spaces and NULs removed. The game pads some
    /// tags on the left (`"  Hull13"`), so compare trimmed text.
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0)
            .unwrap_or("")
            .trim_matches(|c| c == ' ' || c == '\0')
    }
}

impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Fields every design item starts with (`tShipDesignItem`, read at `0x5f7080`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ItemBase {
    /// Item category, usually the class tag again (`ShWepSys`, `ShReqSys`).
    pub category: Tag,
    /// Short id of the item type (`PartBm40`, `LifeSupp`).
    pub code: Tag,
    /// A per-type value; for most items it tracks the component's cost.
    pub value: Fixed,
    /// The tech application that provides the item (`TAPART40`).
    pub application: Tag,
    /// The matching `TB…` tag.
    pub tech: Tag,
    /// A row or id number; meaning not confirmed.
    pub number: u32,
}

/// A `tTagValueOperator`: apply `value` to the quantity named `target` with
/// the operator byte `op` (an ASCII character such as `*` or `+`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TagModifier {
    pub target: Tag,
    pub value: Fixed,
    pub op: u8,
}

/// `tShipDesignItemStandard` (read at `0x5fae60`): a base item plus an
/// amount, a count and a list of modifiers.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Standard {
    pub base: ItemBase,
    /// Size or space the item takes; meaning not confirmed.
    pub amount: Fixed,
    /// How many of the item the design carries.
    pub count: u32,
    pub modifiers: Vec<TagModifier>,
}

/// `tShipWeapon`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Weapon {
    pub standard: Standard,
    /// The weapon's row in `WeaponsTable` (its `Weapon#`).
    pub kind: u32,
    /// The weapon's stats after the design's modifications; see
    /// [`Weapon::stats`] for which is which.
    pub values: [Fixed; 10],
    pub mode: u8,
    pub value2: Fixed,
    /// The mount option tag (`TASTDMNT`, `TAPNTDEF`).
    pub mount: Tag,
    pub tag2: Tag,
    /// Weapon modification tags applied to this weapon.
    pub modifications: Vec<Tag>,
}

/// A design weapon's ten values by name. They are the `WeaponsTable`
/// columns of the same names after the design's modifications (matched
/// against the sheet: an unmodified Laser or Mass Driver carries its row
/// unchanged).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesignWeaponStats {
    /// `MaxAccry`.
    pub max_accuracy: Fixed,
    /// `AccDisSt`, `AccDisEn`.
    pub accuracy_falloff_start: Fixed,
    pub accuracy_falloff_end: Fixed,
    /// `NearDamg`, `FarDamag`.
    pub near_damage: Fixed,
    pub far_damage: Fixed,
    /// `DmgDisSt`, `DmgDisEn`.
    pub damage_falloff_start: Fixed,
    pub damage_falloff_end: Fixed,
    /// `DmgDelta`.
    pub damage_delta: Fixed,
    /// `ArmrPier`.
    pub armor_piercing: Fixed,
    /// `ShldPen`.
    pub shield_penetration: Fixed,
}

impl Weapon {
    pub fn stats(&self) -> DesignWeaponStats {
        let v = &self.values;
        DesignWeaponStats {
            max_accuracy: v[0],
            accuracy_falloff_start: v[1],
            accuracy_falloff_end: v[2],
            near_damage: v[3],
            far_damage: v[4],
            damage_falloff_start: v[5],
            damage_falloff_end: v[6],
            damage_delta: v[7],
            armor_piercing: v[8],
            shield_penetration: v[9],
        }
    }
}

/// `tMissileWarhead` and `tFighterWeapon`, which share one layout.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Warhead {
    pub base: ItemBase,
    pub kind: u32,
    pub values: [Fixed; 14],
    pub tags: Vec<Tag>,
}

/// `tMissileChassis`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MissileChassis {
    pub base: ItemBase,
    pub values: [Fixed; 4],
    pub number: u32,
    pub warhead: Warhead,
    pub more_values: [Fixed; 6],
    pub tags: Vec<Tag>,
}

/// `tFighterChassis`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FighterChassis {
    pub standard: Standard,
    pub values: [Fixed; 3],
    pub number: u32,
    pub weapon: Warhead,
    pub more_values: [Fixed; 6],
    pub tags: Vec<Tag>,
}

/// One item of a design, by class. The large ones are boxed: a long game keeps
/// tens of thousands of designs, and every item would be as large as the
/// largest.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Item {
    /// `ShWepSys`.
    Weapon(Box<Weapon>),
    /// `tShipEmt` (empty space) and `ShpMItem` (special systems such as
    /// sensors and ECCM): a standard item with nothing added.
    Empty(Standard),
    /// `ShipItem`: required systems (bridge, crew quarters, life support).
    Standard(Standard),
    /// `ShipHull`.
    HullSize {
        base: ItemBase,
        value: Fixed,
        number: u32,
    },
    /// `ShHulOpt`.
    HullStyle {
        base: ItemBase,
        value: Fixed,
        flag: u8,
    },
    /// `ArmorThk`.
    ArmorThickness { base: ItemBase, values: [Fixed; 3] },
    /// `ArmorCls`.
    ArmorClass { base: ItemBase, values: [Fixed; 2] },
    /// `ShEngine`.
    Engine {
        standard: Standard,
        values: [Fixed; 3],
    },
    /// `ShldTech`.
    Shield {
        standard: Standard,
        values: [Fixed; 3],
        tag: Tag,
        value: Fixed,
    },
    /// `ShdGenSz`.
    ShieldSize {
        standard: Standard,
        values: [Fixed; 2],
    },
    /// `ShipWarp`.
    Warp { standard: Standard, value: Fixed },
    /// `WpnMntOp`.
    MountOption { base: ItemBase, values: [Fixed; 10] },
    /// `ShWepMod`, `WarhdMod` and `FtrWpMod`, which share one layout.
    Modification {
        base: ItemBase,
        value: Fixed,
        number: u32,
        values: Box<[Fixed; 13]>,
    },
    /// `Warheads` and `FtrWeapn`.
    Warhead(Box<Warhead>),
    /// `MslChOpt` and `FtrChOpt`.
    ChassisOption {
        base: ItemBase,
        value: Fixed,
        modifiers: Vec<TagModifier>,
    },
    /// `MslChass`.
    MissileChassis(Box<MissileChassis>),
    /// `TAMISRAK`: a rack with the missile it fires.
    MissileRack {
        standard: Standard,
        number: u32,
        chassis: Box<MissileChassis>,
    },
    /// `FtrChass`: a fighter bay with the fighter it launches.
    FighterChassis(Box<FighterChassis>),
}

/// An item with the class tag it was stored under.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Component {
    pub class: Tag,
    pub item: Item,
}

/// One premade ship design.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ShipDesign {
    pub name: String,
    /// Tech application of the hull size (`TAHULL13`).
    pub hull: Tag,
    /// Tech application of the hull style (`TASYSTSH`).
    pub hull_style: Tag,
    /// Code of the hull style (`Systship`).
    pub hull_style_code: Tag,
    /// Tech application of the armor thickness.
    pub armor_thickness: Tag,
    /// Tech application of the armor class.
    pub armor_class: Tag,
    /// The ship's mission (design `+0x48`), a row of `TaskForceRules`
    /// `MissionShipRules`: 0 long range, 1 short range, ... 6 recon, 7
    /// transport, 8 colony, 9 outpost. Task forces pick ships by it.
    pub mission: u32,
    pub header_flag: u8,
    /// Weapons and systems.
    pub items: Vec<Component>,
    /// Armor class, armor thickness, hull size and hull style.
    pub frame: Vec<Component>,
    pub tail_bytes: [u8; 2],
    pub tail_u16: u16,
    pub tail_u32: u32,
    /// Nine totals the game caches with the design (`+0x70` to `+0xb0`).
    /// Known: 2 hull points, 4 warp speed, 5 armor points, 6 armor
    /// threshold, 8 cost. Armor points are the armor class's first value
    /// times the thickness's first, the threshold their second values
    /// multiplied.
    pub totals: [Fixed; 9],
    pub tail_flags: [u8; 3],
}

impl ShipDesign {
    /// Parse one `.shp` file. `file` names it in errors.
    pub fn parse(file: &str, bytes: &[u8]) -> Result<Self> {
        let mut r = Reader {
            file,
            b: bytes,
            p: 0,
        };
        let design = r.design()?;
        if r.p != bytes.len() {
            return Err(r.err(format!("{} bytes left after the design", bytes.len() - r.p)));
        }
        Ok(design)
    }
}

impl ShipDesign {
    /// The design in the `.shp` format, as the game's serializer writes it
    /// (`0x5f6cb0`, the buffer order 54 carries). [`ShipDesign::parse`]
    /// reads it back unchanged.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer(Vec::new());
        w.design(self);
        w.0
    }
}

/// Writes what [`Reader`] reads, field for field.
struct Writer(Vec<u8>);

impl Writer {
    fn marker(&mut self) {
        self.0.push(MARKER);
    }

    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }

    fn u16(&mut self, v: u16) {
        self.0.extend(v.to_be_bytes());
    }

    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_be_bytes());
    }

    fn fixed(&mut self, v: Fixed) {
        self.0.extend(v.0.to_be_bytes());
    }

    fn fixeds(&mut self, v: &[Fixed]) {
        for &x in v {
            self.fixed(x);
        }
    }

    fn tag(&mut self, t: Tag) {
        let mut b = t.0;
        b.reverse();
        self.0.extend(b);
    }

    fn len(&mut self, n: usize) {
        self.u32(u32::try_from(n).unwrap_or(u32::MAX));
    }

    fn count(&mut self, n: usize) {
        self.u8(u8::try_from(n).unwrap_or(u8::MAX));
    }

    fn string(&mut self, s: &str) {
        let units: Vec<u16> = s.encode_utf16().collect();
        self.len(units.len());
        for u in units {
            self.u16(u);
        }
    }

    fn tag_list(&mut self, tags: &[Tag]) {
        self.len(tags.len());
        for &t in tags {
            self.tag(t);
        }
    }

    fn modifiers(&mut self, mods: &[TagModifier]) {
        self.count(mods.len());
        for m in mods {
            self.tag(m.target);
            self.fixed(m.value);
            self.u8(m.op);
        }
    }

    fn base(&mut self, b: &ItemBase) {
        self.marker();
        self.tag(b.category);
        self.tag(b.code);
        self.fixed(b.value);
        self.tag(b.application);
        self.tag(b.tech);
        self.u32(b.number);
    }

    fn standard(&mut self, s: &Standard) {
        self.marker();
        self.base(&s.base);
        self.fixed(s.amount);
        self.u32(s.count);
        self.modifiers(&s.modifiers);
    }

    fn warhead(&mut self, h: &Warhead) {
        self.marker();
        self.base(&h.base);
        self.u32(h.kind);
        self.fixeds(&h.values);
        self.tag_list(&h.tags);
    }

    fn missile_chassis(&mut self, c: &MissileChassis) {
        self.marker();
        self.base(&c.base);
        self.fixeds(&c.values);
        self.u32(c.number);
        self.warhead(&c.warhead);
        self.fixeds(&c.more_values);
        self.tag_list(&c.tags);
    }

    fn component(&mut self, c: &Component) {
        self.tag(c.class);
        match &c.item {
            Item::Weapon(wp) => {
                self.marker();
                self.standard(&wp.standard);
                self.u32(wp.kind);
                self.fixeds(&wp.values);
                self.u8(wp.mode);
                self.fixed(wp.value2);
                self.tag(wp.mount);
                self.tag(wp.tag2);
                self.tag_list(&wp.modifications);
            }
            Item::Empty(s) => {
                self.marker();
                self.standard(s);
            }
            Item::Standard(s) => self.standard(s),
            Item::HullSize {
                base,
                value,
                number,
            } => {
                self.marker();
                self.base(base);
                self.fixed(*value);
                self.u32(*number);
            }
            Item::HullStyle { base, value, flag } => {
                self.marker();
                self.base(base);
                self.fixed(*value);
                self.u8(*flag);
            }
            Item::ArmorThickness { base, values } => {
                self.marker();
                self.base(base);
                self.fixeds(values);
            }
            Item::ArmorClass { base, values } => {
                self.marker();
                self.base(base);
                self.fixeds(values);
            }
            Item::Engine { standard, values } => {
                self.marker();
                self.standard(standard);
                self.fixeds(values);
            }
            Item::Shield {
                standard,
                values,
                tag,
                value,
            } => {
                self.marker();
                self.standard(standard);
                self.fixeds(values);
                self.tag(*tag);
                self.fixed(*value);
            }
            Item::ShieldSize { standard, values } => {
                self.marker();
                self.standard(standard);
                self.fixeds(values);
            }
            Item::Warp { standard, value } => {
                self.marker();
                self.standard(standard);
                self.fixed(*value);
            }
            Item::MountOption { base, values } => {
                self.marker();
                self.base(base);
                self.fixeds(values);
            }
            Item::Modification {
                base,
                value,
                number,
                values,
            } => {
                self.marker();
                self.base(base);
                self.fixed(*value);
                self.u32(*number);
                self.fixeds(values.as_slice());
            }
            Item::Warhead(h) => self.warhead(h),
            Item::ChassisOption {
                base,
                value,
                modifiers,
            } => {
                self.marker();
                self.base(base);
                self.fixed(*value);
                self.modifiers(modifiers);
            }
            Item::MissileChassis(c) => self.missile_chassis(c),
            Item::MissileRack {
                standard,
                number,
                chassis,
            } => {
                self.marker();
                self.standard(standard);
                self.u32(*number);
                self.missile_chassis(chassis);
            }
            Item::FighterChassis(f) => {
                self.marker();
                self.standard(&f.standard);
                self.fixeds(&f.values);
                self.u32(f.number);
                self.warhead(&f.weapon);
                self.fixeds(&f.more_values);
                self.tag_list(&f.tags);
            }
        }
    }

    fn components(&mut self, list: &[Component]) {
        self.count(list.len());
        for c in list {
            self.component(c);
        }
    }

    fn design(&mut self, d: &ShipDesign) {
        self.marker();
        self.string(&d.name);
        self.tag(d.hull);
        self.tag(d.hull_style);
        self.tag(d.hull_style_code);
        self.tag(d.armor_thickness);
        self.tag(d.armor_class);
        self.u32(d.mission);
        self.u8(d.header_flag);
        self.components(&d.items);
        self.components(&d.frame);
        self.u8(d.tail_bytes[0]);
        self.u8(d.tail_bytes[1]);
        self.u16(d.tail_u16);
        self.u32(d.tail_u32);
        self.fixeds(&d.totals);
        for &f in &d.tail_flags {
            self.u8(f);
        }
    }
}

/// Every design in `Ships.mob`, keyed by archive path
/// (`Ships/General/Scout Ship.shp`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShipDesigns {
    designs: BTreeMap<String, ShipDesign>,
}

impl ShipDesigns {
    pub fn from_archive<R: Read + Seek>(archive: &mut MobArchive<R>) -> Result<Self> {
        let entries: Vec<_> = archive
            .files()
            .filter(|e| e.name.to_ascii_lowercase().ends_with(".shp"))
            .cloned()
            .collect();
        let mut all = Self::default();
        for entry in entries {
            let bytes = archive.read_entry(&entry)?;
            let design = ShipDesign::parse(&entry.name, &bytes)?;
            all.designs.insert(entry.name.clone(), design);
        }
        Ok(all)
    }

    pub fn from_mob_file(path: impl AsRef<Path>) -> Result<Self> {
        Self::from_archive(&mut MobArchive::open(path)?)
    }

    pub fn len(&self) -> usize {
        self.designs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.designs.is_empty()
    }

    /// A design by archive path.
    pub fn get(&self, path: &str) -> Option<&ShipDesign> {
        self.designs.get(path)
    }

    /// The first design (in path order) whose file is `name`, in any
    /// folder: `StartShips.txt` names designs by file (`Scout Ship.shp`).
    pub fn by_file_name(&self, name: &str) -> Option<(&str, &ShipDesign)> {
        self.iter().find(|(k, _)| {
            k.rsplit(['/', '\\'])
                .next()
                .is_some_and(|f| f.eq_ignore_ascii_case(name))
        })
    }

    /// `(archive path, design)` in path order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &ShipDesign)> {
        self.designs.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// Designs in one folder, such as `General` or `New Orions`.
    pub fn in_folder<'a>(&'a self, folder: &'a str) -> impl Iterator<Item = &'a ShipDesign> + 'a {
        self.designs.iter().filter_map(move |(k, v)| {
            let mut parts = k.rsplit(['/', '\\']);
            parts.next();
            (parts.next() == Some(folder)).then_some(v)
        })
    }
}

/// Upper bound on any list length, far above anything the game writes, so a
/// damaged file fails fast instead of allocating wildly.
const MAX_LIST: usize = 4096;

struct Reader<'a> {
    file: &'a str,
    b: &'a [u8],
    p: usize,
}

impl Reader<'_> {
    fn err(&self, message: impl Into<String>) -> DataError {
        DataError::Binary {
            file: self.file.to_owned(),
            offset: self.p,
            message: message.into(),
        }
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let end = self.p.checked_add(N).filter(|&e| e <= self.b.len());
        let Some(end) = end else {
            return Err(self.err("unexpected end of file"));
        };
        let mut out = [0u8; N];
        out.copy_from_slice(&self.b[self.p..end]);
        self.p = end;
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.take::<1>()?[0])
    }

    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.take()?))
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_be_bytes(self.take()?))
    }

    fn fixed(&mut self) -> Result<Fixed> {
        Ok(Fixed(i64::from_be_bytes(self.take()?)))
    }

    fn fixeds<const N: usize>(&mut self) -> Result<[Fixed; N]> {
        let mut out = [Fixed(0); N];
        for v in &mut out {
            *v = self.fixed()?;
        }
        Ok(out)
    }

    fn tag(&mut self) -> Result<Tag> {
        let mut b: [u8; 8] = self.take()?;
        b.reverse();
        Ok(Tag(b))
    }

    fn marker(&mut self) -> Result<()> {
        let v = self.u8()?;
        if v != MARKER {
            self.p -= 1;
            return Err(self.err(format!("expected marker 0xC1, found 0x{v:02X}")));
        }
        Ok(())
    }

    fn count(&mut self, n: usize) -> Result<usize> {
        if n > MAX_LIST {
            return Err(self.err(format!("list of {n} entries is too long")));
        }
        Ok(n)
    }

    fn string(&mut self) -> Result<String> {
        let n = self.u32()? as usize;
        let n = self.count(n)?;
        let mut units = Vec::with_capacity(n);
        for _ in 0..n {
            units.push(self.u16()?);
        }
        String::from_utf16(&units).map_err(|_| self.err("name is not valid UTF-16"))
    }

    fn tag_list(&mut self) -> Result<Vec<Tag>> {
        let n = self.u32()? as usize;
        let n = self.count(n)?;
        (0..n).map(|_| self.tag()).collect()
    }

    fn modifiers(&mut self) -> Result<Vec<TagModifier>> {
        let n = self.u8()?;
        (0..n)
            .map(|_| {
                Ok(TagModifier {
                    target: self.tag()?,
                    value: self.fixed()?,
                    op: self.u8()?,
                })
            })
            .collect()
    }

    fn base(&mut self) -> Result<ItemBase> {
        self.marker()?;
        Ok(ItemBase {
            category: self.tag()?,
            code: self.tag()?,
            value: self.fixed()?,
            application: self.tag()?,
            tech: self.tag()?,
            number: self.u32()?,
        })
    }

    fn standard(&mut self) -> Result<Standard> {
        self.marker()?;
        Ok(Standard {
            base: self.base()?,
            amount: self.fixed()?,
            count: self.u32()?,
            modifiers: self.modifiers()?,
        })
    }

    fn warhead(&mut self) -> Result<Warhead> {
        self.marker()?;
        Ok(Warhead {
            base: self.base()?,
            kind: self.u32()?,
            values: self.fixeds()?,
            tags: self.tag_list()?,
        })
    }

    fn missile_chassis(&mut self) -> Result<MissileChassis> {
        self.marker()?;
        Ok(MissileChassis {
            base: self.base()?,
            values: self.fixeds()?,
            number: self.u32()?,
            warhead: self.warhead()?,
            more_values: self.fixeds()?,
            tags: self.tag_list()?,
        })
    }

    /// One item: its class tag, then the class's own fields. Each reader
    /// first skips its class level's marker, as the game's `read` methods do.
    fn component(&mut self) -> Result<Component> {
        let class = self.tag()?;
        let item = match class.as_str() {
            "ShWepSys" => {
                self.marker()?;
                Item::Weapon(Box::new(Weapon {
                    standard: self.standard()?,
                    kind: self.u32()?,
                    values: self.fixeds()?,
                    mode: self.u8()?,
                    value2: self.fixed()?,
                    mount: self.tag()?,
                    tag2: self.tag()?,
                    modifications: self.tag_list()?,
                }))
            }
            "tShipEmt" | "ShpMItem" => {
                self.marker()?;
                Item::Empty(self.standard()?)
            }
            "ShipItem" => Item::Standard(self.standard()?),
            "ShipHull" => {
                self.marker()?;
                Item::HullSize {
                    base: self.base()?,
                    value: self.fixed()?,
                    number: self.u32()?,
                }
            }
            "ShHulOpt" => {
                self.marker()?;
                Item::HullStyle {
                    base: self.base()?,
                    value: self.fixed()?,
                    flag: self.u8()?,
                }
            }
            "ArmorThk" => {
                self.marker()?;
                Item::ArmorThickness {
                    base: self.base()?,
                    values: self.fixeds()?,
                }
            }
            "ArmorCls" => {
                self.marker()?;
                Item::ArmorClass {
                    base: self.base()?,
                    values: self.fixeds()?,
                }
            }
            "ShEngine" => {
                self.marker()?;
                Item::Engine {
                    standard: self.standard()?,
                    values: self.fixeds()?,
                }
            }
            "ShldTech" => {
                self.marker()?;
                let standard = self.standard()?;
                let values = self.fixeds()?;
                // The game reads these 8 bytes raw; they hold a tag.
                let tag = self.tag()?;
                Item::Shield {
                    standard,
                    values,
                    tag,
                    value: self.fixed()?,
                }
            }
            "ShdGenSz" => {
                self.marker()?;
                Item::ShieldSize {
                    standard: self.standard()?,
                    values: self.fixeds()?,
                }
            }
            "ShipWarp" => {
                self.marker()?;
                Item::Warp {
                    standard: self.standard()?,
                    value: self.fixed()?,
                }
            }
            "WpnMntOp" => {
                self.marker()?;
                Item::MountOption {
                    base: self.base()?,
                    values: self.fixeds()?,
                }
            }
            "ShWepMod" | "WarhdMod" | "FtrWpMod" => {
                self.marker()?;
                Item::Modification {
                    base: self.base()?,
                    value: self.fixed()?,
                    number: self.u32()?,
                    values: Box::new(self.fixeds()?),
                }
            }
            "Warheads" | "FtrWeapn" => Item::Warhead(Box::new(self.warhead()?)),
            "MslChOpt" | "FtrChOpt" => {
                self.marker()?;
                Item::ChassisOption {
                    base: self.base()?,
                    value: self.fixed()?,
                    modifiers: self.modifiers()?,
                }
            }
            "MslChass" => Item::MissileChassis(Box::new(self.missile_chassis()?)),
            "TAMISRAK" => {
                self.marker()?;
                Item::MissileRack {
                    standard: self.standard()?,
                    number: self.u32()?,
                    chassis: Box::new(self.missile_chassis()?),
                }
            }
            "FtrChass" => {
                self.marker()?;
                Item::FighterChassis(Box::new(FighterChassis {
                    standard: self.standard()?,
                    values: self.fixeds()?,
                    number: self.u32()?,
                    weapon: self.warhead()?,
                    more_values: self.fixeds()?,
                    tags: self.tag_list()?,
                }))
            }
            other => {
                self.p -= 8;
                return Err(self.err(format!("unknown item class {other:?}")));
            }
        };
        Ok(Component { class, item })
    }

    fn components(&mut self) -> Result<Vec<Component>> {
        let n = self.u8()?;
        (0..n).map(|_| self.component()).collect()
    }

    fn design(&mut self) -> Result<ShipDesign> {
        self.marker()?;
        Ok(ShipDesign {
            name: self.string()?,
            hull: self.tag()?,
            hull_style: self.tag()?,
            hull_style_code: self.tag()?,
            armor_thickness: self.tag()?,
            armor_class: self.tag()?,
            mission: self.u32()?,
            header_flag: self.u8()?,
            items: self.components()?,
            frame: self.components()?,
            tail_bytes: [self.u8()?, self.u8()?],
            tail_u16: self.u16()?,
            tail_u32: self.u32()?,
            totals: self.fixeds()?,
            tail_flags: [self.u8()?, self.u8()?, self.u8()?],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds files the way the game's serializer writes them.
    #[derive(Default)]
    struct W(Vec<u8>);

    impl W {
        fn m(&mut self) -> &mut Self {
            self.0.push(MARKER);
            self
        }
        fn u8(&mut self, v: u8) -> &mut Self {
            self.0.push(v);
            self
        }
        fn u16(&mut self, v: u16) -> &mut Self {
            self.0.extend(v.to_be_bytes());
            self
        }
        fn u32(&mut self, v: u32) -> &mut Self {
            self.0.extend(v.to_be_bytes());
            self
        }
        fn fx(&mut self, v: i64) -> &mut Self {
            self.0.extend(Fixed::from_int(v).0.to_be_bytes());
            self
        }
        fn fxn(&mut self, n: usize) -> &mut Self {
            for i in 0..n {
                self.fx(i as i64);
            }
            self
        }
        fn tag(&mut self, t: &str) -> &mut Self {
            let mut b = Tag::new(t).0;
            b.reverse();
            self.0.extend(b);
            self
        }
        fn base(&mut self, code: &str) -> &mut Self {
            self.m()
                .tag("Cat")
                .tag(code)
                .fx(7)
                .tag("TAX")
                .tag("TBX")
                .u32(3)
        }
        fn std(&mut self, code: &str) -> &mut Self {
            self.m()
                .base(code)
                .fx(2)
                .u32(1)
                .u8(1)
                .tag("UniSpace")
                .fx(1)
                .u8(b'*')
        }
        fn warhead(&mut self) -> &mut Self {
            self.m()
                .base("WarHed10")
                .u32(9)
                .fxn(14)
                .u32(1)
                .tag("TAMSLARM")
        }
    }

    fn design(items: impl Fn(&mut W), n_items: u8) -> Vec<u8> {
        let mut w = W::default();
        w.m().u32(2).u16(u16::from(b'H')).u16(u16::from(b'i'));
        for t in ["TAHULL01", "TASTYLE1", "Style1", "TAARMTHK", "TAARMCLS"] {
            w.tag(t);
        }
        w.u32(0).u8(0).u8(n_items);
        items(&mut w);
        w.u8(2);
        w.tag("ShipHull").m().base("  Hull01").fx(100).u32(5);
        w.tag("ShHulOpt").m().base("Style1").fx(1).u8(0);
        w.u8(0).u8(1).u16(18).u32(7).fxn(9).u8(0).u8(0).u8(0);
        w.0
    }

    #[test]
    fn tags_are_stored_reversed() {
        let mut w = W::default();
        w.tag("ShipHull");
        assert_eq!(&w.0, b"lluHpihS");
        let mut r = Reader {
            file: "t",
            b: &w.0,
            p: 0,
        };
        assert_eq!(r.tag().unwrap().as_str(), "ShipHull");
        assert_eq!(Tag::new("  Hull13").as_str(), "Hull13");
    }

    #[test]
    fn fixed_point_round_trips() {
        assert_eq!(Fixed::from_int(3).raw(), 3 * 65536);
        assert_eq!(Fixed(98304).to_f64(), 1.5);
        assert_eq!(Fixed::ONE, Fixed::from_int(1));
    }

    #[test]
    fn minimal_design_parses() {
        let bytes = design(
            |w| {
                w.tag("tShipEmt").m().std("Empty");
            },
            1,
        );
        let d = ShipDesign::parse("t.shp", &bytes).unwrap();
        assert_eq!(d.name, "Hi");
        assert_eq!(d.hull.as_str(), "TAHULL01");
        assert_eq!(d.items.len(), 1);
        assert_eq!(d.frame.len(), 2);
        let Item::Empty(s) = &d.items[0].item else {
            panic!("expected an empty-space item")
        };
        assert_eq!(s.base.code.as_str(), "Empty");
        assert_eq!(s.modifiers[0].op, b'*');
        assert_eq!(s.modifiers[0].target.as_str(), "UniSpace");
        let Item::HullSize { value, number, .. } = &d.frame[0].item else {
            panic!("expected a hull size")
        };
        assert_eq!((*value, *number), (Fixed::from_int(100), 5));
        assert_eq!(d.totals[8], Fixed::from_int(8));
        assert_eq!((d.tail_u16, d.tail_u32), (18, 7));
    }

    #[test]
    fn weapons_and_nested_launchers_parse() {
        let bytes = design(
            |w| {
                w.tag("ShWepSys").m().std("PartBm40");
                w.u32(20).fxn(10).u8(1).fx(2).tag("TASTDMNT").u32(0).u32(0);
                // The u32(0) above stands in for an all-NUL tag (4+4 bytes).
                w.u32(2).tag("TAPT40M1").tag("TAPT40M2");
                w.tag("TAMISRAK").m().std(" Torpedo").u32(1);
                w.m().base(" Torpedo").fxn(4).u32(0).warhead().fxn(6).u32(0);
                w.tag("FtrChass").m().std("FtrChs01").fxn(3).u32(0);
                w.warhead().fxn(6).u32(2).tag("TAFSHD01").tag("TAFTRARM");
            },
            3,
        );
        let d = ShipDesign::parse("t.shp", &bytes).unwrap();
        let Item::Weapon(wpn) = &d.items[0].item else {
            panic!("expected a weapon")
        };
        assert_eq!(wpn.kind, 20);
        assert_eq!(wpn.mount.as_str(), "TASTDMNT");
        assert!(wpn.tag2.is_empty());
        assert_eq!(wpn.modifications.len(), 2);
        let Item::MissileRack { chassis, .. } = &d.items[1].item else {
            panic!("expected a missile rack")
        };
        assert_eq!(chassis.warhead.kind, 9);
        assert_eq!(chassis.warhead.tags[0].as_str(), "TAMSLARM");
        let Item::FighterChassis(f) = &d.items[2].item else {
            panic!("expected a fighter chassis")
        };
        assert_eq!(f.tags.len(), 2);
        assert_eq!(f.weapon.values[13], Fixed::from_int(13));
    }

    #[test]
    fn designs_write_back_byte_for_byte() {
        let bytes = design(
            |w| {
                w.tag("tShipEmt").m().std("Empty");
                w.tag("ShWepSys").m().std("PartBm40");
                w.u32(20).fxn(10).u8(1).fx(2).tag("TASTDMNT").u32(0).u32(0);
                w.u32(2).tag("TAPT40M1").tag("TAPT40M2");
                w.tag("TAMISRAK").m().std(" Torpedo").u32(1);
                w.m().base(" Torpedo").fxn(4).u32(0).warhead().fxn(6).u32(0);
                w.tag("FtrChass").m().std("FtrChs01").fxn(3).u32(0);
                w.warhead().fxn(6).u32(2).tag("TAFSHD01").tag("TAFTRARM");
            },
            4,
        );
        let d = ShipDesign::parse("t.shp", &bytes).unwrap();
        assert_eq!(d.to_bytes(), bytes);
    }

    #[test]
    fn errors_name_the_offset() {
        let mut bytes = design(|_| {}, 0);
        bytes.push(0);
        let e = ShipDesign::parse("x.shp", &bytes).unwrap_err().to_string();
        assert!(e.contains("x.shp") && e.contains("1 bytes left"), "{e}");

        let bytes = design(
            |w| {
                w.tag("Mystery!");
            },
            1,
        );
        let e = ShipDesign::parse("x.shp", &bytes).unwrap_err().to_string();
        assert!(e.contains("unknown item class"), "{e}");

        let e = ShipDesign::parse("x.shp", &[0xC1, 0, 0])
            .unwrap_err()
            .to_string();
        assert!(e.contains("end of file"), "{e}");
    }
}
