//! The empire screen's DEVELOPMENT PLANS tab (`Emp_DevelopmentPlans_panel`,
//! shown whole as `Empire_screen_DevPlans`), as `moo3.exe` fills it:
//! `0x42d579` fills the ADD NEW PLAN drop-downs, `0x42cb34` is ADD PLAN,
//! and `0x42c280` writes the CURRENT PLANS table.
//!
//! The drop-downs' lists are [`list`]'s, and [`pick`] takes a line of one.

use moo3_core::EmpireId;
use moo3_data::strings::Strings;
use moo3_sim::classes::{Plans, ALL_PLANETS, LAST_CLASS};
use moo3_sim::modifiers::Tag;
use moo3_sim::{Command, GameState};

use crate::screen::View;

/// The empire screen's tabs: the panel each tab button opens (`SMRTAPTR`)
/// and the whole screen layout that shows it.
pub const TABS: [(&str, &str); 2] = [
    ("Emp_Policies_panel", crate::main_screen::EMPIRE_SCREEN),
    ("Emp_DevelopmentPlans_panel", SCREEN),
];
pub const SCREEN: &str = "Empire_screen_DevPlans";

/// The three drop-downs: classification, plan and slot.
pub const CLASS_BOX: &str = "PltClsDR";
pub const PLAN_BOX: &str = "DevPolDR";
pub const SLOT_BOX: &str = "EmphasDR";
/// ADD PLAN, and the table's buttons.
pub const ADD: &str = "AddPlanR";
pub const CLEAR_SELECTED: &str = "ClrSelcR";
pub const CLEAR_ROW: &str = "ClrRowR";
pub const CLEAR_ALL: &str = "ClrAllR";
/// LOAD and SAVE, which open the plan files' panels.
pub const LOAD: &str = "LoadPlnR";
pub const SAVE: &str = "SavePlnR";
/// The table's cells: a classification, then its three plans.
pub const CELLS: [&str; 4] = ["PlntClsR", "PltPol1R", "PltPol2R", "PltPol3R"];
/// Where each cell column sits in `GridsBox`, and each row.
const CELL_X: [u32; 4] = [1, 123, 244, 365];
const ROW_Y: [u32; ROWS] = [32, 51, 71, 91, 111, 131, 151, 171, 191, 211, 231, 251];
/// The table has twelve rows; ADD PLAN refuses a thirteenth
/// classification (`0x42cb34`).
pub const ROWS: usize = 12;

/// The cells' words are dark on the pale table; a picked cell's are blue
/// (the original lights it with a selector).
const WORDS: [u8; 3] = [12, 14, 24];
const PICKED: [u8; 3] = [0, 0, 170];

/// What the player has chosen on the tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picks {
    /// The classification in the first box, 1 (All Planets) to 35.
    pub class: u8,
    /// The plan in the second box, by its place in its list.
    pub plan: usize,
    /// The slot in the third: Primary, Secondary or Tertiary.
    pub slot: u8,
    /// Picked plan cells, by classification and slot.
    pub selected: Vec<(u8, u8)>,
}

impl Default for Picks {
    fn default() -> Self {
        Self {
            class: ALL_PLANETS,
            plan: 0,
            slot: 0,
            selected: Vec::new(),
        }
    }
}

/// The plans as they will be once the orders already given this turn
/// are carried out.
pub fn shown(plans: &Plans, queued: &[Command]) -> Plans {
    let mut out = plans.clone();
    for c in queued {
        if let Command::SetDevelopmentPlan { class, slot, plan } = c {
            out.set(*class, usize::from(*slot), *plan);
        }
    }
    out
}

/// A plan file (`0x42d110`, in `DevPlans`), all of it with the highest
/// byte first: how many classifications, then each one's number and its
/// three plans as the original holds a tag, a number of eight letters
/// whose last letter is the highest (0 for an empty slot).
pub fn encode(plans: &Plans) -> Vec<u8> {
    let mut out = (plans.0.len() as u32).to_be_bytes().to_vec();
    for (class, slots) in &plans.0 {
        out.extend(u32::from(*class).to_be_bytes());
        for slot in slots {
            let tag = slot.map_or(0, |t| u64::from_le_bytes(t.0));
            out.extend(tag.to_be_bytes());
        }
    }
    out
}

