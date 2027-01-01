//! Research in the fields of study: how an empire's research points are
//! split across the schools and fields, and how a field climbs its levels.
//!
//! See `docs/reverse-engineering/research.md`. The original keeps this in
//! the research manager (`+0x410[empire]`): a slider and an allocation for
//! each school (`0x55c930`), the same for each field (`0x55c350`), and each
//! turn (`0x55cf00`) the points flow into the fields up to their
//! allocation. The application projects (`crate::projects`) run beside
//! them at their own rate.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x55b580: Opens a school's fields.
// - 0x55d250: The research total subtracted at the start (slider reset).
// - 0x55b510: Level cost, field points, or a school's share of a field.
// - 0x55d310: Level cost, field points, or a school's share of a field.
// - 0x560e30: Level cost, field points, or a school's share of a field.

use moo3_core::{Fixed, GameRng, StableHash, StateHasher};
use moo3_data::rules::research::ResearchTables;
use moo3_data::rules::tech::TechTree;
use moo3_data::rules::ModifierScale;

use crate::projects::{App, AppRule, Requirement};

/// Slider total for a set of schools or fields (`0x58c500(100)`).
const SLIDER_TOTAL: u8 = 100;

/// A level a new field starts at (`0x55b6a0` sets `+0x10` to 1).
const START_LEVEL: u8 = 1;

/// A school of study (`TechSchools`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchoolRule {
    /// `Type_ID`, e.g. `EN`.
    pub id: String,
}

/// A field of study (`TechFields`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldRule {
    /// `Type_ID`, e.g. `Const`.
    pub id: String,
    /// Index into [`ResearchRules::schools`], or `None` when the field names
    /// a school that does not exist (it then never gets points).
    pub school: Option<usize>,
    /// `Research_Cost_Multiplier`.
    pub multiplier: Fixed,
    /// `Research_Cost_Exponent_Base`.
    pub base: Fixed,
}

impl FieldRule {
    /// Whether empires have the field: none has the Antaran one in any of
    /// the original's saves, so averages and sums over an empire's fields
    /// leave it out, and no points go to it ([`ResearchRules::opens`]).
    pub fn held(&self) -> bool {
        self.id.trim() != "Antar"
    }
}

/// Schools and fields in the order the original keeps them: its maps are
/// keyed by the id right-aligned in 8 bytes and compare its last letter
/// first (`0x45bf70`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResearchRules {
    pub schools: Vec<SchoolRule>,
    pub fields: Vec<FieldRule>,
    /// Technologies, in the same map order.
    pub applications: Vec<AppRule>,
    /// `Research.txt`: project costs, shares and overruns.
    pub tables: ResearchTables,
    /// Tags where a lower `=` value is better (`Modifiers.txt`).
    pub lower_better: std::collections::BTreeSet<crate::modifiers::Tag>,
    /// Each tag's `UpOrDown` sign and `Scale Factor` (`Modifiers.txt`),
    /// which the planet governor prices buildings with.
    pub scales: std::collections::BTreeMap<crate::modifiers::Tag, (char, Fixed)>,
    /// What the planet governor's goals start at, by war footing
    /// (`Modifiers.txt`; [`crate::governor::Goals::start`]).
    pub priorities: std::collections::BTreeMap<crate::modifiers::Tag, [i64; 5]>,
    /// The Antaran field is open to every empire and shares the Energy
    /// school's points ([`crate::PastRules::antaran_field_opens`]).
    pub antaran_opens: bool,
    /// The technologies' map keys, side by side for looking them up.
    pub keys: AppKeys,
}

/// Every technology's [`map_key`] as a number that sorts the same way,
/// worked out at the first look-up. A turn asks for a building's
/// technology many thousands of times. It is no rule of its own, so any
/// two are equal.
#[derive(Debug, Clone, Default)]
pub struct AppKeys(std::sync::OnceLock<Vec<u64>>);

