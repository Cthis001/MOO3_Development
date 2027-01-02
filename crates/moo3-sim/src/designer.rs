//! The ship designer: what a design adds up to.
//!
//! A design is kept in the original's own form, [`moo3_data::ShipDesign`],
//! the `.shp` layout the game saves and sends with order 54 (`AddDesign`).
//! [`recompute`] is the designer's `0x49eaf0`: it works out the space each
//! part takes and the design's nine totals from its parts, the way every
//! change in the original's designer does. Notes in
//! `docs/reverse-engineering/ship-designer.md`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x506b80: The computer's ship designs: armour, shields, engines, and whether a design works.
// - 0x506bd0: The computer's ship designs: armour, shields, engines, and whether a design works.
// - 0x507060: The computer's ship designs: armour, shields, engines, and whether a design works.
// - 0x5087c0: The computer's ship designs: armour, shields, engines, and whether a design works.
// - 0x508d00: The computer's ship designs: armour, shields, engines, and whether a design works.
// - 0x6dc380: The computer's ship designs: armour, shields, engines, and whether a design works.

use moo3_core::Fixed;
use moo3_data::modifier::{Op, Value};
use moo3_data::rules::tech::{TechApplication, TechTree};
use moo3_data::ships::{self, Component, Item, ItemBase, ShipDesign, Standard, Tag, TagModifier};

/// The design's nine totals (design `+0x70` to `+0xb0`), by name.
pub mod total {
    /// The hull's cost factor: hull size and style costs multiplied (`+0x70`).
    pub const HULL_COST: usize = 0;
    /// The armor's cost factor: armor class and thickness costs (`+0x78`).
    pub const ARMOR_COST: usize = 1;
    /// Space in the hull: hull size and style capacities (`+0x80`).
    pub const CAPACITY: usize = 2;
    /// The sub-light engine's top speed (`+0x88`).
    pub const SPEED: usize = 3;
    /// Speed between stars, from the warp drive (`+0x90`).
    pub const WARP: usize = 4;
    /// Armor: the class's and the thickness's values multiplied (`+0x98`).
    pub const ARMOR: usize = 5;
    /// What the armor deflects, multiplied the same way (`+0xa0`).
    pub const DEFLECTS: usize = 6;
    /// Space the parts take (`+0xa8`).
    pub const USED: usize = 7;
    /// What one ship costs to build (`+0xb0`).
    pub const COST: usize = 8;
}

fn fx(v: ships::Fixed) -> Fixed {
    Fixed::from_raw(v.raw())
}

fn raw(v: Fixed) -> ships::Fixed {
    ships::Fixed(v.raw())
}

/// A part's count as the original multiplies it (`0x6f4690`, by a signed
/// 32-bit count).
fn times(v: Fixed, count: u32) -> Fixed {
    Fixed::from_raw(v.raw().saturating_mul(i64::from(count as i32)))
}

/// What a standard part (`0x49f7e0`, also special systems) adds: with a
/// `UniSpace *` modifier it takes that share of the hull, otherwise its
/// own amount.
fn standard(s: &mut Standard, t: &mut [Fixed; 9]) {
    let mut share = Fixed::ONE;
    let mut scaled = false;
    for m in &s.modifiers {
        if m.target.as_str() == "UniSpace" {
            share = fx(m.value);
            if m.op == b'*' {
                scaled = true;
            }
        }
    }
    if scaled {
        s.amount = raw(t[total::CAPACITY] * share);
    }
    used_and_cost(s, t);
}

/// Space and cost of `count` copies.
fn used_and_cost(s: &Standard, t: &mut [Fixed; 9]) {
    t[total::USED] += times(fx(s.amount), s.count);
    t[total::COST] += times(fx(s.base.value), s.count);
}

/// Work out the parts' space and the design's totals (`0x49eaf0`). The
/// first item is the hull's empty space, given what the parts leave.
pub fn recompute(d: &mut ShipDesign) {
    let one = Fixed::ONE;
    let mut t = [
        one,
        one,
        one,
        Fixed::ZERO,
        Fixed::ZERO,
        one,
        one,
        Fixed::ZERO,
        Fixed::ZERO,
    ];
    let mut needs_warp = false;
    let mut has_warp = false;
    let mut graphic = None;
    for c in &d.frame {
        match &c.item {
            // 0x49ff60, 0x4a00f0.
            Item::HullSize {
                base,
                value,
                number,
            } => {
                t[total::CAPACITY] = t[total::CAPACITY] * fx(*value);
                t[total::HULL_COST] = t[total::HULL_COST] * fx(base.value);
                graphic = Some(*number);
            }
            Item::HullStyle { base, value, flag } => {
                t[total::CAPACITY] = t[total::CAPACITY] * fx(*value);
                t[total::HULL_COST] = t[total::HULL_COST] * fx(base.value);
                needs_warp = *flag != 0;
            }
            // 0x4a0470, 0x4a0280.
            Item::ArmorClass { base, values } => {
                t[total::ARMOR] = t[total::ARMOR] * fx(values[0]);
                t[total::DEFLECTS] = t[total::DEFLECTS] * fx(values[1]);
                t[total::ARMOR_COST] = t[total::ARMOR_COST] * fx(base.value);
            }
            Item::ArmorThickness { base, values } => {
                t[total::ARMOR] = t[total::ARMOR] * fx(values[0]);
                t[total::DEFLECTS] = t[total::DEFLECTS] * fx(values[1]);
                t[total::ARMOR_COST] = t[total::ARMOR_COST] * fx(base.value);
            }
            _ => {}
        }
    }
    t[total::COST] += Fixed::from_int((t[total::HULL_COST] + t[total::ARMOR_COST]).trunc());
    for c in d.items.iter_mut().skip(1) {
        match &mut c.item {
            Item::Standard(s) | Item::Empty(s) => standard(s, &mut t),
            // 0x49fd60, 0x4a13f0, 0x4a1ec0.
            Item::Weapon(w) => used_and_cost(&w.standard, &mut t),
            Item::MissileRack { standard: s, .. } => used_and_cost(s, &mut t),
            Item::FighterChassis(f) => used_and_cost(&f.standard, &mut t),
            // 0x4a0660: a share of the hull set by the speed chosen.
            Item::Engine {
                standard: s,
                values,
            } => {
                s.amount = raw(t[total::CAPACITY] * fx(values[2]));
                used_and_cost(s, &mut t);
                t[total::SPEED] = fx(values[0]);
            }
            // 0x4a0c60.
            Item::Warp { standard: s, value } => {
                let share = s
                    .modifiers
                    .iter()
                    .rfind(|m| m.target.as_str() == "UniSpace")
                    .map_or(Fixed::ONE, |m| fx(m.value));
                s.amount = raw(t[total::CAPACITY] * share);
                used_and_cost(s, &mut t);
                has_warp = true;
                t[total::WARP] = fx(*value);
            }
            // 0x4a08c0.
            Item::Shield {
                standard: s, value, ..
            } => {
                s.amount = raw(t[total::CAPACITY] * fx(*value));
                used_and_cost(s, &mut t);
            }
            _ => {}
        }
    }
    if t[total::USED] <= t[total::CAPACITY] {
        if let Some(Item::Empty(s)) = d.items.first_mut().map(|c| &mut c.item) {
            s.amount = raw(t[total::CAPACITY] - t[total::USED]);
        }
    }
    for (out, v) in d.totals.iter_mut().zip(t) {
        *out = raw(v);
    }
    if let Some(g) = graphic {
        d.tail_u32 = g;
    }
    d.tail_flags[0] = u8::from(needs_warp);
    d.tail_flags[1] = u8::from(has_warp);
}

/// A tag as the game keeps one: the text right-aligned in 8 bytes,
/// padded with spaces on the left (`"  Hull05"`).
pub fn tag(text: &str) -> Tag {
    let b = text.as_bytes();
    let b = &b[..b.len().min(8)];
    let mut out = [b' '; 8];
    out[8 - b.len()..].copy_from_slice(b);
    Tag(out)
}

/// A `TA…` or `TB…` code as designs store it: upper case.
fn code(text: &str) -> Tag {
    tag(&text.to_ascii_uppercase())
}

/// A sheet number in 48.16, as the game reads one (truncated).
fn number(v: f64) -> ships::Fixed {
    ships::Fixed((v * 65536.0) as i64)
}

/// The operator byte a `tTagValueOperator` keeps.
fn op_byte(op: Op) -> u8 {
    match op {
        Op::Set => b'=',
        Op::Add => b'+',
        Op::Sub => b'-',
        Op::Mul => b'*',
        Op::Div => b'/',
        Op::AtMost => b'<',
        Op::AtLeast => b'>',
        Op::NotEqual => b'!',
    }
}

/// The technology's own values as `(tag, value, operator)`, in order;
/// random ranges are left out.
fn values(app: &TechApplication) -> impl Iterator<Item = (&str, ships::Fixed, u8)> {
    app.values.iter().filter_map(|m| match m.value {
        Value::Number(v) => Some((m.tag.trim(), number(v), op_byte(m.op))),
        Value::Range(..) => None,
    })
}

fn modifier(tag_text: &str, value: ships::Fixed, op: u8) -> TagModifier {
    TagModifier {
        target: tag(tag_text),
        value,
        op,
    }
}

/// The first value of `name`, or `default`.
fn value_of(app: &TechApplication, name: &str, default: ships::Fixed) -> ships::Fixed {
    values(app)
        .filter(|(t, ..)| *t == name)
        .last()
        .map_or(default, |(_, v, _)| v)
}

/// A standard part's fields (`0x49f910`): `UniSpace` is its size and
/// stays a modifier when it is a share (`*=`), `SystCost` its cost, and
/// every other value a modifier.
fn standard_part(base: ItemBase, app: &TechApplication) -> Standard {
    let mut s = Standard {
        base,
        amount: ships::Fixed(0),
        count: 1,
        modifiers: Vec::new(),
    };
    for (t, v, op) in values(app) {
        match t {
            "UniSpace" => {
                s.amount = v;
                if op == b'*' {
                    s.modifiers.push(modifier(t, v, op));
                }
            }
            "SystCost" => s.base.value = v,
            _ => s.modifiers.push(modifier(t, v, op)),
        }
    }
    s
}

/// The part the technology at `index` of the tech tree gives a design, as
/// the designer's catalog makes it (`0x4fb980`, each class's slot 1). The
/// classes of weapons, missiles and fighters are not ported yet.
pub fn part(tree: &TechTree, index: usize) -> Option<Component> {
    let app = tree.applications.get(index)?;
    let class = app.class.trim();
    let one = ships::Fixed(1 << 16);
    let zero = ships::Fixed(0);
    let base = |cost: ships::Fixed| ItemBase {
        category: tag(class),
        code: tag(&app.type_id),
        value: value_of(app, "SystCost", cost),
        application: code(&app.string_key),
        tech: code(&app.description_key),
        number: u32::try_from(index).unwrap_or(u32::MAX),
    };
    let item = match class {
        // 0x49fe30.
        "ShipHull" => Item::HullSize {
            base: base(zero),
            value: value_of(app, "ShpCpcty", one),
            number: (value_of(app, "UseGraph", zero).0 / (1 << 16)) as u32,
        },
        // 0x49ffc0: a style needs a warp drive unless `ShipWarp` is 0.
        "ShHulOpt" => Item::HullStyle {
            base: base(zero),
            value: value_of(app, "ShpCpcty", one),
            flag: u8::from(value_of(app, "ShipWarp", one) != zero),
        },
        // 0x4a0340, 0x4a0150.
        "ArmorCls" => Item::ArmorClass {
            base: base(one),
            values: [
                value_of(app, "ArmorVal", one),
                value_of(app, "Deflects", one),
            ],
        },
        "ArmorThk" => Item::ArmorThickness {
            base: base(one),
            values: [
                value_of(app, "ArmorVal", one),
                value_of(app, "Deflects", one),
                zero,
            ],
        },
        // 0x4a0530: the engine's share of the hull is chosen later.
        "ShEngine" => Item::Engine {
            standard: Standard {
                base: base(zero),
                amount: value_of(app, "UniSpace", one),
                count: 1,
                modifiers: Vec::new(),
            },
            values: [value_of(app, "MaxSpeed", zero), zero, one],
        },
        // 0x4a0b20: the `UniSpace` value is kept as a modifier too.
        "ShipWarp" => Item::Warp {
            standard: Standard {
                base: base(zero),
                amount: value_of(app, "UniSpace", one),
                count: 1,
                modifiers: values(app)
                    .filter(|(t, ..)| *t == "UniSpace")
                    .map(|(t, v, op)| modifier(t, v, op))
                    .collect(),
            },
            value: value_of(app, " MaxWarp", value_of(app, "MaxWarp", zero)),
        },
        // 0x4a0740.
        "ShldTech" => Item::Shield {
            standard: Standard {
                base: base(zero),
                amount: value_of(app, "UniSpace", one),
                count: 1,
                modifiers: Vec::new(),
            },
            values: [
                value_of(app, "StpPow", zero),
                value_of(app, "ShdStr", zero),
                value_of(app, "Recharge", zero),
            ],
            tag: Tag::default(),
            value: one,
        },
        // 0x4a0990.
        "ShdGenSz" => Item::ShieldSize {
            standard: Standard {
                base: base(zero),
                amount: value_of(app, "UniSpace", one),
                count: 1,
                modifiers: Vec::new(),
            },
            values: [
                value_of(app, "ShdStr", zero),
                value_of(app, "Recharge", zero),
            ],
        },
        "ShReqSys" | "ShipItem" => Item::Standard(standard_part(base(zero), app)),
        "ShpMItem" => Item::Empty(standard_part(base(zero), app)),
        // 0x4a0d90: every factor 1 unless the technology sets it.
        "WpnMntOp" => Item::MountOption {
            base: base(one),
            values: MOUNT_TAGS.map(|t| value_of(app, t, one)),
        },
        // 0x4a1ba0: factors 1 but the cost (0), and no armor or shield
        // until the missile is put together.
        "MslChass" => Item::MissileChassis(Box::new(ships::MissileChassis {
            base: base(zero),
            values: ["UniSpace", "NearDamg", "FarDamag", "FireDlay"].map(|t| value_of(app, t, one)),
            number: values(app)
                .filter(|(t, ..)| *t == "UseGraph")
                .last()
                .map_or(0, |(_, v, _)| fx(v).trunc() as u32),
            warhead: blank_warhead(),
            more_values: [zero, zero, zero, zero, zero, number(1000.0)],
            tags: Vec::new(),
        })),
        // 0x4a25f0: as a missile chassis, its size and cost kept as a
        // standard item's.
        "FtrChass" => Item::FighterChassis(Box::new(ships::FighterChassis {
            standard: Standard {
                base: base(zero),
                amount: value_of(app, "UniSpace", one),
                count: 0,
                modifiers: Vec::new(),
            },
            values: ["NearDamg", "FarDamag", "FireDlay"].map(|t| value_of(app, t, one)),
            number: values(app)
                .filter(|(t, ..)| *t == "UseGraph")
                .last()
                .map_or(0, |(_, v, _)| fx(v).trunc() as u32),
            weapon: blank_warhead(),
            more_values: [zero, zero, zero, zero, zero, number(1000.0)],
            tags: Vec::new(),
        })),
        // 0x4a1db0: `UniSpace` is its size (and stays a modifier when it is
        // a share), `SystCost` its cost, anything else a modifier.
        // 0x4a27e0 for fighters, the same.
        "MslChOpt" | "FtrChOpt" => {
            let mut size = one;
            let mut cost = zero;
            let mut modifiers = Vec::new();
            for (t, v, op) in values(app) {
                match t {
                    "UniSpace" => {
                        size = v;
                        if op == b'*' {
                            modifiers.push(modifier(t, v, op));
                        }
                    }
                    "SystCost" => cost = v,
                    _ => modifiers.push(modifier(t, v, op)),
                }
            }
            let mut b = base(zero);
            b.value = cost;
            Item::ChassisOption {
                base: b,
                value: size,
                modifiers,
            }
        }
        // 0x4a17f0: as a weapon modification, for a warhead (`InfoMisl`).
        // 0x4a2280 for fighters: as for warheads, with `InfoFWpn`.
        "WarhdMod" | "FtrWpMod" => Item::Modification {
            base: base(one),
            value: value_of(app, "UniSpace", one),
            number: values(app)
                .filter(|(t, ..)| {
                    *t == if class == "WarhdMod" {
                        "InfoMisl"
                    } else {
                        "InfoFWpn"
                    }
                })
                .last()
                .map_or(u32::MAX, |(_, v, _)| fx(v).trunc() as u32),
            values: Box::new(MOD_TAGS.map(|t| {
                if t.is_empty() {
                    zero
                } else {
                    value_of(app, t, one)
                }
            })),
        },
        // 0x4a1060; the `InfoWeap` value is the weapon it fits (-1 for
        // none), and the eleventh factor is never set.
        "ShWepMod" => Item::Modification {
            base: base(one),
            value: value_of(app, "UniSpace", one),
            number: values(app)
                .filter(|(t, ..)| *t == "InfoWeap")
                .last()
                .map_or(u32::MAX, |(_, v, _)| fx(v).trunc() as u32),
            values: Box::new(MOD_TAGS.map(|t| {
                if t.is_empty() {
                    zero
                } else {
                    value_of(app, t, one)
                }
            })),
        },
        _ => return None,
    };
    let class_tag = match class {
        "ShReqSys" => "ShipItem",
        c => c,
    };
    Some(Component {
        class: tag(class_tag),
        item,
    })
}