/// Reads a plan file (`0x42cea0`); `None` when it is not one. A
/// classification the game does not have is left out.
pub fn decode(bytes: &[u8]) -> Option<Plans> {
    let (count, rest) = bytes.split_first_chunk::<4>()?;
    let count = u32::from_be_bytes(*count) as usize;
    if rest.len() != count.checked_mul(28)? {
        return None;
    }
    let mut plans = Plans::default();
    for row in rest.chunks_exact(28) {
        let (class, slots) = row.split_first_chunk::<4>()?;
        let class = u8::try_from(u32::from_be_bytes(*class)).unwrap_or(0);
        if !(1..=LAST_CLASS).contains(&class) {
            continue;
        }
        for (slot, tag) in slots.chunks_exact(8).enumerate() {
            let tag = u64::from_be_bytes(tag.try_into().ok()?);
            let tag = (tag != 0).then(|| Tag(tag.to_le_bytes()));
            plans.set(class, slot, tag);
        }
    }
    Some(plans)
}

pub fn write(path: &std::path::Path, plans: &Plans) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(path, encode(plans))
}

/// The orders that turn the table as shown into `file`'s: loading clears
/// every plan first. A plan the rules do not have is left empty.
pub fn load(state: &GameState, now: &Plans, file: &Plans) -> Vec<Command> {
    let known = |t: &Tag| {
        state.races.as_ref().is_some_and(|r| {
            let plans = &r.development_plans.plans;
            plans.iter().any(|p| Tag::new(&p.id) == *t)
        })
    };
    let mut out = Vec::new();
    for class in 1..=LAST_CLASS {
        let old = now.of(class).copied().unwrap_or_default();
        let new = file.of(class).copied().unwrap_or_default();
        for (slot, (old, new)) in old.into_iter().zip(new).enumerate() {
            let plan = new.filter(known);
            if plan != old {
                out.push(Command::SetDevelopmentPlan {
                    class,
                    slot: slot as u8,
                    plan,
                });
            }
        }
    }
    out
}

/// The table's rows: each classification with a plan, in classification
/// order, at most twelve (`0x42c280` skips classifications whose slots
/// are all empty).
pub fn rows(plans: &Plans) -> Vec<(u8, [Option<Tag>; 3])> {
    plans
        .0
        .iter()
        .filter(|(_, s)| s.iter().any(Option::is_some))
        .take(ROWS)
        .copied()
        .collect()
}

fn class_name(strings: Option<&Strings>, class: u8) -> String {
    strings
        .and_then(|s| s.list("PLCLS"))
        .and_then(|l| l.get(usize::from(class)))
        .cloned()
        .unwrap_or_else(|| format!("Class {class}"))
}

pub(crate) fn plan_name(state: &GameState, strings: Option<&Strings>, tag: Tag) -> String {
    let rule = state.races.as_ref().and_then(|r| {
        r.development_plans
            .plans
            .iter()
            .find(|p| Tag::new(&p.id) == tag)
    });
    match rule {
        Some(p) => strings
            .and_then(|s| s.get(&p.name))
            .map_or_else(|| p.id.clone(), str::to_owned),
        None => format!("{tag}"),
    }
}

/// The plans in the order the original lists them. `0x42d579` walks a map
/// (`0x97a3dc`) sorted by the plan's tag, held as a number whose last
/// letter is the highest: they go by their tags read backwards.
fn plan_ids(state: &GameState) -> Vec<String> {
    let mut ids = rules_plan_ids(state);
    ids.sort_by(|a, b| a.bytes().rev().cmp(b.bytes().rev()));
    ids
}

fn rules_plan_ids(state: &GameState) -> Vec<String> {
    state
        .races
        .as_ref()
        .map(|r| {
            r.development_plans
                .plans
                .iter()
                .map(|p| p.id.clone())
                .collect()
        })
        .unwrap_or_default()
}

fn slot_name(strings: Option<&Strings>, slot: u8) -> String {
    strings
        .and_then(|s| s.list("PLNGR"))
        .and_then(|l| l.get(usize::from(slot)))
        .cloned()
        .unwrap_or_default()
}

/// The list of the drop-down `rect`, and the line its box shows.
pub fn list(
    rect: &str,
    state: &GameState,
    strings: Option<&Strings>,
    picks: &Picks,
) -> Option<(Vec<String>, usize)> {
    Some(match rect {
        CLASS_BOX => {
            let lines = (1..=LAST_CLASS).map(|c| class_name(strings, c)).collect();
            (lines, usize::from(picks.class.saturating_sub(1)))
        }
        PLAN_BOX => {
            let name = |id: &String| plan_name(state, strings, Tag::new(id));
            (plan_ids(state).iter().map(name).collect(), picks.plan)
        }
        SLOT_BOX => {
            let lines = (0..3).map(|s| slot_name(strings, s)).collect();
            (lines, usize::from(picks.slot))
        }
        _ => return None,
    })
}