impl PartialEq for AppKeys {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for AppKeys {}

/// The last value a technology's own tags give `tag` (`0x664a70` walks
/// them and keeps the last).
fn own_value(a: &moo3_data::rules::tech::TechApplication, tag: &str) -> Option<Fixed> {
    a.values
        .iter()
        .rev()
        .filter(|m| m.tag.trim() == tag)
        .find_map(crate::modifiers::Entry::from_data)
        .map(|e| e.value)
}

/// The weapon a weapon technology is, or a weapon modification changes
/// (`0x55a720`): its first `InfoWeap` value, unless that is -1.
fn own_weapon(a: &moo3_data::rules::tech::TechApplication) -> Option<Fixed> {
    if !matches!(a.class.trim(), "ShWepSys" | "ShWepMod") {
        return None;
    }
    let first = a.values.iter().find(|m| m.tag.trim() == "InfoWeap")?;
    match first.value {
        moo3_data::modifier::Value::Number(v) => {
            Some(crate::modifiers::fixed_from_f64(v)).filter(|&v| v != -Fixed::ONE)
        }
        _ => None,
    }
}

/// The rows of the ground equipment tables a technology gives (the end of
/// `0x55ec90`): its `InfoGd..` values, rounded. The original reads them for
/// any class but `Achieve`.
fn own_gear(a: &moo3_data::rules::tech::TechApplication) -> crate::ground::Gear {
    if a.class.trim() == "Achieve" {
        return crate::ground::Gear::default();
    }
    let best = |tag: &str| {
        let rows = a.values.iter().filter(|m| m.tag.trim() == tag);
        rows.filter_map(|m| match m.value {
            moo3_data::modifier::Value::Number(v) => {
                usize::try_from(crate::modifiers::fixed_from_f64(v).round()).ok()
            }
            _ => None,
        })
        .max()
        .unwrap_or(0)
    };
    crate::ground::Gear {
        armor_level: best("InfoGdAL"),
        armor_material: best("InfoGdAM"),
        shield: best("InfoGdSh"),
        weapon: best("InfoGdWp"),
    }
}

/// What sorts ids as the original's maps do (`0x45bf70`, `0x45bff0`): their
/// first eight letters sit right-aligned in eight bytes, which compare as
/// one little-endian number, so from the last letter back.
pub fn map_key(id: &str) -> [u8; 8] {
    let b = id.as_bytes();
    let b = &b[..b.len().min(8)];
    let mut key = [b' '; 8];
    for (to, from) in key.iter_mut().zip(b.iter().rev()) {
        *to = *from;
    }
    key
}

impl ResearchRules {
    /// The schools in the original's map order (EB, MC, EN, BS, PS, SS): the
    /// order its screen lists them in, and its sliders give and take in.
    pub fn school_order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.schools.len()).collect();
        order.sort_by_key(|&k| map_key(&self.schools[k].id));
        order
    }

    /// The technology whose [`map_key`] is `key`.
    pub(crate) fn application(&self, key: [u8; 8]) -> Option<&AppRule> {
        let apps = &self.applications;
        let keys = self.keys.0.get_or_init(|| {
            let keys = apps.iter().map(|a| u64::from_be_bytes(map_key(&a.id)));
            keys.collect()
        });
        if keys.len() != apps.len() {
            // The technologies were changed since.
            let i = apps.binary_search_by_key(&key, |a| map_key(&a.id)).ok()?;
            return apps.get(i);
        }
        apps.get(keys.binary_search(&u64::from_be_bytes(key)).ok()?)
    }

    pub fn new(tree: &TechTree, tables: &ResearchTables, scale: &ModifierScale) -> Self {
        let mut schools: Vec<SchoolRule> = tree
            .schools
            .iter()
            .map(|s| SchoolRule {
                id: s.type_id.clone(),
            })
            .collect();
        schools.sort_by_key(|s| map_key(&s.id));
        schools.dedup_by(|a, b| map_key(&a.id) == map_key(&b.id));
        let mut fields: Vec<FieldRule> = tree
            .fields
            .iter()
            .map(|f| FieldRule {
                id: f.type_id.clone(),
                school: schools
                    .iter()
                    .position(|s| map_key(&s.id) == map_key(&f.school)),
                multiplier: f.cost_multiplier,
                base: f.cost_base,
            })
            .collect();
        fields.sort_by_key(|f| map_key(&f.id));
        fields.dedup_by(|a, b| map_key(&a.id) == map_key(&b.id));
        let mut applications: Vec<AppRule> = tree
            .applications
            .iter()
            .map(|a| AppRule {
                id: a.type_id.clone(),
                class: a.class.trim().to_owned(),
                keep: a.sort_tags.iter().any(|t| t == "KEEPTHIS"),
                hidden: a.sort_tags.iter().any(|t| t == "HIDETHIS"),
                antaran_x: matches!(
                    a.type_id.as_str(),
                    "AntarX01" | "AntarX02" | "AntarX03" | "AntarX04" | "AntarX05"
                ),
                requires: a
                    .requires
                    .iter()
                    .map(|r| Requirement {
                        field: fields
                            .iter()
                            .position(|f| map_key(&f.id) == map_key(&r.field)),
                        antaran: r.field == "Antar",
                        level: u8::try_from(r.level).unwrap_or(u8::MAX),
                    })
                    .collect(),
                effects: if a.class.trim() == "Achieve" {
                    a.values
                        .iter()
                        .filter(|m| {
                            !matches!(
                                m.tag.trim(),
                                "Cost"
                                    | "MinTurn"
                                    | "Employee"
                                    | "CollatSz"
                                    | "CollatDs"
                                    | "CollatCl"
                            )
                        })
                        .filter_map(crate::modifiers::Entry::from_data)
                        .collect()
                } else {
                    a.global_modifiers
                        .iter()
                        .filter_map(crate::modifiers::Entry::from_data)
                        .collect()
                },
                values: a
                    .values
                    .iter()
                    .filter_map(crate::modifiers::Entry::from_data)
                    .collect(),
                gear: own_gear(a),
                named: Vec::new(),
                weapon: own_weapon(a),
                building: crate::planet_buildings::BuildingRule::new(&a.sort_tags, &a.values),
                cost: own_value(a, "Cost"),
                min_turns: own_value(a, "MinTurn"),
                hull_bld: a
                    .values
                    .iter()
                    .filter(|m| m.tag.trim() == "Hull_Bld")
                    .filter_map(crate::modifiers::Entry::from_data)
                    .filter(|e| e.op == crate::modifiers::Combine::Add && e.value > Fixed::ZERO)
                    .map(|e| e.value.round())
                    .sum(),
            })
            .collect();
        applications.sort_by_key(|a| map_key(&a.id));
        applications.dedup_by(|a, b| map_key(&a.id) == map_key(&b.id));
        Self {
            antaran_opens: false,
            keys: AppKeys::default(),
            schools,
            fields,
            applications,
            tables: tables.clone(),
            lower_better: scale
                .lower_better
                .iter()
                .map(|t| crate::modifiers::Tag::new(t))
                .collect(),
            scales: scale
                .scales
                .iter()
                .map(|(t, &v)| (crate::modifiers::Tag::new(t), v))
                .collect(),
            priorities: scale
                .priorities
                .iter()
                .map(|(t, &v)| (crate::modifiers::Tag::new(t), v))
                .collect(),
        }
    }
}