/// A mount option's factors in order (`+0x38` to `+0x80`).
const MOUNT_TAGS: [&str; 10] = [
    "UniSpace", "MaxAccry", "AccDisSt", "AccDisEn", "NearDamg", "FarDamag", "DmgDisSt", "DmgDisEn",
    "DmgDelta", "FireDlay",
];

/// A weapon modification's factors in order (`+0x48` to `+0xa8`); the
/// eleventh (`+0x98`) is never set.
const MOD_TAGS: [&str; 13] = [
    "MaxAccry", "AccDisSt", "AccDisEn", "NearDamg", "FarDamag", "DmgDisSt", "DmgDisEn", "DmgDelta",
    "ArmrPier", "ShldPen", "", "MultFire", "FireDlay",
];

/// The part a weapon technology gives (`0x49fa20`): its `InfoWeap` row of
/// `WeaponsTable` gives its stats, cost and space; its other values stay
/// as modifiers (such as `PntDstWp`). `None` when the technology is not a weapon or its row is
/// missing.
pub fn weapon_part(
    tree: &TechTree,
    weapons: &[moo3_data::rules::combat::ShipWeapon],
    index: usize,
) -> Option<Component> {
    let app = tree.applications.get(index)?;
    if app.class.trim() != "ShWepSys" {
        return None;
    }
    let mut kind = None;
    let mut modifiers = Vec::new();
    for (t, v, op) in values(app) {
        if t == "InfoWeap" {
            kind = Some(fx(v).trunc());
        } else {
            modifiers.push(modifier(t, v, op));
        }
    }
    let kind = kind?;
    let w = &weapons.get(usize::try_from(kind).ok()?)?.stats;
    Some(Component {
        class: tag("ShWepSys"),
        item: Item::Weapon(Box::new(ships::Weapon {
            standard: Standard {
                base: ItemBase {
                    category: tag("ShWepSys"),
                    code: tag(&app.type_id),
                    value: number(w.cost),
                    application: code(&app.string_key),
                    tech: code(&app.description_key),
                    number: u32::try_from(index).unwrap_or(u32::MAX),
                },
                amount: number(w.space),
                count: 1,
                modifiers,
            },
            kind: kind as u32,
            values: [
                number(w.max_accuracy),
                number(w.accuracy_falloff_start),
                number(w.accuracy_falloff_end),
                number(w.near_damage),
                number(w.far_damage),
                number(w.damage_falloff_start),
                number(w.damage_falloff_end),
                number(w.damage_delta),
                number(w.armor_piercing),
                number(w.shield_penetration),
            ],
            mode: w.multifire as u8,
            value2: number(w.fire_delay),
            mount: Tag::default(),
            tag2: Tag::default(),
            modifications: Vec::new(),
        })),
    })
}

/// A warhead with nothing in it yet.
fn blank_warhead() -> ships::Warhead {
    ships::Warhead {
        base: ItemBase {
            category: Tag::default(),
            code: Tag::default(),
            value: ships::Fixed(0),
            application: Tag::default(),
            tech: Tag::default(),
            number: 0,
        },
        kind: 0,
        values: [ships::Fixed(0); 14],
        tags: Vec::new(),
    }
}

/// The part a warhead technology gives (`0x4a1480`): its `InfoMisl` row
/// of the missile table gives its stats, cost and space.
pub fn warhead_part(
    tree: &TechTree,
    warheads: &[moo3_data::rules::combat::Warhead],
    index: usize,
) -> Option<Component> {
    let row = |k: usize| warheads.get(k).map(|w| &w.stats);
    stats_part(tree, index, "Warheads", "InfoMisl", row)
}

/// The part a fighter weapon technology gives (`0x4a1f30`): its
/// `InfoFWpn` row of the fighter weapon table, laid out as a warhead.
pub fn fighter_weapon_part(
    tree: &TechTree,
    weapons: &[moo3_data::rules::combat::FighterWeapon],
    index: usize,
) -> Option<Component> {
    let row = |k: usize| weapons.get(k).map(|w| &w.stats);
    stats_part(tree, index, "FtrWeapn", "InfoFWpn", row)
}

fn stats_part<'a>(
    tree: &TechTree,
    index: usize,
    class: &str,
    info: &str,
    row: impl Fn(usize) -> Option<&'a moo3_data::rules::combat::WeaponStats>,
) -> Option<Component> {
    let app = tree.applications.get(index)?;
    if app.class.trim() != class {
        return None;
    }
    let kind = values(app)
        .filter(|(t, ..)| *t == info)
        .last()
        .map(|(_, v, _)| fx(v).trunc())?;
    let w = row(usize::try_from(kind).ok()?)?;
    Some(Component {
        class: tag(class),
        item: Item::Warhead(Box::new(ships::Warhead {
            base: ItemBase {
                category: tag(class),
                code: tag(&app.type_id),
                value: number(w.cost),
                application: code(&app.string_key),
                tech: code(&app.description_key),
                number: u32::try_from(index).unwrap_or(u32::MAX),
            },
            kind: kind as u32,
            // +0x40 to +0xa8.
            values: [
                number(w.space),
                number(w.max_accuracy),
                number(w.accuracy_falloff_start),
                number(w.accuracy_falloff_end),
                number(w.near_damage),
                number(w.far_damage),
                number(w.damage_falloff_start),
                number(w.damage_falloff_end),
                number(w.damage_delta),
                number(w.armor_piercing),
                number(w.shield_penetration),
                ships::Fixed(0),
                number(w.multifire),
                number(w.fire_delay),
            ],
            tags: Vec::new(),
        })),
    })
}

/// A missile: a warhead in a chassis with warhead modifications and
/// chassis options (`0x507d40`). The chassis scales the warhead's damage
/// and fire delay, then each modification all of its stats, then the
/// chassis its size; the chassis costs its own cost times the warhead's,
/// plus each option's. The options set its armor and shield values, which
/// the newest armor class and shield the empire knows (`armor`, `shield`)
/// then multiply.
pub fn missile(
    warhead: &Component,
    chassis: &Component,
    mods: &[&Component],
    options: &[&Component],
    armor: Option<&Component>,
    shield: Option<&Component>,
) -> Option<ships::MissileChassis> {
    let (Item::Warhead(h), Item::MissileChassis(c)) = (&warhead.item, &chassis.item) else {
        return None;
    };
    let mul = |a: &mut ships::Fixed, b: ships::Fixed| *a = raw(fx(*a) * fx(b));
    let mut c = c.clone();
    let mut h = h.clone();
    c.more_values = [ships::Fixed(0); 6];
    c.tags.clear();
    mul(&mut h.values[4], c.values[1]);
    mul(&mut h.values[5], c.values[2]);
    mul(&mut h.values[13], c.values[3]);
    for p in mods {
        let Item::Modification {
            base,
            value,
            values,
            ..
        } = &p.item
        else {
            return None;
        };
        mul(&mut h.base.value, base.value);
        mul(&mut h.values[0], *value);
        for (dst, src) in h.values[1..14].iter_mut().zip(&values[..13]) {
            mul(dst, *src);
        }
        h.tags.push(base.application);
    }
    mul(&mut h.values[0], c.values[0]);
    c.values[0] = h.values[0];
    mul(&mut c.base.value, h.base.value);
    options_onto(&mut c.base.value, &mut c.more_values, &mut c.tags, options)?;
    armor_onto(&mut c.more_values, armor, shield);
    c.warhead = *h;
    Some(*c)
}

/// A fighter: a weapon in a chassis with weapon modifications and chassis
/// options (`0x50acf0`), as a part of `count` of them. Each modification
/// multiplies the weapon's cost and stats; the chassis then takes the
/// weapon's space times its own share, costs its own cost times the
/// weapon's, and multiplies the weapon's damage and fire delay. Options add
/// their cost and set its armor and shields, as for missiles.
pub fn fighter(
    weapon: &Component,
    chassis: &Component,
    mods: &[&Component],
    options: &[&Component],
    armor: Option<&Component>,
    shield: Option<&Component>,
    count: u32,
) -> Option<Component> {
    let (Item::Warhead(w), Item::FighterChassis(c)) = (&weapon.item, &chassis.item) else {
        return None;
    };
    let mul = |a: &mut ships::Fixed, b: ships::Fixed| *a = raw(fx(*a) * fx(b));
    let mut c = c.clone();
    let mut w = w.clone();
    c.more_values = [ships::Fixed(0); 6];
    c.tags.clear();
    for p in mods {
        let Item::Modification {
            base,
            value,
            values,
            ..
        } = &p.item
        else {
            return None;
        };
        mul(&mut w.base.value, base.value);
        mul(&mut w.values[0], *value);
        for (dst, src) in w.values[1..14].iter_mut().zip(&values[..13]) {
            mul(dst, *src);
        }
        w.tags.push(base.application);
    }
    mul(&mut c.standard.amount, w.values[0]);
    mul(&mut c.standard.base.value, w.base.value);
    mul(&mut w.values[4], c.values[0]);
    mul(&mut w.values[5], c.values[1]);
    mul(&mut w.values[13], c.values[2]);
    options_onto(
        &mut c.standard.base.value,
        &mut c.more_values,
        &mut c.tags,
        options,
    )?;
    armor_onto(&mut c.more_values, armor, shield);
    c.standard.count = count;
    c.weapon = *w;
    Some(Component {
        class: tag("FtrChass"),
        item: Item::FighterChassis(c),
    })
}

/// Chassis options onto a missile or fighter (`0x507d40`, `0x50acf0`):
/// each adds its cost, and its armor and shield values replace the
/// chassis's.
fn options_onto(
    cost: &mut ships::Fixed,
    more: &mut [ships::Fixed; 6],
    tags: &mut Vec<Tag>,
    options: &[&Component],
) -> Option<()> {
    for p in options {
        let Item::ChassisOption {
            base, modifiers, ..
        } = &p.item
        else {
            return None;
        };
        *cost = raw(fx(*cost) + fx(base.value));
        for m in modifiers {
            let slot = match m.target.as_str().trim() {
                "ArmorVal" => 0,
                "Deflects" => 1,
                "StpPow" => 2,
                "ShdStr" => 3,
                "Recharge" => 4,
                _ => continue,
            };
            more[slot] = m.value;
        }
        tags.push(base.application);
    }
    Some(())
}

/// The newest armor class's armor and deflection, and the newest shield's
/// three values, multiply a missile's or fighter's own.
fn armor_onto(more: &mut [ships::Fixed; 6], armor: Option<&Component>, shield: Option<&Component>) {
    let mul = |a: &mut ships::Fixed, b: ships::Fixed| *a = raw(fx(*a) * fx(b));
    if let Some(Item::ArmorClass { values, .. }) = armor.map(|a| &a.item) {
        mul(&mut more[0], values[0]);
        mul(&mut more[1], values[1]);
    }
    if let Some(Item::Shield { values, .. }) = shield.map(|s| &s.item) {
        mul(&mut more[2], values[0]);
        mul(&mut more[3], values[1]);
        mul(&mut more[4], values[2]);
    }
}

/// A missile rack part (`0x507670`): `racks` racks of `per_rack`
/// missiles. A rack takes the missile's space for each missile and one
/// more, and costs the missile's cost for each missile.
pub fn rack(m: &ships::MissileChassis, per_rack: u32, racks: u32) -> Component {
    Component {
        class: tag("TAMISRAK"),
        item: Item::MissileRack {
            standard: Standard {
                base: ItemBase {
                    category: tag("TAMISRAK"),
                    code: m.base.code,
                    value: ships::Fixed(m.base.value.0.wrapping_mul(i64::from(per_rack))),
                    application: m.warhead.base.application,
                    tech: m.warhead.base.tech,
                    number: 0,
                },
                amount: ships::Fixed(m.values[0].0.wrapping_mul(i64::from(per_rack) + 1)),
                count: racks,
                modifiers: Vec::new(),
            },
            number: per_rack,
            chassis: Box::new(m.clone()),
        },
    }
}

/// A weapon on a mount with modifications, `count` of them (`0x509f10`):
/// the mount's and each modification's factors multiply the weapon's
/// space, stats, fire delay and cost; the weapon keeps the mount's and the
/// modifications' codes.
pub fn arm(
    weapon: &Component,
    mount: &Component,
    mods: &[&Component],
    count: u32,
) -> Option<Component> {
    let Item::Weapon(w) = &weapon.item else {
        return None;
    };
    let Item::MountOption {
        base: mb,
        values: m,
    } = &mount.item
    else {
        return None;
    };
    let mut w = w.clone();
    let mul = |a: &mut ships::Fixed, b: ships::Fixed| *a = raw(fx(*a) * fx(b));
    w.standard.count = count;
    mul(&mut w.standard.amount, m[0]);
    for i in 0..8 {
        mul(&mut w.values[i], m[i + 1]);
    }
    mul(&mut w.value2, m[9]);
    mul(&mut w.standard.base.value, mb.value);
    w.mount = mb.application;
    for p in mods {
        let Item::Modification {
            base,
            value,
            values,
            ..
        } = &p.item
        else {
            return None;
        };
        mul(&mut w.standard.amount, *value);
        for (dst, src) in w.values[..10].iter_mut().zip(&values[..10]) {
            mul(dst, *src);
        }
        w.mode = (Fixed::from_int(i64::from(w.mode)) * fx(values[11])).trunc() as u8;
        mul(&mut w.value2, values[12]);
        mul(&mut w.standard.base.value, base.value);
        w.modifications.push(base.application);
    }
    Some(Component {
        class: weapon.class,
        item: Item::Weapon(w),
    })
}

/// The engine part a design carries for a chosen top speed (`0x506ea0`):
/// it takes the engine's share of the hull scaled by the speed over the
/// engine's best, and `None` above the engine's best.
pub fn engine_at(engine: &Component, speed: Fixed) -> Option<Component> {
    let Item::Engine { standard, values } = &engine.item else {
        return None;
    };
    let best = fx(values[0]);
    if speed > best {
        return None;
    }
    let share = speed.checked_div(best)?;
    let mut s = standard.clone();
    s.count = 1;
    Some(Component {
        class: engine.class,
        item: Item::Engine {
            values: [
                raw(speed),
                raw(fx(values[1]) * share),
                raw(fx(standard.amount) * share),
            ],
            standard: s,
        },
    })
}

/// The shield part a design carries: a shield technology at a generator
/// size (`0x506c20`). Costs, space and strength multiply; it keeps the
/// size's code, and takes its share of a hull of `capacity`.
pub fn shield_of(tech: &Component, size: &Component, capacity: Fixed) -> Option<Component> {
    let (
        Item::Shield {
            standard: t,
            values: tv,
            ..
        },
        Item::ShieldSize {
            standard: z,
            values: zv,
        },
    ) = (&tech.item, &size.item)
    else {
        return None;
    };
    let share = fx(t.amount) * fx(z.amount);
    let mut s = t.clone();
    s.base.value = raw(fx(t.base.value) * fx(z.base.value));
    s.amount = raw(share * capacity);
    s.count = 1;
    Some(Component {
        class: tech.class,
        item: Item::Shield {
            standard: s,
            values: [
                tv[0],
                raw(fx(tv[1]) * fx(zv[0])),
                raw(fx(tv[2]) * fx(zv[1])),
            ],
            tag: z.base.application,
            value: raw(share),
        },
    })
}