/// Line `line` of the drop-down `rect` was picked.
pub fn pick(rect: &str, line: usize, picks: &mut Picks) {
    match rect {
        CLASS_BOX => picks.class = u8::try_from(line + 1).unwrap_or(ALL_PLANETS),
        PLAN_BOX => picks.plan = line,
        _ => picks.slot = u8::try_from(line).unwrap_or(0),
    }
}

fn empire_plans(state: &GameState, player: Option<EmpireId>, queued: &[Command]) -> Option<Plans> {
    let e = crate::main_screen::shown_empire(state, player).and_then(|id| state.empire(id))?;
    Some(shown(&e.plans, queued))
}

/// The tab's words: the three boxes and the table.
pub fn view(
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
    strings: Option<&Strings>,
    picks: &Picks,
) -> View {
    let mut v = View::default();
    v.texts
        .insert(CLASS_BOX.into(), class_name(strings, picks.class));
    if let Some(id) = plan_ids(state).get(picks.plan) {
        v.texts
            .insert(PLAN_BOX.into(), plan_name(state, strings, Tag::new(id)));
    }
    v.texts
        .insert(SLOT_BOX.into(), slot_name(strings, picks.slot));
    let Some(plans) = empire_plans(state, player, queued) else {
        return v;
    };
    for (row, (class, slots)) in rows(&plans).into_iter().enumerate() {
        let key = |col: usize| format!("{}@{},{}", CELLS[col], CELL_X[col], ROW_Y[row]);
        v.texts.insert(key(0), class_name(strings, class));
        v.colours.insert(format!("GridsBox/{}", key(0)), WORDS);
        for (s, plan) in slots.iter().enumerate() {
            let Some(plan) = plan else { continue };
            v.texts.insert(key(s + 1), plan_name(state, strings, *plan));
            let picked = picks.selected.contains(&(class, s as u8));
            v.colours.insert(
                format!("GridsBox/{}", key(s + 1)),
                if picked { PICKED } else { WORDS },
            );
        }
    }
    v
}

/// A table cell's row and column from its rect's place in `GridsBox`.
pub fn cell_at(name: &str, y: f32, box_y: f32, scale: f32) -> Option<(usize, usize)> {
    let col = CELLS.iter().position(|c| *c == name)?;
    let rel = (y - box_y) / scale;
    let row = ROW_Y
        .iter()
        .rposition(|&r| rel + 0.5 >= r as f32)
        .unwrap_or(0);
    Some((row, col))
}

/// What a click on the tab's rect `rect` does to the picks, and the orders
/// it gives. `cell` is the table cell clicked, if any.
pub fn click(
    rect: &str,
    cell: Option<(usize, usize)>,
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
    picks: &mut Picks,
) -> Vec<Command> {
    let Some(plans) = empire_plans(state, player, queued) else {
        return Vec::new();
    };
    let table = rows(&plans);
    match rect {
        ADD => {
            let ids = plan_ids(state);
            let Some(id) = ids.get(picks.plan) else {
                return Vec::new();
            };
            // A full table takes no new classification.
            if table.len() >= ROWS && !table.iter().any(|(c, _)| *c == picks.class) {
                return Vec::new();
            }
            vec![Command::SetDevelopmentPlan {
                class: picks.class,
                slot: picks.slot,
                plan: Some(Tag::new(id)),
            }]
        }
        CLEAR_SELECTED => {
            let out = picks
                .selected
                .drain(..)
                .map(|(class, slot)| Command::SetDevelopmentPlan {
                    class,
                    slot,
                    plan: None,
                })
                .collect();
            out
        }
        CLEAR_ROW => {
            let mut classes: Vec<u8> = picks.selected.drain(..).map(|(c, _)| c).collect();
            classes.dedup();
            clear(&table, |c| classes.contains(&c))
        }
        CLEAR_ALL => {
            picks.selected.clear();
            clear(&table, |_| true)
        }
        _ => {
            if let Some((row, col)) = cell {
                if let Some((class, slots)) = table.get(row) {
                    let slot = col.checked_sub(1);
                    let cells: Vec<(u8, u8)> = match slot {
                        // The classification picks its whole row.
                        None => (0..3u8)
                            .filter(|&s| slots[usize::from(s)].is_some())
                            .map(|s| (*class, s))
                            .collect(),
                        Some(s) if slots[s].is_some() => vec![(*class, s as u8)],
                        Some(_) => Vec::new(),
                    };
                    let all_in =
                        !cells.is_empty() && cells.iter().all(|c| picks.selected.contains(c));
                    for c in cells {
                        if all_in {
                            picks.selected.retain(|x| *x != c);
                        } else if !picks.selected.contains(&c) {
                            picks.selected.push(c);
                        }
                    }
                }
            }
            Vec::new()
        }
    }
}