impl ResearchRules {
    /// Whether empires research field `i`.
    pub fn opens(&self, i: usize) -> bool {
        self.antaran_opens || self.fields.get(i).is_some_and(FieldRule::held)
    }

    /// Fills in each technology's [`AppRule::named`] from the weapon and
    /// warhead tables. `0x656620` looks at the first value whose tag names
    /// a row and reads the stat's column there (`0x5a73c0`, `0x5a6f90`), 0
    /// for a row the table does not have. Only near damage and the far end
    /// of accuracy are kept: the other two stats the military asks for are
    /// in neither table, nor in the ground tables that the rest of the
    /// tags name.
    pub fn name_stats(
        &mut self,
        tree: &moo3_data::rules::tech::TechTree,
        combat: &moo3_data::rules::combat::CombatRules,
    ) {
        use crate::modifiers::{fixed_from_f64, Combine, Entry, Tag};
        use moo3_data::modifier::Value;
        for rule in &mut self.applications {
            let Some(a) = tree.applications.iter().find(|a| a.type_id == rule.id) else {
                continue;
            };
            let first = a
                .values
                .iter()
                .find_map(|m| match (m.tag.trim(), &m.value) {
                    (
                        t @ ("InfoWeap" | "InfoMisl" | "InfoGrnd" | "InfoGdAL" | "InfoGdAM"
                        | "InfoGdSh" | "InfoGdWp"),
                        Value::Number(v),
                    ) => Some((t, usize::try_from(fixed_from_f64(*v).trunc()).ok())),
                    _ => None,
                });
            let Some((tag, row)) = first else {
                continue;
            };
            let stats = match tag {
                "InfoWeap" => row.and_then(|r| combat.weapons.get(r)).map(|w| &w.stats),
                "InfoMisl" => row.and_then(|r| combat.warheads.get(r)).map(|w| &w.stats),
                _ => continue,
            };
            let value = |tag, v: Option<f64>| Entry {
                tag: Tag::new(tag),
                op: Combine::Set,
                value: v.map_or(Fixed::ZERO, fixed_from_f64),
            };
            rule.named = vec![
                value("AccDisEn", stats.map(|s| s.accuracy_falloff_end)),
                value("NearDamg", stats.map(|s| s.near_damage)),
            ];
        }
    }
}

/// Points to reach `level` in a field (`0x55b4b0`): `multiplier x
/// base^level`, each product floored, then rounded.
pub fn level_cost(field: &FieldRule, level: u8) -> i64 {
    let mut v = Fixed::ONE;
    for _ in 0..level {
        v = v * field.base;
    }
    (v * field.multiplier).round()
}

/// One school's share of the research (`+08` lock, `+09` slider, `+0c`
/// points a turn).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct School {
    pub slider: u8,
    pub locked: bool,
    pub allocation: i64,
}

/// One field's progress (`+10` level, `+14` points needed, `+18` points so
/// far, `+1c` slider, `+20` points a turn).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Field {
    pub level: u8,
    /// The highest level a known technology needed of it (`+11`, 1 at
    /// first; raised when a project whose first requirement is this field
    /// completes). Antaran expeditions read it.
    pub highest: u8,
    /// Total points that reach the next level: the costs of every level so
    /// far added up, like `points`.
    pub cost: i64,
    pub points: i64,
    pub slider: u8,
    pub locked: bool,
    pub allocation: i64,
}

/// An empire's research in the fields.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Research {
    /// By [`ResearchRules::schools`].
    pub schools: Vec<School>,
    /// By [`ResearchRules::fields`]. Every field but the Antaran one is open
    /// from the start: none in the shipped data depends on another.
    pub fields: Vec<Field>,
    /// By [`ResearchRules::applications`]: the empire's tech tree and its
    /// projects.
    pub apps: Vec<App>,
    /// What the technologies it knows give the empire, in the order they
    /// were learned.
    pub effects: crate::modifiers::Modifiers,
    /// The kinds of ship part learned since the AI last redesigned
    /// (`0x55f3fa` adds each, order 33 forgets them): a
    /// [`crate::designer::refit_group`] each, in the order first learned.
    pub refits: Vec<u8>,
    /// The record of its best ground equipment (`+0x2d4`), where that is not
    /// what the technologies it knows give ([`Self::gear`]): an empire that
    /// broke away starts with the lowest. Once equal the two stay equal, as the same
    /// technologies raise both, so it is hashed and stored only where kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_gear: Option<crate::ground::Gear>,
}