/// What an empire can put in a design (the designer's lists, `0x4fb980`):
/// a part for each technology it knows, by class, each list in the order
/// of the technologies in `TechTables` (the sort at the end, by `+0x30`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    /// `ShipHull` (`+0x08`).
    pub hulls: Vec<Component>,
    /// `ShHulOpt` (`+0x14`).
    pub styles: Vec<Component>,
    /// `ArmorThk` (`+0x20`).
    pub thicknesses: Vec<Component>,
    /// `ArmorCls` (`+0x2c`).
    pub armors: Vec<Component>,
    /// `ShldTech` (`+0x38`).
    pub shields: Vec<Component>,
    /// `ShdGenSz` (`+0x44`).
    pub shield_sizes: Vec<Component>,
    /// `ShEngine` (`+0x50`).
    pub engines: Vec<Component>,
    /// `ShipWarp` (`+0x5c`).
    pub warps: Vec<Component>,
    /// `ShpMItem` and `ShipItem` (`+0x68`).
    pub specials: Vec<Component>,
    /// `ShReqSys`: every design carries all of them (`+0x74`).
    pub required: Vec<Component>,
    /// `ShWepSys` (`+0x80`).
    pub weapons: Vec<Component>,
    /// `WpnMntOp` (`+0x8c`); the first is the point defense mount.
    pub mounts: Vec<Component>,
    /// `ShWepMod` (`+0x98`).
    pub weapon_mods: Vec<Component>,
    /// `WarhdMod` (`+0xa4`).
    pub warhead_mods: Vec<Component>,
    /// `Warheads` (`+0xb0`).
    pub warheads: Vec<Component>,
    /// `MslChOpt` (`+0xbc`).
    pub chassis_options: Vec<Component>,
    /// `MslChass` (`+0xc8`).
    pub chassis: Vec<Component>,
    /// `FtrWpMod` (`+0xd4`).
    pub fighter_mods: Vec<Component>,
    /// `FtrWeapn` (`+0xe0`).
    pub fighter_weapons: Vec<Component>,
    /// `FtrChOpt` (`+0xec`).
    pub fighter_options: Vec<Component>,
    /// `FtrChass` (`+0xf8`).
    pub fighter_chassis: Vec<Component>,
    /// Each class's `Pick_Limit` (`ApplicationsClasses`).
    pub limits: Vec<(Tag, i64)>,
}

impl Catalog {
    /// The parts of the technologies `known` accepts (by `Type_ID`), from
    /// `tree`; weapons and warheads read their rows of `combat`'s tables.
    pub fn new(
        tree: &TechTree,
        combat: &moo3_data::rules::combat::CombatRules,
        known: impl Fn(&str) -> bool,
    ) -> Self {
        let mut c = Self {
            limits: tree
                .classes
                .iter()
                .map(|k| (tag(&k.type_id), k.pick_limit))
                .collect(),
            ..Self::default()
        };
        for (i, app) in tree.applications.iter().enumerate() {
            if !known(&app.type_id) {
                continue;
            }
            let Some(p) = part(tree, i)
                .or_else(|| weapon_part(tree, &combat.weapons, i))
                .or_else(|| warhead_part(tree, &combat.warheads, i))
                .or_else(|| fighter_weapon_part(tree, &combat.fighter_weapons, i))
            else {
                continue;
            };
            let list = match app.class.trim() {
                "ShWepSys" => &mut c.weapons,
                "WpnMntOp" => &mut c.mounts,
                "ShWepMod" => &mut c.weapon_mods,
                "WarhdMod" => &mut c.warhead_mods,
                "Warheads" => &mut c.warheads,
                "MslChOpt" => &mut c.chassis_options,
                "MslChass" => &mut c.chassis,
                "FtrWpMod" => &mut c.fighter_mods,
                "FtrWeapn" => &mut c.fighter_weapons,
                "FtrChOpt" => &mut c.fighter_options,
                "FtrChass" => &mut c.fighter_chassis,
                "ShipHull" => &mut c.hulls,
                "ShHulOpt" => &mut c.styles,
                "ArmorThk" => &mut c.thicknesses,
                "ArmorCls" => &mut c.armors,
                "ShldTech" => &mut c.shields,
                "ShdGenSz" => &mut c.shield_sizes,
                "ShEngine" => &mut c.engines,
                "ShipWarp" => &mut c.warps,
                "ShpMItem" | "ShipItem" => &mut c.specials,
                "ShReqSys" => &mut c.required,
                _ => continue,
            };
            list.push(p);
        }
        c
    }

    /// The parts of the technologies an empire has finished researching.
    pub fn of_empire(
        tree: &TechTree,
        combat: &moo3_data::rules::combat::CombatRules,
        rules: &crate::research::ResearchRules,
        research: &crate::research::Research,
    ) -> Self {
        let known: std::collections::BTreeSet<&str> = rules
            .applications
            .iter()
            .zip(&research.apps)
            .filter(|(_, a)| {
                a.project
                    .is_some_and(|p| p.state == crate::projects::state::COMPLETE)
            })
            .map(|(r, _)| r.id.as_str())
            .collect();
        Self::new(tree, combat, |id| known.contains(id))
    }
}

/// What the ship designer builds designs from: the technologies and the
/// combat tables their parts read.
#[derive(Debug, Clone)]
pub struct DesignRules {
    pub tech: TechTree,
    pub combat: moo3_data::rules::combat::CombatRules,
}

// The rules never hold a NaN, so they compare as a whole.
impl PartialEq for DesignRules {
    fn eq(&self, other: &Self) -> bool {
        self.tech == other.tech && self.combat == other.combat
    }
}
impl Eq for DesignRules {}

/// The kinds of ship part whose learning makes the AI redesign
/// (`0x637da0`), by the missions each kind marks: beam weapon parts,
/// engines and systems, armor and shields, missile parts, fighter parts.
const REFIT_GROUPS: [(&[&str], &[u8]); 5] = [
    (&["ShWepMod", "WpnMntOp", "ShWepSys"], &[0, 1, 2]),
    (
        &["ShEngine", "ShpMItem", "ShipItem", "ShipWarp"],
        &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
    ),
    (&["ShldTech", "ArmorThk", "ArmorCls"], &[0, 1, 2, 3, 4, 5]),
    (&["WarhdMod", "Warheads", "MslChass", "MslChOpt"], &[5, 3]),
    (&["FtrWpMod", "FtrWeapn", "FtrChass", "FtrChOpt"], &[4]),
];

/// Which of the kinds of ship part (`REFIT_GROUPS`) a technology class
/// is, if any.
pub fn refit_group(class: &str) -> Option<u8> {
    REFIT_GROUPS
        .iter()
        .position(|(classes, _)| classes.contains(&class))
        .and_then(|g| u8::try_from(g).ok())
}

/// The missions to redesign for the kinds of part learned, each once, in
/// the order they are first marked (`0x637da0`).
pub fn refit_missions(groups: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for g in groups {
        let Some((_, missions)) = REFIT_GROUPS.get(usize::from(*g)) else {
            continue;
        };
        for m in missions.iter() {
            if !out.contains(m) {
                out.push(*m);
            }
        }
    }
    out
}

/// The hull rows the AI designs a mission on (`0x62b550`), first and last,
/// counted from 0, for an empire whose largest hull is `h`; `None` for the
/// missions designed on the smallest hull that holds them.
pub fn hull_rows(mission: u8, h: i64) -> Option<(i64, i64)> {
    let ceil = |a: i64, b: i64| (a + b - 1).div_euclid(b);
    let (first, last) = match mission {
        0 | 3 | 4 => (ceil(2 * h, 3) + 1, h),
        1 | 5 | 6 => (ceil(h, 2), h),
        2 => (h, h),
        7 => (ceil(h, 4), ceil(h, 2)),
        _ => return None,
    };
    Some((first - 1, last - 1))
}

/// Order 53 (`0x6380d0`, mode 2): redesign `empire`'s ships for
/// `mission`. Its designs of that mission for starships and (but for
/// transports) system ships are dropped, and new ones made on the hull
/// rows of [`hull_rows`] (or the smallest hull that fits), for both
/// styles; for warships (missions below 5) its bases too, on the largest
/// hull that works. A design is added only if it passes [`check`]. A
/// dropped design that a ship or a military queue uses (`in_use`, by
/// index) is only marked obsolete, any other is deleted (`0x6790d0`).
pub fn redesign(
    rules: &DesignRules,
    missions: &[ShipMission],
    research: &crate::research::ResearchRules,
    weapons: &[crate::combat::WeaponRow],
    empire: &mut crate::empire::Empire,
    mission: u8,
    in_use: &std::collections::BTreeSet<u16>,
) {
    use crate::fleet::HullKind;
    let Some(row) = missions.get(usize::from(mission)) else {
        return;
    };
    let catalog = Catalog::of_empire(&rules.tech, &rules.combat, research, &empire.tech);
    let h = empire.tech.max_hull(research);
    let owner = u8::try_from(empire.id.0).unwrap_or(u8::MAX);
    let m = u32::from(mission);
    let drop = |empire: &mut crate::empire::Empire, kind: HullKind| {
        for (i, d) in empire.designs.iter_mut().enumerate() {
            if d.mission == m && d.kind == kind {
                d.obsolete = true;
                let used = u16::try_from(i).is_ok_and(|i| in_use.contains(&i));
                d.deleted |= !used;
            }
        }
    };
    let add = |empire: &mut crate::empire::Empire, d: Option<Draft>| {
        let Some(mut d) = d else {
            return;
        };
        recompute(&mut d.design);
        if check(&d.design, &catalog) && empire.designs.len() < usize::from(u16::MAX) {
            empire
                .designs
                .push(crate::fleet::Design::from_data(&d.design, weapons));
        }
    };
    drop(empire, HullKind::Star);
    if mission != 7 {
        drop(empire, HullKind::System);
    }
    match hull_rows(mission, h) {
        None => {
            for style in [2, 1] {
                if style == 1 && mission == 7 {
                    continue;
                }
                let d = smallest_design(&catalog, row, m, style, owner, empire.designs.len());
                add(empire, d);
            }
        }
        Some((first, last)) => {
            let has = |r: i64| {
                let name = format!("Hull{r:02}");
                catalog
                    .hulls
                    .iter()
                    .any(|p| base_of(&p.item).is_some_and(|b| b.code.as_str().trim() == name))
            };
            // The catalog's hulls are the known ones in order: unknown
            // sizes below the first row move it down.
            let mut at = first - (0..first.max(0)).filter(|&r| !has(r)).count() as i64;
            for r in first..=last {
                if !has(r) {
                    continue;
                }
                let hull = usize::try_from(at).ok();
                for style in [2, 1] {
                    if style == 1 && mission == 7 {
                        continue;
                    }
                    if let Some(hull) = hull {
                        let n = empire.designs.len();
                        let d = auto_design(&catalog, row, m, Some(hull), Some(style), owner, n);
                        add(empire, d);
                    }
                }
                at += 1;
            }
        }
    }
    if mission < 5 {
        drop(empire, HullKind::Orbital);
        for hull in (0..usize::try_from(h).unwrap_or(0)).rev() {
            let n = empire.designs.len();
            if let Some(d) = auto_design(&catalog, row, m, Some(hull), Some(0), owner, n) {
                add(empire, Some(d));
                break;
            }
        }
    }
}

/// The base fields of any part.
pub fn base_of(item: &Item) -> Option<&ItemBase> {
    Some(match item {
        Item::Weapon(w) => &w.standard.base,
        Item::Empty(s) | Item::Standard(s) => &s.base,
        Item::HullSize { base, .. }
        | Item::HullStyle { base, .. }
        | Item::ArmorThickness { base, .. }
        | Item::ArmorClass { base, .. }
        | Item::MountOption { base, .. }
        | Item::Modification { base, .. }
        | Item::ChassisOption { base, .. } => base,
        Item::Engine { standard, .. }
        | Item::Shield { standard, .. }
        | Item::ShieldSize { standard, .. }
        | Item::Warp { standard, .. }
        | Item::MissileRack { standard, .. } => &standard.base,
        Item::Warhead(h) => &h.base,
        Item::MissileChassis(c) => &c.base,
        Item::FighterChassis(f) => &f.standard.base,
    })
}

/// A design being made in the designer, with what was picked from the
/// catalog (the designer's `+0x49c` hull, `+0x4a0` style, `+0x4a4`
/// mission).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub design: ShipDesign,
    pub hull: Option<usize>,
    pub style: Option<usize>,
    pub mission: Option<u32>,
}

/// Hull classes by place in the hull list, for names (`0x5066e0`).
const HULL_NAMES: [&str; 14] = [
    "Lan", "Cut", "Cor", "Fri", "Des", "Lcr", "Cru", "Bcr", "Bat", "Dre", "Sup", "Tit", "Beh",
    "Lev",
];
/// Missions, for names.
const MISSION_NAMES: [&str; 10] = [
    "LR", "SR", "Plt", "IF", "Car", "PtD", "Rec", "Trn", "Col", "Out",
];
/// Hull styles by their style number (`0x49f150`: 0 orbital, 1 system,
/// 2 star ship), for names.
const STYLE_NAMES: [&str; 3] = ["Orb", "Sys", "Str"];

/// A hull style's number from its code (`0x49f150`).
pub fn style_number(code: &Tag) -> Option<usize> {
    match code.as_str().trim() {
        "Orbital" => Some(0),
        "Systship" => Some(1),
        "Starship" => Some(2),
        _ => None,
    }
}

impl Draft {
    /// A new design (`0x4ff1e0`) for empire `owner`: every required
    /// system, then the first armor class and thickness. `designs` is how
    /// many designs the empire has, for the name `Untitled n`.
    pub fn new(catalog: &Catalog, owner: u8, designs: usize) -> Self {
        let empty = Standard {
            base: ItemBase {
                category: Tag::default(),
                code: Tag::default(),
                value: ships::Fixed(0),
                application: Tag(*b"tShipEmt"),
                tech: Tag(*b"tShipEmt"),
                number: 0,
            },
            amount: ships::Fixed(0),
            count: 1,
            modifiers: Vec::new(),
        };
        let mut d = Self {
            design: ShipDesign {
                name: format!("Untitled {}", designs + 1),
                hull: Tag::default(),
                hull_style: Tag::default(),
                hull_style_code: Tag::default(),
                armor_thickness: Tag::default(),
                armor_class: Tag::default(),
                mission: 0,
                header_flag: 0,
                items: vec![Component {
                    class: Tag(*b"tShipEmt"),
                    item: Item::Empty(empty),
                }],
                frame: Vec::new(),
                tail_bytes: [0, owner],
                tail_u16: 0,
                tail_u32: 0,
                totals: [ships::Fixed(0); 9],
                tail_flags: [0; 3],
            },
            hull: None,
            style: None,
            mission: None,
        };
        // Each goes in at place 1, so the last one listed comes first.
        for p in &catalog.required {
            d.add_at(catalog, p.clone(), 1);
        }
        if let Some(a) = catalog.armors.first() {
            d.set_frame(a.clone());
        }
        if let Some(t) = catalog.thicknesses.first() {
            d.set_frame(t.clone());
        }
        d
    }

    /// A finished design as the designer works on it (`0x5099a0`): its
    /// parts as they are, but of its frame (hull size and style, armor class
    /// and thickness) only what the catalog has, by technology. What the empire has
    /// not researched is left out and counts for nothing.
    pub fn of_design(catalog: &Catalog, made: &ShipDesign) -> Self {
        let mut d = Self {
            design: ShipDesign {
                hull: Tag::default(),
                hull_style: Tag::default(),
                hull_style_code: Tag::default(),
                armor_thickness: Tag::default(),
                armor_class: Tag::default(),
                frame: Vec::new(),
                ..made.clone()
            },
            hull: None,
            style: None,
            mission: Some(made.mission),
        };
        recompute(&mut d.design);
        for part in made.frame.iter().filter_map(|c| base_of(&c.item)) {
            let at = |list: &[Component]| {
                list.iter()
                    .position(|c| base_of(&c.item).is_some_and(|b| b.code == part.code))
            };
            if let Some(i) = at(&catalog.hulls) {
                d.set_hull(catalog, i);
            } else if let Some(i) = at(&catalog.styles) {
                d.set_style(catalog, i);
            } else if let Some(i) = at(&catalog.armors) {
                d.frame_from(&catalog.armors, i);
            } else if let Some(i) = at(&catalog.thicknesses) {
                d.frame_from(&catalog.thicknesses, i);
            }
        }
        d
    }