fn clear(table: &[(u8, [Option<Tag>; 3])], which: impl Fn(u8) -> bool) -> Vec<Command> {
    table
        .iter()
        .filter(|(c, _)| which(*c))
        .flat_map(|(class, slots)| {
            (0..3u8)
                .filter(|&s| slots[usize::from(s)].is_some())
                .map(|slot| Command::SetDevelopmentPlan {
                    class: *class,
                    slot,
                    plan: None,
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_skips_empty_classifications_and_queued_orders_show() {
        let mut plans = Plans::default();
        plans.set(5, 0, Some(Tag::new("PlanMine")));
        plans.set(2, 1, None);
        let queued = [Command::SetDevelopmentPlan {
            class: 1,
            slot: 2,
            plan: Some(Tag::new("PlanRes")),
        }];
        let shown = shown(&plans, &queued);
        let r = rows(&shown);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].0, 1);
        assert_eq!(r[0].1[2], Some(Tag::new("PlanRes")));
        assert_eq!(r[1].0, 5);
    }

    #[test]
    fn plan_files_read_back_and_loading_replaces_the_table() {
        let mut plans = Plans::default();
        plans.set(5, 0, Some(Tag::new("PlanMine")));
        let bytes = encode(&plans);
        assert_eq!(bytes[..8], [0, 0, 0, 1, 0, 0, 0, 5]);
        assert_eq!(&bytes[8..16], b"eniMnalP");
        assert_eq!(bytes.len(), 4 + 28);
        assert_eq!(decode(&bytes), Some(plans.clone()));
        assert_eq!(decode(&bytes[..20]), None);
        assert_eq!(decode(&[]), None);
        // Class 0 and classes past the last are left out.
        let mut odd = bytes.clone();
        odd[7] = 0;
        assert_eq!(decode(&odd), Some(Plans::default()));

        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let rules = &state.races.as_ref().unwrap().development_plans.plans;
        let tag = |i: usize| Some(Tag::new(&rules[i].id));
        let (mut now, mut file) = (Plans::default(), Plans::default());
        now.set(1, 0, tag(0));
        now.set(2, 1, tag(1));
        file.set(2, 1, tag(1));
        file.set(2, 2, tag(2));
        file.set(3, 0, Some(Tag::new("NoSuchPl")));
        let orders = load(&state, &now, &file);
        assert_eq!(orders.len(), 2, "one cleared, one set: {orders:?}");
        let after = shown(&now, &orders);
        assert_eq!(rows(&after), [(2, [None, tag(1), tag(2)])]);
    }

    #[test]
    fn the_boxes_list_their_choices_in_the_originals_order() {
        let mut picks = Picks::default();
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let ids = plan_ids(&state);
        assert_eq!(
            ids,
            [
                "PlanRec", "PlanTrad", "PlanMine", "PlanPDef", "PlanMil", "PlanMorl", "PlanFarm",
                "PlanTfrm", "PlanInfr", "PlanRes", "PlanManu", "PlanGov"
            ]
        );
        let lines = |rect, picks: &Picks| list(rect, &state, None, picks).unwrap();
        assert_eq!(lines(CLASS_BOX, &picks).0.len(), 35);
        assert_eq!(lines(SLOT_BOX, &picks).0.len(), 3);
        assert_eq!(list(ADD, &state, None, &picks), None);
        // The lines picked are what the boxes show and ADD PLAN adds.
        pick(CLASS_BOX, 34, &mut picks);
        pick(PLAN_BOX, 11, &mut picks);
        pick(SLOT_BOX, 2, &mut picks);
        for (rect, line) in [(CLASS_BOX, 34), (PLAN_BOX, 11), (SLOT_BOX, 2)] {
            assert_eq!(lines(rect, &picks).1, line);
        }
        let me = Some(EmpireId(1));
        assert_eq!(
            click(ADD, None, &state, me, &[], &mut picks),
            [Command::SetDevelopmentPlan {
                class: 35,
                slot: 2,
                plan: Some(Tag::new("PlanGov")),
            }]
        );
    }

    #[test]
    fn cells_are_found_by_their_row() {
        assert_eq!(cell_at("PlntClsR", 100.0 + 32.0, 100.0, 1.0), Some((0, 0)));
        assert_eq!(cell_at("PltPol2R", 100.0 + 72.0, 100.0, 1.0), Some((2, 2)));
        assert_eq!(
            cell_at("PltPol3R", 200.0 + 251.0 * 2.0, 200.0, 2.0),
            Some((11, 3))
        );
        assert_eq!(cell_at("GridsBox", 0.0, 0.0, 1.0), None);
    }
}