impl StableHash for Research {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u64(self.schools.len() as u64);
        for s in &self.schools {
            h.u8(s.slider);
            h.bool(s.locked);
            h.i64(s.allocation);
        }
        h.u64(self.fields.len() as u64);
        for f in &self.fields {
            h.u8(f.level);
            h.u8(f.highest);
            h.i64(f.cost);
            h.i64(f.points);
            h.u8(f.slider);
            h.bool(f.locked);
            h.i64(f.allocation);
        }
        h.u64(self.apps.len() as u64);
        for a in &self.apps {
            h.value(a);
        }
        h.u64(self.effects.0.len() as u64);
        for e in &self.effects.0 {
            h.value(e);
        }
        h.u64(self.refits.len() as u64);
        for g in &self.refits {
            h.u8(*g);
        }
        if let Some(g) = &self.own_gear {
            for row in [g.armor_level, g.armor_material, g.shield, g.weapon] {
                h.u64(row as u64);
            }
        }
    }
}

/// `n` sliders sharing 100, the first ones one higher when it does not
/// divide (`0x58c500`).
fn even_sliders(n: usize) -> Vec<u8> {
    let mut s = vec![0u8; n];
    if n == 0 {
        return s;
    }
    let mut left = SLIDER_TOTAL;
    while left > 0 {
        for v in s.iter_mut() {
            if left == 0 {
                break;
            }
            *v += 1;
            left -= 1;
        }
    }
    s
}

/// `total x slider / 100`, in the original's fixed point.
fn share(total: i64, slider: u8) -> Fixed {
    Fixed::from_raw(
        Fixed::from_int(total)
            .raw()
            .saturating_mul(i64::from(slider)),
    )
    .div_int(100)
}

/// Split `total` by `sliders` into whole points (`0x55c930` and
/// `0x55c350`). Each gets its share cut to a whole number; the fractions
/// cut off, added up and rounded, are handed out one point at a time to
/// whichever is furthest below its exact share, skipping those in `skip`.
/// `all_if_none` is the schools' extra rule: when nothing was handed out
/// and the fractions add up to 0, the whole total is handed out that way.
fn split(total: i64, sliders: &[u8], skip: &[bool], all_if_none: bool) -> Vec<i64> {
    let shares: Vec<Fixed> = sliders.iter().map(|&s| share(total, s)).collect();
    let mut out: Vec<i64> = shares.iter().map(|s| s.trunc()).collect();
    let given: i64 = out.iter().sum();
    if given == total {
        return out;
    }
    let mut left = shares
        .iter()
        .zip(&out)
        .fold(Fixed::ZERO, |acc, (s, &w)| acc + (*s - Fixed::from_int(w)));
    if all_if_none && left == Fixed::ZERO && given == 0 && total != 0 {
        left = Fixed::from_int(total);
    }
    while left.round() > 0 {
        let mut best: Option<usize> = None;
        let mut best_gap = Fixed::from_int(i64::from(i32::MIN));
        for (i, s) in shares.iter().enumerate() {
            if skip[i] {
                continue;
            }
            let gap = *s - Fixed::from_int(out[i]);
            if gap > best_gap {
                best_gap = gap;
                best = Some(i);
            }
        }
        let Some(i) = best else { break };
        out[i] += 1;
        left -= Fixed::ONE;
    }
    out
}

/// Set slider `i` to `v` and move the others so they still add up to 100
/// (`0x58c5f0`). Locked sliders keep their values: `v` is capped at what
/// they leave, and the difference is spread one point at a time over the
/// unlocked others in order (taking only from those above 0); whatever
/// cannot be spread goes back to slider `i`.
fn set_slider(sliders: &mut [u8], locked: &[bool], order: &[usize], i: usize, v: u8) {
    let total = i64::from(SLIDER_TOTAL);
    let (mut fixed, mut free) = (0i64, 0i64);
    for (s, &l) in sliders.iter().zip(locked) {
        if l {
            fixed += i64::from(*s);
        } else {
            free += i64::from(*s);
        }
    }
    let mut v = i64::from(v);
    if locked[i] {
        fixed -= i64::from(sliders[i]);
        v = v.min(total - fixed);
        fixed += v;
    } else {
        v = v.min(total - fixed);
        free += v - i64::from(sliders[i]);
    }
    let mut vals: Vec<i64> = sliders.iter().map(|&s| i64::from(s)).collect();
    vals[i] = v;
    let mut diff = total - fixed - free;
    while diff != 0 {
        let mut left = diff;
        for &j in order {
            if left == 0 {
                break;
            }
            if locked[j] || j == i {
                continue;
            }
            if left < 0 {
                if vals[j] > 0 {
                    vals[j] -= 1;
                    left += 1;
                }
            } else {
                vals[j] += 1;
                left -= 1;
            }
        }
        if left == diff {
            vals[i] += left;
            left = 0;
        }
        diff = left;
    }
    for (s, v) in sliders.iter_mut().zip(vals) {
        *s = u8::try_from(v.clamp(0, 255)).unwrap_or(0);
    }
}