    /// [`Draft::of_design`] as version 1.3 has it: a part of the frame the
    /// catalog lacks gives way to the last one before it that it has, or the
    /// first of all, so that the design always has one of each.
    pub fn of_known(catalog: &Catalog, made: &ShipDesign) -> Self {
        let mut d = Self::of_design(catalog, made);
        type Kind = fn(&Item) -> bool;
        let kinds: [(&[Component], Kind); 4] = [
            (&catalog.hulls, |i| matches!(i, Item::HullSize { .. })),
            (&catalog.styles, |i| matches!(i, Item::HullStyle { .. })),
            (&catalog.armors, |i| matches!(i, Item::ArmorClass { .. })),
            (&catalog.thicknesses, |i| {
                matches!(i, Item::ArmorThickness { .. })
            }),
        ];
        for (k, (list, kind)) in kinds.into_iter().enumerate() {
            if d.design.frame.iter().any(|c| kind(&c.item)) {
                continue;
            }
            let number = |c: &Component| base_of(&c.item).map_or(0, |b| b.number);
            let lacks = made.frame.iter().find(|c| kind(&c.item)).map_or(0, number);
            let i = list.iter().rposition(|c| number(c) <= lacks).unwrap_or(0);
            match k {
                0 => d.set_hull(catalog, i),
                1 => d.set_style(catalog, i),
                _ => d.frame_from(list, i),
            };
        }
        d
    }

    /// A finished design just as it is, for CURRENT DESIGNS in version 1.3 to
    /// show until it is changed ([`Draft::of_known`]).
    pub fn as_made(catalog: &Catalog, made: &ShipDesign) -> Self {
        let Self { hull, style, .. } = Self::of_design(catalog, made);
        Self {
            design: made.clone(),
            hull,
            style,
            mission: Some(made.mission),
        }
    }

    /// Put a frame part in place of the one of its class, last in the
    /// frame, and name it in the design's header (`0x5088b0`, `0x5089c0`,
    /// `0x508ae0`, `0x508be0`).
    pub fn set_frame(&mut self, p: Component) {
        let d = &mut self.design;
        if let Some(b) = base_of(&p.item) {
            match &p.item {
                Item::HullSize { .. } => d.hull = b.application,
                Item::HullStyle { .. } => {
                    d.hull_style = b.application;
                    d.hull_style_code = b.code;
                }
                Item::ArmorClass { .. } => d.armor_class = b.application,
                Item::ArmorThickness { .. } => d.armor_thickness = b.application,
                _ => {}
            }
        }
        d.frame.retain(|c| c.class != p.class);
        d.frame.push(p);
        recompute(d);
    }

    /// Choose the hull from the catalog's list.
    pub fn set_hull(&mut self, catalog: &Catalog, i: usize) -> bool {
        let Some(p) = catalog.hulls.get(i) else {
            return false;
        };
        self.hull = Some(i);
        self.set_frame(p.clone());
        true
    }

    /// Choose the hull style from the catalog's list.
    pub fn set_style(&mut self, catalog: &Catalog, i: usize) -> bool {
        let Some(p) = catalog.styles.get(i) else {
            return false;
        };
        self.style = Some(i);
        self.set_frame(p.clone());
        true
    }

    /// Set the mission (`0x504400`).
    pub fn set_mission(&mut self, mission: u32) {
        self.mission = Some(mission);
        self.design.mission = mission;
    }

    /// Add a part by its class's `Pick_Limit` (`0x506910`): a class with
    /// limit 0 or 1 keeps one part, a part of limit 3 is refused when the
    /// design has it already, limit 2 adds freely. `false` when refused.
    pub fn add_with(&mut self, p: Component, limit: i64) -> bool {
        let Some(base) = base_of(&p.item).cloned() else {
            return false;
        };
        let items = &mut self.design.items;
        if limit != 2 {
            let mut i = 1;
            while i < items.len() {
                let same_class =
                    base_of(&items[i].item).is_some_and(|b| b.category == base.category);
                if same_class {
                    if limit == 3 {
                        if base_of(&items[i].item).is_some_and(|b| b.code == base.code) {
                            return false;
                        }
                    } else {
                        items.remove(i);
                        continue;
                    }
                }
                i += 1;
            }
        }
        items.push(p);
        recompute(&mut self.design);
        true
    }

    /// Add a part at place `at` among the parts (`0x506910` with a place:
    /// weapons go in at 1, right after the empty space). The same class
    /// rules as [`Draft::add`].
    pub fn add_at(&mut self, catalog: &Catalog, p: Component, at: usize) -> bool {
        let before = self.design.items.len();
        if !self.add(catalog, p) {
            return false;
        }
        // Parts the new one replaced before `at` move it down by one each.
        let removed = before + 1 - self.design.items.len();
        let at = at.saturating_sub(removed);
        let items = &mut self.design.items;
        if at < items.len() - 1 {
            if let Some(p) = items.pop() {
                items.insert(at, p);
                recompute(&mut self.design);
            }
        }
        true
    }

    /// Set the number of copies of the part at place `at` when it is a
    /// weapon, missile rack, fighter bay or special part (`0x506ad0`).
    pub fn set_count(&mut self, at: usize, count: u32) -> bool {
        let Some(c) = self.design.items.get_mut(at) else {
            return false;
        };
        if !matches!(
            c.class.as_str().trim(),
            "ShWepSys" | "TAMISRAK" | "FtrChass" | "ShpMItem"
        ) {
            return false;
        }
        *c = with_count(c.clone(), count);
        recompute(&mut self.design);
        true
    }

    /// Add a part with its class's limit from the catalog; a class the
    /// catalog does not list adds freely.
    pub fn add(&mut self, catalog: &Catalog, p: Component) -> bool {
        let limit = base_of(&p.item)
            .and_then(|b| catalog.limits.iter().find(|(t, _)| *t == b.category))
            .map_or(2, |&(_, l)| l);
        self.add_with(p, limit)
    }

    /// Name the design by style, hull, mission and number (`0x5066e0`),
    /// such as `StrFriLR003`.
    pub fn name(&mut self, designs: usize) {
        let pick = |list: &[&str], i: Option<usize>| -> String {
            i.and_then(|i| list.get(i))
                .copied()
                .unwrap_or("???")
                .to_owned()
        };
        self.design.name = format!(
            "{}{}{}{:03}",
            pick(&STYLE_NAMES, style_number(&self.design.hull_style_code)),
            pick(&HULL_NAMES, self.hull),
            pick(&MISSION_NAMES, self.mission.map(|m| m as usize)),
            designs + 1
        );
    }
}

/// How many designs the original counts for these (`tShipDesignList`'s
/// places, deleted designs' too), which numbers the next one's name. The
/// designs of a loaded original save are packed without those places, but
/// the names the game gave tell them: each ends in its place plus one.
pub fn design_count<'a>(names: impl ExactSizeIterator<Item = &'a str>) -> usize {
    let held = names.len();
    let number = |name: &str| -> Option<usize> {
        let rest = STYLE_NAMES.iter().find_map(|s| name.strip_prefix(s))?;
        let rest = HULL_NAMES.iter().find_map(|s| rest.strip_prefix(s))?;
        let mut missions = MISSION_NAMES.iter();
        let n = missions.find_map(|s| {
            let n = rest.strip_prefix(s)?;
            (n.len() >= 3 && n.bytes().all(|b| b.is_ascii_digit())).then_some(n)
        })?;
        n.parse().ok().filter(|n| *n <= usize::from(u16::MAX))
    };
    held.max(names.filter_map(number).max().unwrap_or(0))
}

/// Whether a design may be built (`0x508ea0`): a warp drive exactly when
/// its hull style needs one, its parts fit the hull, it has a sub-light
/// engine, and it carries every required system the catalog lists.
pub fn check(d: &ShipDesign, catalog: &Catalog) -> bool {
    let t = |i: usize| fx(d.totals[i]);
    if d.tail_flags[0] != d.tail_flags[1] {
        return false;
    }
    if t(total::USED) > t(total::CAPACITY) {
        return false;
    }
    if t(total::SPEED) == Fixed::ZERO {
        return false;
    }
    catalog.required.iter().all(|r| {
        let Some(want) = base_of(&r.item) else {
            return true;
        };
        d.items
            .iter()
            .any(|c| base_of(&c.item).is_some_and(|b| b.application == want.application))
    })
}

/// What a mission asks of its designs: a row of `MissionShipRules`
/// (`0x5a0990`).
pub use moo3_data::rules::fleet::ShipMission;

/// Whether a hull style needs a warp drive (`+0x40`).
fn needs_warp(style: &Component) -> bool {
    matches!(style.item, Item::HullStyle { flag, .. } if flag != 0)
}

/// A part's space (`+0x38`).
fn space(p: &Component) -> Fixed {
    match &p.item {
        Item::HullSize { value, .. } => fx(*value),
        Item::Empty(s) | Item::Standard(s) => fx(s.amount),
        Item::Engine { standard, .. }
        | Item::Shield { standard, .. }
        | Item::ShieldSize { standard, .. }
        | Item::Warp { standard, .. }
        | Item::MissileRack { standard, .. } => fx(standard.amount),
        Item::Weapon(w) => fx(w.standard.amount),
        Item::FighterChassis(f) => fx(f.standard.amount),
        _ => Fixed::ZERO,
    }
}

/// An engine's top speed (`+0x50`).
fn top_speed(engine: &Component) -> Fixed {
    match &engine.item {
        Item::Engine { values, .. } => fx(values[0]),
        _ => Fixed::ZERO,
    }
}

/// A part with `count` copies.
/// How many copies of a part a design carries (1 for parts without a
/// count).
pub fn count_of(p: &Component) -> u32 {
    match &p.item {
        Item::Empty(s) | Item::Standard(s) => s.count,
        Item::Engine { standard, .. }
        | Item::Shield { standard, .. }
        | Item::ShieldSize { standard, .. }
        | Item::Warp { standard, .. }
        | Item::MissileRack { standard, .. } => standard.count,
        Item::Weapon(w) => w.standard.count,
        Item::FighterChassis(f) => f.standard.count,
        _ => 1,
    }
}

/// A design's total `i` (see [`total`]).
pub fn total_of(d: &ShipDesign, i: usize) -> Fixed {
    d.totals.get(i).map_or(Fixed::ZERO, |&v| fx(v))
}

fn with_count(mut p: Component, count: u32) -> Component {
    match &mut p.item {
        Item::Empty(s) | Item::Standard(s) => s.count = count,
        Item::Engine { standard, .. }
        | Item::Shield { standard, .. }
        | Item::ShieldSize { standard, .. }
        | Item::Warp { standard, .. }
        | Item::MissileRack { standard, .. } => standard.count = count,
        Item::Weapon(w) => w.standard.count = count,
        Item::FighterChassis(f) => f.standard.count = count,
        _ => {}
    }
    p
}

/// The space the design has left.
fn free(d: &ShipDesign) -> Fixed {
    fx(d.totals[total::CAPACITY]) - fx(d.totals[total::USED])
}

/// The last special part (the newest technology) with a modifier of tag
/// `want`, as `(place in the list, part)`.
fn special_for(catalog: &Catalog, want: Tag) -> impl Iterator<Item = (usize, &Component)> + '_ {
    catalog
        .specials
        .iter()
        .enumerate()
        .rev()
        .filter(move |(_, p)| {
            matches!(&p.item, Item::Empty(s) | Item::Standard(s)
            if s.modifiers.iter().any(|m| m.target == want))
        })
}

impl Draft {
    /// Put the catalog's sub-light engine `engine` in at `speed`
    /// (`0x506e40`, `0x506e70`, `0x508810`). `false` when the engine
    /// cannot go that fast or there is none.
    fn engine(&mut self, catalog: &Catalog, engine: usize, speed: Fixed) -> bool {
        let Some(part) = catalog
            .engines
            .get(engine)
            .and_then(|e| engine_at(e, speed))
        else {
            return false;
        };
        self.add(catalog, part)
    }

    /// Choose a frame part from one of the catalog's lists.
    fn frame_from(&mut self, list: &[Component], i: usize) -> bool {
        let Some(p) = list.get(i) else { return false };
        self.set_frame(p.clone());
        true
    }
}

/// A part a person puts in a design from one of the designer's panels,
/// with its options. Every number is a place in the [`Catalog`]'s list;
/// `mods` and `options` are the ones ticked, in any order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandPart {
    /// WEAPONS, DIRECT FIRE (`0x508850`).
    Weapon {
        weapon: usize,
        mount: usize,
        mods: Vec<usize>,
        count: u32,
    },
    /// WEAPONS, MISSILES (`0x507670`): `racks` racks of `per_rack`.
    Rack {
        warhead: usize,
        chassis: usize,
        mods: Vec<usize>,
        options: Vec<usize>,
        per_rack: u32,
        racks: u32,
    },
    /// WEAPONS, FIGHTERS (`0x50acc0`).
    Fighter {
        weapon: usize,
        chassis: usize,
        mods: Vec<usize>,
        options: Vec<usize>,
        count: u32,
    },
    /// ENGINES, System Drive (`0x506e70`, `0x508810`).
    Engine { engine: usize, speed: Fixed },
    /// ENGINES, Warp Engines (`0x507060`).
    Warp { warp: usize },
    /// DEFENSE (`0x51bd00`): the armor class and thickness, and a shield
    /// technology and generator, or none to leave the design's as it is.
    Defense {
        armor: usize,
        thickness: usize,
        shield: Option<(usize, usize)>,
    },
    /// SPECIALS (`0x508880`).
    Special { special: usize },
}

/// Which places of a list of `n` are ticked.
fn ticked(n: usize, on: &[usize]) -> Vec<bool> {
    (0..n).map(|i| on.contains(&i)).collect()
}

impl HandPart {
    /// The part as a design carries it; `None` when a place is not in the
    /// catalog, an engine cannot go that fast, or for DEFENSE, which is
    /// more than one part. Engines and warp drives take their share of the
    /// hull once they are in a design.
    pub fn part(&self, catalog: &Catalog) -> Option<Component> {
        match self {
            Self::Weapon {
                weapon,
                mount,
                mods,
                count,
            } => armed(catalog, *weapon, *mount, mods, *count),
            Self::Rack {
                warhead,
                chassis,
                mods,
                options,
                per_rack,
                racks,
            } => {
                let on = ticked(catalog.chassis_options.len(), options);
                let m = missile_of(catalog, *warhead, *chassis, mods, &on)?;
                Some(rack(&m, *per_rack, *racks))
            }
            Self::Fighter {
                weapon,
                chassis,
                mods,
                options,
                count,
            } => {
                let on = ticked(catalog.fighter_options.len(), options);
                fighter_of(catalog, *weapon, *chassis, mods, &on, *count)
            }
            Self::Engine { engine, speed } => engine_at(catalog.engines.get(*engine)?, *speed),
            Self::Warp { warp } => catalog.warps.get(*warp).cloned(),
            Self::Defense { .. } => None,
            Self::Special { special } => catalog.specials.get(*special).cloned(),
        }
    }

    /// The part its panel's figures are of (`0x500b80`, kinds 1 to 5): one
    /// weapon, missile or fighter whatever the counts, a missile with its
    /// own space rather than its rack's, and an engine or warp drive as the
    /// catalog lists it. `None` for the panels without figures.
    pub fn one(&self, catalog: &Catalog) -> Option<Component> {
        let mut one = self.clone();
        match &mut one {
            Self::Weapon { count, .. } | Self::Fighter { count, .. } => *count = 1,
            Self::Rack {
                per_rack, racks, ..
            } => (*per_rack, *racks) = (1, 1),
            Self::Engine { engine, .. } => return catalog.engines.get(*engine).cloned(),
            Self::Warp { .. } => {}
            Self::Defense { .. } | Self::Special { .. } => return None,
        }
        let mut p = one.part(catalog)?;
        if let Item::MissileRack {
            standard, chassis, ..
        } = &mut p.item
        {
            standard.amount = chassis.values[0];
        }
        Some(p)
    }
}

/// The modifications for warhead `i` of `heads` (`0x507360`, `0x50a9c0`):
/// those of its kind, as places in `mods`.
fn head_mods(heads: &[Component], mods: &[Component], i: usize) -> Vec<usize> {
    let Some(Item::Warhead(h)) = heads.get(i).map(|c| &c.item) else {
        return Vec::new();
    };
    mods.iter()
        .enumerate()
        .filter(|(_, m)| matches!(m.item, Item::Modification { number, .. } if number == h.kind))
        .map(|(i, _)| i)
        .collect()
}

