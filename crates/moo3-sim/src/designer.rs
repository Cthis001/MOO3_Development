//! The ship designer: what a design adds up to.
//!
//! A design is kept in the original's own form, [`moo3_data::ShipDesign`],
//! the `.shp` layout the game saves and sends with order 54 (`AddDesign`).
//! [`recompute`] is the designer's `0x49eaf0`: it works out the space each
//! part takes and the design's nine totals from its parts, the way every
//! change in the original's designer does. Notes in
//! `docs/reverse-engineering/ship-designer.md`.

use moo3_core::Fixed;
use moo3_data::ships::{self, Item, ShipDesign, Standard};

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
    for c in &d.frame {
        match &c.item {
            // 0x49ff60, 0x4a00f0.
            Item::HullSize { base, value, .. } => {
                t[total::CAPACITY] = t[total::CAPACITY] * fx(*value);
                t[total::HULL_COST] = t[total::HULL_COST] * fx(base.value);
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
    d.tail_flags[0] = u8::from(needs_warp);
    d.tail_flags[1] = u8::from(has_warp);
}