impl Research {
    /// Whether the empire knows the technology with this `Type_ID`.
    pub fn knows(&self, rules: &ResearchRules, id: &str) -> bool {
        rules.applications.iter().zip(&self.apps).any(|(a, app)| {
            a.id == id
                && app
                    .project
                    .is_some_and(|p| p.state == crate::projects::state::COMPLETE)
        })
    }

    /// The empire's ground equipment (empire slot `0x3e4`): the best row of
    /// each table that a technology it knows gives. The original keeps the
    /// rows and raises them as each technology is learned (`0x55ec90`), which
    /// comes to the same but for an empire that broke away
    /// ([`Self::own_gear`]).
    pub fn gear(&self, rules: &ResearchRules) -> crate::ground::Gear {
        self.own_gear.unwrap_or_else(|| self.known_gear(rules))
    }

    /// What all it knows gives.
    fn known_gear(&self, rules: &ResearchRules) -> crate::ground::Gear {
        let known = rules.applications.iter().zip(&self.apps).filter(|(_, a)| {
            a.project
                .is_some_and(|p| p.state == crate::projects::state::COMPLETE)
        });
        known.fold(crate::ground::Gear::default(), |g, (a, _)| g.best(a.gear))
    }

    /// Sets the record of its equipment, kept only where what it knows
    /// gives something else.
    pub(crate) fn set_gear(&mut self, rules: &ResearchRules, gear: crate::ground::Gear) {
        self.own_gear = (gear != self.known_gear(rules)).then_some(gear);
    }