impl Catalog {
    /// The modifications the panel lists for direct fire weapon `i`
    /// (`0x5070d0`), as places in [`Catalog::weapon_mods`].
    pub fn weapon_mods_for(&self, i: usize) -> Vec<usize> {
        self.weapons
            .get(i)
            .map(|w| mods_for(self, w))
            .unwrap_or_default()
    }

    /// The same for warhead `i`, in [`Catalog::warhead_mods`].
    pub fn warhead_mods_for(&self, i: usize) -> Vec<usize> {
        head_mods(&self.warheads, &self.warhead_mods, i)
    }

    /// The same for fighter weapon `i`, in [`Catalog::fighter_mods`].
    pub fn fighter_mods_for(&self, i: usize) -> Vec<usize> {
        head_mods(&self.fighter_weapons, &self.fighter_mods, i)
    }
}

/// The best speed of an engine or warp drive, rounded as the ENGINES panel
/// shows it (`0x51b7f0`).
pub fn best_speed(p: &Component) -> i64 {
    match &p.item {
        Item::Engine { values, .. } => fx(values[0]).round(),
        Item::Warp { value, .. } => fx(*value).round(),
        _ => 0,
    }
}

/// Put a part from a panel in the design, as its CONFIRM does: weapons,
/// racks and fighters at place 1, the rest last, by the class limits of
/// [`Draft::add`]. A part that does not fit goes in all the same and
/// leaves the design over its hull's capacity. `false` when the catalog
/// has no such part.
pub fn add_by_hand(d: &mut Draft, catalog: &Catalog, part: &HandPart) -> bool {
    match part {
        HandPart::Weapon { .. } | HandPart::Rack { .. } | HandPart::Fighter { .. } => {
            part.part(catalog).is_some_and(|p| d.add_at(catalog, p, 1))
        }
        HandPart::Defense {
            armor,
            thickness,
            shield,
        } => {
            let capacity = fx(d.design.totals[total::CAPACITY]);
            let shield = shield.and_then(|(tech, size)| {
                shield_of(
                    catalog.shields.get(tech)?,
                    catalog.shield_sizes.get(size)?,
                    capacity,
                )
            });
            if let Some(p) = shield {
                d.add(catalog, p);
            }
            let class = d.frame_from(&catalog.armors, *armor);
            d.frame_from(&catalog.thicknesses, *thickness) && class
        }
        _ => part.part(catalog).is_some_and(|p| d.add(catalog, p)),
    }
}

/// Take the part at place `at` of a design's parts (not its frame) out,
/// unless it is a required system. That goes by its category (`+8`), as in
/// the original: other parts may be of the same class, `ShipItem`.
pub fn remove_by_hand(d: &mut Draft, catalog: &Catalog, at: usize) -> bool {
    let Some(p) = d.design.items.get(at) else {
        return false;
    };
    let category = |c: &Component| base_of(&c.item).map(|b| b.category);
    if catalog.required.iter().any(|r| category(r) == category(p)) {
        return false;
    }
    d.design.items.remove(at);
    recompute(&mut d.design);
    true
}

/// Take the shields out of a design, as DEFENSE does in version 1.3 with ADD
/// SHIELDS unticked.
pub fn remove_shields(d: &mut Draft) {
    d.design
        .items
        .retain(|c| !matches!(c.item, Item::Shield { .. }));
    recompute(&mut d.design);
}

/// A design for `mission`, made the way the AI makes one (`0x5060b0`
/// then `0x504480`): on the catalog's hull `hull` and style `style` (the
/// largest when `None`). `None` when the mission's mandatory part cannot
/// go in. Missions armed with beams, missiles or fighters are not ported
/// yet and give `None`.
///
/// `designs` is how many designs the empire has, for the name.
pub fn auto_design(
    catalog: &Catalog,
    rules: &ShipMission,
    mission: u32,
    hull: Option<usize>,
    style: Option<usize>,
    owner: u8,
    designs: usize,
) -> Option<Draft> {
    let mut d = Draft::new(catalog, owner, designs);
    build(&mut d, catalog, rules, mission, hull, style, designs, false)?;
    Some(d)
}

/// The steps of `0x504480` on the empty design `d`: `None` when it stops
/// before its end.
#[allow(clippy::too_many_arguments)]
fn build(
    d: &mut Draft,
    catalog: &Catalog,
    rules: &ShipMission,
    mission: u32,
    hull: Option<usize>,
    style: Option<usize>,
    designs: usize,
    stealth: bool,
) -> Option<()> {
    d.set_mission(mission);
    let style = style.or(catalog.styles.len().checked_sub(1))?;
    let hull = hull.or(catalog.hulls.len().checked_sub(1))?;
    if !d.set_style(catalog, style) || !d.set_hull(catalog, hull) {
        return None;
    }
    d.name(designs);
    // A star ship needs a warp drive: the newest.
    if needs_warp(&catalog.styles[style]) {
        if let Some(w) = catalog.warps.last() {
            d.add(catalog, w.clone());
        }
    }
    // The newest sub-light engine, at the mission's share of its top
    // speed (a tenth of it for the first style, bases).
    let engine = catalog.engines.len().checked_sub(1)?;
    let speed = mission_speed(&catalog.engines[engine], rules, style);
    let engine_in = d.engine(catalog, engine, speed);
    // The best armor, as thick as the hull and the mission's defense ask.
    d.frame_from(&catalog.armors, catalog.armors.len().saturating_sub(1));
    let thickest = catalog.thicknesses.len() as i64 - 1;
    let thickness = if rules.defense == 0 || thickest < 0 {
        0
    } else {
        let mut v = Fixed::from_int(hull as i64) + Fixed::from_int(rules.defense - 2);
        if style == 0 {
            v += Fixed::ONE;
        }
        let v = v.div_int(catalog.hulls.len() as i64);
        let v = Fixed::from_raw(v.raw().wrapping_mul(catalog.thicknesses.len() as i64));
        v.trunc().min(thickest).max(1)
    };
    d.frame_from(&catalog.thicknesses, thickness as usize);
    // Shields for a mission with defense: the newest, with a generator
    // size by the defense.
    if rules.defense != 0 && !catalog.shields.is_empty() && !catalog.shield_sizes.is_empty() {
        let size = (rules.defense - 1)
            .min(catalog.shield_sizes.len() as i64 - 1)
            .max(0);
        let capacity = fx(d.design.totals[total::CAPACITY]);
        if let Some(p) = shield_of(
            catalog.shields.last()?,
            &catalog.shield_sizes[size as usize],
            capacity,
        ) {
            d.add(catalog, p);
        }
    }
    // The Stealth box's part: only a person's design has it, the AI passes 0.
    if stealth {
        let room = free(&d.design);
        if !best_special(d, catalog, room, "DefTgtRg", true) {
            return None;
        }
    }
    match rules.mandatory.as_str() {
        "InfoWeap" => {
            if !beam_weapons(d, catalog, &rules.maximize) {
                return None;
            }
        }
        "InfoMisl" => missiles(d, catalog)?,
        "InfoFWpn" => fighters(d, catalog)?,
        want => {
            let want = tag(want);
            let limit_of = |p: &Component| {
                base_of(&p.item)
                    .and_then(|b| catalog.limits.iter().find(|(t, _)| *t == b.category))
                    .map(|&(_, l)| l)
            };
            let mut placed = false;
            for (_, p) in special_for(catalog, want) {
                let room = free(&d.design);
                let size = space(p);
                if size > room {
                    // It goes in anyway, and the design fails.
                    d.add(catalog, p.clone());
                    return None;
                }
                let mut part = p.clone();
                if limit_of(p) == Some(2) && size > Fixed::ZERO {
                    let n = room.checked_div(size).map_or(1, Fixed::trunc);
                    part = with_count(part, u32::try_from(n).unwrap_or(1));
                }
                if d.add(catalog, part) {
                    placed = true;
                    break;
                }
            }
            if !placed {
                return None;
            }
        }
    }
    engine_in.then_some(())
}

/// The speed a mission asks of an engine: its share of the best, a tenth of
/// that for the first style, bases.
fn mission_speed(engine: &Component, rules: &ShipMission, style: usize) -> Fixed {
    let mut speed = top_speed(engine);
    if style == 0 {
        speed = speed.div_int(10);
    }
    Fixed::from_raw(speed.raw().wrapping_mul(rules.speed)).div_int(100)
}

/// A weapon's stats (`+0x58` on), fire delay and space, for the choice.
fn weapon_of(p: &Component) -> Option<&ships::Weapon> {
    match &p.item {
        Item::Weapon(w) => Some(w),
        _ => None,
    }
}

/// A modification's factors: space (`+0x38`) and the thirteen from
/// `+0x48`.
fn mod_of(p: &Component) -> (Fixed, [Fixed; 13]) {
    match &p.item {
        Item::Modification { value, values, .. } => (fx(*value), values.map(fx)),
        _ => (Fixed::ONE, [Fixed::ONE; 13]),
    }
}

/// The value the designer compares weapons by: near damage, accuracy
/// falloff end and fire delay from the armed weapon, anything else from the
/// weapon technology's own modifiers (-1 without it).
fn weapon_value(maximize: &str, armed: &Component, plain: &Component) -> Fixed {
    let Some(w) = weapon_of(armed) else {
        return Fixed::from_int(-1);
    };
    match maximize {
        "NearDamg" => fx(w.values[3]),
        "AccDisEn" => fx(w.values[2]),
        "FireDlay" => fx(w.value2),
        other => {
            let want = tag(other);
            weapon_of(plain)
                .and_then(|p| p.standard.modifiers.iter().rev().find(|m| m.target == want))
                .map_or(Fixed::from_int(-1), |m| fx(m.value))
        }
    }
}

/// The modifications that fit a weapon (`0x5070d0`: those whose
/// `InfoWeap` is the weapon's row), as places in the catalog's list.
fn mods_for(catalog: &Catalog, weapon: &Component) -> Vec<usize> {
    let kind = weapon_of(weapon).map_or(u32::MAX, |w| w.kind);
    catalog
        .weapon_mods
        .iter()
        .enumerate()
        .filter(|(_, m)| matches!(m.item, Item::Modification { number, .. } if number == kind))
        .map(|(i, _)| i)
        .collect()
}

/// The weapon armed with the mount and the modifications chosen (in the
/// order of the catalog's list, as `0x509f10` applies them).
fn armed(
    catalog: &Catalog,
    weapon: usize,
    mount: usize,
    mods: &[usize],
    count: u32,
) -> Option<Component> {
    let mut mods = mods.to_vec();
    mods.sort_unstable();
    let parts: Vec<&Component> = mods
        .iter()
        .filter_map(|&m| catalog.weapon_mods.get(m))
        .collect();
    arm(
        catalog.weapons.get(weapon)?,
        catalog.mounts.get(mount)?,
        &parts,
        count,
    )
}

/// The best part with a modifier of tag `want` that fits in `budget`
/// (`0x50b900`): the smallest value of it, or the largest when
/// `largest`. `false` when the design has no room or nothing fits.
fn best_special(
    d: &mut Draft,
    catalog: &Catalog,
    budget: Fixed,
    want: &str,
    largest: bool,
) -> bool {
    if free(&d.design) < Fixed::ZERO {
        return false;
    }
    let want = tag(want);
    let mut best = Fixed::from_int(if largest { 0 } else { 9999 });
    let mut pick = None;
    for (i, p) in catalog.specials.iter().enumerate().rev() {
        let (Item::Empty(s) | Item::Standard(s)) = &p.item else {
            continue;
        };
        for m in s.modifiers.iter().rev().filter(|m| m.target == want) {
            let v = fx(m.value);
            let better = if largest { v > best } else { v < best };
            if better && space(p) <= budget {
                pick = Some(i);
                best = v;
            }
        }
    }
    pick.is_some_and(|i| d.add(catalog, catalog.specials[i].clone()))
}

/// Beam weapons for a design (the `InfoWeap` branch of `0x504480`): the
/// weapon, mount and modifications with the best `maximize` value that fit
/// in eight tenths of the free space, as many as fit there; scanners in
/// half of what is left; then the point defense weapon with the shortest
/// fire delay, as many as fit in the rest. `false` when no weapon fits.
fn beam_weapons(d: &mut Draft, catalog: &Catalog, maximize: &str) -> bool {
    beam_weapons_in(d, catalog, maximize).is_some()
}

fn beam_weapons_in(d: &mut Draft, catalog: &Catalog, maximize: &str) -> Option<()> {
    let budget = Fixed::from_raw(free(&d.design).raw().wrapping_mul(8)).div_int(10);
    let minimize = maximize == "FireDlay";
    let mut best = Fixed::from_int(if minimize { 9999 } else { 0 });
    let mut chosen: Option<(usize, usize, Vec<usize>)> = None;
    for w in (0..catalog.weapons.len()).rev() {
        let Some(mut cur) = armed(catalog, w, 0, &[], 1) else {
            continue;
        };
        let mut value = weapon_value(maximize, &cur, &catalog.weapons[w]);
        let mut mods = Vec::new();
        for m in mods_for(catalog, &catalog.weapons[w]).into_iter().rev() {
            let (size, f) = mod_of(&catalog.weapon_mods[m]);
            let (factor, smaller_better) = match maximize {
                "NearDamg" => (f[3], false),
                "AccDisEn" => (f[2], false),
                "FireDlay" => (f[12], true),
                _ => (Fixed::ONE, false),
            };
            let want = match maximize {
                "NearDamg" | "AccDisEn" | "FireDlay" => {
                    (if smaller_better {
                        factor < Fixed::ONE
                    } else {
                        factor > Fixed::ONE
                    }) || (factor == Fixed::ONE && size < Fixed::ONE)
                }
                _ => false,
            };
            let grows = space(&cur) * size > budget && size > Fixed::ONE;
            if want && !grows {
                mods.push(m);
                cur = armed(catalog, w, 0, &mods, 1)?;
            }
        }
        let mut mount = 0;
        if !minimize {
            for mt in (0..catalog.mounts.len()).rev() {
                cur = armed(catalog, w, mt, &mods, 1)?;
                if space(&cur) < budget {
                    mount = mt;
                    break;
                }
            }
        } else {
            cur = armed(catalog, w, 0, &mods, 1)?;
        }
        if space(&cur) < budget {
            if matches!(maximize, "NearDamg" | "AccDisEn" | "FireDlay") {
                value = weapon_value(maximize, &cur, &catalog.weapons[w]);
            }
            if (!minimize && value > best) || (minimize && value < best) {
                best = value;
                chosen = Some((w, mount, mods));
            }
        }
    }
    let (w, mount, mods) = chosen?;
    let one = armed(catalog, w, mount, &mods, 1)?;
    let size = space(&one);
    let count = budget.checked_div(size).map_or(1, Fixed::trunc).max(1);
    let main = armed(catalog, w, mount, &mods, count as u32)?;
    d.add_at(catalog, main, 1);
    if free(&d.design) < Fixed::ZERO {
        return Some(());
    }
    best_special(d, catalog, free(&d.design).div_int(2), "OffTgtRg", false);
    if minimize {
        let more = free(&d.design).checked_div(size).map_or(0, Fixed::trunc);
        d.set_count(1, (count + more) as u32);
    }
    // Point defense in the rest: the shortest fire delay on the first
    // mount.
    let room = free(&d.design);
    let mut best = Fixed::from_int(9999);
    let mut chosen = None;
    for w in (0..catalog.weapons.len()).rev() {
        let Some(mut cur) = armed(catalog, w, 0, &[], 1) else {
            continue;
        };
        let mut mods = Vec::new();
        for m in mods_for(catalog, &catalog.weapons[w]).into_iter().rev() {
            let (size, f) = mod_of(&catalog.weapon_mods[m]);
            let want = (f[12] < Fixed::ONE || (f[12] == Fixed::ONE && size < Fixed::ONE))
                && size <= Fixed::ONE;
            if want {
                mods.push(m);
                cur = armed(catalog, w, 0, &mods, 1)?;
            }
        }
        if space(&cur) < room {
            let v = fx(weapon_of(&cur)?.value2);
            if v < best {
                best = v;
                chosen = Some((w, mods));
            }
        }
    }
    if let Some((w, mods)) = chosen {
        let one = armed(catalog, w, 0, &mods, 1)?;
        let n = room.checked_div(space(&one)).map_or(0, Fixed::trunc);
        let pd = armed(catalog, w, 0, &mods, n as u32)?;
        d.add_at(catalog, pd, 1);
    }
    Some(())
}

/// The missile of the catalog's warhead `wh` in chassis `ch`, with the
/// warhead modifications `mods` (places in the catalog's list) and the
/// chassis options switched on in `options`.
fn missile_of(
    catalog: &Catalog,
    wh: usize,
    ch: usize,
    mods: &[usize],
    options: &[bool],
) -> Option<ships::MissileChassis> {
    let mut mods = mods.to_vec();
    mods.sort_unstable();
    let mods: Vec<&Component> = mods
        .iter()
        .filter_map(|&m| catalog.warhead_mods.get(m))
        .collect();
    let options: Vec<&Component> = catalog
        .chassis_options
        .iter()
        .zip(options)
        .filter(|(_, &on)| on)
        .map(|(o, _)| o)
        .collect();
    missile(
        catalog.warheads.get(wh)?,
        catalog.chassis.get(ch)?,
        &mods,
        &options,
        catalog.armors.last(),
        catalog.shields.last(),
    )
}

/// Missile racks for a design (the `InfoMisl` branch of `0x504480`): the
/// newest warhead in the newest chassis whose missile fits in a sixth of
/// the free space, with every chassis option and warhead modification that
/// keeps it there, in racks of five filling the space; then racks of the
/// first warhead and chassis in what is left. `None` when no missile
/// fits.
fn missiles(d: &mut Draft, catalog: &Catalog) -> Option<()> {
    let room = free(&d.design);
    let budget = room.div_int(6);
    let mut options = vec![false; catalog.chassis_options.len()];
    let size = |m: &ships::MissileChassis| fx(m.values[0]);
    let mut found = None;
    'search: for wh in (0..catalog.warheads.len()).rev() {
        for ch in (0..catalog.chassis.len()).rev() {
            if missile_of(catalog, wh, ch, &[], &options).is_some_and(|m| size(&m) <= budget) {
                found = Some((wh, ch));
                break 'search;
            }
        }
    }
    let (wh, ch) = found?;
    for o in (0..options.len()).rev() {
        options[o] = true;
        if missile_of(catalog, wh, ch, &[], &options).is_some_and(|m| size(&m) > budget) {
            options[o] = false;
        }
    }
    let kind = match &catalog.warheads[wh].item {
        Item::Warhead(h) => h.kind,
        _ => u32::MAX,
    };
    let mut mods = Vec::new();
    for m in (0..catalog.warhead_mods.len()).rev() {
        if !matches!(catalog.warhead_mods[m].item, Item::Modification { number, .. } if number == kind)
        {
            continue;
        }
        mods.push(m);
        if missile_of(catalog, wh, ch, &mods, &options).is_some_and(|m| size(&m) > budget) {
            mods.pop();
        }
    }
    let m = missile_of(catalog, wh, ch, &mods, &options)?;
    let per_rack = 5;
    let rack_size = Fixed::from_raw(size(&m).raw().wrapping_mul(per_rack + 1));
    let racks = room.checked_div(rack_size).map_or(0, Fixed::trunc);
    d.add_at(catalog, rack(&m, per_rack as u32, racks as u32), 1);
    let left = free(&d.design);
    if left < Fixed::ZERO {
        return Some(());
    }
    // Small missiles in what is left.
    let small = missile_of(catalog, 0, 0, &[], &options)?;
    let n = left.checked_div(size(&small))?;
    if n < Fixed::from_int(2) {
        return Some(());
    }
    let (per_rack, racks) = if n >= Fixed::from_int(6) {
        (5, n.trunc() / 6)
    } else {
        (n.trunc() - 1, 1)
    };
    d.add_at(catalog, rack(&small, per_rack as u32, racks as u32), 1);
    Some(())
}

/// The fighter of the catalog's weapon `wp` in chassis `ch`, with the
/// weapon modifications `mods` and the chassis options switched on in
/// `options`, `count` of them.
fn fighter_of(
    catalog: &Catalog,
    wp: usize,
    ch: usize,
    mods: &[usize],
    options: &[bool],
    count: u32,
) -> Option<Component> {
    let mut mods = mods.to_vec();
    mods.sort_unstable();
    let mods: Vec<&Component> = mods
        .iter()
        .filter_map(|&m| catalog.fighter_mods.get(m))
        .collect();
    let options: Vec<&Component> = catalog
        .fighter_options
        .iter()
        .zip(options)
        .filter(|(_, &on)| on)
        .map(|(o, _)| o)
        .collect();
    fighter(
        catalog.fighter_weapons.get(wp)?,
        catalog.fighter_chassis.get(ch)?,
        &mods,
        &options,
        catalog.armors.last(),
        catalog.shields.last(),
        count,
    )
}

/// A fighter's space (its chassis's `+0x38`).
fn fighter_size(f: &Component) -> Option<Fixed> {
    match &f.item {
        Item::FighterChassis(c) => Some(fx(c.standard.amount)),
        _ => None,
    }
}

/// Fighters for a design (the `InfoFWpn` branch of `0x504480`): the newest
/// weapon in the newest chassis that fits in the free space, with every
/// chassis option and weapon modification that keeps it there, as many as
/// fit; then fighters of the first weapon and chassis in what is left.
/// `None` when no fighter fits.
fn fighters(d: &mut Draft, catalog: &Catalog) -> Option<()> {
    let room = free(&d.design);
    let mut options = vec![false; catalog.fighter_options.len()];
    let fits = |f: Option<Component>| f.as_ref().and_then(fighter_size).is_some_and(|s| s <= room);
    let mut found = None;
    'search: for wp in (0..catalog.fighter_weapons.len()).rev() {
        for ch in (0..catalog.fighter_chassis.len()).rev() {
            if fits(fighter_of(catalog, wp, ch, &[], &options, 0)) {
                found = Some((wp, ch));
                break 'search;
            }
        }
    }
    let (wp, ch) = found?;
    for o in (0..options.len()).rev() {
        options[o] = true;
        if !fits(fighter_of(catalog, wp, ch, &[], &options, 0)) {
            options[o] = false;
        }
    }
    let kind = match &catalog.fighter_weapons[wp].item {
        Item::Warhead(w) => w.kind,
        _ => u32::MAX,
    };
    let mut mods = Vec::new();
    for m in (0..catalog.fighter_mods.len()).rev() {
        if !matches!(catalog.fighter_mods[m].item, Item::Modification { number, .. } if number == kind)
        {
            continue;
        }
        mods.push(m);
        if !fits(fighter_of(catalog, wp, ch, &mods, &options, 0)) {
            mods.pop();
        }
    }
    let size = fighter_of(catalog, wp, ch, &mods, &options, 0)
        .as_ref()
        .and_then(fighter_size)?;
    let count = room.checked_div(size).map_or(0, Fixed::trunc);
    d.add_at(
        catalog,
        fighter_of(catalog, wp, ch, &mods, &options, count as u32)?,
        1,
    );
    let left = free(&d.design);
    if left < Fixed::ZERO {
        return Some(());
    }
    // Small fighters in what is left.
    let size = fighter_of(catalog, 0, 0, &[], &options, 0)
        .as_ref()
        .and_then(fighter_size)?;
    let n = left.checked_div(size).map_or(0, Fixed::trunc);
    if n > 0 {
        d.add_at(
            catalog,
            fighter_of(catalog, 0, 0, &[], &options, n as u32)?,
            1,
        );
    }
    Some(())
}

/// A colony or outpost ship on the smallest hull that holds the mission's
/// part (`0x506130`), with style `style`. `None` for armed missions, or
/// when no hull is large enough or the design fails its checks.
pub fn smallest_design(
    catalog: &Catalog,
    rules: &ShipMission,
    mission: u32,
    style: usize,
    owner: u8,
    designs: usize,
) -> Option<Draft> {
    if matches!(
        rules.mandatory.as_str(),
        "InfoWeap" | "InfoMisl" | "InfoFWpn"
    ) {
        return None;
    }
    let (_, pod) = special_for(catalog, tag(&rules.mandatory)).next()?;
    // Shares of the hull the required systems, a warp drive and a tenth of
    // the engine take; the part must fit in the rest.
    let mut shares = catalog
        .required
        .iter()
        .map(space)
        .fold(Fixed::ZERO, |a, b| a + b);
    if needs_warp(catalog.styles.get(style)?) {
        shares += catalog.warps.last().map_or(Fixed::ZERO, space);
    }
    let engine = catalog.engines.last()?;
    shares += space(engine).div_int(10);
    if shares >= Fixed::ONE {
        return None;
    }
    let needed = space(pod).checked_div(Fixed::ONE - shares)?;
    let hull = catalog.hulls.iter().position(|h| space(h) > needed)?;
    let mut d = Draft::new(catalog, owner, designs);
    d.set_mission(mission);
    d.set_style(catalog, style);
    d.set_hull(catalog, hull);
    if needs_warp(&catalog.styles[style]) {
        if let Some(w) = catalog.warps.last() {
            d.add(catalog, w.clone());
        }
    }
    d.add(catalog, pod.clone());
    d.engine(
        catalog,
        catalog.engines.len() - 1,
        top_speed(engine).div_int(10),
    );
    if !check(&d.design, catalog) {
        return None;
    }
    d.name(designs);
    Some(d)
}

/// The design AUTO-BUILD makes a person: [`auto_design`] on the hull and
/// style picked, or with the Stealth box ticked the same with its part. When
/// a scanner or pod is too large for that hull, the smallest one that holds
/// it, its engine as fast as the room left allows: here the original overfills
/// the hull picked, which the port corrects (`original-bugs.md`, 185). One that stops short otherwise (the weapon is not
/// known, say) is given as far as it got, as the original shows it
/// (`0x5179a0` does not look at the answer). But a ship no stealth part can
/// go in is made as with the box unticked, where the original stops before
/// the mission's own part or weapons (`original-bugs.md`, 196).
#[allow(clippy::too_many_arguments)]
pub fn person_design(
    catalog: &Catalog,
    rules: &ShipMission,
    mission: u32,
    hull: usize,
    style: usize,
    owner: u8,
    designs: usize,
    stealth: bool,
) -> Draft {
    let mut d = Draft::new(catalog, owner, designs);
    let (h, s) = (Some(hull), Some(style));
    if build(&mut d, catalog, rules, mission, h, s, designs, stealth).is_some() {
        return d;
    }
    if !stealth {
        return match smallest_design(catalog, rules, mission, style, owner, designs) {
            Some(mut up) => {
                quicken(&mut up, catalog, rules, style);
                up
            }
            None => d,
        };
    }
    if let Some(mut up) = stealthy_up(catalog, rules, mission, hull, style, owner, designs) {
        quicken(&mut up, catalog, rules, style);
        return up;
    }
    // Nothing to hide it with, or no hull holds both: the mission's part
    // matters more than hiding it.
    let hidden = special_in(&d.design, tag("DefTgtRg"));
    if !hidden || free(&d.design) < Fixed::ZERO {
        return person_design(catalog, rules, mission, hull, style, owner, designs, false);
    }
    d
}

/// Run the engine of a design from [`smallest_design`] as fast as the room
/// left allows, up to the mission's own speed: that one is made for the
/// computers, at a tenth of the engine's best. An engine costs the same at
/// any speed.
fn quicken(d: &mut Draft, catalog: &Catalog, rules: &ShipMission, style: usize) {
    let Some(engine) = catalog.engines.last() else {
        return;
    };
    let Some(at) = d
        .design
        .items
        .iter()
        .position(|c| matches!(c.item, Item::Engine { .. }))
    else {
        return;
    };
    let best = top_speed(engine);
    let now = fx(d.design.totals[total::SPEED]);
    let room = free(&d.design) + space(&d.design.items[at]);
    // What the engine takes at its best speed.
    let full = fx(d.design.totals[total::CAPACITY]) * space(engine);
    let mut speed = mission_speed(engine, rules, style);
    if full > room {
        let most = Fixed::from_raw(best.raw().wrapping_mul(room.trunc())).checked_div(full);
        speed = speed.min(Fixed::from_int(most.map_or(0, Fixed::trunc)));
    }
    if speed <= now {
        return;
    }
    let Some(part) = engine_at(engine, speed) else {
        return;
    };
    let before = std::mem::replace(&mut d.design.items[at], part);
    recompute(&mut d.design);
    if !check(&d.design, catalog) {
        d.design.items[at] = before;
        recompute(&mut d.design);
    }
}

/// Whether a design carries a special part with a modifier of tag `want`.
fn special_in(d: &ShipDesign, want: Tag) -> bool {
    d.items.iter().any(|c| {
        matches!(&c.item, Item::Empty(s) | Item::Standard(s)
            if s.modifiers.iter().any(|m| m.target == want))
    })
}