    /// The ids of every application the empire knows: [`Self::knows`] for
    /// many ids at once, without a pass over the applications for each.
    pub fn known_ids<'a>(&self, rules: &'a ResearchRules) -> std::collections::BTreeSet<&'a str> {
        rules
            .applications
            .iter()
            .zip(&self.apps)
            .filter(|(_, app)| {
                app.project
                    .is_some_and(|p| p.state == crate::projects::state::COMPLETE)
            })
            .map(|(a, _)| a.id.as_str())
            .collect()
    }

    /// The largest hull the empire can build (empire slot `0x384`,
    /// `0x6765f0`): 4, plus the `Hull_Bld` of every application it knows.
    pub fn max_hull(&self, rules: &ResearchRules) -> i64 {
        4 + rules
            .applications
            .iter()
            .zip(&self.apps)
            .filter(|(_, app)| {
                app.project
                    .is_some_and(|p| p.state == crate::projects::state::COMPLETE)
            })
            .map(|(a, _)| a.hull_bld)
            .sum::<i64>()
    }

    /// A new empire's research (`0x55a610`, then the fields opening in
    /// `0x55b6a0`, then the first split at game start).
    pub fn new(rules: &ResearchRules) -> Self {
        let mut r = Self {
            schools: vec![School::default(); rules.schools.len()],
            fields: rules
                .fields
                .iter()
                .map(|f| Field {
                    level: START_LEVEL,
                    highest: 1,
                    cost: level_cost(f, START_LEVEL + 1),
                    points: 0,
                    slider: 0,
                    locked: false,
                    allocation: 0,
                })
                .collect(),
            apps: Vec::new(),
            effects: crate::modifiers::Modifiers::default(),
            refits: Vec::new(),
            own_gear: None,
        };
        r.allocate(rules, 0, true);
        r
    }

    /// A new empire's research with its tech tree (from
    /// [`crate::projects::trees`]), and the projects open at game start:
    /// the technologies it already knows and those within reach
    /// (`0x55ba30` from `0x4c62d0`).
    pub fn with_tree(rules: &ResearchRules, apps: Vec<App>, rng: &mut GameRng) -> Self {
        let mut r = Self::new(rules);
        r.apps = apps;
        crate::projects::open(rules, &mut r, 0, rng, &mut Vec::new());
        r
    }

    /// A turn of research (`0x55cf00`): points into the fields, then every
    /// funded project, then new projects. Returns the points no field took
    /// (lost: projects do not use them). Each field that completes a level
    /// is added to `levels`, with the level completed, and what the
    /// projects tell to `told` ([`crate::projects::turn`]).
    pub fn turn(
        &mut self,
        rules: &ResearchRules,
        points: i64,
        scores: &crate::projects::Scores,
        rng: &mut GameRng,
        levels: &mut Vec<(usize, u8)>,
        told: &mut Vec<(usize, crate::projects::Told)>,
    ) -> i64 {
        let left = self.spend_noting(rules, points, levels);
        crate::projects::turn(rules, self, scores, rng, told);
        left
    }

    /// Split `total` points a turn across the schools, then each school's
    /// part across its fields (`0x55c930`). `reset` takes even sliders, as
    /// at game start; otherwise the current sliders are kept.
    pub fn allocate(&mut self, rules: &ResearchRules, total: i64, reset: bool) {
        self.allocate_with(rules, total, reset, None);
    }

    /// [`allocate`](Self::allocate), with school `changed.0`'s slider first
    /// set to `changed.1` and the others moved to make room; that school
    /// then gets none of the spare points.
    fn allocate_with(
        &mut self,
        rules: &ResearchRules,
        total: i64,
        reset: bool,
        changed: Option<(usize, u8)>,
    ) {
        let mut sliders: Vec<u8> = if reset {
            even_sliders(self.schools.len())
        } else {
            self.schools.iter().map(|s| s.slider).collect()
        };
        if let Some((i, v)) = changed {
            let locked: Vec<bool> = self.schools.iter().map(|s| s.locked).collect();
            set_slider(&mut sliders, &locked, &rules.school_order(), i, v);
        }
        for (s, &v) in self.schools.iter_mut().zip(&sliders) {
            s.slider = if share(total, v) == Fixed::ZERO && total != 0 {
                0
            } else {
                v
            };
        }
        let locked = self.schools.iter().filter(|s| s.locked).count();
        let skip: Vec<bool> = self
            .schools
            .iter()
            .enumerate()
            .map(|(i, s)| (s.locked && locked <= 4) || changed.is_some_and(|c| c.0 == i))
            .collect();
        let parts = split(total, &sliders, &skip, true);
        for (s, p) in self.schools.iter_mut().zip(parts) {
            s.allocation = p;
        }
        for school in 0..self.schools.len() {
            self.allocate_fields(rules, school, reset, None);
        }
    }

    /// A person's school slider order (order 57, `0x55c930`): with `raw`,
    /// only the slider is written; otherwise it is set and the others make
    /// room, and the points already split across the schools are split
    /// again, then each school's across its fields.
    pub fn set_school_slider(
        &mut self,
        rules: &ResearchRules,
        school: usize,
        slider: u8,
        raw: bool,
    ) {
        if raw {
            self.schools[school].slider = slider;
            return;
        }
        let total = self.schools.iter().map(|s| s.allocation).sum();
        self.allocate_with(rules, total, false, Some((school, slider)));
    }

    /// Moves `school`'s share to `to` in `shares` (by
    /// [`ResearchRules::schools`]), the others making room: what the
    /// original's screen does to its own copy of the sliders (`0x58c5f0`
    /// from `0x458440`).
    pub fn move_share(&self, rules: &ResearchRules, shares: &mut [u8], school: usize, to: u8) {
        let locked: Vec<bool> = self.schools.iter().map(|s| s.locked).collect();
        set_slider(shares, &locked, &rules.school_order(), school, to);
    }

    /// A person's field slider order (order 58, `0x55c240` then
    /// `0x55c350`), the same way within the field's school.
    pub fn set_field_slider(&mut self, rules: &ResearchRules, field: usize, slider: u8, raw: bool) {
        if !rules.opens(field) {
            return;
        }
        if raw {
            self.fields[field].slider = slider;
            return;
        }
        let Some(school) = rules.fields[field].school else {
            return;
        };
        self.allocate_fields(rules, school, false, Some((field, slider)));
    }

    /// Split one school's points across its open fields (`0x55c350`),
    /// optionally setting one field's slider first (`changed`, a field
    /// index), which then gets none of the spare points.
    fn allocate_fields(
        &mut self,
        rules: &ResearchRules,
        school: usize,
        reset: bool,
        changed: Option<(usize, u8)>,
    ) {
        let total = self.schools[school].allocation;
        let of_school = (0..rules.fields.len()).filter(|&i| rules.fields[i].school == Some(school));
        let (members, closed): (Vec<usize>, Vec<usize>) = of_school.partition(|&i| rules.opens(i));
        // A game an earlier build played may have given it some.
        for i in closed {
            self.fields[i].slider = 0;
            self.fields[i].allocation = 0;
        }
        let current: Vec<u8> = members.iter().map(|&i| self.fields[i].slider).collect();
        let sum: u32 = current.iter().map(|&v| u32::from(v)).sum();
        let mut sliders = if !reset && sum == u32::from(SLIDER_TOTAL) {
            current
        } else {
            even_sliders(members.len())
        };
        let locked: Vec<bool> = members.iter().map(|&i| self.fields[i].locked).collect();
        let at = changed.and_then(|(f, v)| members.iter().position(|&m| m == f).map(|k| (k, v)));
        if let Some((k, v)) = at {
            let order: Vec<usize> = (0..members.len()).collect();
            set_slider(&mut sliders, &locked, &order, k, v);
        }
        let skip: Vec<bool> = locked
            .iter()
            .enumerate()
            .map(|(k, &l)| l || at.is_some_and(|a| a.0 == k))
            .collect();
        let parts = split(total, &sliders, &skip, false);
        for ((&i, &v), p) in members.iter().zip(&sliders).zip(parts) {
            let f = &mut self.fields[i];
            f.slider = if share(total, v) == Fixed::ZERO { 0 } else { v };
            f.allocation = p;
        }
    }

    /// Spend a turn's points (`0x55cf00`): each field in turn takes up to
    /// its allocation and gains a level once its points reach the cost.
    /// Returns the points left over.
    pub fn spend(&mut self, rules: &ResearchRules, points: i64) -> i64 {
        self.spend_noting(rules, points, &mut Vec::new())
    }

    /// [`spend`](Self::spend), adding each field that completes a level
    /// to `levels` with the level it completed.
    fn spend_noting(
        &mut self,
        rules: &ResearchRules,
        points: i64,
        levels: &mut Vec<(usize, u8)>,
    ) -> i64 {
        let mut left = points.max(0);
        for (i, (f, rule)) in self.fields.iter_mut().zip(&rules.fields).enumerate() {
            if left == 0 {
                break;
            }
            if !rules.opens(i) {
                continue;
            }
            let give = left.min(f.allocation.max(0));
            f.points += give;
            left -= give;
            if f.cost <= f.points {
                levels.push((i, f.level));
                f.level = f.level.saturating_add(1);
                f.cost += level_cost(rule, f.level.saturating_add(1));
            }
        }
        left
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> ResearchRules {
        let field = |id: &str, school: usize| FieldRule {
            id: id.into(),
            school: Some(school),
            multiplier: Fixed::from_int(10),
            base: Fixed::from_ratio(3, 2).unwrap(),
        };
        ResearchRules {
            schools: vec![
                SchoolRule { id: "AA".into() },
                SchoolRule { id: "BB".into() },
            ],
            fields: vec![field("Fa", 0), field("Fb", 0), field("Fc", 1)],
            ..Default::default()
        }
    }

    #[test]
    fn map_key_compares_from_the_last_letter_back() {
        // The saves keep the schools and the fields in this order.
        let ids = ["EB", "MC", "EN", "BS", "PS", "SS"];
        assert!(ids.is_sorted_by_key(|id| map_key(id)));
        let ids = ["SocSc", "BioSc", "Energ", "MthCm", "Const", "Ecnmy"];
        assert!(ids.is_sorted_by_key(|id| map_key(id)));
        // As the original lists them (`0x55bfe0`), and its saves.
        let ids = ["Beam10", "AFBeam10", "APBeam10", "CnBeam10", "AFMass10"];
        assert!(ids.is_sorted_by_key(|id| map_key(id)));
        assert!(map_key("AFMass10") < map_key("Beam10M1"));
        // Eight letters count.
        assert_eq!(map_key("CloneCplx"), map_key("CloneCpl"));
    }

    #[test]
    fn level_cost_floors_each_product_then_rounds() {
        let r = rules();
        // 10 x 1.5^2 = 22.5, rounds to 23 (half up).
        assert_eq!(level_cost(&r.fields[0], 2), 23);
        assert_eq!(level_cost(&r.fields[0], 0), 10);
    }

    #[test]
    fn even_sliders_give_the_spare_points_to_the_first() {
        assert_eq!(even_sliders(6), vec![17, 17, 17, 17, 16, 16]);
        assert_eq!(even_sliders(3), vec![34, 33, 33]);
        assert!(even_sliders(0).is_empty());
    }

    #[test]
    fn split_hands_out_the_cut_fractions() {
        // 10 x 34% = 3.4, 10 x 33% = 3.3 twice: 9 given, fractions add to 1.
        assert_eq!(split(10, &[34, 33, 33], &[false; 3], false), vec![4, 3, 3]);
        // A skipped one gets nothing extra.
        assert_eq!(
            split(10, &[34, 33, 33], &[true, false, false], false),
            vec![3, 4, 3]
        );
        assert_eq!(split(0, &[50, 50], &[false; 2], false), vec![0, 0]);
        // Schools: nothing given and no fractions, so the total goes out.
        assert_eq!(split(3, &[0, 0], &[false; 2], true), vec![2, 1]);
        assert_eq!(split(3, &[0, 0], &[false; 2], false), vec![0, 0]);
    }

    #[test]
    fn a_new_empire_starts_every_field_at_level_one() {
        let r = rules();
        let res = Research::new(&r);
        assert_eq!(res.schools.len(), 2);
        assert!(res.fields.iter().all(|f| f.level == 1 && f.cost == 23));
        // Nothing to split at game start: every share is 0.
        assert!(res
            .fields
            .iter()
            .all(|f| f.allocation == 0 && f.slider == 0));
        assert_eq!(res.schools[0].slider, 50);
    }

    #[test]
    fn points_flow_into_the_fields_and_raise_levels() {
        let r = rules();
        let mut res = Research::new(&r);
        res.allocate(&r, 40, false);
        assert_eq!(
            res.schools.iter().map(|s| s.allocation).collect::<Vec<_>>(),
            vec![20, 20]
        );
        assert_eq!(
            res.fields.iter().map(|f| f.allocation).collect::<Vec<_>>(),
            vec![10, 10, 20]
        );
        // Fewer points than allocated: the first fields fill first.
        assert_eq!(res.spend(&r, 15), 0);
        assert_eq!(
            res.fields.iter().map(|f| f.points).collect::<Vec<_>>(),
            vec![10, 5, 0]
        );
        // More than allocated: the rest is left over.
        assert_eq!(res.spend(&r, 50), 10);
        let fc = res.fields[2];
        assert_eq!((fc.level, fc.points), (1, 20));
        let mut levels = Vec::new();
        assert_eq!(res.spend_noting(&r, 40, &mut levels), 0);
        // Each level done is noted with the level it completed.
        assert_eq!(levels, [(0, 1), (1, 1), (2, 1)]);
        let fc = res.fields[2];
        // 40 >= 23: level 2, and the next level costs 10 x 1.5^3 = 33.75.
        assert_eq!((fc.level, fc.cost), (2, 23 + 34));
        // One level a turn at most.
        let fa = res.fields[0];
        assert_eq!((fa.level, fa.points), (2, 30));
    }

    #[test]
    fn the_antaran_field_gets_no_points() {
        let mut r = rules();
        let school = r.fields[0].school.unwrap();
        r.fields.push(FieldRule {
            id: "Antar".into(),
            school: Some(school),
            multiplier: Fixed::from_int(1000),
            base: Fixed::from_ratio(3, 2).unwrap(),
        });
        let antaran = r.fields.len() - 1;
        let of_school = |res: &Research| {
            let all = r.fields.iter().zip(&res.fields);
            let own = all.filter(|(f, _)| f.school == Some(school));
            own.map(|(_, f)| f.allocation).sum::<i64>()
        };
        // As until network protocol 135: a share of its school's points.
        let old = ResearchRules {
            antaran_opens: true,
            ..r.clone()
        };
        let mut res = Research::new(&old);
        res.allocate(&old, 400, false);
        res.spend(&old, 400);
        let had = res.fields[antaran];
        assert!(had.slider > 0 && had.allocation > 0 && had.points > 0);
        // Now none, in a game that gave it some too: the others get it all.
        res.allocate(&r, 400, false);
        res.set_field_slider(&r, antaran, 50, false);
        res.spend(&r, 400);
        let has = res.fields[antaran];
        assert_eq!((has.slider, has.allocation), (0, 0));
        assert_eq!((has.level, has.points), (had.level, had.points));
        assert_eq!(of_school(&res), res.schools[school].allocation);
    }

    #[test]
    fn setting_a_slider_moves_the_unlocked_others() {
        let mut s = vec![17, 17, 17, 17, 16, 16];
        set_slider(&mut s, &[false; 6], &[0, 1, 2, 3, 4, 5], 0, 50);
        assert_eq!(s, vec![50, 10, 10, 10, 10, 10]);
        // Locked ones keep theirs, and cap the new value.
        let mut s = vec![20, 20, 60];
        set_slider(&mut s, &[false, false, true], &[0, 1, 2], 0, 70);
        assert_eq!(s, vec![40, 0, 60]);
        // Nowhere to take from: the rest goes back to the one set.
        let mut s = vec![60, 0, 40];
        set_slider(&mut s, &[false, false, true], &[0, 1, 2], 1, 0);
        assert_eq!(s, vec![60, 0, 40]);
        let mut s = vec![100, 0];
        set_slider(&mut s, &[false, false], &[0, 1], 0, 0);
        assert_eq!(s, vec![0, 100]);
        // The first in the order gives the odd point.
        let mut s = vec![20, 40, 40];
        set_slider(&mut s, &[false; 3], &[2, 1, 0], 0, 21);
        assert_eq!(s, vec![21, 40, 39]);
    }

    #[test]
    fn schools_make_room_in_the_original_lists_order() {
        // The sim keeps its schools in another order (BS before EB).
        let ids = ["BS", "EB", "EN", "MC", "PS", "SS"];
        let r = ResearchRules {
            schools: ids.map(|id| SchoolRule { id: id.into() }).to_vec(),
            ..Default::default()
        };
        assert_eq!(r.school_order(), [1, 3, 2, 0, 4, 5]);
        let mut res = Research::new(&r);
        // QA's game: Economics 17 and Mathematics 14 went to 20 and 11.
        let mut shares = [10, 17, 14, 14, 25, 20];
        for to in 18..=20 {
            res.move_share(&r, &mut shares, 1, to);
        }
        assert_eq!(shares, [10, 20, 14, 11, 25, 20]);
        // With Mathematics locked the next in the list, Energy, gives.
        res.schools[3].locked = true;
        res.move_share(&r, &mut shares, 1, 21);
        assert_eq!(shares, [10, 21, 13, 11, 25, 20]);
    }

    #[test]
    fn slider_orders_split_the_points_again() {
        let r = rules();
        let mut res = Research::new(&r);
        res.allocate(&r, 40, false);
        res.set_school_slider(&r, 0, 75, false);
        let alloc = |res: &Research| {
            (
                res.schools.iter().map(|s| s.allocation).collect::<Vec<_>>(),
                res.fields.iter().map(|f| f.allocation).collect::<Vec<_>>(),
            )
        };
        assert_eq!(res.schools[1].slider, 25);
        assert_eq!(alloc(&res), (vec![30, 10], vec![15, 15, 10]));
        res.set_field_slider(&r, 0, 80, false);
        assert_eq!((res.fields[0].slider, res.fields[1].slider), (80, 20));
        assert_eq!(alloc(&res), (vec![30, 10], vec![24, 6, 10]));
        // Raw: the slider only.
        res.set_school_slider(&r, 1, 5, true);
        assert_eq!(res.schools[1].slider, 5);
        assert_eq!(alloc(&res), (vec![30, 10], vec![24, 6, 10]));
    }
}