/// [`smallest_design`] with a stealth part: the first hull from `hull` up
/// that holds the mission's part and one of `DefTgtRg`, the best that fits
/// beside it. `None` for armed missions and when no hull does.
fn stealthy_up(
    catalog: &Catalog,
    rules: &ShipMission,
    mission: u32,
    hull: usize,
    style: usize,
    owner: u8,
    designs: usize,
) -> Option<Draft> {
    let least = smallest_design(catalog, rules, mission, style, owner, designs)?.hull?;
    (hull.max(least)..catalog.hulls.len()).find_map(|h| {
        let mut d = smallest_design(catalog, rules, mission, style, owner, designs)?;
        d.set_hull(catalog, h);
        let room = free(&d.design);
        if !best_special(&mut d, catalog, room, "DefTgtRg", true) || !check(&d.design, catalog) {
            return None;
        }
        d.name(designs);
        Some(d)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(v: i64) -> ships::Fixed {
        ships::Fixed(v << 16)
    }

    fn base(category: &str, code: &str, cost: i64) -> ItemBase {
        ItemBase {
            category: tag(category),
            code: tag(code),
            value: n(cost),
            application: tag(&format!("TA{code}")),
            tech: tag(&format!("TB{code}")),
            number: 0,
        }
    }

    fn special(code: &str, space: i64, cost: i64) -> Component {
        Component {
            class: tag("ShpMItem"),
            item: Item::Empty(Standard {
                base: base("ShpMItem", code, cost),
                amount: n(space),
                count: 1,
                modifiers: Vec::new(),
            }),
        }
    }

    fn catalog() -> Catalog {
        Catalog {
            hulls: vec![Component {
                class: tag("ShipHull"),
                item: Item::HullSize {
                    base: base("ShipHull", "Hull01", 100),
                    value: n(50),
                    number: 2,
                },
            }],
            styles: vec![Component {
                class: tag("ShHulOpt"),
                item: Item::HullStyle {
                    base: base("ShHulOpt", "Systship", 1),
                    value: n(2),
                    flag: 0,
                },
            }],
            armors: vec![Component {
                class: tag("ArmorCls"),
                item: Item::ArmorClass {
                    base: base("ArmorCls", "Plate", 3),
                    values: [n(10), n(2)],
                },
            }],
            thicknesses: vec![Component {
                class: tag("ArmorThk"),
                item: Item::ArmorThickness {
                    base: base("ArmorThk", "Thin", 2),
                    values: [n(1), n(1), n(0)],
                },
            }],
            engines: vec![Component {
                class: tag("ShEngine"),
                item: Item::Engine {
                    standard: Standard {
                        base: base("ShEngine", "Engine", 5),
                        amount: ships::Fixed(1 << 14),
                        count: 1,
                        modifiers: Vec::new(),
                    },
                    values: [n(400), n(0), n(1)],
                },
            }],
            required: vec![Component {
                class: tag("ShipItem"),
                item: Item::Standard(Standard {
                    base: base("ShReqSys", "Bridge", 7),
                    amount: ships::Fixed(1 << 14),
                    count: 1,
                    modifiers: vec![TagModifier {
                        target: tag("UniSpace"),
                        value: ships::Fixed(1 << 14),
                        op: b'*',
                    }],
                }),
            }],
            limits: vec![
                (tag("ShEngine"), 0),
                (tag("ShipItem"), 3),
                (tag("ShReqSys"), 3),
                (tag("ShpMItem"), 2),
            ],
            ..Catalog::default()
        }
    }

    #[test]
    fn tags_are_right_aligned() {
        assert_eq!(&tag("Hull05").0, b"  Hull05");
        assert_eq!(&tag("UniSpace").0, b"UniSpace");
    }

    /// `0x5099a0`: armor not in the catalog drops out of the working copy.
    #[test]
    fn a_working_copy_leaves_out_unknown_armor() {
        let c = catalog();
        let mut made = Draft::new(&c, 3, 4);
        assert!(made.set_style(&c, 0) && made.set_hull(&c, 0));
        made.set_mission(0);
        assert_eq!(Draft::of_design(&c, &made.design), made);
        let half = ships::Fixed(1 << 15);
        made.set_frame(Component {
            class: tag("ArmorThk"),
            item: Item::ArmorThickness {
                base: base("ArmorThk", "Half", 1),
                values: [half, half, n(0)],
            },
        });
        assert_eq!(made.design.totals[total::ARMOR], n(5));
        let d = Draft::of_design(&c, &made.design).design;
        assert_eq!(d.totals[total::ARMOR], n(10));
        assert_eq!(d.totals[total::DEFLECTS], n(2));
        assert_eq!(d.items.len(), made.design.items.len());
        assert_eq!(d.armor_thickness, Tag::default());
        assert!(d.frame.iter().all(|c| c.class != tag("ArmorThk")));
    }

    #[test]
    fn a_new_design_adds_up() {
        let c = catalog();
        let mut d = Draft::new(&c, 3, 4);
        assert_eq!(d.design.name, "Untitled 5");
        assert_eq!(d.design.tail_bytes, [0, 3]);
        assert!(d.set_style(&c, 0) && d.set_hull(&c, 0));
        d.set_mission(7);
        // Systship: no warp drive needed. Capacity 50 x 2, the bridge a
        // quarter of it.
        let t = |d: &Draft, i| d.design.totals[i];
        assert_eq!(t(&d, total::CAPACITY), n(100));
        assert_eq!(t(&d, total::USED), n(25));
        // Cost: hull 100 x 1, armor 3 x 2, then the bridge's 7.
        assert_eq!(t(&d, total::COST), n(113));
        assert_eq!(t(&d, total::ARMOR), n(10));
        assert_eq!(d.design.tail_u32, 2);
        assert!(!check(&d.design, &c), "no engine yet");
        let engine = engine_at(&c.engines[0], Fixed::from_int(200)).unwrap();
        assert!(d.add(&c, engine));
        // Half the top speed: half the engine's quarter of the hull.
        assert_eq!(t(&d, total::USED), ships::Fixed(n(25).0 + n(25).0 / 2));
        assert_eq!(t(&d, total::SPEED), n(200));
        assert!(check(&d.design, &c));
        assert!(engine_at(&c.engines[0], Fixed::from_int(401)).is_none());
        // One engine at a time; required systems once; specials freely.
        let again = engine_at(&c.engines[0], Fixed::from_int(400)).unwrap();
        assert!(d.add(&c, again));
        assert!(!d.add(&c, c.required[0].clone()));
        assert!(d.add(&c, special("Pod", 10, 1)));
        assert!(d.add(&c, special("Pod", 10, 1)));
        let kinds: Vec<_> = d
            .design
            .items
            .iter()
            .map(|c| c.class.as_str().to_owned())
            .collect();
        assert_eq!(
            kinds,
            ["tShipEmt", "ShipItem", "ShEngine", "ShpMItem", "ShpMItem"]
        );
        // The empty space takes what is left: 100 - 25 - 25 - 20.
        let Item::Empty(s) = &d.design.items[0].item else {
            panic!()
        };
        assert_eq!(s.amount, n(30));
        d.name(4);
        assert_eq!(d.design.name, "SysLanTrn005");
    }

    fn mission(mandatory: &str, defense: i64, speed: i64) -> ShipMission {
        ShipMission {
            name: "Settle".into(),
            core: 1,
            escort: 0,
            picket: 0,
            mandatory: mandatory.into(),
            recommended: "UniSpace".into(),
            maximize: "UniSpace".into(),
            defense,
            speed,
        }
    }

    fn pod() -> Component {
        let mut p = special("Pod", 10, 4);
        if let Item::Empty(s) = &mut p.item {
            s.modifiers.push(TagModifier {
                target: tag("Colony"),
                value: n(1),
                op: b'+',
            });
        }
        p
    }

    #[test]
    fn colony_ships_fill_their_hull_with_pods() {
        let mut c = catalog();
        c.specials = vec![special("Lab", 5, 1), pod()];
        let rules = mission("Colony", 0, 60);
        let d = auto_design(&c, &rules, 8, None, None, 1, 0).unwrap();
        // A tenth of the top speed for the first style, then 60 percent:
        // 24, for 1.5 of the hull's 100 (a quarter at full speed).
        assert_eq!(d.design.totals[total::SPEED], n(24));
        // The bridge takes 25, so 73.5 is left: 7 pods of 10.
        let pods: Vec<_> = d
            .design
            .items
            .iter()
            .filter_map(|p| match &p.item {
                Item::Empty(s) if s.base.code == tag("Pod") => Some(s.count),
                _ => None,
            })
            .collect();
        assert_eq!(pods, [7]);
        assert_eq!(d.design.name, "SysLanCol001");
        assert!(check(&d.design, &c));
        // No part with the mission's tag: no design.
        assert!(auto_design(&c, &mission("Outpost", 0, 60), 9, None, None, 1, 0).is_none());
        // Armed missions are not ported yet.
        assert!(auto_design(&c, &mission("InfoWeap", 3, 100), 0, None, None, 1, 0).is_none());
    }

    /// The Stealth box: the part with the most `DefTgtRg` that fits goes in
    /// before the mission's; with none the design stops there.
    #[test]
    fn stealth_takes_the_best_part_that_fits_or_stops() {
        let ecm = |code: &str, space: i64, by: f64| {
            let mut p = special(code, space, 1);
            if let Item::Empty(s) = &mut p.item {
                s.modifiers.push(TagModifier {
                    target: tag("DefTgtRg"),
                    value: number(by),
                    op: b'*',
                });
            }
            p
        };
        let codes = |d: &Draft| -> Vec<String> {
            let specials = d.design.items.iter().filter_map(|p| match &p.item {
                Item::Empty(s) => Some(s.base.code.as_str().trim().to_owned()),
                _ => None,
            });
            specials.collect()
        };
        let mut c = catalog();
        c.specials = vec![ecm("EcmA", 5, 1.2), ecm("EcmB", 10, 1.5), pod()];
        // Too large for the hull, however good.
        c.specials.push(ecm("EcmC", 200, 3.0));
        let rules = mission("Colony", 0, 60);
        let stealthy = |c: &Catalog| person_design(c, &rules, 8, 0, 0, 1, 0, true);
        let plain_of = |c: &Catalog| person_design(c, &rules, 8, 0, 0, 1, 0, false);
        let got = codes(&stealthy(&c));
        assert!(got.iter().any(|g| g == "EcmB") && got.iter().any(|g| g == "Pod"));
        assert!(!got.iter().any(|g| g == "EcmA" || g == "EcmC"));
        // The computer's own has none.
        let plain = auto_design(&c, &rules, 8, Some(0), Some(0), 1, 0).unwrap();
        assert!(!codes(&plain).iter().any(|g| g.starts_with("Ecm")));
        // Nothing to hide it with: it has its pod all the same.
        c.specials = vec![pod()];
        let d = stealthy(&c);
        assert_eq!(d.design, plain_of(&c).design);
        assert!(codes(&d).iter().any(|g| g == "Pod"));
        assert_eq!(d.hull, Some(0));
        // Hidden, but with no part for the mission known: it stays hidden.
        c.specials = vec![ecm("EcmA", 5, 1.2)];
        assert!(codes(&stealthy(&c)).iter().any(|g| g == "EcmA"));
    }

    /// A design moved up a size runs its engine as fast as the room left
    /// allows, up to the mission's own speed.
    #[test]
    fn a_design_moved_up_goes_as_fast_as_it_can() {
        let mut c = catalog();
        let hull = |by: i64| {
            let mut h = catalog().hulls[0].clone();
            if let Item::HullSize { value, .. } = &mut h.item {
                *value = n(by);
            }
            h
        };
        c.hulls = vec![hull(50), hull(500)];
        // The first style's engines go at a tenth, so use a second.
        let mut style = c.styles[0].clone();
        if let Item::HullStyle { value, .. } = &mut style.item {
            *value = n(1);
        }
        c.styles.push(style);
        c.specials = vec![pod()];
        let rules = mission("Colony", 0, 60);
        let mut made = |size: i64| {
            if let Item::Empty(s) = &mut c.specials[0].item {
                s.amount = n(size);
            }
            let d = person_design(&c, &rules, 8, 0, 1, 1, 0, false);
            assert!(check(&d.design, &c));
            assert_eq!(d.hull, Some(1));
            d.design.totals[total::SPEED]
        };
        // Room for the mission's 60 percent of 400.
        assert_eq!(made(100), n(240));
        // The bridge takes 125 of 500 and the pod 360: 15 are left, of the
        // 125 the engine takes at its best.
        assert_eq!(made(360), n(48));
    }

    #[test]
    fn the_smallest_hull_that_holds_the_pod() {
        let mut c = catalog();
        c.specials = vec![pod()];
        let mut big = c.hulls[0].clone();
        if let Item::HullSize { value, base, .. } = &mut big.item {
            *value = n(500);
            base.code = tag("Hull02");
        }
        c.hulls.push(big);
        let rules = mission("Colony", 0, 60);
        // The bridge (a quarter) and a tenth of the engine's quarter leave
        // 72.5 percent: the pod needs a hull over 13.8.
        let d = smallest_design(&c, &rules, 8, 0, 1, 2).unwrap();
        assert_eq!(d.hull, Some(0));
        assert_eq!(d.design.name, "SysLanCol003");
        // Too big a pod for every hull.
        if let Item::Empty(s) = &mut c.specials[0].item {
            s.amount = n(400);
        }
        assert!(smallest_design(&c, &rules, 8, 0, 1, 2).is_none());
        if let Item::Empty(s) = &mut c.specials[0].item {
            s.amount = n(300);
        }
        assert_eq!(
            smallest_design(&c, &rules, 8, 0, 1, 2).unwrap().hull,
            Some(1)
        );
    }

    fn factors<const N: usize>(pairs: &[(usize, f64)]) -> [ships::Fixed; N] {
        let mut v = [n(1); N];
        for &(i, x) in pairs {
            v[i] = number(x);
        }
        v
    }

    #[test]
    fn beam_ships_take_the_best_weapon_that_fits() {
        let mut c = catalog();
        c.weapons = vec![Component {
            class: tag("ShWepSys"),
            item: Item::Weapon(Box::new(ships::Weapon {
                standard: Standard {
                    base: base("ShWepSys", "Laser", 5),
                    amount: n(10),
                    count: 1,
                    modifiers: Vec::new(),
                },
                kind: 0,
                values: [
                    n(1),
                    n(10),
                    n(20),
                    n(5),
                    n(1),
                    n(10),
                    n(20),
                    n(0),
                    n(1),
                    n(1),
                ],
                mode: 1,
                value2: number(2.5),
                mount: Tag::default(),
                tag2: Tag::default(),
                modifications: Vec::new(),
            })),
        }];
        let mount = |code: &str, pairs: &[(usize, f64)]| Component {
            class: tag("WpnMntOp"),
            item: Item::MountOption {
                base: base("WpnMntOp", code, 1),
                values: factors(pairs),
            },
        };
        // Point defense: half the space, damage and fire delay. Heavy:
        // twice the space and damage.
        c.mounts = vec![
            mount("PtDef", &[(0, 0.5), (4, 0.5), (9, 0.5)]),
            mount("Heavy", &[(0, 2.0), (4, 2.0)]),
        ];
        c.weapon_mods = vec![Component {
            class: tag("ShWepMod"),
            item: Item::Modification {
                base: base("ShWepMod", "Mini", 1),
                value: number(0.8),
                number: 0,
                values: Box::new(factors(&[(10, 0.0)])),
            },
        }];
        let rules = mission("InfoWeap", 0, 100);
        let mut r = rules.clone();
        r.maximize = "NearDamg".into();
        let d = auto_design(&c, &r, 1, None, None, 1, 0).unwrap();
        let weapons: Vec<_> = d
            .design
            .items
            .iter()
            .filter_map(|p| match &p.item {
                Item::Weapon(w) => Some((
                    w.mount.as_str().to_owned(),
                    w.standard.count,
                    w.modifications.len(),
                )),
                _ => None,
            })
            .collect();
        // 72.5 is free after the bridge and the engine; eight tenths is 58.
        // Heavy and miniaturized lasers take 16 each: three. The rest,
        // 24.5, takes six point defense lasers of 4, put in first.
        assert_eq!(
            weapons,
            [("TAPtDef".into(), 6, 1), ("TAHeavy".into(), 3, 1)]
        );
        assert!(check(&d.design, &c));
        // Nothing that fits: no design.
        let mut tiny = c.clone();
        if let Item::Weapon(w) = &mut tiny.weapons[0].item {
            w.standard.amount = n(500);
        }
        assert!(auto_design(&tiny, &r, 1, None, None, 1, 0).is_none());
    }

    #[test]
    fn missiles_put_their_warhead_in_their_chassis() {
        let mut wv = [n(1); 14];
        wv[0] = n(6);
        wv[4] = n(50);
        wv[5] = n(50);
        wv[11] = n(0);
        wv[13] = n(45);
        let warhead = Component {
            class: tag("Warheads"),
            item: Item::Warhead(Box::new(ships::Warhead {
                base: base("Warheads", "Head", 10),
                kind: 0,
                values: wv,
                tags: Vec::new(),
            })),
        };
        let chassis = Component {
            class: tag("MslChass"),
            item: Item::MissileChassis(Box::new(ships::MissileChassis {
                base: base("MslChass", "Rocket", 3),
                values: [n(2), n(2), n(1), number(0.5)],
                number: 0,
                warhead: match &warhead.item {
                    Item::Warhead(h) => *h.clone(),
                    _ => unreachable!(),
                },
                more_values: [n(0); 6],
                tags: Vec::new(),
            })),
        };
        let option = Component {
            class: tag("MslChOpt"),
            item: Item::ChassisOption {
                base: base("MslChOpt", "Armor", 5),
                value: n(1),
                modifiers: vec![TagModifier {
                    target: tag("ArmorVal"),
                    value: number(0.5),
                    op: b'*',
                }],
            },
        };
        let c = catalog();
        let m = missile(&warhead, &chassis, &[], &[&option], c.armors.first(), None).unwrap();
        // Twice the warhead's space and near damage, half its delay; the
        // chassis costs 3 times the warhead's 10, plus the option's 5; the
        // option's half armor times the plate's 10.
        assert_eq!(m.values[0], n(12));
        assert_eq!(m.warhead.values[4], n(100));
        assert_eq!(m.warhead.values[5], n(50));
        assert_eq!(m.warhead.values[13], number(22.5));
        assert_eq!(m.base.value, n(35));
        assert_eq!(m.more_values[0], n(5));
        assert_eq!(m.tags, [tag("TAArmor")]);
        let Item::MissileRack {
            standard,
            number: per,
            ..
        } = rack(&m, 5, 2).item
        else {
            panic!()
        };
        // A rack of five takes room for six and costs five missiles.
        assert_eq!((standard.amount, standard.base.value), (n(72), n(175)));
        assert_eq!((standard.count, per), (2, 5));
        assert_eq!(standard.base.application, tag("TAHead"));
    }

    #[test]
    fn fighters_put_their_weapon_in_their_chassis() {
        let mut wv = [n(1); 14];
        wv[0] = n(8);
        wv[4] = n(20);
        wv[11] = n(0);
        wv[13] = number(2.5);
        let weapon = Component {
            class: tag("FtrWeapn"),
            item: Item::Warhead(Box::new(ships::Warhead {
                base: base("FtrWeapn", "Laser", 6),
                kind: 0,
                values: wv,
                tags: Vec::new(),
            })),
        };
        let chassis = Component {
            class: tag("FtrChass"),
            item: Item::FighterChassis(Box::new(ships::FighterChassis {
                standard: Standard {
                    base: base("FtrChass", "Fighter", 2),
                    amount: number(1.5),
                    count: 0,
                    modifiers: Vec::new(),
                },
                values: [n(2), n(1), n(1)],
                number: 0,
                weapon: blank_warhead(),
                more_values: [n(0); 6],
                tags: Vec::new(),
            })),
        };
        let mut mv = [n(1); 13];
        mv[11] = n(2);
        let pod = Component {
            class: tag("FtrWpMod"),
            item: Item::Modification {
                base: base("FtrWpMod", "Pod", 2),
                value: n(2),
                number: 0,
                values: Box::new(mv),
            },
        };
        let f = fighter(&weapon, &chassis, &[&pod], &[], None, None, 4).unwrap();
        let Item::FighterChassis(f) = f.item else {
            panic!()
        };
        // The pod doubles the weapon's space, cost and shots; the chassis
        // takes half as much again, twice the weapon's cost, and doubles
        // its near damage.
        assert_eq!(f.weapon.values[0], n(16));
        assert_eq!(f.weapon.values[12], n(2));
        assert_eq!(f.weapon.values[4], n(40));
        assert_eq!(f.weapon.tags, [tag("TAPod")]);
        assert_eq!((f.standard.amount, f.standard.base.value), (n(24), n(24)));
        assert_eq!(f.standard.count, 4);
    }

    #[test]
    fn learned_parts_mark_missions_once() {
        let g = |c| refit_group(c).unwrap();
        assert_eq!(refit_group("Achieve"), None);
        // Missile parts mark 5 then 3; beam parts then add 0 to 2 only.
        assert_eq!(
            refit_missions(&[g("Warheads"), g("ShWepSys")]),
            [5, 3, 0, 1, 2]
        );
        assert_eq!(
            refit_missions(&[g("ArmorCls"), g("FtrChass")]),
            [0, 1, 2, 3, 4, 5]
        );
    }

    #[test]
    fn missions_take_their_share_of_the_hulls() {
        // With hulls up to row 6: the top third for long range, the top
        // half for short range, the largest for planet destroyers, a
        // quarter to a half for transports.
        assert_eq!(hull_rows(0, 6), Some((4, 5)));
        assert_eq!(hull_rows(1, 6), Some((2, 5)));
        assert_eq!(hull_rows(2, 6), Some((5, 5)));
        assert_eq!(hull_rows(7, 6), Some((1, 2)));
        assert_eq!(hull_rows(7, 5), Some((1, 2)));
        assert_eq!(hull_rows(8, 6), None);
    }

    #[test]
    fn shields_combine_with_their_size() {
        let tech = Component {
            class: tag("ShldTech"),
            item: Item::Shield {
                standard: Standard {
                    base: base("ShldTech", "Shield", 100),
                    amount: ships::Fixed(1 << 15),
                    count: 1,
                    modifiers: Vec::new(),
                },
                values: [n(1), n(40), n(8)],
                tag: Tag::default(),
                value: n(1),
            },
        };
        let size = Component {
            class: tag("ShdGenSz"),
            item: Item::ShieldSize {
                standard: Standard {
                    base: base("ShdGenSz", "Large", 2),
                    amount: ships::Fixed(1 << 14),
                    count: 1,
                    modifiers: Vec::new(),
                },
                values: [n(3), ships::Fixed(1 << 15)],
            },
        };
        let s = shield_of(&tech, &size, Fixed::from_int(80)).unwrap();
        let Item::Shield {
            standard,
            values,
            tag: t,
            value,
        } = s.item
        else {
            panic!()
        };
        assert_eq!(standard.base.value, n(200));
        assert_eq!(value, ships::Fixed(1 << 13));
        assert_eq!(standard.amount, n(10));
        assert_eq!(values, [n(1), n(120), n(4)]);
        assert_eq!(t, tag("TALarge"));
    }

    fn head(class: &str, code: &str, kind: u32, space: f64) -> Component {
        let mut values = [n(1); 14];
        values[0] = number(space);
        values[4] = n(14);
        values[13] = n(45);
        Component {
            class: tag(class),
            item: Item::Warhead(Box::new(ships::Warhead {
                base: base(class, code, 5),
                kind,
                values,
                tags: Vec::new(),
            })),
        }
    }

    fn modification(class: &str, code: &str, kind: u32) -> Component {
        Component {
            class: tag(class),
            item: Item::Modification {
                base: base(class, code, 2),
                value: n(2),
                number: kind,
                values: Box::new([n(1); 13]),
            },
        }
    }

    fn option(class: &str, code: &str) -> Component {
        Component {
            class: tag(class),
            item: Item::ChassisOption {
                base: base(class, code, 5),
                value: n(1),
                modifiers: Vec::new(),
            },
        }
    }

    /// A catalog with two of everything the panels list, all invented.
    fn stocked() -> Catalog {
        let mut c = catalog();
        let weapon = |code: &str, kind| Component {
            class: tag("ShWepSys"),
            item: Item::Weapon(Box::new(ships::Weapon {
                standard: Standard {
                    base: base("ShWepSys", code, 5),
                    amount: n(8),
                    count: 1,
                    modifiers: Vec::new(),
                },
                kind,
                values: [n(1); 10],
                mode: 1,
                value2: n(2),
                mount: Tag::default(),
                tag2: Tag::default(),
                modifications: Vec::new(),
            })),
        };
        c.weapons = vec![weapon("Lamp", 0), weapon("Torch", 1)];
        c.mounts = ["Small", "Big"]
            .iter()
            .zip([1.0, 2.0])
            .map(|(code, by)| Component {
                class: tag("WpnMntOp"),
                item: Item::MountOption {
                    base: base("WpnMntOp", code, 1),
                    values: factors(&[(0, by)]),
                },
            })
            .collect();
        c.weapon_mods = vec![
            modification("ShWepMod", "Other", 1),
            modification("ShWepMod", "Wide", 0),
        ];
        c.warheads = vec![
            head("Warheads", "Pip", 0, 3.0),
            head("Warheads", "Pop", 1, 5.0),
        ];
        c.warhead_mods = vec![
            modification("WarhdMod", "Fat", 1),
            modification("WarhdMod", "Hot", 0),
        ];
        let Item::Warhead(blank) = c.warheads[0].item.clone() else {
            panic!()
        };
        c.chassis = vec![Component {
            class: tag("MslChass"),
            item: Item::MissileChassis(Box::new(ships::MissileChassis {
                base: base("MslChass", "Tube", 3),
                values: [number(0.5), n(1), n(1), number(0.1)],
                number: 0,
                warhead: *blank.clone(),
                more_values: [n(0); 6],
                tags: Vec::new(),
            })),
        }];
        c.chassis_options = vec![option("MslChOpt", "Skin"), option("MslChOpt", "Fins")];
        c.fighter_weapons = vec![head("FtrWeapn", "Gun", 0, 6.0)];
        c.fighter_mods = vec![modification("FtrWpMod", "Twin", 0)];
        c.fighter_options = vec![option("FtrChOpt", "Tail")];
        c.fighter_chassis = vec![Component {
            class: tag("FtrChass"),
            item: Item::FighterChassis(Box::new(ships::FighterChassis {
                standard: Standard {
                    base: base("FtrChass", "Dart", 2),
                    amount: number(1.5),
                    count: 0,
                    modifiers: Vec::new(),
                },
                values: [n(1); 3],
                number: 0,
                weapon: *blank,
                more_values: [n(0); 6],
                tags: Vec::new(),
            })),
        }];
        c.limits.extend([
            (tag("ShldTech"), 1),
            (tag("ShipWarp"), 1),
            (tag("ShWepSys"), 2),
        ]);
        c
    }

    fn started(c: &Catalog) -> Draft {
        let mut d = Draft::new(c, 1, 0);
        assert!(d.set_style(c, 0) && d.set_hull(c, 0));
        d
    }

    fn spaces(p: &Component) -> ships::Fixed {
        match &p.item {
            Item::Weapon(w) => w.standard.amount,
            Item::MissileRack { standard, .. }
            | Item::Engine { standard, .. }
            | Item::Warp { standard, .. } => standard.amount,
            Item::FighterChassis(f) => f.standard.amount,
            _ => panic!(),
        }
    }

    #[test]
    fn required_systems_come_last_listed_first() {
        let mut c = catalog();
        let mut quarters = c.required[0].clone();
        if let Item::Standard(s) = &mut quarters.item {
            s.base = base("ShReqSys", "Quarters", 1);
        }
        c.required.push(quarters);
        let d = Draft::new(&c, 1, 0);
        let codes: Vec<_> = d.design.items[1..]
            .iter()
            .filter_map(|p| base_of(&p.item).map(|b| b.code))
            .collect();
        assert_eq!(codes, [tag("Quarters"), tag("Bridge")]);
    }

    #[test]
    fn a_weapon_goes_in_by_hand_with_its_mount_and_mods() {
        let c = stocked();
        let mut d = started(&c);
        // Only the modification of its kind is listed.
        assert_eq!(c.weapon_mods_for(0), [1]);
        assert_eq!(c.weapon_mods_for(9), Vec::<usize>::new());
        let part = HandPart::Weapon {
            weapon: 0,
            mount: 1,
            mods: vec![1],
            count: 3,
        };
        assert!(add_by_hand(&mut d, &c, &part));
        let Item::Weapon(w) = &d.design.items[1].item else {
            panic!("not at place 1")
        };
        assert_eq!((w.standard.count, w.mount), (3, tag("TABig")));
        assert_eq!(w.modifications, [tag("TAWide")]);
        // Twice for the mount, twice for the modification.
        assert_eq!(w.standard.amount, n(32));
        // The figures are for one of them.
        let one = part.one(&c).unwrap();
        assert_eq!((count_of(&one), spaces(&one)), (1, n(32)));
        // 25 + 96 of 100: too much, and it goes in all the same; again
        // makes a second line.
        assert!(d.design.totals[total::USED] > d.design.totals[total::CAPACITY]);
        assert!(add_by_hand(&mut d, &c, &part));
        assert_eq!(d.design.items.len(), 4);
        assert!(!check(&d.design, &c));
        let gone = HandPart::Weapon {
            weapon: 7,
            mount: 0,
            mods: Vec::new(),
            count: 1,
        };
        assert!(!add_by_hand(&mut d, &c, &gone));
    }

    #[test]
    fn a_missile_rack_goes_in_by_hand() {
        let c = stocked();
        let mut d = started(&c);
        assert_eq!(c.warhead_mods_for(0), [1]);
        let part = HandPart::Rack {
            warhead: 0,
            chassis: 0,
            mods: vec![1],
            options: vec![0],
            per_rack: 4,
            racks: 2,
        };
        assert!(add_by_hand(&mut d, &c, &part));
        let Item::MissileRack {
            standard,
            number: per_rack,
            chassis,
        } = &d.design.items[1].item
        else {
            panic!()
        };
        assert_eq!((*per_rack, standard.count), (4, 2));
        assert_eq!(chassis.tags, [tag("TASkin")]);
        assert_eq!(chassis.warhead.tags, [tag("TAHot")]);
        // It bombards as one rack, and only while it has missiles left: a rack
        // fired empty in a battle adds nothing (`0x525c70`).
        let made = crate::fleet::Design::from_data(&d.design, &[]);
        let near = crate::combat::Weapon::from_warhead(&chassis.warhead).near_damage;
        assert!(near > Fixed::ZERO);
        assert_eq!((made.bombard, made.combat.racks.len()), (near, 2));
        assert_eq!(made.emptied(&[4, 4]), Fixed::ZERO);
        assert_eq!(made.emptied(&[1, 1]), Fixed::ZERO);
        assert_eq!(made.emptied(&[0, 0]), near);
        // A missile takes 3, doubled by the modification, halved by the
        // chassis; a rack of four has room for five.
        assert_eq!(standard.amount, n(15));
        let one = part.one(&c).unwrap();
        assert_eq!((count_of(&one), spaces(&one)), (1, n(3)));
    }

    #[test]
    fn fighters_go_in_by_hand() {
        let c = stocked();
        let mut d = started(&c);
        assert_eq!(c.fighter_mods_for(0), [0]);
        let part = HandPart::Fighter {
            weapon: 0,
            chassis: 0,
            mods: Vec::new(),
            options: vec![0],
            count: 5,
        };
        assert!(add_by_hand(&mut d, &c, &part));
        let Item::FighterChassis(f) = &d.design.items[1].item else {
            panic!()
        };
        assert_eq!((f.standard.count, f.standard.amount), (5, n(9)));
        assert_eq!(f.tags, [tag("TATail")]);
        assert_eq!(count_of(&part.one(&c).unwrap()), 1);
    }

    #[test]
    fn an_engine_goes_in_by_hand_at_its_speed() {
        let c = stocked();
        let mut d = started(&c);
        assert_eq!(best_speed(&c.engines[0]), 400);
        let at = |speed| HandPart::Engine {
            engine: 0,
            speed: Fixed::from_int(speed),
        };
        assert!(add_by_hand(&mut d, &c, &at(100)));
        assert!(add_by_hand(&mut d, &c, &at(200)));
        // The second took the first's place, last in the list.
        assert_eq!(d.design.items.len(), 3);
        assert_eq!(d.design.totals[total::SPEED], n(200));
        assert!(!add_by_hand(&mut d, &c, &at(401)));
        // The figures are the engine's as listed.
        assert_eq!(at(100).one(&c).as_ref(), c.engines.first());
    }

    #[test]
    fn a_warp_drive_goes_in_by_hand() {
        let mut c = stocked();
        c.warps = vec![Component {
            class: tag("ShipWarp"),
            item: Item::Warp {
                standard: Standard {
                    base: base("ShipWarp", "Hop", 9),
                    amount: number(0.125),
                    count: 1,
                    modifiers: vec![TagModifier {
                        target: tag("UniSpace"),
                        value: number(0.125),
                        op: b'*',
                    }],
                },
                value: n(6),
            },
        }];
        let mut d = started(&c);
        assert_eq!(best_speed(&c.warps[0]), 6);
        assert!(add_by_hand(&mut d, &c, &HandPart::Warp { warp: 0 }));
        assert!(add_by_hand(&mut d, &c, &HandPart::Warp { warp: 0 }));
        assert_eq!(d.design.items.len(), 3);
        assert_eq!(d.design.totals[total::WARP], n(6));
        // An eighth of the hull's 100.
        assert_eq!(spaces(&d.design.items[2]), number(12.5));
    }

    #[test]
    fn defense_goes_in_by_hand_and_follows_the_hull() {
        let mut c = stocked();
        let mut plate = c.armors[0].clone();
        if let Item::ArmorClass { base: b, .. } = &mut plate.item {
            *b = base("ArmorCls", "Slab", 4);
        }
        c.armors.push(plate);
        c.shields = vec![Component {
            class: tag("ShldTech"),
            item: Item::Shield {
                standard: Standard {
                    base: base("ShldTech", "Veil", 10),
                    amount: number(0.5),
                    count: 1,
                    modifiers: Vec::new(),
                },
                values: [n(1); 3],
                tag: Tag::default(),
                value: n(1),
            },
        }];
        c.shield_sizes = vec![Component {
            class: tag("ShdGenSz"),
            item: Item::ShieldSize {
                standard: Standard {
                    base: base("ShdGenSz", "Mid", 1),
                    amount: number(0.5),
                    count: 1,
                    modifiers: Vec::new(),
                },
                values: [n(1); 2],
            },
        }];
        let mut d = started(&c);
        let with = |shield| HandPart::Defense {
            armor: 1,
            thickness: 0,
            shield,
        };
        assert!(add_by_hand(&mut d, &c, &with(Some((0, 0)))));
        assert_eq!(d.design.armor_class, tag("TASlab"));
        let shield = |d: &Draft| {
            d.design.items.iter().find_map(|p| match &p.item {
                Item::Shield { standard, .. } => Some(standard.amount),
                _ => None,
            })
        };
        assert_eq!(shield(&d), Some(n(25)));
        // Without a shield the design's own stays in.
        assert!(add_by_hand(&mut d, &c, &with(None)));
        assert_eq!(shield(&d), Some(n(25)));
        // A hull twice the size: the shield takes its share of it.
        let mut big = c.hulls[0].clone();
        if let Item::HullSize { value, .. } = &mut big.item {
            *value = ships::Fixed(value.0 * 2);
        }
        c.hulls.push(big);
        assert!(d.set_hull(&c, 1));
        assert_eq!(shield(&d), Some(n(50)));
    }

    #[test]
    fn a_special_goes_in_by_hand() {
        let mut c = stocked();
        c.specials = vec![special("Lab", 5, 1)];
        let mut d = started(&c);
        let lab = HandPart::Special { special: 0 };
        assert!(add_by_hand(&mut d, &c, &lab) && add_by_hand(&mut d, &c, &lab));
        assert_eq!(d.design.items.len(), 4);
        assert!(lab.one(&c).is_none());
    }

    #[test]
    fn a_loaded_saves_names_tell_its_design_count() {
        let count = |names: &[&str]| design_count(names.iter().copied());
        assert_eq!(count(&[]), 0);
        assert_eq!(count(&["Scout", "Raider900"]), 2);
        let held = ["StrFriLR003", "OrbBcrCar465", "Mine", "SysCorOut46x"];
        assert_eq!(count(&held), 465);
    }
}
