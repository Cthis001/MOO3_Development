//! The main game screen (plan 6.4): the original's `MainUI_Screen` layout
//! with this game's numbers in it.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x500b80: A ship part's description for SELECTED ITEM INFORMATION.

use moo3_core::EmpireId;
use moo3_sim::targets::List;
use moo3_sim::{Command, GameState};

use crate::screen::View;
use crate::scroll_bar::{Across, Bar, Fit};

/// The original's size, which layouts are drawn in.
pub const WIDTH: f32 = 800.0;
pub const HEIGHT: f32 = 600.0;

/// The layout's name in `PlayingGame.dat`.
pub const LAYOUT: &str = "MainUI_Screen";

/// The panel for the selected star (`SystInfo`, 94 by 166 with its list
/// beside it, at 165, 116 in the original's coordinates).
pub const SYSTEM_PANEL: &str = "SectorLevel_SystemInfo";
/// Where it goes on the 800 by 600 screen: right of centre, below the
/// top bar.
pub const SYSTEM_PANEL_AT: [f32; 2] = [430.0, 90.0];
/// The middle of the panel's own rect (`SystInfo`, 94 by 166), which goes on
/// the star (`0x56edc0`). Its ring (`AnimTarg`, 94 square at 0, 34) so stands
/// 2 above it.
pub const SYSTEM_PANEL_MIDDLE: [f32; 2] = [47.0, 83.0];
/// An empire's line in the panel's list.
pub const CIV_TEMPLATE: &str = "SectorLevel_CivForcesInfo_Template";

/// What the system panel shows for `star`: its name, then its planets
/// (orbit, owner) once the viewer has explored it, then the viewer's task
/// forces there with their ship counts.
/// The technology screen's MATRIX and RESEARCH tabs (their `SMRTAPTR`
/// targets), and the matrix panel's list.
pub const TECH_MATRIX: &str = "Technology_Matrix_Panel";
pub const TECH_RESEARCH: &str = "Technology_Research_Panel";
pub const TECH_SCREEN: &str = "Technology_screen";
/// The technology screen's panel and its RESEARCH and MATRIX tabs. Opening
/// a tab puts the panel over the other, and the tab over the panel
/// (`0x458c70`, `0x45b4f0`).
pub const TECH_BACK: &str = "Backgrnd";
pub const TECH_TABS: [&str; 2] = ["ResearcR", "TMatrixR"];
/// Where the matrix panel goes in the technology screen: in place of the
/// research panel (`RsrchRct`, inside `TechnRct`).
pub const TECH_PANEL: &str = "TechnRct";
pub const TECH_RESEARCH_PANEL: &str = "RsrchRct";

/// The RESEARCH tab's RESEARCH ITEMS list, its row's template (`RschItmR`)
/// and how far apart the rows sit.
pub const RESEARCH_ITEMS: &str = "RItmsRct";
pub const RESEARCH_ITEM: &str = "RschItmR";
pub const RESEARCH_ITEM_STEP: f32 = 40.0;

/// The RESEARCH ITEMS (`0x4594b2`): each project being researched with its
/// small picture, its name and the turns it still needs. The picked one is
/// lit. The original gives no way to change a project's funding here.
pub fn research_items(
    state: &GameState,
    e: &moo3_sim::Empire,
    names: &Names,
    picked: Option<usize>,
) -> Vec<View> {
    let Some(rules) = state.races.as_ref().map(|r| &r.research) else {
        return Vec::new();
    };
    let items = research_item_apps(e);
    let picked = picked.filter(|i| items.contains(i));
    let picked = picked.or_else(|| items.first().copied());
    items
        .into_iter()
        .filter_map(|i| {
            let id = &rules.applications.get(i)?.id;
            let project = e.tech.apps.get(i)?.project?;
            let mut v = View::default();
            v.texts.insert(
                RESEARCH_ITEM.into(),
                project.turns_left(state.edition).to_string(),
            );
            v.texts
                .insert("EUINRect@47,4".into(), Names::get(&names.techs, id));
            if picked == Some(i) {
                v.pictures
                    .insert(RESEARCH_ITEM.into(), "c4white_semi".into());
            }
            match tech_pictures(names, id) {
                Some([small, _]) => {
                    v.pictures.insert("TechIcnR".into(), small);
                }
                None => v.hide.push("TechIcnR".into()),
            }
            Some(v)
        })
        .collect()
}

/// What the RESEARCH tab has picked: the school (shared with the MATRIX
/// tab), an upcoming possibility and a research item, by technology.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResearchPicks {
    pub school: usize,
    pub upcoming: Option<usize>,
    pub item: Option<usize>,
    /// Where the information pane's bar is.
    pub info_bar: Bar,
    /// Where the item's overview's bar is.
    pub overview_bar: Bar,
}

/// The RESEARCH tab's item overview: the description, then the project's
/// status.
pub const OVERVIEW_LIST: &str = "OvervLst";
/// The MATRIX tab's SELECTED ITEM INFORMATION text.
pub const MATRIX_INFO_LIST: &str = "TechDLst";
/// The size of that text's box, its scroll bar included.
pub const MATRIX_INFO_BOX: [f32; 2] = [474.0, 85.0];
/// The MATRIX tab's VIEW BY box.
pub const MATRIX_EMPIRE_BOX: &str = "MatRaceR";

/// `TCHEV`: what can happen to a project.
const PROJECT_EVENTS: [&str; 8] = [
    "Visible",
    "Prototype available",
    "Project available",
    "Project started",
    "Overrun",
    "Positive overrun",
    "Sabotaged",
    "Completed",
];

/// What an original save tells of its last turn's projects (`NOSYNCSV`): a
/// game opened from one has played no turn here that told of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SavedEvents {
    /// The turn they were told on.
    turn: u32,
    /// By technology, each by its place in `TCHEV`, the newest first.
    of: std::collections::BTreeMap<String, Vec<usize>>,
}

impl SavedEvents {
    /// Those of an empire's `notes` that `turn` told. A save has each
    /// technology's oldest first; the screen goes back from the newest until
    /// one of another turn (`0x458b40`).
    pub fn new(notes: &[(u64, Vec<moo3_data::gam::small::Note>)], turn: u32) -> Self {
        let told = |list: &[moo3_data::gam::small::Note]| -> Vec<usize> {
            let last = list.iter().rev().take_while(|n| n.field_4c == turn);
            last.filter_map(|n| usize::try_from(n.field_50).ok())
                .collect()
        };
        let of = notes
            .iter()
            .map(|(tag, list)| {
                let tag = moo3_data::gam::small::tag_text(*tag);
                (tag.trim().to_owned(), told(list))
            })
            .filter(|(_, told)| !told.is_empty())
            .collect();
        Self { turn, of }
    }
}

/// What last turn did to the player's project `app`, the newest first
/// (`0x4588f0`), by its place in `TCHEV`. The original keeps every overrun
/// here, the ones it does not report too. Until a game from an original save
/// has played a turn, what the save told (`saved`) counts as well.
fn project_events(state: &GameState, me: EmpireId, app: usize, saved: &SavedEvents) -> Vec<usize> {
    use moo3_sim::reports::{kind, Value};
    let Some(rules) = state.races.as_ref().map(|r| &r.research) else {
        return Vec::new();
    };
    let Some(id) = rules.applications.get(app).map(|a| &a.id) else {
        return Vec::new();
    };
    if saved.turn == state.turn {
        if let Some(told) = saved.of.get(id.trim()) {
            return told.clone();
        }
    }
    let mut out: Vec<usize> = state
        .reports
        .iter()
        .rev()
        .filter(|r| r.empire == me && matches!(&r.value1, Some(Value::Tech(t)) if t == id))
        .filter_map(|r| {
            Some(match r.kind.as_str() {
                kind::TECH_VISIBLE => 0,
                kind::TECH_PROTOTYPE => 1,
                kind::TECH_AVAILABLE => 2,
                kind::TECH_OVERRUN => 4,
                kind::TECH_POSITIVE_OVERRUN => 5,
                kind::TECH_OVERRUN_UNKNOWN => 6,
                kind::TECH_COMPLETE => 7,
                _ => return None,
            })
        })
        .collect();
    let late = state
        .empire(me)
        .and_then(|e| e.tech.apps.get(app)?.project)
        .is_some_and(|p| p.late);
    if late && !out.contains(&4) {
        // Told before a prototype of the same turn.
        let at = out.iter().position(|e| *e == 1).map_or(0, |p| p + 1);
        out.insert(at, 4);
    }
    out
}

/// The lines under an item's overview on what last turn did to it
/// (`TCHPRJST`, `TCHEV`), or nothing.
fn project_status(
    state: &GameState,
    me: EmpireId,
    names: &Names,
    app: usize,
    saved: &SavedEvents,
) -> String {
    let events = project_events(state, me, app, saved);
    if events.is_empty() {
        return String::new();
    }
    let heading = names
        .strings
        .get("TCHPRJST")
        .unwrap_or("/p/pProject status:/p");
    let lines = events
        .into_iter()
        .map(|e| listed(names, "TCHEV", e, &PROJECT_EVENTS) + "/p");
    std::iter::once(heading.to_owned()).chain(lines).collect()
}

/// The RESEARCH tab's information pane's list: the picture and name,
/// then the description.
pub const INFO_LIST: &str = "UpInfLst";

/// UPCOMING POSSIBILITIES' three boxes.
pub const UPCOMING: [&str; 3] = ["UpPossb0", "UpPossb1", "UpPossb2"];

/// How many of them the original fills (`0x457ebe`); the third stays empty.
const UPCOMING_SHOWN: usize = 2;

/// The technologies the RESEARCH tab offers as upcoming possibilities for
/// `school` (`0x457a00`): those shown but not yet open to research that need
/// a field of the school, less the hidden ones; the first two in the
/// original's map order ([`map_key`]).
pub fn upcoming(state: &GameState, e: &moo3_sim::Empire, school: usize) -> Vec<usize> {
    match &state.races {
        Some(r) => possibilities(&r.research, &e.tech, school),
        None => Vec::new(),
    }
}

/// [`upcoming`] by the rules and the empire's research alone.
fn possibilities(
    rules: &moo3_sim::research::ResearchRules,
    tech: &moo3_sim::research::Research,
    school: usize,
) -> Vec<usize> {
    let mut found: Vec<usize> = rules
        .applications
        .iter()
        .zip(&tech.apps)
        .enumerate()
        .filter(|(_, (rule, app))| {
            app.project
                .is_some_and(|p| p.state == moo3_sim::projects::state::VISIBLE)
                && !rule.hidden
                && rule.requires.iter().any(|r| {
                    r.field
                        .and_then(|f| rules.fields.get(f))
                        .is_some_and(|f| f.school == Some(school))
                })
        })
        .map(|(i, _)| i)
        .collect();
    found.sort_by_key(|&i| map_key(&rules.applications[i].id));
    found.truncate(UPCOMING_SHOWN);
    found
}

/// The RESEARCH tab's school line template (`SchlFndR`, 284 by 25,
/// stacked 3 apart in `SchoolsR`) and how far apart its lines sit.
pub const SCHOOL_LINE: &str = "SchlFndR";
pub const SCHOOL_LINE_STEP: f32 = 28.0;
/// Inside a school line: the funding slider's arrows (left and right
/// edges of the `but_scroll_lt` / `_rt` boxes).
pub const SCHOOL_DOWN: [f32; 2] = [104.0, 119.0];
pub const SCHOOL_UP: [f32; 2] = [192.0, 207.0];
/// Its lock (`but_lock`), and the frame of its slider, arrows and all. The
/// track is a rect without a name in that, so far from its left edge.
pub const SCHOOL_LOCK: &str = "FndLockR";
pub const SCHOOL_BAR: &str = "FundLvlR";
pub const SCHOOL_TRACK_AT: f32 = 16.0;
use crate::school_slider::{HALF as SCHOOL_THUMB, WIDE as SCHOOL_TRACK};

/// The schools in the order the RESEARCH tab lists them, by school: the
/// empire's school map (`0x458de7`), whose ids sit right-aligned in eight
/// bytes and compare from the last letter back. The original's saves
/// keep the map in that order: EB, MC, EN, BS, PS, SS (Economics,
/// Mathematics, Energy, Biology, Physical, Social).
pub fn school_order(state: &GameState) -> Vec<usize> {
    let Some(rules) = state.races.as_ref().map(|r| &r.research) else {
        return Vec::new();
    };
    rules.school_order()
}

pub(crate) use moo3_sim::research::map_key;

/// The RESEARCH tab's school lines as the original fills them
/// (`0x458de7`), in [`school_order`]: the school's name, its funding
/// slider and per cent (`shares`, by school: [`school_shares`]), its lock
/// after this turn's `queued` orders,
/// and a level. The level is the level of
/// the school's last field, as the original's loop leaves it (each
/// matching field overwrites the one before); it skips a field the empire
/// does not hold, so Energy shows no Antaran level.
pub fn school_lines(
    state: &GameState,
    e: &moo3_sim::Empire,
    names: &Names,
    shares: &[u8],
    queued: &[Command],
) -> Vec<View> {
    let Some(rules) = state.races.as_ref().map(|r| &r.research) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let tech = ordered_research(state, e, queued);
    for k in school_order(state) {
        let (Some(rule), Some(s)) = (rules.schools.get(k), tech.schools.get(k)) else {
            continue;
        };
        let to = shares.get(k).copied().unwrap_or(s.slider);
        let level = rules
            .fields
            .iter()
            .zip(&e.tech.fields)
            .filter(|(f, _)| f.held() && f.school == Some(k))
            .map(|(_, f)| f.level)
            .next_back()
            .unwrap_or(0);
        let mut v = View::default();
        v.texts
            .insert("SchlNmeR@0,0".into(), tech_school_name(names, &rule.id));
        v.texts.insert("FndPercR".into(), format!("{to}%"));
        v.texts.insert("SchlNmeR@261,0".into(), format!("L{level}"));
        v.checks.insert("FndLockR".into(), s.locked);
        // The track is green up to the thumb.
        let share = f32::from(to.min(100)) / 100.0;
        v.bars.insert(String::new(), (share, [0, 255, 0]));
        let at = crate::school_slider::along(to).round() - SCHOOL_THUMB;
        v.shift.insert("Thumb".into(), [at, 0.0]);
        out.push(v);
    }
    out
}

/// A line whose thumb is being dragged, its middle `along` the track: the
/// green goes with it, the per cent waits until it is let go.
pub fn drag_school_line(line: &mut View, along: f32) {
    let share = along / SCHOOL_TRACK;
    line.bars.insert(String::new(), (share, [0, 255, 0]));
    line.shift
        .insert("Thumb".into(), [along.round() - SCHOOL_THUMB, 0.0]);
}

/// A school's name as the RESEARCH tab writes it (`wsTechScreen`'s
/// `SchEconB` and the rest: "Economics", not the spreadsheets' "Economics
/// & Business").
pub fn tech_school_name(names: &Names, id: &str) -> String {
    let key = match id.trim() {
        "EB" => "SchEconB",
        "MC" => "SchMathm",
        "EN" => "SchEnerg",
        "BS" => "SchBioSc",
        "PS" => "SchPhySc",
        "SS" => "SchSocal",
        _ => "",
    };
    names
        .strings
        .get(key)
        .map(|w| w.trim().to_owned())
        .unwrap_or_else(|| Names::get(&names.schools, id))
}

/// The empire's research after this turn's queued slider and lock orders,
/// each in its turn.
fn ordered_research<'a>(
    state: &GameState,
    e: &'a moo3_sim::Empire,
    queued: &[Command],
) -> std::borrow::Cow<'a, moo3_sim::research::Research> {
    let mut tech = std::borrow::Cow::Borrowed(&e.tech);
    let Some(rules) = state.races.as_ref().map(|r| &r.research) else {
        return tech;
    };
    let place = |id: &str| rules.schools.iter().position(|s| s.id == id);
    for c in queued {
        match c {
            Command::SetSchoolSlider {
                school,
                slider,
                raw,
            } => {
                if let Some(k) = place(school) {
                    tech.to_mut().set_school_slider(rules, k, *slider, *raw);
                }
            }
            Command::SetSchoolLock { school, locked } => {
                let k = place(school);
                if let Some(s) = k.and_then(|k| tech.to_mut().schools.get_mut(k)) {
                    s.locked = *locked;
                }
            }
            _ => {}
        }
    }
    tech
}

/// The schools' shares of the research, by school, after this turn's queued
/// orders: what the RESEARCH tab opens on.
pub fn school_shares(state: &GameState, e: &moo3_sim::Empire, queued: &[Command]) -> Vec<u8> {
    let tech = ordered_research(state, e, queued);
    tech.schools.iter().map(|s| s.slider).collect()
}

/// A press on the lock of the RESEARCH tab's line `row` (`0x458560`): locks
/// the school's share, or lets it go.
pub fn lock_school(
    state: &GameState,
    e: &moo3_sim::Empire,
    row: usize,
    queued: &[Command],
) -> Option<Command> {
    let rules = &state.races.as_ref()?.research;
    let k = *rules.school_order().get(row)?;
    let locked = ordered_research(state, e, queued).schools.get(k)?.locked;
    Some(Command::SetSchoolLock {
        school: rules.schools.get(k)?.id.clone(),
        locked: !locked,
    })
}

/// The share of the RESEARCH tab's line `row`.
pub fn school_share(state: &GameState, shares: &[u8], row: usize) -> Option<u8> {
    shares.get(*school_order(state).get(row)?).copied()
}

/// Gives the school of the RESEARCH tab's line `row` the share `to`
/// (`0x458440`, `0x458320`), the others that are not locked making room.
pub fn set_school(
    state: &GameState,
    e: &moo3_sim::Empire,
    shares: &mut [u8],
    row: usize,
    to: u8,
    queued: &[Command],
) {
    let Some(rules) = state.races.as_ref().map(|r| &r.research) else {
        return;
    };
    let Some(&k) = rules.school_order().get(row) else {
        return;
    };
    // The line's controls are off while the empire has no research points.
    if shares.len() != rules.schools.len() || e.research == 0 {
        return;
    }
    let tech = ordered_research(state, e, queued);
    tech.move_share(rules, shares, k, to.min(100));
}

/// The orders `e`'s RESEARCH tab gives as it closes (`0x45bae0`): every
/// school's share, line by line. Each makes the others give or take again,
/// so what the game keeps can differ from what the tab showed, as in the
/// original (docs/original-bugs.md, 144). In version 1.3 the shares are
/// written as they are, and a last order splits the turn's points by them.
pub fn school_orders(state: &GameState, e: &moo3_sim::Empire, shares: &[u8]) -> Vec<Command> {
    let Some(rules) = state.races.as_ref().map(|r| &r.research) else {
        return Vec::new();
    };
    let as_shown = !state.edition.is_original();
    let split = as_shown.then(|| Command::SplitResearch {
        points: e.research.clamp(0, i64::from(u32::MAX)) as u32,
    });
    rules
        .school_order()
        .into_iter()
        .filter_map(|k| {
            Some(Command::SetSchoolSlider {
                school: rules.schools.get(k)?.id.clone(),
                slider: *shares.get(k)?,
                raw: as_shown,
            })
        })
        .chain(split)
        .collect()
}

/// A technology's small and large pictures (`IconName` in
/// `TechApplications`; the small one is `<name>_SM`, or `<name>-SM` for
/// Wonder).
pub fn tech_pictures(names: &Names, app: &str) -> Option<[String; 2]> {
    let icon = names
        .tech_icons
        .get(app)
        .filter(|i| !i.is_empty() && *i != "None")?;
    let small = if icon.eq_ignore_ascii_case("wonder") {
        format!("{icon}-SM")
    } else {
        format!("{icon}_SM")
    };
    Some([small, icon.clone()])
}

/// The technologies in RESEARCH ITEMS, in row order.
pub fn research_item_apps(e: &moo3_sim::Empire) -> Vec<usize> {
    e.tech
        .apps
        .iter()
        .enumerate()
        .filter(|(_, a)| {
            a.project
                .is_some_and(|p| p.state == moo3_sim::projects::state::AVAILABLE)
        })
        .map(|(i, _)| i)
        .collect()
}

/// The RESEARCH tab's picks drawn: the picked school marked, the
/// upcoming possibilities named with their pictures, and the picked
/// one's and the picked research item's pictures and descriptions.
pub fn research_details(
    c: &mut ScreenContent,
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    picks: ResearchPicks,
    saved: &SavedEvents,
) {
    let Some(e) = shown_empire(state, player).and_then(|id| state.empire(id)) else {
        return;
    };
    let Some(rules) = state.races.as_ref().map(|r| &r.research) else {
        return;
    };
    c.view.hide.retain(|h| !UPCOMING.contains(&h.as_str()));
    let app_id = |i: usize| rules.applications.get(i).map(|a| a.id.clone());
    let pictures = |i: usize| app_id(i).and_then(|id| tech_pictures(names, &id));
    if let Some(row) = c
        .tables
        .iter_mut()
        .find(|t| t.rect == "SchoolsR")
        .and_then(|t| {
            let row = school_order(state)
                .iter()
                .position(|&k| k == picks.school)?;
            t.rows.get_mut(row)
        })
    {
        row[0] = format!("> {}", row[0]);
    }
    let name = |i: usize| {
        rules
            .applications
            .get(i)
            .map(|a| Names::get(&names.techs, &a.id))
            .unwrap_or_default()
    };
    let text = |i: usize| {
        rules
            .applications
            .get(i)
            .and_then(|a| names.tech_texts.get(&a.id))
            .cloned()
            .unwrap_or_default()
    };
    let shown = upcoming(state, e, picks.school);
    // The box's first line names the school (`UpcomngR`'s first text).
    if let Some(rule) = rules.schools.get(picks.school) {
        c.view
            .texts
            .insert("UpcomngR".into(), tech_school_name(names, &rule.id));
    }
    // Picking a school picks its first possibility (`0x457a00`), whose
    // picture and description fill the information pane (`0x458680`).
    let picked = picks
        .upcoming
        .filter(|i| shown.contains(i))
        .or_else(|| shown.first().copied());
    for (k, rect) in UPCOMING.iter().enumerate() {
        match shown.get(k) {
            Some(&i) => {
                // The picked one is lit, as the original's (no arrow).
                c.view.texts.insert((*rect).into(), name(i));
                if picked == Some(i) {
                    c.view
                        .pictures
                        .insert((*rect).into(), "c4white_semi".into());
                }
                match pictures(i) {
                    Some([small, _]) => {
                        c.view.pictures.insert(format!("{rect}/TechIcnR"), small);
                    }
                    None => c.view.hide.push(format!("{rect}/TechIcnR")),
                }
            }
            None => c.view.hide.push((*rect).into()),
        }
    }
    // The information pane: the picked possibility's picture over the
    // layout's own heading (`TCHINFOR`), then its description.
    match picked {
        Some(i) => {
            c.view.texts.insert("InfoTxtR".into(), text(i));
            c.view.scroll.insert(INFO_LIST.into(), picks.info_bar);
            match pictures(i) {
                Some([_, big]) => {
                    c.view.pictures.insert("TechImgR".into(), big);
                }
                None => c.view.hide.push("TechImgR".into()),
            }
        }
        None => c.view.hide.push("TechImgR".into()),
    }
    // The list picks its first item as it is filled (`0x459463`), so the
    // overview shows that one's until another is picked (`0x4588f0`).
    let items = research_item_apps(e);
    let item = picks
        .item
        .filter(|i| items.contains(i))
        .or_else(|| items.first().copied());
    match item {
        Some(i) => {
            c.view.texts.insert("ItemNmeR".into(), name(i));
            // The description, then what last turn did to the project
            // (`0x4588f0`), scrolling in the pane (`OvervRct`).
            let words = text(i) + &project_status(state, e.id, names, i, saved);
            c.view.texts.insert(OVERVIEW_LIST.into(), words);
            c.view.sizes.insert(OVERVIEW_LIST.into(), [262.0, 115.0]);
            c.view
                .scroll
                .insert(OVERVIEW_LIST.into(), picks.overview_bar);
            match pictures(i) {
                Some([_, big]) => {
                    c.view.pictures.insert("ItemImgR".into(), big);
                }
                None => c.view.hide.push("ItemImgR".into()),
            }
        }
        None => c.view.hide.push("ItemImgR".into()),
    }
}

/// The matrix level row template: one row of up to three technologies of
/// a level, 54 high, stacked in the matrix's list box (`MatrxRct`).
pub const MATRIX_LEVEL: &str = "Technology_MatrixLevel_Template";
pub const MATRIX_ROW_STEP: f32 = 54.0;
/// The matrix's list box and how many rows show in it at once.
pub const MATRIX_LIST: &str = "MatrxRct";
pub const MATRIX_ROWS_SHOWN: usize = 4;
/// A matrix row's three technology boxes (`TechApp%d`): where each starts
/// and ends across the row, from the row's left.
pub const MATRIX_APPS: [[f32; 2]; 3] = [[42.0, 263.0], [264.0, 484.0], [485.0, 705.0]];
/// The matrix's school buttons (`School0R` to `School5R`), by the school
/// each one shows (`0x8fa990`, in the order of the `TechSchools` sheet).
pub const MATRIX_SCHOOLS: [&str; 6] = ["EB", "EN", "BS", "MC", "PS", "SS"];

/// One row of the technology matrix: a level and up to three of the
/// school's technologies at it.
#[derive(Debug, Clone)]
pub struct MatrixRow {
    pub level: u8,
    /// By technology.
    pub apps: Vec<usize>,
    pub view: View,
}

/// The technology matrix's rows for `school` (`0x45a4c0`, `0x459f40`):
/// for every level from 0 to the highest any of the school's
/// technologies needs, rows of three of the technologies needing that
/// level, or one empty row. A technology is shown once it is visible to
/// the empire: ghosted while its fields are not there (state 1), marked
/// "Researching" while being researched (2), plain once known; the mark at
/// its corner says it needs other fields too.
pub fn matrix_rows(
    state: &GameState,
    e: &moo3_sim::Empire,
    names: &Names,
    school: usize,
) -> Vec<MatrixRow> {
    use moo3_sim::projects::state::{AVAILABLE, COMPLETE, VISIBLE};
    let Some(rules) = state.races.as_ref().map(|r| &r.research) else {
        return Vec::new();
    };
    let mut shown: Vec<(usize, u8, u8, bool)> = rules
        .applications
        .iter()
        .zip(&e.tech.apps)
        .enumerate()
        .filter_map(|(i, (rule, app))| {
            let p = app.project?;
            if !(VISIBLE..=COMPLETE).contains(&p.state) || rule.hidden {
                return None;
            }
            let first = rule.requires.first()?;
            let of = first.field.and_then(|f| rules.fields.get(f))?.school;
            // The level is the empire's own (`+0x54` + empire x 12).
            let level = app.first_level;
            (of == Some(school) && level <= 50).then_some((
                i,
                level,
                p.state,
                rule.requires.len() > 1,
            ))
        })
        .collect();
    // A level's known ones come first, then those being researched, then
    // the ghosted: the original goes through them once for each state
    // (`0x45ad40`).
    shown.sort_by_key(|s| std::cmp::Reverse(s.2));
    let top = shown.iter().map(|s| s.1).max().unwrap_or(0);
    let mut out = Vec::new();
    for level in 0..=top {
        let at: Vec<_> = shown.iter().filter(|s| s.1 == level).collect();
        let mut chunks: Vec<&[&(usize, u8, u8, bool)]> = at.chunks(3).collect();
        if chunks.is_empty() {
            chunks.push(&[]);
        }
        for chunk in chunks {
            let mut v = View::default();
            v.texts.insert("LevelRct".into(), format!("L{level}"));
            // The row's left end: `pic_matrixlevel_end01` (`Level_01`).
            v.pictures
                .insert("LevelRct".into(), "pic_matrixlevel_end01".into());
            v.unlit = (0..3)
                .map(|k| format!("TechApp{k}/{MATRIX_PICKED}"))
                .collect();
            let mut apps = Vec::new();
            for k in 0..3 {
                let slot = format!("TechApp{k}");
                let n = k + 1;
                let Some(&&(i, _, st, more)) = chunk.get(k) else {
                    v.unlit.push(format!("{slot}/{MATRIX_UNKNOWN}"));
                    v.hide.extend([
                        format!("ResearcR#{n}"),
                        format!("SecReqsR#{n}"),
                        format!("GhostedR#{n}"),
                        format!("TechIcnR#{n}"),
                    ]);
                    continue;
                };
                apps.push(i);
                let id = &rules.applications[i].id;
                v.texts
                    .insert(matrix_name_rect(k), Names::get(&names.techs, id));
                // One not known yet is on grey, in black words.
                if matches!(st, VISIBLE | AVAILABLE) {
                    v.colours.insert(matrix_name_rect(k), [0; 3]);
                } else {
                    v.unlit.push(format!("{slot}/{MATRIX_UNKNOWN}"));
                }
                match tech_pictures(names, id) {
                    Some([small, _]) => {
                        v.pictures.insert(format!("{slot}/TechIcnR"), small);
                    }
                    None => v.hide.push(format!("TechIcnR#{n}")),
                }
                if st != AVAILABLE {
                    v.hide.push(format!("ResearcR#{n}"));
                }
                if st != VISIBLE {
                    v.hide.push(format!("GhostedR#{n}"));
                }
                if !more {
                    v.hide.push(format!("SecReqsR#{n}"));
                }
            }
            out.push(MatrixRow {
                level,
                apps,
                view: v,
            });
        }
    }
    out
}

/// The tiles of a matrix box that the game shows at run time (`0x459f40`,
/// `0x4599a0`): the grey of one not known yet, and the picked one's light.
pub const MATRIX_UNKNOWN: &str = "InProgrs";
pub const MATRIX_PICKED: &str = "highlite";

/// Where box `k` of a matrix row has its name. The first box's sits a point
/// further right.
pub fn matrix_name_rect(k: usize) -> String {
    let x = if k == 0 { 44 } else { 43 };
    format!("TechApp{k}/TechNmeR@{x},4")
}

/// The matrix's list in its box, which scrolls by pixels (`SCRRHOOK`).
pub fn matrix_fit(rows: usize) -> Fit {
    Fit::even(rows, MATRIX_ROW_STEP, 220.0).on_track(191.0)
}

/// The row the matrix first shows at the top (`0x45a4c0`): the last row
/// with a known technology, or as near it as the list's end lets it.
pub fn matrix_first_row(state: &GameState, e: &moo3_sim::Empire, rows: &[MatrixRow]) -> usize {
    use moo3_sim::projects::state::COMPLETE;
    let known = |i: &usize| {
        e.tech
            .apps
            .get(*i)
            .and_then(|a| a.project)
            .is_some_and(|p| p.state == COMPLETE)
    };
    let _ = state;
    rows.iter()
        .rposition(|r| r.apps.iter().any(known))
        .unwrap_or(0)
}

/// The row at the top of the matrix once technology `app` was followed
/// there (`0x45a4c0`): its own.
pub fn matrix_row_of(rows: &[MatrixRow], app: usize) -> Option<usize> {
    rows.iter().position(|r| r.apps.contains(&app))
}

/// The sim's school a matrix school button (`School%dR`) shows.
pub fn matrix_button_school(state: &GameState, button: usize) -> Option<usize> {
    let rules = &state.races.as_ref()?.research;
    let id = MATRIX_SCHOOLS.get(button)?;
    rules.schools.iter().position(|s| s.id == *id)
}

/// The matrix panel's school buttons (`School0R` to `School5R`) name
/// their schools in short; this finds the sim's school a label starts.
pub fn matrix_school(names: &Names, state: &GameState, label: &str) -> Option<usize> {
    let rules = &state.races.as_ref()?.research;
    let key: String = label
        .chars()
        .take(3)
        .collect::<String>()
        .to_ascii_lowercase();
    rules.schools.iter().position(|s| {
        Names::get(&names.schools, &s.id)
            .to_ascii_lowercase()
            .starts_with(&key)
    })
}

/// The empires the MATRIX tab's VIEW BY box lists (`0x45b4f0`): the
/// player's own, then every empire it has relations with, by slot.
pub fn matrix_empires(state: &GameState, me: EmpireId) -> Vec<EmpireId> {
    let others = state.empires.iter().map(|e| e.id);
    std::iter::once(me)
        .chain(others.filter(|e| *e != me && state.diplomacy.relation(me, *e).is_some()))
        .collect()
}

/// The strings on what each school studies (`0x8fa9c0`), by
/// [`MATRIX_SCHOOLS`].
const SCHOOL_TEXTS: [&str; 6] = [
    "SchEconD", "SchEnerD", "SchBioSD", "SchMathD", "SchPhySD", "SchSocaD",
];

/// The heading over a picked technology (`0x4599a0`): its name and level
/// (`TCHNAMEF`), and the other fields it needs (`TCHREQRS`, `TCHADDRQ`).
fn matrix_tech_heading(
    rules: &moo3_sim::research::ResearchRules,
    e: &moo3_sim::Empire,
    names: &Names,
    i: usize,
) -> String {
    let Some(rule) = rules.applications.get(i) else {
        return String::new();
    };
    let level = e.tech.apps.get(i).map_or(0, |a| a.first_level);
    let others: Vec<String> = rule
        .requires
        .iter()
        .skip(1)
        .filter_map(|r| {
            let field = rules.fields.get(r.field?)?;
            Some(
                worded(names, "TCHADDRQ", "%fieldName% L%level%")
                    .replace("%fieldName%", &Names::get(&names.fields, &field.id))
                    .replace("%level%", &r.level.to_string()),
            )
        })
        .collect();
    let (key, or) = if others.is_empty() {
        ("TCHNAMEF", "%techName%, LEVEL %levelNum%")
    } else {
        ("TCHREQRS", "%techName%, LEVEL %levelNum% Req.: %addReqs%")
    };
    worded(names, key, or)
        .replace("%techName%", &Names::get(&names.techs, &rule.id))
        .replace("%levelNum%", &level.to_string())
        .replace("%addReqs%", &others.join(", "))
}

/// The technology MATRIX panel around its rows ([`matrix_rows`]) for the
/// technology of `viewed`: the picked school's button down, and SELECTED
/// ITEM INFORMATION for the picked technology, or else for the school's
/// field (`0x45a4c0`), its text where `bar` has it.
pub fn matrix_content(
    state: &GameState,
    viewed: Option<EmpireId>,
    names: &Names,
    school: usize,
    pick: Option<usize>,
    bar: Bar,
) -> ScreenContent {
    let mut c = ScreenContent::default();
    let e = viewed.and_then(|id| state.empire(id));
    let rules = state.races.as_ref().map(|r| &r.research);
    // The picked school's button is down, and the bar under the buttons
    // moves under it (`0x45a4c0` moves `FieldBar` into the button).
    let button = rules
        .and_then(|r| r.schools.get(school))
        .and_then(|s| MATRIX_SCHOOLS.iter().position(|id| *id == s.id))
        .unwrap_or(0);
    c.view.buttons.insert(format!("School{button}R"), 2);
    const BUTTON_X: [f32; 6] = [7.0, 253.0, 376.0, 130.0, 499.0, 622.0];
    c.view
        .shift
        .insert("FieldBar".into(), [BUTTON_X[button] - BUTTON_X[0], 0.0]);
    let (Some(e), Some(rules)) = (e, rules) else {
        return c;
    };
    c.view
        .texts
        .insert(MATRIX_EMPIRE_BOX.into(), e.name.clone());
    // The game lengthens the information's list to its words, which
    // scroll in their box.
    c.view.sizes.insert(MATRIX_INFO_LIST.into(), [454.0, 85.0]);
    c.view.scroll.insert(MATRIX_INFO_LIST.into(), bar);
    let text = |i: usize| {
        rules
            .applications
            .get(i)
            .and_then(|a| names.tech_texts.get(&a.id))
            .cloned()
            .unwrap_or_default()
    };
    match pick.and_then(|i| rules.applications.get(i).map(|a| (i, a))) {
        Some((i, app)) => {
            c.view
                .texts
                .insert("Header#2".into(), matrix_tech_heading(rules, e, names, i));
            c.view.texts.insert(MATRIX_INFO_LIST.into(), text(i));
            match tech_pictures(names, &app.id) {
                Some([_, big]) => {
                    c.view.pictures.insert("FieldBpR".into(), big);
                }
                None => c.view.hide.push("FieldBpR".into()),
            }
        }
        None => {
            // The school's field: its level and how far to the next
            // (`TCHMSCHF`), what the school studies, and its picture.
            c.view.texts.insert(
                MATRIX_INFO_LIST.into(),
                worded(names, SCHOOL_TEXTS[button], ""),
            );
            let field = rules
                .fields
                .iter()
                .zip(&e.tech.fields)
                .find(|(f, _)| f.school == Some(school));
            if let (Some(s), Some((rule, f))) = (rules.schools.get(school), field) {
                let next = moo3_sim::research::level_cost(rule, f.level.saturating_add(1));
                let done = if next > 0 {
                    // Cut, not rounded (`0x45abaf`).
                    let left = (f.cost - f.points) as f64 / next as f64;
                    ((1.0 - left) * 100.0).min(100.0) as f32 as i64
                } else {
                    0
                };
                c.view.texts.insert(
                    "Header#2".into(),
                    format!(
                        "{}, Current Level: {}, Next Level: {done}% done.",
                        tech_school_name(names, &s.id),
                        f.level
                    ),
                );
                match names.field_icons.get(&rule.id).filter(|i| !i.is_empty()) {
                    Some(icon) => {
                        c.view.pictures.insert("FieldBpR".into(), icon.clone());
                    }
                    None => c.view.hide.push("FieldBpR".into()),
                }
            }
        }
    }
    c
}

/// The system panel's list of planets and task forces, and its DEPLOY
/// TASK FORCE button.
pub const SYSTEM_LIST: &str = "SInfoRct";
pub const DEPLOY: &str = "DspTFBtn";
/// The panel's CREATE GROUND TRANSPORT button.
pub const GROUND_TRANSPORT: &str = "DspGFBtn";

/// Whether the viewer can form task forces at `star`: it gathers its fleets
/// there (its capital's system, or one with a Mobilization Center).
pub fn gathers(state: &GameState, star: usize, viewer: EmpireId) -> bool {
    moo3_sim::military_ai::gathering_systems(state, viewer).contains(&star)
}

/// The fleets once the viewer's queued orders have formed their task
/// forces.
pub(crate) fn fleets_after(
    state: &GameState,
    viewer: EmpireId,
    queued: &[Command],
) -> Option<moo3_sim::fleet::Fleets> {
    let e = state.empire(viewer)?;
    let rules = state.fleet_rules.as_ref()?;
    Some(moo3_sim::military_ai::fleets_after(
        state, viewer, rules, &e.designs, queued,
    ))
}

/// The ground units in the player's pool that queued orders already take.
pub(crate) fn queued_units(queued: &[Command]) -> Vec<u32> {
    let units = queued.iter().filter_map(|c| match c {
        Command::FormTransport { units, .. }
        | Command::LoadTroops { units, .. }
        | Command::GarrisonTroops { units, .. } => Some(units),
        Command::FormChosenTaskForce { army, .. } => army.as_ref().map(|a| &a.units),
        _ => None,
    });
    units.flatten().copied().collect()
}

/// The planet whose orbit `orbit` of `star` one of `viewer`'s task forces
/// is sent to settle, or will be by a queued order.
pub fn settling(
    state: &GameState,
    star: usize,
    orbit: u8,
    viewer: EmpireId,
    queued: &[Command],
) -> bool {
    settlers_sent(state, star, orbit, viewer, queued) != [false; 2]
}

/// The planet a task force is to settle once this turn's orders are in: a
/// ship sent this turn can be called back, and one called back sent again.
pub fn settles_at(
    t: &moo3_sim::fleet::TaskForce,
    queued: &[Command],
) -> Option<(moo3_core::StarId, u8)> {
    queued.iter().fold(t.colonize, |now, c| match c {
        Command::Colonize {
            task_force,
            star,
            orbit,
        } if *task_force == t.id => Some((*star, *orbit)),
        Command::CallBackSettlers { task_force } | Command::ClearDuty { task_force }
            if *task_force == t.id =>
        {
            None
        }
        _ => now,
    })
}

/// The same, by what goes there: a colony ship, an outpost ship.
pub fn settlers_sent(
    state: &GameState,
    star: usize,
    orbit: u8,
    viewer: EmpireId,
    queued: &[Command],
) -> [bool; 2] {
    let mut sent = [false; 2];
    let outposts = |s: &moo3_sim::fleet::Ship| {
        let design = state.empire(s.owner);
        let design = design.and_then(|e| e.designs.get(usize::from(s.design)));
        design.is_some_and(|d| d.colony_pods == 0 && d.outpost_pods > 0)
    };
    let target = Some((moo3_core::StarId(star as u32), orbit));
    for t in &state.fleets.task_forces {
        if t.owner != viewer || !t.active() || settles_at(t, queued) != target {
            continue;
        }
        let rings = t.rings.core.iter().chain(&t.rings.escorts);
        let ships = rings.chain(&t.rings.pickets);
        let mut ships = ships.filter_map(|id| state.fleets.ships.get(id.0 as usize));
        let outpost = ships.any(|s| !s.gone && outposts(s));
        sent[usize::from(outpost)] = true;
    }
    // Its system ships too, by their latest order.
    let ships = state.fleets.ships.iter();
    for s in ships.filter(|s| s.owner == viewer && !s.gone && s.star.0 as usize == star) {
        let last = queued.iter().rev().find_map(|c| match c {
            Command::SettleInSystem { ship, orbit } if *ship == s.id => Some(*orbit),
            _ => None,
        });
        if last.unwrap_or(s.settle) == Some(orbit) {
            sent[usize::from(outposts(s))] = true;
        }
    }
    sent
}

/// The task force an attack on a planet is ordered to, with the planet.
pub fn attack_of(c: &Command) -> Option<(moo3_core::TaskForceId, moo3_core::StarId, u8)> {
    match *c {
        Command::LandTroops {
            task_force,
            star,
            orbit,
        }
        | Command::Bombard {
            task_force,
            star,
            orbit,
            ..
        }
        | Command::DestroyPlanet {
            task_force,
            star,
            orbit,
        } => Some((task_force, star, orbit)),
        _ => None,
    }
}

/// What the viewer's queued orders do to the planet at `orbit` of `star`,
/// the worst of them.
fn attack_shown(star: usize, orbit: u8, queued: &[Command]) -> Option<&'static str> {
    let at = Some((moo3_core::StarId(star as u32), orbit));
    let here = queued
        .iter()
        .filter(|c| attack_of(c).map(|(_, s, o)| (s, o)) == at);
    here.map(|c| match c {
        Command::DestroyPlanet { .. } => (2, "Destroy"),
        Command::LandTroops { .. } => (1, "Invade"),
        _ => (0, "Bomb"),
    })
    .max()
    .map(|(_, word)| word)
}

/// Whether the planet is `viewer`'s migration target, or will be by a
/// queued order.
pub fn migration_target(
    planet: &moo3_sim::system::Planet,
    star: usize,
    viewer: EmpireId,
    queued: &[Command],
) -> bool {
    let ordered = queued.iter().rev().find_map(|c| match c {
        Command::SetMigrationTarget { star: s, orbit, on }
            if s.0 as usize == star && *orbit == planet.orbit =>
        {
            Some(*on)
        }
        _ => None,
    });
    ordered.unwrap_or(viewer.0 < 32 && planet.migration_targets & (1 << viewer.0) != 0)
}

/// Whether a click on `star` opens the system panel (`SectorLevel_SystemInfo`)
/// for `viewer`, or only the small marker (`GalaxyLevel_SystemInfo`): ring
/// and name. `0x56edc0` opens the panel only when the star's map entry flag
/// (`+0x28`) is set, the flag that also names the star on the map
/// (`0x565380`, [`crate::scene::star_label`]): the viewer has explored it,
/// or an empire holding a planet there is in contact with the viewer. It
/// does not look at the star's kind, so black holes, neutron stars and
/// wormholes go by the same rule.
pub fn panel_opens(state: &GameState, star: usize, viewer: Option<EmpireId>) -> bool {
    crate::scene::star_label(state, moo3_core::StarId(star as u32), viewer).is_some()
}

/// What the panel shows but for its empires' lines ([`system_civs`]) and
/// its ring ([`domination_ring`]): the star's name, its class
/// (`StarTypT`), and its buttons, grey where the viewer cannot gather
/// forces ([`gathers`], the system's slot 27, `0x6db980`).
pub fn system_content(state: &GameState, star: usize, viewer: Option<EmpireId>) -> ScreenContent {
    let mut view = View::default();
    let name = state.galaxy.names.get(star).cloned().unwrap_or_default();
    view.texts.insert("Top".into(), name);
    view.texts.insert("Top#2".into(), class_at(state, star));
    // The original's list shows its scroll bar only when it is needed.
    view.hide.extend(LIST_BAR.map(String::from));
    if !viewer.is_some_and(|v| gathers(state, star, v)) {
        view.buttons.insert(DEPLOY.into(), 3);
        view.buttons.insert(GROUND_TRANSPORT.into(), 3);
    }
    ScreenContent {
        view,
        tables: Vec::new(),
    }
}

/// The rects of the scroll bar in `SInfoRct`.
const LIST_BAR: [&str; 3] = ["@161,15.5", "@161,0", "@161,145"];
/// Its thumb, and how high the thumb's track is.
pub const SYSTEM_THUMB: &str = "SInfoThm";
pub const SYSTEM_TRACK: f32 = 130.0;

/// Shows that bar, for a list longer than its box.
pub fn show_list_bar(view: &mut View) {
    view.hide.retain(|h| !LIST_BAR.contains(&h.as_str()));
}

fn class_at(state: &GameState, star: usize) -> String {
    let system = state.galaxy.systems.get(star).and_then(|s| s.as_ref());
    system.map(|s| star_class(&s.star)).unwrap_or_default()
}

/// What the small marker writes beside the ring (`0x56edc0`): the star's
/// name if the map names it for the viewer, or if it is a black hole or a
/// neutron star (slot 22, `0x6c9210` and `0x6c93e0`, is 1 for them and 0
/// for a star, `0x4106a0`); else only its class.
pub fn marker_words(state: &GameState, star: usize, viewer: Option<EmpireId>) -> String {
    let special = state
        .galaxy
        .stars
        .get(star)
        .is_some_and(|s| s.kind != moo3_sim::galaxy::StarKind::Normal);
    if special || panel_opens(state, star, viewer) {
        state.galaxy.names.get(star).cloned().unwrap_or_default()
    } else {
        class_at(state, star)
    }
}

/// The word the star system screen adds to a planet's name for the
/// viewer's attacks there or a battle on it. The original says neither
/// here; the marks it does show are [`crate::system_screen::orbit_marks`].
pub fn planet_word(
    state: &GameState,
    star: usize,
    orbit: u8,
    viewer: EmpireId,
    queued: &[Command],
) -> Option<&'static str> {
    let battle = || crate::ground_window::battle(state, star, orbit, viewer);
    attack_shown(star, orbit, queued).or_else(|| battle().then_some("Battle"))
}

/// The temperatures of the spectral classes' ten subclasses (`0x8febe0`).
const SUBCLASSES: [(char, [i64; 10]); 7] = [
    (
        'O',
        [0, 0, 0, 58000, 54000, 50000, 46000, 42000, 38000, 34000],
    ),
    (
        'B',
        [
            30000, 28000, 26000, 24000, 22000, 20000, 18000, 16000, 14000, 12000,
        ],
    ),
    (
        'A',
        [10000, 9750, 9500, 9250, 9000, 8750, 8500, 8250, 8000, 7750],
    ),
    (
        'F',
        [7500, 7350, 7200, 7050, 6900, 6750, 6600, 6450, 6300, 6150],
    ),
    (
        'G',
        [6000, 5900, 5800, 5700, 5600, 5500, 5400, 5300, 5200, 5100],
    ),
    (
        'K',
        [5000, 4850, 4700, 4550, 4400, 4250, 4100, 3950, 3800, 3650],
    ),
    (
        'M',
        [3500, 3350, 3200, 3050, 2900, 2750, 2600, 2450, 2300, 2150],
    ),
];

/// The spectral class with its subclass. The original's stars keep only
/// the letter, and it finds the digit by the star's temperature; one that
/// is in none of its rows gets a 10 (`0x490220`). A star the port made has
/// its digit already.
fn spectral_code(info: &moo3_sim::system::StarInfo) -> String {
    let code = &info.spectral;
    let row = SUBCLASSES.iter().find(|r| code.starts_with(r.0));
    match row {
        Some((_, warm)) if code.len() == 1 => {
            let digit = warm.iter().position(|&t| t == info.temperature);
            format!("{code}{}", digit.unwrap_or(10))
        }
        _ => code.clone(),
    }
}

/// A star's class as the system panel's title shows it (`SUNCLS_D`,
/// `0x490220`): spectral class, luminosity class, then the two in words,
/// such as "G2 V (Yellow Dwarf)".
pub fn star_class(info: &moo3_sim::system::StarInfo) -> String {
    let colour = match info.spectral.chars().next() {
        Some('O') => "Violet-White",
        Some('B') => "Blue-White",
        Some('A') => "White",
        Some('F') => "Yellow-White",
        Some('G') => "Yellow",
        Some('K') => "Orange",
        Some('M') => "Red",
        _ => "",
    };
    let size = match info.luminosity_class.as_str() {
        "IA" | "Ia" => "Hypergiant",
        "IB" | "Ib" => "Supergiant",
        "II" => "Bright Giant",
        "III" => "Giant",
        "IV" => "Sub Giant",
        "V" => "Dwarf",
        _ => "",
    };
    let words = format!("{colour} {size}");
    let words = words.trim();
    let code = format!("{} {}", spectral_code(info), info.luminosity_class);
    if words.is_empty() {
        code.trim().to_owned()
    } else {
        format!("{} ({words})", code.trim())
    }
}

/// One empire's line in the system panel (`SectorLevel_CivForcesInfo_Template`,
/// filled by `0x56edc0`): its flag, its name, its colonies and outposts
/// there and its ships there.
#[derive(Debug, Clone, PartialEq)]
pub struct CivLine {
    pub owner: EmpireId,
    pub name: String,
    pub flag: u8,
    pub colour: u8,
    pub colonies: usize,
    pub outposts: usize,
    pub ships: usize,
    /// In 1.3: it holds a planet there, as the map tells, but the player has
    /// not explored the star and so does not know how many.
    pub unexplored: bool,
}

impl CivLine {
    /// Its line of planets: colonies, then outposts.
    pub fn planets(&self) -> String {
        if self.unexplored {
            "Planets: ?, ?".into()
        } else {
            format!("Planets: {}, {}", self.colonies, self.outposts)
        }
    }
}

/// How far apart the empires' lines are: the template's 32 and the 5 of
/// the list's `AUTOSTCK`.
pub const CIV_LINE: f32 = 37.0;

/// The empires at `star`, as `0x56edc0` lists them: up to three of those
/// with the most planets, then those that only hold regions on planets
/// nobody owns (the second number, `0x6ad800`), then those with only ships.
/// Its ships are an empire's system ships there (`0x6dadb0`) and those of
/// its task forces at the star (`0x49ca90`), not the star ships in its
/// reserve. The original asks nothing about what the viewer knows, so the
/// panel of any star that opens one tells every empire's figures. In 1.3
/// only the planets and ships `viewer` has found count ([`crate::found`]),
/// and an empire it has met that holds a planet not found has a line without
/// figures: the map names the star for it ([`panel_opens`]).
pub fn system_civs(state: &GameState, star: usize, viewer: Option<EmpireId>) -> Vec<CivLine> {
    let star_id = moo3_core::StarId(star as u32);
    let mut found: std::collections::BTreeMap<EmpireId, [usize; 3]> = Default::default();
    let system = state.galaxy.systems.get(star).and_then(|s| s.as_ref());
    let mut unexplored: Vec<EmpireId> = Vec::new();
    for p in system.iter().flat_map(|s| &s.planets) {
        if !crate::found::planet(state, viewer, p) {
            let holders = p.owner.into_iter().chain(p.settlers());
            unexplored.extend(
                holders.filter(|&e| viewer.is_some_and(|v| crate::scene::met(state, v, e))),
            );
            continue;
        }
        match p.owner {
            Some(e) if p.outpost.is_none() => found.entry(e).or_default()[0] += 1,
            Some(e) => found.entry(e).or_default()[1] += 1,
            None => {
                for e in p.settlers() {
                    found.entry(e).or_default()[1] += 1;
                }
            }
        }
    }
    for &e in &unexplored {
        found.entry(e).or_default();
    }
    let sees = crate::found::task_forces(state, viewer);
    let sees_ship = crate::found::system_ships(state, viewer, star_id);
    for s in &state.fleets.ships {
        if s.gone || s.star != star_id {
            continue;
        }
        let there = match s.task_force {
            Some(t) => {
                let tf = state.fleets.task_forces.get(t.0 as usize);
                tf.is_some_and(|f| f.travel.is_none() && !f.expedition && sees(f))
            }
            None => {
                let designs = state.empire(s.owner).map(|e| &e.designs);
                let d = designs.and_then(|d| d.get(usize::from(s.design)));
                d.is_some_and(|d| d.kind == moo3_sim::fleet::HullKind::System) && sees_ship(s)
            }
        };
        if there {
            found.entry(s.owner).or_default()[2] += 1;
        }
    }
    let mut order: Vec<EmpireId> = Vec::new();
    let mut most: Vec<EmpireId> = found.keys().copied().filter(|e| found[e][0] > 0).collect();
    most.sort_by_key(|e| std::cmp::Reverse(found[e][0]));
    order.extend(most.into_iter().take(3));
    for e in found.keys().filter(|e| unexplored.contains(e)) {
        if !order.contains(e) {
            order.push(*e);
        }
    }
    for k in [1, 2] {
        for (e, counts) in &found {
            if counts[k] > 0 && !order.contains(e) {
                order.push(*e);
            }
        }
    }
    let line = |(i, e): (usize, EmpireId)| {
        let empire = state.empire(e)?;
        let [colonies, outposts, ships] = found[&e];
        Some(CivLine {
            owner: e,
            name: empire.name.clone(),
            flag: empire.flag,
            colour: empire.colour,
            // One past the third has lost its count of planets.
            colonies: if i < 3 { colonies } else { 0 },
            outposts,
            ships,
            unexplored: unexplored.contains(&e),
        })
    };
    order.into_iter().enumerate().filter_map(line).collect()
}

/// The rows of the map between the bars at the top and the bottom.
pub const MAP_ROWS: (f32, f32) = (54.0, 555.0);
/// The rows a screen over the game's dims, and how opaque the black over
/// them is: measured on cthis's picture of the original's GROUND FORCES,
/// where white shows 57 and the bars at the top and the bottom are as ever.
pub const DIMMED: (f32, f32) = (21.0, 555.0);
pub const DIM: u8 = 198;
/// What darkens the whole screen behind the panels that save and load:
/// a quarter of its light is left (QA's pictures of the original).
pub const SHADE: u8 = 191;
/// The only parts of the panel that take a press: the rects whose
/// `EUINSLCT` is 2. The title, the list, the frame and the ring are 3, which
/// leaves it to the map under them (`0x70bdb0`).
pub const PANEL_BUTTONS: [&str; 2] = [DEPLOY, GROUND_TRANSPORT];

/// The panel's rect for the ring round its star.
pub const RING: &str = "DomRingR";
pub const RING_PICTURE: &str = "pic_dominationring";

/// Colours the white ring by who holds the star's planets, as `0x56edc0`
/// does: each empire's share of `planets`, from the right and clockwise,
/// up to three of them; what nobody holds stays white.
pub fn domination_ring(image: &mut crate::image::Image, planets: usize, civs: &[CivLine]) {
    let (w, h) = (image.width as i64, image.height as i64);
    let mut degree = 0i64;
    for civ in civs.iter().take(3).filter(|c| c.colonies > 0) {
        let Some(c) = crate::scene::player_colour(civ.colour) else {
            continue;
        };
        let rgb = [0, 1, 2].map(|k| (c[k] * 255.0).round() as u8);
        let share = civ.colonies as f32 / planets.max(1) as f32 * 360.0;
        let end = (share + degree as f32).round_ties_even() as i64;
        for d in degree..end {
            let (sin, cos) = (d as f32).to_radians().sin_cos();
            for r in 1..(w as f64 * 0.5 + 1.0).round_ties_even() as i64 {
                let at = |middle: i64, part: f32| {
                    (middle as f32 + r as f32 * part + 0.5).round_ties_even() as i64
                };
                let (x, y) = (at(w / 2, cos).max(0), at(h / 2, sin).max(0));
                if x >= w || y >= h {
                    continue;
                }
                let px = &mut image.rgba[((y * w + x) * 4) as usize..][..4];
                if px[3] != 0 {
                    px[..3].copy_from_slice(&rgb);
                }
            }
        }
        degree = degree.max(end);
    }
}

/// The main screen's TURN button, which ends the turn.
pub const END_TURN: &str = "DoneBtn";

/// The marker on the selected star: a target animation (`AnimTarg`, 46
/// pixels square at 159, 77) with the system's name to its left.
pub const SELECTION: &str = "GalaxyLevel_SystemInfo";
/// The middle of `AnimTarg`, which goes on the star.
pub const SELECTION_CENTRE: [f32; 2] = [182.0, 100.0];

/// Parts of the layout the original only shows on demand: the game menu's
/// list, the multiplayer chat and a fleet's arrival time.
const HIDDEN: &[&str] = &["GMenuDsp", "ChatDspR", "TFrcsETA"];

/// What an empire's planets produce this turn: food, minerals, industry,
/// summed by whole numbers (`0x450220`): each planet's food and minerals
/// rounded (`0x6f3b50`), its industry cut (`0x699570`, `0x6f3b30`).
pub fn production(state: &GameState, empire: EmpireId) -> [i64; 3] {
    let mut sum = [0i64; 3];
    for e in owned_ledgers(state, empire) {
        sum[0] += e.bio.round();
        sum[1] += e.minerals.round();
        sum[2] += e.industry.trunc();
    }
    sum
}

/// What an empire's planets need this turn, each planet's rounded and
/// summed as [`production`]: food (ledger `+0x00` + `+0x10`) and minerals
/// (`+0x08` + `+0x18`).
pub fn needs(state: &GameState, empire: EmpireId) -> [i64; 2] {
    let mut sum = [0i64; 2];
    for e in owned_ledgers(state, empire) {
        sum[0] += (e.bio_food_needed + e.industry_bio_wanted).round();
        sum[1] += (e.mineral_food_needed + e.industry_minerals_wanted).round();
    }
    sum
}

fn owned_ledgers(
    state: &GameState,
    empire: EmpireId,
) -> impl Iterator<Item = &moo3_sim::economy::Ledger> {
    state
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|s| &s.planets)
        .filter(move |p| p.owner == Some(empire))
        .map(|p| &p.economy)
}

/// The battles of the turn `viewer` fought in, its own side first.
pub fn own_battles(
    battles: &[moo3_sim::battle::BattleRecord],
    viewer: EmpireId,
) -> Vec<moo3_sim::battle::BattleRecord> {
    battles
        .iter()
        .filter_map(|b| b.side_of(viewer).map(|side| (b, side)))
        .map(|(b, side)| {
            let mut b = b.clone();
            if side == 1 {
                b.empires.swap(0, 1);
                b.ships.swap(0, 1);
                b.planets.swap(0, 1);
                b.hull.swap(0, 1);
                b.lost.swap(0, 1);
                b.retreated.swap(0, 1);
                b.allies.swap(0, 1);
            }
            b
        })
        .collect()
}

/// The music the battle results open to (`0x488530`, space battles):
/// battles won and drawn against battles lost, the victory theme when
/// more were won or drawn, defeat when more were lost, the build-up
/// theme when as many. `None` without battles.
pub fn battle_mood(
    battles: &[moo3_sim::battle::BattleRecord],
    viewer: EmpireId,
) -> Option<moo3_data::music::Mood> {
    use moo3_data::music::Mood;
    if battles.is_empty() {
        return None;
    }
    let (mut won, mut lost) = (0usize, 0usize);
    for b in battles {
        match b.winner {
            Some(w) if b.side_of(w) == b.side_of(viewer) => won += 1,
            Some(_) => lost += 1,
            // A draw counts with the wins.
            None => won += 1,
        }
    }
    Some(match won.cmp(&lost) {
        std::cmp::Ordering::Less => Mood::Defeat,
        std::cmp::Ordering::Greater => Mood::Victory,
        std::cmp::Ordering::Equal => Mood::Buildup,
    })
}

/// The screen a network game shows while the other players finish their
/// turn (`Waiting.dat`, filled by `0x4c47a0`): a title, a line for each
/// person, and one that counts the computer's empires.
pub const WAIT_PLAYERS: &str = "WaitPlyr";
/// Its lines, `Title1` to `Title10`.
const WAIT_LINES: usize = 10;
/// The title while the turn's orders come in (`waitProc`, `0x4c4510`).
const WAIT_TITLE: (&str, &str) = ("GWTITLE3", "Empire Turn Commands");
const WAIT_COMPUTERS: (&str, &str) = ("GWREMAIN", "Remaining computer empires: ");
/// How far below its usual place the chat panel is on that screen
/// (`MpyChatR` at 127,408, `ChatDspR` at 127,22).
pub const WAIT_CHAT: [f32; 2] = [0.0, 386.0];
/// A name's colour before and after its player has ended the turn: the
/// 15-bit `0x6400` and `0x0320`.
const NOT_ENDED: [u8; 3] = [206, 0, 0];
const ENDED: [u8; 3] = [0, 206, 0];
/// The box that says the network game stopped, its button, and its words
/// (`0x4bdc00`).
pub const NET_LOST: &str = "NetworkDisconnected_Error";
pub const NET_LOST_OK: &str = "CnfrmRct";
pub const NET_LOST_BOX: &str = "NetDiscR";
/// The colour inside it, over a dark screen.
pub const NET_LOST_FILL: [u8; 4] = [38, 78, 79, 255];
/// What the chat panel says under it: the game goes on without the others.
pub const ALONE_HERE: &str = "The game goes on here alone; save it to keep it.";
/// The host is gone, and the other players may come in again.
pub const ALONE_LINES: [&str; 2] = [
    ALONE_HERE,
    "The other players can join it again over the network.",
];
/// The others play on without this machine, which was away.
pub const GIVEN_UP_LINES: [&str; 3] = [
    "The others play on without you: this computer did not answer.",
    "To play with them again, join their game from MULTI-PLAYER.",
    ALONE_HERE,
];
/// The same where this machine was there all the time.
pub const CUT_OFF_LINES: [&str; 3] = [
    "This computer lost touch with the host, and the others play on without you.",
    GIVEN_UP_LINES[1],
    ALONE_HERE,
];
/// What the chat panel says, and a battle's screens, after the empire's name,
/// when the host or another player has said nothing for a while, and when they
/// do again.
pub const HOST_SILENT: &str =
    "hosts the game and is not answering. After a minute the game goes on without them.";
pub const PLAYER_SILENT: &str = "is not answering. After a minute the computer plays their empire.";
pub const ANSWERS: &str = "is answering again.";
/// What follows the name of a player who is silent while the others wait.
const NOT_ANSWERING: &str = "(not answering)";
/// What the chat panel says when the host has gone and this player hosts the
/// game, and after the empire's name when another does.
pub const YOU_HOST: &str = "You host the game now; it goes on as before.";
pub const NEW_HOST: &str = "hosts the game now; it goes on as before.";
/// This computer hosts and was away, and nobody plays on without it.
pub const WOKE: &str = "This computer did not answer for a while, and the other players are gone.";
/// What the chat panel says when a player leaves, after their empire's
/// name (`0x4c6ac0`).
pub const PLAYER_LEFT: (&str, &str) = (
    "MLTPLRDC",
    "has disconnected. Empire is reverting to AI control.",
);

/// [`WAIT_PLAYERS`]'s words, `ended` being the empires whose players have
/// ended their turn and `silent` those whose players do not answer.
pub fn wait_players(
    state: &GameState,
    ended: &std::collections::BTreeSet<EmpireId>,
    [back, gone]: [&std::collections::BTreeSet<EmpireId>; 2],
    silent: &std::collections::BTreeMap<EmpireId, bool>,
    words: &dyn Fn(&str) -> Option<String>,
) -> View {
    // The New Orions count too (slot 0, a computer's).
    let living = || state.empires.iter().filter(|e| e.alive);
    // The turn hands over the empires of players who came `back` or are
    // `gone`: until it is played the state still says whose they were.
    let person = |e: &&moo3_sim::Empire| match e.controller {
        moo3_sim::Controller::Human => !gone.contains(&e.id),
        _ => back.contains(&e.id),
    };
    let people = living()
        .filter(person)
        .map(|e| match silent.contains_key(&e.id) {
            true => (format!("{} {NOT_ANSWERING}", e.name.trim()), false),
            false => (e.name.clone(), ended.contains(&e.id)),
        });
    // They order once everyone's turn is in.
    let computers = living().filter(|e| !person(e)).count();
    wait_lines(WAIT_TITLE, people, computers, words)
}

/// [`WAIT_PLAYERS`]'s lines (`0x4c47a0`): the title, each person and whether
/// they are done, and how many `computers` are not.
fn wait_lines(
    title: (&str, &str),
    people: impl Iterator<Item = (String, bool)>,
    computers: usize,
    words: &dyn Fn(&str) -> Option<String>,
) -> View {
    let mut view = View::default();
    let word = |(key, plain): (&str, &str)| words(key).unwrap_or_else(|| plain.to_owned());
    let mut line = |n: usize, text: String, done: Option<bool>| {
        let name = format!("Title{n}");
        if let Some(done) = done {
            let colour = if done { ENDED } else { NOT_ENDED };
            view.colours.insert(name.clone(), colour);
        }
        view.texts.insert(name, text);
    };
    line(1, word(title).trim().to_owned(), None);
    let mut n = 2;
    // The last line is for the count.
    for (name, done) in people.take(WAIT_LINES - 2) {
        line(n, name, Some(done));
        n += 1;
    }
    let count = format!("{} {computers}", word(WAIT_COMPUTERS).trim());
    line(n, count, Some(computers == 0));
    for n in n + 1..=WAIT_LINES {
        line(n, String::new(), None);
    }
    view
}

/// The screen of a game for one player before the turn's first step, and its
/// one text (`PROCTURN`).
pub const WAIT_BASE: &str = "WaitBase";
const PROCESSING: (&str, &str) = ("PROCTURN", "Processing Turn...");

/// [`WAIT_BASE`]'s words.
pub fn wait_base(words: &dyn Fn(&str) -> Option<String>) -> View {
    let mut view = View::default();
    let (key, plain) = PROCESSING;
    let text = words(key).unwrap_or_else(|| plain.to_owned());
    view.texts.insert("Title1".into(), text.trim().to_owned());
    view
}

/// [`WAIT_PLAYERS`]'s words during a step of a turn played here: its `title`,
/// the player, who has ended the turn, and how many computer empires are
/// still to finish the step, all or none.
pub fn wait_step(
    state: &GameState,
    title: (&str, &str),
    computers_busy: bool,
    words: &dyn Fn(&str) -> Option<String>,
) -> View {
    let person = |e: &&moo3_sim::Empire| e.controller == moo3_sim::Controller::Human;
    let living = || state.empires.iter().filter(|e| e.alive);
    let people = living().filter(person).map(|e| (e.name.clone(), true));
    let computers = living().filter(|e| !person(e)).count();
    let busy = if computers_busy { computers } else { 0 };
    // There is nobody to chat with.
    let mut view = wait_lines(title, people, busy, words);
    view.hide.push("MpyChatR".into());
    view
}

/// The scheduler's panel while battles resolve, and its one text.
pub const WAITING: &str = "waiting";
pub const WAITING_TEXT: &str = "waiting/@164,138";
/// The combat scheduler's word while the battles the player is not in
/// resolve (`0x47f840`: `SCHWAIT0`; `SCHWAIT1` and `2` are for bombardments
/// and ground combat), shown in the same `waiting` panel.
pub const RESOLVING_SPACE: (&str, &str) = ("SCHWAIT0", "Resolving Remaining Space Combats");
pub const RESOLVING_BOMBARDMENTS: (&str, &str) = ("SCHWAIT1", "Resolving Remaining Bombardments");
pub const RESOLVING_GROUND: (&str, &str) = ("SCHWAIT2", "Resolving Remaining Ground Combats");

/// The GAME MENU button, its drop-down list and the list's items.
pub const GAME_MENU: &str = "GmeMenuR";
pub const GAME_MENU_LIST: &str = "GMenuDsp";
/// New Game... asks whether to end the game; Race Picks... shows the
/// player's race picks.
pub const NEW_GAME: &str = "NewGameR";
pub const RACE_PICKS: &str = "RacePikR";
pub const QUIT_CURRENT_PANEL: &str = "MainUI_QuitCurrentGame_Panel";
pub const QUIT_GAME: &str = "QutGameR";
pub const OPTIONS: &str = "GenOptsR";
pub const SAVE_GAME: &str = "SavGameR";
pub const LOAD_GAME: &str = "LodGameR";
/// The panel asking whether to leave the game, and its buttons.
pub const EXIT_PANEL: &str = "MainUI_ExitGame_Panel";
pub const EXIT_CONFIRM: &str = "CnfrmBtR";
pub const EXIT_CANCEL: &str = "CncelBtR";

/// The rect names the main screen hides.
pub fn view_hidden() -> Vec<String> {
    HIDDEN.iter().map(|s| (*s).to_owned()).collect()
}

/// A planet's size, then its moons' (`MOONS`, `0x572b30`: "6 / 3").
pub fn size_words(p: &moo3_sim::system::Planet) -> String {
    let mut sizes = p.body.size.to_string();
    for (i, moon) in p.moons.iter().enumerate() {
        let sep = if i == 0 { " / " } else { ", " };
        sizes.push_str(&format!("{sep}{}", moon.size));
    }
    sizes
}

/// An amount in AU (`0x5641b0`), shortened from `from` on.
pub fn amount(names: &Names, n: i64, from: i64) -> String {
    amount_to(names, n, from, 1)
}

/// The same, shortened to `decimals` places.
pub fn amount_to(names: &Names, n: i64, from: i64, decimals: usize) -> String {
    let n = if n >= from {
        crate::amounts::short(n, decimals)
    } else {
        n.to_string()
    };
    let words = names.strings.get("BUDGXXAU").unwrap_or("%value% AU");
    words.replace("%value%", n.trim())
}

/// The turn as the original numbers it: the game opens on TURN 1, and
/// its saves and SITREP count from 1 too (seen in the running game), where
/// the state counts turns played from 0.
pub fn shown_turn(state: &GameState) -> u32 {
    state.turn.saturating_add(1)
}

/// The time display (`TimeDspR`): a click steps it through the turn,
/// the galactic cycle, the time of day and, in a timed game, the time
/// left in the turn (`0x44f7d0`, four ways with a timer, else three).
pub const TIME_DISPLAY: &str = "TimeDspR";

/// What the time display shows in each of its ways, from the display
/// strings `TIMEDSP0` to `TIMEDSP3` (English kept as the fallback).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeShown {
    /// 0 turn, 1 galactic cycle, 2 time of day, 3 time left.
    pub way: u8,
    /// The time of day, hours 0 to 23 and minutes.
    pub clock: (u32, u32),
    /// Seconds left in the turn, in a timed game.
    pub left: Option<u64>,
}

/// The next way the display shows after a click: three ways, or four
/// with a turn timer.
pub fn next_time_way(way: u8, timed: bool) -> u8 {
    (way + 1) % if timed { 4 } else { 3 }
}

/// The galactic cycle of the turn the state is on: 1.5 a turn (the
/// SITREP read `GALACTIC CYCLE 3.0` on turn 2 and `7.5` on turn 5,
/// `docs/parity/observed-original.md`), with one decimal.
pub fn galactic_cycle(state: &GameState) -> String {
    let tenths = u64::from(shown_turn(state)) * 15;
    format!("{}.{}", tenths / 10, tenths % 10)
}

/// The display's text: the template for the way, with its value put in
/// (`%turnNumber%`, `%galCycle:0.1%`, `%currentTime%` as `%2d:%02d AM`,
/// `%timeLeft%` as `%2d:%02d` minutes and seconds).
pub fn time_text(state: &GameState, t: TimeShown, strings: Option<&moo3_data::Strings>) -> String {
    let way = if t.way == 3 && t.left.is_none() {
        0
    } else {
        t.way
    };
    let (key, fallback) = match way {
        1 => ("TIMEDSP1", "GC: %galCycle:0.1%"),
        2 => ("TIMEDSP2", "TIME: %currentTime%"),
        3 => ("TIMEDSP3", "TIMER: %timeLeft%"),
        _ => ("TIMEDSP0", "TURN: %turnNumber%"),
    };
    let template = strings.and_then(|s| s.get(key)).unwrap_or(fallback);
    let (h, m) = t.clock;
    let (h12, half) = match h {
        0..=11 => (h, "AM"),
        _ => (h, "PM"),
    };
    // The original takes twelve off only above 12, so midnight reads 0.
    let h12 = if h12 > 12 { h12 - 12 } else { h12 };
    let left = t.left.unwrap_or(0);
    let mut out = template.to_owned();
    for (k, v) in [
        ("%turnNumber%", shown_turn(state).to_string()),
        ("%galCycle:0.1%", galactic_cycle(state)),
        ("%galCycle%", galactic_cycle(state)),
        ("%currentTime%", format!("{h12:2}:{m:02} {half}")),
        ("%timeLeft%", format!("{:2}:{:02}", left / 60, left % 60)),
    ] {
        out = out.replace(k, &v);
    }
    out
}

/// The name the original offers when saving: the empire's name in capitals,
/// two spaces, and the turn in four digits (`HUMAN  Turn 0001`).
pub fn save_name(empire: &str, turn: u32) -> String {
    format!("{}  Turn {turn:04}", empire.to_uppercase())
}

/// The bar of the empire's figures over the map.
pub const FIGURES_BAR: &str = "GalShlfR";

/// The treasury in that bar.
pub const TREASURY: &str = "EmpBudgR";

/// How long a pulsing text (flag `0x1000` of its hook, `0x72b960`) stays at
/// each step of its opacity.
pub const PULSE_STEP_MS: u128 = 50;

/// A pulsing text's opacity at a step (`0x72db40`): down from 1 by a tenth
/// at a time, turned at a quarter, and back up. The treasury pulses while it
/// is below 0. The original means it to at a debt of the empire's gross product
/// (`0x450220`), but takes the limit's sign for a very large number, so
/// any debt will do.
pub fn pulse(step: u128) -> f32 {
    let n = (step % 16) as f32;
    if n < 8.0 {
        1.0 - n * 0.1
    } else {
        0.25 + (n - 8.0) * 0.1
    }
}

/// "Resolving Remaining ..." pulses too, from its layout's 0.65 down.
pub fn waiting_pulse(step: u128) -> f32 {
    pulse(step + 4)
}

/// The top bar's estimate (empire slot `0x468`, `0x678030`): what the
/// empire takes in a turn (`0x678050`) less what it pays (`0x678120`). It is
/// near the finance screen's NET SURPLUS/DEFICIT but not the same sum: the
/// planets' gifts are left out, and the spies count as what the intelligence
/// office was given (item 8), not as their upkeep. It follows a budget order
/// at once: the game's loop writes it anew whenever it changes (`0x4516b0`).
/// An empire tax order too: its taxes are worked out from the rate as it
/// stands, where the ledger's are those of the last turn.
pub fn balance_estimate(state: &GameState, empire: EmpireId, queued: &[Command]) -> i64 {
    let Some(e) = state.empire(empire) else {
        return 0;
    };
    let (paid, taken) = state.cash_flow(empire);
    let (_, items) = budget_items(state, e, queued);
    let ordered = items.iter().sum::<i64>() - e.budget_items.iter().sum::<i64>();
    let taxes = taxes_now(state, e, queued) - state.standing_taxes(e);
    // Neither side goes below 0.
    (taken + taxes).max(0) - (paid + ordered).max(0)
}

/// The research points next turn as things stand
/// ([`moo3_sim::spending::research_estimate`]) with this turn's orders for the
/// budget's additional research and for the planets' spending, which the
/// game's loop follows at once too (`0x4516b0`).
pub fn research_next(state: &GameState, empire: EmpireId, queued: &[Command]) -> i64 {
    let Some(e) = state.empire(empire) else {
        return 0;
    };
    let (_, items) = budget_items(state, e, queued);
    let mut shares = std::collections::BTreeMap::new();
    for c in queued {
        if let Command::SetSpendingShare {
            star,
            orbit,
            category,
            share,
        }
        | Command::PushSpendingShare {
            star,
            orbit,
            category,
            share,
        } = c
        {
            shares.insert((star.0, *orbit, usize::from(*category)), *share);
        }
    }
    moo3_sim::spending::research_estimate_by(
        state,
        empire,
        items[moo3_sim::empire::ADDITIONAL_RESEARCH],
        &shares,
    )
}

/// What the empire rate, as ordered, raises from what the empire's planets
/// made on its last turn, those it has lost since among them (`0x678050`);
/// in 1.3 from what those it holds now made ([`GameState::gross_product`]).
fn taxes_now(state: &GameState, e: &moo3_sim::Empire, queued: &[Command]) -> i64 {
    let ordered = queued.iter().rev().find_map(|c| match c {
        Command::SetEmpireTax { rate } => {
            Some(moo3_core::Fixed::from_int(i64::from(*rate)).div_int(1000))
        }
        _ => None,
    });
    let (gross, trade) = state.gross_product(e.id);
    moo3_sim::government::empire_taxes(gross, trade, ordered.unwrap_or(e.taxes.empire))
}

fn owned_planets(
    state: &GameState,
    empire: EmpireId,
) -> impl Iterator<Item = &moo3_sim::system::Planet> {
    let planets = state.galaxy.systems.iter().flatten();
    let planets = planets.flat_map(|s| &s.planets);
    planets.filter(move |p| p.owner == Some(empire))
}

/// The main screen's texts for `player`'s empire (or, watching, the first
/// living one).
pub fn view(state: &GameState, player: Option<EmpireId>, queued: &[Command]) -> View {
    let mut v = View {
        hide: view_hidden(),
        ..View::default()
    };
    let shown = shown_empire(state, player);
    let mut text = |rect: &str, words: String| {
        v.texts.insert(rect.to_owned(), words);
    };
    text("TimeDspR", format!("TURN {}", shown_turn(state)));
    let Some(empire) = shown.and_then(|id| state.empires.iter().find(|e| e.id == id)) else {
        return v;
    };
    let [food, minerals, industry] = production(state, empire.id);
    let [food_need, minerals_need] = needs(state, empire.id);
    // The bar writes every figure short, to one place (`0x450220`,
    // `0x4516b0`).
    let short = |n: i64| crate::amounts::short(n, 1);
    // The estimate beside the treasury (`0x4516b0`: empire slot `0x468`,
    // the cycle's net, as `(+%balanceEst%)`, or `(%balanceEst%)` below 0).
    let net = balance_estimate(state, empire.id, queued);
    let est = if net < 0 {
        format!("({})", short(net))
    } else {
        format!("(+{})", short(net))
    };
    text(TREASURY, short(empire.treasury));
    text("EmpCEstR", est);
    // Food and minerals are `%s / %s`, made and needed, red when short
    // (`FoodPrdT`, `MinrPrdT`).
    text(
        "FoodPrdR",
        format!("{} / {}", short(food), short(food_need)),
    );
    text(
        "MinrPrdR",
        format!("{} / {}", short(minerals), short(minerals_need)),
    );
    text("IndProdR", short(industry));
    // Research points this turn and as things stand next turn
    // (`RPCOUNTF`, empire slots `0x33c` and `0x340`).
    let next = research_next(state, empire.id, queued);
    text(
        "RschPrdR",
        format!("{} ({})", short(empire.research), short(next)),
    );
    // Production points: industry after inefficiency and overdriving
    // (planet slot `0x30c`, summed).
    text(
        "PPntPrdR",
        short(moo3_sim::spending::production_points(state, empire.id)),
    );
    // The planets' unrest (planet slot `0x2c4`, the worst region's state)
    // averaged, as an `UNRST` word ("Content") with its picture
    // (`0x8f8da0`: stable, unrest three times, revolt, stable).
    let states: Vec<u8> = state
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|s| &s.planets)
        .filter(|p| p.owner == Some(empire.id))
        .map(|p| state.unrest_shown(p))
        .collect();
    let average = states.iter().map(|&u| usize::from(u)).sum::<usize>() / states.len().max(1);
    text("UnrstLvR", unrest_word(average).into());
    let icon = match average {
        1..=3 => "ico_plnts_unrest2",
        4 => "ico_plnts_revolt2",
        _ => "ico_plnts_stable2",
    };
    v.pictures.insert("UnrstLvR".into(), icon.into());
    // The treasury is green, red when in debt and white at 0
    // (`0x450220`); the estimate keeps the layout's black.
    v.colours.insert(
        "EmpBudgR".into(),
        match empire.treasury {
            ..0 => RED,
            0 => [255, 255, 255],
            _ => [0, 251, 0],
        },
    );
    for (rect, made, need) in [
        ("FoodPrdR", food, food_need),
        ("MinrPrdR", minerals, minerals_need),
    ] {
        if made < need {
            v.colours.insert(rect.into(), RED);
        }
    }
    v
}

/// The screen each bottom button opens, by the frame layout the button
/// names: the screens are not tied to the buttons in the data, so this is
/// the client's own table. Screens not drawn yet open their frame alone.
pub const SCREENS: &[(&str, &str)] = &[
    ("MainUI_TechPanel_Frame", "Technology_screen"),
    ("MainUI_FinancePanel_Frame", "BudgetScreen"),
    ("MainUI_EmpirePanel_Frame", "Empire_screen"),
    ("MainUI_LeadersPanel_Frame", crate::personnel::SCREEN),
    (FOREIGN_OFFICE_FRAME, "ForeignOffice_screen_Matrix"),
    (PLANETS_FRAME, "Planets_Screen"),
    ("MainUI_ShipDesignPanel_Frame", "ShipDesignScreen"),
    (VICTORY_FRAME, VICTORY_SCREEN),
    (SITREP, "Sitrep_screen"),
    (BUILD_QUEUE, "PlanetBuildQueue"),
    (PLANET_INFO, PLANET_INFO_SCREEN),
];

/// A planet's build list (`PlanetBuildQueue`), opened from the system
/// panel: it has no frame, so this name stands in for one in [`SCREENS`].
pub const BUILD_QUEUE: &str = "BuildQueue";
pub const BUILD_QUEUE_SCREEN: &str = "PlanetBuildQueue";
/// Its list of what can be built, and its BUILD ITEM button.
pub const BUILD_ITEMS: &str = "BItmsRct";
pub const BUILD_ITEM: &str = "BQItmRct";
/// CURRENT BUILD ORDER's three entries, and its lock: the military
/// queue repeats what it finishes (`LckMltQB`, order 102 at `0x576460`).
pub const BUILD_ENTRIES: [&str; 3] = ["BldItem0", "BldItem1", "BldItem2"];
pub const REPEAT_LOCK: &str = "LckMltQR";

/// The planet's military queue as this turn's orders leave it: by place,
/// the index of each item in the queue now (moves and removals, order
/// 61, applied in turn as the sim will).
fn military_queue(p: &moo3_sim::system::Planet, star: usize, queued: &[Command]) -> Vec<usize> {
    let mut items: Vec<usize> = (0..p.ship_queue.len()).collect();
    let here = |s: &moo3_core::StarId, o: &u8| s.0 as usize == star && *o == p.orbit;
    for c in queued {
        match c {
            Command::MoveBuild {
                star: s,
                orbit: o,
                queue: 0,
                from,
                to,
            } if here(s, o) && *to <= 2 => {
                moo3_sim::shipyard::move_item(&mut items, usize::from(*from), usize::from(*to));
            }
            Command::RemoveBuild {
                star: s,
                orbit: o,
                queue: 0,
                at,
            } if here(s, o) && usize::from(*at) < items.len() => {
                items.remove(usize::from(*at));
            }
            _ => {}
        }
    }
    items
}

/// Whether the planet's military queue repeats, with this turn's orders.
pub fn repeat_on(p: &moo3_sim::system::Planet, star: usize, queued: &[Command]) -> bool {
    queued
        .iter()
        .rev()
        .find_map(|c| match c {
            Command::SetRepeat { star: s, orbit, on }
                if s.0 as usize == star && *orbit == p.orbit =>
            {
                Some(*on)
            }
            _ => None,
        })
        .unwrap_or(p.repeat)
}

/// The lock's order: the repeat switched the other way (order 102).
pub fn repeat_order(
    state: &GameState,
    (star, orbit): (usize, u8),
    queued: &[Command],
) -> Option<Command> {
    let p = planet_at(state, star, orbit)?;
    Some(Command::SetRepeat {
        star: moo3_core::StarId(u32::try_from(star).ok()?),
        orbit,
        on: !repeat_on(p, star, queued),
    })
}

/// A click on CURRENT BUILD ORDER's entry `clicked`, with entry `picked`
/// picked: with none (or the same one) it picks (or drops) the entry;
/// with another, the picked one moves there (order 61's move,
/// `0x666c00`, as the original's drag and drop at `0x575b40`). Gives the
/// new pick and the order.
pub fn entry_click(
    state: &GameState,
    (star, orbit): (usize, u8),
    picked: Option<u8>,
    clicked: u8,
    queued: &[Command],
) -> (Option<u8>, Option<Command>) {
    let Some(p) = planet_at(state, star, orbit) else {
        return (None, None);
    };
    let n = military_queue(p, star, queued).len();
    if usize::from(clicked) >= n {
        return (picked, None);
    }
    match picked {
        Some(f) if f == clicked => (None, None),
        Some(f) => {
            let order = u32::try_from(star).ok().map(|s| Command::MoveBuild {
                star: moo3_core::StarId(s),
                orbit,
                queue: 0,
                from: f,
                to: clicked,
            });
            (None, order)
        }
        None => (Some(clicked), None),
    }
}

/// SCRAP ITEM (BUILD ITEM with a queue entry picked, `BQSCRAP`): the
/// entry taken out of the military queue (order 61 with nothing to add,
/// `0x666c00` at `0x5750e0`); what was put into it is lost.
pub fn scrap_order(
    state: &GameState,
    (star, orbit): (usize, u8),
    entry: u8,
    queued: &[Command],
) -> Option<Command> {
    let p = planet_at(state, star, orbit)?;
    (usize::from(entry) < military_queue(p, star, queued).len()).then_some(Command::RemoveBuild {
        star: moo3_core::StarId(u32::try_from(star).ok()?),
        orbit,
        queue: 0,
        at: entry,
    })
}

/// Something a planet's build list offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildPick {
    /// One of the empire's designs, by index.
    Design(u16),
    /// A ground unit type (`moo3_sim::ground::unit`).
    Troop(u8),
}

/// Ground unit types by `moo3_sim::ground::unit`, as the list names them.
pub(crate) const UNIT_NAMES: [&str; moo3_sim::ground::unit::COUNT] = [
    "Infantry",
    "Space Marines",
    "Mobile Infantry",
    "Armor",
    "Battleoids",
    "Militia",
    "Psyops",
    "Commandos",
    "Hackers",
    "Command Center",
    "Magazine",
];

/// A ground unit type's name in a build list or queue (`0x665270`): its
/// technology's, which the game's strings give ("Marine", "Mobile").
pub(crate) fn unit_name(names: &Names, kind: usize) -> Option<String> {
    let own = moo3_sim::ground::UNIT_TECH.get(kind).copied().flatten();
    own.and_then(|id| names.techs.get(id).cloned())
        .or_else(|| UNIT_NAMES.get(kind).map(|n| (*n).to_owned()))
}

/// What one ground unit of type `kind` costs the empire, as the order
/// prices it (`mBuildAU`); `None` when it cannot recruit them.
fn unit_cost(state: &GameState, e: &moo3_sim::Empire, kind: usize) -> Option<i64> {
    unit_item(state, e, kind, 1).map(|i| i.cost)
}

/// The build item `count` ground units of type `kind` make.
pub(crate) fn unit_item(
    state: &GameState,
    e: &moo3_sim::Empire,
    kind: usize,
    count: u8,
) -> Option<moo3_sim::shipyard::BuildItem> {
    let rules = state.races.as_deref()?;
    if !moo3_sim::ground::knows_unit(&rules.research, &e.tech, kind) {
        return None;
    }
    let mods = rules
        .race_for(e.id, e.race)
        .map(|i| i.modifiers(&e.effects()))
        .unwrap_or_default();
    let tag = moo3_sim::modifiers::Tag::new("mBuildAU");
    moo3_sim::ground::recruit_order(&rules.research, kind, count, mods.add(tag), mods.mul(tag))
}

/// Everything a planet's build list offers, in list order: the designs,
/// then the ground units the empire can recruit.
pub fn build_picks(
    state: &GameState,
    e: &moo3_sim::Empire,
    p: &moo3_sim::system::Planet,
) -> Vec<BuildPick> {
    let mut out: Vec<BuildPick> = buildable_designs(state, e, p)
        .into_iter()
        .map(BuildPick::Design)
        .collect();
    for kind in 0..moo3_sim::ground::unit::COUNT {
        if unit_cost(state, e, kind).is_some() {
            if let Ok(k) = u8::try_from(kind) {
                out.push(BuildPick::Troop(k));
            }
        }
    }
    out
}

/// The designs a planet can build (`0x665b60`): the empire's, less
/// deleted and obsolete ones and those larger than the planet's shipyard
/// modules allow, by index.
pub fn buildable_designs(
    state: &GameState,
    e: &moo3_sim::Empire,
    p: &moo3_sim::system::Planet,
) -> Vec<u16> {
    let Some(rules) = state.races.as_deref() else {
        return Vec::new();
    };
    let limit = moo3_sim::planet_buildings::max_hull(&rules.research, p);
    e.designs
        .iter()
        .enumerate()
        .filter(|(_, d)| !d.deleted && !d.obsolete && d.hull_size <= limit)
        .filter_map(|(i, _)| u16::try_from(i).ok())
        .collect()
}

/// The build list of the viewer's planet at `orbit` of `star`: its
/// military queue's first three entries as this turn's orders leave it,
/// `entry` marked (then ships and units ordered this turn), the lock,
/// the designs it can build with `pick` marked, and the picked design's
/// cost. With an entry picked BUILD ITEM reads SCRAP ITEM.
#[allow(clippy::too_many_arguments)]
pub fn build_queue_content(
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    star: usize,
    orbit: u8,
    pick: Option<BuildPick>,
    entry: Option<u8>,
    queued: &[Command],
) -> Option<ScreenContent> {
    let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
    let planet = state
        .galaxy
        .systems
        .get(star)?
        .as_ref()?
        .planets
        .iter()
        .find(|p| p.orbit == orbit && p.owner == Some(e.id))?;
    let name = |d: u16| {
        e.designs
            .get(usize::from(d))
            .map(|d| d.name.clone())
            .unwrap_or_default()
    };
    let unit = |k: usize| unit_name(names, k).unwrap_or_else(|| "Unit".to_owned());
    let mut lines: Vec<String> = military_queue(planet, star, queued)
        .into_iter()
        .filter_map(|i| planet.ship_queue.get(i))
        .map(|i| {
            let what = match i.building {
                Some(b) => names.tech_name(&b.0.to_string()),
                None if i.troop => unit(usize::from(i.design)),
                None => name(i.design),
            };
            format!("{} x {what} ({}/{})", i.count, i.progress, i.cost)
        })
        .collect();
    for (k, line) in lines.iter_mut().enumerate() {
        if entry == u8::try_from(k).ok() {
            *line = format!("> {line}");
        }
    }
    for c in queued {
        let (s, o, what, count) = match c {
            Command::BuildShips {
                star,
                orbit,
                design,
                count,
            } => (star, orbit, name(*design), count),
            Command::RecruitTroops {
                star,
                orbit,
                kind,
                count,
            } => (star, orbit, unit(usize::from(*kind)), count),
            _ => continue,
        };
        if s.0 as usize == star && *o == orbit {
            lines.push(format!("{count} x {what} (ordered)"));
        }
    }
    let mut c = ScreenContent::default();
    for (i, k) in BUILD_ENTRIES.iter().enumerate() {
        c.view
            .texts
            .insert((*k).into(), lines.get(i).cloned().unwrap_or_default());
    }
    c.view
        .checks
        .insert(REPEAT_LOCK.into(), repeat_on(planet, star, queued));
    if entry.is_some() {
        let scrap = names
            .strings
            .get("BQSCRAP")
            .unwrap_or("SCRAP ITEM")
            .to_owned();
        c.view.texts.insert(BUILD_ITEM.into(), scrap);
    }
    let mut items = Table::new(BUILD_ITEMS, &[0, 760], &["ITEM", "COST"]);
    let cost = |p: BuildPick| match p {
        BuildPick::Design(d) => e.designs.get(usize::from(d)).map(|d| d.cost.trunc()),
        BuildPick::Troop(k) => unit_cost(state, e, usize::from(k)),
    };
    for p in build_picks(state, e, planet) {
        let mark = if pick == Some(p) { "> " } else { "" };
        let what = match p {
            BuildPick::Design(d) => name(d),
            BuildPick::Troop(k) => unit(usize::from(k)),
        };
        items.rows.push(vec![
            format!("{mark}{what}"),
            cost(p).unwrap_or_default().to_string(),
        ]);
    }
    c.view.texts.insert(
        "BldQCstR".into(),
        pick.and_then(cost)
            .map(|c| format!("Cost: {c} AU"))
            .unwrap_or_default(),
    );
    c.tables.push(items);
    Some(c)
}

/// The orbit of the viewer's own planet on line `row` of the system
/// panel's list, if it is one.
pub fn own_planet_at(state: &GameState, star: usize, row: usize, viewer: EmpireId) -> Option<u8> {
    let p = state.galaxy.systems.get(star)?.as_ref()?.planets.get(row)?;
    (p.owner == Some(viewer)).then_some(p.orbit)
}

/// The order BUILD ITEM gives: one ship of the picked design, or one
/// ground unit of the picked type, at the planet (order 61).
pub fn build_order(star: usize, orbit: u8, pick: Option<BuildPick>) -> Option<Command> {
    let star = moo3_core::StarId(u32::try_from(star).ok()?);
    Some(match pick? {
        BuildPick::Design(design) => Command::BuildShips {
            star,
            orbit,
            design,
            count: 1,
        },
        BuildPick::Troop(kind) => Command::RecruitTroops {
            star,
            orbit,
            kind,
            count: 1,
        },
    })
}

/// The main screen's SITREP button: it has no frame of its own, so its
/// name stands in for one in [`SCREENS`].
pub const SITREP: &str = "sitr_rct";

/// The main screen's star display (`StarDspR`): its corner and size.
pub const STAR_DISPLAY: ([f32; 2], [f32; 2]) = ([2.0, 22.0], [796.0, 533.0]);

/// Lines of text drawn in columns over a rect of a screen, for the lists
/// the original builds at run time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// The rect, by name.
    pub rect: &'static str,
    /// Where each column starts, as a share of the rect's width.
    pub columns: Vec<u16>,
    pub headings: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Orders a click on a row gives, by row: the left button's, then the
    /// right's. Empty when the rows are not clickable.
    pub clicks: Vec<(Command, Command)>,
    /// Room left at the top for what is drawn there besides the rows
    /// (the system panel's empires).
    pub gap: u16,
}

/// Rows are this far apart, and start this far below the rect's top.
pub const LINE: f32 = 18.0;
pub const TOP: f32 = 4.0;

impl Table {
    /// The data row (not the headings) at height `y`.
    /// A click's row picks it, with the list's sound
    /// ([`crate::screen::LIST_PICK`]).
    pub fn row_at(&self, rect_top: f32, y: f32) -> Option<usize> {
        let i = ((y - rect_top - f32::from(self.gap) - TOP) / LINE).floor();
        let first = if self.headings.is_empty() { 0.0 } else { 1.0 };
        let row = (i >= first)
            .then_some((i - first) as usize)
            .filter(|r| *r < self.rows.len());
        if row.is_some() {
            crate::screen::set_pressed(crate::screen::LIST_PICK);
        }
        row
    }
}

impl Table {
    pub fn new(rect: &'static str, columns: &[u16], headings: &[&str]) -> Table {
        Table {
            rect,
            columns: columns.to_vec(),
            headings: headings.iter().map(|h| (*h).to_owned()).collect(),
            rows: Vec::new(),
            clicks: Vec::new(),
            gap: 0,
        }
    }
}

/// What a screen shows of this game: its view and its lists.
#[derive(Debug, Clone, Default)]
pub struct ScreenContent {
    pub view: View,
    pub tables: Vec<Table>,
}

/// Where a screen layout goes: a department's in its frame, whatever its
/// own place (0, 0 or 7, 26 or 6, 25), and the rest where they say.
pub fn screen_origin(screen: &moo3_data::layout::Layout) -> [f32; 2] {
    let root = screen.roots().next();
    let own = root.and_then(|r| r.position()).unwrap_or_default();
    if screen.name == "Sitrep_screen" {
        // It lies over the map: the original's reports start at x = 16.
        STAR_DISPLAY.0
    } else if root.and_then(|r| r.size()) == Some([788.0, 524.0]) {
        [SCREEN_ORIGIN[0] - own[0], SCREEN_ORIGIN[1] - own[1]]
    } else if own == [0.0, 0.0] {
        SCREEN_ORIGIN
    } else {
        [0.0, 0.0]
    }
}

/// Where a department's screen has its top-left corner: that of its frame's
/// picture, 6 and 4 into [`FRAME_ORIGIN`] (`ShipDesS` says so itself).
pub const SCREEN_ORIGIN: [f32; 2] = [6.0, 25.0];

/// Display names for the ids the simulation keeps, from the install's
/// tables (the first cell of each row); ids stand in without them.
#[derive(Debug, Clone, Default)]
pub struct Names {
    pub schools: std::collections::BTreeMap<String, String>,
    pub fields: std::collections::BTreeMap<String, String>,
    /// The ledger's income and expense lines (string lists `BFINC` and
    /// `BFEXP`), then its two totals (`BUDGINCT`, `BUDGEXPT`).
    pub income_lines: Vec<String>,
    pub expense_lines: Vec<String>,
    pub totals: [String; 2],
    /// Technology applications by their `TA…` code, upper case: the
    /// names of ship parts.
    pub parts: std::collections::BTreeMap<String, String>,
    /// Technologies by `Type_ID`, and their `TA…` codes (upper case) for
    /// the game's strings.
    pub techs: std::collections::BTreeMap<String, String>,
    pub tech_keys: std::collections::BTreeMap<String, String>,
    /// Technologies' descriptions by `Type_ID`: the string of their
    /// `TB…` code (the `TA…` code's twin), and those codes as written.
    pub tech_texts: std::collections::BTreeMap<String, String>,
    pub tech_codes: std::collections::BTreeMap<String, String>,
    /// The string code of each technology's description, by id: the
    /// sheet's own column (`GDAMTitn` for ground forces' Titanium).
    pub tech_text_keys: std::collections::BTreeMap<String, String>,
    /// Technologies' pictures by `Type_ID` (`IconName`).
    pub tech_icons: std::collections::BTreeMap<String, String>,
    /// Fields' pictures by `Type_ID` (`IconName`).
    pub field_icons: std::collections::BTreeMap<String, String>,
    /// The planet screen's words for mineral ratings, biodiversity and
    /// gravity (string lists `MINER`, `BIODV` and `PlGrv`), by the
    /// planet's 0 to 4 rating.
    pub mineral_ratings: Vec<String>,
    pub biodiversity: Vec<String>,
    pub gravity: Vec<String>,
    /// Economy area kinds by code, 0 for none (string list `DEATP`).
    pub area_kinds: Vec<String>,
    /// The situation reports by kind (`Sitrep.txt`, `ReportType`): the
    /// priority and the texts, resolved from the strings.
    pub reports: std::collections::BTreeMap<String, crate::sitrep::Kind>,
    /// The game's strings, for the names reports give by string id.
    pub strings: moo3_data::Strings,
    /// What the ambassadors' words are made of (`Diplo*.txt`).
    pub diplo: moo3_data::rules::diplo_words::DiploWords,
}

impl Names {
    pub fn from_tech(tree: &moo3_data::rules::TechTree) -> Names {
        Names {
            schools: tree
                .schools
                .iter()
                .map(|s| (s.type_id.clone(), s.name.clone()))
                .collect(),
            fields: tree
                .fields
                .iter()
                .map(|f| (f.type_id.clone(), f.name.clone()))
                .collect(),
            parts: tree
                .applications
                .iter()
                .map(|a| (a.string_key.trim().to_ascii_uppercase(), a.name.clone()))
                .collect(),
            techs: tree
                .applications
                .iter()
                .map(|a| (a.type_id.clone(), a.name.clone()))
                .collect(),
            field_icons: tree
                .fields
                .iter()
                .map(|f| (f.type_id.clone(), f.icon.clone()))
                .collect(),
            tech_icons: tree
                .applications
                .iter()
                .map(|a| (a.type_id.clone(), a.icon.clone()))
                .collect(),
            tech_keys: tree
                .applications
                .iter()
                .map(|a| (a.type_id.clone(), a.string_key.trim().to_ascii_uppercase()))
                .collect(),
            tech_codes: tree
                .applications
                .iter()
                .map(|a| (a.type_id.clone(), a.string_key.trim().to_owned()))
                .collect(),
            tech_text_keys: tree
                .applications
                .iter()
                .map(|a| (a.type_id.clone(), a.description_key.trim().to_owned()))
                .collect(),
            ..Names::default()
        }
    }

    /// Adds the words the screens take from the game's strings.
    pub fn with_strings(mut self, strings: &moo3_data::Strings) -> Names {
        let list = |name: &str| strings.list(name).map(<[String]>::to_vec);
        self.income_lines = list("BFINC").unwrap_or_default();
        self.expense_lines = list("BFEXP").unwrap_or_default();
        self.totals = ["BUDGINCT", "BUDGEXPT"].map(|k| strings.get(k).unwrap_or(k).to_owned());
        self.mineral_ratings = list("MINER").unwrap_or_default();
        self.biodiversity = list("BIODV").unwrap_or_default();
        self.gravity = list("PlGrv").unwrap_or_default();
        self.area_kinds = list("DEATP").unwrap_or_default();
        // The game shows a part by its `TA…` code's string (upper case),
        // where it has one (`Hull00` is `Lancer`).
        for (key, name) in self.parts.iter_mut() {
            if let Some(s) = strings.get(key) {
                *name = s.to_owned();
            }
        }
        // A few strings go by the code as the sheet writes it
        // (`TASensr1`, Focus Detection Array).
        for code in self.tech_codes.values() {
            let upper = code.to_ascii_uppercase();
            if strings.get(&upper).is_some() {
                continue;
            }
            if let (Some(name), Some(s)) = (self.parts.get_mut(&upper), strings.get(code)) {
                *name = s.to_owned();
            }
        }
        for (id, name) in self.techs.iter_mut() {
            let key = |m: &std::collections::BTreeMap<String, String>| {
                m.get(id).and_then(|k| strings.get(k))
            };
            if let Some(s) = key(&self.tech_codes).or_else(|| key(&self.tech_keys)) {
                *name = s.to_owned();
            }
        }
        for (id, key) in &self.tech_text_keys {
            if let Some(t) = strings.get(key) {
                self.tech_texts.insert(id.clone(), t.to_owned());
            }
        }
        self
    }

    /// The description of the part with technology code `code`.
    pub fn part_words(&self, code: &str) -> Option<&str> {
        let same = |k: &&String| self.tech_codes[*k].eq_ignore_ascii_case(code);
        let id = self.tech_codes.keys().find(same)?;
        self.tech_texts.get(id).map(String::as_str)
    }

    /// The technology a building's tag stands for, by its whole id: tags hold
    /// eight letters, with spaces before a shorter id (`PlanetCm` is
    /// `PlanetCmp`), and the original finds the technology by its id cut the
    /// same way (`0x47b430`). A whole id is itself; so is one not known.
    pub fn tech_id<'a>(&'a self, tag: &'a str) -> &'a str {
        if self.techs.contains_key(tag) {
            return tag;
        }
        let want = moo3_sim::modifiers::Tag::new(tag.trim_start());
        let same = |id: &&String| moo3_sim::modifiers::Tag::new(id) == want;
        self.techs.keys().find(same).map_or(tag, String::as_str)
    }

    /// The name of the technology `tag` stands for ([`Names::tech_id`]).
    pub fn tech_name(&self, tag: &str) -> String {
        Names::get(&self.techs, self.tech_id(tag))
    }

    pub fn get(map: &std::collections::BTreeMap<String, String>, id: &str) -> String {
        map.get(id).cloned().unwrap_or_else(|| id.to_owned())
    }
}

/// What the screen layout `screen` shows of this game.
pub fn screen_content(
    screen: &str,
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    queued: &[Command],
) -> ScreenContent {
    let mut c = ScreenContent::default();
    let Some(id) = shown_empire(state, player) else {
        return c;
    };
    let Some(e) = state.empires.iter().find(|e| e.id == id) else {
        return c;
    };
    match screen {
        "BudgetScreen" => finance(state, e, names, queued, &mut c),
        "ForeignOffice_screen_Matrix" => foreign_office(state, e.id, names, &mut c.view),
        "ShipDesignScreen" => c.tables.push(design_list(e)),
        "Victory_screen" => {
            let them = analysed_empire(state, e.id);
            victory_overview(state, e.id, them, names, queued, &mut c.view);
        }
        PLANETS_SCREEN => {
            let (view, table, _) = planets_list(state, id, names, PlanetPicks::default());
            c.view = view;
            c.tables.push(table);
        }
        "Technology_screen" => {
            // The original fills these templates once per school and item.
            c.view.hide = ["SchlFndR", "RschItmR", "UpPossb0", "UpPossb1", "UpPossb2"]
                .map(String::from)
                .to_vec();
            // The labels stay the layout's; the figures go in the box at
            // their right (`EUINRect` at 275, 0), as the original's, with
            // the estimate for next turn (empire slot `0x340`).
            let next = research_next(state, id, queued);
            for (rect, n) in [("RPAvailR", e.research), ("RPExpecR", next)] {
                c.view
                    .texts
                    .insert(format!("{rect}/EUINRect@275,0"), crate::amounts::grouped(n));
            }
            let rules = state.races.as_ref().map(|r| &r.research);
            let mut schools =
                Table::new("SchoolsR", &[0, 330, 540], &["SCHOOL", "FUNDING", "POINTS"]);
            if let Some(rules) = rules {
                let lines = school_order(state)
                    .into_iter()
                    .filter_map(|k| Some((rules.schools.get(k)?, e.tech.schools.get(k)?)));
                for (rule, s) in lines {
                    schools.rows.push(vec![
                        Names::get(&names.schools, &rule.id),
                        format!("{}%", s.slider),
                        s.allocation.to_string(),
                    ]);
                }
            }
            c.tables.push(schools);
        }
        _ => {}
    }
    c
}

/// Where an open screen's frame goes: `MnusDstR` of `MainUI_Screen`, not
/// the map's rect (`StarDspR`, 2, 22). Every screenshot of the original has
/// the frame's edges there.
pub const FRAME_ORIGIN: [f32; 2] = [0.0, 21.0];
pub const FRAME_SIZE: [f32; 2] = [796.0, 533.0];

/// One line of the planets screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanetRow {
    /// The planet's star and orbit.
    pub star: usize,
    pub orbit: u8,
    /// Who holds it, and their name ("Uncontrolled" for no one).
    pub owner: Option<EmpireId>,
    pub controller: String,
    /// Whether it is the viewer's own: others' show no figures.
    pub own: bool,
    pub name: String,
    /// Tenths of millions, for sorting.
    pub people: i64,
    /// The worst region's unrest state, for sorting.
    pub unrest_state: u8,
    /// Millions, one decimal.
    pub population: String,
    pub food: i64,
    pub minerals: i64,
    pub industry: i64,
    /// The worst region's unrest.
    pub unrest: &'static str,
}

impl PlanetRow {
    pub const HEADINGS: [&'static str; 7] = [
        "PLANET",
        "CONTROLLED BY",
        "POPULATION",
        "FOOD",
        "MINERALS",
        "INDUSTRY",
        "UNREST",
    ];

    pub fn cells(&self) -> [String; 7] {
        [
            self.name.clone(),
            self.controller.clone(),
            self.population.clone(),
            self.figure(self.food),
            self.figure(self.minerals),
            self.figure(self.industry),
            self.unrest.to_owned(),
        ]
    }
}

impl PlanetRow {
    fn figure(&self, n: i64) -> String {
        if self.own {
            n.to_string()
        } else {
            "-".into()
        }
    }
}

/// The `UNRST` list's word for an unrest state (`wsEnumsPlanetary`), the
/// same on the top bar (`0x450220`) and the planet screen (`0x572b30`).
fn unrest_word(state: usize) -> &'static str {
    const WORDS: [&str; 6] = [
        "Content",
        "Unrest Level 1",
        "Unrest Level 2",
        "Unrest Level 3",
        "Revolt",
        "Subjugated",
    ];
    WORDS[state.min(WORDS.len() - 1)]
}

/// The frame that opens the planets screen.
pub const PLANETS_FRAME: &str = "MainUI_PlanetsPanel_Frame";

/// The planet information screen (`Planet_information`), opened from the
/// planets screen: it has no frame, so this name stands in for one in
/// [`SCREENS`].
pub const PLANET_INFO: &str = "PlanetInfo";
pub const PLANET_INFO_SCREEN: &str = "Planet_information";
/// Its Back..., previous and next planet buttons.
pub const PLANET_BACK: &str = "PltBackR";
pub const PLANET_PREVIOUS: &str = "PrvPlntR";
pub const PLANET_NEXT: &str = "NxtPlntR";

/// Panels of the planet screen the port does not fill yet.
const PLANET_INFO_HIDDEN: [&str; 3] = ["DEACnTmp", "PStrcDst", "PlntImgR"];

/// The tax spinner's arrows in the ECONOMICS panels (`PVAdjTax`, steps of
/// 1 and -1 at `0x577010`), the highest rate they reach (`0x910370`,
/// 45%) and the step, in thousandths.
pub const TAX_UP: &str = "AdjTaxUp";
pub const TAX_DOWN: &str = "AdjTaxDw";
pub const TAX_MOST: u16 = 450;
pub const TAX_STEP: u16 = 10;
/// The Planet Econ AI check box (`BuildAIR`): the planet's viceroy.
pub const ECON_AI: &str = "BuildAIR";

/// A planet's two classifications as its screen shows them: what the game
/// makes of it now (`0x6a6620`), but a class of the player's own as kept.
pub fn shown_classes(state: &GameState, star: usize, p: &moo3_sim::system::Planet) -> [u8; 2] {
    let kept = p.standing.classes;
    let now = state.planet_class(star, p.orbit).unwrap_or(kept);
    [0, 1].map(|k| {
        if kept[k] >= moo3_sim::classes::PLAYER_DEFINED {
            kept[k]
        } else {
            now[k]
        }
    })
}

/// The rate the player's orders this turn give a planet, in thousandths.
fn ordered_tax(p: &moo3_sim::system::Planet, star: usize, queued: &[Command]) -> Option<u16> {
    queued.iter().rev().find_map(|c| match c {
        Command::SetPlanetTax {
            star: s,
            orbit,
            rate,
        } if s.0 as usize == star && *orbit == p.orbit => Some(*rate),
        _ => None,
    })
}

/// A planet's tax rate as the box on its own screen shows it, in whole per
/// cent (`0x578540`: the rate x 100 through `%.0f`, an exact half to the even
/// digit). It is rounded once, from the rate as kept: 215 thousandths are kept
/// as 214.996, which is 21%, where rounding to thousandths first gives 22%.
pub fn planet_tax_percent(p: &moo3_sim::system::Planet, star: usize, queued: &[Command]) -> u16 {
    let rate = ordered_tax(p, star, queued).map_or(p.tax_rate, |n| {
        moo3_core::Fixed::from_int(i64::from(n)).div_int(1000)
    });
    (rate.to_f64() * 100.0).round_ties_even().clamp(0.0, 100.0) as u16
}

/// A planet's tax rate in thousandths, with the player's orders this turn.
pub fn planet_tax(p: &moo3_sim::system::Planet, star: usize, queued: &[Command]) -> u16 {
    ordered_tax(p, star, queued)
        .unwrap_or_else(|| (p.tax_rate.to_f64() * 1000.0).round().clamp(0.0, 1000.0) as u16)
}

/// Whether a planet's viceroy is on, with the player's orders this turn.
pub fn viceroy_on(p: &moo3_sim::system::Planet, star: usize, queued: &[Command]) -> bool {
    queued
        .iter()
        .rev()
        .find_map(|c| match c {
            Command::SetViceroy { star: s, orbit, on }
                if s.0 as usize == star && *orbit == p.orbit =>
            {
                Some(*on)
            }
            _ => None,
        })
        .unwrap_or(!p.viceroy_off)
}

/// The order a click on a tax arrow gives (order 4): one percent up or
/// down from the whole percent in the box, between none and 45%
/// (`0x577010` reads its words, so from 18.9% it goes to 20%, not 19.9%).
pub fn tax_order(
    state: &GameState,
    (star, orbit): (usize, u8),
    up: bool,
    queued: &[Command],
) -> Option<Command> {
    let p = planet_at(state, star, orbit)?;
    let now = planet_tax(p, star, queued);
    let shown = planet_tax_percent(p, star, queued) * 10;
    let rate = if up {
        shown.saturating_add(TAX_STEP)
    } else {
        shown.saturating_sub(TAX_STEP)
    };
    let rate = rate.min(TAX_MOST);
    let at = moo3_core::StarId(u32::try_from(star).ok()?);
    (rate != now).then_some(Command::SetPlanetTax {
        star: at,
        orbit,
        rate,
    })
}

/// The order a click on Planet Econ AI gives (order 72): the viceroy
/// switched the other way.
pub fn viceroy_order(
    state: &GameState,
    (star, orbit): (usize, u8),
    queued: &[Command],
) -> Option<Command> {
    let p = planet_at(state, star, orbit)?;
    let on = !viceroy_on(p, star, queued);
    let at = moo3_core::StarId(u32::try_from(star).ok()?);
    Some(Command::SetViceroy {
        star: at,
        orbit,
        on,
    })
}

pub const DISBAND_SELECTED: &str = "DsbndSlR";

/// A ground force's size in the game's words (division, corps, army).
pub(crate) fn force_size(names: &Names, kind: u8) -> String {
    let (key, plain) = match kind {
        1 => ("GCSzCorp", "Corps"),
        2 => ("GCSzArmy", "Army"),
        _ => ("GCSzDvsn", "Division"),
    };
    names.strings.get(key).unwrap_or(plain).trim().to_owned()
}

/// A rating word from one of the planet screen's lists, or the number.
fn rating(list: &[String], n: u8) -> String {
    list.get(usize::from(n))
        .cloned()
        .unwrap_or_else(|| n.to_string())
}

/// What the planet information screen shows for the viewer's planet at
/// `orbit` of `star`: who holds it, its size and ratings, its people, and
/// what it produced and needed last turn.
pub fn planet_info_content(
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    star: usize,
    orbit: u8,
    queued: &[Command],
) -> Option<ScreenContent> {
    let me = shown_empire(state, player)?;
    let system = state.galaxy.systems.get(star)?.as_ref()?;
    let index = system.planets.iter().position(|p| p.orbit == orbit)?;
    let p = &*ordered_planet(state, me, (star, orbit), queued)?;
    let mut c = ScreenContent::default();
    c.view.hide = PLANET_INFO_HIDDEN.map(String::from).to_vec();
    // The planet's name is the panel's title, above its lines.
    c.view.top.push("PlntStat".into());
    let t = &mut c.view.texts;
    t.insert("PlntStat".into(), planet_name(state, star, index));
    let owner = state.empire(me).map(|e| e.name.clone()).unwrap_or_default();
    t.insert("CtrldByR#2".into(), owner);
    let b = &p.body;
    t.insert("NumRegnR#2".into(), size_words(p));
    t.insert(
        "MnrlRatR#2".into(),
        rating(&names.mineral_ratings, b.minerals),
    );
    t.insert(
        "BiodvrsR#2".into(),
        rating(&names.biodiversity, b.biodiversity),
    );
    t.insert("GravityR#2".into(), rating(&names.gravity, b.gravity));
    // People over the most the planet holds for them, as the original
    // and the planets list write it (12 / 36).
    let people: f64 = b.regions.iter().map(|r| r.population.to_f64()).sum();
    let rules = state.races.as_deref();
    let info = rules
        .zip(state.empire(me))
        .and_then(|(r, e)| r.race_for(e.id, e.race));
    // Empty regions go by the player's own species (`0x573274`).
    let own = info.as_ref().map(|i| i.race.species as u8);
    let most = state.planet_room(p, me, own).to_f64();
    t.insert(
        "PopulatR#2".into(),
        format!("{} / {}", people.round() as i64, most.round() as i64),
    );
    // The planet's two classifications (`PLCLS`), in their drop-downs.
    for (rect, class) in ["PlClsD1R", "PlClsD2R"]
        .iter()
        .zip(shown_classes(state, star, p))
    {
        let name = names
            .strings
            .list("PLCLS")
            .and_then(|l| l.get(usize::from(class)))
            .cloned()
            .unwrap_or_default();
        t.insert((*rect).into(), name);
    }
    // Fertility for the people most of it are, shipyard capacity and
    // specials as the system panel's SURVEY words them (`0x572b30`).
    let fertility = crate::system_screen::dominant(state, p)
        .map(|((species, _), _)| species)
        .or(info.as_ref().map(|i| i.race.species))
        .and_then(|s| crate::system_screen::fertility_word(state, p, s, names));
    t.insert("AvgFertR#2".into(), fertility.unwrap_or_else(|| "-".into()));
    if let (Some(r), Some(i)) = (rules, info.as_ref()) {
        let colour = crate::system_screen::gravity_colour(r, b.gravity, i.gravity);
        c.view.colours.insert("GravityR#2".into(), colour);
    }
    let t = &mut c.view.texts;
    t.insert(
        "SYrdCapR#2".into(),
        crate::system_screen::shipyard_word(state, p, names),
    );
    t.insert(
        "SpecialR#2".into(),
        crate::system_screen::specials(p, names),
    );
    let e = &p.economy;
    let n = |f: moo3_core::Fixed| f.round().to_string();
    // Industry and test tubes are cut down (slots `0x2d4` and `0x2d8`, both
    // `0x6f3b30`).
    let whole = |f: moo3_core::Fixed| f.trunc().to_string();
    let produced = "@121,0";
    let need = "@189,0";
    t.insert(format!("FoodProR/EUINRect{produced}"), n(e.bio));
    let bio_need = e.bio_food_needed + e.industry_bio_wanted;
    t.insert(format!("FoodProR/EUINRect{need}"), n(bio_need));
    // What is made is coloured as on the Planets list, by the same slots.
    let ore_need = e.mineral_food_needed + e.industry_minerals_wanted;
    for (row, colour) in [
        ("FoodProR", goods_colour(e.bio, bio_need, e.bio_balance)),
        (
            "MnrlProR",
            goods_colour(e.minerals, ore_need, e.mineral_balance),
        ),
    ] {
        let at = format!("{row}/EUINRect{produced}");
        c.view.colours.insert(at, colour);
    }
    let t = &mut c.view.texts;
    t.insert(format!("MnrlProR/EUINRect{produced}"), n(e.minerals));
    t.insert(format!("MnrlProR/EUINRect{need}"), n(ore_need));
    t.insert(format!("CmntProR/EUINRect{produced}"), whole(e.industry));
    // Production points: what this turn's building buys from the
    // industry (slot 195); test tubes the ledger's research (slot 182);
    // research points what the research share buys (slot 204), both as
    // things stand and not as last turn left them.
    let (_, points) = moo3_sim::spending::planet_spending(state, p);
    t.insert(format!("ProdPtsR/EUINRect{produced}"), points.to_string());
    t.insert(format!("TestTbsR/EUINRect{produced}"), whole(e.research));
    t.insert(
        format!("RsrcPtsR/EUINRect{produced}"),
        moo3_sim::spending::research_points(state, p).to_string(),
    );
    // DEA employment: the employed over the jobs (slots 134 and 135);
    // productivity the colony factor (slot 136).
    if let Some(r) = rules {
        let (_, jobs, _) = moo3_sim::economy::planet_staffing(&r.dea, &r.research, p);
        t.insert(
            "DEAEmplR/EUINRect@190,0".into(),
            format!(
                "{} / {}",
                e.employed.to_f64().round() as i64,
                jobs.to_f64().round() as i64
            ),
        );
        t.insert(
            "PopProdR/EUINRect@190,0".into(),
            productivity_words(
                e.employed,
                jobs,
                moo3_sim::economy::standing_factor(p),
                state.edition,
            ),
        );
    } else {
        for k in ["DEAEmplR", "PopProdR"] {
            t.insert(format!("{k}/EUINRect@190,0"), "-".into());
        }
    }
    let worst = state.unrest_shown(p);
    let word = unrest_word(usize::from(worst));
    t.insert("UnrstLvR/EUINRect@190,0".into(), word.into());
    // Its picture by the worst state, as the top bar's (`0x8f8da0`):
    // the layout's `ico_plnts_revolt2` only for a revolt.
    let icon = match worst {
        0 | 5.. => "ico_plnts_stable2",
        1..=3 => "ico_plnts_unrest2",
        _ => "ico_plnts_revolt2",
    };
    c.view.pictures.insert("UrstIcon".into(), icon.into());
    planet_economics(state, names, p, star, queued, &mut c);
    Some(c)
}

/// DEA Productivity from Population (`0x572b30` at `0x573c4c`): the colony
/// factor, or the employed over the jobs while some of these stand empty.
/// A half is added before `%.0f` rounds, so 147.2% reads 148%
/// (`original-bugs.md`, row 150).
fn productivity_words(
    employed: moo3_core::Fixed,
    jobs: moo3_core::Fixed,
    factor: moo3_core::Fixed,
    edition: moo3_sim::Edition,
) -> String {
    let part = if employed >= jobs {
        factor
    } else {
        employed.checked_div(jobs).unwrap_or(factor)
    };
    percent(f64::from(part.to_f64() as f32), edition)
}

/// A part in whole per cent. The original adds a half and rounds after that
/// (`0x57d7f5`, `0x573d0c`); version 1.3 rounds once.
pub(crate) fn percent(part: f64, edition: moo3_sim::Edition) -> String {
    let more = if edition.is_original() { 0.5 } else { 0.0 };
    format!("{:.0}%", part * 100.0 + more)
}

/// What `money` is of `budget` in per cent, rounded as the planet's own
/// screen writes it (`%.0f%%`, `0x5776a1`).
pub(crate) fn whole_percent(money: i64, budget: i64) -> i64 {
    (money as f64 / budget.max(1) as f64 * 100.0).round_ties_even() as i64
}

/// A planet's REVENUE box (`0x576ac0`): GDP (slot 37), tax income (slot
/// 183), trade (slot 38) and grants (slot 35); the turn's expenses; the
/// bank now (slot 287) and after the turn, which counts the tax and the
/// grants but not the trade (the original's sum).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Revenue {
    pub gdp: i64,
    pub tax: i64,
    pub trade: i64,
    pub grants: i64,
    pub expenses: moo3_sim::spending::Expenses,
    pub start: i64,
}

impl Revenue {
    /// INCOME: tax and grants.
    pub fn income(&self) -> i64 {
        self.tax + self.grants
    }

    /// ENDING BANK.
    pub fn end(&self) -> i64 {
        self.start + self.income() - self.expenses.total()
    }
}

/// What a planet's REVENUE box shows. Its tax is what the planet would
/// collect as things stand, not what it did last turn (`0x69d930`). The
/// system rate counts as soon as it is ordered (order 4), as the planet's
/// own does in [`ordered_planet`].
pub fn revenue(
    state: &GameState,
    star: usize,
    p: &moo3_sim::system::Planet,
    queued: &[Command],
) -> Revenue {
    let (expenses, _) = moo3_sim::spending::planet_spending(state, p);
    let ordered = queued.iter().rev().find_map(|c| match c {
        Command::SetSystemTax { rate } => {
            Some(moo3_core::Fixed::from_int(i64::from(*rate)).div_int(1000))
        }
        _ => None,
    });
    let tax = match ordered {
        Some(rate) => moo3_sim::homeworld::tax_income_at(state, star, p, rate),
        None => moo3_sim::homeworld::tax_income(state, star, p),
    };
    Revenue {
        gdp: p.economy.gross_product,
        tax,
        trade: p.economy.trade,
        grants: p.budget.granted,
        expenses,
        start: p.budget.balance,
    }
}

/// The planet of `me` as this turn's orders leave it: how it spends its
/// money, its tax rate, its gift and its two build queues. In the original
/// an order counts at once (`0x6faf70`), so what a planet's screens show of
/// its money goes by this.
pub fn ordered_planet<'a>(
    state: &'a GameState,
    me: EmpireId,
    (star, orbit): (usize, u8),
    queued: &[Command],
) -> Option<std::borrow::Cow<'a, moo3_sim::system::Planet>> {
    use moo3_sim::planet_buildings::Queue;
    use std::borrow::Cow;
    let old = planet_at(state, star, orbit).filter(|p| p.owner == Some(me))?;
    if queued.is_empty() {
        return Some(Cow::Borrowed(old));
    }
    let mut p = old.clone();
    let e = state.empire(me)?;
    let here = |s: &moo3_core::StarId, o: &u8| s.0 as usize == star && *o == orbit;
    for c in queued {
        match c {
            Command::SetSpendingShare {
                star,
                orbit,
                category,
                share,
            }
            | Command::PushSpendingShare {
                star,
                orbit,
                category,
                share,
            } if here(star, orbit) => {
                if let Some(s) = p.budget.shares.get_mut(usize::from(*category)) {
                    *s = *share;
                }
            }
            Command::SetPlanetTax { star, orbit, rate } if here(star, orbit) => {
                p.tax_rate = moo3_core::Fixed::from_int(i64::from(*rate)).div_int(1000);
            }
            Command::SetGift { star, orbit, on } if here(star, orbit) => p.budget.gift_on = *on,
            Command::BuildShips {
                star,
                orbit,
                design,
                count,
            } if here(star, orbit) => {
                p.ship_queue
                    .extend(state.ship_item(me, *design, *count).ok());
            }
            Command::RecruitTroops {
                star,
                orbit,
                kind,
                count,
            } if here(star, orbit) => {
                let item = unit_item(state, e, usize::from(*kind), *count);
                p.ship_queue.extend(item);
            }
            Command::BuildBuilding {
                star, orbit, tech, ..
            } if here(star, orbit) => {
                if let Ok((item, to)) = state.building_item(me, *star, *orbit, *tech) {
                    match to {
                        Queue::Military => p.ship_queue.push(item),
                        Queue::Planetary => p.planet_queue.push(item),
                        Queue::Improvements => p.improvement_queue.push(item),
                    }
                }
            }
            Command::MoveBuild {
                star,
                orbit,
                queue,
                from,
                to,
            } if here(star, orbit) => {
                let (from, to) = (usize::from(*from), usize::from(*to));
                moo3_sim::shipyard::move_item(build_queue_mut(&mut p, *queue), from, to);
            }
            Command::RemoveBuild {
                star,
                orbit,
                queue,
                at,
            } if here(star, orbit) => {
                let q = build_queue_mut(&mut p, *queue);
                if usize::from(*at) < q.len() {
                    q.remove(usize::from(*at));
                }
            }
            Command::ScrapBuild {
                star,
                orbit,
                queue,
                at,
                on,
            } if here(star, orbit) => {
                if let Some(i) = build_queue_mut(&mut p, *queue).get_mut(usize::from(*at)) {
                    i.scrap = *on;
                }
            }
            // CLEAR QUEUED, or Shift with MARK OBSOLETE.
            Command::ClearDesignBuilds { design, started } => {
                moo3_sim::shipyard::drop_ships(&mut p.ship_queue, |d| d == *design, *started);
            }
            _ => {}
        }
    }
    Some(Cow::Owned(p))
}

/// A planet's build queue by its number in the orders: 0 the military one,
/// else the planetary one.
pub(crate) fn build_queue_mut(
    p: &mut moo3_sim::system::Planet,
    which: u8,
) -> &mut Vec<moo3_sim::shipyard::BuildItem> {
    if which == 0 {
        &mut p.ship_queue
    } else {
        &mut p.planet_queue
    }
}

/// A planet's economy areas by kind: those built, and those in its
/// improvement queue.
pub fn area_counts(p: &moo3_sim::system::Planet) -> ([usize; 9], [usize; 9]) {
    let (mut built, mut planned) = ([0; 9], [0; 9]);
    for r in &p.body.regions {
        for a in r.areas.0.iter().flatten() {
            built[usize::from(a.code())] += 1;
        }
    }
    for i in p.improvement_queue.iter().filter(|i| i.building.is_none()) {
        if let Some(n) = planned.get_mut(usize::from(i.design)) {
            *n += 1;
        }
    }
    (built, planned)
}

/// From where the ECONOMICS panels shorten INCOME, EXPENSES and the bank,
/// and from where the parts of them (`0x576ac0`, both panels').
pub const SUMS_FROM: i64 = 10_000;
pub const PARTS_FROM: i64 = 100_000;

/// The figures of the small ECONOMICS panel that go by the tax: Tax Income,
/// INCOME and ENDING BANK.
pub fn income_texts(
    names: &Names,
    r: &Revenue,
    t: &mut std::collections::BTreeMap<String, String>,
) {
    let mut line = |at: &str, n, from| t.insert(format!("RevnuRct/@{at}"), amount(names, n, from));
    line("101,53", r.tax, PARTS_FROM);
    line("101,98", r.income(), SUMS_FROM);
    line("125,154", r.end(), SUMS_FROM);
}

/// The ECONOMICS panel: the planet's revenue and its bank.
fn planet_economics(
    state: &GameState,
    names: &Names,
    p: &moo3_sim::system::Planet,
    star: usize,
    queued: &[Command],
    c: &mut ScreenContent,
) {
    let t = &mut c.view.texts;
    let money = |n: i64| amount(names, n, PARTS_FROM);
    let sum = |n: i64| amount(names, n, SUMS_FROM);
    let r = revenue(state, star, p, queued);
    t.insert("RevnuRct/@101,22".into(), money(r.gdp));
    let rate = planet_tax_percent(p, star, queued);
    t.insert("RevnuRct/EUINRect@116,36".into(), format!("{rate}%"));
    t.insert("RevnuRct/@101,65".into(), money(r.trade));
    t.insert("RevnuRct/@101,78".into(), money(r.grants));
    t.insert("RevnuRct/@118,117".into(), sum(r.expenses.total()));
    t.insert("RevnuRct/@125,140".into(), sum(r.start));
    income_texts(names, &r, t);
    c.view
        .checks
        .insert(ECON_AI.into(), viceroy_on(p, star, queued));
}

/// The planet screen's larger ECONOMICS panel (`Planet_economics_2`),
/// which its ECONOMICS heading (`ToPF2Btn`) swaps in for the small one and
/// its own (`ToPF1Btn`) swaps back. It places itself on the screen.
pub const ECONOMICS_PANEL: &str = "Planet_economics_2";

/// The panel's funding sliders, the spending category each sets (order
/// 6) and where its share is written: FUNDING LEVELS' three after their
/// words, the two build queues' in their own boxes.
pub const FUNDING: [(&str, usize, &str); 5] = [
    ("EconSldR", moo3_sim::spending::IMPROVEMENTS, "EconText"),
    ("EnvrSldR", moo3_sim::spending::TERRAFORMING, "EnvrText"),
    ("RschSldR", moo3_sim::spending::RESEARCH, "RschText"),
    ("MiltSldR", moo3_sim::spending::MILITARY, "MiltFndR"),
    ("PlntSldR", moo3_sim::spending::PLANETARY, "PlntFndR"),
];

/// A planet's spending share in `category`, with the player's orders this
/// turn.
pub fn spending_share(
    p: &moo3_sim::system::Planet,
    star: usize,
    category: usize,
    queued: &[Command],
) -> u16 {
    queued
        .iter()
        .rev()
        .find_map(|c| match c {
            Command::SetSpendingShare {
                star: s,
                orbit,
                category: k,
                share,
            }
            | Command::PushSpendingShare {
                star: s,
                orbit,
                category: k,
                share,
            } if s.0 as usize == star && *orbit == p.orbit && usize::from(*k) == category => {
                Some(*share)
            }
            _ => None,
        })
        .unwrap_or_else(|| p.budget.shares.get(category).copied().unwrap_or(0))
}

/// The foreign office screen, its DIPLOMACY and FOREIGN MATRIX tabs (the
/// original's `SMRTAPTR` targets; [`crate::diplomacy_screen`] draws what
/// the first holds), and where the tab's panel goes and the matrix it
/// replaces.
/// The frame the FOREIGN OFFICE tab opens, and the screen in it.
pub const FOREIGN_OFFICE_FRAME: &str = "MainUI_ForeignOfficePanel_Frame";
pub const FOREIGN_OFFICE: &str = "ForeignOffice_screen_Matrix";
pub const DIPLOMACY_TAB: &str = "FO_Diplomacy_panel";
pub const MATRIX_TAB: &str = "FO_Foreign_Matrix_panel";
pub const FOREIGN_PANEL_AT: &str = "FODstRct";
pub const FOREIGN_MATRIX: &str = "ForMaRct";

/// The foreign office's ORION SENATE tab and its parts.
pub const SENATE_TAB: &str = "FO_Orion_Senate_panel";
/// The foreign office's ORION SENATE tab button (the layout's `OriSBtnR`,
/// which `0x43bb50` finds by its tag `OriSnBtn`).
pub const SENATE_BUTTON: &str = "OriSBtnR";

/// Whether the foreign office's ORION SENATE tab opens for `me`
/// (`0x43bb50`): an empire with no seat at all (`0x5c0c40` gives -1) sees
/// the tab greyed (its slot `+0x8c`, words in colour 7) and
/// it does nothing; an observer's seat (0) or better opens it. The
/// senate itself sits from the first turn (`0x5c1000` from `0x4c62d0`).
pub fn senate_tab_open(state: &GameState, me: EmpireId) -> bool {
    state.senate.sits(me)
}

/// The presidential ballot, laid over the bill box while an election
/// runs, and its radio group (two candidates, then ABSTAIN).
pub const ELECTION_PANEL: &str = "FO_Orion_Senate_Election";
pub const ELECTION_AT: &str = "OSenateR";
pub const ELECTION_VOTE: &str = "EUINRect@0,193";
const ELECTION_ABSTAIN: usize = 2;

/// Whether an election waits for `player`'s vote, so that the foreign
/// office opens at it by itself (`0x450220`): the player sits as a member
/// and has cast no ballot.
pub fn election_waits(state: &GameState, player: Option<EmpireId>) -> bool {
    player.is_some_and(|me| {
        state.senate.election
            && state.senate.seat(me) == moo3_sim::senate::seat::MEMBER
            && ballot_cast(state, me, &[]).is_none()
    })
}

/// The candidate `me` voted for, by a ballot cast or queued.
fn ballot_cast(state: &GameState, me: EmpireId, queued: &[Command]) -> Option<EmpireId> {
    let slot = usize::try_from(me.0).unwrap_or(usize::MAX);
    let senate = crate::senate_screen::shown_senate(state, me, queued);
    senate.ballots.get(slot).copied().flatten()
}

/// The small portrait of an empire's ruler (`0x6caf50`): by its species
/// and race number, one of so many. The original draws which at each
/// showing; here it is the same all turn.
fn leader_picture(state: &GameState, id: EmpireId) -> Option<String> {
    let e = state.empire(id)?;
    let r = &state.races.as_ref()?.race_for(id, e.race)?.race;
    let many = match (r.species, r.race) {
        (0, 0) | (4, 0) => 2,
        (0, 1 | 2) | (1 | 6, 0) | (3 | 7, 0 | 1) => 3,
        _ => 1,
    };
    let n = (state.turn + id.0) % many;
    Some(format!("pic_leader_{}_{}_{n}_sm", r.species, r.race))
}

/// Where the ballot shows each candidate: portrait, flag and names.
pub(crate) const CANDIDATES: [[&str; 3]; 2] = [
    ["EUINRect@18,44", "EUINRect@4,154", "OrElectR//@39.5,150"],
    ["EUINRect@206,44", "EUINRect@290,154", "OrElectR//@163,150"],
];

/// The ballot while an election runs (`0x43ae20`): the two candidates and
/// the player's vote, queued or cast, else ABSTAIN. A vote once given
/// stays, its buttons greyed. `None` without an election.
pub fn election_content(
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
    strings: &moo3_data::Strings,
) -> Option<ScreenContent> {
    let me = shown_empire(state, player)?;
    let senate = &state.senate;
    if !senate.election {
        return None;
    }
    let mut c = ScreenContent::default();
    let words = strings
        .get("FOECANDT")
        .unwrap_or("%name% /p%empire% empire");
    for (leader, [portrait, flag, names]) in senate.leaders.iter().zip(CANDIDATES) {
        let Some((id, e)) = leader.and_then(|id| Some((id, state.empire(id)?))) else {
            continue;
        };
        if let Some(p) = leader_picture(state, id) {
            c.view.pictures.insert(portrait.into(), p);
        }
        c.view
            .pictures
            .insert(flag.into(), format!("pflag{:02}_g", e.flag));
        let tint = crate::scene::empire_color(state, id);
        c.view.tints.insert(
            flag.into(),
            [tint[0], tint[1], tint[2]].map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8),
        );
        let ruler = e.ruler.as_ref().map(|r| r.name.full()).unwrap_or_default();
        let words = words.trim().replace("%name%", &ruler);
        c.view
            .texts
            .insert(names.into(), words.replace("%empire%", &e.name));
    }
    let cast = ballot_cast(state, me, queued);
    let button = cast.and_then(|c| senate.leaders.iter().position(|l| *l == Some(c)));
    c.view
        .radio
        .insert(ELECTION_VOTE.into(), button.unwrap_or(ELECTION_ABSTAIN));
    if button.is_some() {
        c.view.buttons.insert(ELECTION_VOTE.into(), 3);
        c.view
            .colours
            .insert("RBtnR003".into(), crate::system_screen::GREYED);
    } else {
        // ABSTAIN is pressed, so its word moves (`0x43acc0`).
        c.view.nudge.insert("RBtnR003".into(), [2.0, 2.0]);
    }
    Some(c)
}

/// The order the ballot's button `button` sends (`0x43acc0`): 0 and 1 vote
/// for a candidate at once; ABSTAIN sends nothing, and nor does any button
/// once the vote is given.
pub fn ballot_order(
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
    button: usize,
) -> Option<Command> {
    let me = shown_empire(state, player)?;
    if ballot_cast(state, me, queued).is_some() {
        return None;
    }
    let candidate = (*state.senate.leaders.get(button)?)?;
    Some(Command::SenateBallot { candidate })
}

/// A bill's or law's name (`0x5c3b50`): a proposal's `Title` string with
/// the empire it is about in for `%empire%`, or a law's. Without the
/// strings, or a target for a proposal, the row's name stands in.
pub fn bill_title(
    state: &GameState,
    strings: &moo3_data::Strings,
    id: moo3_sim::senate::BillId,
    target: Option<EmpireId>,
) -> String {
    let rules = state.races.as_ref().map(|r| &r.senate);
    let k = match id {
        moo3_sim::senate::BillId::Proposal(k) => k,
        moo3_sim::senate::BillId::Law(row) => {
            return rules
                .and_then(|r| r.laws.get(usize::from(row)))
                .map(|l| {
                    let title = strings.get(&l.title).map(str::trim);
                    title.unwrap_or(&l.name).to_owned()
                })
                .unwrap_or_else(|| format!("Law {row}"))
        }
    };
    let rule = rules.and_then(|r| r.proposals.get(usize::from(k)));
    let base = rule.map_or_else(|| format!("Proposal {k}"), |p| p.name.clone());
    let Some(e) = target.and_then(|t| state.empire(t)) else {
        return base;
    };
    match rule.and_then(|p| strings.get(p.title.trim())) {
        Some(title) => title.trim().replace("%empire%", &e.name),
        None => format!("{base}: {}", e.name),
    }
}

/// The planet screen's PLANETARY INFRASTRUCTURE panel, where it goes
/// (`PStrcDst`), and its parts.
pub const STRUCTURES_PANEL: &str = "Planetary_structures_panel";
pub const AREA_BOX: &str = "DEA2AddR";
pub const ADD_TO_REGION: &str = "AddToReg";

/// REMOVE THIS ITEM.
pub const REMOVE_STRUCTURE: &str = "ScrpBldR";
/// REGIONS AND STRUCTURES' list, and how many of its lines show.
pub const STRUCTURE_LIST: &str = "PlntBldg";

/// A line of REGIONS AND STRUCTURES that ADD TO REGION and REMOVE THIS
/// ITEM work on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureLine {
    /// REGION n: (`PSTRREGN`), with its fertility and its people.
    Region(u8),
    /// An economy area, by region and slot (0 and 1 general, 2 the
    /// spaceport).
    Area { region: u8, slot: u8 },
    /// A place zoned for an area not built yet (`Planet_DEARequest_Template`).
    Request { place: u8 },
    /// A building, by its region and area slot
    /// ([`moo3_sim::demolition::NOWHERE`] for none), and whether it is
    /// marked to be pulled down.
    Building(moo3_sim::demolition::Condemned, bool),
    /// An item of the improvement queue.
    Improvement(u8),
}

/// The offer after (or before) `i` of `n`, going round.
pub fn next_offer(i: usize, n: usize, back: bool) -> usize {
    let n = n.max(1);
    if back {
        (i % n + n - 1) % n
    } else {
        (i + 1) % n
    }
}

/// What an economy area of `kind` costs the empire to build, as the
/// order prices it (`mBuildAU`).
pub(crate) fn area_cost(state: &GameState, e: &moo3_sim::Empire, kind: u8) -> Option<i64> {
    let rules = state.races.as_deref()?;
    let area = moo3_sim::economy::AreaKind::from_code(i64::from(kind))?;
    let mods = rules
        .race_for(e.id, e.race)
        .map(|i| i.modifiers(&e.effects()))
        .unwrap_or_default();
    let tag = moo3_sim::modifiers::Tag::new("mBuildAU");
    let item = moo3_sim::improvements::area_order(
        &rules.dea.base_cost,
        area,
        mods.add(tag),
        mods.mul(tag),
    );
    Some(item.cost)
}

/// An area kind's name as the list writes it (`DEANM`: "Mining DEA").
pub(crate) fn area_name(names: &Names, code: u8) -> String {
    names
        .strings
        .list("DEANM")
        .and_then(|l| l.get(usize::from(code)).cloned())
        .unwrap_or_else(|| {
            let kind = names
                .area_kinds
                .get(usize::from(code))
                .cloned()
                .unwrap_or_else(|| format!("Area {code}"));
            format!("{kind} DEA")
        })
}

/// The viewer's planet at `orbit` of `star` as this turn's zoning
/// orders will leave it: places planned or changed (order 62), areas
/// marked (orders 2 and 103). The original's panel shows a new place at
/// once (`0x580ff0`).
pub(crate) fn own_planet(
    state: &GameState,
    player: Option<EmpireId>,
    star: usize,
    orbit: u8,
    queued: &[Command],
) -> Option<moo3_sim::system::Planet> {
    let me = shown_empire(state, player)?;
    let mut p = planet_at(state, star, orbit)
        .filter(|p| p.owner == Some(me))?
        .clone();
    let here = |s: &moo3_core::StarId, o: &u8| s.0 as usize == star && *o == orbit;
    for c in queued {
        match *c {
            Command::SetZone {
                star: ref s,
                orbit: ref o,
                place,
                action,
                value,
                region,
            } if here(s, o) => {
                match action {
                    0 => moo3_sim::zoning::plan(&mut p, place, value, region, true),
                    1 => moo3_sim::zoning::set_kind(&mut p, place, value, true),
                    2 => moo3_sim::zoning::set_region(&mut p, place, region, true),
                    _ => moo3_sim::zoning::set_state(&mut p, place, value),
                };
            }
            Command::MarkArea {
                star: ref s,
                orbit: ref o,
                region,
                slot,
                on,
            } if here(s, o) => {
                moo3_sim::demolition::mark(&mut p, region, slot, on);
            }
            Command::MarkBuilding {
                star: ref s,
                orbit: ref o,
                region,
                slot,
                id,
                on,
            } if here(s, o) => {
                let at = moo3_sim::demolition::Condemned { region, slot, id };
                moo3_sim::demolition::mark_building(&mut p, at, on);
            }
            Command::ReplaceArea {
                star: ref s,
                orbit: ref o,
                region,
                slot,
                kind,
            } if here(s, o) => {
                moo3_sim::demolition::replace(&mut p, region, slot, kind);
            }
            // The improvement queue, whose items the panel lists.
            Command::BuildBuilding {
                star: s,
                orbit: o,
                tech,
                ..
            } if here(&s, &o) => {
                let made = state.building_item(me, s, o, tech).ok();
                if let Some((item, moo3_sim::planet_buildings::Queue::Improvements)) = made {
                    p.improvement_queue.push(item);
                }
            }
            Command::MoveBuild {
                star: ref s,
                orbit: ref o,
                queue: 2,
                from,
                to,
            } if here(s, o) => {
                let (from, to) = (usize::from(from), usize::from(to));
                moo3_sim::shipyard::move_item(&mut p.improvement_queue, from, to);
            }
            Command::RemoveBuild {
                star: ref s,
                orbit: ref o,
                queue: 2,
                at,
            } if here(s, o) && usize::from(at) < p.improvement_queue.len() => {
                let item = p.improvement_queue.remove(usize::from(at));
                moo3_sim::zoning::unqueue(&mut p, &item);
            }
            Command::ScrapBuild {
                star: ref s,
                orbit: ref o,
                queue: 2,
                at,
                on,
            } if here(s, o) => {
                if let Some(i) = p.improvement_queue.get_mut(usize::from(at)) {
                    i.scrap = on;
                }
            }
            _ => {}
        }
    }
    Some(p)
}

/// Who holds the planet at `orbit` of `star`.
fn p_owner(state: &GameState, star: usize, orbit: u8) -> Option<EmpireId> {
    planet_at(state, star, orbit)?.owner
}

/// The order ADD TO REGION gives (`0x582da0`). An area kind goes by the
/// picked line: on a region (its heading or people) a place zoned for
/// it (order 62, action 0, the first free place); on a zoned place that
/// place's kind changed (action 1); on a built area of another kind, the
/// area marked to be pulled down and the kind zoned in its place (order
/// 103). With no such line the original's button is off.
pub fn structure_order(
    state: &GameState,
    (star, orbit): (usize, u8),
    kind: u8,
    line: Option<StructureLine>,
    queued: &[Command],
) -> Option<Command> {
    let p = own_planet(state, p_owner(state, star, orbit), star, orbit, queued)?;
    let p = &p;
    let at = moo3_core::StarId(u32::try_from(star).ok()?);
    match line? {
        StructureLine::Region(region) => Some(Command::SetZone {
            star: at,
            orbit,
            // The first place with no kind (slot `0x384`, `0x6ae9f0`).
            place: u8::try_from(moo3_sim::zoning::free_place(p)?).ok()?,
            action: 0,
            value: kind,
            region,
        }),
        StructureLine::Request { place } => {
            let z = moo3_sim::zoning::get(p, usize::from(place));
            (z.kind != kind).then_some(Command::SetZone {
                star: at,
                orbit,
                place,
                action: 1,
                value: kind,
                region: z.region,
            })
        }
        StructureLine::Area { region, slot } => {
            let now = p
                .body
                .regions
                .get(usize::from(region))?
                .areas
                .0
                .get(usize::from(slot))
                .copied()
                .flatten()?;
            (now.code() != kind).then_some(Command::ReplaceArea {
                star: at,
                orbit,
                region,
                slot,
                kind,
            })
        }
        StructureLine::Building(..) | StructureLine::Improvement(_) => None,
    }
}

/// The order REMOVE THIS ITEM gives: a built area marked to be pulled
/// down, or the mark taken off (order 2); a building likewise (orders 25
/// to 27); a zoned place cleared (order 62, action 1 with no kind, which
/// takes a queued area out of the queue too); an item of the improvement
/// queue marked to be scrapped at the turn's end, or not any more.
pub fn remove_order(
    state: &GameState,
    (star, orbit): (usize, u8),
    line: StructureLine,
    queued: &[Command],
) -> Option<Command> {
    let p = own_planet(state, p_owner(state, star, orbit), star, orbit, queued)?;
    let p = &p;
    let at = moo3_core::StarId(u32::try_from(star).ok()?);
    match line {
        StructureLine::Area { region, slot } => {
            let r = p.body.regions.get(usize::from(region))?;
            Some(Command::MarkArea {
                star: at,
                orbit,
                region,
                slot,
                on: r.marked.get(usize::from(slot))?.is_none(),
            })
        }
        StructureLine::Request { place } => Some(Command::SetZone {
            star: at,
            orbit,
            place,
            action: 1,
            value: 0,
            region: moo3_sim::zoning::get(p, usize::from(place)).region,
        }),
        StructureLine::Building(b, marked) => Some(Command::MarkBuilding {
            star: at,
            orbit,
            region: b.region,
            slot: b.slot,
            id: b.id,
            on: !marked,
        }),
        StructureLine::Improvement(k) => {
            let item = p.improvement_queue.get(usize::from(k))?;
            Some(Command::ScrapBuild {
                star: at,
                orbit,
                queue: 2,
                at: k,
                on: !item.scrap,
            })
        }
        StructureLine::Region(_) => None,
    }
}

/// The planet before or after the one at `at` in `all`, going round
/// (`0x4c7c30`, `0x572210`): from one not in it the first, or going back the
/// last. `end` goes straight to that end instead: the last, or the first.
pub fn step_planet(
    all: &[(usize, u8)],
    at: (usize, u8),
    back: bool,
    end: bool,
) -> Option<(usize, u8)> {
    let now = all.iter().position(|&p| p == at).filter(|_| !end);
    let next = now.and_then(|i| {
        let i = if back { i.checked_sub(1)? } else { i + 1 };
        all.get(i)
    });
    let ends = [all.first(), all.last()];
    next.or(ends[usize::from(back != end)]).copied()
}

/// The empire's planets as it lists them (slot `0x2d4`, `0x6763b0`): system
/// by system as it first gained one there, and in each as it gained them.
pub fn held_planets(state: &GameState, empire: EmpireId) -> Vec<(usize, u8)> {
    let mut held = state
        .empire(empire)
        .map(|e| e.holdings.clone())
        .unwrap_or_default();
    moo3_sim::sharing::hold(&mut held, empire, &state.galaxy.systems);
    let one = |(star, orbits): (u32, Vec<u8>)| orbits.into_iter().map(move |o| (star as usize, o));
    held.into_iter().flat_map(one).collect()
}

/// The empire's systems as it lists them (slot `0x2d8`, `0x6763d0`): in the
/// order it first gained a planet there.
pub fn held_systems(state: &GameState, empire: EmpireId) -> Vec<moo3_core::StarId> {
    let stars = held_planets(state, empire).into_iter();
    let mut out: Vec<moo3_core::StarId> = stars.map(|(s, _)| moo3_core::StarId(s as u32)).collect();
    out.dedup();
    out
}

/// A number in Roman numerals, as planets are numbered within a system.
pub fn roman(mut n: u32) -> String {
    const PARTS: [(u32, &str); 9] = [
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (v, s) in PARTS {
        while n >= v {
            out.push_str(s);
            n -= v;
        }
    }
    out
}

/// A planet's name: its star's name and its place among the system's
/// planets, counted out from the star (`Sol III`). Without names, the
/// star's number stands in.
pub fn planet_name(state: &GameState, star: usize, index: usize) -> String {
    let system = state.galaxy.systems.get(star).and_then(Option::as_ref);
    if let Some(p) = system.and_then(|s| s.planets.get(index)) {
        if !p.name.is_empty() {
            return p.name.clone();
        }
    }
    let star = state
        .galaxy
        .names
        .get(star)
        .cloned()
        .unwrap_or_else(|| format!("Star {star}"));
    format!("{star} {}", roman(index as u32 + 1))
}

/// The shipyards' list of the empire's current designs (not deleted):
/// name, hull size and cost, obsolete ones marked.
/// The shipyards' design panel: the design being worked on, which its two
/// tabs share (`0x958e7c`), and NEW DESIGN's (`Tab00006`) ship size, class
/// and mission as picked in its three boxes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NewDesign {
    /// The version of the game, for what has no game at hand: 1.3 keeps the
    /// screen to the design (`docs/plans/ship-design-1.3.md`). Set as the
    /// tab opens ([`seed_new_design`]).
    pub edition: moo3_sim::Edition,
    /// CURRENT DESIGNS is the open tab, not NEW DESIGN (`0x90b084` clear).
    pub current: bool,
    /// CLEAR QUEUED is hidden on CURRENT DESIGNS: its list came out empty,
    /// and the design has not been shown whole since (`0x517cd0`).
    pub clear_hidden: bool,
    /// CURRENT DESIGNS' list is to be filled and picked from again, once
    /// the order just given is in it.
    pub refill: bool,
    pub hull: usize,
    /// The size AUTO-BUILD moved the design up from, and the one it went to
    /// (`original-bugs.md`, 185). The next AUTO-BUILD starts from the first,
    /// until a size is picked by hand.
    pub moved: Option<(usize, usize)>,
    pub style: usize,
    pub mission: u32,
    pub draft: Option<moo3_sim::designer::Draft>,
    /// The open item panel.
    pub panel: Option<crate::design_panels::Panel>,
    /// CONFIRM DESIGN stays grey though no panel is open: one item panel
    /// was opened from another (`0x958ebd`, `original-bugs.md`). It goes
    /// when the design is next shown whole.
    pub confirm_stuck: bool,
    /// The item panels sliding open and shut, by kind.
    pub slide: crate::slide::Drawer<usize>,
    /// The picked line of the parts box (`0x958e84`). Only opening the tab
    /// and an item panel's CONFIRM go back to the armour line; it may be past
    /// the end of a design's parts, and then none is lit.
    pub part_pick: usize,
    /// The design and the line SELECTED ITEM INFORMATION was last written
    /// for. Its words stay until a line is lit again (`0x516630`,
    /// [`NewDesign::light`]).
    pub pane: Option<(Box<moo3_data::ShipDesign>, usize)>,
    /// The armour class and thickness last put in a design on either tab
    /// (`+0x130`, `+0x12c`), which the pane names ([`NewDesign::told`]).
    pub last_armour: Vec<moo3_data::ships::Component>,
    /// The fighter and missile chassis options turned on: they stay on
    /// when WEAPONS is opened again (`original-bugs.md`).
    pub chassis_options: [Vec<usize>; 2],
    /// The engine and shield last put in, which their panels open on.
    pub last_parts: crate::design_panels::LastParts,
    /// The design as the details lines still show it after a box changed
    /// its size, class or mission (`original-bugs.md`).
    pub stale: Option<Box<moo3_data::ShipDesign>>,
    /// The tab has been opened: until then it shows, and a click starts
    /// from, what it opens on ([`seed_new_design`]).
    pub started: bool,
    /// The NAME box, whose words CONFIRM DESIGN gives the design.
    pub name: NameBox,
    /// The parts were changed by hand since the tab opened (`0x90b080`):
    /// leaving asks DISCARD CHANGES?. Another size, class, mission or name
    /// does not count.
    pub changed: bool,
    /// A design was just confirmed: the DESIGN CONFIRMED strip is up, and
    /// there is no design to work on until a box is picked or the tab opens
    /// again (`0x958e80` clear).
    pub confirmed: bool,
    /// The box over the screen, if one is up.
    pub asks: Option<DesignAsk>,
    /// The Stealth box's setting (`+0x4c0`), which AUTO-BUILD reads, and
    /// whether the box shows ticked: CONFIRM DESIGN clears the setting alone
    /// (`original-bugs.md`).
    pub stealth: bool,
    pub stealth_box: bool,
}

impl NewDesign {
    /// The parts listed again (`0x516b40`): the picked line is lit and told
    /// in SELECTED ITEM INFORMATION. Past the end of the parts there is none
    /// to light, and the old words stay.
    pub fn light(&mut self) {
        if let Some(d) = self.draft.as_ref().map(|d| d.design.clone()) {
            // In 1.3 the armour's, which every design has.
            if !self.edition.is_original() && self.part_pick >= bucket_len(&d) {
                self.part_pick = 0;
            }
            let told = self.told(d);
            if self.part_pick < bucket_len(&told) {
                self.pane = Some((Box::new(told), self.part_pick));
            }
        }
    }

    /// Design `d` as SELECTED ITEM INFORMATION tells of it (`0x500b80`): an
    /// armour class or thickness it lacks is named after the one last put in
    /// a design, though it counts for nothing in the figures.
    fn told(&mut self, d: moo3_data::ShipDesign) -> moo3_data::ShipDesign {
        for last in &mut self.last_armour {
            if let Some(own) = d.frame.iter().find(|c| c.class == last.class) {
                *last = own.clone();
            }
        }
        self.named(d)
    }

    /// Design `d` with the armour class or thickness it lacks named after the
    /// one last put in a design. The parts' first line reads so too: the
    /// original leaves the name out of a new design's memory (`0x49e830`), so
    /// that shows what lay there, mostly the design's before
    /// (`original-bugs.md`, 213).
    fn named(&self, mut d: moo3_data::ShipDesign) -> moo3_data::ShipDesign {
        if !self.edition.is_original() {
            return d;
        }
        for last in &self.last_armour {
            if !d.frame.iter().any(|c| c.class == last.class) {
                d.frame.push(last.clone());
            }
        }
        d
    }

    /// The design shown whole again (`0x516b40`): the parts, the details
    /// lines and the Stealth box, with CONFIRM DESIGN lit; on CURRENT
    /// DESIGNS only if parts were changed, and with CLEAR QUEUED.
    pub fn show_whole(&mut self) {
        self.light();
        self.stealth_box = self.stealth;
        self.stale = None;
        self.confirm_stuck = self.current && !self.changed;
        self.clear_hidden = false;
    }

    /// Changes the parts of the design by hand, where `act` tells whether it
    /// did anything. In 1.3 only a design that came out different counts as
    /// changed, and what the empire has not researched goes from it then.
    pub fn change(
        &mut self,
        catalog: &moo3_sim::designer::Catalog,
        act: impl FnOnce(&mut moo3_sim::designer::Draft) -> bool,
    ) {
        let Some(d) = self.draft.as_mut() else { return };
        if self.edition.is_original() {
            act(d);
            self.changed = true;
            return;
        }
        let mut next = d.clone();
        if self.current {
            next = moo3_sim::designer::Draft::of_known(catalog, &d.design);
        }
        if act(&mut next) && next.design != d.design {
            *d = next;
            self.changed = true;
        }
    }
}

/// The NAME box of the design panel (`tSRTextEditField`), and whether it
/// takes the keys.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NameBox {
    pub field: crate::setup::TextField,
    pub typing: bool,
}

/// The most characters the NAME box holds (its `SRTXTEDT`).
pub const DESIGN_NAME_MAX: usize = 20;

impl NameBox {
    /// The box showing `words`, without the keys.
    pub fn of(words: &str) -> NameBox {
        NameBox {
            field: crate::setup::TextField {
                text: words.to_owned(),
                cursor: words.chars().count(),
                max: DESIGN_NAME_MAX,
                ..Default::default()
            },
            typing: false,
        }
    }

    /// The words as drawn.
    pub fn shown(&self) -> String {
        self.field.shown(self.typing)
    }

    /// A key while it has them. Enter and Tab do nothing: it keeps them.
    pub fn key(&mut self, key: &crate::setup::Key) {
        self.field.key(key);
    }
}

/// A box over the design panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignAsk {
    /// THIS DESIGN IS INVALID (`SDSTXT21`), with OK.
    Invalid,
    /// DISCARD CHANGES? (`SDSTXT20`), before what the player asked for.
    Discard(DesignLeave),
}

/// What DISCARD CHANGES? is asked before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignLeave {
    /// The two tabs. For the one that is open YES only forgets that there
    /// were changes: the design stays (`original-bugs.md`). In 1.3 it goes
    /// back to what the tab opened on, or to the design picked.
    NewTab,
    CurrentTab,
    AutoBuild,
    Close,
    /// Only 1.3 asks before the rest: FLEETS,
    Fleets,
    /// a department's button or key, by its place in [`SCREENS`],
    Department(usize),
    SitRep,
    Encyclopedia,
    /// the `g` key,
    Map,
    EndTurn,
    /// and on CURRENT DESIGNS a line of the list, a line of a filter's box,
    /// Hide Obsolete and MARK OBSOLETE, with Shift or without.
    Design(usize),
    Filter(usize, usize),
    HideObsolete,
    MarkObsolete(bool),
}

/// The parts box's quantity buttons and REMOVE ITEM, by their places.
pub const PART_MORE: &str = "EUINRect@186,206";
pub const PART_FEWER: &str = "EUINRect@214,206";
pub const REMOVE_ITEM: &str = "REMOVE ITEM";

/// What a click in the shipyards' parts box does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartClick {
    /// A line of the box: pick the design's part.
    Line(usize),
    More,
    Fewer,
    Remove,
}

/// Makes sure there is a design to work on: a box or an item panel starts
/// one from the empire's last design when the one before was confirmed
/// (`0x517320`), or an empty one when it has none.
pub fn start_design(state: &GameState, player: Option<EmpireId>, nd: &mut NewDesign) {
    // CURRENT DESIGNS has only what is picked there.
    if nd.started && (nd.draft.is_some() || nd.current) {
        return;
    }
    let ticked = nd.stealth_box;
    let moved = nd.moved;
    seed_new_design(state, player, nd);
    // Still the size AUTO-BUILD went to: that of the design just confirmed.
    nd.moved = moved.filter(|&(_, to)| to == nd.hull);
    // The box is not drawn again (`0x517320`), though its setting goes.
    nd.stealth_box = ticked;
    if nd.draft.is_some() {
        return;
    }
    let Some(e) = shown_empire(state, player).and_then(|id| state.empire(id)) else {
        return;
    };
    let Some((catalog, _)) = design_catalog(state, e) else {
        return;
    };
    let owner = u8::try_from(e.id.0).unwrap_or(u8::MAX);
    let n = moo3_sim::designer::design_count(e.designs.iter().map(|d| d.name.as_str()));
    let mut d = moo3_sim::designer::Draft::new(&catalog, owner, n);
    d.set_mission(nd.mission);
    if d.set_style(&catalog, nd.style) && d.set_hull(&catalog, nd.hull) {
        d.name(n);
        nd.name = NameBox::of(&d.design.name);
        nd.draft = Some(d);
        nd.light();
    }
}

/// The Stealth box clicked (`0x517890`): there is a design to work on from
/// then on, and AUTO-BUILD hides what it makes, or no longer does. The
/// design itself stays as it is.
pub fn press_stealth(state: &GameState, player: Option<EmpireId>, nd: &mut NewDesign) {
    let on = !nd.stealth_box;
    start_design(state, player, nd);
    nd.stealth = on;
    nd.stealth_box = on;
}

/// Line `line` of one of the NEW DESIGN tab's boxes picked (`target` is its
/// index in [`DESIGN_BOXES`]): the design changes in place and keeps its
/// parts, whose shares follow the new hull (`0x5177e0`, `0x517820`,
/// `0x517860`). The details lines keep the old words until the design is
/// next shown whole.
pub fn set_design_box(
    target: usize,
    line: usize,
    state: &GameState,
    player: Option<EmpireId>,
    nd: &mut NewDesign,
) {
    let Some(e) = shown_empire(state, player).and_then(|id| state.empire(id)) else {
        return;
    };
    let Some((catalog, missions)) = design_catalog(state, e) else {
        return;
    };
    start_design(state, player, nd);
    let Some(d) = nd.draft.as_mut() else { return };
    let before = d.design.clone();
    let done = match target {
        0 if d.set_hull(&catalog, line) => {
            nd.hull = line;
            nd.moved = None;
            true
        }
        1 if d.set_style(&catalog, line) => {
            nd.style = line;
            true
        }
        2 if line < missions.len() => {
            nd.mission = line as u32;
            d.set_mission(nd.mission);
            true
        }
        _ => false,
    };
    match (done, nd.edition) {
        (false, _) => {}
        (true, moo3_sim::Edition::Original) => {
            nd.stale.get_or_insert_with(|| Box::new(before));
        }
        // Everything about the design is written again at once.
        (true, moo3_sim::Edition::V1_3) => nd.show_whole(),
    }
}

/// A click in the parts box of either tab: a line picks its part,
/// and the quantity buttons and REMOVE ITEM change the picked part.
pub fn new_design_parts(
    click: PartClick,
    state: &GameState,
    player: Option<EmpireId>,
    nd: &mut NewDesign,
) {
    use moo3_sim::designer;
    let Some(e) = shown_empire(state, player).and_then(|id| state.empire(id)) else {
        return;
    };
    let Some((catalog, _)) = design_catalog(state, e) else {
        return;
    };
    if !nd.started {
        seed_new_design(state, player, nd);
    }
    let Some(d) = nd.draft.as_mut() else { return };
    // The parts box's line r shows item r; line 0 is the armour.
    let item = Some(nd.part_pick).filter(|r| *r > 0 && *r < d.design.items.len());
    match click {
        PartClick::Line(r) => {
            nd.part_pick = r;
            nd.light();
        }
        PartClick::More | PartClick::Fewer => {
            if let Some(at) = item {
                let now = d.design.items.get(at).map_or(0, designer::count_of);
                let next = if click == PartClick::More {
                    now + 1
                } else {
                    now.saturating_sub(1).max(1)
                };
                let counts = (1..=999).contains(&next) && next != now;
                nd.change(&catalog, |d| d.set_count(at, next) && counts);
                nd.show_whole();
            }
        }
        PartClick::Remove => {
            if let Some(at) = item {
                let (parts, was) = (d.design.items.len(), nd.changed);
                nd.change(&catalog, |d| designer::remove_by_hand(d, &catalog, at));
                let left = nd.draft.as_ref().map_or(0, |d| d.design.items.len());
                if left == parts {
                    nd.changed = was;
                } else {
                    // The next part has its line now; the last one's goes
                    // to the part above (`0x518960`).
                    if nd.part_pick >= left.clamp(1, BUCKET_LINES) {
                        nd.part_pick -= 1;
                    }
                    nd.show_whole();
                }
            }
        }
    }
}

/// The tab's drop-down boxes ([`design_box_list`]), its AUTO-BUILD
/// button, and the label of its CONFIRM DESIGN button.
pub const DESIGN_BOXES: [&str; 3] = ["_ddtop", "_ddmid", "_ddbot"];
pub const AUTO_BUILD: &str = "_cbauto";
/// The rect the turning ship is drawn in.
pub const DESIGN_MODEL: &str = "_voxel";
pub const CONFIRM_DESIGN: &str = "CONFIRM DESIGN";
pub const SHIPYARDS: &str = "ShipDesignScreen";
/// The bottom bar's frame that holds [`SHIPYARDS`].
pub const SHIPYARDS_FRAME: &str = "MainUI_ShipDesignPanel_Frame";

/// The shipyards' FLEETS tab (`ShipDesign_Forces`), which its tab swaps
/// in for the design panel (`shipDesi`) at `shde_dst`; its lists, its
/// Show boxes, the task force buttons' panel and where that goes.
pub const FLEETS_TAB: &str = "ShipDesign_Forces";
pub const FLEETS_TAB_AT: &str = "shde_dst";
pub const DESIGN_TAB_PANEL: &str = "shipDesi";
pub const FLEET_LIST: &str = "sdfFLDSR";
pub const FLEET_SHIPS: &str = "sdfSLDRc";
pub const FLEET_BUTTONS: &str = "FleetList_ButtonsTF";
pub const FLEET_SHIP_BUTTONS: &str = "FleetList_ButtonsShips";
pub const FLEET_BUTTONS_AT: &str = "sdfShBuR";
/// The task force buttons' own words (`SDSRDSTF`, `SDSRSCTF`) and what
/// they say once their order is given (`SDSRUDTF`, `SDSRUSTF`), with the
/// keys of their texts in `FleetList_ButtonsTF`.
pub const DISBAND_TASK_FORCE: &str = "Disband Task Force";
pub const SCRAP_TASK_FORCE: &str = "Scrap Task Force";
pub const FLEET_BUTTON_WORDS: [[(&str, &str); 2]; 2] = [
    [
        ("SDSRDSTF", DISBAND_TASK_FORCE),
        ("SDSRUDTF", "Cancel Disband Order"),
    ],
    [
        ("SDSRSCTF", SCRAP_TASK_FORCE),
        ("SDSRUSTF", "Cancel Scrap Order"),
    ],
];
pub const FLEET_BUTTON_KEYS: [&str; 2] = ["EUINRect@67,4/@21,4", "EUINRect@67,30/@21,4"];
/// The Show boxes, by their words: the reserve (Reserves and Delay Box),
/// the active task forces, and the systems' own ships (`sdfCBRes`,
/// `sdfCBTaF` and `sdfCBSys` in the original, `0x515dc0`).
pub const FLEET_SHOW: [&str; 3] = ["Reserves", "Active Task Forces", "System"];
pub const FLEET_SHOW_KEYS: [&str; 3] = [
    "sdfRChBo@141,3/EUINRect@276,4",
    "sdfRChBo@141,3/EUINRect@366,4",
    "sdfRChBo@141,3/EUINRect@502,4",
];
/// The Sort By drop-down over the task force list (`sdfDDFle`, string
/// list `FLESO`) and the one over the ship list (`sdfDDShi`, `SHISO`).
/// Both are drop-down menus of 132 by 17.
pub const FLEET_SORT_BOX: &str = "sdfRChBo@141,3/EUINRect@73,4";
pub const SHIP_SORT_BOX: &str = "_dropdwn";
pub const SORT_BOX_SIZE: [f32; 2] = [132.0, 17.0];
pub const FLEET_SORTS: [&str; 6] = [
    "Name",
    "Size",
    "Mission",
    "Location",
    "Number of Ships",
    "Maintenance Cost",
];
pub const SHIP_SORTS: [&str; 5] = [
    "Name",
    "Size",
    "Mission",
    "Number of Ships",
    "Maintenance Cost",
];

/// The FLEETS tab's drop-downs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FleetMenu {
    Forces,
    Ships,
}

/// What the FLEETS tab has picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FleetPicks {
    /// Show boxes ticked, a bit each ([`FLEET_SHOW`]).
    pub show: u8,
    /// The picked line.
    pub line: Option<FleetLine>,
    /// The task force list's sort ([`FLEET_SORTS`]) and the ship list's
    /// ([`SHIP_SORTS`]).
    pub sort: u8,
    pub ship_sort: u8,
    /// The picked row of the ship list (`FleetList_ShipHL`), the first
    /// as a line is picked (`0x514770`).
    pub ship: usize,
    /// The first row shown of the task force list and of the ship list.
    pub first: [usize; 2],
    /// Where the task force list's sort had its counter when it put the
    /// list in order, and where it left it ([`sort_fleets`]).
    pub counter: [isize; 2],
}

impl Default for FleetPicks {
    /// Every Show box ticked, both lists by name.
    fn default() -> Self {
        Self {
            show: 0b111,
            line: None,
            sort: 0,
            ship_sort: 0,
            ship: 0,
            first: [0, 0],
            counter: [FLEET_COUNTER; 2],
        }
    }
}

/// Where the task force list's sort starts its counter with the program
/// (`0x958ed4`). No other list moves it.
const FLEET_COUNTER: isize = -4;

/// A line of the FLEETS tab's task force list (`0x513f70`): the reserve
/// ships ready to join a task force, those still waiting (the Delay Box),
/// a system's own ships (system ships; orbital ships are their planets' and
/// have no line, `0x512e80`), or a task force.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FleetLine {
    Reserves,
    DelayBox,
    System(moo3_core::StarId),
    TaskForce(moo3_core::TaskForceId),
}

impl FleetLine {
    /// The original's kind: 0 reserves, 1 delay box, 2 task force, 3
    /// system.
    pub fn kind(self) -> u8 {
        match self {
            FleetLine::Reserves => 0,
            FleetLine::DelayBox => 1,
            FleetLine::TaskForce(_) => 2,
            FleetLine::System(_) => 3,
        }
    }

    /// The Show box that lists it.
    fn show_bit(self) -> u8 {
        match self {
            FleetLine::Reserves | FleetLine::DelayBox => 0b001,
            FleetLine::TaskForce(_) => 0b010,
            FleetLine::System(_) => 0b100,
        }
    }
}

fn fleet_star(state: &GameState, star: moo3_core::StarId) -> String {
    state
        .galaxy
        .names
        .get(star.0 as usize)
        .cloned()
        .unwrap_or_else(|| format!("Star {}", star.0))
}

/// Whether a task force is marked to be disbanded and to be scrapped, as
/// its flags stand with this turn's `queued` orders given.
pub fn fleet_marks(
    state: &GameState,
    task_force: moo3_core::TaskForceId,
    queued: &[Command],
) -> (bool, bool) {
    let tf = state.fleets.task_forces.get(task_force.0 as usize);
    let mut marks = tf.map_or((false, false), |t| (t.disbanding, t.scrapping));
    for c in queued {
        match *c {
            Command::DisbandTaskForce { task_force: t } if t == task_force => marks.0 = true,
            Command::KeepTaskForce { task_force: t } if t == task_force => marks.0 = false,
            Command::ScrapTaskForce { task_force: t, on } if t == task_force => {
                marks.1 = on;
                if on {
                    marks.0 = false;
                }
            }
            _ => {}
        }
    }
    marks
}

/// The orders a press on a task force button gives (`0x513390`,
/// `0x5133b0`, `0x513650`): `button` 0 is DISBAND TASK FORCE, 1 SCRAP
/// TASK FORCE. Each takes its own mark off when it is on, or puts it on
/// and the other's off.
pub fn fleet_button_order(
    state: &GameState,
    task_force: moo3_core::TaskForceId,
    button: usize,
    queued: &[Command],
) -> Command {
    let (disband, scrap) = fleet_marks(state, task_force, queued);
    match (button, disband, scrap) {
        (0, true, _) => Command::KeepTaskForce { task_force },
        (0, false, _) => Command::DisbandTaskForce { task_force },
        (_, _, true) if !disband => Command::ScrapTaskForce {
            task_force,
            on: false,
        },
        _ => Command::ScrapTaskForce {
            task_force,
            on: true,
        },
    }
}

/// `picks` with its line as the list shows it picked (`0x515440`): the
/// picked line while it is listed, else the first line, so a line is
/// always picked while there is one.
pub fn with_line(
    state: &GameState,
    me: EmpireId,
    mut picks: FleetPicks,
    names: &Names,
) -> FleetPicks {
    let lines = fleet_lines(state, me, picks, names);
    if !picks.line.is_some_and(|l| lines.contains(&l)) {
        picks.line = lines.first().copied();
        picks.ship = 0;
        picks.first = [0, 0];
    }
    // The lists may have grown shorter with the turn.
    let ships = fleet_ship_rows(state, Some(me), picks, names, &[]).len();
    picks.ship = picks.ship.min(ships.saturating_sub(1));
    for (first, n, shown) in [
        (0, lines.len(), FLEET_LIST_SHOWN),
        (1, ships, SHIP_LIST_SHOWN),
    ] {
        picks.first[first] = picks.first[first].min(n.saturating_sub(shown));
    }
    picks
}

/// How many whole rows the task force list and the ship list show.
pub const FLEET_LIST_SHOWN: usize = 10;
pub const SHIP_LIST_SHOWN: usize = 13;
/// Their scroll bars' thumbs.
pub const FLEET_THUMBS: [&str; 2] = ["sdfFLDSH", "sdfSLHok"];
/// Their scroll bars: how far right of and above each list's corner, and
/// how tall.
pub const FLEET_BARS: [[f32; 3]; 2] = [[432.0, 2.0, 384.0], [246.0, 1.0, 220.0]];
/// Where the ship list's side of the tab starts.
pub const FLEET_SHIPS_SIDE: f32 = 489.0;

/// The row of a list at `y` from its top, with `first` its first row shown
/// and `shown` the whole rows it has room for: none below those or past
/// its `total`.
pub fn list_row(y: f32, step: f32, first: usize, shown: usize, total: usize) -> Option<usize> {
    let row = (y / step).floor();
    if row < 0.0 || row as usize >= shown {
        return None;
    }
    Some(first + row as usize).filter(|r| *r < total)
}

/// The entry `i` of one of the FLEETS tab's lists of short names (`list`),
/// else `or`: `SHMVS` ship missions, `SHIVS` ship sizes, `TFMVS` task force
/// missions, `FLSVS` task force sizes. Some entries start with a space.
fn short_name(names: &Names, list: &str, i: usize, or: &str) -> String {
    names
        .strings
        .list(list)
        .and_then(|l| l.get(i))
        .map_or(or, String::as_str)
        .trim()
        .to_owned()
}

/// The ships of a line.
fn line_ships(state: &GameState, me: EmpireId, line: FleetLine) -> Vec<&moo3_sim::fleet::Ship> {
    let designs = state
        .empire(me)
        .map(|e| e.designs.as_slice())
        .unwrap_or(&[]);
    use moo3_sim::fleet::HullKind;
    let kind = |s: &moo3_sim::fleet::Ship| {
        let d = designs.get(usize::from(s.design));
        d.map_or(HullKind::Star, |d| d.kind)
    };
    let star_ship = |s: &moo3_sim::fleet::Ship| kind(s) == HullKind::Star;
    state
        .fleets
        .ships
        .iter()
        .filter(|s| s.owner == me && !s.gone)
        .filter(|s| match line {
            FleetLine::TaskForce(id) => s.task_force == Some(id),
            FleetLine::Reserves => s.task_force.is_none() && star_ship(s) && s.regroup == 0,
            FleetLine::DelayBox => s.task_force.is_none() && star_ship(s) && s.regroup > 0,
            FleetLine::System(star) => {
                s.task_force.is_none() && kind(s) == HullKind::System && s.star == star
            }
        })
        .collect()
}

/// What a ship costs a turn (`0x4626b0`): its price times the rate for
/// ships in reserve or in service, halved for system ships and orbitals.
fn ship_upkeep(state: &GameState, me: EmpireId, design: u16, reserve: bool) -> moo3_core::Fixed {
    use moo3_data::rules::fleet::upkeep;
    let Some(d) = state
        .empire(me)
        .and_then(|e| e.designs.get(usize::from(design)))
    else {
        return moo3_core::Fixed::ZERO;
    };
    let row = if reserve {
        upkeep::SHIPS_IN_RESERVE
    } else {
        upkeep::SHIPS_IN_SERVICE
    };
    let rate = state
        .fleet_rules
        .as_ref()
        .map_or(moo3_core::Fixed::ZERO, |f| f.maintenance[row]);
    let c = d.cost * rate;
    if d.kind == moo3_sim::fleet::HullKind::Star {
        c
    } else {
        c.div_int(2)
    }
}

/// A cost as the lists show it: a whole number, cut down (`fx_to_int`
/// in `0x514d50` and `0x514310`), so 11.6 shows 11.
fn shown_cost(c: moo3_core::Fixed) -> String {
    c.trunc().to_string()
}

/// What the list sorts a line by (`0x513a10`) and shows of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineFacts {
    pub kind: u8,
    /// Its name (`0x512f20`): a task force's, a system's star, or the
    /// reserve's words (`SDSRFRES`, `SDSRFDBO`).
    pub name: String,
    /// A task force's size row (`ShipNumbers`, `0x513610`), or a system's
    /// ships less 100,000,000; 0 for the reserve.
    pub size: i64,
    /// A task force's mission name (`0x513210`); the other kinds sort by
    /// the original's own keys ("00: Reserves", "01: Delay Box", "1:
    /// System").
    pub mission: String,
    /// A task force's star, or where it is heading; a system's star; none
    /// for the reserve (`0x513560`).
    pub location: String,
    pub ships: usize,
    /// What its ships cost a turn (`0x5132f0`).
    pub cost: moo3_core::Fixed,
}

pub fn line_facts(state: &GameState, me: EmpireId, line: FleetLine, names: &Names) -> LineFacts {
    let word = |k: &str, or: &str| names.strings.get(k).unwrap_or(or).to_owned();
    let ships = line_ships(state, me, line);
    let reserve = matches!(line, FleetLine::Reserves | FleetLine::DelayBox);
    let cost = ships
        .iter()
        .map(|s| ship_upkeep(state, me, s.design, reserve))
        .fold(moo3_core::Fixed::ZERO, |a, b| a + b);
    let rules = state.fleet_rules.as_ref().map(|f| &f.task_forces);
    let (name, size, mission, location) = match line {
        FleetLine::Reserves => (
            word("SDSRFRES", "Reserves"),
            0,
            "00: Reserves".to_owned(),
            String::new(),
        ),
        FleetLine::DelayBox => (
            word("SDSRFDBO", "Delay Box"),
            0,
            "01: Delay Box".to_owned(),
            String::new(),
        ),
        FleetLine::System(star) => {
            let at = fleet_star(state, star);
            // By size it goes before every task force.
            let size = ships.len() as i64 - 100_000_000;
            (at.clone(), size, "1: System".to_owned(), at)
        }
        FleetLine::TaskForce(id) => {
            let t = state.fleets.task_forces.get(id.0 as usize);
            let mission = t
                .and_then(|t| rules.and_then(|r| r.missions.get(usize::from(t.mission))))
                .map(|m| m.name.as_str())
                .unwrap_or_default();
            let which = t.map_or(usize::MAX, |t| usize::from(t.mission));
            let mission = short_name(names, "TFMVS", which, mission);
            let at = t.map(|t| t.travel.as_ref().map_or(t.star, |l| l.to));
            (
                t.map(|t| t.name.clone()).unwrap_or_default(),
                t.map_or(0, |t| i64::from(t.size)),
                mission,
                at.map(|s| fleet_star(state, s)).unwrap_or_default(),
            )
        }
    };
    LineFacts {
        kind: line.kind(),
        name,
        size,
        mission,
        location,
        ships: ships.len(),
        cost,
    }
}

/// Whether `a` goes before `b` in the task force list sorted by `sort`
/// (`0x513a10`): the reserve and the delay box first, in that order, then
/// the rest by name, mission or location (A first), by size (smallest
/// first, so the systems before every task force), or by ships or cost
/// (largest first).
pub fn fleet_order(a: &LineFacts, b: &LineFacts, sort: u8) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a.kind < 2, b.kind < 2) {
        (true, true) => return a.kind.cmp(&b.kind),
        (true, false) => return Ordering::Less,
        (false, true) => return Ordering::Greater,
        (false, false) => {}
    }
    match sort {
        0 => a.name.cmp(&b.name),
        1 => a.size.cmp(&b.size),
        2 => a.mission.cmp(&b.mission),
        3 => a.location.cmp(&b.location),
        4 => b.ships.cmp(&a.ships),
        5 => b.cost.cmp(&a.cost),
        _ => Ordering::Equal,
    }
}

/// The FLEETS tab's task force list (`0x513f70`, `0x513a10`): the
/// reserve, the delay box, each system with ships of its own, then the
/// empire's active task forces, each only with ships (a task force
/// always), as the Show boxes allow, sorted by the Sort By drop-down.
/// Lines that sort alike come out in an order of the sort's own
/// (`0x51d390`), which goes by its counter.
pub fn fleet_lines(
    state: &GameState,
    me: EmpireId,
    picks: FleetPicks,
    names: &Names,
) -> Vec<FleetLine> {
    sorted_fleets(state, me, picks, names, &mut picks.counter[0].clone())
}

/// Sorts the task force list again, as the original does when the tab opens
/// and when a Show box or its Sort By changes (`0x515440`): the counter goes
/// on from where the last sort left it.
pub fn sort_fleets(
    state: &GameState,
    me: EmpireId,
    mut picks: FleetPicks,
    names: &Names,
) -> FleetPicks {
    picks.counter[0] = picks.counter[1];
    sorted_fleets(state, me, picks, names, &mut picks.counter[1]);
    picks
}

fn sorted_fleets(
    state: &GameState,
    me: EmpireId,
    picks: FleetPicks,
    names: &Names,
    counter: &mut isize,
) -> Vec<FleetLine> {
    let mut out = vec![FleetLine::Reserves, FleetLine::DelayBox];
    let mut stars: Vec<_> = state
        .fleets
        .ships
        .iter()
        .filter(|s| s.owner == me && !s.gone && s.task_force.is_none())
        .map(|s| s.star)
        .collect();
    // As the empire came to have them.
    let order = state.system_order(me);
    let place = |star: &moo3_core::StarId| order.iter().position(|s| s == star);
    stars.sort_by_key(|s| (place(s).unwrap_or(usize::MAX), *s));
    stars.dedup();
    out.extend(stars.into_iter().map(FleetLine::System));
    out.retain(|l| !line_ships(state, me, *l).is_empty());
    out.extend(
        state
            .fleets
            .task_forces
            .iter()
            .filter(|t| t.owner == me && t.active())
            .map(|t| FleetLine::TaskForce(t.id)),
    );
    out.retain(|l| picks.show & l.show_bit() != 0);
    let mut facts: Vec<_> = out
        .into_iter()
        .map(|l| (line_facts(state, me, l, names), l))
        .collect();
    type Line = (LineFacts, FleetLine);
    let less = |a: &Line, b: &Line| fleet_order(&a.0, &b.0, picks.sort).is_lt();
    crate::task_force_window::quick_sort(&mut facts, &less, counter);
    facts.into_iter().map(|(_, l)| l).collect()
}

/// The FLEETS list's rows (`FleetList_ForceItem`, 34 high and 3 apart,
/// `0x514d50`, `0x704c10`):
/// an icon by kind (`Fleets_Starships` for a task force,
/// `Fleets_reserves` for the reserve and delay box, `Fleets_systemships`
/// for a system), the name, ships and upkeep cost, and in the `_vari`
/// slot `FleetList_VarTF` (size, mission, location), `FleetList_VarRes`
/// or `FleetList_VarSys`. Each column carries its own heading.
pub const FLEET_ITEM: &str = "FleetList_ForceItem";
pub const FLEET_ITEM_STEP: f32 = 37.0;
pub const FLEET_VAR_TF: &str = "FleetList_VarTF";
pub const FLEET_VAR_RESERVE: &str = "FleetList_VarRes";
pub const FLEET_VAR_SYSTEM: &str = "FleetList_VarSys";

/// Where a task force is and is going, as its row says it (`0x512fe0`):
/// the star it is at, or `-> ` and the star its lane leads to; then
/// ` -> ` and the last star of its route, if that is another; then the
/// turns the way takes, in brackets (`0x49cda0`). The stars between are
/// left out. A star ahead the empire has not explored is `Unexp.`
/// (`SDSCDEUX`). The route is the one it will have with this turn's
/// `queued` orders in.
pub fn whereabouts(
    state: &GameState,
    me: EmpireId,
    task_force: moo3_core::TaskForceId,
    names: &Names,
    queued: &[Command],
) -> String {
    let Some(t) = state.fleets.task_forces.get(task_force.0 as usize) else {
        return String::new();
    };
    let ahead = |star| {
        if state.fog.is_explored(me, star) {
            fleet_star(state, star)
        } else {
            worded(names, "SDSCDEUX", "Unexp.")
        }
    };
    let (next, mut out) = match &t.travel {
        Some(leg) => (leg.to, format!("-> {}", ahead(leg.to))),
        None => (t.star, fleet_star(state, t.star)),
    };
    let routes = crate::orders::planned_routes(state, queued);
    let route = routes.into_iter().find(|(id, _)| *id == task_force);
    let route = route.map(|(_, r)| r).unwrap_or_default();
    if let Some(&last) = route.last().filter(|&&s| s != next) {
        out.push_str(&format!(" -> {}", ahead(last)));
    }
    if let Some(n) = moo3_sim::travel::eta(state, task_force, &route).filter(|&n| n > 0) {
        out.push_str(&format!(" ({n})"));
    }
    out
}

/// A line's row: what its item and its middle part show, and which
/// layout that middle part is. A task force marked to be scrapped or
/// disbanded says so over its location (`SDSRTFOS`, `SDSRTFOD`).
pub fn fleet_item(
    state: &GameState,
    me: EmpireId,
    line: FleetLine,
    names: &Names,
    queued: &[Command],
) -> Option<(View, &'static str, View)> {
    state.empire(me)?;
    let facts = line_facts(state, me, line, names);
    let mut item = View::default();
    // The row's own ground is drawn under it ([`fleet_ground`]), not the
    // template's grey backing.
    item.unlit.push("EUINRect@75,109".into());
    // Each cell's words may fill its column.
    let cells = [
        "sdfFINam", "sdfFISiz", "sdfFIMis", "sdfFILoc", "sdfFINum", "sdfFIMaC",
    ];
    item.column = cells.map(String::from).to_vec();
    let mut var = View {
        column: item.column.clone(),
        ..View::default()
    };
    let (icon, layout) = match line {
        FleetLine::TaskForce(id) => {
            let t = state.fleets.task_forces.get(id.0 as usize)?;
            let size = state
                .fleet_rules
                .as_ref()
                .and_then(|r| r.task_forces.sizes.get(usize::from(t.size)))
                .map(|s| s.name.as_str())
                .unwrap_or_default();
            let size = short_name(names, "FLSVS", usize::from(t.size), size);
            let at = whereabouts(state, me, id, names, queued);
            let (disband, scrap) = fleet_marks(state, id, queued);
            let word = |k: &str, or: &str| names.strings.get(k).unwrap_or(or).to_owned();
            let status = if disband {
                word("SDSRTFOD", "DISBAND")
            } else if scrap {
                word("SDSRTFOS", "SCRAP")
            } else {
                String::new()
            };
            var.texts.insert("sdfFISiz".into(), size);
            var.texts.insert("sdfFIMis".into(), facts.mission.clone());
            var.texts.insert("sdfFILoc".into(), at);
            var.texts.insert("sdfFISta".into(), status);
            ("Fleets_Starships", FLEET_VAR_TF)
        }
        FleetLine::Reserves | FleetLine::DelayBox => ("Fleets_reserves", FLEET_VAR_RESERVE),
        FleetLine::System(_) => ("Fleets_systemships", FLEET_VAR_SYSTEM),
    };
    item.texts.insert("sdfFINam".into(), facts.name.clone());
    item.texts
        .insert("sdfFINum".into(), facts.ships.to_string());
    item.texts.insert("sdfFIMaC".into(), shown_cost(facts.cost));
    item.pictures.insert("EUINRect".into(), icon.into());
    Some((item, layout, var))
}

/// The tile under a task force list row (`0x514d50` puts it in the row's
/// backing): blue, or another once the task force is to be scrapped or
/// disbanded. The picked row's `FleetList_FleetHL` pales it, under the
/// row's words.
pub fn fleet_ground(state: &GameState, line: FleetLine, queued: &[Command]) -> &'static str {
    match line {
        FleetLine::TaskForce(id) if fleet_marks(state, id, queued) != (false, false) => "c4x_1pb",
        _ => "c4vi_bb_1pb",
    }
}

/// A row of the ship list: a design of the picked line's ships.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShipRow {
    pub name: String,
    pub size: i64,
    pub mission: String,
    pub cost: moo3_core::Fixed,
    pub obsolete: bool,
    /// The ships, in the list's order, and those marked to be scrapped.
    pub ships: Vec<moo3_core::ShipId>,
    pub marked: Vec<moo3_core::ShipId>,
}

/// A row of the ship list (`0x514310`) and how far apart the rows are.
pub const SHIP_ITEM: &str = "FleetList_ShipItem";
pub const SHIP_ITEM_LIT: &str = "FleetList_ShipHL";
pub const SHIP_ITEM_STEP: f32 = 16.0;
/// The six buttons under the reserve's and a system's ships.
pub const SHIP_BUTTONS: [&str; 6] = [
    "Scrap Ship",
    "Scrap Design",
    "Scrap Obsolete",
    "Cancel One",
    "Cancel Design",
    "Cancel All",
];

/// What a ship row's template shows (`0x514310`): OBSOLETE over an
/// obsolete design's (`SDSRPLIO`), and "SCRAP: n" with ships marked
/// (`SDSRSICR`).
pub fn ship_row_view(row: &ShipRow, names: &Names) -> View {
    let word = |k: &str, or: &str| names.strings.get(k).unwrap_or(or).to_owned();
    let mut v = View::default();
    let hull = usize::try_from(row.size - 1).unwrap_or(usize::MAX);
    let cells = [
        ("sdfSINam", row.name.clone()),
        (
            "sdfSISiz",
            short_name(names, "SHIVS", hull, &row.size.to_string()),
        ),
        ("sdfSIMis", row.mission.clone()),
        ("sdfSINum", row.ships.len().to_string()),
        ("sdfSIMaC", shown_cost(row.cost)),
    ];
    for (key, words) in cells {
        v.texts.insert(key.into(), words);
        v.clip.push(key.into());
    }
    // The design's name in full, over the name alone.
    v.help_words.insert("sdfSINam".into(), row.name.clone());
    let obsolete = if row.obsolete {
        word("SDSRPLIO", "OBSOLETE")
    } else {
        String::new()
    };
    v.texts.insert("EUINRect@-38,-2".into(), obsolete);
    let scrap = if row.marked.is_empty() {
        String::new()
    } else {
        word("SDSRSICR", "SCRAP: %value%").replace("%value%", &row.marked.len().to_string())
    };
    v.texts.insert("EUINRect@53,-2".into(), scrap);
    v
}

/// The order a press on one of [`SHIP_BUTTONS`] gives with row `pick` of
/// `rows` picked, if it changes any mark (`0x5151d0` to `0x515320`). One
/// more ship is marked from the row's first unmarked ship, one taken off
/// from its first marked one (`0x512aa0`).
pub fn ship_button_order(rows: &[ShipRow], pick: usize, button: usize) -> Option<Command> {
    let left = |r: &ShipRow| -> Vec<moo3_core::ShipId> {
        let free = r.ships.iter().filter(|s| !r.marked.contains(s));
        free.copied().collect()
    };
    let row = rows.get(pick);
    let ships = match button {
        0 => row.map(left)?.into_iter().take(1).collect(),
        1 => row.map(left)?,
        2 => rows.iter().filter(|r| r.obsolete).flat_map(left).collect(),
        3 => row?.marked.iter().copied().take(1).collect(),
        4 => row?.marked.clone(),
        5 => rows.iter().flat_map(|r| r.marked.clone()).collect(),
        _ => Vec::new(),
    };
    (!ships.is_empty()).then_some(Command::ScrapShips {
        ships,
        on: button < 3,
    })
}

/// The ships this turn's `queued` orders mark to be scrapped.
pub(crate) fn scrap_marks(queued: &[Command]) -> std::collections::BTreeSet<moo3_core::ShipId> {
    let mut out = std::collections::BTreeSet::new();
    for c in queued {
        match c {
            Command::ScrapShips { ships, on: true } => out.extend(ships),
            Command::ScrapShips { ships, on: false } => out.retain(|s| !ships.contains(s)),
            _ => {}
        }
    }
    out
}

/// The ship list's order by `sort` (`0x513790`): name and mission A
/// first, size smallest first, number of ships and cost largest first.
fn ship_order(a: &ShipRow, b: &ShipRow, sort: u8) -> std::cmp::Ordering {
    match sort {
        0 => a.name.cmp(&b.name),
        1 => a.size.cmp(&b.size),
        2 => a.mission.cmp(&b.mission),
        3 => b.ships.len().cmp(&a.ships.len()),
        4 => b.cost.cmp(&a.cost),
        _ => std::cmp::Ordering::Equal,
    }
}

/// The words of the drop-down `menu`, from the game's strings.
pub fn fleet_menu_words(names: &Names, menu: FleetMenu) -> Vec<String> {
    let (list, english): (&str, &[&str]) = match menu {
        FleetMenu::Forces => ("FLESO", &FLEET_SORTS),
        FleetMenu::Ships => ("SHISO", &SHIP_SORTS),
    };
    names
        .strings
        .list(list)
        .filter(|l| l.len() == english.len())
        .map(<[String]>::to_vec)
        .unwrap_or_else(|| english.iter().map(|s| (*s).to_owned()).collect())
}

/// What the FLEETS tab shows: the Show boxes, the drop-downs' picks, the
/// place of its two lists, whose rows are drawn from [`fleet_item`] and
/// [`ship_row_view`].
pub fn fleets_content(
    state: &GameState,
    player: Option<EmpireId>,
    picks: FleetPicks,
    names: &Names,
) -> ScreenContent {
    let mut c = ScreenContent::default();
    for (k, key) in FLEET_SHOW_KEYS.iter().enumerate() {
        c.view
            .checks
            .insert((*key).into(), picks.show & (1 << k) != 0);
    }
    for (menu, key, pick) in [
        (FleetMenu::Forces, FLEET_SORT_BOX, picks.sort),
        (FleetMenu::Ships, SHIP_SORT_BOX, picks.ship_sort),
    ] {
        let words = fleet_menu_words(names, menu);
        if let Some(w) = words.get(usize::from(pick)) {
            c.view.texts.insert(key.into(), w.clone());
        }
    }
    if shown_empire(state, player).is_some() {
        c.tables.push(Table::new(FLEET_LIST, &[0], &[]));
        c.tables.push(Table::new(FLEET_SHIPS, &[0], &[]));
    }
    c
}

/// The ship list's rows: the picked line's ships by design, sorted by the
/// ship list's drop-down, with this turn's `queued` scrap marks (the
/// reserve's and a system's ships only, `0x514310`).
pub fn fleet_ship_rows(
    state: &GameState,
    player: Option<EmpireId>,
    picks: FleetPicks,
    names: &Names,
    queued: &[Command],
) -> Vec<ShipRow> {
    let me = shown_empire(state, player);
    let Some((me, e)) = me.and_then(|me| Some((me, state.empire(me)?))) else {
        return Vec::new();
    };
    let Some(line) = picks.line else {
        return Vec::new();
    };
    let ship_missions = state.fleet_rules.as_ref().map(|f| &f.task_forces.ships);
    let reserve = matches!(line, FleetLine::Reserves | FleetLine::DelayBox);
    let marks = match line {
        FleetLine::Reserves | FleetLine::System(_) => scrap_marks(queued),
        _ => Default::default(),
    };
    let mut by_design: Vec<(u16, Vec<moo3_core::ShipId>)> = Vec::new();
    for s in line_ships(state, me, line) {
        match by_design.iter_mut().find(|(d, _)| *d == s.design) {
            Some((_, ships)) => ships.push(s.id),
            None => by_design.push((s.design, vec![s.id])),
        }
    }
    // The original lists them by the design's number before its sort.
    by_design.sort_by_key(|(d, _)| *d);
    let mut rows: Vec<ShipRow> = by_design
        .into_iter()
        .filter_map(|(d, ships)| {
            let design = e.designs.get(usize::from(d))?;
            let each = ship_upkeep(state, me, d, reserve);
            let mission = ship_missions
                .and_then(|m| m.get(design.mission as usize))
                .map(|m| m.name.as_str())
                .unwrap_or_default();
            Some(ShipRow {
                name: design.name.clone(),
                size: design.hull_size,
                mission: short_name(names, "SHMVS", design.mission as usize, mission),
                cost: each * moo3_core::Fixed::from_int(ships.len() as i64),
                obsolete: design.obsolete,
                marked: ships
                    .iter()
                    .copied()
                    .filter(|s| marks.contains(s))
                    .collect(),
                ships,
            })
        })
        .collect();
    // The same sort as the task force list's (`0x51d8d0`). Its counter only
    // counts from 21 designs on; here it always stands at its start.
    let less = |a: &ShipRow, b: &ShipRow| ship_order(a, b, picks.ship_sort).is_lt();
    crate::task_force_window::quick_sort(&mut rows, &less, &mut FLEET_COUNTER.clone());
    rows
}

/// What the player's empire can design with: its catalog of parts
/// (`0x4fb980`) and the missions.
pub(crate) fn design_catalog(
    state: &GameState,
    e: &moo3_sim::Empire,
) -> Option<(
    moo3_sim::designer::Catalog,
    Vec<moo3_sim::designer::ShipMission>,
)> {
    let fleet = state.fleet_rules.as_ref()?;
    let design = fleet.design.as_deref()?;
    let research = &state.races.as_ref()?.research;
    let catalog =
        moo3_sim::designer::Catalog::of_empire(&design.tech, &design.combat, research, &e.tech);
    Some((catalog, fleet.task_forces.ships.clone()))
}

/// A part's name: its technology's, else its code.
pub(crate) fn part_name(names: &Names, c: &moo3_data::ships::Component) -> String {
    let Some(b) = moo3_sim::designer::base_of(&c.item) else {
        return String::new();
    };
    let key = String::from_utf8_lossy(&b.application.0)
        .trim_end_matches('\0')
        .trim()
        .to_ascii_uppercase();
    names.parts.get(&key).cloned().unwrap_or_else(|| {
        String::from_utf8_lossy(&b.code.0)
            .trim_end_matches('\0')
            .to_owned()
    })
}

/// The list of the NEW DESIGN box `which` of [`DESIGN_BOXES`] (sizes,
/// classes or missions), and the line its box shows.
pub fn design_box_list(
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    nd: &NewDesign,
    which: usize,
) -> Option<(Vec<String>, usize)> {
    let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
    let (catalog, missions) = design_catalog(state, e)?;
    let mut nd = nd.clone();
    if !nd.started {
        seed_new_design(state, player, &mut nd);
    }
    let parts = |l: &[moo3_data::ships::Component]| l.iter().map(|c| part_name(names, c)).collect();
    Some(match which {
        0 => (parts(&catalog.hulls), nd.hull),
        1 => (parts(&catalog.styles), nd.style),
        2 => {
            let lines = (0..missions.len() as u32).map(|m| mission_words(names, m));
            (lines.collect(), nd.mission as usize)
        }
        _ => return None,
    })
}

/// A click on the NEW DESIGN tab: `target` is 3 for AUTO-BUILD or 4 for
/// CONFIRM DESIGN (the boxes before them open lists, whose lines
/// [`set_design_box`] takes). AUTO-BUILD makes a design the way the computer empires do (`moo3_sim::designer::auto_design`), and
/// CONFIRM DESIGN (`0x5185f0`) gives the order that adds it (order 54)
/// under the name in the NAME box, or says THIS DESIGN IS INVALID when it
/// may not be built or has no name. On CURRENT DESIGNS too that is a new
/// design: the one picked stays as it was.
pub fn new_design_click(
    target: usize,
    state: &GameState,
    player: Option<EmpireId>,
    nd: &mut NewDesign,
) -> Option<Command> {
    let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
    let (catalog, missions) = design_catalog(state, e)?;
    if !nd.started {
        seed_new_design(state, player, nd);
    }
    match target {
        3 => {
            let row = missions.get(nd.mission as usize)?;
            let owner = u8::try_from(e.id.0).unwrap_or(u8::MAX);
            let n = moo3_sim::designer::design_count(e.designs.iter().map(|d| d.name.as_str()));
            // The size picked, not one a design before was moved up to.
            let hull = match nd.moved {
                Some((from, to)) if to == nd.hull => from,
                _ => nd.hull,
            };
            let style = nd.style;
            // Never the parts that were there before; one over its hull's
            // capacity goes on the smallest hull that holds it.
            let mut d = moo3_sim::designer::person_design(
                &catalog, row, nd.mission, hull, style, owner, n, nd.stealth,
            );
            nd.last_parts.auto_built(&catalog, &d.design);
            // In 1.3 it shows.
            nd.confirmed &= nd.edition.is_original();
            // Right after CONFIRM DESIGN the design AUTO-BUILD makes never
            // shows: only the words go (`0x516b40`, `original-bugs.md`).
            if nd.confirmed {
                nd.name = NameBox::of("");
                nd.stale = None;
                return None;
            }
            nd.changed = false;
            moo3_sim::designer::recompute(&mut d.design);
            // The size box names the hull the design is on.
            nd.hull = d.hull.unwrap_or(hull);
            nd.moved = (nd.hull != hull).then_some((hull, nd.hull));
            nd.name = NameBox::of(&d.design.name);
            nd.draft = Some(d);
            nd.show_whole();
            None
        }
        4 => {
            if nd.confirm_stuck {
                return None;
            }
            let d = nd.draft.as_ref()?;
            let name = &nd.name.field.text;
            if name.is_empty() || !moo3_sim::designer::check(&d.design, &catalog) {
                nd.asks = Some(DesignAsk::Invalid);
                return None;
            }
            let mut design = d.design.clone();
            design.name.clone_from(name);
            let data = design.to_bytes();
            // The words of the panel stay as they were; the design goes.
            nd.stale.get_or_insert_with(|| Box::new(design));
            nd.confirmed = true;
            nd.draft = None;
            nd.changed = false;
            nd.stealth = false;
            nd.stealth_box &= nd.edition.is_original();
            // The work design is empty again (`0x4ff1e0`).
            nd.last_armour = first_armour(&catalog);
            nd.refill = nd.current;
            Some(Command::AddDesign { data })
        }
        _ => None,
    }
}

/// A line of the shipyards' parts box (`SDBucket`, `0x5094c0`): its
/// words, the design's item it shows (none for the armour line), and its
/// kind (`0x516b40`): 0 for the armour and required systems, which can be
/// neither changed nor removed; 2 for parts that stack; 1 for the rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BucketLine {
    pub words: String,
    pub item: Option<usize>,
    pub kind: u8,
    pub count: u32,
}

/// The original's parts box keeps at most this many lines (`0x516b40`).
pub const BUCKET_LINES: usize = 24;

/// How many lines [`bucket_lines`] gives design `d`.
fn bucket_len(d: &moo3_data::ShipDesign) -> usize {
    d.items.len().clamp(1, BUCKET_LINES)
}

/// What the parts box lists for design `d`, as `0x5094c0` does: the armour
/// class and thickness on one line ("Titanium Very Light Armor"), then
/// each part from the design's second item on with its count ("01 Life
/// Support"); the first item is skipped.
pub fn bucket_lines(names: &Names, d: &moo3_data::ShipDesign) -> Vec<BucketLine> {
    use moo3_data::ships::Item;
    let named = |k: fn(&Item) -> bool| {
        d.frame
            .iter()
            .find(|c| k(&c.item))
            .map(|c| part_name(names, c))
            .unwrap_or_default()
    };
    let armour = [
        named(|i| matches!(i, Item::ArmorClass { .. })),
        named(|i| matches!(i, Item::ArmorThickness { .. })),
    ]
    .iter()
    .filter(|w| !w.is_empty())
    .cloned()
    .collect::<Vec<_>>()
    .join(" ");
    let mut out = vec![BucketLine {
        words: armour,
        item: None,
        kind: 0,
        count: 0,
    }];
    for (i, c) in d.items.iter().enumerate().skip(1) {
        let count = moo3_sim::designer::count_of(c);
        // By the item's category (`+8`): a required system's class is only
        // `ShipItem`.
        let category = moo3_sim::designer::base_of(&c.item).map_or(c.class, |b| b.category);
        let kind = match category.as_str().trim() {
            "ShReqSys" => 0,
            "ShWepSys" | "TAMISRAK" | "FtrChass" | "ShpMItem" => 2,
            _ => 1,
        };
        out.push(BucketLine {
            words: format!("{count:02} {}", part_name(names, c)),
            item: Some(i),
            kind,
            count,
        });
    }
    out.truncate(BUCKET_LINES);
    out
}

/// The parts box's quantity buttons (+, -) and REMOVE ITEM, by name and
/// place.
pub const PART_BUTTONS: [&str; 3] = ["EUINRect@186,206", "EUINRect@214,206", "EUINRect@249,208"];

/// Grey the parts box's buttons for the picked line, as `0x516630` does:
/// all three for the armour line and required systems, + and - for parts
/// that do not stack, + at 999 and - at 1 for those that do.
fn grey_part_buttons(v: &mut View, line: Option<&BucketLine>) {
    let on = match line {
        None => [false; 3],
        Some(l) if l.kind == 0 => [false; 3],
        Some(l) if l.kind == 1 => [false, false, true],
        Some(l) => [l.count < 999, l.count > 1, true],
    };
    for (key, on) in PART_BUTTONS.iter().zip(on) {
        if !on {
            v.buttons.insert((*key).into(), 3);
        }
    }
}

/// Ship mission `i` in words, "Long Range Attack": the rules row's
/// `Unicode` key (`SHPMLRSS`).
pub(crate) fn mission_words(names: &Names, i: u32) -> String {
    let row = crate::task_force_window::SHIP_MISSIONS.get(i as usize);
    row.map_or_else(String::new, |[key, plain]| worded(names, key, plain))
}

/// The details lines (`0x5006a0`) of design `d`: its size, class and
/// mission; its cost rounded ("Cost: 470 AU"); its system and warp
/// speeds rounded, each only when above 0.
pub fn design_details(names: &Names, d: &moo3_data::ShipDesign) -> [String; 3] {
    use moo3_data::ships::Item;
    use moo3_sim::designer::{total, total_of};
    let named = |k: fn(&Item) -> bool| {
        d.frame
            .iter()
            .find(|c| k(&c.item))
            .map(|c| part_name(names, c))
            .unwrap_or_default()
    };
    let mission = mission_words(names, d.mission);
    let kind = [
        named(|i| matches!(i, Item::HullSize { .. })),
        named(|i| matches!(i, Item::HullStyle { .. })),
        mission,
    ]
    .into_iter()
    .filter(|w| !w.is_empty())
    .collect::<Vec<_>>()
    .join("   ");
    let t = |i| total_of(d, i);
    let mut speeds = Vec::new();
    if t(total::SPEED) > moo3_core::Fixed::ZERO {
        speeds.push(format!("System Speed: {} Gm/s", t(total::SPEED).round()));
    }
    if t(total::WARP) > moo3_core::Fixed::ZERO {
        speeds.push(format!("Warp Speed: {} LY/s", t(total::WARP).round()));
    }
    [
        kind,
        format!("Cost: {} AU", t(total::COST).round()),
        speeds.join("  "),
    ]
}

/// The capacity under the bar (`0x516410`, `"%d / %d"`): the space the
/// parts take over the hull's space less one, as the original shows it
/// (`original-bugs.md`).
/// Version 1.3 shows all of it.
pub fn capacity_words(d: &moo3_data::ShipDesign, edition: moo3_sim::Edition) -> String {
    use moo3_sim::designer::{total, total_of};
    format!(
        "{} / {}",
        total_of(d, total::USED).trunc(),
        total_of(d, total::CAPACITY).trunc() - i64::from(edition.is_original())
    )
}

/// The capacity bar's red part (`CapASize`, `0x516410`): the parts' space
/// over the hull's, from the bar's foot up, never more than all of it. The
/// white bar behind it shows above it for the space still free.
pub const CAPACITY_BAR: &str = "EUINRect@1,0";
const CAPACITY_BAR_SIZE: [f32; 2] = [14.0, 192.0];

/// How tall the capacity bar's red part is for design `d`.
fn capacity_bar(d: &moo3_data::ShipDesign) -> f32 {
    use moo3_sim::designer::{total, total_of};
    let used = total_of(d, total::USED).raw() as f32;
    let room = total_of(d, total::CAPACITY).raw() as f32;
    if room <= 0.0 {
        return 0.0;
    }
    CAPACITY_BAR_SIZE[1] * (used / room).clamp(0.0, 1.0)
}

/// SELECTED ITEM INFORMATION: a line of it (`ShipDesign_ItemInfoLine`), how
/// far apart its lines are, how many fit, the list and its bar's names.
pub const ITEM_INFO_LINE: &str = "ShipDesign_ItemInfoLine";
pub const ITEM_INFO_STEP: f32 = 17.0;
pub const ITEM_INFO_LIST: &str = "SRSDInfo";
pub const ITEM_INFO_THUMB: &str = "SHSDInfo";
/// Its bar: the arrows and the track, which go while everything fits.
pub const ITEM_INFO_BAR_PARTS: [&str; 3] = ["@216,0", "@216,15", "@216,152"];
/// The list's box and its scroll bar, from the list's corner.
pub const ITEM_INFO_BOX: [f32; 2] = [231.0, 167.0];
pub const ITEM_INFO_BAR: f32 = 216.0;

/// A figure with two places, the rest cut off (`0x6f3bf0`).
fn two_places(v: moo3_data::ships::Fixed) -> String {
    let raw = v.raw();
    let part = raw.unsigned_abs();
    let cents = ((part & 0xffff) * 100) >> 16;
    let sign = if raw < 0 { "-" } else { "" };
    format!("{sign}{}.{cents:02}", part >> 16)
}

/// SELECTED ITEM INFORMATION's lines for the parts box's picked line of
/// design `d`: each its words on the left and its figure on the right.
/// `item` is the design's item, none for the armour line. The lines are
/// made by `0x500b80`, worded by `0x511a50` (the `SDEI....` strings) and
/// put in the order `0x512210` ranks them in: the name, the cost, the space
/// taken, then the item's own figures, its modifications last.
pub fn item_info(
    names: &Names,
    d: &moo3_data::ShipDesign,
    item: Option<usize>,
    edition: moo3_sim::Edition,
) -> Vec<(String, String)> {
    use moo3_data::ships::{Fixed, Item};
    use moo3_sim::designer::total;
    let word = |k: &str, or: &str| names.strings.get(k).unwrap_or(or).to_owned();
    let whole = |v: Fixed| moo3_core::Fixed::from_raw(v.raw()).round();
    let money = |v: i64| word("BUDGXXAU", "%value% AU").replace("%value%", &v.to_string());
    let Some(i) = item else {
        let named = |k: fn(&Item) -> bool| {
            d.frame
                .iter()
                .find(|c| k(&c.item))
                .map(|c| part_name(names, c))
                .unwrap_or_default()
        };
        return vec![
            (
                named(|i| matches!(i, Item::ArmorClass { .. })),
                String::new(),
            ),
            (
                word("SDEICOST", "Cost:"),
                money(whole(d.totals[total::ARMOR_COST])),
            ),
            (
                word("SDEITHCK", "Armor Thickness:"),
                named(|i| matches!(i, Item::ArmorThickness { .. })),
            ),
            (
                word("SDEIARMO", "Armor Points:"),
                whole(d.totals[total::ARMOR]).to_string(),
            ),
            (
                word("SDEIDEFL", "Deflection Threshold:"),
                two_places(d.totals[total::DEFLECTS]),
            ),
        ];
    };
    let lines = d.items.get(i).map(|c| part_lines(names, c, edition));
    let lines = lines.unwrap_or_default().into_iter();
    lines.map(|l| (l.1, l.2)).collect()
}

/// Part `c`'s lines for [`item_info`], each with its rank, in their order.
/// The recharge of a missile or a fighter is the chassis's factor alone in
/// the original (`original-bugs.md`, 140); in 1.3 it is the warhead's own
/// time, which that factor is in already (`designer::missile`, `fighter`).
pub(crate) fn part_lines(
    names: &Names,
    c: &moo3_data::ships::Component,
    edition: moo3_sim::Edition,
) -> Vec<(u32, String, String)> {
    use moo3_data::ships::{Fixed, Item, Tag};
    use moo3_sim::designer::{base_of, count_of};
    let word = |k: &str, or: &str| names.strings.get(k).unwrap_or(or).to_owned();
    let of = |k: &str, or: &str, v: String| word(k, or).replace("%value%", &v);
    let whole = |v: Fixed| moo3_core::Fixed::from_raw(v.raw()).round();
    let money = |v: i64| of("BUDGXXAU", "%value% AU", v.to_string());
    let tag = |t: &Tag| {
        let key = t.as_str().trim().to_ascii_uppercase();
        names.parts.get(&key).cloned().unwrap_or(key)
    };
    let cost = |v: String| (100, word("SDEICOST", "Cost:"), v);
    let mut out: Vec<(u32, String, String)> = Vec::new();
    let mut mods: Vec<&Tag> = Vec::new();
    let Some(base) = base_of(&c.item) else {
        return Vec::new();
    };
    let count = i64::from(count_of(c));
    let amount = match &c.item {
        Item::Empty(s) | Item::Standard(s) => s.amount,
        Item::Engine { standard, .. }
        | Item::Shield { standard, .. }
        | Item::ShieldSize { standard, .. }
        | Item::Warp { standard, .. }
        | Item::MissileRack { standard, .. } => standard.amount,
        Item::Weapon(w) => w.standard.amount,
        Item::FighterChassis(f) => f.standard.amount,
        _ => Fixed(0),
    };
    out.push((0, part_name(names, c), String::new()));
    out.push(cost(money(whole(base.value) * count)));
    let space = two_places(Fixed(amount.raw() * count));
    out.push((200, word("SDEISPAC", "Space Used:"), space));
    let damage = |v: Fixed| {
        let all = (whole(v) * count).to_string();
        (400, word("SDEINEDM", "Max Damage:"), all)
    };
    let again = |v: Fixed| {
        let time = of("SDEIOSEC", "%value% sec", two_places(v));
        (1350, word("SDEIFDEL", "Recharge:"), time)
    };
    match &c.item {
        Item::MissileRack {
            number, chassis, ..
        } => {
            out.push(damage(chassis.warhead.values[4]));
            out.push((600, word("SDEIRAKS", "Rack Size:"), number.to_string()));
            out.push(again(if edition.is_original() {
                chassis.values[3]
            } else {
                chassis.warhead.values[13]
            }));
            mods.extend(chassis.warhead.tags.iter().chain(&chassis.tags));
        }
        Item::Engine { values, .. } => {
            let v = of("SDEIOSSP", "%value% Gm/s", whole(values[0]).to_string());
            out.push((300, word("SDEISPEE", "Speed:"), v));
        }
        Item::Shield {
            values, tag: size, ..
        } => {
            out.push((1100, word("SDEIGNSZ", "Generator Size:"), tag(size)));
            let v = whole(values[1]).to_string();
            out.push((1200, word("SDEISHDS", "Shield Capacity:"), v));
            let v = whole(values[2]).to_string();
            out.push((1300, word("SDEIRECH", "Recharge Rate:"), v));
        }
        Item::Warp { value, .. } => {
            let v = of("SDEIOWSP", "%value%  LY/s", whole(*value).to_string());
            out.push((325, word("SDEIWSPE", "Speed:"), v));
        }
        Item::Weapon(w) => {
            out.push(damage(w.values[3]));
            let v = of("SDEIORNG", "%value% Gm", whole(w.values[2]).to_string());
            out.push((500, word("SDEIADIE", "Max Range:"), v));
            out.push(again(w.value2));
            out.push((350, word("SDEIMOUN", "Mount:"), tag(&w.mount)));
            mods.extend(&w.modifications);
        }
        Item::FighterChassis(f) => {
            let gun = tag(&f.weapon.base.application);
            out.push((700, word("SDEIWUNI", "Weapon:"), gun));
            out.push(damage(f.weapon.values[4]));
            out.push(again(if edition.is_original() {
                f.values[2]
            } else {
                f.weapon.values[13]
            }));
            mods.extend(f.tags.iter().chain(&f.weapon.tags));
        }
        _ => {}
    }
    if !mods.is_empty() {
        let heading = word("SDEIMODI", "Modifications:");
        out.push((1400, heading, String::new()));
        out.extend(mods.into_iter().map(|m| (1400, tag(m), String::new())));
    }
    out.sort_by_key(|l| l.0);
    out
}

/// The lines SELECTED ITEM INFORMATION shows on NEW DESIGN: what it was last
/// written with, or what the tab opens on.
pub fn new_design_info(
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    nd: &NewDesign,
) -> Vec<(String, String)> {
    let mut opening = NewDesign::default();
    let nd = if nd.started {
        nd
    } else {
        seed_new_design(state, player, &mut opening);
        &opening
    };
    pane_info(names, nd).unwrap_or_default()
}

/// What the pane was last written with ([`NewDesign::pane`]), if it was.
pub fn pane_info(names: &Names, nd: &NewDesign) -> Option<Vec<(String, String)>> {
    let (d, line) = nd.pane.as_ref()?;
    let lines = bucket_lines(names, d);
    Some(item_info(names, d, lines.get(*line)?.item, nd.edition))
}

/// The armour class and thickness of an empty design: the first of each
/// (`0x4ff1e0`).
fn first_armour(catalog: &moo3_sim::designer::Catalog) -> Vec<moo3_data::ships::Component> {
    let first = [catalog.armors.first(), catalog.thicknesses.first()];
    first.into_iter().flatten().cloned().collect()
}

/// CURRENT DESIGNS picks the design of `picks` (`0x517c10`): a copy of it is
/// the design worked on from then on, under its own name, and what was
/// changed in the one before is lost without a question. The picked line of
/// the parts stays. An empty list picks nothing: what was there stays, with
/// CLEAR QUEUED hidden.
pub fn pick_current(
    state: &GameState,
    player: Option<EmpireId>,
    picks: CurrentPicks,
    nd: &mut NewDesign,
) {
    // The screen opened on NEW DESIGN, which put its armour in first.
    if !nd.started {
        seed_new_design(state, player, nd);
    }
    nd.current = true;
    let catalog = shown_empire(state, player)
        .and_then(|id| state.empire(id))
        .and_then(|e| design_catalog(state, e));
    nd.edition = state.edition;
    let newer = !nd.edition.is_original();
    if newer {
        // What was changed is gone, and so are the words of the design
        // before, whether there is another or not.
        nd.changed = false;
        nd.panel = None;
        nd.pane = None;
    }
    let Some((_, d)) = picked_design(state, player, picks) else {
        nd.clear_hidden = true;
        if newer {
            (nd.draft, nd.stale) = (None, None);
            nd.name = NameBox::of("");
            nd.confirmed = false;
            (nd.stealth, nd.stealth_box) = (false, false);
        }
        return;
    };
    let take = if newer {
        moo3_sim::designer::Draft::as_made
    } else {
        moo3_sim::designer::Draft::of_design
    };
    nd.draft = d
        .data
        .as_deref()
        .zip(catalog)
        .map(|(data, (catalog, _))| take(&catalog, data));
    nd.name = NameBox::of(&d.name);
    nd.confirmed = false;
    nd.stealth = false;
    nd.last_parts = std::mem::take(&mut nd.last_parts).new_design();
    nd.show_whole();
}

/// Fill the design panel's shared parts for design `d`: the details lines, the capacity, and the parts box with line `part` picked
/// (its buttons greyed by its kind).
fn show_design(
    v: &mut View,
    names: &Names,
    d: &moo3_data::ShipDesign,
    part: usize,
    edition: moo3_sim::Edition,
) -> Table {
    let lines = design_details(names, d);
    for (k, words) in DETAIL_LINES.iter().zip(lines) {
        v.texts.insert(format!("DetlRect/{k}"), words);
    }
    v.texts.insert(CAPACITY.into(), capacity_words(d, edition));
    let tall = capacity_bar(d);
    v.sizes
        .insert(CAPACITY_BAR.into(), [CAPACITY_BAR_SIZE[0], tall]);
    v.shift
        .insert(CAPACITY_BAR.into(), [0.0, CAPACITY_BAR_SIZE[1] - tall]);
    use moo3_sim::designer::{total, total_of};
    if total_of(d, total::USED) > total_of(d, total::CAPACITY) {
        v.colours.insert(CAPACITY.into(), [255, 0, 0]);
    }
    let lines = bucket_lines(names, d);
    grey_part_buttons(v, lines.get(part));
    let mut bucket = Table::new("SDBucket", &[0], &[]);
    bucket.rows = lines.into_iter().map(|l| vec![l.words]).collect();
    bucket
}

/// Where the design panel writes the design's name (the NAME box), its
/// details lines, and its capacity.
pub const DESIGN_NAME: &str = "DetlRect/@57,35";
/// The NAME box's place in `DetlRect`, and its size.
pub const DESIGN_NAME_AT: [f32; 2] = [57.0, 35.0];
pub const DESIGN_NAME_BOX: ([f32; 2], [f32; 2]) = (DESIGN_NAME_AT, [191.0, 20.0]);
/// The strip CONFIRM DESIGN lays over the details.
pub const CONFIRMED_STRIP: &str = "ShipDesignConfirmedStripe";
pub const DETAIL_LINES: [&str; 5] = ["@9,58", "@9,74", "@9,90", "@9,106", "@9,122"];
pub const CAPACITY: &str = "_capacit/@38,14";
/// CLEAR QUEUED, only on CURRENT DESIGNS (`ClrQuedB`, hidden on NEW
/// DESIGN by `0x516b40`), and CONFIRM DESIGN.
pub const CLEAR_QUEUED: &str = "ClrQuedR";
pub const CONFIRM_AT: &str = "_confirm@273,399";

/// The design NEW DESIGN starts from as it opens (`0x517320` with
/// `0x90b084` set): a copy of the empire's last design, obsolete ones
/// included (`0x5092b0(0, -1, -1, -1)`, `0x5099a0`), its size, class and
/// mission in the boxes, that design's own name, and the armour line
/// picked. Armour the empire has not researched is left out
/// ([`moo3_sim::designer::Draft::of_design`]).
pub fn seed_new_design(state: &GameState, player: Option<EmpireId>, nd: &mut NewDesign) {
    *nd = NewDesign {
        edition: state.edition,
        started: true,
        pane: nd.pane.take(),
        chassis_options: std::mem::take(&mut nd.chassis_options),
        last_parts: std::mem::take(&mut nd.last_parts).new_design(),
        ..NewDesign::default()
    };
    let Some(e) = shown_empire(state, player).and_then(|id| state.empire(id)) else {
        return;
    };
    let Some((catalog, _)) = design_catalog(state, e) else {
        return;
    };
    // An empty design comes first, with the first of each (`0x4ff1e0`).
    nd.last_armour = first_armour(&catalog);
    let Some(last) = e
        .designs
        .iter()
        .rev()
        .filter(|d| !d.deleted)
        .find_map(|d| d.data.as_deref())
    else {
        return;
    };
    let d = if state.edition.is_original() {
        moo3_sim::designer::Draft::of_design(&catalog, last)
    } else {
        moo3_sim::designer::Draft::of_known(&catalog, last)
    };
    nd.hull = d.hull.unwrap_or(0);
    nd.style = d.style.unwrap_or(0);
    nd.mission = last.mission;
    nd.name = NameBox::of(&last.name);
    nd.draft = Some(d);
    nd.light();
}

/// The NEW DESIGN tab's boxes and the design being made: its name in the
/// NAME box, its details, capacity and parts, and what an open item panel
/// greys. Before the tab is opened it shows what it opens on
/// ([`seed_new_design`]).
pub fn new_design_view(
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    nd: &NewDesign,
) -> Option<(View, Table)> {
    let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
    let (catalog, _) = design_catalog(state, e)?;
    let seeded;
    let nd = if nd.started {
        nd
    } else {
        let mut s = nd.clone();
        seed_new_design(state, player, &mut s);
        seeded = s;
        &seeded
    };
    let mut v = View::default();
    v.hide.push(CLEAR_QUEUED.into());
    v.checks.insert(STEALTH_BOX.into(), nd.stealth_box);
    let pick = |list: &[moo3_data::ships::Component], i: usize| {
        list.get(i).map(|c| part_name(names, c)).unwrap_or_default()
    };
    v.texts
        .insert(DESIGN_BOXES[0].into(), pick(&catalog.hulls, nd.hull));
    v.texts
        .insert(DESIGN_BOXES[1].into(), pick(&catalog.styles, nd.style));
    v.texts
        .insert(DESIGN_BOXES[2].into(), mission_words(names, nd.mission));
    // The race family's ship of the picked size turns beside them, or, for
    // the class Orbital, its base, which is another kind of model
    // (`0x517720`).
    let species = state
        .races
        .as_ref()
        .and_then(|r| r.race_for(e.id, e.race))
        .map_or(0, |i| i.race.species);
    let hull = nd.draft.as_ref().and_then(|d| d.hull).unwrap_or(nd.hull);
    let style = nd.draft.as_ref().and_then(|d| d.style).unwrap_or(nd.style);
    let orbital = catalog
        .styles
        .get(style)
        .and_then(|c| moo3_sim::designer::base_of(&c.item))
        .is_some_and(|b| b.application.0 == *b"TAORBITL");
    let model = if orbital {
        // A station, not a ship (`0x517720`).
        (moo3_data::qsm::orbital_file(species, hull), String::new())
    } else {
        (
            moo3_data::model::ships_file(species, true),
            moo3_data::model::ship_object(hull),
        )
    };
    v.models.insert(DESIGN_MODEL.into(), model);
    let parts = show_work(&mut v, names, nd);
    Some((v, parts))
}

/// The design worked on as both tabs show it: its name, details, capacity
/// and parts, and what an open item panel greys.
fn show_work(v: &mut View, names: &Names, nd: &NewDesign) -> Table {
    let mut parts = Table::new("SDBucket", &[0], &[]);
    // CONFIRM DESIGN and the four item buttons are greyed while there is no
    // design to work on (`0x516950`), not while it may not be built.
    if nd.draft.is_none() {
        v.buttons.insert(CONFIRM_AT.into(), 3);
        for button in crate::design_panels::PANEL_BUTTONS {
            v.buttons.insert(button.into(), 3);
            v.colours
                .insert(format!("{button}/@32,7"), crate::screen::GREYED_WORDS);
        }
        v.texts.insert(CAPACITY.into(), String::new());
        v.sizes
            .insert(CAPACITY_BAR.into(), [CAPACITY_BAR_SIZE[0], 0.0]);
    } else if nd.confirm_stuck {
        v.buttons.insert(CONFIRM_AT.into(), 3);
    }
    match &nd.draft {
        Some(d) => {
            let d = nd.named(d.design.clone());
            parts = show_design(v, names, &d, nd.part_pick, nd.edition);
        }
        None => {
            grey_part_buttons(v, None);
            for k in DETAIL_LINES {
                v.texts.insert(format!("DetlRect/{k}"), String::new());
            }
        }
    }
    if let Some(old) = &nd.stale {
        let lines = design_details(names, old);
        for (k, words) in DETAIL_LINES.iter().zip(lines) {
            v.texts.insert(format!("DetlRect/{k}"), words);
        }
    }
    v.texts.insert(DESIGN_NAME.into(), nd.name.shown());
    if let Some(kind) = crate::design_panels::held(nd) {
        crate::design_panels::cover(v, kind, nd.current);
    }
    parts
}

/// The design panel's two tabs (`_desnAps`): CURRENT DESIGNS swaps its
/// layout `Tab10006` into `Dest0006` in place of NEW DESIGN's
/// (`Tab00006`, the one `ShipDesign_Ship` carries). The original opens
/// on NEW DESIGN: `0x90b084` starts at 1, which is NEW DESIGN's (its tab
/// button `SDButn11` sets it, `0x5179f0`; CURRENT DESIGNS' `SDButn12`
/// clears it, `0x5182b0`). CURRENT DESIGNS fills its list (`0x517cd0`, a
/// `CurrentDesignEntry` for each design in `SR000000`) and picks the
/// first, whose parts fill the bucket (`0x516b40`).
pub const CURRENT_DESIGNS_TAB: &str = "Tab10006";
pub const NEW_DESIGN_TAB: &str = "Tab00006";
pub const DESIGN_TABS_AT: &str = "Dest0006";
pub const CURRENT_DESIGN_LIST: &str = "SR000000";
/// The strip that joins the open tab to its panel: under NEW DESIGN
/// (`Srt00006`) and under CURRENT DESIGNS (`Srt10006`).
pub const DESIGN_TAB_STRIPS: [&str; 2] = ["Srt00006", "Srt10006"];
/// The two tabs' words (by their places in `_desnAps`) and their colours
/// while CURRENT DESIGNS is open: NEW DESIGN grey, CURRENT DESIGNS white.
pub const DESIGN_TAB_WORDS: [(&str, [u8; 3]); 2] = [
    ("@0,0/@31,3", [156, 154, 156]),
    ("@189,0/@17,3", [255, 255, 255]),
];
/// CURRENT DESIGNS' filter boxes (Ship Size, Mission, Stealth; drop-down
/// menus, [`filter_box_list`]), Hide Obsolete and MARK OBSOLETE, by their places in `Tab10006`.
pub const DESIGN_FILTER_BOXES: [&str; 3] = ["EUINRect@63,16", "EUINRect@63,40", "EUINRect@63,64"];
pub const HIDE_OBSOLETE: &str = "_chStl";
/// NEW DESIGN's Stealth box, whose rect has the same name in its own tab.
pub const STEALTH_BOX: &str = HIDE_OBSOLETE;
pub const MARK_OBSOLETE: &str = "_cbauto";

/// Whether area `a` is the rect `key` (`name@x,y`, placed in a layout laid
/// out at `origin`), or of that name when `key` has no place.
pub fn area_is(a: &crate::screen::Area, key: &str, origin: [f32; 2]) -> bool {
    let Some((name, place)) = key.split_once('@') else {
        return a.name == key;
    };
    let mut xy = place
        .split(',')
        .filter_map(|v| v.trim().parse::<f32>().ok());
    let (Some(x), Some(y)) = (xy.next(), xy.next()) else {
        return false;
    };
    a.name == name && (a.at[0] - origin[0] - x).abs() < 0.5 && (a.at[1] - origin[1] - y).abs() < 0.5
}

/// What CURRENT DESIGNS has picked: the line of its list, Hide Obsolete (ticked as it opens, `0x90b088`), and the
/// Ship Size (a place in the empire's hull list), Mission and Stealth
/// filters (ALL when none).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrentPicks {
    pub design: usize,
    /// The line is lit. A list filled again under an open item panel lights
    /// none, though MARK OBSOLETE and CLEAR QUEUED still go to the line of
    /// that number (`0x958e88`, `original-bugs.md`).
    pub lit: bool,
    pub hide_obsolete: bool,
    pub size: Option<usize>,
    pub mission: Option<u32>,
    pub stealth: Option<bool>,
}

impl Default for CurrentPicks {
    fn default() -> Self {
        Self {
            design: 0,
            lit: true,
            hide_obsolete: true,
            size: None,
            mission: None,
            stealth: None,
        }
    }
}

/// The designs CURRENT DESIGNS lists, by their place in the empire's
/// designs (`0x5092b0`): not deleted, not obsolete while Hide Obsolete is
/// ticked, of the picked size and mission, and stealthy or not for ON and
/// OFF.
pub fn current_designs(state: &GameState, e: &moo3_sim::Empire, picks: CurrentPicks) -> Vec<usize> {
    let hull = picks.size.and_then(|i| {
        let (catalog, _) = design_catalog(state, e)?;
        let c = catalog.hulls.get(i)?;
        moo3_sim::designer::base_of(&c.item).map(|b| b.application)
    });
    e.designs
        .iter()
        .enumerate()
        .filter(|(_, d)| !d.deleted && !(picks.hide_obsolete && d.obsolete))
        .filter(|(_, d)| picks.mission.is_none_or(|m| d.mission == m))
        .filter(|(_, d)| picks.stealth.is_none_or(|on| d.stealthy() == on))
        .filter(|(_, d)| match (picks.size, hull) {
            (None, _) => true,
            (Some(_), Some(h)) => d.data.as_deref().is_some_and(|x| x.hull == h),
            (Some(_), None) => false,
        })
        .map(|(i, _)| i)
        .collect()
}

/// The list of CURRENT DESIGNS' filter box `which` (0 Ship Size, 1
/// Mission, 2 Stealth) and the line its box shows: ALL comes first
/// (`0x5182b0`), then the empire's hulls, the missions, or on and off.
pub fn filter_box_list(
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    picks: CurrentPicks,
    which: usize,
) -> Option<(Vec<String>, usize)> {
    let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
    let (catalog, missions) = design_catalog(state, e)?;
    let word = |key: &str, plain: &str| names.strings.get(key).unwrap_or(plain).to_owned();
    let mut lines = vec![word("CMNALL", "ALL")];
    let picked = match which {
        0 => {
            lines.extend(catalog.hulls.iter().map(|c| part_name(names, c)));
            picks.size.map(|i| i + 1)
        }
        1 => {
            lines.extend((0..missions.len() as u32).map(|m| mission_words(names, m)));
            picks.mission.map(|m| m as usize + 1)
        }
        _ => {
            lines.extend([word("CMNON", "ON"), word("CMNOFF", "OFF")]);
            picks.stealth.map(|on| if on { 1 } else { 2 })
        }
    };
    Some((lines, picked.unwrap_or(0)))
}

/// Line `line` of the filter box `which` was picked.
pub fn pick_filter(which: usize, line: usize, picks: &mut CurrentPicks) {
    let place = line.checked_sub(1);
    match which {
        0 => picks.size = place,
        1 => picks.mission = place.map(|m| m as u32),
        _ => picks.stealth = place.map(|i| i == 0),
    }
}

/// MARK OBSOLETE (`0x518140`): the order that flips the picked design's
/// obsolete mark (the original's AI command `0x51`).
pub fn mark_obsolete_order(
    state: &GameState,
    player: Option<EmpireId>,
    picks: CurrentPicks,
) -> Option<Command> {
    let (design, d) = picked_design(state, player, picks)?;
    Some(Command::SetDesignObsolete {
        design,
        obsolete: !d.obsolete,
    })
}

/// The design picked on CURRENT DESIGNS, with its place in the empire's
/// list.
fn picked_design(
    state: &GameState,
    player: Option<EmpireId>,
    picks: CurrentPicks,
) -> Option<(u16, &moo3_sim::fleet::Design)> {
    let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
    let shown = current_designs(state, e, picks);
    let i = *shown.get(picks.design)?;
    Some((u16::try_from(i).ok()?, e.designs.get(i)?))
}

/// CLEAR QUEUED (`0x516ac0`): the order that takes the picked design's
/// ships out of every planet's queue, those already begun too with Shift
/// held. MARK OBSOLETE with Shift gives it as well (`started`), when it
/// sets the mark (`0x51819c`).
pub fn clear_queued_order(
    state: &GameState,
    player: Option<EmpireId>,
    picks: CurrentPicks,
    started: bool,
) -> Option<Command> {
    let (design, _) = picked_design(state, player, picks)?;
    Some(Command::ClearDesignBuilds { design, started })
}

/// The CURRENT DESIGNS tab for `picks`: the design worked on, with CLEAR
/// QUEUED and, until its parts are changed, CONFIRM DESIGN greyed (the
/// panel's view and its parts); and the tab's own view (`Tab10006`: the
/// filter boxes and Hide Obsolete), its list's names in `SR000000` and the
/// line lit there.
pub fn current_design_view(
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    picks: CurrentPicks,
    nd: &NewDesign,
) -> Option<(View, Table, View, Table, Option<usize>)> {
    let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
    let shown = current_designs(state, e, picks);
    let mut tab = View::default();
    for (which, box_at) in DESIGN_FILTER_BOXES.iter().enumerate() {
        let words = filter_box_list(state, player, names, picks, which)
            .and_then(|(lines, picked)| lines.get(picked).cloned());
        tab.texts
            .insert((*box_at).into(), words.unwrap_or_else(|| "ALL".into()));
    }
    tab.checks.insert(HIDE_OBSOLETE.into(), picks.hide_obsolete);
    if crate::design_panels::held(nd).is_some() {
        crate::design_panels::cover_list(&mut tab, state.edition);
    }
    let mut list = Table::new(CURRENT_DESIGN_LIST, &[0], &[]);
    // An obsolete one has a space and `(obs)` after its name, in the list
    // only (`0x517cd0`).
    let obsolete = worded(names, "SDSCSLOB", "(obs)");
    for &i in &shown {
        let d = &e.designs[i];
        list.rows.push(vec![if d.obsolete {
            format!("{} {obsolete}", d.name)
        } else {
            d.name.clone()
        }]);
    }
    if shown.is_empty() {
        list.rows.push(vec![worded(names, "CMNNONE", "NONE")]);
    }
    let line = Some(picks.design).filter(|l| picks.lit && *l < shown.len());
    let mut v = View::default();
    if nd.clear_hidden {
        v.hide.push(CLEAR_QUEUED.into());
    }
    let parts = show_work(&mut v, names, nd);
    Some((v, parts, tab, list, line))
}

pub fn design_list(e: &moo3_sim::Empire) -> Table {
    let mut t = Table::new("SDBucket", &[0, 640, 820], &["DESIGN", "SIZE", "COST"]);
    for d in e.designs.iter().filter(|d| !d.deleted) {
        let name = if d.obsolete {
            format!("{} (obsolete)", d.name)
        } else {
            d.name.clone()
        };
        t.rows.push(vec![
            name,
            d.hull_size.to_string(),
            d.cost.trunc().to_string(),
        ]);
    }
    t
}

/// The personnel screen's leader box, for the ruler: rank, race, ability,
/// ambition, luck, clout (persuasion) and leadership style, with the
/// personality its kind and nature give. The layout carries made-up
/// sample values in every one of these places (a name, hobbies, an
/// agenda, an action panel full of 5s); what the sim does not have yet
/// is left blank or out, so no sample shows as if it were real.
/// The victory overview's empire box (`SelEmpDR`, `SelEmpDD`) and its
/// Rules of Engagement box (`REngEmpR`, `RlsEngDD`): drop-down menus.
pub const ANALYSED_BOX: &str = "SelEmpDR";
pub const ENGAGEMENT_BOX: &str = "REngEmpR";
/// The frame that opens it, by which it is known while it is up.
pub const VICTORY_FRAME: &str = "MainUI_VictoryPanel_Frame";
pub const VICTORY_SCREEN: &str = "Victory_screen";

/// The empires `viewer` can analyse on the victory overview (`0x45df20`):
/// in empire order, itself and every living empire it has a relation
/// record with. The record is made when they meet and stays when contact
/// is lost.
pub fn analysable_empires(state: &GameState, viewer: EmpireId) -> Vec<EmpireId> {
    state
        .empires
        .iter()
        .filter(|e| e.id == viewer || (e.alive && state.diplomacy.relation(viewer, e.id).is_some()))
        .map(|e| e.id)
        .collect()
}

/// The empire `viewer` analyses when the overview opens: the first of the
/// list (`0x45df20` picks line 0 each time). The New Orions hold the first
/// slot and the player the next, so it is the New Orions once they have
/// met and the player's own empire before.
pub fn analysed_empire(state: &GameState, viewer: EmpireId) -> EmpireId {
    analysable_empires(state, viewer)
        .first()
        .copied()
        .unwrap_or(viewer)
}

/// The victory overview's view with `them` analysed, when the viewer can
/// analyse it.
pub fn victory_view(
    state: &GameState,
    player: Option<EmpireId>,
    them: EmpireId,
    names: &Names,
    queued: &[Command],
) -> Option<View> {
    let me = shown_empire(state, player)?;
    if !analysable_empires(state, me).contains(&them) {
        return None;
    }
    let mut view = View::default();
    victory_overview(state, me, them, names, queued, &mut view);
    Some(view)
}

/// The ships the overview's naval balance counts (`0x45d2c0`): those in an
/// empire's task forces on the map. Its reserve is left out, and so are
/// task forces away on an Antaran expedition.
pub fn naval_forces(state: &GameState, e: EmpireId) -> usize {
    let forces: std::collections::BTreeSet<_> = state
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.owner == e && t.active())
        .map(|t| t.id)
        .collect();
    state
        .fleets
        .ships
        .iter()
        .filter(|s| s.owner == e && !s.gone)
        .filter(|s| s.task_force.is_some_and(|t| forces.contains(&t)))
        .count()
}

/// Item `n` of one of the game's string lists, or `or` without them.
pub(crate) fn listed(names: &Names, list: &str, n: usize, or: &[&str]) -> String {
    crate::system_screen::list_word(names, list, n)
        .unwrap_or_else(|| or.get(n).copied().unwrap_or("-").to_owned())
        .trim()
        .to_owned()
}

/// A string of the game's, or `or` without it.
pub(crate) fn worded(names: &Names, key: &str, or: &str) -> String {
    names.strings.get(key).unwrap_or(or).trim().to_owned()
}

/// How many Rules of Engagement a player can choose: `BRDRP`'s first
/// three, Quiet Front, Defensive Front and Total War.
pub const ENGAGEMENTS: usize = 3;
/// `BRDRP` (its fourth, the holy war only a computer empire sets, reads
/// Total War too; the last is for an empire not met).
const BORDER_POLICIES: [&str; 5] = [
    "Quiet Front",
    "Defensive Front",
    "Total War",
    "Total War",
    "Unknown Opponent",
];

/// The player's Rules of Engagement with `them`: the last order given this
/// turn, else what stands. `None` about itself.
pub fn engagement(
    state: &GameState,
    me: EmpireId,
    them: EmpireId,
    queued: &[Command],
) -> Option<u8> {
    let side = state.diplomacy.relation(me, them)?.side(me)?;
    let ordered = queued.iter().rev().find_map(|c| match c {
        Command::SetBorderPolicy { empire, policy } if *empire == them => Some(*policy),
        _ => None,
    });
    Some(ordered.unwrap_or(side.border_policy))
}

/// The Rules of Engagement drop-down's lines.
pub fn engagement_lines(names: &Names) -> Vec<String> {
    (0..ENGAGEMENTS)
        .map(|n| listed(names, "BRDRP", n, &BORDER_POLICIES))
        .collect()
}

/// An empire's place in the newest power snapshot (`0x6ba1b0`).
fn power_rank(state: &GameState, id: EmpireId) -> Option<u8> {
    let i = id.0 as usize;
    state.events.history.last()?.ranks.get(i).copied()
}

/// The victory screen's HISTORY and STATUS tabs (its OVERVIEW is the
/// screen's own `EmOvrRct`), where they go, and the STATUS tab's parts.
pub const VICTORY_TABS: [&str; 2] = [
    "Victory_Powergraph_Panel",
    "Victory_VictoryConditions_Panel",
];
pub const VICTORY_OVERVIEW: &str = "Victory_EmpireOverview_Panel";
pub const VICTORY_TAB_AT: &str = "VcDstRct";
pub const VICTORY_OVERVIEW_RECT: &str = "EmOvrRct";
pub const EXPEDITION_BOX: &str = "SetAntER";
pub const DEPLOY_EXPEDITION: &str = "DployExR";
/// The template of an expedition's line on the STATUS tab, and its rect.
pub const EXPEDITION_LINE: (&str, &str) = ("Victory_AntaranExpeditionStatus_Template", "TFStatsR");
/// How high a line of the expeditions' table is, and where its words start.
pub const EXPEDITION_STEP: f32 = 18.0;
pub const EXPEDITION_WORDS: f32 = 100.0;

/// `FLSZE`: the sizes of expedition the drop-down offers.
const FLEET_SIZES: [&str; 6] = [
    "Detachment",
    "Squadron",
    "Flotilla",
    "Wave",
    "Pack",
    "Armada",
];

/// The expedition drop-down's lines.
pub fn expedition_sizes(names: &Names) -> Vec<String> {
    (0..FLEET_SIZES.len())
        .map(|n| listed(names, "FLSZE", n, &FLEET_SIZES))
        .collect()
}

/// The expeditions' table (`0x45ea10`): each phase's rect with a line for
/// each of the player's expeditions in it. They are numbered in the order
/// they were sent, over all the phases. A line tells the ships left, or
/// in the archeology phase what it has found.
pub fn expedition_rows(
    state: &GameState,
    names: &Names,
    me: EmpireId,
) -> [(&'static str, Vec<String>); 4] {
    use moo3_sim::antarans::phase;
    let mut rows = [
        ("OutbondR", Vec::new()),
        ("DstinatR", Vec::new()),
        ("ArcheolR", Vec::new()),
        ("InbondR", Vec::new()),
    ];
    let mine = state.antarans.expeditions.iter().filter(|x| x.empire == me);
    for (i, x) in mine.enumerate() {
        let (row, count, keys) = if x.phase == phase::ARCHEOLOGY {
            let one = "Antaran Expedition %taskForceNum%: 1 partial discovery";
            let more = "Antaran Expedition %taskForceNum%: %numDiscoveries% partial discoveries";
            let keys = [("VCNDISCV", one), ("VCNEXDSC", more)];
            (2, i64::from(x.finds), keys)
        } else {
            let ships = state
                .fleets
                .ships
                .iter()
                .filter(|s| s.task_force == Some(x.task_force) && !s.gone)
                .count();
            let one = "Antaran Task Force %taskForceNum%: 1 ship remaining";
            let more = "Antaran Task Force %taskForceNum%: %shipsRemaining% ships remaining";
            let row = match x.phase {
                phase::TRAVEL => 0,
                phase::DESTINATION => 1,
                _ => 3,
            };
            (row, ships as i64, [("VCNTFLFT", one), ("VCNTFREM", more)])
        };
        let (key, or) = keys[usize::from(count != 1)];
        let count = count.to_string();
        rows[row].1.push(
            worded(names, key, or)
                .replace("%taskForceNum%", &(i + 1).to_string())
                .replace("%shipsRemaining%", &count)
                .replace("%numDiscoveries%", &count),
        );
    }
    rows
}

/// How far the player is with Antaran X `k` (`AXSTA`, `0x55b800`): only
/// once someone has taken it does the original look, and then at the
/// player's own project for its technology. Who else holds it is not told.
fn antaran_stage(state: &GameState, me: EmpireId, k: usize) -> usize {
    use moo3_sim::projects::state::{AVAILABLE, COMPLETE};
    if state.antarans.claimed.get(k) != Some(&true) {
        return 0;
    }
    let stage = || {
        let rules = &state.races.as_ref()?.research;
        let id = moo3_sim::antarans::tech_id(k);
        let app = rules.applications.iter().position(|a| a.id == id)?;
        match state.empire(me)?.tech.apps.get(app)?.project?.state {
            COMPLETE => Some(3),
            AVAILABLE => Some(2),
            _ => None,
        }
    };
    stage().unwrap_or(0)
}

/// What the STATUS tab shows (`0x45ea10`): the victory conditions, how far
/// the player is with each Antaran X, the size of expedition picked, and
/// the expeditions' table, whose lines [`expedition_rows`] gives.
pub fn victory_status(
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    size: usize,
) -> ScreenContent {
    let mut c = ScreenContent::default();
    let Some(me) = shown_empire(state, player) else {
        return c;
    };
    let t = &mut c.view.texts;
    // Every other civilization, the New Orions too.
    let others = state.empires.iter().filter(|e| e.alive && e.id != me);
    t.insert("CivsLftR".into(), others.count().to_string());
    // None while an election is under way.
    let share = state.senate.last_share(me);
    let share = share.map_or_else(|| "-".into(), |s| format!("{}%", s.max(0)));
    t.insert("VotePctR".into(), share);
    let newest = state.events.history.last();
    let score = newest.and_then(|h| h.power.get(me.0 as usize));
    let score = score.map_or_else(|| "-".into(), |p| p.trunc().to_string());
    t.insert("VctScreR".into(), score);
    let place = power_rank(state, me).map_or_else(|| "-".into(), |r| r.to_string());
    t.insert("VictPosR".into(), place);
    const STAGES: [&str; 4] = [
        "Not Discovered",
        "Discovered",
        "Researching",
        "Institutionalized",
    ];
    for k in 0..moo3_sim::antarans::ARTIFACTS {
        let stage = antaran_stage(state, me, k);
        let words = listed(names, "AXSTA", stage, &STAGES);
        c.view.texts.insert(format!("AntrnX{k}R#2"), words);
        if stage == 3 {
            // Known: it goes by its technology's name, and the layout's
            // words on what it does come up.
            let id = moo3_sim::antarans::tech_id(k);
            if let Some(name) = names.techs.get(&id) {
                c.view.texts.insert(format!("AntrnX{k}R"), name.clone());
            }
        } else {
            c.view.texts.insert(format!("AntrnX{k}R#3"), String::new());
        }
    }
    let picked = listed(names, "FLSZE", size, &FLEET_SIZES);
    c.view.texts.insert(EXPEDITION_BOX.into(), picked);
    // The table's first column is ACTIVITY in the original, and only the
    // phases with an expedition in them have a row, as high as its lines;
    // the rows below move with it.
    c.view.texts.insert("Header1".into(), "ACTIVITY".into());
    let mut y = 0.0;
    for (i, (rect, lines)) in expedition_rows(state, names, me).into_iter().enumerate() {
        if lines.is_empty() {
            c.view.hide.push(rect.into());
            continue;
        }
        let high = lines.len() as f32 * EXPEDITION_STEP;
        let laid = i as f32 * EXPEDITION_STEP;
        c.view.shift.insert(rect.into(), [0.0, y - laid]);
        c.view.sizes.insert(rect.into(), [390.0, high]);
        y += high;
    }
    c
}

/// The box the expeditions' table scrolls in, its bar with it.
pub const EXPEDITION_LIST: &str = "AnExpRct";
const EXPEDITION_PHASES: [&str; 4] = ["OutbondR", "DstinatR", "ArcheolR", "InbondR"];

/// How the expeditions' table that [`victory_status`] gives fits its box.
pub fn expedition_fit(layout: &moo3_data::layout::Layout, view: &View) -> Fit {
    let rows = EXPEDITION_PHASES.iter().filter_map(|r| view.sizes.get(*r));
    Fit::in_layout(layout, EXPEDITION_LIST, rows.map(|s| s[1]).sum())
}

/// Scrolls the expeditions' table to where its bar is.
pub fn scroll_expeditions(layout: &moo3_data::layout::Layout, bar: Bar, view: &mut View) {
    let fit = expedition_fit(layout, view);
    let above = bar.above(fit);
    for row in EXPEDITION_PHASES {
        if let Some(shift) = view.shift.get_mut(row) {
            shift[1] -= above;
        }
    }
    bar.show(layout, EXPEDITION_LIST, fit, view);
}

/// The table's rows, cut at its box, and `view` without them: the words
/// and lines of a layout are not cut by the box around them.
pub fn expedition_pieces(
    layout: &moo3_data::layout::Layout,
    at: [f32; 2],
    view: &View,
    paint: &mut dyn crate::screen::Painter,
) -> (View, Vec<crate::image::Placed>) {
    let mut rest = view.clone();
    rest.hide.extend(EXPEDITION_PHASES.map(String::from));
    let areas = crate::screen::areas(layout, at, view);
    let Some(list) = areas.iter().find(|a| a.name == EXPEDITION_LIST) else {
        return (rest, Vec::new());
    };
    let shown = EXPEDITION_PHASES
        .iter()
        .filter(|r| view.sizes.contains_key(**r));
    let rows = shown.flat_map(|r| crate::screen::lay_out_rect(layout, r, at, view, paint));
    let rows = crate::scroll_bar::within(rows.collect(), list);
    (rest, rows)
}

/// What the HISTORY graph plots (`HISTR`, picked in `GraphByR`).
pub const HISTORY_BY: [&str; 4] = ["Planets", "Technology Level", "Population Count", "Score"];
/// Pixels per unit of each (`0x8fb9d0` on), before the Y scale.
const GRAPH_UNIT: [f32; 4] = [3.0, 9.0, 0.02, 0.0005];
/// The Y axis's numbers go up by this much (`0x8fb9ec` on).
const GRAPH_STEP: [f32; 4] = [25.0, 10.0, 5000.0, 500_000.0];
/// Pixels a turn along the X axis, and turns between its numbers.
pub const GRAPH_TURN: f32 = 5.0;
const GRAPH_TURNS_NUMBERED: u32 = 50;
/// The graph's rect (`PwGrfRct`), the Y scale's arrows,
/// the Show Grid box and the turn arrows.
pub const GRAPH_RECT: &str = "PwGrfRct";
/// The thumbs' hooks of its two bars: along its foot, down its side.
pub const GRAPH_THUMBS: [&str; 2] = ["PwGrfThm", "PwGrfTh2"];
pub const Y_SCALE_DOWN: &str = "DecYAxsR";
pub const Y_SCALE_UP: &str = "IncYAxsR";
pub const SHOW_GRID: &str = "DspGridR";
pub const TURN_BACK: &str = "2PrvTrnR";
pub const TURN_ON: &str = "2NxtTrnR";
pub const GRAPH_BY: &str = "GraphByR";

/// What the end game screen's HISTORY box has done since it opened. The
/// original fills the panel before it is on the screen, and what it looks
/// for by name from the screen's root is not found then: the graph stands at
/// its top left whatever its bars say, the line of the turn at the left
/// edge, and nothing is numbered. Each comes right as something sets it
/// again, but the turns are never numbered (`0x4b93c0`, seen).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EndBox {
    /// The graph follows its bar along the foot, and the one down its side.
    pub follows: [bool; 2],
    /// The X axis has its numbers and their lines: in 1.3 only.
    pub turns: bool,
    /// The Y axis has its numbers and their lines.
    pub rows: bool,
    /// The line stands at the turn shown.
    pub line: bool,
}

impl EndBox {
    /// As Victory's own tab is from the start: 1.3's.
    const WHOLE: EndBox = EndBox {
        follows: [true; 2],
        turns: true,
        rows: true,
        line: true,
    };
}

/// How the player has set the HISTORY tab: what it graphs, the turn its
/// data box shows (`0x95864c`), the Y scale (`0x8fb5c8`, 0.01 to 6), the
/// grid (`0x8fb5cc`, on at first) and the empires taken off the graph. All
/// but the last stay from one game to the next, as the original's do.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryView {
    pub by: usize,
    /// None before Victory was ever opened: this turn, but the first on the
    /// end game screen.
    pub turn: Option<u32>,
    pub scale: f32,
    pub grid: bool,
    pub hidden: Vec<Shown>,
    /// Where the list's bar is.
    pub list: Bar,
    /// The end game screen's box, which shows every empire, met or not
    /// (`0x958654`).
    pub end: Option<EndBox>,
    /// The graph's bar along its foot and the one down its side.
    pub across: Across,
    pub down: Bar,
    /// The game is 1.3's: this turn is on the graph, its bar goes evenly and
    /// the end game screen's box opens whole.
    pub newer: bool,
}

/// An empire on the HISTORY tab: one of the game's, or a dead one whose
/// slot another took ([`moo3_sim::events::Events::fallen`]), by its place
/// there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Empire(EmpireId),
    Fallen(usize),
}

impl Shown {
    /// Its slot, and which snapshots are its own.
    fn span(self, state: &GameState) -> Option<(EmpireId, std::ops::Range<usize>)> {
        match self {
            Self::Empire(e) => Some((e, state.events.since(e)..usize::MAX)),
            Self::Fallen(i) => {
                let f = state.events.fallen.get(i)?;
                Some((f.empire, f.from..f.until))
            }
        }
    }

    /// Its name, race, flag and colour.
    fn looks(self, state: &GameState) -> Option<(&str, u8, u8, [u8; 3])> {
        let rgb =
            |c: [f32; 4]| [c[0], c[1], c[2]].map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8);
        match self {
            Self::Empire(id) => {
                let e = state.empire(id)?;
                let c = crate::scene::empire_color(state, id);
                Some((&e.name, e.race, e.flag, rgb(c)))
            }
            Self::Fallen(i) => {
                let f = state.events.fallen.get(i)?;
                let c = crate::scene::colour_of(Some(f.colour), f.empire);
                Some((&f.name, f.race, f.flag, rgb(c)))
            }
        }
    }
}

impl Default for HistoryView {
    fn default() -> Self {
        Self {
            by: 0,
            turn: None,
            scale: 1.0,
            grid: true,
            hidden: Vec::new(),
            list: Bar::default(),
            end: None,
            across: Across::END,
            down: Bar::END,
            newer: false,
        }
    }
}

impl HistoryView {
    /// The HISTORY tab opens (`0x460d60`): its panel is made anew, every
    /// empire on the graph, which shows its newest turns and its foot. What
    /// is graphed, the turn, the scale and the grid stay.
    pub fn opens(&mut self) {
        self.end = self.end.map(|_| match self.newer {
            true => EndBox::WHOLE,
            false => EndBox::default(),
        });
        self.hidden.clear();
        self.list = Bar::default();
        self.across = Across::END;
        self.down = Bar::END;
    }

    /// Every empire is shown, met or not.
    pub fn all(&self) -> bool {
        self.end.is_some()
    }

    /// The empire whose turn data shows, `picked` or none yet: the viewer
    /// `me`, but the New Orions (slot 0, `0x958650`) on the end game screen.
    pub fn analysed(&self, picked: Option<Shown>, me: EmpireId) -> Shown {
        picked.unwrap_or(Shown::Empire(if self.all() { EmpireId(0) } else { me }))
    }

    /// What is graphed. The graph is made again (`0x460370`).
    pub fn graph_by(&mut self, by: usize) {
        self.by = by;
        self.graph_anew();
    }

    /// The graph is made again (`0x45f4c0`): it goes back to its foot, and
    /// its Y axis is numbered.
    fn graph_anew(&mut self) {
        self.down = Bar::END;
        if let Some(end) = &mut self.end {
            end.follows[1] = true;
            end.rows = true;
        }
    }

    /// The bar along the graph's foot (0) or down its side was moved.
    fn follow(&mut self, bar: usize) {
        if let Some(end) = &mut self.end {
            end.follows[bar] = true;
        }
    }

    /// A press `x` along the bar at the graph's foot. One that only takes
    /// hold of the thumb does not move the graph yet.
    pub fn press_across(&mut self, x: f32, fit: Fit) {
        self.across = self.across.press(x, fit);
        if self.newer {
            self.across = self.across.even();
        }
        if !fit.fits() && !only_held() {
            self.follow(0);
        }
    }

    /// A press `y` down the bar at the graph's side.
    pub fn press_down(&mut self, y: f32, fit: Fit) {
        self.down = self.down.press(y, fit);
        if !fit.fits() && !only_held() {
            self.follow(1);
        }
    }

    /// The wheel turned `by` presses of an arrow over the graph.
    pub fn wheel(&mut self, by: isize, down: Fit) {
        self.down = self.down.step(by, down);
        if !down.fits() {
            self.follow(1);
        }
    }

    /// The turn data is filled again (`0x4603d0`), its line at its turn.
    pub fn fill_turn_data(&mut self) {
        if let Some(end) = &mut self.end {
            end.line = true;
        }
    }

    /// How far a graph of `size` is scrolled in its rect.
    pub fn scrolled(&self, size: [f32; 2], rect: [f32; 2]) -> [f32; 2] {
        let [x, y] = graph_fits(size, rect);
        let follows = self.end.map_or([true; 2], |end| end.follows);
        let at = [self.across.past(x), self.down.above(y)];
        std::array::from_fn(|i| if follows[i] { at[i] } else { 0.0 })
    }

    /// How many turns wide the graph is.
    fn turns_wide(&self, state: &GameState) -> u32 {
        state.turn + 1 + u32::from(self.newer)
    }

    /// A press at `x` in the rect of the graph (`TurnLneB`, `0x460a70`): the
    /// turn under it, five pixels each, rounded down. Right of the last turn
    /// there is no graph to press, so this turn itself cannot be picked but in
    /// 1.3, whose graph goes a turn further.
    pub fn pick_turn(&mut self, state: &GameState, x: f32, size: [f32; 2], rect: [f32; 2]) {
        let x = (x + self.scrolled(size, rect)[0]).floor();
        if x >= 0.0 && x < self.turns_wide(state) as f32 * GRAPH_TURN {
            self.turn = Some(((x / GRAPH_TURN) as u32).max(1));
            self.fill_turn_data();
        }
    }

    /// The list of `rows` empires after `by` presses of its arrow.
    pub fn scroll(&mut self, rows: usize, by: isize) {
        self.list = self.list.step(by, history_fit(rows));
    }

    /// The turn the data box shows, 1 to this one. None was ever set before
    /// Victory was opened, which leaves the end game screen the first.
    pub fn shown_turn(&self, state: &GameState) -> u32 {
        let now = state.turn + 1;
        let first = if self.all() && !self.newer { 1 } else { now };
        self.turn.unwrap_or(first).clamp(1, now)
    }

    /// A turn arrow (`0x460860`): one turn, ten with Shift, the first or
    /// the last with Ctrl.
    pub fn step_turn(&mut self, state: &GameState, back: bool, shift: bool, ctrl: bool) {
        let now = state.turn + 1;
        let t = self.shown_turn(state);
        let t = match (ctrl, back) {
            (true, true) => 1,
            (true, false) => now,
            (false, _) => {
                let by = if shift { 10 } else { 1 };
                if back {
                    t.saturating_sub(by)
                } else {
                    t + by
                }
            }
        };
        self.turn = Some(t.clamp(1, now));
        self.fill_turn_data();
    }

    /// A Y scale arrow (`0x460af0`): 0.01, 0.1 with Shift, 1 with Ctrl,
    /// back to 1 with both; kept from 0.01 to 6.
    /// The graph goes back to its foot, as it is made again (`0x45f4c0`).
    pub fn step_scale(&mut self, back: bool, shift: bool, ctrl: bool) {
        self.graph_anew();
        let sign = if back { -1.0 } else { 1.0 };
        if shift && ctrl {
            self.scale = 1.0;
            return;
        }
        let by = if shift {
            0.1
        } else if ctrl {
            1.0
        } else {
            0.01
        };
        self.scale = (self.scale + sign * by).clamp(0.01, 6.0);
    }
}

/// Whether the press now on its way only took hold of a bar's thumb.
fn only_held() -> bool {
    crate::thumb::held().is_some() && crate::thumb::dragged().is_none()
}

/// How the graph fits its rect across and down.
pub fn graph_fits(size: [f32; 2], rect: [f32; 2]) -> [Fit; 2] {
    let [across, down] = [0, 1].map(|i| Fit::new(rect[i], size[i]));
    [across, down.on_track(rect[1] - 28.0)]
}

/// An empire's figure in a snapshot of the power graph, as `by` reads it
/// (`0x6ba240`, `0x6ba220`, `0x6ba280`, `0x6ba1d0`).
fn graphed(turn: &moo3_sim::events::PowerTurn, id: usize, by: usize) -> f32 {
    match by {
        0 => turn.planets[id] as f32,
        1 => f32::from(turn.tech[id]),
        2 => turn.people[id].round() as f32,
        _ => turn.power[id].round() as f32,
    }
}

/// What the HISTORY tab shows for the analysed empire at the turn picked
/// (`0x4603d0`): its race, then from that turn's snapshot its planets
/// with their average region count, its fields' average level, its
/// people, its score and its place; "N/A" before the viewer met it.
pub fn victory_history(
    state: &GameState,
    viewer: EmpireId,
    them: Shown,
    names: &Names,
    h: &HistoryView,
) -> ScreenContent {
    let mut c = ScreenContent::default();
    c.view
        .hide
        .extend(["EmprsLst", "PowerGrf"].map(String::from));
    let t = &mut c.view.texts;
    let turn = h.shown_turn(state);
    t.insert("TurnNumR".into(), turn.to_string());
    t.insert(GRAPH_BY.into(), HISTORY_BY[h.by.min(3)].into());
    t.insert("YAxsMulR".into(), format!("{:2.2}", h.scale));
    c.view.checks.insert(SHOW_GRID.into(), h.grid);
    let who = them;
    let (Some((_, race, ..)), Some((them, own))) = (who.looks(state), who.span(state)) else {
        return c;
    };
    let race = match who {
        Shown::Empire(id) => crate::system_screen::empire_race(state, names, id),
        Shown::Fallen(_) => {
            let races = state.races.as_ref();
            races
                .and_then(|r| r.race(race))
                .map(|r| r.race.name.clone())
        }
    };
    let race = race.unwrap_or_else(|| "-".into());
    t.insert("EmpRaceR#2".into(), race);
    // The figures are the snapshot after the turn's place (`0x6b9d90`,
    // turn + 1), whether they were met that of the turn itself (`0x6b9e50`).
    let id = them.0 as usize;
    let history = &state.events.history;
    let turn = turn as usize;
    let met = history
        .get(turn - 1)
        .is_some_and(|s| own.contains(&(turn - 1)) && (h.all() || met_by(s, viewer, them)));
    let snap = history
        .get(turn)
        .filter(|_| met && own.contains(&turn) && id < moo3_sim::events::SLOTS);
    let rows = [
        "PlntCntR#2",
        "AvgTechR#2",
        "PopuCntR#2",
        "PwrGScrR#2",
        "PwrGRnkR#2",
    ];
    match snap {
        Some(s) => {
            let words = [
                format!("{} ({})", s.planets[id], s.regions[id]),
                s.tech[id].to_string(),
                s.people[id].round().to_string(),
                s.power[id].round().to_string(),
                s.ranks[id].to_string(),
            ];
            for (k, w) in rows.into_iter().zip(words) {
                t.insert(k.into(), w);
            }
        }
        None => {
            for k in rows {
                t.insert(k.into(), "N/A".into());
            }
        }
    }
    c
}

/// Had `viewer` met `them` by that snapshot? (Itself always.)
fn met_by(s: &moo3_sim::events::PowerTurn, viewer: EmpireId, them: EmpireId) -> bool {
    viewer == them
        || s.met
            .get(viewer.0 as usize)
            .is_some_and(|m| them.0 < 32 && m & (1 << them.0) != 0)
}

/// The HISTORY graph (`0x45f4c0`), in its own pixels: `size` is the whole
/// graph (five pixels a turn across; as high as its highest point and 25
/// more, and no less than the rect it scrolls in), each line its
/// empire's colour and points (y down from the top), the X axis's numbers
/// every 50 turns and the Y axis's at its step, each with a grid line.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HistoryGraph {
    pub size: [f32; 2],
    pub lines: Vec<([u8; 3], Vec<[f32; 2]>)>,
    pub columns: Vec<(f32, String)>,
    pub rows: Vec<(f32, String)>,
    /// Where the turn the data box shows is (`TurnLine`).
    pub turn_x: f32,
}

pub fn history_graph(
    state: &GameState,
    viewer: EmpireId,
    h: &HistoryView,
    rect: [f32; 2],
) -> HistoryGraph {
    let by = h.by.min(3);
    let unit = GRAPH_UNIT[by] * h.scale;
    let now = state.turn + 1;
    let mut g = HistoryGraph {
        turn_x: match h.end {
            Some(EndBox { line: false, .. }) => 0.0,
            _ => h.shown_turn(state) as f32 * GRAPH_TURN,
        },
        ..Default::default()
    };
    let mut top = 0.0f32;
    let mut points: Vec<([u8; 3], Vec<[f32; 2]>)> = Vec::new();
    for who in history_list(state, viewer, h.all()) {
        let (Some((them, own)), Some((.., colour))) = (who.span(state), who.looks(state)) else {
            continue;
        };
        let id = them.0 as usize;
        if id >= moo3_sim::events::SLOTS {
            continue;
        }
        let mut line = Vec::new();
        for (k, pair) in state.events.history.windows(2).enumerate() {
            // A turn's figures are the snapshot after its own, as the data
            // box's are ([`victory_history`]): the graph starts at the
            // second one.
            let ([s, figures], turn) = (pair, k as u32 + 1) else {
                continue;
            };
            let held = own.contains(&k) && own.contains(&(k + 1));
            if turn > now || !held || !(h.all() || met_by(s, viewer, them)) {
                continue;
            }
            // Cut to a pixel, not rounded.
            let y = (graphed(figures, id, by) * unit).trunc();
            if line.is_empty() {
                let x = if turn == 1 {
                    0.0
                } else {
                    turn as f32 * GRAPH_TURN
                };
                line.push([x, y]);
            }
            line.push([turn as f32 * GRAPH_TURN, y]);
            top = top.max(y);
        }
        // One taken off the graph still counts for its height (`0x45f310`
        // only hides its line).
        if !line.is_empty() && !h.hidden.contains(&who) {
            points.push((colour, line));
        }
    }
    let height = (top + 25.0).max(rect[1]);
    g.size = [
        (h.turns_wide(state) as f32 * GRAPH_TURN).max(rect[0]),
        height,
    ];
    g.lines = points
        .into_iter()
        .map(|(c, l)| (c, l.into_iter().map(|[x, y]| [x, height - y]).collect()))
        .collect();
    let mut n = GRAPH_TURNS_NUMBERED;
    // Only the turns there have been, however wide the rect.
    while n <= now && h.end.is_none_or(|end| end.turns) {
        g.columns.push((n as f32 * GRAPH_TURN, n.to_string()));
        n += GRAPH_TURNS_NUMBERED;
    }
    let spacing = GRAPH_STEP[by] * unit;
    let count = match h.end {
        Some(EndBox { rows: false, .. }) => 0,
        _ => ((top + 25.0) / spacing).trunc() as i64,
    };
    for k in 1..=count {
        let value = GRAPH_STEP[by] * k as f32;
        g.rows
            .push((height - (k as f32 * spacing).trunc(), format!("{value}")));
    }
    g
}

/// The pixels of the graph's line from `a` to `b`, whole ones as the
/// original draws them: for each column its x, and the first and last row.
/// A column runs from the line's height at its left edge to that at its right
/// one, so the steps hang together. The column of `b` is the next line's.
pub fn graph_steps(a: [f32; 2], b: [f32; 2]) -> Vec<[f32; 3]> {
    let [x, y] = a.map(|v| v as i64);
    let (wide, down) = (b[0] as i64 - x, b[1] as i64 - y);
    (0..wide)
        .map(|i| {
            let from = y + (down * i).div_euclid(wide);
            let to = if down > 0 {
                y + (down * (i + 1) - 1).div_euclid(wide)
            } else {
                y + (down * (i + 1)).div_euclid(wide)
            };
            [x + i, from.min(to), from.max(to)].map(|v| v as f32)
        })
        .collect()
}

/// Draws an empire's line of the graph, scrolled by `off`, in a window `k`
/// times the original's size: whole pixels, not smoothed, so that a later
/// empire's line hides an earlier's rather than mixing with it. A column goes
/// from its own edge to the next one's, each rounded, so that none is left
/// out where the scale is no whole number; the line is as thick all along.
pub fn draw_graph_line(
    canvas: &mut crate::battle_canvas::Canvas,
    line: &[[f32; 2]],
    off: [f32; 2],
    k: f32,
    colour: [f32; 3],
) {
    let across = |x: f32| ((x - off[0]) * k).round();
    let down = |y: f32| ((y - off[1]) * k).round();
    let thick = k.round().max(1.0);
    for w in line.windows(2) {
        for [x, top, bottom] in graph_steps(w[0], w[1]) {
            let at = [across(x), down(top)];
            let wide = (across(x + 1.0) - at[0]).max(1.0);
            // A fall ends a row over where the next stretch starts, and
            // reaches down to it, so that their corners touch.
            let foot = (down(bottom) + thick).max(down(w[1][1].min(bottom + 1.0)));
            let high = foot - at[1];
            canvas.fill(at, [wide, high], colour);
        }
    }
}

/// The HISTORY tab's list of empires (`EmprsLst`, rows of `EmprsTmp`, 25
/// high): each empire with its box to graph it (ticked) and its flag in
/// its colour. The picked one is lit.
pub const HISTORY_LIST: &str = "EmprsRct";
pub const HISTORY_ROW: &str = "EmprsTmp";
pub const HISTORY_ROW_STEP: f32 = 25.0;
/// How high its box is.
const HISTORY_ROOM: f32 = 150.0;

/// How the list of `rows` empires fits its box.
pub fn history_fit(rows: usize) -> Fit {
    Fit::even(rows, HISTORY_ROW_STEP, HISTORY_ROOM).on_track(121.0)
}

/// The HISTORY tab's empires (`0x45f4c0`): the power graph's own list, in
/// the order they came into the game (at the start in empire order, then
/// each that broke away), those the viewer has ever met and itself. One
/// it has lost contact with stays, and so does a dead one whose slot
/// another took.
pub fn history_empires(state: &GameState, viewer: EmpireId) -> Vec<Shown> {
    history_list(state, viewer, false)
}

/// The same, or with `all` every empire there has been: the end game
/// screen's list.
pub fn history_list(state: &GameState, viewer: EmpireId, all: bool) -> Vec<Shown> {
    let history = &state.events.history;
    let fallen = (0..state.events.fallen.len()).map(Shown::Fallen);
    let living = state.empires.iter().map(|e| Shown::Empire(e.id));
    let mut out: Vec<(usize, EmpireId, Shown)> = fallen
        .chain(living)
        .filter_map(|who| {
            let (id, own) = who.span(state)?;
            let mut turns = (own.start..own.end.min(history.len())).map(|k| (k, &history[k]));
            let met = all || turns.clone().any(|(_, s)| met_by(s, viewer, id));
            if who != Shown::Empire(viewer) && !met {
                return None;
            }
            let held = |s: &moo3_sim::events::PowerTurn| {
                s.planets.get(id.0 as usize).is_some_and(|p| *p > 0)
            };
            let first = turns.find(|(_, s)| held(s)).map(|(k, _)| k);
            Some((first.unwrap_or(history.len()), id, who))
        })
        .collect();
    out.sort_by_key(|(first, id, _)| (*first, *id));
    out.into_iter().map(|(.., who)| who).collect()
}

/// A row of the HISTORY tab's list.
pub fn history_row(state: &GameState, who: Shown, picked: bool) -> View {
    let mut v = View::default();
    let Some((name, _, flag, colour)) = who.looks(state) else {
        return v;
    };
    v.texts.insert(HISTORY_ROW.into(), name.to_owned());
    v.checks.insert("IncEmprR".into(), true);
    v.pictures
        .insert("EmprFlgR".into(), format!("pflag{flag:02}_g"));
    v.tints.insert("EmprFlgR".into(), colour);
    if !picked {
        v.tints
            .insert(format!("{HISTORY_ROW}/c4white_semi"), [0, 0, 0]);
        v.unlit.push(HISTORY_ROW.into());
    }
    v
}

/// The budget's Military-Political Economy choices (its radio's words),
/// by an empire's war footing.
pub const WAR_FOOTINGS: [&str; 5] = [
    "Peace & Prosperity",
    "Peace Through Strength",
    "Limited War",
    "Total War",
    "Holy War",
];

/// The victory overview (`0x45d2c0`): on the left the analysed empire, on
/// the right the viewer's own and its Rules of Engagement with the
/// analysed one, above them the ships each has in task forces. The lines
/// about the two of them read N/A when the viewer analyses itself.
fn victory_overview(
    state: &GameState,
    me: EmpireId,
    them: EmpireId,
    names: &Names,
    queued: &[Command],
    view: &mut View,
) {
    // The naval balance's two flags (`0x45e1bd`): each empire's
    // `pflagNN_cr` in its colour; the boxes' frames stay white.
    for (rect, id) in [("OursBBox", me), ("ThrsBBox", them)] {
        if let Some(e) = state.empire(id) {
            view.pictures
                .insert(rect.into(), format!("pflag{:02}_cr", e.flag));
            let c = crate::scene::empire_color(state, id);
            view.tints.insert(
                rect.into(),
                [c[0], c[1], c[2]].map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8),
            );
        }
    }
    let na = worded(names, "CMNNOTAP", "N/A");
    let rank = |id| power_rank(state, id).map_or_else(|| "-".into(), |r: u8| r.to_string());
    let mut texts: Vec<(&str, String)> = Vec::new();
    if let Some(t) = state.empire(them) {
        texts.push((ANALYSED_BOX, t.name.clone()));
        texts.push(("PwerGrfR@20,50#2", rank(them)));
        texts.push(("SpeciesR#2", species_word(state, names, them)));
        const SEATS: [&str; 4] = [
            "Not a Senate member",
            "Observing member",
            "Voting member",
            "Orions",
        ];
        let seat = usize::try_from(state.senate.seat(them) + 1).unwrap_or(0);
        texts.push(("OrSnStsR#2", listed(names, "OSMEM", seat, &SEATS)));
        // Savings show the surplus rate, a debt its own, in red.
        let rate = if t.treasury >= 0 {
            let r = moo3_sim::spending::empire_surplus_rate(t).to_f64();
            format!("{r:.2}%")
        } else {
            view.colours.insert("IntRateR#2".into(), DEBT);
            let r = moo3_sim::spending::empire_debt_rate(t).to_f64();
            format!("-{r:.2}%")
        };
        texts.push(("IntRateR#2", rate));
        // The player's own policies as last picked: the original does those
        // orders at once (`0x6faf70`), so this screen has them the same turn.
        let picked = if them == me { queued } else { &[] };
        let gov = usize::from(queued_government(picked, t.government));
        let gov = listed(names, "GVTYP", gov, &moo3_sim::government::NAMES);
        texts.push(("GovTypeR#2", gov));
        let footing = usize::from(budget_settings(t, picked).0);
        let footing = listed(names, "MECNP", footing, &WAR_FOOTINGS);
        texts.push(("M-PEconR#2", footing));
        let labour = usize::from(queued_labour(picked, t.no_labourers));
        let labour = listed(names, "SLAVE", labour, &["Allowed", "Disallowed"]);
        texts.push(("FLUPolcR#2", labour));
        texts.push(("HFOGLvlR#2", format!("{:.1}", t.heavy_foot.to_f64())));
        let (allies, enemies) = friends_and_foes(state, them);
        // The layout's three name texts share one place, so the first
        // carries them all, a line each under the label.
        for (rect, list) in [("StgAllsR#2", allies), ("WrtEnesR#2", enemies)] {
            let list = if list.is_empty() {
                worded(names, "CMNNONE2", "None")
            } else {
                list.join("/p")
            };
            texts.push((rect, list));
        }
    }
    texts.push(("PwerGrfR@16,45#2", rank(me)));
    let relation = state.diplomacy.relation(me, them);
    let sides = relation.and_then(|r| Some((r, r.side(me)?, r.side(them)?)));
    // The sheet's bars; without its rules, nothing to say.
    let bars = state.races.as_ref().map(|r| &r.diplomacy);
    if let Some((r, mine, theirs)) = sides {
        use moo3_sim::foreign_ai::band;
        let banded = |list: &str, bars: Option<&[i64]>, v: i32| {
            bars.map_or_else(|| "-".into(), |b| listed(names, list, band(b, v), &[]))
        };
        let relations = bars.map(|b| b.relation_bar.as_slice());
        texts.push(("CurrRelR#2", banded("RELBR", relations, r.relation)));
        const STANCES: [&str; 4] = ["Enforced Peace", "Treatied", "No War No Peace", "At War"];
        let stance = listed(names, "RELST", usize::from(r.stance.code()), &STANCES);
        texts.push(("CRelStaR#2", stance));
        let casus = bars.map(|b| b.casus_belli.as_slice());
        texts.push(("CsBlEmpR#2", banded("CASBL", casus, mine.casus_belli)));
        let toward = usize::from(theirs.border_policy);
        let toward = listed(names, "BRDRP", toward, &BORDER_POLICIES);
        texts.push(("RulsEngR#2", toward));
        // Ours: the drop-down has three; a fourth, which no player can
        // pick, reads as the third.
        let ours = engagement(state, me, them, queued).unwrap_or(1);
        let ours = usize::from(ours).min(ENGAGEMENTS - 1);
        let words = listed(names, "BRDRP", ours, &BORDER_POLICIES);
        texts.push((ENGAGEMENT_BOX, words));
        texts.push(("CrSetLst", listed(names, "BRDRD", ours, &["", "", ""])));
        // Its scroll bar shows only when the words do not all fit.
        view.scroll.insert("CrSetLst".into(), Bar::default());
    } else {
        for k in ["CurrRelR#2", "CRelStaR#2", "CsBlEmpR#2", "RulsEngR#2"] {
            texts.push((k, na.clone()));
        }
        // Nothing to set about itself: the box is greyed.
        view.buttons.insert(ENGAGEMENT_BOX.into(), 3);
        texts.push((ENGAGEMENT_BOX, String::new()));
        texts.push(("CrSetLst", String::new()));
        view.scroll.insert("CrSetLst".into(), Bar::default());
    }
    let unrest = moo3_sim::government::empire_unrest(&state.galaxy.systems, me);
    texts.push(("UnrestLR#2", format!("{:.1}", unrest.to_f64())));
    // The layout names the Heavy Foot line UnrestLR too.
    if let Some(e) = state.empire(me) {
        let foot = format!("{:.1}", e.heavy_foot.to_f64());
        texts.push(("UnrestLR@16,125#2", foot));
    }
    for (k, v) in texts {
        view.texts.insert(k.into(), v);
    }
    for (key, id) in [("Ours: %numShips%", me), ("Theirs: %numShips%", them)] {
        let ships = naval_forces(state, id).to_string();
        view.values.insert(key.into(), ships);
    }
}

/// The colour of a rate paid on a debt.
const DEBT: [u8; 3] = [255, 0, 0];

/// An empire's species family (`SPECS`): one of the eight a player may be
/// of an item of the list, any other the string of its number in three
/// hex digits (`SPECS013`, the New Orions' Elder Civilization).
fn species_word(state: &GameState, names: &Names, id: EmpireId) -> String {
    let race = || {
        let e = state.empire(id)?;
        Some(state.races.as_ref()?.race_for(id, e.race)?.race)
    };
    let Some(race) = race() else {
        return "-".into();
    };
    let listed = usize::try_from(race.species)
        .ok()
        .and_then(|n| crate::system_screen::list_word(names, "SPECS", n));
    let key = format!("SPECS{:03X}", race.species);
    listed
        .or_else(|| names.strings.get(&key).map(str::to_owned))
        .unwrap_or_else(|| race.name.clone())
        .trim()
        .to_owned()
}

/// An empire's strongest allies and worst enemies (`0x45d7e0`): of the six
/// first places of the power graph, those allied to it and those at war
/// with it, three of each at most, the strongest first. The original looks
/// for the first empire holding each place, so when two share a place the
/// later one is never named (docs/original-bugs.md); 1.3 names them all.
fn friends_and_foes(state: &GameState, them: EmpireId) -> (Vec<String>, Vec<String>) {
    use moo3_sim::diplomacy::{Stance, DEFENSIVE_ALLIANCE, FULL_ALLIANCE};
    let (mut allies, mut foes) = (Vec::new(), Vec::new());
    for place in 1..=6 {
        let holders = state.empires.iter();
        let holders = holders.filter(|e| power_rank(state, e.id) == Some(place));
        let most = match state.edition {
            moo3_sim::Edition::Original => 1,
            moo3_sim::Edition::V1_3 => usize::MAX,
        };
        for o in holders.take(most) {
            let Some(r) = state.diplomacy.relation(o.id, them) else {
                continue;
            };
            let treaty = r.treaty.as_ref().map(|t| t.kind);
            match (r.stance, treaty) {
                (Stance::Treaty, Some(DEFENSIVE_ALLIANCE | FULL_ALLIANCE)) => {
                    allies.push(o.name.clone());
                }
                (Stance::War, _) => foes.push(o.name.clone()),
                _ => {}
            }
        }
    }
    allies.truncate(3);
    foes.truncate(3);
    (allies, foes)
}

/// The races' picture codes, in the order of `moo3.exe`'s picture tables
/// (`pic_cyn_off` to `pic_ant_off` at `0x8f53b0`, `pic_mtx_cyn_sm` on at
/// `0x8f5a8c`): alphabetical, the Antarans last.
pub const RACE_CODES: [&str; 17] = [
    "cyn", "eol", "evo", "gre", "hum", "ims", "ith", "kla", "mek", "nom", "psi", "raa", "sak",
    "sil", "tac", "tri", "ant",
];

/// An empire's race picture code (`hum`): the first three letters of its
/// race's name in the rules (`HUMAN`, `TACHDI`). The New Orions' row is
/// `Elder Civilizations`, but their pictures are the Antarans'.
pub fn race_code(state: &GameState, id: EmpireId) -> Option<&'static str> {
    let e = state.empire(id)?;
    let race = &state.races.as_ref()?.race_for(id, e.race)?.race;
    code_of(race.species, &race.name)
}

fn code_of(species: i64, name: &str) -> Option<&'static str> {
    if species == moo3_sim::empire::ELDER_SPECIES {
        return Some("ant");
    }
    let low = name.to_ascii_lowercase();
    RACE_CODES.iter().copied().find(|c| low.starts_with(c))
}

/// The foreign office's relation kinds, by their place in the matrix
/// legend (`FoMtrxL0` to `L5`): Alliance, Non-Aggression Pact, Trade
/// Agreement, Diplomatic Channels, Enforced Peace, At War.
pub fn relation_level(r: &moo3_sim::diplomacy::Relation) -> usize {
    match stance_label(r) {
        "Alliance" => 0,
        "Non-Aggression Pact" => 1,
        "Trade Agreement" => 2,
        "Enforced Peace" => 4,
        "At War" => 5,
        _ => 3,
    }
}

/// The colour of each relation kind (`0x43bb50` fills the table at
/// `0x957b18` from the original's player colours 1, 2, 3 and 6, an orange,
/// and player colour 0). As cthis's screenshot of the FOREIGN MATRIX
/// shows them, in five bits a channel: green, blue, yellow, white, orange
/// (31, 14, 0) and red. (The port's own player colours are in another
/// order, so they are not looked up.)
pub fn relation_colour(level: usize) -> [u8; 3] {
    const FIVE: [[u8; 3]; 6] = [
        [0, 31, 0],
        [0, 0, 31],
        [31, 31, 0],
        [31, 31, 31],
        [31, 14, 0],
        [31, 0, 0],
    ];
    FIVE.get(level)
        .copied()
        .unwrap_or([31, 31, 31])
        .map(|v| (u16::from(v) * 255 / 31) as u8)
}

/// How the foreign office's legend names a relation (`0x42f1d0`): at war by
/// the stance or a declaration held; short of that and an enforced peace, by the agreements held, not by the stance,
/// which can say treaty (1) when none is.
pub fn stance_label(r: &moo3_sim::diplomacy::Relation) -> &'static str {
    use moo3_sim::diplomacy::{Stance, DEFENSIVE_ALLIANCE, FULL_ALLIANCE, NON_AGGRESSION_PACT};
    match (r.stance, r.treaty.as_ref().map(|t| t.kind)) {
        (Stance::War, _) => "At War",
        _ if r.war_declaration.is_some() => "At War",
        (Stance::EnforcedPeace, _) => "Enforced Peace",
        (_, Some(DEFENSIVE_ALLIANCE | FULL_ALLIANCE)) => "Alliance",
        (_, Some(NON_AGGRESSION_PACT)) => "Non-Aggression Pact",
        _ if !r.trade.is_empty() => "Trade Agreement",
        _ => "Diplomatic Channels",
    }
}

/// The foreign office matrix as it opens, the player in the middle.
fn foreign_office(state: &GameState, me: EmpireId, names: &Names, view: &mut View) {
    let game = crate::foreign_matrix::Game { state, names, me };
    crate::foreign_matrix::Matrix::default().fill(&game, view);
}

/// The finance ledger's figures for `empire` (`0x420b50`, `0x420c40`):
/// seven kinds of income and nine of expenses, by the lines of `BFINC`
/// and `BFEXP`. What the port does not have yet (the economy's robots,
/// scrapping) is 0. The four budget items count as this turn's orders leave
/// them: an order 60 sets its item's cost at once (`0x677af0`).
pub fn ledger(state: &GameState, empire: EmpireId, queued: &[Command]) -> ([i64; 7], [i64; 9]) {
    let Some(e) = state.empire(empire) else {
        return ([0; 7], [0; 9]);
    };
    let l = &e.ledger;
    let income = [
        l.taxes,
        e.trade_income.max(0),
        l.senate_trade,
        // Tribute received this turn (`+0x33c`).
        state.tribute_received(e),
        e.labour_income,
        0,
        l.planet_gifts,
    ];
    // Spy maintenance is the office's upkeep as it stands (office slot
    // 30, `0x689bf0`).
    let spies = match (&state.races, state.spies.office(empire)) {
        (Some(rules), Some(office)) => office
            .spies
            .iter()
            .flatten()
            .map(|s| moo3_sim::spies::upkeep(&rules.spies, office, s, e.heavy_foot))
            .sum(),
        _ => 0,
    };
    // A trade deficit plus item 7: the tribute paid this turn.
    let tribute = (-e.trade_income).max(0) + state.tribute_item(e);
    let interest = (-l.debt_interest).max(0);
    // The budget tab's items: military grants (1), additional research
    // (2), grants to planets (0) and unrest (3).
    let (_, items) = budget_items(state, e, queued);
    let item = |i: usize| items[i];
    let expenses = [
        // Military maintenance is item 9, the units' upkeep.
        e.maintenance,
        item(moo3_sim::empire::MILITARY_GRANTS),
        spies,
        item(moo3_sim::empire::ADDITIONAL_RESEARCH),
        item(moo3_sim::empire::GRANTS),
        item(moo3_sim::empire::UNREST),
        tribute,
        0,
        interest,
    ];
    (income, expenses)
}

/// One side of the ledger: a row a line, then the total. A line below 0
/// is left out but counts in the total, as the original does (`0x420d70`,
/// `0x420da0`). [`crate::ledger::rows`] draws it.
fn ledger_table(rect: &'static str, lines: &[String], figures: &[i64], total: &str) -> Table {
    let au = |n: i64| format!("{} AU", crate::amounts::grouped(n));
    let mut t = Table::new(rect, &[40, 720], &["", ""]);
    for (i, &v) in figures.iter().enumerate().filter(|(_, v)| **v >= 0) {
        let name = lines
            .get(i)
            .cloned()
            .unwrap_or_else(|| format!("{}", i + 1));
        t.rows.push(vec![name, au(v)]);
    }
    let sum: i64 = figures.iter().sum();
    t.rows.push(vec![total.to_owned(), au(sum)]);
    t
}

/// The finance screen's two ledgers and its four balances (`0x422b30`).
fn finance(
    state: &GameState,
    e: &moo3_sim::empire::Empire,
    names: &Names,
    queued: &[Command],
    c: &mut ScreenContent,
) {
    let (income, expenses) = ledger(state, e.id, queued);
    let total_in: i64 = income.iter().sum();
    let total_out: i64 = expenses.iter().sum();
    let start = e.ledger.start_treasury;
    let end = start + total_in - total_out;
    for (template, v) in [
        ("TREASURY BALANCE AT BEGINNING OF CYCLE:  %value% AU", start),
        ("TREASURY BALANCE AT END OF CYCLE:  %value% AU", end),
        ("NET SURPLUS/DEFICIT THIS CYCLE:  %value% AU", end - start),
        (
            "AVAILABLE BALANCE FOR THIS CYCLE:  %value% AU",
            start + total_in,
        ),
    ] {
        c.view
            .values
            .insert(template.into(), crate::amounts::grouped(v));
    }
    c.tables.push(ledger_table(
        crate::ledger::INCOME,
        &names.income_lines,
        &income,
        &names.totals[0],
    ));
    c.tables.push(ledger_table(
        crate::ledger::EXPENSES,
        &names.expense_lines,
        &expenses,
        &names.totals[1],
    ));
}

/// The planets `empire` owns, by star and orbit.
pub const PLANETS_SCREEN: &str = "Planets_Screen";
/// The planets screen's PRIMARY and SECONDARY sort boxes (drop-down
/// menus) and its list.
pub const PLANET_SORT_BOXES: [&str; 2] = ["plsSorRP", "plsSorRS"];
pub const PLANET_LIST: &str = "plsDSRct";
/// What both boxes list (the table at `0x904580`): each line's string
/// (`wsPlanetsScreen`), and its words without one.
pub const PLANET_SORTS: [(&str, &str); 17] = [
    ("PLSONONE", "None"),
    ("PLSONAMA", "Star Name"),
    ("PLSOTERA", "Terraform Zone"),
    ("PLSOSIZD", "Size"),
    ("PLSOGRAV", "Gravity"),
    ("PLSOBIOD", "Fertility"),
    ("PLSOMIND", "Minerals"),
    ("PLSOUNRE", "Unrest"),
    ("PLSOFOOP", "Food Production"),
    ("PLSOMINP", "Mineral Production"),
    ("PLSOINDU", "Industry"),
    ("PLSOTETU", "Test Tubes"),
    ("PLSOINCO", "Income"),
    ("PLSOPOPU", "Population"),
    ("PLSOSHCA", "Shipyard Capacity"),
    ("PLSORACE", "Race"),
    ("PLSOEMPI", "Empire"),
];

fn string_lines(names: &Names, lines: &[(&str, &str)]) -> Vec<String> {
    let word = |(key, or): &(&str, &str)| names.strings.get(key).unwrap_or(or).to_owned();
    lines.iter().map(word).collect()
}

/// The PRIMARY and SECONDARY boxes' lines.
pub fn planet_sort_words(names: &Names) -> Vec<String> {
    string_lines(names, &PLANET_SORTS)
}

/// The species VIEW BY lists after Dominant (`0x4cd4f0`): all but the
/// Elder Civilization and what follows it.
const VIEWED_SPECIES: i64 = 19;

/// The VIEW BY box's lines: Dominant, then each species.
pub fn planet_view_words(names: &Names) -> Vec<String> {
    let mut lines = string_lines(names, &[("PLSSVDOM", "Dominant")]);
    lines.extend((0..VIEWED_SPECIES).map(|s| species_name(names, s)));
    lines
}

/// The DETAILS box's lines, in the original's order (`0x4cd570`). A planet
/// not the viewer's always shows Special.
pub fn planet_detail_words(names: &Names) -> Vec<String> {
    let lines = [
        ("PLSSDEBQ", "Build Queue"),
        ("PLSSDESP", "Special"),
        ("PLSSDEEC", "Economic"),
        ("PLSSDECL", "Classification"),
        ("PLSSDEMI", "Military"),
    ];
    string_lines(names, &lines)
}

/// What the planets screen's boxes have picked for its list: lines of
/// [`PLANET_SORTS`] (primary, then secondary) and of
/// [`planet_view_words`], and a bit for each ticked filter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlanetPicks {
    pub sort: [usize; 2],
    pub view: usize,
    pub filters: u8,
}

/// The species VIEW BY's line `view` names; none for Dominant.
fn viewed_species(view: usize) -> Option<i64> {
    i64::try_from(view).ok()?.checked_sub(1).filter(|s| *s >= 0)
}

/// The species of `empire`'s own race.
fn own_species(state: &GameState, empire: EmpireId) -> Option<i64> {
    let e = state.empire(empire)?;
    let info = state.races.as_deref()?.race_for(e.id, e.race)?;
    Some(info.race.species)
}

/// The species a planet is shown for (`0x4c7ed0`): the one VIEW BY names;
/// under Dominant the one most of its people are, or the viewer's own
/// where nobody lives.
fn shown_species(
    state: &GameState,
    me: EmpireId,
    p: &moo3_sim::system::Planet,
    view: usize,
) -> Option<i64> {
    viewed_species(view)
        .or_else(|| crate::system_screen::dominant(state, p).map(|((species, _), _)| species))
        .or_else(|| own_species(state, me))
}

/// The species the Terraform Zone sort and the Similar Environment filter
/// go by: Dominant is the viewer's own there, whoever lives on the planet
/// (`0x4ce910` puts it in before either runs). In a game of version 1.3 they
/// go by the species the planet is shown for.
fn judged_species(
    state: &GameState,
    me: EmpireId,
    p: &moo3_sim::system::Planet,
    view: usize,
) -> Option<i64> {
    if state.edition.is_original() {
        viewed_species(view).or_else(|| own_species(state, me))
    } else {
        shown_species(state, me, p, view)
    }
}

/// What a planet is sorted on by line `by` of [`PLANET_SORTS`], lowest
/// first (`0x4cd940`). Star names run A to Z, and terraform zones,
/// races and empires up from the lowest number; every other figure runs
/// down from the largest. A planet not the viewer's own counts as -1 for
/// what only a colony has, so it comes after all that are; one with no
/// people comes last by race, and one nobody holds last by empire.
fn planet_sort_key(
    state: &GameState,
    me: EmpireId,
    (star, orbit): (usize, u8),
    by: usize,
    view: usize,
) -> (String, i64) {
    let Some(p) = planet_at(state, star, orbit) else {
        return Default::default();
    };
    let colony = |v: i64| if p.owner == Some(me) { -v } else { 1 };
    let (b, e) = (&p.body, &p.economy);
    let figure = match by {
        1 => {
            let name = state.galaxy.names.get(star).cloned();
            return (name.unwrap_or_default(), 0);
        }
        2 => judged_species(state, me, p, view)
            .and_then(|s| crate::system_screen::class_for(state, p, s))
            .map_or(0, i64::from),
        3 => -i64::from(b.size),
        4 => -i64::from(b.gravity),
        5 => shown_species(state, me, p, view)
            .and_then(|s| crate::system_screen::average_fertility(state, p, s))
            .map_or(0, |level| -(level as i64)),
        6 => -i64::from(b.minerals),
        7 => colony(moo3_sim::government::planet_unrest(&b.regions).round()),
        8 => colony(e.bio.round()),
        9 => colony(e.minerals.round()),
        10 => colony(e.industry.trunc()),
        11 => colony(e.research.trunc()),
        12 => colony(p.budget.income),
        13 => {
            let people = b.regions.iter().map(|r| r.population);
            -people.fold(moo3_core::Fixed::ZERO, |a, n| a + n).raw()
        }
        14 => colony(state.races.as_deref().map_or(0, |rules| {
            moo3_sim::planet_buildings::max_hull(&rules.research, p)
        })),
        15 => {
            let most = crate::system_screen::dominant(state, p);
            let ((species, race), _) = most.unwrap_or(((255, 255), 0.0));
            species * 256 + race
        }
        16 => p.owner.map_or(255, |o| i64::from(o.0)),
        _ => 0,
    };
    (String::new(), figure)
}

/// Which of the listed planets `spots` the planets screen asks who lives
/// there, with the lines `shown` in view (from, to): their regions then
/// remember their limits (`docs/reverse-engineering/population.md`, "The
/// cache"). A line of a planet with an owner always asks (`0x4ca400`), one of
/// a planet nobody owns only for Dominant (`0x4c7e40`). A first sort by race,
/// or by fertility for Dominant, asks every planet (`0x4cd940`).
pub fn planets_asked(
    state: &GameState,
    picks: PlanetPicks,
    spots: &[(usize, u8)],
    shown: std::ops::Range<usize>,
) -> Vec<(usize, u8)> {
    let dominant = viewed_species(picks.view).is_none();
    let all = picks.sort[0] == 15 || (picks.sort[0] == 5 && dominant);
    let owned = |&(star, orbit): &(usize, u8)| {
        planet_at(state, star, orbit).is_some_and(|p| p.owner.is_some())
    };
    let lines = spots.iter().enumerate();
    lines
        .filter(|(i, at)| all || (shown.contains(i) && (dominant || owned(at))))
        .map(|(_, at)| *at)
        .collect()
}

/// The planets screen: its list as `picks` filters and sorts it, the
/// boxes naming the sorts and the view, and each line's star.
pub fn planets_list(
    state: &GameState,
    empire: EmpireId,
    names: &Names,
    picks: PlanetPicks,
) -> (View, Table, Vec<(usize, u8)>) {
    let PlanetPicks {
        sort,
        view: by,
        filters,
    } = picks;
    let mut rows = known_planet_rows(state, empire);
    rows.retain(|r| planet_passes(state, empire, r, filters, by));
    // A stable sort, so ties keep the list's own order: the system's name,
    // then the orbit.
    rows.sort_by_cached_key(|r| {
        sort.map(|s| planet_sort_key(state, empire, (r.star, r.orbit), s, by))
    });
    let mut t = Table::new(
        PLANET_LIST,
        &[0, 210, 420, 540, 640, 740, 850],
        &PlanetRow::HEADINGS,
    );
    t.rows = rows.iter().map(|r| r.cells().to_vec()).collect();
    let mut view = View::default();
    for (k, rect) in PLANET_FILTERS.iter().enumerate() {
        view.checks.insert((*rect).into(), filters & (1 << k) != 0);
    }
    let sorts = planet_sort_words(names);
    for (k, s) in PLANET_SORT_BOXES.iter().zip(sort) {
        let name = sorts.get(s).cloned().unwrap_or_default();
        view.texts.insert((*k).into(), name);
    }
    let viewed = planet_view_words(names).get(by).cloned();
    view.texts
        .insert(PLANET_VIEW_BOX.into(), viewed.unwrap_or_default());
    (view, t, rows.iter().map(|r| (r.star, r.orbit)).collect())
}

/// The planets screen's DETAILS and VIEW BY boxes (drop-down menus).
pub const PLANET_DETAILS_BOX: &str = "plsShowR";
pub const PLANET_VIEW_BOX: &str = "plsSorRV";

/// The filter boxes under the planets list (each a check box whose label
/// is its child; a tick goes in the box), and their words. With
/// none ticked the list has every planet the empire knows of; each one
/// ticked keeps only the planets that pass it.
pub const PLANET_FILTERS: [&str; 8] = [
    "EUINRect@246,12/EUINRect@0,1",
    "EUINRect@246,12/EUINRect@0,30",
    "EUINRect@338,12/EUINRect@0,1",
    "EUINRect@338,12/EUINRect@0,30",
    "EUINRect@449,12/EUINRect@0,1",
    "EUINRect@449,12/EUINRect@0,30",
    "EUINRect@587,12/EUINRect@0,1",
    "EUINRect@587,12/EUINRect@0,30",
];
pub const PLANET_FILTER_NAMES: [&str; 8] = [
    "Revolt",
    "Unrest",
    "Uncontrolled",
    "Owned Planets",
    "No Enemy Presence",
    "Within Borders",
    "Similar Environment",
    "Blockaded",
];

/// Whether a planet's line passes the ticked filters. "Within Borders"
/// is a system where the empire is or one its systems enclose
/// ([`moo3_sim::settling::within_borders`]); "No Enemy Presence" one
/// where no other empire is, at war or not
/// ([`moo3_sim::settling::others_at`]). "Similar Environment" keeps
/// planets of climate class 0 to 3 (`0x4ce2c0`) for the species VIEW BY
/// names, or the empire's own. Revolt and Unrest are one test, as in the
/// original (`0x4ce5e2`): a worst region's state of 1 to 4, anyone's planet.
/// In a game of version 1.3 Revolt is state 4 and Unrest 1 to 3, as the
/// original's tests it never reaches have it (`0x4ce610`), and both ticked
/// keep either.
fn planet_passes(state: &GameState, me: EmpireId, r: &PlanetRow, filters: u8, view: usize) -> bool {
    let on = |k: u8| filters & (1 << k) != 0;
    let others_here = || {
        u32::try_from(r.star)
            .is_ok_and(|s| moo3_sim::settling::others_at(state, me, moo3_core::StarId(s)))
    };
    let within = || {
        u32::try_from(r.star)
            .is_ok_and(|s| moo3_sim::settling::within_borders(state, me, moo3_core::StarId(s)))
    };
    let similar = || {
        planet_at(state, r.star, r.orbit)
            .and_then(|p| Some((p, judged_species(state, me, p, view)?)))
            .and_then(|(p, species)| crate::system_screen::class_for(state, p, species))
            .is_some_and(|class| class <= 3)
    };
    // The planet as it is now, whatever the viewer's scan shows.
    let now = planet_at(state, r.star, r.orbit);
    let holder = now.and_then(|p| p.owner);
    let wanted = match (state.edition.is_original(), on(0), on(1)) {
        (false, true, false) => 4..=4,
        (false, false, true) => 1..=3,
        _ => 1..=4,
    };
    // Only a colony's turn sets the planet's state (`0x699630`).
    let unrest = || {
        now.filter(|p| p.owner.is_some())
            .map(|p| state.unrest_shown(p))
            .is_some_and(|worst| wanted.contains(&worst))
    };
    (!(on(0) || on(1)) || unrest())
        && (!on(2) || holder.is_none())
        && (!on(3) || holder == Some(me))
        && (!on(4) || !others_here())
        && (!on(5) || within())
        && (!on(6) || similar())
        && (!on(7)
            || r.owner == Some(me)
                && moo3_sim::blockade::blockaded(&state.galaxy.systems, r.star, me))
}

pub fn planet_at(state: &GameState, star: usize, orbit: u8) -> Option<&moo3_sim::system::Planet> {
    state
        .galaxy
        .systems
        .get(star)?
        .as_ref()?
        .planets
        .iter()
        .find(|p| p.orbit == orbit)
}

/// Every planet the empire knows of: its own, then those in the systems
/// it has explored. Others' planets show only their holder and people.
pub fn known_planet_rows(state: &GameState, empire: EmpireId) -> Vec<PlanetRow> {
    let mut out = planet_rows(state, empire);
    for (star, system) in state.galaxy.systems.iter().enumerate() {
        let Some(system) = system else { continue };
        let explored =
            u32::try_from(star).is_ok_and(|s| state.fog.is_explored(empire, moo3_core::StarId(s)));
        if !explored {
            continue;
        }
        for (index, p) in system.planets.iter().enumerate() {
            if p.owner == Some(empire) {
                continue;
            }
            // Who holds it as the empire last saw it.
            let owner = moo3_sim::fog::view(p, empire).surface.and_then(|s| s.owner);
            let controller = match owner {
                Some(id) => state.empire(id).map(|e| e.name.clone()).unwrap_or_default(),
                None => "Uncontrolled".into(),
            };
            out.push(PlanetRow {
                star,
                orbit: p.orbit,
                owner,
                controller,
                own: false,
                people: 0,
                unrest_state: 0,
                name: planet_name(state, star, index),
                population: "-".into(),
                food: 0,
                minerals: 0,
                industry: 0,
                unrest: "-",
            });
        }
    }
    // One list by the system's name, A to Z, then by the planet's place in
    // its system, the empire's own among the rest: the original's sort by
    // None (`0x4cd940`, whose last rule for every sort is this one).
    let system = |r: &PlanetRow| state.galaxy.names.get(r.star);
    out.sort_by_cached_key(|r| (system(r), r.star, r.orbit));
    out
}

/// The planets screen's order buttons (`PlsOrder`), by their words.
pub const PLANET_ORDERS: [&str; 3] = ["Send Colony Ship", "Send Outpost Ship", "Set Migration"];
/// Where each sits in `PlsOrder`: their rects share a name.
pub const PLANET_ORDER_RECTS: [&str; 3] = [
    "PlsOrder/EUINRect@1,0",
    "PlsOrder/EUINRect@168,0",
    "PlsOrder/EUINRect@336,0",
];

/// Whether button `button` of [`PLANET_ORDERS`] is active for a planet, or
/// grey (`0x4cd6c0`, `0x4cbe50`). It goes by the planet as it is now, not as
/// the viewer last saw it, and never by whether a ship is waiting:
/// - Send Colony Ship: no empire holds it (the Guardian, slot 32, is none);
/// - Send Outpost Ship: the same, and no outpost of the viewer's is there;
/// - Set Migration: [`GameState::may_target`] (`0x693a30`).
///
/// In 1.3 a planet whose holder the viewer does not know ([`crate::found`])
/// counts as free, so a grey button gives nobody away.
pub fn planet_order_active(
    state: &GameState,
    viewer: EmpireId,
    button: usize,
    (star, orbit): (usize, u8),
) -> bool {
    let Some(p) = planet_at(state, star, orbit) else {
        return false;
    };
    let free = p
        .owner
        .is_none_or(|o| o.0 >= moo3_sim::guardian::GUARDIAN.0)
        || !crate::found::planet(state, Some(viewer), p);
    match button {
        0 => free,
        1 => free && p.outpost_of() != Some(viewer),
        2 => {
            u32::try_from(star).is_ok_and(|s| state.may_target(moo3_core::StarId(s), orbit, viewer))
        }
        _ => false,
    }
}

/// The kinds of base on a planet, Missile, Beam and Fighter (planet slot
/// 373, `0x6a3790`): in its own buildings and those of its regions and their
/// areas, but for a region its owner does not hold or one in revolt.
fn planet_bases(state: &GameState, p: &moo3_sim::system::Planet) -> [bool; 3] {
    let Some(rules) = state.races.as_deref() else {
        return [false; 3];
    };
    let regions = p
        .body
        .regions
        .iter()
        .filter(|r| r.held_by(p.owner) && r.unrest_state < moo3_sim::government::REVOLT);
    let buildings: Vec<_> = regions
        .flat_map(|r| r.buildings.iter().chain(r.area_buildings.iter().flatten()))
        .chain(&p.buildings)
        .collect();
    ["MisBase", "FireBase", "FightBas"].map(|tag| {
        let tag = moo3_sim::modifiers::Tag::new(tag);
        buildings.iter().any(|&&b| {
            moo3_sim::planet_buildings::values(&rules.research, b)
                .iter()
                .any(|v| v.tag == tag)
        })
    })
}

/// How an order button shows for the picked planet (`0x4cbe50`): greyed
/// (`None`, see [`planet_order_active`]), or whether it is down: the planet
/// is picked for it ([`planet_picked_for`]).
pub fn planet_order_shows(
    state: &GameState,
    viewer: EmpireId,
    button: usize,
    (star, orbit): (usize, u8),
    queued: &[Command],
) -> Option<bool> {
    planet_order_active(state, viewer, button, (star, orbit)).then_some(())?;
    planet_picked_for(state, viewer, (star, orbit), queued)
        .get(button)
        .copied()
}

/// The order a planets screen button gives for the picked planet:
/// - Send Colony Ship and Send Outpost Ship put it on the empire's list of
///   colony or outpost targets (orders 66 and 69), or take it off (68 and
///   71): the military sends ships there each turn, once there are any
///   (`moo3_sim::targets`). None for a planet an empire holds;
/// - Set Migration makes it a migration target (order 36), or stops it
///   where it is one already.
pub fn planet_order(
    state: &GameState,
    viewer: EmpireId,
    button: usize,
    (star, orbit): (usize, u8),
    queued: &[Command],
) -> Option<Command> {
    // A greyed button does nothing.
    let down = planet_order_shows(state, viewer, button, (star, orbit), queued)?;
    let list = match button {
        0 => List::Colony,
        1 => List::Outpost,
        _ => {
            return Some(Command::SetMigrationTarget {
                star: moo3_core::StarId(u32::try_from(star).ok()?),
                orbit,
                on: !down,
            })
        }
    };
    Some(target_order(state, viewer, list, (star, orbit), queued))
}

/// The order that puts a planet on one of the viewer's lists of targets, or
/// takes it off.
pub fn target_order(
    state: &GameState,
    viewer: EmpireId,
    list: List,
    (star, orbit): (usize, u8),
    queued: &[Command],
) -> Command {
    let on = !targeted(state, viewer, list, (star, orbit), queued);
    let star = moo3_core::StarId(star as u32);
    match list {
        List::Colony => Command::SetColonyTarget { star, orbit, on },
        List::Outpost => Command::SetOutpostTarget { star, orbit, on },
    }
}

/// What the viewer has picked a planet for, by the order buttons: a colony,
/// an outpost, migration, counting this turn's orders (`0x4cbfa0`).
pub fn planet_picked_for(
    state: &GameState,
    viewer: EmpireId,
    (star, orbit): (usize, u8),
    queued: &[Command],
) -> [bool; 3] {
    let Some(p) = planet_at(state, star, orbit) else {
        return [false; 3];
    };
    let on = |list| targeted(state, viewer, list, (star, orbit), queued);
    [
        on(List::Colony),
        on(List::Outpost),
        migration_target(p, star, viewer, queued),
    ]
}

/// The marks right of a line's habitability bar, one above the other: the
/// rect each fills and its picture (`0x4c9180`).
pub const PLANET_MARKS: [(&str, &str); 3] = [
    ("_colony", "ico_plnts_colshipSent"),
    ("_outpost", "ico_plnts_outshipSent"),
    ("_migrat", "ico_plnts_policset"),
];

/// Shows on a line what its planet is picked for.
pub fn mark_planet_line(line: &mut PlanetLine, picked: [bool; 3]) {
    for ((rect, picture), on) in PLANET_MARKS.iter().zip(picked) {
        if on {
            line.view.pictures.insert((*rect).into(), (*picture).into());
        }
    }
}

/// Whether a planet is on one of the viewer's lists of colony and outpost
/// targets, or will be by this turn's orders.
pub fn targeted(
    state: &GameState,
    viewer: EmpireId,
    list: List,
    (star, orbit): (usize, u8),
    queued: &[Command],
) -> bool {
    let here = |s: moo3_core::StarId, o: u8| s.0 as usize == star && o == orbit;
    let ordered = queued.iter().rev().find_map(|c| match (list, c) {
        (List::Colony, Command::SetColonyTarget { star, orbit, on })
        | (List::Outpost, Command::SetOutpostTarget { star, orbit, on })
            if here(*star, *orbit) =>
        {
            Some(*on)
        }
        _ => None,
    });
    ordered.unwrap_or_else(|| {
        state.empire(viewer).is_some_and(|e| {
            let targets = match list {
                List::Colony => &e.colony_targets,
                List::Outpost => &e.outpost_targets,
            };
            targets.iter().any(|t| here(t.star, t.orbit))
        })
    })
}

/// The planets screen's line template (`PlanStat2`, root `PlanStat`,
/// 716 by 79) and how far apart its lines sit: each line's bottom border
/// is the next one's top.
pub const PLANET_LINE: &str = "PlanStat2";
pub const PLANET_LINE_STEP: f32 = 77.0;

/// The box with the list and its scroll bar, and how far right of the
/// list's left edge the bar starts and ends.
pub const PLANET_SCROLL: &str = "PlanScrl";
pub const PLANET_BAR: [f32; 2] = [716.0, 733.0];

/// Whether `q` is on the bar beside the planets list.
pub fn on_planet_bar(list: &crate::screen::Area, q: [f32; 2]) -> bool {
    let [x, y] = [q[0] - list.at[0], q[1] - list.at[1]];
    (PLANET_BAR[0]..PLANET_BAR[1]).contains(&x) && (0.0..list.size[1]).contains(&y)
}

/// How many planets the list shows, as its layout says.
pub const PLANET_LINES: usize = 4;

/// How the planets list's `lines` fit its box.
pub fn planet_fit(lines: usize, list: &crate::screen::Area) -> crate::scroll_bar::LineFit {
    crate::scroll_bar::LineFit {
        room: list.size[1],
        total: lines,
        shown: PLANET_LINES,
    }
}
/// The picked line's highlight (`PlanSelBig`).
pub const PLANET_PICKED: &str = "PlanSelBig";
/// Where the middle column's template (`PlStInha` for the viewer's own
/// planets, `PlStUnin` for the rest) and the details template go in a
/// line: `0x4c9e70` and `0x4cbc60` fill them in place.
pub const PLANET_MIDDLE_AT: [f32; 2] = [157.0, 1.0];
pub const PLANET_DETAILS_AT: [f32; 2] = [503.0, 2.0];
/// The planet's picture (`plstRPic`), 50 by 50, in a line.
pub const PLANET_PICTURE_AT: [f32; 2] = [12.0, 15.0];

/// One line of the planets screen as the original fills it
/// (`0x4c9910`, `0x4c9e70`, `0x4ca400`, `0x4cbc60`): the line template's
/// words and pictures, which middle and details templates go in it, and
/// theirs.
#[derive(Debug, Clone, Default)]
pub struct PlanetLine {
    pub star: usize,
    pub orbit: u8,
    pub view: View,
    pub middle: &'static str,
    pub middle_view: View,
    pub details: &'static str,
    pub details_view: View,
    /// The climate the planet's picture is drawn from (temperature index
    /// and atmosphere, as terraformed) and its picture number, or none
    /// for a destroyed planet.
    pub climate: Option<(
        [i64; 2],
        usize,
        Option<std::sync::Arc<moo3_sim::system::Look>>,
    )>,
}

/// Where an arrow of a planet line's details leads on the planet's screen
/// (`0x4ca4e0`): a panel, or a build list (0 the military queue's, 1 the
/// planetary one's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanetJump {
    Panel(crate::planet_screen::Panel),
    Queue(u8),
}

/// The arrows, with the details each is on (a place in
/// [`PLANET_DETAIL_TEMPLATES`]).
const PLANET_JUMPS: [(usize, &str, PlanetJump); 5] = {
    use crate::planet_screen::Panel;
    [
        (0, "ToMiltQR", PlanetJump::Queue(0)),
        (0, "ToPlntQR", PlanetJump::Queue(1)),
        (2, "ToPEconR", PlanetJump::Panel(Panel::Economics)),
        (3, "ToClassR", PlanetJump::Panel(Panel::Classes)),
        (4, "ToPMiltR", PlanetJump::Panel(Panel::Military)),
    ]
};

/// Where the arrow at `q`, from the list's corner, leads when its lines
/// show `details`, whose template is `layout`.
pub fn planet_jump_under(
    layout: Option<&moo3_data::layout::Layout>,
    details: usize,
    q: [f32; 2],
) -> Option<PlanetJump> {
    let layout = layout?;
    PLANET_JUMPS
        .iter()
        .find(|j| j.0 == details && on_details(layout, j.1, q))
        .map(|j| j.2)
}

/// `0x4c9340`: who a planet is to the viewer: 0 the viewer's, 1
/// another empire's, 2 no one's with the viewer's people on it, 3 no
/// one's with people, 4 empty.
pub fn planet_status(p: &moo3_sim::system::Planet, me: EmpireId) -> u8 {
    match p.owner {
        Some(o) if o == me => 0,
        Some(_) => 1,
        None => {
            let people: f64 = p.body.regions.iter().map(|r| r.population.to_f64()).sum();
            if people > 0.0 {
                3
            } else {
                4
            }
        }
    }
}

/// The planets screen's tabs (`SMRTAPTR` targets): INFORMATION, and
/// LOCATION with its map, laid out in `PlanHold` of the screen's
/// LOCATION layout. The map's black box, the rect whose corner is the
/// middle of the galaxy, and the map's scale (`0x4cc5e9`): 0.65 pixels a
/// parsec, whatever the galaxy's size and the planet picked.
pub const PLANETS_INFORMATION: &str = "Planets_Info2";
pub const PLANETS_LOCATION: &str = "Planets_Location";
pub const PLANETS_LOCATION_SCREEN: &str = "Planets_Screen_Location";
pub const PLANETS_MAP: &str = "plsLocG1";
pub const PLANETS_MAP_MIDDLE: &str = "plsLocRR";
pub const PLANETS_MAP_ZOOM: f32 = 0.65;
/// The share of its picture a star takes on the LOCATION map, measured on cthis's `Planets_location.png` (the red stars'
/// light falls off over 7 pixels there; QA v16).
pub const PLANETS_MAP_STAR: f32 = 0.393;

pub const PLANET_DETAIL_TEMPLATES: [&str; 5] = [
    "PlanStat_Det_Queue",
    "PlanStat_Det_Special",
    "PlanStat_Det_Econ",
    "PlanStat_Det_Class",
    "PlanStat_Det_Military",
];

/// The Economic one's place in [`PLANET_DETAIL_TEMPLATES`].
const ECONOMIC: usize = 2;

/// `0x4c8f70`: where the habitability arrow sits on its bar for a climate
/// class (0 Paradise to 7 R2).
pub fn habitability_arrow(class: u8) -> f32 {
    match class {
        0 | 1 => -3.0,
        2 => 1.0,
        3 => 7.0,
        4 => 16.0,
        5 => 26.0,
        6 => 35.0,
        _ => 44.0,
    }
}

const GREEN: [u8; 3] = [0, 255, 0];
const YELLOW: [u8; 3] = [255, 255, 0];
const RED: [u8; 3] = [255, 0, 0];
const CYAN: [u8; 3] = [0, 255, 255];
const WHITE: [u8; 3] = [255; 3];

/// The colour of a planet's food or minerals in the planets list (planet
/// slots `0x400` to `0x414`, `0x6a2320` to `0x6a2680`): green when it sent
/// some of what it made elsewhere, yellow when it got some from elsewhere,
/// else white with enough for its people and industry and red without.
fn goods_colour(
    made: moo3_core::Fixed,
    wanted: moo3_core::Fixed,
    balance: moo3_core::Fixed,
) -> [u8; 3] {
    match (balance + wanted).cmp(&made) {
        std::cmp::Ordering::Less => GREEN,
        std::cmp::Ordering::Greater => YELLOW,
        _ if balance >= moo3_core::Fixed::ZERO => WHITE,
        _ => RED,
    }
}

/// A species family's name (`0x6caeb0`): the list `SPECS` for the eight one
/// may play, a string for each of the others (`SPECS013`: Elder
/// Civilization).
fn species_name(names: &Names, species: i64) -> String {
    let list = names.strings.list("SPECS");
    usize::try_from(species)
        .ok()
        .and_then(|i| list?.get(i))
        .map(String::as_str)
        .or_else(|| names.strings.get(&format!("SPECS{species:03X}")))
        .map_or_else(|| format!("Species {species}"), |w| w.trim().to_owned())
}

/// The name of what a queue holds first (`0x665270`): a design's, a
/// ground unit's or a building's, and `x 5` after it for five.
fn build_item_name(
    empire: Option<&moo3_sim::empire::Empire>,
    names: &Names,
    it: &moo3_sim::shipyard::BuildItem,
) -> String {
    let at = usize::from(it.design);
    let name = match it.building {
        Some((tag, _)) => return names.tech_name(&tag.to_string()),
        None if it.troop => unit_name(names, at),
        None => empire
            .and_then(|e| e.designs.get(at))
            .map(|d| d.name.clone()),
    }
    .unwrap_or_else(|| "Not Found".to_owned());
    if it.count > 1 {
        format!("{name} x {}", it.count)
    } else {
        name
    }
}

/// The turns the planets list gives a queue's first item (`0x4ca950`,
/// planet slot 198, `0x69b570`): 0 when its category gets no money, else
/// what its points a turn take ([`moo3_sim::shipyard::turns_left`]). Money
/// too small for a point gives the original's largest number (`0x6651a0`).
fn queue_turns(queue: &[moo3_sim::shipyard::BuildItem], money: i64, points: i64) -> i64 {
    if money == 0 {
        return 0;
    }
    moo3_sim::shipyard::turns_left(queue, 0, points).unwrap_or(i64::from(i32::MAX))
}

/// The line for the planet at `orbit` of `star`, as `me` sees it, with
/// DETAILS choice `details` and VIEW BY choice `view` (lines of
/// [`planet_detail_words`] and [`planet_view_words`]). The species it is
/// shown for sets the habitability arrow, the fertility and the colour of
/// the gravity.
pub fn planet_line(
    state: &GameState,
    me: EmpireId,
    names: &Names,
    (star, orbit): (usize, u8),
    [details, view]: [usize; 2],
) -> Option<PlanetLine> {
    let system = state.galaxy.systems.get(star)?.as_ref()?;
    let (index, p) = system
        .planets
        .iter()
        .enumerate()
        .find(|(_, p)| p.orbit == orbit)?;
    let word = |k: &str, or: &str| names.strings.get(k).unwrap_or(or).to_owned();
    let status = planet_status(p, me);
    let b = &p.body;
    let rules = state.races.as_deref();
    let shown = shown_species(state, me, p, view);
    let class = shown.and_then(|s| crate::system_screen::class_for(state, p, s));
    let people: f64 = b.regions.iter().map(|r| r.population.to_f64()).sum();
    let asked = shown.and_then(|s| u8::try_from(s).ok());
    let most = state.planet_room(p, me, asked).to_f64();
    let mut line = PlanetLine {
        star,
        orbit,
        climate: (!b.destroyed).then(|| {
            let [t, a] = moo3_sim::population::climate(b);
            (
                [t.round(), a.round()],
                usize::from(p.variant),
                b.look.clone(),
            )
        }),
        ..PlanetLine::default()
    };
    // The name block (`0x4c9910`).
    let v = &mut line.view;
    v.texts
        .insert("plstRPNa".into(), planet_name(state, star, index));
    v.texts.insert("plstRSiz".into(), b.size.to_string());
    if let Some(c) = class {
        v.shift
            .insert("plsHBInd".into(), [0.0, habitability_arrow(c) - 28.0]);
    }
    // The ring round the picture: the planet's value, a picture for each 50
    // points (`0x4c9120`, `pic_planetringsm_NN`), the planet screen's own
    // figure; none on an empty planet.
    if people > 0.0 {
        let n = moo3_sim::planet_value::kept_value(state, star, p) / 50;
        v.pictures
            .insert("_univalu".into(), format!("pic_planetringsm_{n:02}"));
    }
    // Who holds it (`0x4ca400`).
    let pop = "plstRPop";
    if status <= 1 {
        v.texts
            .insert(format!("{pop}/@11,5"), word("PLSRCOBY", "Controlled by:"));
        let owner = p.owner.and_then(|o| state.empire(o));
        v.texts.insert(
            format!("{pop}/@11,19"),
            owner.map(|e| e.name.clone()).unwrap_or_default(),
        );
    } else {
        v.texts
            .insert(format!("{pop}/@11,5"), word("PLSRUNCO", "Uncontrolled"));
        v.texts.insert(format!("{pop}/@11,19"), String::new());
    }
    // The people most of it are and their share (`0x4c9530`, `0x4c96b0`),
    // on planets someone holds.
    let dominant = (status <= 1)
        .then(|| crate::system_screen::dominant(state, p))
        .flatten();
    let (species, share) = match dominant {
        Some(((species, race), share)) => (
            word("PLSRDPTN", "%species% - %race%")
                .replace("%species%", &species_name(names, species))
                .replace(
                    "%race%",
                    &crate::system_screen::race_name(names, species, race)
                        .unwrap_or_else(|| format!("{species}_{race}")),
                ),
            word("PLSRDPPC", "%value%%% of population")
                .replace("%value%", &((share * 100.0).round() as i64).to_string())
                .replace("%%", "%"),
        ),
        None => (String::new(), String::new()),
    };
    v.texts.insert(format!("{pop}/@3,37"), species);
    v.texts.insert(format!("{pop}/@4,53"), share);
    // The middle column (`0x4c9e70`).
    let m = &mut line.middle_view;
    if status == 0 {
        line.middle = "PlStInha";
        let e = &p.economy;
        let words = |n: i64| match n {
            10_000.. => crate::amounts::short(n, 0),
            n => n.to_string(),
        };
        let n = |f: moo3_core::Fixed| words(f.round());
        // Industry and test tubes are cut down (`0x4c9f3e`, `0x4c9f6b`).
        let whole = |f: moo3_core::Fixed| words(f.trunc());
        let item = "plstRItm";
        // The icon beside it, then the figure (`0x5641b0`).
        m.texts.insert(
            format!("{item}/@44,51"),
            word("BUDGXXAU", "%value% AU").replace("%value%", &p.budget.income.to_string()),
        );
        let food = goods_colour(
            e.bio,
            e.bio_food_needed + e.industry_bio_wanted,
            e.bio_balance,
        );
        let minerals = goods_colour(
            e.minerals,
            e.mineral_food_needed + e.industry_minerals_wanted,
            e.mineral_balance,
        );
        let cells = [
            ("EUINRect@6,1/@1,24", n(e.bio), Some(food)),
            ("EUINRect@40,1/@1,24", n(e.minerals), Some(minerals)),
            ("EUINRect@73,1/@1,24", whole(e.industry), None),
            ("EUINRect@105,1/@1,24", whole(e.research), None),
        ];
        for (k, words, c) in cells {
            m.texts.insert(k.into(), words);
            if let Some(c) = c {
                m.colours.insert(k.into(), c);
            }
        }
        // The AU line turns cyan on a planet sending a gift to its empire
        // (slot 184).
        if p.budget.transfer() != 0 {
            m.colours.insert(format!("{item}/@44,51"), CYAN);
        }
        // Unrest (`0x4c9a70`): the highest of its regions, at least 0
        // (slot 179), and the worst state's picture.
        let unrest = moo3_sim::government::planet_unrest(&b.regions);
        m.texts.insert(
            "plstRUnr/@0,53".into(),
            word("PLSRUNRE", "Unrest: %value%").replace("%value%", &unrest.round().to_string()),
        );
        let worst = state.unrest_shown(p);
        let icon = match worst {
            0 => "ico_plnts_stable",
            1..=3 => "ico_plnts_unrest",
            _ => "ico_plnts_revolt",
        };
        m.pictures.insert("plstRUnr/EUINRect".into(), icon.into());
        // The picture sits at its own size in the middle of its box.
    } else {
        line.middle = "PlStUnin";
        let fertility = shown.and_then(|s| crate::system_screen::average_fertility(state, p, s));
        let fertility_words = names.strings.list("PLFRT").unwrap_or_default();
        let gravity_colour = rules.zip(shown).and_then(|(r, s)| {
            let likes = &r.population.preferred_gravity;
            let likes = *likes.get(usize::try_from(s).ok()?)?;
            let f = moo3_sim::economy::gravity_factor(&r.dea, b.gravity, likes).to_f64();
            Some(if f >= 0.9 {
                GREEN
            } else if f >= 0.7 {
                YELLOW
            } else {
                RED
            })
        });
        let rows = [
            (
                "plstRInG",
                word("PLSRINGR", "Gravity"),
                rating(&names.gravity, b.gravity),
                gravity_colour,
            ),
            (
                "plstRInF",
                word("PLSRINFE", "Fertility"),
                fertility
                    .and_then(|f| fertility_words.get(f).cloned())
                    .unwrap_or_else(|| "-".into()),
                None,
            ),
            (
                "plstRInM",
                word("PLSRINMI", "Minerals"),
                // Not the bare rating the Minerals sort goes by.
                rating(
                    &names.mineral_ratings,
                    crate::system_screen::average_minerals(state, p) as u8,
                ),
                None,
            ),
        ];
        for (rect, label, value, c) in rows {
            m.texts.insert(format!("{rect}/@26,3"), label);
            m.texts.insert(format!("{rect}/@119,3"), value);
            if let Some(c) = c {
                m.colours.insert(format!("{rect}/@119,3"), c);
            }
        }
    }
    // The details column (`0x4cbc60`): the viewer's own planets show the
    // chosen details, the rest their specials; the heading is always the
    // population against what the planet holds for the viewer's race.
    let choice = if status == 0 { details.min(4) } else { 1 };
    line.details = PLANET_DETAIL_TEMPLATES[choice];
    let d = &mut line.details_view;
    d.texts.insert(
        "@10,1".into(),
        word("PLSRPOPU", "Population : %current% / %max%")
            .replace("%current%", &(people.round() as i64).to_string())
            .replace("%max%", &(most.round() as i64).to_string()),
    );
    let item = |s: String| word("PLSRDETI", "- %value%").replace("%value%", &s);
    let lines: Vec<String> = match choice {
        0 => {
            production_details(state, p, names, d);
            Vec::new()
        }
        1 => {
            // The planet's two name slots (`0x4ca660`): its regions' come
            // first, and two alike are named twice.
            let named: Vec<_> = crate::system_screen::named_specials(p).take(2).collect();
            // The help of each is of the special at its place in the
            // planet's own list, whatever its name slot says: a region's
            // special has none, or another's (`original-bugs.md`).
            for (i, rect) in ["@7,22", "@7,36"].into_iter().enumerate() {
                let own = p.specials.get(i).filter(|_| i < named.len());
                let key = own.map(|s| s.description.to_string()).unwrap_or_default();
                let key = key.trim_matches(|c: char| c == '\0' || c == ' ');
                d.helps.insert(rect.into(), key.to_owned());
            }
            named
                .into_iter()
                .map(|s| {
                    // The id is eight bytes, padded with nothing or spaces;
                    // its words are in wsSpecials ("spVolc": Active Volcanoes).
                    let key = s.name.to_string();
                    let key = key.trim_matches(|c: char| c == '\0' || c == ' ');
                    item(names.strings.get(key).unwrap_or(key).to_owned())
                })
                .collect()
        }
        2 => {
            economic_details(p, star, names, &[], state.edition, d);
            Vec::new()
        }
        3 => {
            // Both classes, always (`0x4cb8f0`).
            let classes = names.strings.list("PLCLS").unwrap_or_default();
            let class = |k: usize, key: &str, or: &str| {
                let c = p.standing.classes[k];
                let none = if c == 0 { "No Class" } else { "" };
                let name = classes.get(usize::from(c)).map_or(none, |s| s.as_str());
                word(key, or).replace("%value%", name)
            };
            vec![
                class(0, "PLSDCLA1", "Classification 1: %value%"),
                class(1, "PLSDCLA2", "Classification 2: %value%"),
            ]
        }
        _ => {
            let units: usize = p
                .troops
                .iter()
                .filter(|f| f.empire == me)
                .map(|f| f.units.len())
                .sum();
            // The planet's own orbitals (planet slot 157, `0x6ac5e0`).
            let at = u32::try_from(star).ok().map(moo3_core::StarId);
            let orbitals = state.fleets.ships.iter().filter(|s| {
                !s.gone
                    && s.task_force.is_none()
                    && Some(s.owner) == p.owner
                    && at.is_some_and(|at| s.guards(at, orbit))
                    && state
                        .design(s.owner, s.design)
                        .is_some_and(|d| d.kind == moo3_sim::fleet::HullKind::Orbital)
            });
            let kinds = [
                ("PLSDMMIS", "Missile"),
                ("PLSDMBEA", "Beam"),
                ("PLSDMFIG", "Fighter"),
            ];
            let bases: Vec<String> = kinds
                .iter()
                .zip(planet_bases(state, p))
                .filter(|(_, on)| *on)
                .map(|((key, or), _)| word(key, or))
                .collect();
            let count = |key, or, n: usize| word(key, or).replace("%value%", &n.to_string());
            // The three lines always show (`0x4cb5b0`).
            vec![
                if bases.is_empty() {
                    word("PLSDMNOB", "No Planetary Bases")
                } else {
                    bases.join(", ")
                },
                count("PLSDMORB", "Orbitals: %value%", orbitals.count()),
                count("PLSDMGRU", "Ground Units: %value%", units),
            ]
        }
    };
    let spots: &[&str] = match choice {
        0 => &[],
        4 => &["@7,22", "@7,36", "@7,50"],
        2 => &[],
        _ => &["@7,22", "@7,36"],
    };
    for (k, at) in spots.iter().enumerate() {
        d.texts
            .insert((*at).into(), lines.get(k).cloned().unwrap_or_default());
    }
    Some(line)
}

/// The Econ AI box of a line's Economic details (`0x4cb270`): the planet's
/// viceroy, as [`ECON_AI`] on its own screen.
pub const LINE_ECON_AI: &str = "PEconAIR";

/// A line's Economic details (`0x4cb270`), with this turn's orders.
fn economic_details(
    p: &moo3_sim::system::Planet,
    star: usize,
    names: &Names,
    queued: &[Command],
    edition: moo3_sim::Edition,
    d: &mut View,
) {
    use moo3_sim::spending::{
        split, to_split, IMPROVEMENTS, MILITARY, PLANETARY, RESEARCH, TERRAFORMING,
    };
    // A share is what its whole AU are of the budget (`0x69b3b0`,
    // `0x69b2c0`), in thousandths, then cut to per cent (`0x4cb0a0`).
    let budget = to_split(&p.budget, p.economy.gross_product);
    let money = split(
        budget,
        &std::array::from_fn(|k| spending_share(p, star, k, queued)),
        1,
    );
    let original = edition.is_original();
    let share = |k: usize| {
        if original {
            moo3_sim::spending_ai::share_for(money[k], budget) / 10
        } else {
            whole_percent(money[k], budget)
        }
    };
    // The rate is rounded to thousandths and then cut, where the planet's
    // own screen rounds it: 18.9% reads 18% here and 19% there. In 1.3 both
    // say the same, of the shares too.
    let rate = if original {
        i64::from(planet_tax(p, star, queued)) / 10
    } else {
        i64::from(planet_tax_percent(p, star, queued))
    };
    let rows = [
        ("@7,22", "PLSDECMI", "Mil: %value%%%", share(MILITARY)),
        ("@73,22", "PLSDECPL", "Plt: %value%%%", share(PLANETARY)),
        (
            "@139,22",
            "PLSDECEC",
            "Econ: %value%%%",
            share(IMPROVEMENTS),
        ),
        ("@7,36", "PLSDECTE", "Terr: %value%%%", share(TERRAFORMING)),
        ("@73,36", "PLSDECRE", "Research: %value%%%", share(RESEARCH)),
        ("@7,52", "PLSDECTR", "Tax Rate: %value%%%", rate),
    ];
    for (at, key, or, value) in rows {
        let words = names.strings.get(key).unwrap_or(or);
        let words = words.replace("%value%", &value.to_string());
        d.texts.insert(at.into(), words.replace("%%", "%"));
    }
    d.checks
        .insert(LINE_ECON_AI.into(), viceroy_on(p, star, queued));
}

/// The Production details of a planets list line (`0x4ca950`).
fn production_details(
    state: &GameState,
    p: &moo3_sim::system::Planet,
    names: &Names,
    d: &mut View,
) {
    let word = |k: &str, or: &str| names.strings.get(k).unwrap_or(or).to_owned();
    use moo3_sim::spending::{MILITARY, PLANETARY};
    let empire = p.owner.and_then(|e| state.empire(e));
    // Each queue's first item and the turns it still takes at the
    // planet's shares (`0x4ca950`, slot 198).
    let funding = moo3_sim::spending::funding(state, p, &p.budget.shares);
    let first = |queue: &[moo3_sim::shipyard::BuildItem], k: usize, points: i64| {
        let turns = queue_turns(queue, funding.money[k], points);
        queue.first().map(|it| {
            word("PLSRBLDQ", "- %buildItem%, %numTurns% trn.")
                .replace("%buildItem%", &build_item_name(empire, names, it))
                .replace("%numTurns%", &turns.to_string())
        })
    };
    let military = first(&p.ship_queue, MILITARY, funding.points[0])
        .unwrap_or_else(|| word("PLSRBQME", "- Military Queue Empty"));
    let planetary = first(&p.planet_queue, PLANETARY, funding.points[1])
        .unwrap_or_else(|| word("PLSRBQPE", "- Planetary Queue Empty"));
    // A repeating military queue's line is cyan.
    d.colours.remove("@7,22");
    if p.repeat && !p.ship_queue.is_empty() {
        d.colours.insert("@7,22".into(), CYAN);
    }
    // The largest hull its yards can build (`0x4ca950`).
    d.texts.insert(
        "@7,50#2".into(),
        crate::system_screen::shipyard_word(state, p, names),
    );
    d.texts.insert("@7,22".into(), military);
    d.texts.insert("@7,36".into(), planetary);
}

/// Shows on a line's Production or Economic details what this turn's
/// orders change.
pub fn order_planet_line(
    line: &mut PlanetLine,
    state: &GameState,
    names: &Names,
    queued: &[Command],
) {
    if line.details == PLANET_DETAIL_TEMPLATES[0] {
        let at = (line.star, line.orbit);
        let owner = planet_at(state, at.0, at.1).and_then(|p| p.owner);
        if let Some(p) = owner.and_then(|o| ordered_planet(state, o, at, queued)) {
            production_details(state, &p, names, &mut line.details_view);
        }
    }
    if line.details != PLANET_DETAIL_TEMPLATES[ECONOMIC] {
        return;
    }
    if let Some(p) = planet_at(state, line.star, line.orbit) {
        let d = &mut line.details_view;
        economic_details(p, line.star, names, queued, state.edition, d);
    }
}

/// Whether `q`, from the list's corner, is on the Econ AI box of a line
/// showing `details`. `layout` is those details' template.
pub fn planet_econ_ai_under(
    layout: Option<&moo3_data::layout::Layout>,
    details: usize,
    q: [f32; 2],
) -> bool {
    details == ECONOMIC && layout.is_some_and(|l| on_details(l, LINE_ECON_AI, q))
}

/// Whether `q`, from the list's corner, is on a line's rect `name`, part of
/// its details' template.
fn on_details(layout: &moo3_data::layout::Layout, name: &str, q: [f32; 2]) -> bool {
    let at = [q[0], q[1].rem_euclid(PLANET_LINE_STEP)];
    let parts = crate::screen::areas(layout, PLANET_DETAILS_AT, &View::default());
    parts.iter().any(|a| a.name == name && a.contains(at))
}

pub fn planet_rows(state: &GameState, empire: EmpireId) -> Vec<PlanetRow> {
    let mut out = Vec::new();
    for (star, system) in state.galaxy.systems.iter().enumerate() {
        let Some(system) = system else { continue };
        let owned = system.planets.iter().enumerate();
        for (index, p) in owned.filter(|(_, p)| p.owner == Some(empire)) {
            let regions = &p.body.regions;
            let people: f64 = regions.iter().map(|r| r.population.to_f64()).sum();
            let worst = state.unrest_shown(p);
            out.push(PlanetRow {
                star,
                orbit: p.orbit,
                owner: p.owner,
                own: true,
                controller: state
                    .empire(empire)
                    .map(|e| e.name.clone())
                    .unwrap_or_default(),
                people: (people * 10.0).round() as i64,
                unrest_state: worst,
                name: planet_name(state, star, index),
                population: format!("{people:.1}"),
                food: p.economy.bio.to_f64() as i64,
                minerals: p.economy.minerals.to_f64() as i64,
                industry: p.economy.industry.to_f64() as i64,
                unrest: unrest_word(usize::from(worst)),
            });
        }
    }
    out
}

/// The empire the screens show: the player's or, watching, the first
/// living one.
pub fn shown_empire(state: &GameState, player: Option<EmpireId>) -> Option<EmpireId> {
    player.or_else(|| {
        state
            .empires
            .iter()
            .find(|e| e.alive && e.id.0 > 0)
            .map(|e| e.id)
    })
}

/// How to fit the original's 800 by 600 screen into a window: the scale
/// and the top-left corner.
pub fn fit(window: [f32; 2]) -> (f32, [f32; 2]) {
    let s = (window[0] / WIDTH).min(window[1] / HEIGHT).max(0.01);
    let at = [
        (window[0] - WIDTH * s) / 2.0,
        (window[1] - HEIGHT * s) / 2.0,
    ];
    (s, at)
}

/// The part of the 800 by 600 screen the galaxy map and the star's panel
/// show in, between the menu bar and the tabs (`StarDspR`): its top left
/// and bottom right corners.
pub const MAP_BOX: [[f32; 2]; 2] = [[2.0, 22.0], [798.0, 555.0]];

/// [`MAP_BOX`] in a window `viewport` big.
pub fn map_box(viewport: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    let (s, corner) = fit(viewport);
    let [lo, hi] = MAP_BOX.map(|p| [corner[0] + p[0] * s, corner[1] + p[1] * s]);
    (lo, hi)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// One pulse of the treasury: 0.8 seconds.
    #[test]
    fn the_treasury_pulses_down_to_a_quarter_and_back() {
        let near = |step, to: f32| (pulse(step) - to).abs() < 1e-5;
        assert!(near(0, 1.0) && near(1, 0.9) && near(7, 0.3));
        assert!(near(8, 0.25) && near(9, 0.35) && near(15, 0.95) && near(16, 1.0));
    }

    /// A line of the ledger below 0 is not shown, but the total has it
    /// (`0x420d70`).
    #[test]
    fn a_ledger_line_below_0_counts_in_the_total() {
        let lines = ["a", "b", "c"].map(String::from);
        let t = ledger_table(crate::ledger::INCOME, &lines, &[1_200, -150, 7], "Total");
        let row = |a: &str, b: &str| vec![a.to_owned(), b.to_owned()];
        let rows = [
            row("a", "1,200 AU"),
            row("c", "7 AU"),
            row("Total", "1,057 AU"),
        ];
        assert_eq!(t.rows, rows);
    }

    #[test]
    fn the_new_orions_have_the_antarans_pictures() {
        assert_eq!(code_of(19, "Elder Civilizations"), Some("ant"));
        assert_eq!(code_of(0, "HUMAN"), Some("hum"));
        assert_eq!(code_of(6, "TACHDI"), Some("tac"));
    }

    /// The in-box's two, the matrix's cell and the ambassador's still.
    #[test]
    fn the_antarans_pictures_are_in_the_install() {
        let Some(install) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let mut assets = crate::assets::Assets::open(&install.unwrap()).unwrap();
        for name in [
            "pic_ant_off",
            "pic_ant_on",
            "pic_mtx_ant_sm",
            "pic_dip_antaran00",
        ] {
            let p = assets.picture_named(name).expect(name);
            eprintln!("{name}: {} by {}", p.width, p.height);
            assert!(p.width > 0 && p.height > 0, "{name}");
        }
    }

    #[test]
    fn fits_the_original_screen() {
        assert_eq!(fit([800.0, 600.0]), (1.0, [0.0, 0.0]));
        assert_eq!(fit([1600.0, 900.0]), (1.5, [200.0, 0.0]));
    }

    pub(crate) fn region(people: i64, unrest_state: u8) -> moo3_sim::system::Region {
        moo3_sim::system::Region {
            holder: None,
            terrain: 0,
            ecosystem: 0,
            population: moo3_core::Fixed::from_int(people),
            people: None,
            areas: Default::default(),
            unrest: moo3_core::Fixed::ZERO,
            unrest_state,
            buildings: Vec::new(),
            area_buildings: Default::default(),
            labourers: Default::default(),
            eco_raised: 0,
            eco_new: 0,
            infrastructure: moo3_core::Fixed::ONE,
            remembered: None,
            kept: Default::default(),
            specials: Vec::new(),
            marked: Default::default(),
        }
    }

    pub(crate) fn planet(orbit: u8, owner: Option<EmpireId>) -> moo3_sim::system::Planet {
        use moo3_core::Fixed;
        let economy = moo3_sim::economy::Ledger {
            bio: Fixed::from_int(12),
            industry: Fixed::from_int(7),
            ..Default::default()
        };
        moo3_sim::system::Planet {
            migration_targets: 0,
            condemned: Vec::new(),
            ruins: Vec::new(),
            leader: None,
            name: String::new(),
            moves: Default::default(),
            unrest_causes: Vec::new(),
            zones: Vec::new(),
            standing: Default::default(),
            orbit,
            variant: 0,
            body: moo3_sim::system::Body {
                size: 2,
                minerals: 0,
                biodiversity: 0,
                gravity: 0,
                atmosphere: 50,
                temperature: Fixed::ZERO,
                temperature_index: 0,
                look: None,
                terraformed: None,
                destroyed: false,
                regions: vec![region(3, 0), region(2, 4)],
            },
            year: Fixed::ONE,
            moons: Vec::new(),
            moon_slots: Vec::new(),
            owner,
            economy,
            tax_rate: Fixed::ZERO,
            budget: Default::default(),
            outpost: None,
            improvement_queue: Vec::new(),
            ship_queue: Vec::new(),
            planet_queue: Vec::new(),
            scans: Vec::new(),
            troops: Vec::new(),
            event_effects: Vec::new(),
            labourers: Vec::new(),
            buildings: Vec::new(),
            specials: Vec::new(),
            viceroy_off: false,
            repeat: false,
        }
    }

    /// Alpha: a1 the viewer's, a2 another empire's, a3 nobody's, a4 the
    /// Guardian's, each with regions of unrest states 0 and `worst`.
    fn four_holders(worst: u8) -> (GameState, EmpireId) {
        let mut state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
        let me = EmpireId(1);
        let holders = [
            Some(me),
            Some(EmpireId(2)),
            None,
            Some(moo3_sim::guardian::GUARDIAN),
        ];
        let planets = (1..).zip(holders).map(|(orbit, owner)| {
            let mut p = planet(orbit, owner);
            p.body.regions[1].unrest_state = worst;
            p
        });
        let star = moo3_sim::system::StarInfo {
            luminosity_class: "V".into(),
            spectral: "G2".into(),
            temperature: 5800,
            luminosity: moo3_core::Fixed::ONE,
            mass: moo3_core::Fixed::ONE,
            radius: moo3_core::Fixed::ONE,
            first_orbit: 1,
            age: 1000,
        };
        state.galaxy.systems = vec![Some(moo3_sim::system::StarSystem {
            blockaded: Vec::new(),
            old_claims: Vec::new(),
            star,
            planets: planets.collect(),
        })]
        .into();
        state.fog.explored = vec![1 << me.0];
        (state, me)
    }

    /// The orbits the list keeps with `filters` ticked.
    fn kept(state: &GameState, me: EmpireId, filters: u8) -> Vec<u8> {
        let picks = PlanetPicks {
            sort: [0, 0],
            view: 0,
            filters,
        };
        let spots = planets_list(state, me, &Names::default(), picks).2;
        spots.into_iter().map(|(_, orbit)| orbit).collect()
    }

    /// Revolt and Unrest are one filter in the original (`0x4ce5e2`): an
    /// unrest state of 1 to 4, whoever holds the planet.
    #[test]
    fn revolt_and_unrest_keep_the_same_planets() {
        for worst in 0..=5 {
            let (state, me) = four_holders(worst);
            // Nobody's planet has no colony, so no state of its own.
            let want: &[u8] = if (1..=4).contains(&worst) {
                &[1, 2, 4]
            } else {
                &[]
            };
            for filters in [1, 2, 3] {
                assert_eq!(kept(&state, me, filters), want, "{worst} {filters}");
            }
        }
        // One conquered in the turn just played still counts as Subjugated,
        // though its regions are at Unrest2 by now.
        let (mut state, me) = four_holders(2);
        let planets = &mut state.galaxy.systems[0].as_mut().unwrap().planets;
        planets[0].standing.just_fallen = true;
        assert_eq!(planet_rows(&state, me)[0].unrest, "Subjugated");
        assert_eq!(kept(&state, me, 1), [2, 4]);
        // A planet seen earlier but not now goes by its state now.
        let (mut state, me) = four_holders(2);
        let planets = &mut state.galaxy.systems[0].as_mut().unwrap().planets;
        planets[1].scans = vec![moo3_sim::fog::Scan::None; 3];
        let rows = known_planet_rows(&state, me);
        assert_eq!(rows[1].owner, None, "its holder is not known");
        assert_eq!(kept(&state, me, 1), [1, 2, 4]);
    }

    /// In 1.3 Revolt keeps the planets in revolt and Unrest those with less,
    /// and both ticked either. One just conquered goes by its regions.
    #[test]
    fn in_1_3_revolt_and_unrest_are_two_filters() {
        for worst in 0..=5 {
            let (mut state, me) = four_holders(worst);
            state.edition = moo3_sim::Edition::V1_3;
            let want = |on: bool| if on { vec![1, 2, 4] } else { vec![] };
            let (unrest, revolt) = ((1..=3).contains(&worst), worst == 4);
            assert_eq!(kept(&state, me, 1), want(revolt), "{worst}");
            assert_eq!(kept(&state, me, 2), want(unrest), "{worst}");
            assert_eq!(kept(&state, me, 3), want(unrest || revolt), "{worst}");
        }
        let (mut state, me) = four_holders(2);
        state.edition = moo3_sim::Edition::V1_3;
        let planets = &mut state.galaxy.systems[0].as_mut().unwrap().planets;
        planets[0].standing.just_fallen = true;
        assert_ne!(planet_rows(&state, me)[0].unrest, "Subjugated");
        assert_eq!(kept(&state, me, 2), [1, 2, 4]);
    }

    /// Uncontrolled and Owned Planets read the holder as it is now
    /// (`0x4ce599`, `0x4ce5b3`), not as the viewer last saw it.
    #[test]
    fn the_holder_filters_go_by_the_holder_now() {
        let (mut state, me) = four_holders(0);
        let planets = &mut state.galaxy.systems[0].as_mut().unwrap().planets;
        planets[1].scans = vec![moo3_sim::fog::Scan::None; 3];
        assert_eq!(known_planet_rows(&state, me)[1].owner, None);
        assert_eq!(kept(&state, me, 1 << 2), [3]);
        assert_eq!(kept(&state, me, 1 << 3), [1]);
    }

    /// The order buttons go by who holds the planet (`0x4cbe50`), not by
    /// any ship waiting.
    #[test]
    fn the_order_buttons_go_by_the_planet() {
        let (mut state, me) = four_holders(0);
        let on = |state: &GameState, orbit| {
            [0, 1, 2].map(|k| planet_order_active(state, me, k, (0, orbit)))
        };
        assert_eq!(on(&state, 2), [false; 3], "another empire's");
        assert_eq!(on(&state, 3), [true, true, false], "nobody's");
        assert_eq!(on(&state, 4), [true, true, false], "the Guardian's");
        assert_eq!(on(&state, 9), [false; 3], "no such planet");
        assert!(!planet_order_active(&state, me, 3, (0, 3)));
        assert_eq!(on(&state, 1)[..2], [false; 2], "the viewer's own");
        // A holder the viewer does not know of still counts.
        let planets = &mut state.galaxy.systems[0].as_mut().unwrap().planets;
        planets[1].scans = vec![moo3_sim::fog::Scan::None; 3];
        assert_eq!(on(&state, 2), [false; 3]);
        // In 1.3 it does not, until the planet is scanned.
        let mut newer = state.clone();
        newer.edition = moo3_sim::Edition::V1_3;
        assert_eq!(on(&newer, 2), [true, true, false]);
        assert_eq!(on(&newer, 1)[..2], [false; 2], "the viewer's own");
        let planets = &mut newer.galaxy.systems[0].as_mut().unwrap().planets;
        planets[1].scans = vec![moo3_sim::fog::Scan::Surface; 3];
        assert_eq!(on(&newer, 2), [false; 3]);
        let planets = &mut state.galaxy.systems[0].as_mut().unwrap().planets;
        // The viewer's region on a free planet allows a migration, and its
        // outpost there rules out another.
        planets[2].body.regions[0].holder = Some(me);
        assert_eq!(on(&state, 2), [false; 3]);
        assert_eq!(on(&state, 3), [true; 3]);
        let planets = &mut state.galaxy.systems[0].as_mut().unwrap().planets;
        planets[2].outpost = Some(0);
        assert_eq!(on(&state, 3), [true, false, true]);
        let planets = &mut state.galaxy.systems[0].as_mut().unwrap().planets;
        planets[2].body.regions[0].holder = Some(EmpireId(2));
        assert_eq!(on(&state, 3), [true, true, false]);
    }

    /// What QA read off the original on the save just loaded (row 7.14):
    /// on a planet nobody owns every region counts for the species VIEW BY
    /// names, lived in or not. Once a turn is played the regions with
    /// people hold their own people's limit (original bug 36).
    #[test]
    fn free_planets_most_people_match_the_original_on_the_turn_200_save() {
        let Some((mut state, me, names)) = turn_200() else {
            return;
        };
        let words = planet_view_words(&names);
        let most = |state: &GameState, name: &str, view: &str| {
            let systems = state.galaxy.systems.iter().enumerate();
            let mut all = systems.filter_map(|(star, s)| Some((star, s.as_ref()?)));
            let p = all.find_map(|(star, s)| {
                let mut planets = s.planets.iter().enumerate();
                planets.find(|(i, _)| planet_name(state, star, *i) == name)
            });
            let p = p.expect(name).1;
            let view = words.iter().position(|w| w == view).expect(view);
            let asked = shown_species(state, me, p, view).map(|s| s as u8);
            state.planet_room(p, me, asked).to_f64().round() as i64
        };
        let seen = [
            ("Alahain-B II", "Geodic", 6),
            ("Alpha Ceti III", "Geodic", 16),
            ("Alzirr I", "Geodic", 53),
            ("Alzirr II", "Geodic", 39),
            ("Griflet III", "Geodic", 64),
            ("Alahain-B II", "Cybernetik", 23),
            ("Alahain-B II", "Harvesters", 10),
            ("Alahain-B II", "Insectoid", 18),
        ];
        let port = seen.map(|(name, view, _)| (name, view, most(&state, name, view)));
        assert_eq!(port, seen);
        state.advance(&[]);
        let own = most(&state, "Alahain-B II", "Dominant");
        assert_eq!(most(&state, "Alahain-B II", "Cybernetik"), own);
        // The turn after, in the original (QA, 2026-12-27). On both planets
        // the smallest group of settlers dies out and a new one lands: the
        // region it lands in still gives what it held while empty.
        let seen = [("Alzirr I", [26, 25, 30]), ("Alzirr II", [28, 26, 30])];
        let views = ["Dominant", "Humanoid", "Geodic"];
        let port = seen.map(|(name, _)| (name, views.map(|view| most(&state, name, view))));
        assert_eq!(port, seen);
    }

    /// QA read these off the same save just loaded: on an empire's planet
    /// each region with people holds their own limit whatever VIEW BY names,
    /// as the list asks first who most of a planet's people are
    /// (`0x6958a0`). The last three have empty regions: those count the
    /// viewer's technologies in the moons' shares (`0x6b1e30`).
    #[test]
    fn owned_planets_most_people_match_the_original_on_the_turn_200_save() {
        let Some((state, me, names)) = turn_200() else {
            return;
        };
        let words = planet_view_words(&names);
        let most = |name: &str, view: &str| {
            let systems = state.galaxy.systems.iter().enumerate();
            let mut all = systems.filter_map(|(star, s)| Some((star, s.as_ref()?)));
            let p = all.find_map(|(star, s)| {
                let mut planets = s.planets.iter().enumerate();
                planets.find(|(i, _)| planet_name(&state, star, *i) == name)
            });
            let p = p.expect(name).1;
            let view = words.iter().position(|w| w == view).expect(view);
            let asked = shown_species(&state, me, p, view).map(|s| s as u8);
            state.planet_room(p, me, asked).to_f64().round() as i64
        };
        for (name, seen) in [
            ("Alwaid II", 16),
            ("Baalbo II", 28),
            ("Chi Caneri III", 75),
            ("Keoan I", 27),
            ("Nilus I", 37),
        ] {
            for view in ["Geodic", "Dominant", "Humanoid"] {
                assert_eq!(most(name, view), seen, "{name}, {view}");
            }
        }
        let seen = [
            ("Alsafi I", 93),
            ("Alwaid III", 22),
            ("Awenn I", 46),
            ("Chi Caneri I", 18),
            ("Chi Caneri II", 25),
            ("Klystron I", 36),
            ("Miract I", 83),
            ("Shedir II", 20),
            ("Skenandowa IV", 36),
            ("Persea V", 15),
            ("Pinell V", 41),
            ("Rigil-B II", 71),
        ];
        assert_eq!(seen.map(|(name, _)| (name, most(name, "Dominant"))), seen);
    }

    /// QA saw these in the original on the same save (row 7.14).
    #[test]
    fn ratings_match_the_original_on_the_turn_200_save() {
        let Some((state, me, names)) = turn_200() else {
            return;
        };
        let everything = PlanetPicks::default();
        let mut seen = Vec::new();
        for (star, orbit) in planets_list(&state, me, &names, everything).2 {
            let line = planet_line(&state, me, &names, (star, orbit), [0, 0]).unwrap();
            let text = |k: &str| line.middle_view.texts.get(k).cloned().unwrap_or_default();
            let d = &line.details_view.texts;
            seen.push((
                line.view.texts["plstRPNa"].clone(),
                text("plstRInF/@119,3"),
                text("plstRInM/@119,3"),
                [d["@7,22"].clone(), d["@7,36"].clone()],
            ));
        }
        let find = |name: &str| seen.iter().find(|s| s.0 == name).expect(name);
        assert_eq!(find("Alsafi II").2, "Poor");
        assert_eq!(find("Alula I").2, "Poor");
        for (name, fertility, minerals) in [
            ("Chi Caneri III", "Barren", "Rich"),
            ("Klystron II", "Subsistence", "Very Poor"),
            ("Klystron III", "Toxic", "Average"),
            ("Klystron IV", "Barren", "Average"),
        ] {
            let s = find(name);
            assert_eq!(
                (s.1.as_str(), s.2.as_str()),
                (fertility, minerals),
                "{name}"
            );
        }
        assert_eq!(
            find("Klystron III").3,
            ["- Active Volcanoes", "- Ancient Battle Damage"]
        );
        // Size, then Fertility, for the Humanoid.
        let picks = PlanetPicks {
            sort: [3, 5],
            view: 1,
            filters: 0,
        };
        let rows = planets_list(&state, me, &names, picks).2;
        let first: Vec<String> = rows[..4]
            .iter()
            .map(|&at| {
                let line = planet_line(&state, me, &names, at, [0, 1]).unwrap();
                let word = &line.middle_view.texts["plstRInF/@119,3"];
                format!("{} {word}", line.view.texts["plstRPNa"])
            })
            .collect();
        assert_eq!(
            first,
            [
                "Awenn III Fertile",
                "Shedir IV Subsistence",
                "Urna VI Barren",
                "Dolz II Hostile"
            ]
        );
    }

    /// The rings QA measured in the original on the same save, as shares of
    /// 0.40, 0.40, 0.25, 0.30, 0.15 and 0.05. Nobody owns Alzirr I any more:
    /// it keeps the value its last owner's turn left it.
    #[test]
    fn value_rings_match_the_original_on_the_turn_200_save() {
        let Some((state, me, names)) = turn_200() else {
            return;
        };
        let rings: std::collections::HashMap<String, String> =
            planets_list(&state, me, &names, PlanetPicks::default())
                .2
                .into_iter()
                .filter_map(|at| {
                    let v = planet_line(&state, me, &names, at, [0, 0])?.view;
                    Some((
                        v.texts["plstRPNa"].clone(),
                        v.pictures.get("_univalu")?.clone(),
                    ))
                })
                .collect();
        for (name, ring) in [
            ("Achird I", 8),
            ("Alsafi I", 8),
            ("Algol-A I", 5),
            ("Alsafi II", 6),
            ("Al Niyat I", 3),
            ("Alzirr I", 1),
        ] {
            assert_eq!(rings[name], format!("pic_planetringsm_{ring:02}"), "{name}");
        }
    }

    /// QA saw these red, pink and teal in the original. The first two were
    /// terraformed out of the kind their pictures are of (row 7.14).
    #[test]
    fn planets_keep_their_pictures_on_the_turn_200_save() {
        let Some((state, me, names)) = turn_200() else {
            return;
        };
        let install = moo3_data::Install::from_env().unwrap().unwrap();
        let rules = install.rules().unwrap();
        let pictures = moo3_data::rules::PlanetPictures::load(&rules).unwrap();
        let rows = planets_list(&state, me, &names, PlanetPicks::default()).2;
        for (name, surface, clouds) in [
            ("Chi Caneri III", "PISNSSRed1", "PIANSSBarr3"),
            ("Klystron III", "PISNSSGas8", "PIANSSMixed2"),
            ("Klystron IV", "PISNSSGree4", "PIANSSWat4"),
        ] {
            let (climate, number, look) = rows
                .iter()
                .filter_map(|&at| planet_line(&state, me, &names, at, [0, 0]))
                .find(|l| l.view.texts["plstRPNa"] == name)
                .and_then(|l| l.climate)
                .expect(name);
            let kept = |i: usize| look.as_ref().map(|l| l.pictures[i].as_str());
            assert_eq!(pictures.pick(climate, number, kept(0)), Some(surface));
            assert_eq!(pictures.clouds(climate, number, kept(1)), Some(clouds));
        }
    }

    /// The KLACKON turn-200 save in the install, its person and the names;
    /// none without them.
    pub(crate) fn turn_200() -> Option<(GameState, EmpireId, Names)> {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return None;
        };
        let path = install.root().join("SaveGameFiles/KLACKON  Turn 0200.gam");
        let Ok(data) = std::fs::read(path) else {
            eprintln!("skipped: no turn-200 KLACKON save in the install");
            return None;
        };
        let g = install.rules().unwrap().game_rules().unwrap();
        let designs = install.ship_designs().unwrap();
        let config = moo3_sim::GalaxyConfig {
            races: Some(moo3_sim::RaceRules::new(&g, 2)),
            fleet: Some(std::sync::Arc::new(moo3_sim::FleetRules::new(&g, &designs))),
            ..Default::default()
        };
        let state = GameState::from_original(&data, "turn 200", &config).unwrap();
        let me = state
            .empires
            .iter()
            .find(|e| e.name == "KLACKON")
            .unwrap()
            .id;
        let strings = install.strings("English").unwrap();
        let mut names = Names::default().with_strings(&strings);
        names.strings = strings;
        Some((state, me, names))
    }

    /// What QA read off the original's Planets screen on the turn-200
    /// KLACKON save, and the buttons its rules give there.
    #[test]
    fn details_and_buttons_match_the_original_on_the_turn_200_save() {
        let Some((state, me, names)) = turn_200() else {
            return;
        };
        let find = |name: &str| {
            let systems = state.galaxy.systems.iter().enumerate();
            systems
                .filter_map(|(star, s)| Some((star, s.as_ref()?)))
                .find_map(|(star, s)| {
                    let mut planets = s.planets.iter().enumerate();
                    let named = |(i, _): &(usize, _)| planet_name(&state, star, *i) == name;
                    planets.find(named).map(|(_, p)| (star, p.orbit))
                })
                .expect(name)
        };
        let details = |name: &str, choice| {
            let line = planet_line(&state, me, &names, find(name), [choice, 0]).unwrap();
            let texts = &line.details_view.texts;
            ["@7,22", "@7,36", "@7,50"].map(|k| texts.get(k).cloned().unwrap_or_default())
        };
        let all = "Missile, Beam, Fighter";
        let mut seen = Vec::new();
        let mut want = Vec::new();
        for (name, second, bases, orbitals, units) in [
            ("Achird I", "Mineral Rich", all, 2, 16),
            ("Achird II", "Low Biodiversity", all, 2, 5),
            ("Achird III", "Mineral Rich", "Beam, Fighter", 0, 6),
            ("Achird IV", "Yellow Ring", all, 0, 0),
        ] {
            seen.push((name, details(name, 3), details(name, 4)));
            want.push((
                name,
                [
                    "Classification 1: Secondary".to_owned(),
                    format!("Classification 2: {second}"),
                    String::new(),
                ],
                [
                    bases.to_owned(),
                    format!("Orbitals: {orbitals}"),
                    format!("Ground Units: {units}"),
                ],
            ));
        }
        assert_eq!(seen, want);
        // Economic, and the figures' colours.
        let mut seen = Vec::new();
        let mut want = Vec::new();
        for (name, military, food, minerals) in [
            ("Achird I", 4, ("57", GREEN), "287"),
            ("Achird II", 1, ("33", GREEN), "86"),
            ("Achird III", 4, ("3", YELLOW), "905"),
            ("Achird IV", 2, ("2", YELLOW), "175"),
        ] {
            let line = planet_line(&state, me, &names, find(name), [2, 0]).unwrap();
            let words = &line.details_view.texts;
            let figure = |at: &str| {
                let m = &line.middle_view;
                (m.texts[at].clone(), m.colours.get(at).copied())
            };
            seen.push((
                name,
                ["@7,22", "@73,36", "@7,52"].map(|k| words[k].clone()),
                line.details_view.checks.get(LINE_ECON_AI).copied(),
                figure("EUINRect@6,1/@1,24"),
                figure("EUINRect@40,1/@1,24"),
            ));
            want.push((
                name,
                [
                    format!("Mil: {military}%"),
                    "Research: 0%".to_owned(),
                    "Tax Rate: 18%".to_owned(),
                ],
                Some(true),
                (food.0.to_owned(), Some(food.1)),
                (minerals.to_owned(), Some(WHITE)),
            ));
            // The planet's own screen rounds the same rate.
            let (star, orbit) = find(name);
            let p = planet_at(&state, star, orbit).unwrap();
            assert_eq!((p.tax_rate.to_f64() * 100.0).round(), 19.0, "{name}");
        }
        assert_eq!(seen, want);
        assert_eq!(
            details("Tegmine III", 3)[..2],
            ["Classification 1: Frontier", "Classification 2: Large"]
        );
        assert_eq!(
            details("Tegmine III", 4),
            ["Beam, Fighter", "Orbitals: 0", "Ground Units: 0"]
        );
        // The buttons. Set Migration goes by the average of the regions'
        // fill, not by all the people over all the room: Tarsin I (8/11) is
        // grey, Tarsin II (22/30) is not.
        let grey = [false; 3];
        let migration = [false, false, true];
        let ships = [true, true, false];
        let want = [
            ("Achird I", grey),
            ("Chi Caneri III", grey),
            ("Tarsin I", grey),
            ("Tegmine IV", grey),
            ("Voross III", grey),
            ("Voross IV", grey),
            ("Tegmine III", migration),
            ("Tania II", migration),
            ("Tarsin II", migration),
            ("Tarsin III", migration),
            ("Tarsin IV", migration),
            ("Alahain-B II", ships),
            ("Alpha Ceti III", ships),
        ];
        let seen = want.map(|(name, _)| {
            let at = find(name);
            (
                name,
                [0, 1, 2].map(|k| planet_order_active(&state, me, k, at)),
            )
        });
        assert_eq!(seen, want);
        // Revolt, Unrest and both list the same seven planets.
        for filters in [1, 2, 3] {
            let picks = PlanetPicks {
                sort: [0, 0],
                view: 0,
                filters,
            };
            let spots = planets_list(&state, me, &names, picks).2;
            let want = [
                "Chi Caneri III",
                "Klystron II",
                "Klystron III",
                "Klystron IV",
                "Tarsin I",
                "Tarsin II",
                "Tarsin III",
            ];
            assert_eq!(spots, want.map(find), "{filters}");
        }
    }

    /// A galaxy of one star with the viewer's planet at orbit 2, changed.
    fn one_planet(change: &dyn Fn(&mut moo3_sim::system::Planet)) -> GameState {
        let mut state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
        let star = moo3_sim::system::StarInfo {
            luminosity_class: "V".into(),
            spectral: "G2".into(),
            temperature: 5800,
            luminosity: moo3_core::Fixed::ONE,
            mass: moo3_core::Fixed::ONE,
            radius: moo3_core::Fixed::ONE,
            first_orbit: 1,
            age: 1000,
        };
        let mut p = planet(2, Some(EmpireId(1)));
        change(&mut p);
        state.galaxy.systems = vec![
            None,
            Some(moo3_sim::system::StarSystem {
                blockaded: Vec::new(),
                old_claims: Vec::new(),
                star,
                planets: vec![p],
            }),
        ]
        .into();
        state
    }

    /// `0x4cb270`: shares and the rate are cut, not rounded, and a share is
    /// what its whole AU come to.
    #[test]
    fn economic_details_are_cut_and_tick_the_viceroy() {
        use moo3_core::Fixed;
        let state = one_planet(&|p| {
            p.tax_rate = Fixed::from_ratio(1885, 10_000).unwrap();
            p.economy.gross_product = 1_000_000;
            p.budget.income = 100_000;
            p.budget.shares = [0, 49, 58, 990, 5, 9, 0];
        });
        let names = Names::default();
        let words = |state: &GameState, queued: &[Command]| {
            let mut line = planet_line(state, EmpireId(1), &names, (1, 2), [2, 0]).unwrap();
            order_planet_line(&mut line, state, &names, queued);
            let d = &line.details_view;
            let at = ["@7,22", "@73,22", "@139,22", "@7,36", "@73,36", "@7,52"];
            (at.map(|k| d.texts[k].clone()), d.checks[LINE_ECON_AI])
        };
        let want = [
            "Mil: 4%",
            "Plt: 5%",
            "Econ: 99%",
            "Terr: 0%",
            "Research: 0%",
            "Tax Rate: 18%",
        ];
        assert_eq!(words(&state, &[]), (want.map(String::from), true));
        // 19.96% rounds up in thousandths first: 200, so 20%.
        let high = one_planet(&|p| p.tax_rate = Fixed::from_ratio(1996, 10_000).unwrap());
        assert_eq!(words(&high, &[]).0[5], "Tax Rate: 20%");
        // With a budget of 30 AU, 4.9% is one AU, and that is 3.4%.
        let poor = one_planet(&|p| {
            p.economy.gross_product = 1000;
            p.budget.income = 30;
            p.budget.shares = [0, 49, 0, 0, 0, 20, 0];
        });
        let shown = words(&poor, &[]).0;
        assert_eq!([&shown[0], &shown[4]], ["Mil: 3%", "Research: 0%"]);
        // In 1.3 they are rounded, as the planet's own screen has them.
        let mut newer = state.clone();
        newer.edition = moo3_sim::Edition::V1_3;
        let want = [
            "Mil: 5%",
            "Plt: 6%",
            "Econ: 99%",
            "Terr: 0%",
            "Research: 1%",
            "Tax Rate: 19%",
        ];
        assert_eq!(words(&newer, &[]).0, want.map(String::from));
        // A click on the box gives order 72, and the line shows it.
        let order = viceroy_order(&state, (1, 2), &[]).unwrap();
        assert!(!words(&state, std::slice::from_ref(&order)).1);
    }

    /// `0x578540`: a rate of 215 thousandths is kept a hair lower, so the box
    /// says 21% and the arrows go from there (Rosa IV, turn 27).
    #[test]
    fn the_tax_box_rounds_once() {
        use moo3_core::Fixed;
        let shows = |thousandths: i64| {
            let state = one_planet(&|p| p.tax_rate = Fixed::from_int(thousandths).div_int(1000));
            let p = planet_at(&state, 1, 2).unwrap();
            let to = [true, false].map(|up| match tax_order(&state, (1, 2), up, &[]) {
                Some(Command::SetPlanetTax { rate, .. }) => rate,
                other => panic!("{other:?}"),
            });
            (planet_tax_percent(p, 1, &[]), to)
        };
        assert_eq!(shows(215), (21, [220, 200]));
        assert_eq!(shows(216), (22, [230, 210]));
        assert_eq!(shows(189), (19, [200, 180]));
        assert_eq!(shows(200), (20, [210, 190]));
        // An eighth is kept exactly, and a half goes to the even digit.
        assert_eq!(shows(125), (12, [130, 110]));
        assert_eq!(shows(375), (38, [390, 370]));
    }

    /// Planet slots `0x400` to `0x414`: green for what shared goods away,
    /// yellow for what took some, else white, or red while still short.
    #[test]
    fn food_and_minerals_go_by_what_was_shared() {
        use moo3_core::Fixed;
        let f = Fixed::from_int;
        for (balance, want) in [(0, GREEN), (2, GREEN), (4, WHITE), (5, YELLOW), (-1, GREEN)] {
            // It makes 10 and needs 6.
            let state = one_planet(&|p| {
                let e = &mut p.economy;
                (e.bio, e.minerals) = (f(10), f(10));
                (e.bio_food_needed, e.industry_bio_wanted) = (f(4), f(2));
                (e.mineral_food_needed, e.industry_minerals_wanted) = (f(1), f(5));
                (e.bio_balance, e.mineral_balance) = (f(balance), f(balance));
            });
            let line = planet_line(&state, EmpireId(1), &Names::default(), (1, 2), [0, 0]);
            let colours = line.unwrap().middle_view.colours;
            for at in ["EUINRect@6,1/@1,24", "EUINRect@40,1/@1,24"] {
                assert_eq!(colours.get(at), Some(&want), "{at} {balance}");
            }
        }
        // Short and nothing shared; short and given some.
        for (balance, want) in [(-4, RED), (-1, YELLOW), (0, YELLOW)] {
            let state = one_planet(&|p| {
                let e = &mut p.economy;
                (e.bio, e.bio_food_needed, e.bio_balance) = (f(2), f(6), f(balance));
            });
            let line = planet_line(&state, EmpireId(1), &Names::default(), (1, 2), [0, 0]);
            let colours = line.unwrap().middle_view.colours;
            assert_eq!(colours["EUINRect@6,1/@1,24"], want, "{balance}");
        }
    }

    #[test]
    fn lists_the_empires_planets() {
        let mut state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
        let me = EmpireId(1);
        let star = moo3_sim::system::StarInfo {
            luminosity_class: "V".into(),
            spectral: "G2".into(),
            temperature: 5800,
            luminosity: moo3_core::Fixed::ONE,
            mass: moo3_core::Fixed::ONE,
            radius: moo3_core::Fixed::ONE,
            first_orbit: 1,
            age: 1000,
        };
        state.galaxy.systems = vec![
            None,
            Some(moo3_sim::system::StarSystem {
                blockaded: Vec::new(),
                old_claims: Vec::new(),
                star,
                planets: vec![planet(2, Some(me)), planet(3, None), planet(5, Some(me))],
            }),
        ]
        .into();
        let listing = |state: &GameState, sort, filters| {
            let picks = PlanetPicks {
                sort,
                view: 0,
                filters,
            };
            planets_list(state, me, &Names::default(), picks)
        };
        let rows = planet_rows(&state, me);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0].cells(),
            ["Star 1 I", "", "5.0", "12", "0", "7", "Revolt"].map(String::from)
        );
        assert_eq!(rows[1].name, "Star 1 III");
        state.galaxy.names = vec!["Alpha".into(), "Beta".into()];
        assert_eq!(planet_rows(&state, me)[1].name, "Beta III");
        // Unsorted, the list still goes by the systems' names.
        let mut two = state.clone();
        two.galaxy.names = vec!["Beta".into(), "Zeta".into(), "Alpha".into()];
        let again = two.galaxy.systems[1].clone();
        two.galaxy.systems.push(again);
        let (_, _, spots) = listing(&two, [0, 0], 1 << 3);
        assert_eq!(spots, [(2, 2), (2, 5), (1, 2), (1, 5)]);
        // By unrest the worst comes first, by name A to Z; each line
        // keeps its star.
        let (view, t, stars) = listing(&state, [7, 1], 1 << 3);
        assert_eq!(view.texts["plsSorRP"], "Unrest");
        assert_eq!(view.texts["plsSorRS"], "Star Name");
        assert_eq!(view.texts["plsSorRV"], "Dominant");
        assert_eq!(t.rows[0][6], "Revolt");
        assert_eq!(stars.iter().map(|s| s.0).collect::<Vec<_>>(), [1, 1]);
        let (_, t, _) = listing(&state, [1, 0], 1 << 3);
        assert_eq!(t.rows[0][0], "Beta I");
        // With the system explored, the list has its uncontrolled planet
        // too, and the filters pick lines out.
        state.fog.explored = vec![0, 1 << 1];
        let (view, t, _) = listing(&state, [0, 0], 0);
        assert_eq!(t.rows.len(), 3);
        assert!(!view.checks[PLANET_FILTERS[2]]);
        let (view, t, _) = listing(&state, [0, 0], 1 << 2);
        assert_eq!(t.rows.len(), 1);
        assert_eq!(t.rows[0][1], "Uncontrolled");
        assert!(view.checks[PLANET_FILTERS[2]]);
        let (_, t, _) = listing(&state, [0, 0], 1);
        assert_eq!(
            t.rows.len(),
            2,
            "the revolting planets, not the uncontrolled one"
        );
        let (_, t, _) = listing(&state, [0, 0], 1 << 5);
        assert_eq!(t.rows.len(), 3, "all in a system the empire holds");
        // A line shows the chosen details for the empire's own planets and
        // the specials for the rest, under the population heading.
        let names = Names::default();
        let own = planet_line(&state, me, &names, (1, 2), [4, 0]).unwrap();
        assert_eq!(own.middle, "PlStInha");
        assert_eq!(own.details, "PlanStat_Det_Military");
        let texts = &own.details_view.texts;
        assert_eq!(texts["@7,22"], "No Planetary Bases");
        assert_eq!(texts["@7,36"], "Orbitals: 0");
        assert_eq!(texts["@7,50"], "Ground Units: 0");
        // Both classes always show, an empty one too.
        let own = planet_line(&state, me, &names, (1, 2), [3, 0]).unwrap();
        let texts = &own.details_view.texts;
        assert_eq!(texts["@7,22"], "Classification 1: No Class");
        assert_eq!(texts["@7,36"], "Classification 2: No Class");
        // The AU line is the planet's tax income (planet slot 33), not the
        // ledger's AU, and cyan only while it sends a gift; its unrest is
        // the highest of its regions, at least 0; its queues show their
        // first items.
        let mut rich = state.clone();
        let index = rich.galaxy.systems[1].as_ref().unwrap();
        let index = index.planets.iter().position(|p| p.orbit == 2).unwrap();
        let p = &mut rich.galaxy.systems[1].as_mut().unwrap().planets[index];
        p.economy.au = 18078;
        p.budget.income = 11838;
        for (r, u) in p.body.regions.iter_mut().zip([-9, -4]) {
            r.unrest = moo3_core::Fixed::from_int(u);
        }
        let building = moo3_sim::shipyard::BuildItem {
            scrap: false,
            design: 0,
            count: 1,
            cost: 100,
            min_turns: 0,
            turns: 0,
            progress: 0,
            building: Some((moo3_sim::modifiers::Tag::new("MassSynt"), 0)),
            troop: false,
            governor: false,
            region: None,
        };
        p.planet_queue = vec![building];
        let line = planet_line(&rich, me, &names, (1, 2), [0, 0]).unwrap();
        assert_eq!(line.middle_view.texts["plstRItm/@44,51"], "11838 AU");
        assert!(!line.middle_view.colours.contains_key("plstRItm/@44,51"));
        assert_eq!(line.middle_view.texts["plstRUnr/@0,53"], "Unrest: 0");
        let queue = &line.details_view.texts;
        assert_eq!(queue["@7,22"], "- Military Queue Empty");
        assert_eq!(queue["@7,36"], "- MassSynt, 0 trn.");
        let p = &mut rich.galaxy.systems[1].as_mut().unwrap().planets[index];
        p.budget.gift = 292;
        p.body.regions[0].unrest = moo3_core::Fixed::from_int(7);
        let line = planet_line(&rich, me, &names, (1, 2), [0, 0]).unwrap();
        assert_eq!(line.middle_view.colours["plstRItm/@44,51"], CYAN);
        assert_eq!(line.middle_view.texts["plstRUnr/@0,53"], "Unrest: 7");
        let other = planet_line(&state, me, &names, (1, 3), [4, 0]).unwrap();
        assert_eq!(other.middle, "PlStUnin");
        assert_eq!(other.details, "PlanStat_Det_Special");
        assert!(other.details_view.texts["@10,1"].starts_with("Population : "));
        // Set Migration is greyed on a planet the empire holds nothing of.
        let star1 = moo3_core::StarId(1);
        assert_eq!(planet_order_shows(&state, me, 2, (1, 3), &[]), None);
        assert_eq!(planet_order(&state, me, 2, (1, 3), &[]), None);
        // Send Colony Ship and Send Outpost Ship put it on the empire's lists
        // of targets with no ship waiting, and take it off again: a second
        // click in the same turn counts the first.
        let colony = |on| Command::SetColonyTarget {
            star: star1,
            orbit: 3,
            on,
        };
        let outpost = |on| Command::SetOutpostTarget {
            star: star1,
            orbit: 3,
            on,
        };
        let press = |s: &GameState, b, queued: &[Command]| planet_order(s, me, b, (1, 3), queued);
        assert_eq!(press(&state, 0, &[]), Some(colony(true)));
        assert_eq!(press(&state, 0, &[outpost(true)]), Some(colony(true)));
        assert_eq!(press(&state, 0, &[colony(true)]), Some(colony(false)));
        assert_eq!(
            press(&state, 0, &[colony(true), colony(false)]),
            Some(colony(true))
        );
        assert_eq!(press(&state, 1, &[colony(true)]), Some(outpost(true)));
        assert_eq!(press(&state, 1, &[outpost(true)]), Some(outpost(false)));
        // One listed in an earlier turn comes off.
        let mut listed = state.clone();
        let setup = moo3_sim::EmpireSetup {
            name: String::new(),
            controller: moo3_sim::Controller::Human,
            start: moo3_sim::StartPreference::Either,
            race: 0,
            banner: Default::default(),
            picks: None,
        };
        let galaxy = moo3_sim::GalaxyConfig::default();
        listed.empires = GameState::with_empires(7, &galaxy, &[setup.clone(), setup]).empires;
        let empire = listed.empires.iter_mut().find(|e| e.id == me).unwrap();
        empire.colony_targets.push(moo3_sim::targets::Target {
            star: star1,
            orbit: 3,
            sent: 40,
        });
        assert_eq!(press(&listed, 0, &[]), Some(colony(false)));
        assert_eq!(press(&listed, 0, &[colony(false)]), Some(colony(true)));
        assert_eq!(press(&listed, 1, &[]), Some(outpost(true)));
        // Its line shows what it is picked for, this turn's clicks included.
        let marks = |queued: &[Command]| {
            let mut line = planet_line(&listed, me, &names, (1, 3), [0, 0]).unwrap();
            mark_planet_line(&mut line, planet_picked_for(&listed, me, (1, 3), queued));
            PLANET_MARKS.map(|(rect, _)| line.view.pictures.contains_key(rect))
        };
        assert_eq!(marks(&[]), [true, false, false]);
        let migrate = Command::SetMigrationTarget {
            star: star1,
            orbit: 3,
            on: true,
        };
        let clicks = [colony(false), outpost(true), migrate];
        assert_eq!(marks(&clicks), [false, true, true]);
        // The star system screen's marks go by the lists alone: a colony
        // ship on its way to a planet on neither shows nothing (`0x48de80`).
        use crate::system_screen::{orbit_marks, OrbitMark};
        let sent = |s: &GameState, queued: &[Command]| {
            let marks = orbit_marks(s, 1, 3, Some(me), queued);
            ["ico_sys_colshipSent", "ico_sys_outshipSent"]
                .map(|p| marks.contains(&OrbitMark::Picture(p)))
        };
        let going = Command::Colonize {
            task_force: moo3_core::TaskForceId(0),
            star: star1,
            orbit: 3,
        };
        let mut unlisted = listed.clone();
        let empire = unlisted.empires.iter_mut().find(|e| e.id == me).unwrap();
        empire.colony_targets.clear();
        unlisted
            .fleets
            .task_forces
            .push(moo3_sim::fleet::TaskForce {
                id: moo3_core::TaskForceId(0),
                owner: me,
                name: String::new(),
                mission: moo3_sim::fleet::COLONY_TASK_FORCE,
                size: 0,
                stealth: 0,
                star: star1,
                rings: Default::default(),
                travel: None,
                route: Vec::new(),
                colonize: Some((star1, 3)),
                disbanded: false,
                disbanding: false,
                scrapping: false,
                troops: Vec::new(),
                expedition: false,
                duty: None,
                last_star: None,
                blocked: false,
                fresh: false,
                strike_orbit: None,
                landings: 0,
            });
        assert!(settling(&unlisted, 1, 3, me, &[]));
        assert_eq!(sent(&unlisted, &[]), [false, false]);
        assert_eq!(sent(&unlisted, &[going]), [false, false]);
        assert_eq!(sent(&unlisted, &[colony(true)]), [true, false]);
        assert_eq!(sent(&listed, &[]), [true, false]);
        assert_eq!(sent(&listed, &clicks), [false, true]);
        // The star system screen's buttons go by the same lists.
        use crate::system_screen::{button_order, force_buttons, SystemView, SEND_COLONY};
        let mut view = SystemView::open(&listed, 1, Some(me));
        (view.planet, view.picked) = (Some(3), None);
        let words = |queued: &[Command]| {
            let b = force_buttons(&listed, Some(me), &names, &view, queued);
            [b.colony, b.outpost]
        };
        let says = |a: &str, b: &str| [(a.to_owned(), true), (b.to_owned(), true)];
        assert_eq!(words(&[]), says("CANCEL COLONY", "SEND OUTPOST"));
        assert_eq!(words(&clicks), says("SEND COLONY", "CANCEL OUTPOST"));
        let click = |queued: &[Command]| {
            button_order(&listed, Some(me), &names, &view, queued, SEND_COLONY)
        };
        assert_eq!(click(&[]), Some(colony(false)));
        assert_eq!(click(&clicks), Some(colony(true)));
        // The Planets tab's button is down for a listed planet.
        let down = |b| planet_order_shows(&listed, me, b, (1, 3), &[]);
        assert_eq!([down(0), down(1)], [Some(true), Some(false)]);
        // Not a planet an empire holds.
        assert_eq!(planet_order(&state, me, 0, (1, 2), &[]), None);
        assert_eq!(planet_order(&state, me, 1, (1, 2), &[]), None);
        assert_eq!(production(&state, me), [24, 0, 14]);
        // Industry is cut to a whole number, food and minerals are rounded:
        // the Evon's 47.78 on turn 1 reads 47 (`qaE_evon_t01.gam`).
        let system = state.galaxy.systems[1].as_mut().unwrap();
        let home = system.planets.iter_mut().find(|p| p.owner == Some(me));
        let ledger = &mut home.unwrap().economy;
        let part = moo3_core::Fixed::from_int(4778).div_int(100);
        (ledger.bio, ledger.minerals, ledger.industry) = (part, part, part);
        let whole = production(&state, me);
        // The other planet makes 12 food and 7 industry.
        assert_eq!(whole, [12 + 48, 48, 7 + 47]);
    }

    #[test]
    fn screens_carry_their_lists() {
        use moo3_sim::{Controller, EmpireSetup, GalaxyConfig};
        let setups: Vec<_> = (0..2)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: i,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let state = GameState::with_empires(9, &GalaxyConfig::default(), &setups);
        let tech = screen_content("Technology_screen", &state, None, &Names::default(), &[]);
        let rects: Vec<_> = tech.tables.iter().map(|t| t.rect).collect();
        assert_eq!(rects, ["SchoolsR"]);
        assert!(tech.view.hide.iter().any(|h| h == "SchlFndR"));
        assert!(tech.view.texts.contains_key("RPAvailR/EUINRect@275,0"));
        // Knowing no one, an empire analyses itself.
        let me = shown_empire(&state, None).unwrap_or(EmpireId(0));
        assert_eq!(analysed_empire(&state, me), me);
        let seen = |e| victory_view(&state, None, e, &Names::default(), &[]);
        assert!(seen(me).is_some());
        let stranger = state
            .empires
            .iter()
            .map(|e| e.id)
            .find(|&e| e != me)
            .unwrap();
        assert!(seen(stranger).is_none());
        let victory = screen_content("Victory_screen", &state, None, &Names::default(), &[]);
        // About itself: its own ships on both sides, no allies.
        assert_eq!(
            victory.view.values["Theirs: %numShips%"],
            victory.view.values["Ours: %numShips%"]
        );
        assert_eq!(victory.view.texts["StgAllsR#2"], "None");
        assert_eq!(victory.view.texts["CurrRelR#2"], "N/A");
        let yards = screen_content("ShipDesignScreen", &state, None, &Names::default(), &[]);
        let shown = &state.empires[shown_empire(&state, None).map_or(0, |e| e.0 as usize)];
        let live = shown.designs.iter().filter(|d| !d.deleted).count();
        assert_eq!(yards.tables[0].rows.len(), live);
        let planets = screen_content("Planets_Screen", &state, None, &Names::default(), &[]);
        assert_eq!(
            planets.tables[0].headings.len(),
            planets.tables[0].columns.len()
        );
        assert!(
            screen_content("Nothing", &state, None, &Names::default(), &[])
                .tables
                .is_empty()
        );
    }

    #[test]
    fn the_ledger_lines_and_balances() {
        use moo3_sim::{Controller, EmpireSetup, GalaxyConfig};
        let setups: Vec<_> = (0..2)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: i,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut state = GameState::with_empires(9, &GalaxyConfig::default(), &setups);
        let me = state.empires[0].id;
        state.empires[0].ledger.taxes = 30;
        state.empires[0].ledger.start_treasury = 100;
        state.empires[0].trade_income = -4;
        state.empires[0].labour_income = 20;
        state.empires[0].maintenance = 3;
        let (income, expenses) = ledger(&state, me, &[]);
        assert_eq!(income, [30, 0, 0, 0, 20, 0, 0]);
        assert_eq!(expenses[6], 4, "a trade deficit is tribute paid");
        state.empires[0].tribute_item = 6;
        state.empires[0].tribute_received = 9;
        let (income, expenses) = ledger(&state, me, &[]);
        assert_eq!(expenses[6], 10, "and item 7");
        assert_eq!(income[3], 9, "tribute received");
        state.empires[0].tribute_item = 0;
        state.empires[0].tribute_received = 0;
        assert_eq!(expenses[0], 3, "military maintenance is item 9");
        state.empires[0].labour_income = 0;
        state.empires[0].maintenance = 0;
        let names = Names {
            income_lines: vec!["Gold".into(), "Silver".into()],
            totals: ["In".into(), "Out".into()],
            ..Names::default()
        };
        let finance = screen_content("BudgetScreen", &state, Some(me), &names, &[]);
        let rows: Vec<_> = finance.tables[0]
            .rows
            .iter()
            .map(|r| r[0].as_str())
            .collect();
        assert_eq!(rows, ["Gold", "Silver", "3", "4", "5", "6", "7", "In"]);
        assert_eq!(finance.tables[0].rows[7][1], "30 AU");
        assert_eq!(finance.tables[1].rows[9], ["Out", "4 AU"]);
        let v = &finance.view.values;
        assert_eq!(v["TREASURY BALANCE AT END OF CYCLE:  %value% AU"], "126");
        assert_eq!(v["NET SURPLUS/DEFICIT THIS CYCLE:  %value% AU"], "26");
        assert_eq!(v["AVAILABLE BALANCE FOR THIS CYCLE:  %value% AU"], "130");
        // Thousands are set apart, in the rows and the balances.
        state.empires[0].ledger.taxes = 47_237;
        state.empires[0].ledger.start_treasury = -1_857_562;
        let finance = screen_content("BudgetScreen", &state, Some(me), &names, &[]);
        assert_eq!(finance.tables[0].rows[0][1], "47,237 AU");
        let v = &finance.view.values;
        let begins = "TREASURY BALANCE AT BEGINNING OF CYCLE:  %value% AU";
        assert_eq!(v[begins], "-1,857,562");
    }

    #[test]
    fn productivity_adds_a_half_before_it_rounds() {
        let part = |n: i64| moo3_core::Fixed::from_int(n).div_int(1000);
        let (original, newer) = (moo3_sim::Edition::Original, moo3_sim::Edition::V1_3);
        let full = |f: i64| productivity_words(part(5000), part(5000), part(f), original);
        assert_eq!(full(1472), "148%");
        assert_eq!(full(1477), "148%");
        // Exactly a half goes to the even number.
        assert_eq!(full(1000), "100%");
        // With jobs left over it is how many of them are filled.
        let words = productivity_words(part(4000), part(5000), part(1472), original);
        assert_eq!(words, "80%");
        // In 1.3 it is rounded once.
        let words = productivity_words(part(5000), part(5000), part(1472), newer);
        assert_eq!(words, "147%");
        for (n, was, is) in [(0.1837, "19%", "18%"), (0.4239, "43%", "42%")] {
            assert_eq!((&*percent(n, original), &*percent(n, newer)), (was, is));
        }
    }

    #[test]
    fn rows_under_the_mouse() {
        let mut t = Table::new("R", &[0], &["A"]);
        t.rows = vec![vec!["x".into()], vec!["y".into()]];
        crate::screen::take_pressed();
        assert_eq!(t.row_at(100.0, 100.0 + TOP + 5.0), None);
        assert_eq!(crate::screen::take_pressed(), None);
        assert_eq!(t.row_at(100.0, 100.0 + TOP + LINE + 1.0), Some(0));
        // A row picked sounds as the original's lists do.
        assert_eq!(
            crate::screen::take_pressed(),
            Some(crate::screen::LIST_PICK)
        );
        assert_eq!(t.row_at(100.0, 100.0 + TOP + 2.0 * LINE + 1.0), Some(1));
        assert_eq!(t.row_at(100.0, 100.0 + TOP + 3.0 * LINE + 1.0), None);
    }

    /// A game whose player's schools are the original's six, evenly shared,
    /// with research points to share.
    fn six_schools() -> GameState {
        six_schools_in(moo3_sim::Edition::Original)
    }

    /// [`six_schools`] in a game of `edition`.
    fn six_schools_in(edition: moo3_sim::Edition) -> GameState {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let rules = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
        let g = rules.game_rules().unwrap();
        let config = moo3_sim::GalaxyConfig {
            edition,
            star_count: 40,
            systems: Some(std::sync::Arc::new(g.stars.clone())),
            races: Some(moo3_sim::RaceRules::new(&g, 1)),
            ..Default::default()
        };
        let setup = moo3_sim::EmpireSetup {
            name: "E".into(),
            controller: moo3_sim::Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        };
        let mut state = GameState::with_empires(5, &config, &[setup]);
        let races = std::sync::Arc::make_mut(state.races.as_mut().unwrap());
        races.research.schools = ["BS", "EB", "EN", "MC", "PS", "SS"]
            .map(|id| moo3_sim::research::SchoolRule { id: id.into() })
            .to_vec();
        let e = &mut state.empires[1];
        e.research = 600;
        e.tech.schools = [17, 17, 17, 17, 16, 16]
            .map(|slider| moo3_sim::research::School {
                slider,
                locked: false,
                allocation: 100,
            })
            .to_vec();
        state
    }

    #[test]
    fn research_shares_stay_at_100() {
        let state = six_schools();
        let e = &state.empires[1];
        // In the list's order: Economics, Mathematics, Energy, Biology,
        // Physical, Social.
        let listed = |s: &[u8]| -> Vec<u8> { school_order(&state).iter().map(|&k| s[k]).collect() };
        let step = |e: &moo3_sim::Empire, shares: &mut [u8], row: usize, up: bool| {
            let now = school_share(&state, shares, row).unwrap();
            let to = if up { now + 1 } else { now.saturating_sub(1) };
            set_school(&state, e, shares, row, to, &[]);
        };
        let mut shares = school_shares(&state, e, &[]);
        assert_eq!(listed(&shares), [17, 17, 17, 17, 16, 16]);
        for _ in 0..5 {
            step(e, &mut shares, 5, true);
            assert_eq!(shares.iter().map(|&s| u32::from(s)).sum::<u32>(), 100);
        }
        assert_eq!(listed(&shares), [12, 17, 17, 17, 16, 21]);
        // Closing the screen orders all six, and each moves the others
        // again, as in the original: this is what it opens on next.
        let orders = school_orders(&state, e, &shares);
        assert_eq!(orders.len(), 6);
        let kept = school_shares(&state, e, &orders);
        assert_eq!(kept.iter().map(|&s| u32::from(s)).sum::<u32>(), 100);
        assert_eq!(listed(&kept), [15, 16, 16, 16, 16, 21]);
        // Held at either end, nothing passes 0 or 100.
        for up in [true, false] {
            for _ in 0..150 {
                step(e, &mut shares, 0, up);
                assert_eq!(shares.iter().map(|&s| u32::from(s)).sum::<u32>(), 100);
            }
            assert_eq!(listed(&shares)[0], if up { 100 } else { 0 });
        }
        // Without research points the arrows do nothing.
        let mut poor = e.clone();
        poor.research = 0;
        let before = shares.clone();
        step(&poor, &mut shares, 0, true);
        assert_eq!(shares, before);
    }

    #[test]
    fn a_locked_school_keeps_its_share() {
        let state = six_schools();
        let e = &state.empires[1];
        let names = Names::default();
        let ticks = |queued: &[Command]| -> Vec<bool> {
            let shares = school_shares(&state, e, queued);
            let lines = school_lines(&state, e, &names, &shares, queued);
            lines.iter().map(|v| v.checks[SCHOOL_LOCK]).collect()
        };
        let mut queued = vec![lock_school(&state, e, 0, &[]).unwrap()];
        assert_eq!(ticks(&queued), [true, false, false, false, false, false]);
        // The first line, which would have given, now gives nothing.
        let mut shares = school_shares(&state, e, &queued);
        set_school(&state, e, &mut shares, 5, 21, &queued);
        let of = |s: &[u8], row| school_share(&state, s, row).unwrap();
        assert_eq!([0, 1, 5].map(|r| of(&shares, r)), [17, 15, 21]);
        // Nor when the turn plays the orders, lock first.
        queued.extend(school_orders(&state, e, &shares));
        assert_eq!(of(&school_shares(&state, e, &queued), 0), 17);
        // A second press lets it go.
        queued.push(lock_school(&state, e, 0, &queued).unwrap());
        assert_eq!(ticks(&queued), [false; 6]);
    }

    /// [`six_schools_in`] with a field of study in each school, to see where
    /// the points go.
    fn six_fields(edition: moo3_sim::Edition) -> GameState {
        let mut state = six_schools_in(edition);
        let races = std::sync::Arc::make_mut(state.races.as_mut().unwrap());
        let first = races.research.fields[0].clone();
        races.research.fields = (0..6)
            .map(|k| moo3_sim::research::FieldRule {
                id: format!("Fld{k}"),
                school: Some(k),
                ..first.clone()
            })
            .collect();
        let rules = races.research.clone();
        let e = &mut state.empires[1];
        let held = e.tech.fields[0];
        e.tech.fields = vec![held; 6];
        e.tech.allocate(&rules, e.research, false);
        state
    }

    /// A game of 1.3 keeps the shares as the closed screen showed them, where
    /// one of the original's moves them again (original bug 144).
    #[test]
    fn closing_the_technology_screen_keeps_the_shares_in_1_3() {
        use moo3_sim::{CommandBuffer, Edition, Issuer};
        // Presses on the lines' arrows, and the lines locked before them.
        type Presses = [(usize, i16)];
        let cases: [(&[usize], &Presses); 5] = [
            (&[], &[(5, 5)]),
            (&[], &[(0, 30), (3, -9), (5, 2)]),
            (&[0], &[(5, 5)]),
            (&[0, 4], &[(2, 40), (1, -3)]),
            (&[0, 1, 2, 3, 4], &[(5, 3)]),
        ];
        let mut moved = 0;
        for edition in Edition::ALL {
            let state = six_fields(edition);
            let e = &state.empires[1];
            for (locks, presses) in cases {
                let mut queued = Vec::new();
                for &row in locks {
                    queued.push(lock_school(&state, e, row, &queued).unwrap());
                }
                let mut shown = school_shares(&state, e, &queued);
                for &(row, by) in presses {
                    for _ in 0..by.abs() {
                        let now = school_share(&state, &shown, row).unwrap();
                        let to = (i16::from(now) + by.signum()).clamp(0, 100) as u8;
                        set_school(&state, e, &mut shown, row, to, &queued);
                    }
                }
                let sum: u32 = shown.iter().map(|&s| u32::from(s)).sum();
                assert_eq!(sum, 100);
                queued.extend(school_orders(&state, e, &shown));
                // While they wait, and when the screen closes a second time.
                let waiting = school_shares(&state, e, &queued);
                let mut again = queued.clone();
                again.extend(school_orders(&state, e, &waiting));
                let twice = school_shares(&state, e, &again);

                let mut played = state.clone();
                let mut b = CommandBuffer::new(Issuer::Empire(e.id), state.turn);
                for c in &queued {
                    b.push(c.clone());
                }
                assert!(played.advance(&[b]).rejected.is_empty());
                let kept = school_shares(&played, &played.empires[1], &[]);
                assert_eq!(kept, waiting, "{edition:?} {locks:?}");
                if edition.is_original() {
                    moved += usize::from(kept != shown);
                    continue;
                }
                assert_eq!((&kept, &twice), (&shown, &shown), "{locks:?} {presses:?}");
                // This turn's points went by them: the same turn as if the
                // empire had had those shares as it opened.
                let mut had = state.clone();
                let rules = state.races.as_ref().unwrap().research.clone();
                let tech = &mut had.empires[1].tech;
                for (k, s) in tech.schools.iter_mut().enumerate() {
                    s.slider = shown[k];
                }
                for &row in locks {
                    tech.schools[rules.school_order()[row]].locked = true;
                }
                tech.allocate(&rules, e.research, false);
                had.advance(&[]);
                assert_eq!(had.empires[1].tech, played.empires[1].tech);
                assert_ne!(tech_points(&state), tech_points(&played));
            }
        }
        assert!(moved > 0, "the original moves some");
    }

    fn tech_points(state: &GameState) -> Vec<(u8, i64)> {
        let fields = &state.empires[1].tech.fields;
        fields.iter().map(|f| (f.level, f.points)).collect()
    }

    /// The items' turns leave a project's roll out in a game of 1.3.
    #[test]
    fn research_items_say_the_turns_of_their_version() {
        for (edition, turns) in [
            (moo3_sim::Edition::Original, "11"),
            (moo3_sim::Edition::V1_3, "2"),
        ] {
            let mut state = six_schools_in(edition);
            let app = &mut state.empires[1].tech.apps[0];
            app.project = Some(moo3_sim::projects::Project {
                state: moo3_sim::projects::state::AVAILABLE,
                cost: 74,
                percent: 22,
                points: 48,
                funding: 5,
                slack: 12,
                ..Default::default()
            });
            let items = research_items(&state, &state.empires[1], &Names::default(), None);
            assert_eq!(items[0].texts[RESEARCH_ITEM], turns);
        }
    }

    #[test]
    fn the_star_panel_lists_empires_and_no_planets() {
        let mut state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
        let star = 0;
        state.galaxy.systems = vec![Some(moo3_sim::system::StarSystem {
            blockaded: Vec::new(),
            old_claims: Vec::new(),
            star: moo3_sim::system::StarInfo {
                luminosity_class: "V".into(),
                spectral: "G2".into(),
                temperature: 5800,
                luminosity: moo3_core::Fixed::ONE,
                mass: moo3_core::Fixed::ONE,
                radius: moo3_core::Fixed::ONE,
                first_orbit: 1,
                age: 1000,
            },
            planets: vec![planet(2, None), planet(4, Some(EmpireId(1)))],
        })]
        .into();
        for i in 0..2 {
            let computer = moo3_sim::empire::Controller::Ai;
            let e = moo3_sim::empire::Empire::new(EmpireId(i), String::new(), computer, 0, None);
            state.empires.push(e);
        }
        // A planet nobody owns, a region of which is an empire's.
        let held = planet(5, None);
        let system = state.galaxy.systems[star].as_mut().unwrap();
        system.planets.push(held);
        let region = &mut system.planets[2].body.regions[0];
        region.population = moo3_core::Fixed::ONE;
        region.holder = Some(EmpireId(1));
        // The panel counts them for whoever looks, explored or not, and
        // lists no planet.
        let civs = system_civs(&state, star, Some(EmpireId(0)));
        let counts = |c: &CivLine| (c.owner, c.colonies, c.outposts, c.ships);
        assert_eq!(
            civs.iter().map(counts).collect::<Vec<_>>(),
            [(EmpireId(1), 1, 1, 0)]
        );
        let content = system_content(&state, star, Some(EmpireId(1)));
        assert!(content.tables.is_empty());
        assert_eq!(content.view.texts["Top#2"], "G2 V (Yellow Dwarf)");
        // Nobody gathers forces there: both buttons are grey.
        assert_eq!(content.view.buttons.get(DEPLOY), Some(&3));
        assert_eq!(content.view.buttons.get(GROUND_TRANSPORT), Some(&3));
    }

    /// In 1.3 the panel counts planets found and ships seen. An empire met
    /// keeps its line at a star not explored, which the map names for it.
    #[test]
    fn the_star_panel_in_1_3_tells_what_was_found() {
        let (mut state, me) = four_holders(0);
        state.empires = crate::orders::tests::game().empires;
        state.fleets.ships.clear();
        state.fleets.task_forces.clear();
        state.fog.explored = vec![0];
        let them = EmpireId(2);
        let lines = |s: &GameState, who| {
            let civs = system_civs(s, 0, who).into_iter();
            civs.map(|c| (c.owner, c.planets(), c.ships))
                .collect::<Vec<_>>()
        };
        let all = vec![
            (me, "Planets: 1, 0".to_owned(), 0),
            (them, "Planets: 1, 0".to_owned(), 0),
        ];
        assert_eq!(lines(&state, Some(me)), all);
        state.edition = moo3_sim::Edition::V1_3;
        assert_eq!(lines(&state, Some(me)), all[..1], "never met");
        assert_eq!(lines(&state, None), all, "someone who only watches");
        crate::personnel::tests::meet(&mut state, me, them);
        let unknown = (them, "Planets: ?, ?".to_owned(), 0);
        assert_eq!(lines(&state, Some(me)), [all[0].clone(), unknown]);
        let GameState { fog, galaxy, .. } = &mut state;
        assert!(fog.explore(galaxy, me, moo3_core::StarId(0)));
        assert_eq!(lines(&state, Some(me)), all);
    }

    #[test]
    fn the_star_panel_counts_every_empires_system_ships_and_task_forces() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let star = state.empires[1].home.unwrap();
        let at = star.0 as usize;
        let ships = |state: &GameState, e| {
            let civs = system_civs(state, at, Some(me));
            civs.iter().find(|c| c.owner == e).map_or(0, |c| c.ships)
        };
        let before = ships(&state, me);
        let kind = |state: &GameState, e: EmpireId, kind| {
            let designs = &state.empire(e).unwrap().designs;
            designs.iter().position(|d| d.kind == kind).unwrap() as u16
        };
        use moo3_sim::fleet::HullKind;
        let mut add = |e, k, task_force| {
            let design = kind(&state, e, k);
            let mut ship = state.fleets.ships[0].clone();
            ship.id = moo3_core::ShipId(state.fleets.ships.len() as u32);
            (ship.owner, ship.design, ship.star) = (e, design, star);
            ship.task_force = task_force;
            state.fleets.ships.push(ship);
        };
        // A star ship waiting in the reserve is not at the star; a system
        // ship is, and so is another empire's.
        add(me, HullKind::Star, None);
        add(me, HullKind::System, None);
        add(EmpireId(2), HullKind::System, None);
        assert_eq!(ships(&state, me), before + 1);
        assert_eq!(ships(&state, EmpireId(2)), 1);
        // The New Orions, empire 0, are listed at their star too.
        let orion = state.galaxy.orion.unwrap().0 as usize;
        assert!(system_civs(&state, orion, Some(me))
            .iter()
            .any(|c| c.owner == EmpireId(0)));
        // The buttons are lit where the empire gathers its fleets, not at
        // every star of its own.
        let lit = |state: &GameState, star: usize| {
            let c = system_content(state, star, Some(me));
            !c.view.buttons.contains_key(DEPLOY)
        };
        assert!(lit(&state, at));
        let other = (0..state.galaxy.systems.len())
            .find(|&i| {
                i != at
                    && state.galaxy.systems[i]
                        .as_ref()
                        .is_some_and(|s| !s.planets.is_empty())
            })
            .unwrap();
        state.galaxy.systems[other].as_mut().unwrap().planets[0].owner = Some(me);
        assert!(!lit(&state, other));
    }

    #[test]
    fn an_unexplored_star_is_marked_by_its_class_not_its_name() {
        use moo3_sim::galaxy::StarKind;
        let mut state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
        let me = EmpireId(1);
        let stars = state.galaxy.stars.len();
        let star = (0..stars)
            .find(|&i| {
                state.galaxy.stars[i].kind == StarKind::Normal && !panel_opens(&state, i, Some(me))
            })
            .unwrap();
        state.galaxy.names = (0..stars).map(|i| format!("Star {i}")).collect();
        state.galaxy.systems.resize(stars, None);
        state.galaxy.systems[star] = Some(moo3_sim::system::StarSystem {
            blockaded: Vec::new(),
            old_claims: Vec::new(),
            star: moo3_sim::system::StarInfo {
                luminosity_class: "II".into(),
                // As the original's saves have it, without the digit.
                spectral: "B".into(),
                temperature: 26000,
                luminosity: moo3_core::Fixed::ONE,
                mass: moo3_core::Fixed::ONE,
                radius: moo3_core::Fixed::ONE,
                first_orbit: 1,
                age: 1000,
            },
            planets: Vec::new(),
        });
        let class = "B2 II (Blue-White Bright Giant)";
        assert_eq!(marker_words(&state, star, Some(me)), class);
        let name = state.galaxy.names[star].clone();
        // A neutron star or a black hole always gives its name.
        state.galaxy.stars[star].kind = StarKind::NeutronStar;
        assert_eq!(marker_words(&state, star, Some(me)), name);
        state.galaxy.stars[star].kind = StarKind::Normal;
        let GameState { fog, galaxy, .. } = &mut state;
        fog.explore(galaxy, me, moo3_core::StarId(star as u32));
        assert_eq!(marker_words(&state, star, Some(me)), name);
    }

    #[test]
    fn the_ring_round_a_star_takes_its_holders_colours() {
        let civ = |owner, colonies| CivLine {
            owner: EmpireId(owner),
            name: String::new(),
            flag: 0,
            colour: owner as u8,
            colonies,
            outposts: 0,
            ships: 0,
            unexplored: false,
        };
        let mut ring = crate::image::Image::new(39, 39);
        ring.rgba.fill(255);
        let white = ring.clone();
        // Nobody's planets leave it white.
        domination_ring(&mut ring, 4, &[civ(1, 0)]);
        assert_eq!(ring.rgba, white.rgba);
        let Some(c) = crate::scene::player_colour(1) else {
            return;
        };
        let rgb = [0, 1, 2].map(|k| (c[k] * 255.0).round() as u8);
        domination_ring(&mut ring, 4, &[civ(1, 1)]);
        let at = |x: usize, y: usize| &ring.rgba[(y * 39 + x) * 4..][..3];
        // A quarter, from the right down to the foot.
        assert_eq!(at(32, 32), rgb);
        assert_eq!(at(6, 32), [255; 3]);
        assert_eq!(at(32, 6), [255; 3]);
    }

    #[test]
    fn only_stars_the_map_names_open_the_system_panel() {
        let mut state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
        let me = EmpireId(0);
        // An unexplored star no one holds (as the turn-100 neutron star):
        // ring and name only.
        let star = state
            .galaxy
            .stars
            .iter()
            .map(|s| s.id)
            .find(|&id| {
                !state.fog.is_explored(me, id)
                    && state
                        .galaxy
                        .systems
                        .get(id.0 as usize)
                        .and_then(|s| s.as_ref())
                        .is_none_or(|s| s.planets.iter().all(|p| p.owner.is_none()))
            })
            .expect("an unexplored star");
        let at = star.0 as usize;
        assert!(!panel_opens(&state, at, Some(me)));
        // Watching (no player), every star opens it.
        assert!(panel_opens(&state, at, None));
        // Once explored it opens.
        let GameState { fog, galaxy, .. } = &mut state;
        assert!(fog.explore(galaxy, me, star));
        assert!(panel_opens(&state, at, Some(me)));
    }

    #[test]
    fn the_panel_title_gives_the_stars_class_in_words() {
        let info = |spectral: &str, lum: &str| moo3_sim::system::StarInfo {
            luminosity_class: lum.into(),
            spectral: spectral.into(),
            temperature: 5800,
            luminosity: moo3_core::Fixed::ONE,
            mass: moo3_core::Fixed::ONE,
            radius: moo3_core::Fixed::ONE,
            first_orbit: 1,
            age: 1000,
        };
        assert_eq!(star_class(&info("G2", "V")), "G2 V (Yellow Dwarf)");
        assert_eq!(star_class(&info("M5", "III")), "M5 III (Red Giant)");
        assert_eq!(star_class(&info("K0", "IV")), "K0 IV (Orange Sub Giant)");
    }

    #[test]
    fn relations_take_the_legends_names() {
        use moo3_sim::diplomacy::{self as d, Message, Party, Stance};
        let party = |id| Party {
            id: EmpireId(id),
            species: 0,
            government: 0,
            no_slaves: false,
            mods: Default::default(),
            gross_product: 0,
            research: 0,
            taxes: 0,
            series: 0,
            member: false,
            stars: Default::default(),
        };
        let mut r = d::new_relation(&Default::default(), &party(1), &party(2), 1);
        assert_eq!(stance_label(&r), "Diplomatic Channels");
        r.trade.push(Message::new(
            d::ECONOMIC_TRADE,
            EmpireId(1),
            EmpireId(2),
            0,
            false,
        ));
        assert_eq!(stance_label(&r), "Trade Agreement");
        // The stance alone names no treaty.
        r.stance = Stance::Treaty;
        assert_eq!(stance_label(&r), "Trade Agreement");
        r.treaty = Some(Message::new(
            d::NON_AGGRESSION_PACT,
            EmpireId(1),
            EmpireId(2),
            0,
            false,
        ));
        assert_eq!(stance_label(&r), "Non-Aggression Pact");
        r.treaty = Some(Message::new(
            d::FULL_ALLIANCE,
            EmpireId(1),
            EmpireId(2),
            0,
            false,
        ));
        assert_eq!(stance_label(&r), "Alliance");
        let declared = Message::new(d::DECLARE_WAR, EmpireId(1), EmpireId(2), 0, false);
        r.war_declaration = Some(declared);
        assert_eq!(stance_label(&r), "At War");
        r.war_declaration = None;
        r.stance = Stance::War;
        assert_eq!(stance_label(&r), "At War");
        // With no contacts every cell and line is left out.
        let state = GameState::new(3, &moo3_sim::GalaxyConfig::default());
        let mut view = View::default();
        foreign_office(&state, EmpireId(1), &Names::default(), &mut view);
        assert_eq!(view.hide.len(), 32);
    }

    #[test]
    fn the_overview_compares_two_empires() {
        use moo3_sim::diplomacy::{self as d, Party};
        use moo3_sim::{Controller, EmpireSetup, GalaxyConfig};
        let setups: Vec<_> = (0..4)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: 0,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut state = GameState::with_empires(5, &GalaxyConfig::default(), &setups);
        let party = |id| Party {
            id: EmpireId(id),
            species: 0,
            government: 0,
            no_slaves: false,
            mods: Default::default(),
            gross_product: 0,
            research: 0,
            taxes: 0,
            series: 0,
            member: false,
            stars: Default::default(),
        };
        let me = EmpireId(1);
        // In contact with 3 and 0 (empire order), not with 2.
        state.diplomacy.relations = vec![
            d::new_relation(&Default::default(), &party(0), &party(1), 1),
            d::new_relation(&Default::default(), &party(1), &party(3), 1),
        ];
        // Empire order, itself among them; the first opens.
        let list = |state: &GameState| -> Vec<u32> {
            let all = analysable_empires(state, me);
            all.into_iter().map(|e| e.0).collect()
        };
        assert_eq!(list(&state), [0, 1, 3]);
        assert_eq!(analysed_empire(&state, me), EmpireId(0));
        // Contact lost, the record stays, but not in the foreign office;
        // a dead empire goes.
        state.diplomacy.relations[0].contact = 0;
        assert_eq!(list(&state), [0, 1, 3]);
        let met = crate::diplomacy_screen::diplomacy_empires(&state, me);
        assert_eq!(met, [EmpireId(3)]);
        state.empires[0].alive = false;
        assert_eq!(list(&state), [1, 3]);
        assert_eq!(analysed_empire(&state, me), me);
        state.empires[0].alive = true;

        let names = Names::default();
        let them = EmpireId(3);
        assert!(victory_view(&state, Some(me), EmpireId(2), &names, &[]).is_none());
        let r = &mut state.diplomacy.relations[1];
        r.stance = d::Stance::War;
        r.sides[0].border_policy = d::QUIET_FRONT;
        r.sides[1].border_policy = d::TOTAL_WAR_FRONT;
        let seen = |state: &GameState, queued: &[Command]| {
            victory_view(state, Some(me), them, &names, queued).unwrap()
        };
        let v = seen(&state, &[]);
        assert_eq!(v.texts[ANALYSED_BOX], state.empires[3].name);
        assert_eq!(v.texts["CRelStaR#2"], "At War");
        assert_eq!(v.texts["IntRateR#2"], "0.06%");
        assert_eq!(v.texts["OrSnStsR#2"], {
            let seat = state.senate.seat(them) + 1;
            ["Not a Senate member", "Observing member", "Voting member"][seat as usize]
        });
        // Theirs to us on the left, ours to them in the box, and an order
        // that waits shows at once.
        assert_eq!(v.texts["RulsEngR#2"], "Total War");
        assert_eq!(v.texts[ENGAGEMENT_BOX], "Quiet Front");
        let order = |empire, policy| Command::SetBorderPolicy { empire, policy };
        let queued = [order(them, 2), order(them, 1), order(EmpireId(0), 2)];
        assert_eq!(engagement(&state, me, them, &queued), Some(1));
        assert_eq!(engagement(&state, me, me, &queued), None);
        let v = seen(&state, &queued);
        assert_eq!(v.texts[ENGAGEMENT_BOX], "Defensive Front");
        assert_eq!(engagement_lines(&names).len(), ENGAGEMENTS);
        // So do the player's own policies, picked on other screens, but not
        // in the lines of another empire.
        let policies = [
            Command::SetWarFooting { level: 4 },
            Command::SetWarFooting { level: 2 },
            Command::SetForcedLabour { allowed: false },
            Command::SetGovernment { government: 6 },
        ];
        let lines = |of, queued: &[Command]| {
            let v = victory_view(&state, Some(me), of, &names, queued).unwrap();
            ["M-PEconR#2", "FLUPolcR#2", "GovTypeR#2"].map(|k| v.texts[k].clone())
        };
        assert_eq!(lines(me, &[])[..2], ["Peace & Prosperity", "Allowed"]);
        let picked = ["Limited War", "Disallowed", moo3_sim::government::NAMES[6]];
        assert_eq!(lines(me, &policies), picked);
        assert_eq!(lines(them, &policies), lines(them, &[]));
        // A debt shows its own rate, in red.
        state.empires[3].treasury = -1;
        let v = seen(&state, &[]);
        assert_eq!(v.texts["IntRateR#2"], "-0.08%");
        assert_eq!(v.colours["IntRateR#2"], DEBT);

        // The friends and foes of 1: 3 is at war with it, 0 allied.
        let mut now = moo3_sim::events::PowerTurn::default();
        now.ranks[..4].copy_from_slice(&[2, 3, 4, 1]);
        state.events.history = vec![now];
        let treaty = d::Message::new(d::FULL_ALLIANCE, EmpireId(0), me, 3, false);
        state.diplomacy.relations[0].stance = d::Stance::Treaty;
        state.diplomacy.relations[0].treaty = Some(treaty);
        let name = |i: usize| vec![state.empires[i].name.clone()];
        assert_eq!(friends_and_foes(&state, me), (name(0), name(3)));
        // Level with a lower empire, 3 goes unnamed, as in the original.
        let level = |ranks: [u8; 4]| {
            let mut s = state.clone();
            s.events.history[0].ranks[..4].copy_from_slice(&ranks);
            friends_and_foes(&s, me)
        };
        assert_eq!(level([1, 3, 4, 1]), (name(0), vec![]));
        // Only the first six places are looked at.
        assert_eq!(level([7, 1, 2, 6]), (vec![], name(3)));
        // 1.3 names both.
        state.edition = moo3_sim::Edition::V1_3;
        assert_eq!(friends_and_foes(&state, me), (name(0), name(3)));
        state.events.history[0].ranks[..4].copy_from_slice(&[1, 3, 4, 1]);
        assert_eq!(friends_and_foes(&state, me), (name(0), name(3)));
    }

    #[test]
    fn the_history_list_is_the_power_graphs() {
        use moo3_sim::{Controller, EmpireSetup, GalaxyConfig};
        let setups: Vec<_> = (0..5)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: 0,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut state = GameState::with_empires(5, &GalaxyConfig::default(), &setups);
        // 1 met 4 and lost it again, then 2, which broke away later, and
        // 0; never 3.
        let turn = |planets: [u32; 5], met: u32| {
            let mut t = moo3_sim::events::PowerTurn::default();
            t.planets[..5].copy_from_slice(&planets);
            t.met[1] = met;
            t
        };
        state.events.history = vec![
            turn([3, 1, 0, 1, 1], 1 << 4),
            turn([3, 1, 2, 1, 1], 1 << 2),
            turn([3, 1, 2, 1, 1], 1 | 1 << 2),
        ];
        let list: Vec<u32> = history_empires(&state, EmpireId(1))
            .into_iter()
            .map(|e| match e {
                Shown::Empire(e) => e.0,
                Shown::Fallen(_) => 99,
            })
            .collect();
        assert_eq!(list, [0, 1, 4, 2]);
        // Before it met anyone, itself.
        state.events.history.clear();
        let alone = [Shown::Empire(EmpireId(1))];
        assert_eq!(history_empires(&state, EmpireId(1)), alone);
    }

    #[test]
    fn the_status_tab_tells_only_the_players_own_part() {
        use moo3_sim::antarans::{phase, Expedition};
        use moo3_sim::{Controller, EmpireSetup, GalaxyConfig};
        let setups: Vec<_> = (0..3)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: 0,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut state = GameState::with_empires(5, &GalaxyConfig::default(), &setups);
        let me = EmpireId(1);
        let names = Names::default();
        let mut now = moo3_sim::events::PowerTurn::default();
        now.power[1] = moo3_core::Fixed::parse_decimal("123.9").unwrap();
        now.ranks[1] = 3;
        state.events.history = vec![now];
        state.senate.shares[1] = 42;
        // The Guardian and another empire have found two: no word of it.
        state.antarans.claimed = [true, true, false, false, false];
        state.antarans.holders[0] = vec![moo3_sim::guardian::NOBODY];
        state.antarans.holders[1] = vec![EmpireId(2)];
        let out = |empire, phase, finds| Expedition {
            task_force: moo3_core::TaskForceId(90),
            empire,
            phase,
            finds,
            brought: false,
            countdown: 0,
        };
        state.antarans.expeditions = vec![
            out(me, phase::DESTINATION, 0),
            out(EmpireId(2), phase::TRAVEL, 0),
            out(me, phase::DESTINATION, 0),
            out(me, phase::INBOUND, 0),
            out(me, phase::ARCHEOLOGY, 1),
            out(me, phase::ARCHEOLOGY, 2),
        ];
        let c = victory_status(&state, Some(me), &names, 1).view;
        // Every other empire, the New Orions in the first slot too.
        assert_eq!(state.empires.len(), 4);
        assert_eq!(c.texts["CivsLftR"], "3");
        assert_eq!(c.texts["VotePctR"], "42%");
        assert_eq!(c.texts["VctScreR"], "123");
        assert_eq!(c.texts["VictPosR"], "3");
        for k in 0..5 {
            assert_eq!(c.texts[&format!("AntrnX{k}R#2")], "Not Discovered");
        }
        assert_eq!(c.texts[EXPEDITION_BOX], "Squadron");
        // Numbered over all the phases, a line each.
        let rows = expedition_rows(&state, &names, me);
        assert!(rows[0].1.is_empty());
        assert_eq!(
            rows[1].1,
            [
                "Antaran Task Force 1: 0 ships remaining",
                "Antaran Task Force 2: 0 ships remaining"
            ]
        );
        assert_eq!(
            rows[2].1,
            [
                "Antaran Expedition 4: 1 partial discovery",
                "Antaran Expedition 5: 2 partial discoveries"
            ]
        );
        assert_eq!(rows[3].1, ["Antaran Task Force 3: 0 ships remaining"]);
        // A phase with none has no row; the rest close up, each as high
        // as its lines.
        assert_eq!(c.hide, ["OutbondR"]);
        assert_eq!(c.shift["DstinatR"], [0.0, -18.0]);
        assert_eq!(c.sizes["DstinatR"], [390.0, 36.0]);
        assert_eq!(c.shift["ArcheolR"], [0.0, 0.0]);
        assert_eq!(c.shift["InbondR"], [0.0, 18.0]);
        // No share while an election is under way.
        state.senate.election = true;
        let c = victory_status(&state, Some(me), &names, 0).view;
        assert_eq!(c.texts["VotePctR"], "-");
    }

    #[test]
    fn current_designs_show_the_picked_design_and_its_parts() {
        let bare = GameState::new(3, &moo3_sim::GalaxyConfig::default());
        // A made-up game's designs carry no parts.
        if let Some((_, bucket, ..)) = current_design_view(
            &bare,
            Some(EmpireId(1)),
            &Names::default(),
            CurrentPicks::default(),
            &NewDesign::default(),
        ) {
            assert!(bucket.rows.is_empty());
        }
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let e = state.empire(me).unwrap();
        let shown = current_designs(&state, e, CurrentPicks::default());
        assert!(!shown.is_empty());
        // The last one; every listed design is current.
        let picks = CurrentPicks {
            design: shown.len() - 1,
            ..CurrentPicks::default()
        };
        let mut nd = NewDesign::default();
        pick_current(&state, Some(me), picks, &mut nd);
        let (v, bucket, tab, list, line) =
            current_design_view(&state, Some(me), &Names::default(), picks, &nd).unwrap();
        assert_eq!(line, Some(shown.len() - 1));
        // The armour line is picked, CLEAR QUEUED shows, CONFIRM DESIGN
        // is greyed (`0x516950`).
        assert_eq!(nd.part_pick, 0);
        assert!(!v.hide.iter().any(|h| h == CLEAR_QUEUED));
        assert_eq!(v.buttons.get(CONFIRM_AT), Some(&3));
        assert_eq!(list.rows.len(), shown.len());
        assert!(tab.checks["_chStl"]);
        let d = &e.designs[*shown.last().unwrap()];
        assert!(!d.deleted && !d.obsolete);
        assert_eq!(v.texts["DetlRect/@57,35"], d.name);
        assert!(v.texts["DetlRect/@9,74"].starts_with("Cost: "));
        // The armour first, then each part from the second item on with
        // its count: "01 Bridge" (`0x5094c0`).
        let data = d.data.as_deref().unwrap();
        assert!(bucket.rows.len() > 1);
        assert_eq!(bucket.rows.len(), data.items.len().min(BUCKET_LINES));
        // The capacity is the hull's space less one, as the original
        // shows it (198 / 199 where the hull holds 200).
        let room = moo3_sim::designer::total_of(data, moo3_sim::designer::total::CAPACITY);
        assert!(v.texts[CAPACITY].ends_with(&format!(" / {}", room.trunc() - 1)));
        assert!(bucket.rows[1..].iter().all(|r| {
            let (n, name) = r[0].split_at(2);
            n.parse::<u32>().is_ok() && name.starts_with(' ')
        }));
    }

    /// Armour the empire has not researched drops out of a design as either
    /// tab opens it (`0x5099a0`), and the pane names the thickness last put
    /// in, as QA saw on the Evon save of turn 20.
    #[test]
    fn armour_not_researched_drops_out_of_a_design_opened() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = Some(EmpireId(1));
        let names = Names::default();
        let design = state.fleet_rules.as_ref().unwrap().design.clone().unwrap();
        let mut parts = design.tech.applications.iter();
        let very_light = parts
            .find(|a| a.string_key.trim().eq_ignore_ascii_case("TAVLTARM"))
            .map(|a| a.type_id.clone())
            .unwrap();
        let research = &state.races.as_ref().unwrap().research;
        let mut rows = research.applications.iter();
        let place = rows.position(|a| a.id == very_light).unwrap();
        let know = |state: &mut GameState, known: bool| {
            let app = &mut state.empires.iter_mut().find(|e| e.id == EmpireId(1));
            let app = &mut app.as_mut().unwrap().tech.apps[place];
            if known {
                let mut p = app.project.unwrap_or_default();
                p.state = moo3_sim::projects::state::COMPLETE;
                app.project = Some(p);
            } else {
                app.project = None;
            }
        };
        let figures = |state: &GameState| {
            let mut nd = NewDesign::default();
            seed_new_design(state, me, &mut nd);
            assert_eq!(nd.name.field.text, "Defense Base");
            let pane = pane_info(&names, &nd).unwrap();
            let shown = new_design_view(state, me, &names, &nd).unwrap().1;
            let words = shown.rows[0][0].clone();
            let e = state.empire(EmpireId(1)).unwrap();
            let picks = CurrentPicks {
                design: current_designs(state, e, CurrentPicks::default()).len() - 1,
                ..CurrentPicks::default()
            };
            nd.pane = None;
            pick_current(state, me, picks, &mut nd);
            let now = current_design_view(state, me, &names, picks, &nd).unwrap();
            assert_eq!(now.1.rows[0][0], words);
            assert_eq!(pane_info(&names, &nd).unwrap(), pane);
            let told: Vec<String> = pane.into_iter().map(|l| l.1).skip(1).collect();
            (words, told)
        };
        let e = state.empire(EmpireId(1)).unwrap();
        let none = part_name(&names, &design_catalog(&state, e).unwrap().0.thicknesses[0]);
        know(&mut state, true);
        assert_eq!(
            figures(&state),
            (
                "ArmTitan VLtArmor".to_owned(),
                ["8 AU", "VLtArmor", "50", "1.00"].map(str::to_owned).into()
            )
        );
        know(&mut state, false);
        assert_eq!(
            figures(&state),
            (
                format!("ArmTitan {none}"),
                ["10 AU", none.as_str(), "100", "2.00"]
                    .map(str::to_owned)
                    .into()
            )
        );
        // It can be confirmed so, and the order takes it.
        let mut nd = NewDesign::default();
        seed_new_design(&state, me, &mut nd);
        let order = new_design_click(4, &state, me, &mut nd);
        let Some(Command::AddDesign { data }) = order else {
            panic!("{:?}", nd.asks)
        };
        let made = moo3_data::ShipDesign::parse("order", &data).unwrap();
        assert!(made
            .frame
            .iter()
            .all(|c| c.class.as_str().trim() != "ArmorThk"));
    }

    /// With no design to work on, right after CONFIRM DESIGN, the item
    /// buttons and their words are grey; a design lights them (`0x516b40`).
    #[test]
    fn item_buttons_are_grey_without_a_design() {
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = Some(EmpireId(1));
        let mut nd = NewDesign::default();
        start_design(&state, me, &mut nd);
        let lit = |nd: &NewDesign| {
            let v = new_design_view(&state, me, &Names::default(), nd)
                .unwrap()
                .0;
            crate::design_panels::PANEL_BUTTONS.map(|b| {
                let words = v.colours.get(&format!("{b}/@32,7"));
                (v.buttons.get(b).copied(), words.copied())
            })
        };
        assert_eq!(lit(&nd), [(None, None); 4]);
        nd.draft = None;
        assert_eq!(lit(&nd), [(Some(3), Some(crate::screen::GREYED_WORDS)); 4]);
        start_design(&state, me, &mut nd);
        assert_eq!(lit(&nd), [(None, None); 4]);
    }

    /// What `0x500b80` tells of a line, in `0x512210`'s order.
    #[test]
    fn the_picked_part_is_told_in_the_games_order() {
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let names = Names::default();
        let e = state.empire(EmpireId(1)).unwrap();
        let mut kinds = std::collections::BTreeSet::new();
        for d in e.designs.iter().filter_map(|d| d.data.as_deref()) {
            let armour = item_info(&names, d, None, state.edition);
            let titles: Vec<&str> = armour.iter().skip(1).map(|l| l.0.as_str()).collect();
            assert_eq!(
                titles,
                [
                    "Cost:",
                    "Armor Thickness:",
                    "Armor Points:",
                    "Deflection Threshold:"
                ]
            );
            assert!(armour[1].1.ends_with(" AU"));
            for (i, c) in d.items.iter().enumerate().skip(1) {
                let lines = item_info(&names, d, Some(i), state.edition);
                assert_eq!(lines[0], (part_name(&names, c), String::new()));
                assert_eq!(lines[1].0, "Cost:");
                assert_eq!(lines[2].0, "Space Used:");
                let more: Vec<&str> = lines.iter().skip(3).map(|l| l.0.as_str()).collect();
                let kind = c.class.as_str().trim();
                match kind {
                    "ShEngine" => assert_eq!(more, ["Speed:"]),
                    "ShipWarp" => assert!(lines[3].1.ends_with("LY/s")),
                    "ShldTech" => assert_eq!(
                        more,
                        ["Generator Size:", "Shield Capacity:", "Recharge Rate:"]
                    ),
                    "ShWepSys" => {
                        assert_eq!(
                            more[..4],
                            ["Mount:", "Max Damage:", "Max Range:", "Recharge:"]
                        );
                        let moo3_data::ships::Item::Weapon(w) = &c.item else {
                            panic!()
                        };
                        let each = moo3_core::Fixed::from_raw(w.values[3].raw()).round();
                        let all = each * i64::from(moo3_sim::designer::count_of(c));
                        assert_eq!(lines[4].1, all.to_string());
                    }
                    "TAMISRAK" => {
                        assert_eq!(more[..3], ["Max Damage:", "Rack Size:", "Recharge:"]);
                    }
                    "FtrChass" => {
                        assert_eq!(more[..3], ["Max Damage:", "Weapon:", "Recharge:"]);
                    }
                    _ => assert!(more.is_empty(), "{kind}: {more:?}"),
                }
                kinds.insert(kind.to_owned());
            }
        }
        assert!(kinds.contains("ShWepSys") && kinds.contains("ShEngine"));
        // The tab opens with the armour line's.
        let nd = NewDesign::default();
        let open = new_design_info(&state, Some(EmpireId(1)), &names, &nd);
        assert_eq!(open.len(), 5);
    }

    #[test]
    fn two_places_are_cut_not_rounded() {
        use moo3_data::ships::Fixed;
        assert_eq!(two_places(Fixed(86_000)), "1.31");
        assert_eq!(two_places(Fixed(0xffff)), "0.99");
        assert_eq!(two_places(Fixed(3 << 16)), "3.00");
        assert_eq!(two_places(Fixed(-(3 << 15))), "-1.50");
    }

    /// The bar's red part ends short of its top by the space still free.
    #[test]
    fn the_capacity_bar_leaves_the_free_space_white() {
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        use moo3_data::ships::Fixed;
        use moo3_sim::designer::total;
        let e = state.empire(EmpireId(1)).unwrap();
        let mut d = e
            .designs
            .iter()
            .find_map(|d| d.data.as_deref())
            .unwrap()
            .clone();
        d.totals[total::USED] = Fixed(854 << 16);
        d.totals[total::CAPACITY] = Fixed(862 << 16);
        let mut v = View::default();
        show_design(&mut v, &Names::default(), &d, 0, state.edition);
        let red = v.sizes[CAPACITY_BAR][1];
        assert!((red - 192.0 * 854.0 / 862.0).abs() < 0.01);
        assert!((v.shift[CAPACITY_BAR][1] + red - 192.0).abs() < 0.01);
        assert!(!v.colours.contains_key(CAPACITY));
        // Overfull: all red, and the figures too.
        d.totals[total::USED] = Fixed(900 << 16);
        let mut v = View::default();
        show_design(&mut v, &Names::default(), &d, 0, state.edition);
        assert_eq!(v.sizes[CAPACITY_BAR][1], 192.0);
        assert_eq!(v.colours[CAPACITY], [255, 0, 0]);
    }

    /// AUTO-BUILD for a mission whose weapon the empire has not learned
    /// (`0x5179a0`): the hull with its engine, armour and shields, and not
    /// the parts of the larger design that was there.
    #[test]
    fn auto_build_without_the_weapon_drops_the_old_parts() {
        use moo3_sim::designer::{base_of, check, total, total_of};
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = Some(EmpireId(1));
        let (catalog, missions) =
            design_catalog(&state, state.empire(EmpireId(1)).unwrap()).unwrap();
        let destroyer = missions.iter().position(|m| m.maximize == "PntDstWp");
        let over = |nd: &NewDesign| {
            let d = &nd.draft.as_ref().unwrap().design;
            total_of(d, total::USED) > total_of(d, total::CAPACITY)
        };
        for style in 0..catalog.styles.len() {
            for hull in 0..catalog.hulls.len() {
                let mut nd = NewDesign::default();
                set_design_box(0, catalog.hulls.len() - 1, &state, me, &mut nd);
                set_design_box(1, style, &state, me, &mut nd);
                set_design_box(2, 1, &state, me, &mut nd);
                new_design_click(3, &state, me, &mut nd);
                assert!(!over(&nd));
                // The parts stay for a new size, and may be too much for it.
                set_design_box(0, hull, &state, me, &mut nd);
                set_design_box(2, destroyer.unwrap(), &state, me, &mut nd);
                assert_eq!(over(&nd), hull + 1 < catalog.hulls.len());
                new_design_click(3, &state, me, &mut nd);
                let d = nd.draft.as_ref().unwrap();
                assert!(!over(&nd) && check(&d.design, &catalog), "{style} {hull}");
                assert_eq!((d.hull, d.style), (Some(hull), Some(style)));
                assert!(!d.design.items.iter().any(|c| {
                    base_of(&c.item).is_some_and(|b| b.category.as_str() == "ShWepSys")
                }));
                assert_eq!(nd.name.field.text, d.design.name);
            }
        }
    }

    /// AUTO-BUILD never goes over the hull's capacity, for any size, class
    /// and mission, with the Stealth box ticked or not. The unarmed ships
    /// carry their part, and a stealth part when ticked, on the size picked
    /// or a larger one, which the size box then names.
    #[test]
    fn auto_build_moves_up_to_a_hull_that_fits() {
        use moo3_sim::designer::{base_of, check, total, total_of};
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = Some(EmpireId(1));
        let (catalog, missions) =
            design_catalog(&state, state.empire(EmpireId(1)).unwrap()).unwrap();
        let has = |d: &moo3_data::ShipDesign, want: &str| {
            let want = moo3_sim::designer::tag(want);
            d.items.iter().any(|c| match &c.item {
                moo3_data::ships::Item::Empty(s) | moo3_data::ships::Item::Standard(s) => {
                    s.modifiers.iter().any(|m| m.target == want)
                }
                _ => false,
            })
        };
        let (mut moved, mut plain) = (0, Vec::new());
        for stealth in [false, true] {
            for (m, row) in missions.iter().enumerate() {
                for style in 0..catalog.styles.len() {
                    for hull in 0..catalog.hulls.len() {
                        let mut nd = NewDesign::default();
                        for (which, line) in [(0, hull), (1, style), (2, m)] {
                            set_design_box(which, line, &state, me, &mut nd);
                        }
                        (nd.stealth, nd.stealth_box) = (stealth, stealth);
                        new_design_click(3, &state, me, &mut nd);
                        let at = format!("{stealth} {} {style} {hull}", row.name);
                        let draft = nd.draft.as_ref().unwrap();
                        let d = &draft.design;
                        assert!(
                            total_of(d, total::USED) <= total_of(d, total::CAPACITY),
                            "{at}"
                        );
                        assert!(check(d, &catalog), "{at}");
                        assert_eq!(draft.hull, Some(nd.hull), "{at}");
                        assert!(nd.hull >= hull, "{at}");
                        assert!(base_of(&catalog.hulls[nd.hull].item)
                            .is_some_and(|b| b.application == d.hull));
                        if !row.mandatory.starts_with("Info") {
                            assert!(has(d, &row.mandatory), "{at}");
                            if stealth && !has(d, "DefTgtRg") {
                                plain.push(at);
                            }
                            moved += usize::from(stealth && nd.hull > hull);
                        }
                    }
                }
            }
        }
        assert!(moved > 0);
        assert!(plain.is_empty(), "{plain:?}");
    }

    /// AUTO-BUILD starts from the size last picked by hand, not from one it
    /// moved up to itself, also after CONFIRM DESIGN.
    #[test]
    fn auto_build_goes_back_to_the_size_picked() {
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = Some(EmpireId(1));
        let (catalog, missions) =
            design_catalog(&state, state.empire(EmpireId(1)).unwrap()).unwrap();
        let mission = |want: &str| missions.iter().position(|m| m.mandatory == want).unwrap();
        let (colony, beams) = (mission("Colony"), mission("InfoWeap"));
        let star = catalog.styles.len() - 1;
        let start = || {
            let mut nd = NewDesign::default();
            for (which, line) in [(0, 0), (1, star), (2, colony)] {
                set_design_box(which, line, &state, me, &mut nd);
            }
            new_design_click(3, &state, me, &mut nd);
            nd
        };
        let mut nd = start();
        let up = nd.hull;
        assert!(up > 0, "a colony ship does not fit the smallest hull");
        // The same again, and then a warship: that fits the size picked.
        new_design_click(3, &state, me, &mut nd);
        assert_eq!(nd.hull, up);
        set_design_box(2, beams, &state, me, &mut nd);
        assert_eq!(nd.hull, up, "the box names the design's hull until then");
        new_design_click(3, &state, me, &mut nd);
        assert_eq!((nd.hull, nd.draft.as_ref().unwrap().hull), (0, Some(0)));

        // The larger size picked by hand is kept.
        let mut nd = start();
        set_design_box(0, up, &state, me, &mut nd);
        set_design_box(2, beams, &state, me, &mut nd);
        new_design_click(3, &state, me, &mut nd);
        assert_eq!(nd.hull, up);

        // After CONFIRM DESIGN the next one starts from that design's size.
        let mut nd = start();
        let Some(Command::AddDesign { data }) = new_design_click(4, &state, me, &mut nd) else {
            panic!("the colony ship is confirmed");
        };
        let mut b = moo3_sim::CommandBuffer::new(moo3_sim::Issuer::Empire(EmpireId(1)), 0);
        b.push(Command::AddDesign { data });
        let mut next = state.clone();
        assert!(next.advance(&[b]).rejected.is_empty());
        set_design_box(2, beams, &next, me, &mut nd);
        assert_eq!(nd.hull, up);
        new_design_click(3, &next, me, &mut nd);
        assert_eq!(nd.hull, 0);
    }

    /// The Stealth box, AUTO-BUILD with it, and the Stealth filter, as the
    /// original was seen to work.
    #[test]
    fn stealth_designs_are_built_and_filtered() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = Some(EmpireId(1));
        let names = Names::default();
        let mut nd = NewDesign::default();
        let ticked = |s: &GameState, nd: &NewDesign| {
            new_design_view(s, me, &names, nd).unwrap().0.checks[STEALTH_BOX]
        };
        assert!(!ticked(&state, &nd));
        press_stealth(&state, me, &mut nd);
        assert!(ticked(&state, &nd) && nd.stealth && !nd.changed);
        // The design is hidden, and AUTO-BUILD and the boxes keep the tick.
        new_design_click(3, &state, me, &mut nd);
        assert!(ticked(&state, &nd) && nd.stealth);
        set_design_box(2, 0, &state, me, &mut nd);
        assert!(ticked(&state, &nd) && nd.stealth);
        new_design_click(3, &state, me, &mut nd);
        let order = new_design_click(4, &state, me, &mut nd);
        let Some(Command::AddDesign { data }) = order else {
            panic!("not confirmed: {:?}", nd.asks);
        };
        // CONFIRM clears the setting under the drawn tick; a box picked next
        // leaves that so, until AUTO-BUILD draws it all.
        assert!(ticked(&state, &nd) && !nd.stealth);
        let mut after = nd.clone();
        set_design_box(2, 0, &state, me, &mut after);
        assert!(ticked(&state, &after) && !after.stealth);
        new_design_click(3, &state, me, &mut after);
        assert!(!ticked(&state, &after));
        // A click there unticks it.
        press_stealth(&state, me, &mut nd);
        assert!(!ticked(&state, &nd) && !nd.stealth && nd.draft.is_some());

        // The filter: ON, OFF and ALL.
        let shown = |s: &GameState, line: usize| {
            let mut picks = CurrentPicks::default();
            pick_filter(2, line, &mut picks);
            current_designs(s, s.empire(EmpireId(1)).unwrap(), picks)
        };
        assert!(shown(&state, 1).is_empty());
        // A list with nothing in it leaves the last one's details up.
        let mut picks = CurrentPicks::default();
        let mut nd = NewDesign::default();
        let mut view = |picks| {
            pick_current(&state, me, picks, &mut nd);
            current_design_view(&state, me, &names, picks, &nd).unwrap()
        };
        let (was, parts, ..) = view(picks);
        pick_filter(2, 1, &mut picks);
        let (now, still, _, list, line) = view(picks);
        assert_eq!((list.rows, line), (vec![vec!["NONE".to_owned()]], None));
        assert_eq!(now.texts[DESIGN_NAME], was.texts[DESIGN_NAME]);
        assert_eq!(still.rows, parts.rows);
        assert!(!pane_info(&names, &nd).unwrap().is_empty());
        assert!(mark_obsolete_order(&state, me, picks).is_none());
        let all = shown(&state, 0);
        assert_eq!(shown(&state, 2), all);
        let r = state.advance(&[moo3_sim::CommandBuffer {
            issuer: moo3_sim::Issuer::Empire(EmpireId(1)),
            turn: state.turn,
            commands: vec![Command::AddDesign { data }],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        let on = shown(&state, 1);
        assert_eq!(on.len(), 1);
        let (off, all) = (shown(&state, 2), shown(&state, 0));
        assert!(!off.contains(&on[0]) && all.contains(&on[0]));
        assert_eq!(off.len() + 1, all.len());
    }

    #[test]
    fn the_new_design_tab_builds_and_adds_a_design() {
        // Without the ship rules there is nothing to design with.
        let bare = GameState::new(3, &moo3_sim::GalaxyConfig::default());
        let mut nd = NewDesign::default();
        assert_eq!(new_design_click(3, &bare, None, &mut nd), None);
        assert!(new_design_view(&bare, None, &Names::default(), &nd).is_none());
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = Some(EmpireId(1));
        let names = Names::default();
        // The tab opens on a copy of the empire's last design with its
        // own name, its size, class and mission in the boxes, the armour line
        // picked, and CLEAR QUEUED hidden (`0x517320`).
        let (v, list) = new_design_view(&state, me, &names, &nd).unwrap();
        let e = state.empire(EmpireId(1)).unwrap();
        let last = e.designs.iter().rev().find(|d| !d.deleted).unwrap();
        let data = last.data.as_deref().unwrap();
        assert!(!v.texts["_ddtop"].is_empty());
        assert!(list.headings.is_empty());
        assert_eq!(list.rows.len(), data.items.len().min(BUCKET_LINES));
        assert_eq!(v.texts[DESIGN_NAME], data.name);
        assert!(v.hide.iter().any(|h| h == CLEAR_QUEUED));
        // The armour line: none of its buttons may be used.
        for key in PART_BUTTONS {
            assert_eq!(v.buttons.get(key), Some(&3));
        }
        // Required systems stay in a design; the other parts may go. Of
        // those, weapons and the like stack.
        let (needed, _) = design_catalog(&state, e).unwrap();
        let mut kinds = [0; 3];
        for d in e.designs.iter().filter_map(|d| d.data.as_deref()) {
            for l in bucket_lines(&names, d).iter().skip(1) {
                let c = &d.items[l.item.unwrap()];
                let base = moo3_sim::designer::base_of(&c.item).unwrap();
                let required = needed.required.iter().any(|r| {
                    moo3_sim::designer::base_of(&r.item).is_some_and(|b| b.code == base.code)
                });
                assert_eq!(l.kind == 0, required, "{} {}", l.words, c.class);
                kinds[usize::from(l.kind)] += 1;
                let mut draft = moo3_sim::designer::Draft::of_design(&needed, d);
                let at = l.item.unwrap();
                let went = moo3_sim::designer::remove_by_hand(&mut draft, &needed, at);
                assert_eq!(went, !required, "{}", l.words);
                let mut v = View::default();
                grey_part_buttons(&mut v, Some(l));
                let gone = v.buttons.get(PART_BUTTONS[2]) == Some(&3);
                assert_eq!(gone, required, "{}", l.words);
            }
        }
        assert!(kinds.iter().all(|&n| n > 0), "{kinds:?}");
        // That design is a starbase, so a station is shown; a starship
        // follows the size picked.
        assert_eq!(
            v.models[DESIGN_MODEL],
            (moo3_data::qsm::orbital_file(0, nd.hull), String::new())
        );
        nd.started = true;
        let (catalog, _) = design_catalog(&state, e).unwrap();
        nd.style = catalog
            .styles
            .iter()
            .position(|c| {
                moo3_sim::designer::base_of(&c.item)
                    .is_some_and(|b| b.application.0 != *b"TAORBITL")
            })
            .unwrap();
        nd.hull = 4;
        let (v, _) = new_design_view(&state, me, &names, &nd).unwrap();
        assert!(v.models[DESIGN_MODEL].0.ends_with("_all50.vsx"));
        assert_eq!(v.models[DESIGN_MODEL].1, "shp03");
        nd.hull = 0;
        // Its boxes' lists hold every choice, and a line picked shows.
        for which in 0..3 {
            let (lines, _) = design_box_list(&state, me, &names, &nd, which).unwrap();
            assert!(lines.len() > 1 && lines.iter().all(|l| !l.is_empty()));
            let last = lines.len() - 1;
            set_design_box(which, last, &state, me, &mut nd);
            let (v, _) = new_design_view(&state, me, &names, &nd).unwrap();
            assert_eq!(v.texts[DESIGN_BOXES[which]], lines[last]);
            let (_, picked) = design_box_list(&state, me, &names, &nd, which).unwrap();
            assert_eq!(picked, last);
            set_design_box(which, 0, &state, me, &mut nd);
        }
        // AUTO-BUILD makes a buildable design for the first mission; its
        // parts take the place of the design list.
        assert_eq!(new_design_click(3, &state, me, &mut nd), None);
        assert!(nd.draft.is_some());
        let (v, parts) = new_design_view(&state, me, &names, &nd).unwrap();
        assert!(parts.rows.len() > 1);
        assert!(v.texts["DetlRect/@9,74"].starts_with("Cost: "));
        // CONFIRM DESIGN gives order 54, which the game takes.
        let order = new_design_click(4, &state, me, &mut nd).unwrap();
        assert!(nd.draft.is_none());
        let before = state.empires[1].designs.len();
        let r = state.advance(&[moo3_sim::CommandBuffer {
            issuer: moo3_sim::Issuer::Empire(EmpireId(1)),
            turn: state.turn,
            commands: vec![order],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        assert!(state.empires[1].designs.len() > before);
    }

    /// Tax Income counts an ordered system rate at once. The figures are the
    /// original's own of Celox V on turn 41 of a Trilarian game: 1172 AU
    /// once loaded, 1171 when TAX LEVELS has been opened, which rounds the
    /// rate to 5.9%, and 1384 with five presses more on System.
    #[test]
    fn tax_income_goes_by_the_ordered_system_rate() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let star = state.empires[1].home.unwrap().0 as usize;
        state.empires[1].taxes.system = moo3_core::Fixed::from_raw(3879);
        let planets = &mut state.galaxy.systems[star].as_mut().unwrap().planets;
        let p = planets.iter_mut().find(|p| p.owner == Some(me)).unwrap();
        let orbit = p.orbit;
        (p.economy.gross_product, p.economy.trade) = (4136, 0);
        p.tax_rate = moo3_core::Fixed::from_raw(14155);
        let three_percent = moo3_core::Fixed::from_raw(67502);
        p.budget.collected_at = Some(moo3_sim::spending::CollectedAt {
            owner: me,
            rates: moo3_sim::government::Collection {
                planet: three_percent,
                system: three_percent,
            },
        });
        let shown = |queued: &[Command]| {
            let p = ordered_planet(&state, me, (star, orbit), queued).unwrap();
            let r = revenue(&state, star, &p, queued);
            assert_eq!(r.end(), r.start + r.tax + r.grants - r.expenses.total());
            let c = planet_info_content(&state, Some(me), &Names::default(), star, orbit, queued);
            let tax = amount(&Names::default(), r.tax, PARTS_FROM);
            assert_eq!(c.unwrap().view.texts["RevnuRct/@101,53"], tax);
            r.tax
        };
        assert_eq!(shown(&[]), 1172);
        let mut queued = tax_levels_open(&state, Some(me), &[]);
        assert!(queued.contains(&Command::SetSystemTax { rate: 59 }));
        assert_eq!(shown(&queued), 1171);
        queued.push(Command::SetSystemTax { rate: 109 });
        assert_eq!(shown(&queued), 1384);
    }

    /// CLEAR QUEUED empties the queues a screen shows at once: ships queued
    /// before it this turn go, begun ones stay (marked with Shift), and one
    /// queued again after it stays.
    #[test]
    fn cleared_ships_leave_the_queue_at_once() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let home = state.empires[1].home.unwrap();
        let star = home.0 as usize;
        let mut begun = state.ship_item(me, 0, 1).unwrap();
        begun.progress = 1;
        let planets = &mut state.galaxy.systems[star].as_mut().unwrap().planets;
        let p = planets.iter_mut().find(|p| p.owner == Some(me)).unwrap();
        let orbit = p.orbit;
        p.ship_queue = vec![begun];
        let build = |design| Command::BuildShips {
            star: home,
            orbit,
            design,
            count: 1,
        };
        let clear = |started| Command::ClearDesignBuilds { design: 0, started };
        let shown = |queued: &[Command]| -> Vec<(u16, bool)> {
            let p = ordered_planet(&state, me, (star, orbit), queued).unwrap();
            p.ship_queue.iter().map(|i| (i.design, i.scrap)).collect()
        };
        let mut orders = vec![build(1), build(0)];
        assert_eq!(shown(&orders), [(0, false), (1, false), (0, false)]);
        orders.push(clear(false));
        assert_eq!(shown(&orders), [(0, false), (1, false)]);
        orders.push(build(0));
        assert_eq!(shown(&orders), [(0, false), (1, false), (0, false)]);
        assert_eq!(shown(&[build(0), clear(true)]), [(0, true)]);
        // The turn does with them what was shown.
        let mut b = moo3_sim::CommandBuffer::new(moo3_sim::Issuer::Empire(me), state.turn);
        for o in orders {
            b.push(o);
        }
        assert!(state.advance(&[b]).rejected.is_empty());
    }

    #[test]
    fn set_migration_marks_the_picked_planet() {
        use crate::system_screen::{button_order, SystemView, SET_MIGRATION};
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let home = state.empires[1].home.unwrap().0 as usize;
        let planets = &state.galaxy.systems[home].as_ref().unwrap().planets;
        let row = planets.iter().position(|p| p.owner == Some(me)).unwrap();
        let free = planets.iter().position(|p| p.owner.is_none()).unwrap();
        let orbits = [row, free].map(|i| planets[i].orbit);
        let press = |state: &GameState, orbit, who, queued: &[Command]| {
            let view = SystemView {
                star: home,
                planet: Some(orbit),
                asked: false,
                forces: false,
                others: false,
                picked: None,
                bar: Bar::default(),
                rename: None,
                asks: None,
                kept: None,
                forces_by: [0; 2],
                economics_by: [0; 2],
            };
            button_order(
                state,
                Some(who),
                &Names::default(),
                &view,
                queued,
                SET_MIGRATION,
            )
        };
        assert_eq!(press(&state, orbits[1], me, &[]), None);
        assert_eq!(press(&state, orbits[0], EmpireId(2), &[]), None);
        let on = press(&state, orbits[0], me, &[]).unwrap();
        assert!(matches!(on, Command::SetMigrationTarget { on: true, .. }));
        let shown = |s: &GameState, queued: &[Command]| {
            let p = &s.galaxy.systems[home].as_ref().unwrap().planets[row];
            migration_target(p, home, me, queued)
        };
        assert!(!shown(&state, &[]));
        assert!(shown(&state, std::slice::from_ref(&on)));
        // Pressed again (CANCEL MIGRATION), it takes it back.
        let off = press(&state, orbits[0], me, std::slice::from_ref(&on)).unwrap();
        assert!(matches!(off, Command::SetMigrationTarget { on: false, .. }));
        assert!(!shown(&state, &[on.clone(), off]));
        let r = state.advance(&[moo3_sim::CommandBuffer {
            issuer: moo3_sim::Issuer::Empire(me),
            turn: state.turn,
            commands: vec![on],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        assert!(shown(&state, &[]));
    }

    #[test]
    fn the_history_arrows_step_as_the_original() {
        let state = GameState::new(3, &moo3_sim::GalaxyConfig::default());
        let mut h = HistoryView::default();
        h.step_scale(false, false, false);
        assert!((h.scale - 1.01).abs() < 1e-4);
        h.step_scale(false, true, false);
        assert!((h.scale - 1.11).abs() < 1e-4);
        h.step_scale(false, false, true);
        assert!((h.scale - 2.11).abs() < 1e-4);
        h.step_scale(true, true, true);
        assert_eq!(h.scale, 1.0);
        for _ in 0..10 {
            h.step_scale(true, false, true);
        }
        assert!((h.scale - 0.01).abs() < 1e-6);
        // The turn stays from 1 to this one.
        h.step_turn(&state, false, true, false);
        assert_eq!(h.shown_turn(&state), state.turn + 1);
        h.step_turn(&state, true, false, true);
        assert_eq!(h.shown_turn(&state), 1);
    }

    /// The end game screen's HISTORY box as it opens, and what each control
    /// puts right (each seen in the original).
    #[test]
    fn the_end_screens_graph_starts_loose_from_its_bars() {
        let setups = ["Ann", "Bo"].map(|name| moo3_sim::EmpireSetup {
            name: name.into(),
            controller: moo3_sim::empire::Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
        let galaxy = moo3_sim::GalaxyConfig::default();
        let mut state = GameState::with_empires(3, &galaxy, &setups);
        state.turn = 199;
        let held = moo3_sim::events::PowerTurn {
            planets: [150; 32],
            ..Default::default()
        };
        state.events.history = vec![held; 201];
        let me = EmpireId(1);
        let rect = [518.0, 362.0];
        let graph = |h: &HistoryView| history_graph(&state, me, h, rect);
        let at = |h: &HistoryView| h.scrolled(graph(h).size, rect);
        let fits = |h: &HistoryView| graph_fits(graph(h).size, rect);
        let mut opened = HistoryView {
            turn: Some(50),
            end: Some(EndBox::default()),
            ..Default::default()
        };
        opened.opens();
        let g = graph(&opened);
        // 150 planets are 450 up, and 25 more.
        assert_eq!(g.size, [1000.0, 475.0]);
        assert_eq!(at(&opened), [0.0, 0.0]);
        assert!(g.columns.is_empty() && g.rows.is_empty());
        assert_eq!(g.turn_x, 0.0);
        // Its bars stand at their far ends all the same.
        assert_eq!((opened.across, opened.down), (Across::END, Bar::END));
        // A press on the graph picks what is seen there.
        let mut h = opened.clone();
        h.pick_turn(&state, 272.0, g.size, rect);
        assert_eq!((h.turn, graph(&h).turn_x), (Some(54), 270.0));
        assert_eq!(at(&h), [0.0, 0.0]);
        // An arrow of a bar brings the graph to it, that way alone.
        let mut h = opened.clone();
        h.press_across(517.0, fits(&h)[0]);
        assert!(at(&h)[0] > 0.0 && at(&h)[1] == 0.0);
        let mut h = opened.clone();
        h.press_down(361.0, fits(&h)[1]);
        assert_eq!(at(&h), [0.0, 113.0]);
        let mut h = opened.clone();
        h.wheel(-1, fits(&h)[1]);
        assert!(at(&h)[1] > 0.0);
        // The scale and what is graphed number the Y axis and show the foot;
        // the turns stay without numbers, the graph at its first one.
        let mut h = opened.clone();
        h.step_scale(false, false, false);
        let g = graph(&h);
        assert!(!g.rows.is_empty() && g.columns.is_empty());
        assert_eq!(at(&h), [0.0, g.size[1] - rect[1]]);
        let mut h = opened.clone();
        h.graph_by(0);
        assert!(!graph(&h).rows.is_empty());
        // Closed and opened again it is loose again.
        h.opens();
        assert_eq!(h, opened);
        // Victory's own tab knows none of this.
        let mut tab = HistoryView::default();
        tab.opens();
        assert!(!graph(&tab).columns.is_empty() && at(&tab)[0] > 0.0);
    }

    #[test]
    fn the_history_graph_scrolls_and_a_click_picks_its_turn() {
        let mut state = GameState::new(3, &moo3_sim::GalaxyConfig::default());
        state.turn = 199;
        let (size, rect) = ([1000.0, 800.0], [518.0, 362.0]);
        let mut h = HistoryView::default();
        h.opens();
        // It opens on its newest turns and its foot.
        assert_eq!(h.scrolled(size, rect), [482.0, 438.0]);
        h.pick_turn(&state, 0.0, size, rect);
        assert_eq!(h.turn, Some(96));
        h.pick_turn(&state, 517.0, size, rect);
        assert_eq!(h.turn, Some(199), "never this turn itself");
        // A turn, the grid: the graph stays. The scale and what it graphs
        // put it back at its foot, and leave it where it is across.
        let [across, down] = graph_fits(size, rect);
        h.across = h.across.press(20.0, across);
        h.down = h.down.press(20.0, down);
        let at = h.scrolled(size, rect);
        assert_eq!(at, [0.0, 76.0]);
        h.pick_turn(&state, 3.0, size, rect);
        assert_eq!(h.turn, Some(1), "no turn 0");
        h.step_turn(&state, false, false, false);
        assert_eq!(h.scrolled(size, rect), at);
        h.step_scale(false, false, false);
        assert_eq!(h.scrolled(size, rect), [0.0, 438.0]);
        h.down = h.down.press(20.0, down);
        h.graph_by(2);
        assert_eq!((h.by, h.scrolled(size, rect)), (2, [0.0, 438.0]));
        // Short of its box the graph is not scrolled, and right of it
        // nothing is picked.
        let small = [100.0, 50.0];
        assert_eq!(h.scrolled(small, rect), [0.0, 0.0]);
        state.turn = 19;
        h.turn = None;
        h.pick_turn(&state, 100.0, small, rect);
        assert_eq!(h.turn, None);
    }

    /// In 1.3 the graph shows this turn, a click picks it, and its bar's
    /// arrows go evenly from one end to the other.
    #[test]
    fn the_history_graph_goes_to_this_turn_in_1_3() {
        let mut state = GameState::new(3, &moo3_sim::GalaxyConfig::default());
        state.turn = 199;
        let rect = [518.0, 362.0];
        let mut h = HistoryView {
            newer: true,
            ..Default::default()
        };
        h.opens();
        let size = history_graph(&state, EmpireId(0), &h, rect).size;
        assert_eq!(size[0], 1005.0);
        h.pick_turn(&state, 517.0, size, rect);
        assert_eq!(h.turn, Some(200));
        // The line of this turn is in the box.
        let line = h.shown_turn(&state) as f32 * GRAPH_TURN - h.scrolled(size, rect)[0];
        assert!(line < rect[0], "{line}");
        let [across, _] = graph_fits(size, rect);
        let at = |h: &HistoryView| h.scrolled(size, rect)[0];
        let end = at(&h);
        h.press_across(3.0, across);
        let step = end - at(&h);
        assert!(step > 0.0 && step < 50.0, "{step}");
        h.press_across(3.0, across);
        assert!((end - at(&h) - 2.0 * step).abs() <= 1.0);
        h.press_across(517.0, across);
        h.press_across(517.0, across);
        assert_eq!(at(&h), end);
        // The original's first press jumps.
        let mut old = HistoryView::default();
        old.press_across(3.0, across);
        assert!(end - at(&old) > 100.0);
    }

    #[test]
    fn a_free_planet_shows_the_settlers_sent_to_it() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let star = state.empires[1].home.unwrap();
        let home = star.0 as usize;
        let planets = &state.galaxy.systems[home].as_ref().unwrap().planets;
        let free = planets.iter().position(|p| p.owner.is_none()).unwrap();
        let orbit = planets[free].orbit;
        let mut forces = state.fleets.task_forces.iter();
        let colony = moo3_sim::fleet::COLONY_TASK_FORCE;
        let tf = forces.find(|t| t.owner == me && t.star == star && t.mission == colony);
        let order = Command::Colonize {
            task_force: tf.unwrap().id,
            star,
            orbit,
        };
        assert!(!settling(&state, home, orbit, me, &[]));
        let queued = [order.clone()];
        let sent = settlers_sent(&state, home, orbit, me, &queued);
        assert_eq!(sent, [true, false]);
        // The game lands the colony at the end of the turn. The planet is
        // ours once a whole unit of people lives there; until then we hold
        // the regions they live in.
        let r = state.advance(&[moo3_sim::CommandBuffer {
            issuer: moo3_sim::Issuer::Empire(me),
            turn: state.turn,
            commands: vec![order],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        let planets = &state.galaxy.systems[home].as_ref().unwrap().planets;
        let there = &planets[free];
        assert!(there.owner == Some(me) || moo3_sim::migration::holds_region(there, me));
    }

    #[test]
    fn a_planet_shows_the_attack_ordered_on_it() {
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let (me, them) = (EmpireId(1), EmpireId(2));
        let star = state.empire(them).unwrap().home.unwrap();
        let at = star.0 as usize;
        let planets = &state.galaxy.systems[at].as_ref().unwrap().planets;
        let orbit = planets
            .iter()
            .find(|p| p.owner == Some(them))
            .unwrap()
            .orbit;
        let id = moo3_core::TaskForceId;
        let land = Command::LandTroops {
            task_force: id(1),
            star,
            orbit,
        };
        let bomb = Command::Bombard {
            task_force: id(0),
            star,
            orbit,
            level: moo3_sim::ground::FULL_BOMBARDMENT,
        };
        assert_eq!(attack_of(&bomb), Some((id(0), star, orbit)));
        let shown = |queued: &[Command]| planet_word(&state, at, orbit, me, queued);
        assert_eq!(shown(std::slice::from_ref(&land)), Some("Invade"));
        assert_eq!(shown(std::slice::from_ref(&bomb)), Some("Bomb"));
        assert_eq!(shown(&[land, bomb]), Some("Invade"));
    }

    #[test]
    fn a_planets_build_list_orders_ships() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let home = state.empires[1].home.unwrap().0 as usize;
        let planets = &state.galaxy.systems[home].as_ref().unwrap().planets;
        let row = planets.iter().position(|p| p.owner == Some(me)).unwrap();
        let orbit = own_planet_at(&state, home, row, me).unwrap();
        assert_eq!(own_planet_at(&state, home, row, EmpireId(2)), None);
        let picks = build_picks(&state, &state.empires[1], &planets[row]);
        let designs = buildable_designs(&state, &state.empires[1], &planets[row]);
        assert_eq!(picks[0], BuildPick::Design(designs[0]));
        // Without its shipyard modules the planet builds hulls up to 4.
        let mut bare = planets[row].clone();
        assert_eq!(bare.buildings.len(), 2);
        bare.buildings.clear();
        let e = &state.empires[1];
        let small = buildable_designs(&state, e, &bare);
        assert!(small.len() < designs.len());
        assert!(small
            .iter()
            .all(|&d| e.designs[usize::from(d)].hull_size <= 4));
        let pick = picks[0];
        let names = Names::default();
        let c = build_queue_content(&state, Some(me), &names, home, orbit, Some(pick), None, &[])
            .unwrap();
        assert_eq!(c.tables[0].rows.len(), picks.len());
        assert!(c.tables[0].rows[0][0].starts_with("> "));
        assert!(c.view.texts["BldQCstR"].starts_with("Cost: "));
        // Not our planet: no list.
        assert!(build_queue_content(
            &state,
            Some(EmpireId(2)),
            &names,
            home,
            orbit,
            None,
            None,
            &[]
        )
        .is_none());
        assert_eq!(build_order(home, orbit, None), None);
        let order = build_order(home, orbit, Some(pick)).unwrap();
        // The list shows three lines; the player's governor has already
        // queued some.
        state.galaxy.systems[home].as_mut().unwrap().planets[row]
            .ship_queue
            .clear();
        let c = build_queue_content(
            &state,
            Some(me),
            &names,
            home,
            orbit,
            None,
            None,
            std::slice::from_ref(&order),
        )
        .unwrap();
        assert!(c.view.texts["BldItem0"].ends_with("(ordered)"));
        // The empire starts knowing some ground units; one goes in the
        // same queue.
        let troop = *picks
            .iter()
            .find(|p| matches!(p, BuildPick::Troop(_)))
            .unwrap();
        let recruit = build_order(home, orbit, Some(troop)).unwrap();
        assert!(matches!(recruit, Command::RecruitTroops { count: 1, .. }));
        let troops = |state: &moo3_sim::GameState| {
            state.galaxy.systems[home].as_ref().unwrap().planets[row]
                .ship_queue
                .iter()
                .filter(|i| i.troop)
                .count()
        };
        let before = troops(&state);
        let r = state.advance(&[moo3_sim::CommandBuffer {
            issuer: moo3_sim::Issuer::Empire(me),
            turn: state.turn,
            commands: vec![order, recruit],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        assert!(troops(&state) > before);
        let c =
            build_queue_content(&state, Some(me), &names, home, orbit, None, None, &[]).unwrap();
        assert!(!c.view.texts["BldItem0"].is_empty());
        // CURRENT BUILD ORDER: a click picks an entry, a click on another
        // moves it there (order 61's move); with one picked BUILD ITEM
        // scraps it; the lock repeats the queue (order 102).
        let at = (home, orbit);
        let queue = |state: &GameState| planet_at(state, home, orbit).unwrap().ship_queue.clone();
        let mut q = queue(&state);
        while q.len() < 3 {
            let extra = build_order(home, orbit, Some(pick)).unwrap();
            let r = state.advance(&[moo3_sim::CommandBuffer {
                issuer: moo3_sim::Issuer::Empire(me),
                turn: state.turn,
                commands: vec![extra.clone(), extra.clone(), extra],
            }]);
            assert!(r.rejected.is_empty(), "{:?}", r.rejected);
            q = queue(&state);
        }
        assert_eq!(entry_click(&state, at, None, 2, &[]), (Some(2), None));
        assert_eq!(entry_click(&state, at, Some(2), 2, &[]), (None, None));
        let (pick, moved) = entry_click(&state, at, Some(2), 0, &[]);
        assert_eq!(pick, None);
        let moved = moved.unwrap();
        assert!(matches!(
            moved,
            Command::MoveBuild {
                queue: 0,
                from: 2,
                to: 0,
                ..
            }
        ));
        // The list shows the move at once, as the sim will make it.
        let mut want = q.clone();
        moo3_sim::shipyard::move_item(&mut want, 2, 0);
        let c = build_queue_content(
            &state,
            Some(me),
            &names,
            home,
            orbit,
            None,
            Some(1),
            std::slice::from_ref(&moved),
        )
        .unwrap();
        let first = format!("{} x ", want[0].count);
        assert!(c.view.texts["BldItem0"].starts_with(&first));
        assert!(c.view.texts["BldItem1"].starts_with("> "));
        assert_eq!(c.view.texts[BUILD_ITEM], "SCRAP ITEM");
        let scrap = scrap_order(&state, at, 1, std::slice::from_ref(&moved)).unwrap();
        assert!(matches!(
            scrap,
            Command::RemoveBuild {
                queue: 0,
                at: 1,
                ..
            }
        ));
        let lock = repeat_order(&state, at, &[]).unwrap();
        let was = planet_at(&state, home, orbit).unwrap().repeat;
        assert_eq!(c.view.checks[REPEAT_LOCK], was);
        assert!(matches!(lock, Command::SetRepeat { on, .. } if on == !was));
        let r = state.advance(&[moo3_sim::CommandBuffer {
            issuer: moo3_sim::Issuer::Empire(me),
            turn: state.turn,
            commands: vec![moved, scrap, lock],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        assert_eq!(planet_at(&state, home, orbit).unwrap().repeat, !was);
    }

    #[test]
    fn the_planet_information_screen_shows_a_planet() {
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let rows = planet_rows(&state, me);
        let at = (rows[0].star, rows[0].orbit);
        let names = Names {
            gravity: ["Light", "Mid", "Heavy", "Huge", "Vast"]
                .map(String::from)
                .to_vec(),
            ..Names::default()
        };
        let c = planet_info_content(&state, Some(me), &names, at.0, at.1, &[]).unwrap();
        let t = &c.view.texts;
        assert_eq!(t["PlntStat"], rows[0].name);
        assert_eq!(t["CtrldByR#2"], state.empires[1].name);
        assert!(names.gravity.contains(&t["GravityR#2"]));
        // No list for the mineral words: the rating's number.
        assert!(t["MnrlRatR#2"].parse::<u8>().is_ok());
        assert_eq!(t["UnrstLvR/EUINRect@190,0"], rows[0].unrest);
        assert!(c.view.top.contains(&"PlntStat".to_owned()));
        // The economics panel counts the planet's areas by kind.
        let planet = state.galaxy.systems[at.0]
            .as_ref()
            .unwrap()
            .planets
            .iter()
            .find(|p| p.orbit == at.1)
            .unwrap();
        let areas: usize = planet
            .body
            .regions
            .iter()
            .map(|r| r.areas.0.iter().flatten().count())
            .sum();
        let counted: usize = area_counts(planet).0.iter().sum();
        assert_eq!(counted, areas);
        // The bank now, and after the turn: tax and grants in, the
        // expenses out (`0x576ac0`).
        let r = revenue(&state, at.0, planet, &[]);
        assert_eq!(
            t["RevnuRct/@125,140"],
            amount(&names, planet.budget.balance, SUMS_FROM)
        );
        assert_eq!(t["RevnuRct/@125,154"], amount(&names, r.end(), SUMS_FROM));
        assert_eq!(
            t["RevnuRct/@101,65"],
            format!("{} AU", planet.economy.trade)
        );
        assert!(r.expenses.production >= 0 && r.expenses.pollution >= 0);
        // The fields the sim supplies are filled: none shows "-" (the
        // fertility needs the `PLFRT` words, which these names lack).
        for k in [
            "SYrdCapR#2",
            "SpecialR#2",
            "ProdPtsR/EUINRect@121,0",
            "TestTbsR/EUINRect@121,0",
            "RsrcPtsR/EUINRect@121,0",
            "DEAEmplR/EUINRect@190,0",
            "PopProdR/EUINRect@190,0",
        ] {
            assert_ne!(t[k], "-", "{k}");
        }
        assert!(t["PopProdR/EUINRect@190,0"].ends_with('%'));
        assert_eq!(
            t["TestTbsR/EUINRect@121,0"],
            planet.economy.research.trunc().to_string()
        );
        // The tax arrows give order 4 a percent at a time, up to 45%; the
        // panel shows the ordered rate.
        let up = tax_order(&state, at, true, &[]).unwrap();
        let rate = |c: &Command| match c {
            Command::SetPlanetTax { star, orbit, rate } => {
                assert_eq!((star.0 as usize, *orbit), at);
                *rate
            }
            other => panic!("{other:?}"),
        };
        // From the whole percent shown, as `0x577010` reads it.
        let shown = planet_tax_percent(planet, at.0, &[]) * 10;
        assert_eq!(rate(&up), (shown + TAX_STEP).min(TAX_MOST));
        let down = tax_order(&state, at, false, std::slice::from_ref(&up)).unwrap();
        assert_eq!(rate(&down), rate(&up) - TAX_STEP);
        let top = Command::SetPlanetTax {
            star: moo3_core::StarId(at.0 as u32),
            orbit: at.1,
            rate: TAX_MOST,
        };
        assert_eq!(
            tax_order(&state, at, true, std::slice::from_ref(&top)),
            None
        );
        let zero = Command::SetPlanetTax {
            star: moo3_core::StarId(at.0 as u32),
            orbit: at.1,
            rate: 0,
        };
        assert_eq!(
            tax_order(&state, at, false, std::slice::from_ref(&zero)),
            None
        );
        // A rate between two percents goes by the one the box shows.
        let between = Command::SetPlanetTax {
            star: moo3_core::StarId(at.0 as u32),
            orbit: at.1,
            rate: 189,
        };
        let from = std::slice::from_ref(&between);
        let to = [true, false].map(|up| rate(&tax_order(&state, at, up, from).unwrap()));
        assert_eq!(to, [200, 180]);
        let c = planet_info_content(&state, Some(me), &names, at.0, at.1, &[top]).unwrap();
        assert_eq!(c.view.texts["RevnuRct/EUINRect@116,36"], "45%");
        // Planet Econ AI shows the viceroy and switches it (order 72).
        assert_eq!(c.view.checks[ECON_AI], !planet.viceroy_off);
        let ai = viceroy_order(&state, at, &[]).unwrap();
        assert_eq!(
            ai,
            Command::SetViceroy {
                star: moo3_core::StarId(at.0 as u32),
                orbit: at.1,
                on: planet.viceroy_off,
            }
        );
        let back = viceroy_order(&state, at, std::slice::from_ref(&ai)).unwrap();
        assert_eq!(
            back,
            Command::SetViceroy {
                star: moo3_core::StarId(at.0 as u32),
                orbit: at.1,
                on: !planet.viceroy_off,
            }
        );
        let c = planet_info_content(
            &state,
            Some(me),
            &names,
            at.0,
            at.1,
            std::slice::from_ref(&ai),
        )
        .unwrap();
        assert_eq!(c.view.checks[ECON_AI], planet.viceroy_off);
        // The sim takes both orders.
        let mut played = state.clone();
        let r = played.advance(&[moo3_sim::CommandBuffer {
            issuer: moo3_sim::Issuer::Empire(me),
            turn: played.turn,
            commands: vec![ai, up],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        let after = planet_at(&played, at.0, at.1).unwrap();
        assert_eq!(after.viceroy_off, !planet.viceroy_off);
        // Someone else's planet shows nothing.
        assert!(planet_info_content(&state, Some(EmpireId(2)), &names, at.0, at.1, &[]).is_none());
        // Stepping goes round the empire's planets.
        let n = rows.len();
        let mut p = at;
        let all: Vec<_> = rows.iter().map(|r| (r.star, r.orbit)).collect();
        for _ in 0..n {
            p = step_planet(&all, p, false, false).unwrap();
        }
        assert_eq!(p, at);
        let (first, last) = (Some(all[0]), Some(all[n - 1]));
        assert_eq!(step_planet(&all, at, true, false), last);
        // Shift goes to an end, and so does one that is not in the list.
        assert_eq!(step_planet(&all, at, false, true), last);
        assert_eq!(step_planet(&all, all[n - 1], true, true), first);
        assert_eq!(step_planet(&all, (999, 1), false, false), first);
        assert_eq!(step_planet(&all, (999, 1), true, false), last);
    }

    #[test]
    fn combat_results_show_the_viewers_side_first() {
        use moo3_sim::battle::BattleRecord;
        let (a, b, c) = (EmpireId(1), EmpireId(2), EmpireId(3));
        let star = moo3_core::StarId(2);
        let battles = [
            BattleRecord {
                star,
                empires: [a, b],
                ships: [3, 1],
                planets: [0, 1],
                hull: [300, 80],
                lost: [0, 1],
                retreated: [0, 0],
                winner: Some(a),
                called_off: false,
                allies: Default::default(),
                casualties: Vec::new(),
                film: None,
                fought: Default::default(),
            },
            BattleRecord {
                star,
                empires: [a, c],
                ships: [1, 2],
                planets: [0, 0],
                hull: [50, 90],
                lost: [1, 0],
                retreated: [0, 0],
                winner: None,
                called_off: false,
                allies: Default::default(),
                casualties: Vec::new(),
                film: None,
                fought: Default::default(),
            },
        ];
        // Empire 2 fought only the first, on the second side.
        let mine = own_battles(&battles, b);
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].empires, [b, a]);
        assert_eq!((mine[0].ships, mine[0].hull), ([1, 3], [80, 300]));
        assert!(own_battles(&battles, EmpireId(4)).is_empty());
        // The results' music: a won and a drawn battle, victory; one
        // lost, defeat; one drawn, a draw counts as won.
        use moo3_data::music::Mood;
        assert_eq!(
            battle_mood(&own_battles(&battles, a), a),
            Some(Mood::Victory)
        );
        assert_eq!(battle_mood(&mine, b), Some(Mood::Defeat));
        assert_eq!(
            battle_mood(&own_battles(&battles, c), c),
            Some(Mood::Victory)
        );
        assert_eq!(battle_mood(&battles[..0], a), None);
        let one_each = [battles[0].clone(), battles[0].clone()];
        let even = [
            one_each[0].clone(),
            BattleRecord {
                winner: Some(b),
                ..battles[0].clone()
            },
        ];
        assert_eq!(battle_mood(&even, a), Some(Mood::Buildup));
        // An ally sees the battle it joined from its own side.
        let mut joined = battles[0].clone();
        joined.allies[1].push(moo3_sim::battle::Ally {
            empire: c,
            ships: 1,
            planets: 0,
            lost: 1,
            retreated: 0,
        });
        let theirs = own_battles(&[joined], c);
        assert_eq!(theirs[0].empires, [b, a]);
        assert_eq!(battle_mood(&theirs, c), Some(Mood::Defeat));
    }

    #[test]
    fn the_fleets_tab_lists_task_forces_and_reserves() {
        use moo3_sim::{CommandBuffer, Issuer};
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let names = Names::default();
        let me = EmpireId(1);
        let picks = FleetPicks::default();
        assert_eq!(picks.show, 0b111, "every Show box starts ticked");
        let lines = fleet_lines(&state, me, picks, &names);
        let forces = state
            .fleets
            .task_forces
            .iter()
            .filter(|t| t.owner == me && t.active())
            .count();
        assert!(forces > 0);
        let tf_lines: Vec<_> = lines
            .iter()
            .filter_map(|l| match l {
                FleetLine::TaskForce(id) => Some(*id),
                _ => None,
            })
            .collect();
        assert_eq!(tf_lines.len(), forces);
        // A picked task force lists its ships by design; its line is
        // marked.
        let id = tf_lines[0];
        let picked = FleetPicks {
            line: Some(FleetLine::TaskForce(id)),
            ..picks
        };
        let c = fleets_content(&state, Some(me), picked, &names);
        // The line's own row: the task force's icon, name and middle part.
        let (item, var_layout, var) =
            fleet_item(&state, me, FleetLine::TaskForce(id), &names, &[]).unwrap();
        assert_eq!(item.pictures["EUINRect"], "Fleets_Starships");
        assert_eq!(var_layout, FLEET_VAR_TF);
        assert!(!item.texts["sdfFINam"].is_empty());
        assert!(var.texts.contains_key("sdfFIMis"));
        assert!(var.texts["sdfFISta"].is_empty());
        let rows = fleet_ship_rows(&state, Some(me), picked, &names, &[]);
        assert!(!rows.is_empty());
        assert!(c.view.checks[FLEET_SHOW_KEYS[0]]);
        assert!(c.view.checks[FLEET_SHOW_KEYS[2]]);
        assert_eq!(c.view.texts[FLEET_SORT_BOX], "Name");
        // Nothing picked: the list's first line is (`0x515440`), and its
        // ships fill the ship list.
        let first = with_line(&state, me, picks, &names);
        assert_eq!(first.line, lines.first().copied());
        assert_eq!(first.ship, 0);
        let rows0 = fleet_ship_rows(&state, Some(me), first, &names, &[]);
        assert!(!rows0.is_empty());
        // Costs are whole numbers, cut down as the original's (fx_to_int).
        for row in rows0.iter().chain(&rows) {
            let v = ship_row_view(row, &names);
            // Its help is the design's name, over the name (`0x514310`).
            assert_eq!(v.help_words["sdfSINam"], row.name);
            assert_eq!(v.help_words.len(), 1);
            assert!(!v.texts["sdfSIMaC"].contains('.'), "{row:?}");
        }
        assert_eq!(
            shown_cost(moo3_core::Fixed::from_ratio(116, 10).unwrap()),
            "11"
        );
        // A design marked obsolete is marked OBSOLETE on its ship rows.
        let mut marked = state.clone();
        let design = marked
            .fleets
            .ships
            .iter()
            .find(|x| x.task_force == Some(id) && !x.gone)
            .map(|s| s.design);
        if let Some(design) = design {
            let e = marked.empires.iter_mut().find(|e| e.id == me).unwrap();
            e.designs[design as usize].obsolete = true;
            let rows = fleet_ship_rows(&marked, Some(me), picked, &names, &[]);
            let row = rows.iter().find(|r| r.obsolete).unwrap();
            let v = ship_row_view(row, &names);
            assert_eq!(v.texts["EUINRect@-38,-2"], "OBSOLETE");
        }
        // The buttons' orders, and the marks they leave in the row.
        let disband = fleet_button_order(&state, id, 0, &[]);
        assert_eq!(disband, Command::DisbandTaskForce { task_force: id });
        let queued = vec![disband];
        let (_, _, var) =
            fleet_item(&state, me, FleetLine::TaskForce(id), &names, &queued).unwrap();
        assert_eq!(var.texts["sdfFISta"], "DISBAND");
        // Drawn over the location, which still shows.
        assert!(!var.texts["sdfFILoc"].is_empty());
        assert_eq!(
            fleet_button_order(&state, id, 0, &queued),
            Command::KeepTaskForce { task_force: id }
        );
        let scrap = fleet_button_order(&state, id, 1, &queued);
        assert_eq!(
            scrap,
            Command::ScrapTaskForce {
                task_force: id,
                on: true
            }
        );
        let queued = vec![queued[0].clone(), scrap];
        assert_eq!(fleet_marks(&state, id, &queued), (false, true));
        assert_eq!(
            fleet_button_order(&state, id, 1, &queued),
            Command::ScrapTaskForce {
                task_force: id,
                on: false
            }
        );
        // Disbanding sends its ships to the reserve's delay box.
        let r = state.advance(&[CommandBuffer {
            issuer: Issuer::Empire(me),
            turn: state.turn,
            commands: vec![Command::DisbandTaskForce { task_force: id }],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        let lines = fleet_lines(&state, me, picks, &names);
        assert_eq!(lines.first(), Some(&FleetLine::DelayBox));
        let (item, layout, _) = fleet_item(&state, me, FleetLine::DelayBox, &names, &[]).unwrap();
        assert_eq!(item.pictures["EUINRect"], "Fleets_reserves");
        assert_eq!(layout, FLEET_VAR_RESERVE);
        // Each Show box keeps only its own kind.
        let only = |show| fleet_lines(&state, me, FleetPicks { show, ..picks }, &names);
        assert!(only(0b001)
            .iter()
            .all(|l| matches!(l, FleetLine::Reserves | FleetLine::DelayBox)));
        assert!(only(0b010)
            .iter()
            .all(|l| matches!(l, FleetLine::TaskForce(_))));
        assert!(only(0b100)
            .iter()
            .all(|l| matches!(l, FleetLine::System(_))));
        assert!(only(0).is_empty());
    }

    /// Only a row that shows can be picked, and the picked row and the
    /// scrolling stay inside lists that grew shorter.
    #[test]
    fn the_fleets_lists_scroll_and_pick_only_rows_that_show() {
        assert_eq!(list_row(0.0, 16.0, 0, 13, 20), Some(0));
        assert_eq!(list_row(207.0, 16.0, 7, 13, 20), Some(19));
        // The strip under the last whole row holds no row.
        assert_eq!(list_row(210.0, 16.0, 0, 13, 20), None);
        assert_eq!(list_row(40.0, 16.0, 0, 13, 2), None);
        assert_eq!(list_row(-1.0, 16.0, 0, 13, 20), None);
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let names = Names::default();
        let me = EmpireId(1);
        let mut picks = with_line(&state, me, FleetPicks::default(), &names);
        (picks.ship, picks.first) = (500, [500, 500]);
        let picks = with_line(&state, me, picks, &names);
        let rows = fleet_ship_rows(&state, Some(me), picks, &names, &[]);
        assert_eq!(picks.ship, rows.len() - 1);
        assert_eq!(picks.first[1], rows.len().saturating_sub(SHIP_LIST_SHOWN));
    }

    /// The six buttons change the picked row's marks as `0x5151d0` and the
    /// rest do, and the turn scraps what is marked.
    #[test]
    fn the_ship_buttons_mark_ships_and_the_turn_scraps_them() {
        use moo3_sim::{CommandBuffer, Issuer};
        let row = |ids: std::ops::Range<u32>, obsolete, marked: &[u32]| ShipRow {
            name: String::new(),
            size: 8,
            mission: String::new(),
            cost: moo3_core::Fixed::ZERO,
            obsolete,
            ships: ids.map(moo3_core::ShipId).collect(),
            marked: marked.iter().copied().map(moo3_core::ShipId).collect(),
        };
        let rows = [
            row(0..3, false, &[0]),
            row(3..5, true, &[]),
            row(5..6, true, &[]),
        ];
        let ids = |button, pick| match ship_button_order(&rows, pick, button) {
            Some(Command::ScrapShips { ships, on }) => {
                (ships.iter().map(|s| s.0).collect::<Vec<_>>(), on)
            }
            None => (Vec::new(), false),
            c => panic!("{c:?}"),
        };
        assert_eq!(ids(0, 0), (vec![1], true));
        assert_eq!(ids(1, 0), (vec![1, 2], true));
        assert_eq!(ids(2, 0), (vec![3, 4, 5], true));
        assert_eq!(ids(3, 0), (vec![0], false));
        assert_eq!(ids(4, 0), (vec![0], false));
        assert_eq!(ids(5, 1), (vec![0], false));
        // Nothing marked on the row: nothing to take off.
        assert_eq!(ids(3, 1), (vec![], false));
        assert_eq!(ids(0, 9), (vec![], false));
        // The row says how many; none does so for a row without marks.
        let names = Names::default();
        let said = |r| ship_row_view(r, &names).texts["EUINRect@53,-2"].clone();
        assert_eq!(said(&rows[0]), "SCRAP: 1");
        assert_eq!(said(&rows[1]), "");

        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let id = state
            .fleets
            .task_forces
            .iter()
            .find(|t| t.owner == me && t.active())
            .unwrap()
            .id;
        // Put a task force's ships in reserve, ready to serve.
        state.fleets.task_forces[id.0 as usize].rings = Default::default();
        state.fleets.task_forces[id.0 as usize].disbanded = true;
        for s in &mut state.fleets.ships {
            if s.task_force == Some(id) {
                s.task_force = None;
            }
        }
        let picks = FleetPicks {
            line: Some(FleetLine::Reserves),
            ..FleetPicks::default()
        };
        let rows = fleet_ship_rows(&state, Some(me), picks, &names, &[]);
        let order = ship_button_order(&rows, 0, 1).unwrap();
        let queued = [order.clone()];
        let marked = fleet_ship_rows(&state, Some(me), picks, &names, &queued);
        assert_eq!(marked[0].marked, marked[0].ships);
        let mut plain = state.clone();
        let turn = state.turn;
        plain.advance(&[]);
        let r = state.advance(&[CommandBuffer {
            issuer: Issuer::Empire(me),
            turn,
            commands: vec![order],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        for s in &rows[0].ships {
            assert!(state.fleets.ships[s.0 as usize].gone);
            assert!(!plain.fleets.ships[s.0 as usize].gone);
        }
        let money = |g: &GameState| g.empire(me).unwrap().treasury;
        assert!(money(&state) > money(&plain));
    }

    #[test]
    fn the_fleets_tab_uses_the_short_names() {
        let mut strings = moo3_data::Strings::default();
        strings.insert(moo3_data::StringTable::parse_str(
            "wsUIElem.txt",
            "\\!SHIVS\n\\- Lancer\n\\- B Cruiser\n\\!FLSVS\n\\-Detach\n\\-Squad\n",
        ));
        let names = Names {
            strings,
            ..Names::default()
        };
        assert_eq!(short_name(&names, "SHIVS", 1, "?"), "B Cruiser");
        assert_eq!(short_name(&names, "FLSVS", 0, "?"), "Detach");
        assert_eq!(short_name(&names, "FLSVS", 9, "Armada"), "Armada");
        assert_eq!(short_name(&names, "SHMVS", 0, "Recon"), "Recon");
    }

    /// `0x512fe0`: "-> Keoan -> Pinell (3)", "-> Pinell (2)", and at a star
    /// the name alone or with the way it is told to go.
    #[test]
    fn a_task_forces_place_reads_as_the_original() {
        use moo3_core::{Fixed, StarId, TaskForceId};
        use moo3_sim::travel::Leg;
        let config = moo3_sim::GalaxyConfig {
            star_count: 12,
            ..Default::default()
        };
        let mut s = GameState::new(5, &config);
        let me = EmpireId(1);
        let person = moo3_sim::Controller::Human;
        for id in 0..2 {
            let id = EmpireId(id);
            s.empires.push(moo3_sim::empire::Empire::new(
                id,
                String::new(),
                person,
                0,
                None,
            ));
        }
        s.galaxy.names = ["Drakka", "Keoan", "Pinell"].map(String::from).to_vec();
        let mut galaxy = s.galaxy.clone();
        s.fog = moo3_sim::fog::Fog::new(&galaxy);
        for star in 0..3 {
            s.fog.explore(&mut galaxy, me, StarId(star));
        }
        s.fleets = Default::default();
        s.fleets
            .task_forces
            .push(crate::orders::tests::force(me, StarId(0)));
        let id = TaskForceId(0);
        let names = Names::default();
        let place = |s: &GameState, queued: &[Command]| whereabouts(s, me, id, &names, queued);
        assert_eq!(place(&s, &[]), "Drakka");
        // Half way to Keoan, two turns off at a speed of 1.
        s.fleets.task_forces[0].travel = Some(Leg {
            to: StarId(1),
            progress: Fixed::from_int(2),
            total: Fixed::from_int(4),
        });
        assert_eq!(place(&s, &[]), "-> Keoan (2)");
        s.fleets.task_forces[0].route = vec![StarId(2)];
        let turns = |s: &GameState, r: &[StarId]| moo3_sim::travel::eta(s, id, r);
        let on = turns(&s, &[StarId(2)]).map_or(String::new(), |n| format!(" ({n})"));
        assert_eq!(place(&s, &[]), format!("-> Keoan -> Pinell{on}"));
        // A star it has not explored.
        s.fleets.task_forces[0].route = vec![StarId(3)];
        assert!(place(&s, &[]).starts_with("-> Keoan -> Unexp."));
        // At a star, told to go on this turn.
        s.fleets.task_forces[0].travel = None;
        s.fleets.task_forces[0].route.clear();
        let go = [Command::AddWaypoint {
            task_force: id,
            star: Some(StarId(1)),
        }];
        assert!(place(&s, &go).starts_with("Drakka -> Keoan"));
    }

    /// A System line holds the system ships there, not the planets' orbital
    /// ships, and a star with only those has no line (`0x512e80`).
    #[test]
    fn a_system_line_leaves_out_orbital_ships() {
        use moo3_sim::fleet::{Design, HullKind, Ship};
        let mut s = GameState::new(1, &Default::default());
        s.fleets = Default::default();
        let me = EmpireId(1);
        let person = moo3_sim::Controller::Human;
        for id in 0..2 {
            let id = EmpireId(id);
            let mut e = moo3_sim::empire::Empire::new(id, String::new(), person, 0, None);
            e.designs = [HullKind::System, HullKind::Orbital]
                .map(|kind| Design {
                    data: None,
                    name: String::new(),
                    kind,
                    mission: 0,
                    warp_speed: moo3_core::Fixed::ZERO,
                    colony_pods: 0,
                    outpost_pods: 0,
                    troop_capacity: 0,
                    hull_size: 0,
                    bombard: moo3_core::Fixed::ZERO,
                    cost: moo3_core::Fixed::ZERO,
                    deleted: false,
                    obsolete: false,
                    combat: Default::default(),
                })
                .to_vec();
            s.empires.push(e);
        }
        for (design, star) in [(0, 5), (0, 5), (1, 5), (1, 6)] {
            let id = moo3_core::ShipId(s.fleets.ships.len() as u32);
            s.fleets.ships.push(Ship {
                id,
                owner: me,
                design,
                star: moo3_core::StarId(star),
                task_force: None,
                gone: false,
                regroup: 0,
                settle: None,
                people: None,
                orbit: (design == 1).then_some(2),
            });
        }
        let names = Names::default();
        let line = FleetLine::System(moo3_core::StarId(5));
        let lines = fleet_lines(&s, me, FleetPicks::default(), &names);
        assert_eq!(lines, [line]);
        assert_eq!(line_facts(&s, me, line, &names).ships, 2);
    }

    /// The turn-200 save's 23 lines in the order the original lists them
    /// before its sort. Names alike come out by the sort's counter: from
    /// the program's start Drakka's "10  I.F. Det" goes before Achird's, as
    /// QA saw it.
    #[test]
    fn task_forces_of_one_name_go_as_the_originals_sort_leaves_them() {
        let lines = [
            (0, "Reserves", ""),
            (1, "Delay Box", ""),
            (3, "Voross", ""),
            (3, "Achird", ""),
            (3, "Jobe", ""),
            (3, "Bleoberis", ""),
            (3, "Drakka", ""),
            (3, "Solocka", ""),
            (3, "Enzu", ""),
            (3, "Tania", ""),
            (3, "Tegmine", ""),
            (3, "Que", ""),
            (2, "15  Short Wave", "Pinell"),
            (2, "10  I.F. Det", "Achird"),
            (2, "15  Col Det", "Pinell"),
            (2, "15  Carr Armad", "Keoan"),
            (2, "15  Short Pack", "Keoan"),
            (2, "15  Carr Pack", "Keoan"),
            (2, "14  Short Flot", "Drakka"),
            (2, "15  Trans Armad", "Pinell"),
            (2, "10  I.F. Det", "Drakka"),
            (2, "11  I.F. Det", "Drakka"),
            (2, "12  Long Det", "Drakka"),
        ]
        .map(|(kind, name, location)| LineFacts {
            kind,
            name: name.into(),
            size: 0,
            mission: String::new(),
            location: location.into(),
            ships: 1,
            cost: moo3_core::Fixed::ZERO,
        });
        let twins = |mut counter: isize| {
            let mut v = lines.clone();
            let less = |a: &LineFacts, b: &LineFacts| fleet_order(a, b, 0).is_lt();
            crate::task_force_window::quick_sort(&mut v, &less, &mut counter);
            assert!(v.windows(2).all(|w| !less(&w[1], &w[0])));
            [2, 3].map(|i| v[i].location.clone())
        };
        assert_eq!(FleetPicks::default().counter[0], -4);
        assert_eq!(twins(-4), ["Drakka", "Achird"]);
        assert_eq!(twins(2), ["Achird", "Drakka"]);
    }

    #[test]
    fn the_fleets_list_sorts_as_the_original() {
        use moo3_core::Fixed;
        let line = |kind, name: &str, size, ships, cost| LineFacts {
            kind,
            name: name.into(),
            size,
            mission: String::new(),
            location: String::new(),
            ships,
            cost: Fixed::from_int(cost),
        };
        let mut lines = vec![
            line(2, "Bravo", 1, 5, 3),
            line(3, "Alpha", 0, 2, 9),
            line(1, "Delay Box", 0, 1, 1),
            line(2, "Charlie", 4, 1, 1),
            line(0, "Reserves", 0, 9, 1),
        ];
        let names = |lines: &[LineFacts]| lines.iter().map(|l| l.name.clone()).collect::<Vec<_>>();
        // By name: the reserve and delay box first, the rest A to Z.
        lines.sort_by(|a, b| fleet_order(a, b, 0));
        assert_eq!(
            names(&lines),
            ["Reserves", "Delay Box", "Alpha", "Bravo", "Charlie"]
        );
        // Size goes smallest first, ships and cost largest first.
        lines.sort_by(|a, b| fleet_order(a, b, 1));
        assert_eq!(names(&lines)[2..], ["Alpha", "Bravo", "Charlie"]);
        lines.sort_by(|a, b| fleet_order(a, b, 4));
        assert_eq!(names(&lines)[2..], ["Bravo", "Alpha", "Charlie"]);
        lines.sort_by(|a, b| fleet_order(a, b, 5));
        assert_eq!(names(&lines)[2..], ["Alpha", "Bravo", "Charlie"]);
        assert_eq!(names(&lines)[..2], ["Reserves", "Delay Box"]);
    }

    /// QA's turn-217 save by size: the systems from the fewest ships to the
    /// most, then the task forces from Detach to Armada.
    #[test]
    fn by_size_systems_come_before_the_smallest_task_forces() {
        let system = |name: &str, ships: usize| LineFacts {
            kind: 3,
            name: name.into(),
            size: ships as i64 - 100_000_000,
            mission: String::new(),
            location: String::new(),
            ships,
            cost: moo3_core::Fixed::ZERO,
        };
        let force = |name: &str, size| LineFacts {
            kind: 2,
            size,
            ..system(name, 1)
        };
        let mut lines = [
            force("15  Carr Armad", 5),
            system("Voross", 27),
            force("10  I.F. Det", 0),
            system("Drakka", 6),
            force("14  Short Flot", 2),
            system("Enzu", 12),
        ];
        lines.sort_by(|a, b| fleet_order(a, b, 1));
        assert_eq!(
            lines.map(|l| l.name),
            [
                "Drakka",
                "Enzu",
                "Voross",
                "10  I.F. Det",
                "14  Short Flot",
                "15  Carr Armad"
            ]
        );
    }

    /// The ship list beside it: small hulls first, but the design with the
    /// most ships first and the dearest first.
    #[test]
    fn the_ship_list_sorts_as_the_original() {
        let row = |name: &str, size, ships: u32, cost| ShipRow {
            name: name.into(),
            size,
            mission: String::new(),
            cost: moo3_core::Fixed::from_int(cost),
            obsolete: false,
            ships: (0..ships).map(moo3_core::ShipId).collect(),
            marked: Vec::new(),
        };
        let mut rows = [row("B", 3, 1, 4), row("A", 7, 2, 1), row("C", 1, 9, 2)];
        let mut by = |sort| {
            rows.sort_by(|a, b| ship_order(a, b, sort));
            rows.each_ref().map(|r| r.name.clone()).concat()
        };
        assert_eq!([0, 1, 3, 4].map(&mut by), ["ABC", "CBA", "CAB", "BCA"]);
    }

    #[test]
    fn the_shipyards_add_change_and_remove_parts_by_hand() {
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = Some(EmpireId(1));
        let names = Names::default();
        let mut nd = NewDesign::default();
        start_design(&state, me, &mut nd);
        let (catalog, _) = design_catalog(&state, state.empire(EmpireId(1)).unwrap()).unwrap();
        let weapon = moo3_sim::designer::HandPart::Weapon {
            weapon: 0,
            mount: 0,
            mods: Vec::new(),
            count: 1,
        };
        let before = nd.draft.as_ref().unwrap().design.items.len();
        let d = nd.draft.as_mut().unwrap();
        assert!(moo3_sim::designer::add_by_hand(d, &catalog, &weapon));
        let d = nd.draft.as_ref().unwrap();
        assert_eq!(d.design.items.len(), before + 1);
        // The weapon goes in at place 1 of the parts: line 1 of the box,
        // under the armour.
        new_design_parts(PartClick::Line(1), &state, me, &mut nd);
        new_design_parts(PartClick::More, &state, me, &mut nd);
        let d = nd.draft.as_ref().unwrap();
        assert_eq!(moo3_sim::designer::count_of(&d.design.items[1]), 2);
        new_design_parts(PartClick::Remove, &state, me, &mut nd);
        assert_eq!(nd.draft.as_ref().unwrap().design.items.len(), before);
        let (view, _) = new_design_view(&state, me, &names, &nd).unwrap();
        assert!(view.texts["_capacit/@38,14"].contains('/'));
        // The next part has the picked line now, and the pane tells it.
        let told = |nd: &NewDesign| {
            let (d, line) = nd.pane.as_ref().unwrap();
            (d.items.len(), *line)
        };
        assert_eq!((nd.part_pick, told(&nd)), (1, (before, 1)));
        // Taking off the last one goes to the part above.
        let d = nd.draft.as_mut().unwrap();
        d.design.items.truncate(1);
        assert!(moo3_sim::designer::add_by_hand(d, &catalog, &weapon));
        new_design_parts(PartClick::Line(1), &state, me, &mut nd);
        new_design_parts(PartClick::Remove, &state, me, &mut nd);
        assert_eq!((nd.part_pick, told(&nd)), (0, (1, 0)));
        // Past the end nothing is lit and the words stay.
        nd.part_pick = 9;
        nd.light();
        assert_eq!(told(&nd), (1, 0));
    }

    /// The graph's lines have no gaps in a window of any size, and are as
    /// thick all along: at 1280 by 800, a third larger than the original's
    /// screen, every third column was left out.
    #[test]
    fn the_graphs_lines_are_solid_in_a_window_of_any_size() {
        let line = [
            [0.0, 60.0],
            [40.0, 60.0],
            [45.0, 54.0],
            [50.0, 54.0],
            [55.0, 57.0],
            [100.0, 57.0],
        ];
        // The windows' heights over the original's 600, from 480 to 2160.
        for high in [
            480, 600, 720, 768, 800, 900, 1024, 1050, 1080, 1200, 1440, 2160,
        ] {
            let k = high as f32 / 600.0;
            for off in [[0.0, 0.0], [7.0, 3.0]] {
                let size = [93.0, 80.0].map(|v: f32| (v * k).round() as u32);
                let mut canvas = crate::battle_canvas::Canvas::new(size);
                draw_graph_line(&mut canvas, &line, off, k, [0.0, 255.0, 255.0]);
                let [wide, tall] = size.map(|v| v as usize);
                let lit = |x: usize, y: usize| canvas.image.rgba[(y * wide + x) * 4 + 1] == 255;
                let columns: Vec<Vec<usize>> = (0..wide)
                    .map(|x| (0..tall).filter(|y| lit(x, *y)).collect())
                    .collect();
                let thick = (k.round() as usize).max(1);
                for (x, rows) in columns.iter().enumerate() {
                    assert!(rows.len() >= thick, "{high}: a gap at {x}");
                    let run = rows[rows.len() - 1] - rows[0] + 1;
                    assert_eq!(run, rows.len(), "{high}: a hole at {x}");
                }
                // Side by side or corner to corner, as the original's do.
                for (x, two) in columns.windows(2).enumerate() {
                    let near = |a: &usize, b: &usize| a.abs_diff(*b) <= 1;
                    let meet = two[0].iter().any(|a| two[1].iter().any(|b| near(a, b)));
                    assert!(meet, "{high}: broken after {x}");
                }
                // Level at both ends, and no thicker there than elsewhere.
                let level = |rows: &Vec<usize>| rows.len() == thick;
                let last = (40.0 - off[0]) * k - 2.0;
                assert!(columns[..last as usize].iter().all(level), "{high}");
                assert!(columns[(56.0 * k) as usize..].iter().all(level), "{high}");
            }
        }
    }

    #[test]
    fn the_victory_tabs_show_status_history_and_expeditions() {
        use moo3_sim::{CommandBuffer, Issuer};
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let names = Names::default();
        let c = victory_status(&state, Some(me), &names, 0);
        assert_eq!(c.view.texts["AntrnX0R#2"], "Not Discovered");
        assert_eq!(c.view.texts[EXPEDITION_BOX], "Detachment");
        // As the original: no X's description, ACTIVITY over the first
        // column, and no phase lines while no expedition is out.
        assert_eq!(c.view.texts["AntrnX0R#3"], "");
        assert_eq!(c.view.texts["Header1"], "ACTIVITY");
        assert!(c.view.hide.iter().any(|h| h == "OutbondR"));
        // The naval balance counts ships in task forces alone, and none
        // of those sent off.
        let first = {
            let mut forces = state.fleets.task_forces.iter();
            let mine = forces.find(|t| t.owner == me && t.active() && t.travel.is_none());
            mine.unwrap().clone()
        };
        let before = naval_forces(&state, me);
        let own = state.fleets.ships.iter().filter(|s| s.owner == me);
        assert!(before <= own.count());
        let task_force = first.id;
        let r = state.advance(&[CommandBuffer {
            issuer: Issuer::Empire(me),
            turn: state.turn,
            commands: vec![Command::SendExpedition { task_force }],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        let away = state.fleets.ships.iter();
        let away = away.filter(|s| s.task_force == Some(task_force) && !s.gone);
        assert_eq!(naval_forces(&state, me), before - away.count());
        let rows = expedition_rows(&state, &names, me);
        assert!(rows[0].1[0].starts_with("Antaran Task Force 1: "));
        let c = victory_status(&state, Some(me), &names, 0);
        assert!(!c.view.hide.iter().any(|h| h == "OutbondR"));
        // An X counts once someone has it and the player works on it.
        let id = moo3_sim::antarans::tech_id(2);
        let rules = state.races.clone().unwrap();
        let app = rules.research.applications.iter().position(|a| a.id == id);
        let project = moo3_sim::projects::Project {
            state: moo3_sim::projects::state::AVAILABLE,
            ..Default::default()
        };
        let i = state.empires.iter().position(|e| e.id == me).unwrap();
        state.empires[i].tech.apps[app.unwrap()].project = Some(project);
        assert_eq!(antaran_stage(&state, me, 2), 0);
        state.antarans.claimed[2] = true;
        assert_eq!(antaran_stage(&state, me, 2), 2);
        // HISTORY: this turn's figures, from the power graph's snapshots.
        let view = HistoryView::default();
        let h = victory_history(&state, me, Shown::Empire(me), &names, &view);
        let planets = h.view.texts["PlntCntR#2"].split(' ').next().unwrap();
        assert!(planets.parse::<u32>().unwrap() > 0, "{:?}", h.view.texts);
        assert!(h.view.hide.iter().any(|x| x == "PowerGrf"));
        assert_eq!(h.view.texts["YAxsMulR"], "1.00");
        assert!(h.view.checks[SHOW_GRID]);
        // Its graph: a line for the viewer, five pixels a turn, as high
        // as the rect at least.
        let g = history_graph(&state, me, &view, [518.0, 362.0]);
        assert_eq!(g.size, [518.0, 362.0]);
        assert!(!g.lines.is_empty());
        let mine = &g.lines[0].1;
        assert_eq!(mine[0][0], 0.0);
        assert_eq!(
            mine.last().unwrap()[0],
            (state.turn + 1) as f32 * GRAPH_TURN
        );
        // A turn's place has the snapshot after it, as the turn data does
        // (QA 338), cut to a pixel; and only turns there have been are
        // numbered across, however wide the rect.
        let seen = [10, 11, 12, 13].map(|planets| {
            let mut s = state.events.history[0].clone();
            s.planets = [planets; 32];
            s
        });
        let mut young = state.clone();
        young.turn = 2;
        young.events.history = seen.to_vec();
        let g = history_graph(&young, me, &view, [518.0, 362.0]);
        let mine = &g.lines[0].1;
        let up = |planets: f32| 362.0 - planets * 3.0;
        assert_eq!(
            mine[1..],
            [[5.0, up(11.0)], [10.0, up(12.0)], [15.0, up(13.0)]]
        );
        assert!(g.columns.is_empty(), "{:?}", g.columns);
        // 39 up and 25 more are less than one step of 75.
        assert!(g.rows.is_empty(), "{:?}", g.rows);
        // Steps as in the original's picture: 6 up over a turn, 3 down.
        assert_eq!(
            graph_steps([0.0, 273.0], [5.0, 267.0]),
            [
                [0.0, 271.0, 273.0],
                [1.0, 270.0, 271.0],
                [2.0, 269.0, 270.0],
                [3.0, 268.0, 269.0],
                [4.0, 267.0, 268.0]
            ]
        );
        assert_eq!(
            graph_steps([0.0, 291.0], [5.0, 294.0]),
            [
                [0.0, 291.0, 291.0],
                [1.0, 291.0, 292.0],
                [2.0, 292.0, 292.0],
                [3.0, 292.0, 293.0],
                [4.0, 293.0, 293.0]
            ]
        );
        // Taken off the graph, it has no line.
        let off = HistoryView {
            hidden: history_empires(&state, me),
            ..HistoryView::default()
        };
        assert!(history_graph(&state, me, &off, [518.0, 362.0])
            .lines
            .is_empty());
        // Its list has the viewer, and each row its flag; only the picked
        // one is lit.
        assert!(history_empires(&state, me).contains(&Shown::Empire(me)));
        let row = history_row(&state, Shown::Empire(me), false);
        assert_eq!(row.texts[HISTORY_ROW], state.empire(me).unwrap().name);
        assert!(row.pictures["EmprFlgR"].starts_with("pflag"));
        assert!(row.unlit.contains(&HISTORY_ROW.to_string()));
        assert!(history_row(&state, Shown::Empire(me), true)
            .unlit
            .is_empty());
        // A dead empire whose slot another took keeps its part of the
        // history, when the viewer had met it; the other's starts after.
        let slot = EmpireId(2);
        let one = state.events.history[0].clone();
        state.events.history = vec![one; 4];
        state.turn = 3;
        for s in &mut state.events.history {
            s.met[1] = 0b110;
            s.planets[2] = 7;
        }
        state.events.fallen = vec![moo3_sim::events::Fallen {
            empire: slot,
            name: "Gone".into(),
            race: 0,
            flag: 3,
            colour: 4,
            death: None,
            from: 0,
            until: 2,
        }];
        let gone = Shown::Fallen(0);
        assert!(history_empires(&state, me).contains(&gone));
        assert_eq!(history_row(&state, gone, false).texts[HISTORY_ROW], "Gone");
        let at = |who, turn| {
            let h = HistoryView {
                turn: Some(turn),
                ..Default::default()
            };
            victory_history(&state, me, who, &names, &h).view.texts["PlntCntR#2"].clone()
        };
        assert!(at(gone, 1).starts_with("7 "));
        assert_eq!(at(gone, 3), "N/A");
        assert_eq!(at(Shown::Empire(slot), 1), "N/A");
        assert!(at(Shown::Empire(slot), 3).starts_with("7 "));
        let mut h = HistoryView::default();
        // Eight rows of 25 in 150: a notch is 5 of the 30 the thumb goes,
        // 8.3 of the 50 pixels under the box, which show as nine.
        h.scroll(8, 1);
        assert_eq!(h.list.above(history_fit(8)), 9.0);
        h.scroll(8, 9);
        assert_eq!(h.list.above(history_fit(8)), 50.0);
        h.scroll(8, -9);
        assert_eq!(h.list, Bar::default());
    }

    #[test]
    fn deploying_twice_sends_two_expeditions() {
        use moo3_sim::military_ai::expedition_of_size;
        use moo3_sim::{CommandBuffer, Issuer};
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        // With every ship in the reserve.
        for t in &mut state.fleets.task_forces {
            t.disbanded = true;
            t.rings = Default::default();
        }
        for s in &mut state.fleets.ships {
            s.task_force = None;
            s.regroup = 0;
        }
        let first = expedition_of_size(&state, me, 0, &[]).expect("a first expedition");
        assert!(matches!(first, Command::FormExpedition { size: 0, .. }));
        // The second takes ships the first left, or there is none.
        let second = expedition_of_size(&state, me, 0, std::slice::from_ref(&first));
        let commands: Vec<_> = std::iter::once(first).chain(second).collect();
        let sent = commands.len();
        let r = state.advance(&[CommandBuffer {
            issuer: Issuer::Empire(me),
            turn: state.turn,
            commands,
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        let mine = state.antarans.expeditions.iter().filter(|x| x.empire == me);
        assert_eq!(mine.count(), sent);
    }

    #[test]
    fn the_planets_list_runs_by_system_name_and_orbit() {
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let rows = known_planet_rows(&state, me);
        let spots: Vec<_> = rows
            .iter()
            .map(|r| (state.galaxy.names[r.star].clone(), r.orbit))
            .collect();
        assert!(spots.is_sorted());
        // The homeworld is among its system's planets, not put first.
        let home = state.empire(me).and_then(|e| e.home).unwrap().0 as usize;
        assert!(rows.iter().any(|r| r.own && r.star == home));
    }

    #[test]
    fn the_planets_boxes_list_the_originals_lines() {
        // Without the game's strings: the plain words.
        let plain = Names::default();
        let sorts = planet_sort_words(&plain);
        assert_eq!((sorts.len(), &*sorts[0]), (17, "None"));
        assert_eq!(planet_view_words(&plain).len(), 20);
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        // An English install has the same words as the fallbacks.
        let names = Names {
            strings: install.strings("English").unwrap(),
            ..Names::default()
        };
        assert_eq!(planet_sort_words(&names), sorts);
        assert_eq!(planet_detail_words(&names), planet_detail_words(&plain));
        assert_eq!(
            planet_view_words(&names),
            [
                "Dominant",
                "Humanoid",
                "Etherean",
                "Geodic",
                "Cybernetik",
                "Ichthytosian",
                "Harvesters",
                "Insectoid",
                "Saurian",
                "Metashifters",
                "NonCorporeal",
                "Protoplasmic",
                "Plant",
                "Fungal",
                "Avian",
                "Gargantua",
                "Bulrathi",
                "Mrrshan",
                "Elerians",
                "Gnolam",
            ]
        );
    }

    /// A game on the install's rules with five planets empire 1 knows: its
    /// own at orbits 1 and 2 of `Alpha`, empire 2's at 3 and nobody's at 4,
    /// and its own at orbit 1 of `Beta`.
    fn five_planets() -> Option<GameState> {
        use moo3_core::Fixed;
        let real = crate::orders::tests::real_game()?;
        let me = EmpireId(1);
        let mut state = real.clone();
        let mut alpha = real.galaxy.systems.iter().flatten().next()?.clone();
        let mut beta = alpha.clone();
        let of = |orbit, owner| {
            let mut p = planet(orbit, owner);
            for r in &mut p.body.regions {
                r.population = Fixed::ZERO;
                r.people = None;
                r.unrest = Fixed::ZERO;
            }
            p
        };
        alpha.planets = vec![
            of(1, Some(me)),
            of(2, Some(me)),
            of(3, Some(EmpireId(2))),
            of(4, None),
        ];
        beta.planets = vec![of(1, Some(me))];
        state.galaxy.systems = vec![Some(beta), Some(alpha)].into();
        state.galaxy.names = vec!["Beta".into(), "Alpha".into()];
        state.fog.explored = vec![1 << 1, 1 << 1];
        Some(state)
    }

    /// Each sort of `0x4cd940` on five planets, from their figures at
    /// (star, orbit): Alpha is star 1, Beta star 0.
    #[test]
    fn every_planet_sort_goes_as_the_originals() {
        use moo3_core::Fixed;
        use moo3_sim::system::{People, Planet};
        let Some(base) = five_planets() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let order = |state: &GameState, sort: [usize; 2]| {
            let picks = PlanetPicks {
                sort,
                ..PlanetPicks::default()
            };
            planets_list(state, me, &Names::default(), picks).2
        };
        let (a1, a2, a3, a4, b1) = ((1, 1), (1, 2), (1, 3), (1, 4), (0, 1));
        // With no sort, and with all even: the star's name, then the orbit.
        for by in [0, 1] {
            assert_eq!(order(&base, [by, 0]), [a1, a2, a3, a4, b1]);
        }
        // `set` gives each planet its figure of 5, 9, 7, 8 and 9.
        let with = |set: &dyn Fn(&mut Planet, u8)| {
            let mut s = base.clone();
            for ((star, orbit), n) in [(a1, 5), (a2, 9), (a3, 7), (a4, 8), (b1, 9)] {
                let system = s.galaxy.systems[star].as_mut().unwrap();
                let p = system.planets.iter_mut().find(|p| p.orbit == orbit);
                set(p.unwrap(), n);
            }
            s
        };
        // What every planet has: the largest first, whoever holds it.
        let all = [a2, b1, a4, a3, a1];
        let people = |p: &mut Planet, n: u8| {
            p.body.regions[0].population = Fixed::from_int(n.into());
            p.body.regions[0].people = Some(People {
                species: n,
                race: 0,
            });
        };
        assert_eq!(order(&with(&|p, n| p.body.size = n), [3, 0]), all);
        assert_eq!(order(&with(&|p, n| p.body.gravity = n), [4, 0]), all);
        assert_eq!(order(&with(&|p, n| p.body.minerals = n), [6, 0]), all);
        assert_eq!(order(&with(&people), [13, 0]), all);
        // What only a colony has: others' planets after all the viewer's,
        // even one with 0, however much they have.
        let own = [a2, b1, a1, a3, a4];
        let fixed = |n: u8| Fixed::from_int(i64::from(n) - 5);
        let unrest = |p: &mut Planet, n: u8| p.body.regions[0].unrest = fixed(n);
        assert_eq!(order(&with(&unrest), [7, 0]), own);
        assert_eq!(order(&with(&|p, n| p.economy.bio = fixed(n)), [8, 0]), own);
        assert_eq!(
            order(&with(&|p, n| p.economy.minerals = fixed(n)), [9, 0]),
            own
        );
        assert_eq!(
            order(&with(&|p, n| p.economy.industry = fixed(n)), [10, 0]),
            own
        );
        assert_eq!(
            order(&with(&|p, n| p.economy.research = fixed(n)), [11, 0]),
            own
        );
        assert_eq!(
            order(&with(&|p, n| p.budget.income = n.into()), [12, 0]),
            own
        );
        // Yards by the hulls their modules add: Alpha 2's and Beta 1's.
        let rules = base.races.clone().unwrap();
        let mut yards = rules.research.applications.iter();
        let yard = yards.find(|a| a.hull_bld > 0).unwrap();
        let tag = moo3_sim::modifiers::Tag::new(&yard.id);
        let docks = |p: &mut Planet, n: u8| {
            if n == 9 {
                p.buildings.push(tag);
            }
        };
        assert_eq!(order(&with(&docks), [14, 0]), [a2, b1, a1, a3, a4]);
        // Races by number from the lowest, a planet with no people last.
        let settled = |p: &mut Planet, n: u8| {
            if n != 5 {
                people(p, n);
            }
        };
        assert_eq!(order(&with(&settled), [15, 0]), [a3, a4, a2, b1, a1]);
        // Empires by number, a planet nobody holds last.
        assert_eq!(order(&base, [16, 0]), [a1, a2, b1, a3, a4]);
        // The secondary sort settles ties, before the names do: by empire,
        // then size.
        let sized = with(&|p, n| p.body.size = n);
        assert_eq!(order(&sized, [16, 3]), [a2, b1, a1, a3, a4]);
        assert_eq!(order(&sized, [1, 3]), [a2, a4, a3, a1, b1]);
    }

    /// VIEW BY: which species each reader goes by, on the install's rules.
    #[test]
    fn view_by_shows_the_planets_for_a_species() {
        use moo3_core::Fixed;
        use moo3_sim::system::People;
        let Some(mut state) = five_planets() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let names = Names::default();
        let rules = state.races.clone().unwrap();
        // Every species VIEW BY lists has its ideal climate and gravity.
        for s in 0..VIEWED_SPECIES {
            assert!(rules.habitability.iter().any(|h| h.species == s), "{s}");
            assert!(rules.population.preferred_gravity.get(s as usize).is_some());
        }
        // Climates that suit species 0 and one unlike it best: found on the
        // rules' own scale.
        let probe = planet_at(&state, 1, 4).unwrap().clone();
        let mut climates = Vec::new();
        for t in (10..=100).step_by(5) {
            for a in (10..=120).step_by(5) {
                let mut p = probe.clone();
                p.body.temperature_index = t;
                p.body.atmosphere = a;
                climates.push(p.body);
            }
        }
        let class = |body: &moo3_sim::system::Body, s: i64| {
            let mut p = probe.clone();
            p.body = body.clone();
            crate::system_screen::class_for(&state, &p, s).unwrap()
        };
        let mine = own_species(&state, me).unwrap();
        let (good, bad, other) = (0..VIEWED_SPECIES)
            .filter(|s| *s != mine)
            .find_map(|s| {
                let good = climates
                    .iter()
                    .find(|b| class(b, mine) <= 1 && class(b, s) >= 5)?;
                let bad = climates
                    .iter()
                    .find(|b| class(b, mine) >= 5 && class(b, s) <= 1)?;
                Some((good.clone(), bad.clone(), s))
            })
            .unwrap();
        let view = other as usize + 1;
        // a3 suits the viewer's species, a4 the other one, which lives there.
        let planets = &mut state.galaxy.systems[1].as_mut().unwrap().planets;
        for p in planets.iter_mut() {
            p.body = if p.orbit == 4 {
                bad.clone()
            } else {
                good.clone()
            };
        }
        let regions = &mut planets[3].body.regions;
        regions[0].population = Fixed::from_int(3);
        regions[0].people = Some(People {
            species: other as u8,
            race: 0,
        });
        // The arrow: under Dominant, for whoever lives there, or the viewer's
        // own species on an empty planet.
        let arrow = |orbit, view| {
            let line = planet_line(&state, me, &names, (1, orbit), [0, view]).unwrap();
            line.view.shift["plsHBInd"][1] + 28.0
        };
        let at = |orbit, s| {
            let p = planet_at(&state, 1, orbit).unwrap();
            habitability_arrow(crate::system_screen::class_for(&state, p, s).unwrap())
        };
        assert_eq!((arrow(3, 0), arrow(4, 0)), (at(3, mine), at(4, other)));
        assert_eq!(
            (arrow(3, view), arrow(4, view)),
            (at(3, other), at(4, other))
        );
        assert_eq!(arrow(4, mine as usize + 1), at(4, mine));
        assert_ne!(arrow(4, mine as usize + 1), arrow(4, 0));
        // The most people: each species its own on an empty planet; on a4
        // the region with people keeps theirs, whoever is asked for.
        let room = |orbit, view: usize| {
            let p = planet_at(&state, 1, orbit).unwrap();
            let asked = shown_species(&state, me, p, view).map(|s| s as u8);
            state.planet_room(p, me, asked)
        };
        let own_view = mine as usize + 1;
        assert_eq!(room(3, 0), room(3, own_view));
        assert!(room(3, own_view) > room(3, view));
        assert_eq!(room(4, 0), room(4, view));
        assert!(room(4, 0) > room(4, own_view));
        assert!(room(4, own_view) > Fixed::ZERO);
        // The gravity's colour goes by the species' own.
        let likes = &rules.population.preferred_gravity;
        let heavy = (0..VIEWED_SPECIES).find(|s| likes[*s as usize] != likes[mine as usize]);
        let heavy = heavy.unwrap() as usize;
        planets_gravity(&mut state, likes[heavy]);
        let colour = |view| {
            let line = planet_line(&state, me, &names, (1, 3), [0, view]).unwrap();
            line.middle_view.colours["plstRInG/@119,3"]
        };
        assert_eq!(colour(heavy + 1), GREEN);
        assert_ne!(colour(mine as usize + 1), GREEN);
        assert_eq!(colour(0), colour(mine as usize + 1), "nobody lives there");
        // The Terraform Zone sort and Similar Environment go by the viewer's
        // own species under Dominant, though the other lives on a4.
        let list = |by, filters, view| {
            let picks = PlanetPicks {
                sort: [by, 0],
                view,
                filters,
            };
            let spots = planets_list(&state, me, &names, picks).2;
            let alpha = spots.into_iter().filter(|(star, _)| *star == 1);
            alpha.map(|(_, orbit)| orbit).collect::<Vec<_>>()
        };
        assert_eq!(list(2, 0, 0), [1, 2, 3, 4]);
        assert_eq!(list(2, 0, view), [4, 1, 2, 3]);
        let similar = 1 << 6;
        assert_eq!(list(0, similar, 0), [1, 2, 3]);
        assert_eq!(list(0, similar, view), [4]);
        // In 1.3 they go by whom the arrow is for: a4 suits those who live
        // there, and the list follows the arrows.
        let mut newer = state.clone();
        newer.edition = moo3_sim::Edition::V1_3;
        let newer_list = |by, filters, view| {
            let picks = PlanetPicks {
                sort: [by, 0],
                view,
                filters,
            };
            let spots = planets_list(&newer, me, &names, picks).2;
            let alpha = spots.into_iter().filter(|(star, _)| *star == 1);
            alpha.map(|(_, orbit)| orbit).collect::<Vec<_>>()
        };
        assert_eq!(newer_list(0, similar, 0), [1, 2, 3, 4]);
        assert_eq!(newer_list(0, similar, view), [4]);
        let classes = newer_list(2, 0, 0).into_iter().map(|orbit| {
            let p = planet_at(&newer, 1, orbit).unwrap();
            let s = shown_species(&newer, me, p, 0).unwrap();
            crate::system_screen::class_for(&newer, p, s).unwrap()
        });
        assert!(classes.is_sorted());
        // The Fertility sort goes by the species the line is shown for.
        for view in [0, view, mine as usize + 1] {
            let level = |orbit: &u8| {
                let p = planet_at(&state, 1, *orbit).unwrap();
                let s = shown_species(&state, me, p, view).unwrap();
                crate::system_screen::average_fertility(&state, p, s).unwrap()
            };
            let levels: Vec<_> = list(5, 0, view).iter().map(level).collect();
            assert!(levels.windows(2).all(|w| w[0] >= w[1]), "{levels:?}");
        }
    }

    fn planets_gravity(state: &mut GameState, gravity: u8) {
        for system in state.galaxy.systems.iter_mut().flatten() {
            for p in &mut system.planets {
                p.body.gravity = gravity;
            }
        }
    }

    #[test]
    fn a_queue_line_names_its_first_item_and_its_turns() {
        let mut item = moo3_sim::shipyard::BuildItem {
            scrap: false,
            design: 0,
            count: 1,
            cost: 100,
            min_turns: 0,
            turns: 0,
            progress: 25,
            building: None,
            troop: true,
            governor: false,
            region: None,
        };
        // No money is 0 turns; money too small for a point is the
        // original's largest number (`0x6651a0`).
        let queue = [item.clone()];
        assert_eq!(queue_turns(&queue, 0, 0), 0);
        assert_eq!(queue_turns(&queue, 40, 30), 3);
        assert_eq!(queue_turns(&queue, 1, 0), 2_147_483_647);
        // A count shows only above one, and a troop is no design.
        let names = Names::default();
        assert_eq!(build_item_name(None, &names, &item), UNIT_NAMES[0]);
        // A unit goes by its technology's name in the game's strings.
        let mut own = Names::default();
        own.techs.insert("SpcMarin".into(), "Marine".into());
        item.design = moo3_sim::ground::unit::MARINE as u16;
        assert_eq!(build_item_name(None, &own, &item), "Marine");
        item.design = 0;
        item.count = 5;
        assert_eq!(
            build_item_name(None, &names, &item),
            format!("{} x 5", UNIT_NAMES[0])
        );
        item.building = Some((moo3_sim::modifiers::Tag::new("MassSynt"), 0));
        assert_eq!(build_item_name(None, &names, &item), "MassSynt");
        // A building's tag is its technology's id cut to eight letters.
        own.techs
            .insert("PlanetCmp".into(), "Planetology Complex".into());
        item.building = Some((moo3_sim::modifiers::Tag::new("PlanetCmp"), 0));
        assert_eq!(build_item_name(None, &own, &item), "Planetology Complex");
    }

    /// Tags hold eight letters, so an id of nine loses its last and one of
    /// seven has a space before it.
    #[test]
    fn a_buildings_tag_finds_its_technology() {
        let mut names = Names::default();
        for id in ["PlanetCmp", "PlanetCon", "MassSynt", "Weather"] {
            names.techs.insert(id.into(), format!("the {id}"));
        }
        for id in ["PlanetCmp", "PlanetCon", "MassSynt", "Weather"] {
            let tag = moo3_sim::modifiers::Tag::new(id).to_string();
            assert_eq!(names.tech_id(&tag), id);
            assert_eq!(names.tech_id(id), id);
            assert_eq!(names.tech_name(&tag), format!("the {id}"));
        }
        assert_eq!(names.tech_name("NoSuch"), "NoSuch");
    }

    /// Every technology of the install's sheet is found by its tag, so no two
    /// share one.
    #[test]
    fn every_technology_is_found_by_its_tag() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let tree = moo3_data::rules::tech::load(&install.rules().unwrap()).unwrap();
        let strings = install.strings("English").unwrap();
        let names = Names::from_tech(&tree).with_strings(&strings);
        for id in names.techs.keys() {
            let tag = moo3_sim::modifiers::Tag::new(id).to_string();
            assert_eq!(names.tech_id(&tag), id);
        }
        assert_eq!(names.tech_name("PlanetCm"), "Planetology Complex");
    }

    #[test]
    fn a_planet_line_names_its_people_yards_and_money() {
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let mut strings = moo3_data::Strings::default();
        strings.insert(moo3_data::StringTable::parse_str(
            "t.txt",
            "\\!SPECS\r\n\\-Kind0\r\n\\-Kind1\r\n\r\n\\*SPECS013 Elder\r\n",
        ));
        let names = Names {
            strings,
            ..Names::default()
        };
        assert_eq!(species_name(&names, 1), "Kind1");
        assert_eq!(species_name(&names, 19), "Elder");
        let me = EmpireId(1);
        let own = known_planet_rows(&state, me)
            .into_iter()
            .find(|r| r.own)
            .unwrap();
        let line = planet_line(&state, me, &names, (own.star, own.orbit), [0, 0]).unwrap();
        let p = planet_at(&state, own.star, own.orbit).unwrap();
        let au = &line.middle_view.texts["plstRItm/@44,51"];
        assert_eq!(*au, format!("{} AU", p.budget.income));
        let people = &line.view.texts["plstRPop/@3,37"];
        assert!(people.contains(" - "), "{people}");
        assert_eq!(line.view.texts["plstRPop/@4,53"], "100% of population");
        let hull = moo3_sim::planet_buildings::max_hull(&state.races.as_ref().unwrap().research, p);
        let yards = &line.details_view.texts["@7,50#2"];
        assert_eq!(
            *yards,
            hull.to_string(),
            "the class's words come from the strings"
        );
    }

    /// The schools' possibilities go by the ids' last letters, two at
    /// most, and leave out what is hidden, already open or another
    /// school's.
    #[test]
    fn upcoming_possibilities_are_the_first_two_by_the_ids_last_letters() {
        use moo3_sim::projects::{state, App, AppRule, Project, Requirement};
        use moo3_sim::research::{FieldRule, Research, ResearchRules, SchoolRule};
        let field = |school| FieldRule {
            id: format!("F{school}"),
            school: Some(school),
            multiplier: moo3_core::Fixed::ONE,
            base: moo3_core::Fixed::ONE,
        };
        let app = |id: &str, fields: &[usize]| AppRule {
            id: id.into(),
            keep: true,
            hidden: false,
            antaran_x: false,
            requires: fields
                .iter()
                .map(|&f| Requirement {
                    field: Some(f),
                    antaran: false,
                    level: 3,
                })
                .collect(),
            effects: Vec::new(),
            cost: None,
            min_turns: None,
            hull_bld: 0,
            class: String::new(),
            weapon: None,
            named: Vec::new(),
            gear: Default::default(),
            values: Vec::new(),
            building: Default::default(),
        };
        let mut rules = ResearchRules {
            schools: vec![
                SchoolRule { id: "AA".into() },
                SchoolRule { id: "BB".into() },
            ],
            fields: vec![field(0), field(1)],
            applications: vec![
                app("AlphaXyD", &[0]),
                app("Hid", &[0]),
                app("GammaA", &[1, 0]),
                app("BetaZzC", &[0]),
                app("OpenA", &[0]),
                app("OtherB", &[1]),
            ],
            ..ResearchRules::default()
        };
        rules.applications[1].hidden = true;
        rules.applications[1].id = "SecretA".into();
        let mut tech = Research::new(&rules);
        let at = |state| App {
            in_tree: true,
            first_level: 3,
            project: Some(Project {
                state,
                ..Project::default()
            }),
        };
        tech.apps = vec![at(state::VISIBLE); 6];
        tech.apps[4] = at(state::AVAILABLE);
        // GammaA (its second field is the school's), then BetaZzC;
        // AlphaXyD is a third.
        assert_eq!(possibilities(&rules, &tech, 0), [2, 3]);
        assert_eq!(possibilities(&rules, &tech, 1), [2, 5]);
        // One nobody has a project for yet is not listed.
        tech.apps[2].project = None;
        assert_eq!(possibilities(&rules, &tech, 0), [3, 0]);
        // The maps' keys hold eight letters; a ninth does not count.
        assert_eq!(map_key("CloneCplx"), map_key("CloneCpl"));
    }

    /// The turn-200 KLACKON save lists what the original's screen lists.
    #[test]
    fn upcoming_possibilities_match_the_original_on_the_turn_200_save() {
        let Some(install) = moo3_data::Install::from_env().and_then(Result::ok) else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let path = install.root().join("SaveGameFiles/KLACKON  Turn 0200.gam");
        let Ok(data) = std::fs::read(path) else {
            eprintln!("skipped: no turn-200 KLACKON save in the install");
            return;
        };
        let g = install.rules().unwrap().game_rules().unwrap();
        let designs = install.ship_designs().unwrap();
        let config = moo3_sim::GalaxyConfig {
            races: Some(moo3_sim::RaceRules::new(&g, 2)),
            fleet: Some(std::sync::Arc::new(moo3_sim::FleetRules::new(&g, &designs))),
            ..Default::default()
        };
        let state = GameState::from_original(&data, "turn 200", &config).unwrap();
        let e = state.empires.iter().find(|e| e.name == "KLACKON").unwrap();
        let rules = &state.races.as_ref().unwrap().research;
        let lists: Vec<Vec<&str>> = school_order(&state)
            .into_iter()
            .map(|k| {
                let shown = upcoming(&state, e, k).into_iter();
                shown.map(|i| rules.applications[i].id.trim()).collect()
            })
            .collect();
        let want: [&[&str]; 6] = [
            &["StockExc", "HonyWare"],
            &["Plas15M2", "ECCM_3"],
            &["FtrWpn03", "FrcFld04"],
            &["RecycleM", "CloneCplx"],
            &["ImMass10", "APWrHd03"],
            &["NonLinTh"],
        ];
        assert_eq!(lists, want);
    }

    #[test]
    fn the_research_tab_names_its_picks() {
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let e = state.empire(me).unwrap();
        let mut names = Names::default();
        // The overview names whatever item was picked.
        let first = 0;
        let id = state.races.as_ref().unwrap().research.applications[first]
            .id
            .clone();
        names.tech_texts.insert(id, "words".into());
        let mut c = screen_content(TECH_SCREEN, &state, Some(me), &names, &[]);
        let picks = ResearchPicks {
            school: 0,
            upcoming: None,
            item: Some(first),
            info_bar: Bar::default(),
            overview_bar: Bar::default(),
        };
        research_details(
            &mut c,
            &state,
            Some(me),
            &names,
            picks,
            &SavedEvents::default(),
        );
        let items = research_item_apps(e);
        if items.contains(&first) {
            assert_eq!(c.view.texts["OvervLst"], "words");
        }
        // With nothing picked, or a pick no longer researched, the
        // overview shows the list's first item.
        if let Some(&top) = items.first() {
            let mut c = screen_content(TECH_SCREEN, &state, Some(me), &names, &[]);
            let none = ResearchPicks {
                item: None,
                ..picks
            };
            research_details(
                &mut c,
                &state,
                Some(me),
                &names,
                none,
                &SavedEvents::default(),
            );
            let rules = &state.races.as_ref().unwrap().research;
            let want = Names::get(&names.techs, &rules.applications[top].id);
            assert_eq!(c.view.texts["ItemNmeR"], want);
        }
        // The schools are listed in the original's map order, Economics
        // first (the saves keep EB, MC, EN, BS, PS, SS); school 0 is EB.
        let order = school_order(&state);
        let rules = &state.races.as_ref().unwrap().research;
        let ids: Vec<&str> = order.iter().map(|&k| rules.schools[k].id.trim()).collect();
        assert_eq!(ids, ["EB", "MC", "EN", "BS", "PS", "SS"]);
        assert!(c.tables[0].rows[0][0].starts_with("> "));
        // The information pane keeps the layout's heading.
        assert!(!c.view.texts.contains_key("UpInfLst/Header@0,0"));
        // The school lines: name, per cent, level and lock for each.
        let lines = school_lines(&state, e, &names, &school_shares(&state, e, &[]), &[]);
        assert_eq!(lines.len(), e.tech.schools.len());
        let energy = rules.fields.iter().position(|f| f.id == "Energ").unwrap();
        let level = format!("L{}", e.tech.fields[energy].level);
        assert_eq!(lines[2].texts["SchlNmeR@261,0"], level);
        for (v, &k) in lines.iter().zip(&order) {
            let s = &e.tech.schools[k];
            assert_eq!(v.texts["FndPercR"], format!("{}%", s.slider));
            assert!(v.texts["SchlNmeR@261,0"][1..].parse::<u8>().is_ok());
            assert_eq!(v.checks["FndLockR"], s.locked);
            // The green runs to the share, and the marker is centred on
            // where it ends.
            let share = f32::from(s.slider.min(100)) / 100.0;
            assert_eq!(v.bars[""], (share, [0, 255, 0]));
            assert_eq!(v.shift["Thumb"], [(share * 74.0).round() - 7.0, 0.0]);
        }
        assert_eq!(
            school_orders(&state, e, &school_shares(&state, e, &[])).len(),
            lines.len()
        );
        // Every school's upcoming list is short, and empty boxes go.
        for school in 0..6 {
            let up = upcoming(&state, e, school);
            assert!(up.len() <= UPCOMING_SHOWN);
        }
        let shown = upcoming(&state, e, 1).len();
        let hidden = UPCOMING
            .iter()
            .filter(|r| c.view.hide.iter().any(|h| h == *r))
            .count();
        assert_eq!(shown + hidden, UPCOMING.len());
    }

    #[test]
    fn members_vote_for_president() {
        use moo3_sim::senate::seat;
        use moo3_sim::{Controller, EmpireSetup, GalaxyConfig};
        let setups: Vec<_> = (0..3)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: 0,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut state = GameState::with_empires(4, &GalaxyConfig::default(), &setups);
        let (me, them) = (state.empires[1].id, state.empires[2].id);
        state.senate.seats[1] = seat::MEMBER;
        state.senate.seats[2] = seat::MEMBER;
        // No election, no ballot.
        let strings = moo3_data::Strings::default();
        assert!(election_content(&state, Some(me), &[], &strings).is_none());
        assert!(!election_waits(&state, Some(me)));
        // The ORION SENATE tab is greyed for an empire with no seat
        // (`0x43bb50`), and opens for an observer or a member.
        let greyed = |state: &GameState| {
            let mut view = View::default();
            foreign_office(state, me, &Names::default(), &mut view);
            view.buttons.get(SENATE_BUTTON) == Some(&3)
        };
        assert!(!greyed(&state));
        state.senate.seats[1] = seat::OBSERVER;
        assert!(senate_tab_open(&state, me) && !greyed(&state));
        state.senate.seats[1] = seat::OUT;
        assert!(!senate_tab_open(&state, me) && greyed(&state));
        state.senate.seats[1] = seat::MEMBER;
        state.senate.election = true;
        state.senate.leaders = [Some(them), Some(me)];
        // It opens by itself for a member who has not voted, and starts at
        // ABSTAIN, which sends nothing.
        assert!(election_waits(&state, Some(me)));
        assert!(!election_waits(&state, None));
        state.senate.seats[1] = seat::OBSERVER;
        assert!(!election_waits(&state, Some(me)));
        state.senate.seats[1] = seat::MEMBER;
        let c = election_content(&state, Some(me), &[], &strings).unwrap();
        assert_eq!(c.view.radio[ELECTION_VOTE], 2);
        assert!(!c.view.buttons.contains_key(ELECTION_VOTE));
        // ABSTAIN is pressed, so its word moves 2 right and down.
        assert_eq!(c.view.nudge["RBtnR003"], [2.0, 2.0]);
        assert!(c.view.texts["OrElectR//@39.5,150"]
            .ends_with(&format!("/p{} empire", state.empires[2].name)));
        let flag = format!("pflag{:02}_g", state.empires[2].flag);
        assert_eq!(c.view.pictures["EUINRect@4,154"], flag);
        assert!(c.view.tints.contains_key("EUINRect@4,154"));
        assert!(ballot_order(&state, Some(me), &[], 2).is_none());
        let ballot = ballot_order(&state, Some(me), &[], 1).unwrap();
        assert_eq!(ballot, Command::SenateBallot { candidate: me });
        // Given, the vote stays: every button is greyed and dead.
        let queued = [ballot];
        let c = election_content(&state, Some(me), &queued, &strings).unwrap();
        assert_eq!(c.view.radio[ELECTION_VOTE], 1);
        assert_eq!(c.view.buttons[ELECTION_VOTE], 3);
        assert!(!c.view.nudge.contains_key("RBtnR003"));
        assert!(ballot_order(&state, Some(me), &queued, 0).is_none());
        state.senate.ballots[1] = Some(them);
        assert!(!election_waits(&state, Some(me)));
        let c = election_content(&state, Some(me), &[], &strings).unwrap();
        assert_eq!(c.view.radio[ELECTION_VOTE], 0);
    }

    #[test]
    fn research_items_and_the_matrix_show_the_projects() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = Some(EmpireId(1));
        // Most empires start with no item open, so open one.
        let e = state.empires.iter_mut().find(|e| e.id == EmpireId(1));
        let mut apps = e.unwrap().tech.apps.iter_mut();
        let item = apps.find_map(|a| a.project.as_mut().filter(|p| p.state == 1));
        item.unwrap().state = moo3_sim::projects::state::AVAILABLE;
        let e = state.empire(EmpireId(1)).unwrap();
        let names = Names::default();
        // The first item is lit until another is picked.
        let items = research_items(&state, e, &names, None);
        assert_eq!(items.len(), research_item_apps(e).len());
        assert!(items[0].pictures.contains_key(RESEARCH_ITEM));
        assert!(items[0].texts[RESEARCH_ITEM].parse::<i64>().unwrap() > 0);
        // The matrix buttons find their schools, and the matrix lists a
        // school's visible technologies by level, three to a row, with a
        // row for every level up to the highest.
        let mut names = Names::default();
        let rules = &state.races.as_ref().unwrap().research;
        for s in &rules.schools {
            names
                .schools
                .insert(s.id.clone(), format!("{} school", s.id));
        }
        let school = matrix_school(&names, &state, &rules.schools[2].id).unwrap();
        assert_eq!(school, 2);
        for (b, id) in MATRIX_SCHOOLS.iter().enumerate() {
            let s = matrix_button_school(&state, b).unwrap();
            assert_eq!(&rules.schools[s].id, id);
        }
        let rows = matrix_rows(&state, e, &names, school);
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|r| r.apps.len() <= 3));
        for (k, w) in rows.windows(2).enumerate() {
            assert!(
                w[1].level == w[0].level || w[1].level == w[0].level + 1,
                "row {k}"
            );
        }
        assert_eq!(rows[0].level, 0);
        assert!(matrix_first_row(&state, e, &rows) < rows.len());
        // Within a level what is known comes before what is not (QA 341).
        let mut mixed = e.clone();
        let level = rows.iter().find(|r| r.apps.len() > 1).unwrap();
        let (first, second) = (level.apps[0], level.apps[1]);
        for (app, to) in [
            (first, moo3_sim::projects::state::VISIBLE),
            (second, moo3_sim::projects::state::COMPLETE),
        ] {
            mixed.tech.apps[app].project.as_mut().unwrap().state = to;
        }
        let rows = matrix_rows(&state, &mixed, &names, school);
        let apps: Vec<_> = rows
            .iter()
            .filter(|r| r.level == level.level)
            .flat_map(|r| r.apps.clone())
            .collect();
        let place = |app| apps.iter().position(|a| *a == app).unwrap();
        assert!(place(second) < place(first));
        let c = matrix_content(&state, me, &names, school, None, Bar::default());
        assert!(c.view.texts["Header#2"].contains("Current Level"));
        assert!(c.tables.is_empty());
    }

    /// SELECTED ITEM INFORMATION on turn 200 as the original writes it: the
    /// tabs' names of the schools, and the share of the level cut.
    #[test]
    fn the_matrix_tells_of_a_school_as_the_original_on_turn_200() {
        let Some((state, me, names)) = turn_200() else {
            return;
        };
        let rules = &state.races.as_ref().unwrap().research;
        let heading = |id: &str| {
            let school = rules.schools.iter().position(|s| s.id == id).unwrap();
            let c = matrix_content(&state, Some(me), &names, school, None, Bar::default());
            c.view.texts["Header#2"].clone()
        };
        let named = |id| heading(id).split(", Current").next().unwrap().to_owned();
        assert_eq!(
            ["MC", "EB", "BS", "SS"].map(named),
            [
                "Mathematics",
                "Economics",
                "Biology Sciences",
                "Social Sciences"
            ]
        );
        assert!(
            heading("PS").ends_with("Next Level: 59% done."),
            "{}",
            heading("PS")
        );
        assert!(
            heading("SS").ends_with("Next Level: 26% done."),
            "{}",
            heading("SS")
        );
    }

    /// A matrix box is grey with black words until the technology is known
    /// (`0x459f40`), and whitened too while it cannot be studied yet.
    #[test]
    fn the_matrix_greys_what_is_not_known_on_turn_200() {
        use moo3_sim::projects::state::{AVAILABLE, COMPLETE, VISIBLE};
        let Some((state, me, names)) = turn_200() else {
            return;
        };
        let e = state.empire(me).unwrap();
        let mut seen = std::collections::BTreeSet::new();
        for school in 0..6 {
            for row in matrix_rows(&state, e, &names, school) {
                for (k, app) in row.apps.iter().enumerate() {
                    let st = e.tech.apps[*app].project.unwrap().state;
                    let v = &row.view;
                    let plain = v.unlit.contains(&format!("TechApp{k}/InProgrs"));
                    let black = v.colours.get(&matrix_name_rect(k)) == Some(&[0; 3]);
                    let ghost = !v.hide.contains(&format!("GhostedR#{}", k + 1));
                    assert_eq!(plain, st == COMPLETE);
                    assert_eq!(black, st != COMPLETE);
                    assert_eq!(ghost, st == VISIBLE);
                    assert!(v.unlit.contains(&format!("TechApp{k}/highlite")));
                    seen.insert(st);
                }
            }
        }
        assert!([VISIBLE, AVAILABLE, COMPLETE]
            .iter()
            .all(|s| seen.contains(s)));
    }

    /// A followed technology's row goes to the top of the matrix even when
    /// it was in sight (`0x45a4c0`), but the box stays full.
    #[test]
    fn a_picked_technologys_row_goes_to_the_top() {
        let rows: Vec<MatrixRow> = (0..8)
            .map(|k| MatrixRow {
                level: k,
                apps: vec![usize::from(k) + 20],
                view: View::default(),
            })
            .collect();
        assert_eq!(matrix_row_of(&rows, 20), Some(0));
        assert_eq!(matrix_row_of(&rows, 22), Some(2));
        assert_eq!(matrix_row_of(&rows, 27), Some(7));
        let fit = matrix_fit(rows.len());
        let last = crate::scroll_bar::Bar::at(7.0 * MATRIX_ROW_STEP, fit);
        assert!((last.above(fit) - (fit.tall - fit.room)).abs() < 0.01);
        assert_eq!(matrix_row_of(&rows, 5), None);
    }

    #[test]
    fn a_projects_last_turn_is_told_newest_first() {
        use moo3_sim::reports::{kind, Report, Value};
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let e = state.empires.iter_mut().find(|e| e.id == me).unwrap();
        let app = e.tech.apps.iter().position(|a| a.project.is_some());
        let app = app.unwrap();
        e.tech.apps[app].project.as_mut().unwrap().late = true;
        state.reports.clear();
        let (names, none) = (Names::default(), SavedEvents::default());
        // An overrun that is not reported still shows here.
        assert_eq!(project_events(&state, me, app, &none), [4]);
        let id = state.races.as_ref().unwrap().research.applications[app]
            .id
            .clone();
        for (who, what) in [(2, kind::TECH_COMPLETE), (1, kind::TECH_PROTOTYPE)] {
            let mut r = Report::new(EmpireId(who), what);
            r.value1 = Some(Value::Tech(id.clone()));
            state.reports.push(r);
        }
        assert_eq!(project_events(&state, me, app, &none), [1, 4]);
        assert!(!project_status(&state, me, &names, app, &none).is_empty());
        state.reports.clear();
        let e = state.empires.iter_mut().find(|e| e.id == me).unwrap();
        e.tech.apps[app].project.as_mut().unwrap().late = false;
        assert_eq!(project_status(&state, me, &names, app, &none), "");
        // Nobody is met at the start: VIEW BY lists the player alone, or
        // with the New Orions.
        let listed = matrix_empires(&state, me);
        assert_eq!(listed[0], me);
        assert_eq!(listed.iter().filter(|e| **e == me).count(), 1);
    }

    /// An original save's notes on its projects: last turn's, newest first,
    /// until a turn is played here (`0x458b40`).
    #[test]
    fn an_original_saves_last_project_events_show_until_a_turn_is_played() {
        let note = |turn, event| moo3_data::gam::small::Note {
            key: "TechOverrun".into(),
            texts: Default::default(),
            field_4c: turn,
            field_50: event,
            field_58: 0,
            field_60: 255,
        };
        let tag = |t: &[u8; 8]| u64::from_le_bytes(*t);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let rules = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
        let races = moo3_sim::RaceRules::new(&rules.game_rules().unwrap(), 1);
        let mut state = GameState::new(1, &Default::default());
        let id = races.research.applications[0].id.clone();
        state.races = Some(races);
        state.turn = 14;
        let mut padded = [b' '; 8];
        padded[8 - id.len()..].copy_from_slice(id.as_bytes());
        let notes = [
            (tag(&padded), vec![note(0, 0), note(14, 4), note(14, 6)]),
            (tag(b"DeepExMn"), vec![note(13, 0)]),
        ];
        let saved = SavedEvents::new(&notes, 14);
        assert_eq!(saved.of.len(), 1, "only last turn's");
        let (me, names) = (EmpireId(1), Names::default());
        assert_eq!(project_events(&state, me, 0, &saved), [6, 4]);
        assert_eq!(
            project_status(&state, me, &names, 0, &saved),
            "/p/pProject status:/pSabotaged/pOverrun/p"
        );
        state.turn = 15;
        assert!(project_events(&state, me, 0, &saved).is_empty());
    }

    /// The star panel's words stand where its layout puts them.
    #[test]
    fn the_star_panels_words_stand_where_the_layout_puts_them() {
        let content = system_content(&GameState::new(1, &Default::default()), 0, None);
        assert!(content.view.nudge.is_empty());
    }

    #[test]
    fn names_fall_back_to_ids() {
        let mut n = Names::default();
        n.schools.insert("EN".into(), "Energy".into());
        assert_eq!(Names::get(&n.schools, "EN"), "Energy");
        assert_eq!(Names::get(&n.schools, "BS"), "BS");
    }

    #[test]
    fn roman_numerals() {
        let r: Vec<_> = [1, 2, 3, 4, 5, 9, 10, 14, 40, 99].map(roman).to_vec();
        assert_eq!(
            r,
            ["I", "II", "III", "IV", "V", "IX", "X", "XIV", "XL", "XCIX"]
        );
    }

    #[test]
    fn unrest_names() {
        assert_eq!(unrest_word(0), "Content");
        assert_eq!(unrest_word(1), "Unrest Level 1");
        assert_eq!(unrest_word(3), "Unrest Level 3");
        assert_eq!(unrest_word(4), "Revolt");
        assert_eq!(unrest_word(5), "Subjugated");
    }

    #[test]
    fn view_names_the_turn_and_hides_menus() {
        // The original opens on TURN 1, before any turn is played.
        let mut state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
        let v = view(&state, None, &[]);
        assert_eq!(v.texts.get("TimeDspR").map(String::as_str), Some("TURN 1"));
        // The time display's four ways, a click stepping through them.
        let t = |way, left| TimeShown {
            way,
            clock: (14, 5),
            left,
        };
        assert_eq!(time_text(&state, t(0, None), None), "TURN: 1");
        assert_eq!(time_text(&state, t(1, None), None), "GC: 1.5");
        assert_eq!(time_text(&state, t(2, None), None), "TIME:  2:05 PM");
        assert_eq!(time_text(&state, t(3, Some(125)), None), "TIMER:  2:05");
        assert_eq!(time_text(&state, t(3, None), None), "TURN: 1", "untimed");
        assert_eq!(next_time_way(2, false), 0);
        assert_eq!(next_time_way(2, true), 3);
        assert_eq!(next_time_way(3, true), 0);
        assert!(v.hide.iter().any(|h| h == "ChatDspR"));
        state.turn = 9;
        assert_eq!(shown_turn(&state), 10);
        assert_eq!(save_name("Human", 1), "HUMAN  Turn 0001");
    }
}

/// The empire screen's policy categories (`0x42ad60` to `0x42b950`): the
/// rect clicked, the panel it opens under the categories, and the
/// description (`wStrings`) shown in `PolDescR`.
pub const POLICIES: [(&str, &str, &str); 5] = [
    ("ColonizR", "Emp_Policies_Colonization_Panel", "EMPL1DSC"),
    ("OppressR", "Emp_Policies_Oppressometer_Panel", "EMPL2DSC"),
    ("RZoningR", "Emp_Policies_RegionalZoning_Panel", "EMPL3DSC"),
    ("GovTypeR", "Emp_Policies_GovernmentType_Panel", "EMPL4DSC"),
    ("LaborRct", "Emp_Policies_Labor_Panel", "EMPL5DSC"),
];

/// The empire screen, and the rect its policy panels go in.
pub const EMPIRE_SCREEN: &str = "Empire_screen";
pub const POLICY_RECT: &str = "PolicRct";

/// Width of the oppressometer bars; a setting of 0 to 10 sits in the
/// middle of the eleventh of the bar it falls in (`0x42acb0`).
const BAR: f32 = 243.0;

fn on_bar(level: i64) -> f32 {
    (level.clamp(0, 10) as f32 + 0.5) * BAR / 11.0
}

/// The setting the player last queued, or the empire's.
fn queued_level(queued: &[Command], slave: bool, now: i64) -> i64 {
    queued
        .iter()
        .rev()
        .find_map(|c| match (c, slave) {
            (Command::SetOppression { level }, false)
            | (Command::SetSlaveOppression { level }, true) => Some(i64::from(*level)),
            _ => None,
        })
        .unwrap_or(now)
}

/// The Colonization policy the player last queued, or the empire's.
fn queued_colonization(queued: &[Command], now: bool) -> bool {
    queued
        .iter()
        .rev()
        .find_map(|c| match c {
            Command::SetAutoColonize { on } => Some(*on),
            _ => None,
        })
        .unwrap_or(now)
}

/// The colonization panel's radio group (the rect its `ColonRdo` hook is
/// on) and its buttons, On then Off.
pub const COLONIZATION_GROUP: &str = "Choices";
pub const COLONIZATION_BUTTONS: [&str; 2] = ["RBtnR001", "RBtnR002"];

/// The labour panel's radio group; its buttons, Allowed and Disallowed, are
/// called as the colonization panel's.
pub const LABOUR_GROUP: &str = "FLUChces";

/// Whether forced labour is forbidden, by the player's last order or now.
fn queued_labour(queued: &[Command], now: bool) -> bool {
    let order = queued.iter().rev().find_map(|c| match c {
        Command::SetForcedLabour { allowed } => Some(!allowed),
        _ => None,
    });
    order.unwrap_or(now)
}

/// The regional zoning policy the player last queued, or the empire's.
fn queued_zoning(queued: &[Command], now: u8) -> usize {
    let policy = queued.iter().rev().find_map(|c| match c {
        Command::SetZoning { policy } => Some(*policy),
        _ => None,
    });
    usize::from(policy.unwrap_or(now))
}

/// The regional zoning panel's buttons (Specialized, Natural, Balanced:
/// the policy's 0 to 2) and each one's description (`wsEmpireScreen`),
/// which the details box shows for the chosen one.
pub const ZONING_BUTTONS: [&str; 3] = ["RBtnR001", "RBtnR002", "RBtnR003"];
pub const ZONING_TEXTS: [&str; 3] = ["EMPL3DE1", "EMPL3DE2", "EMPL3DE3"];

/// The government the player last queued, or the empire's.
fn queued_government(queued: &[Command], now: u8) -> u8 {
    queued
        .iter()
        .rev()
        .find_map(|c| match c {
            Command::SetGovernment { government } => Some(*government),
            _ => None,
        })
        .unwrap_or(now)
}

/// The governments the empire can pick (its series, `0x42b370`).
pub fn government_choices(government: u8) -> std::ops::RangeInclusive<u8> {
    match moo3_sim::government::series(government) {
        1 => 1..=4,
        2 => 5..=8,
        3 => 9..=10,
        _ => 0..=0,
    }
}

fn species(state: &GameState, e: &moo3_sim::Empire) -> i64 {
    state
        .races
        .as_ref()
        .and_then(|r| r.race_for(e.id, e.race))
        .map_or(0, |i| i.race.species)
}

/// A slider's thumb at `level` and its low and high marks at two either
/// side of what the species expects (`0x42af60`, `0x42b950`).
fn slider(view: &mut View, level: i64, expected: i64) -> [i64; 2] {
    let low = if expected > 1 { expected - 2 } else { 0 };
    let high = if expected < 9 { expected + 2 } else { 10 };
    view.shift.insert("Thumb".into(), [on_bar(level), 0.0]);
    // The marks are 15 wide, centred on their setting, plus one.
    view.shift
        .insert("LowIconR".into(), [on_bar(low) - 7.5 + 1.0 - 4.0, 0.0]);
    view.shift
        .insert("HghIconR".into(), [on_bar(high) - 7.5 + 1.0 - 225.0, 0.0]);
    [low, high]
}

/// The low and high lines beside a slider, in the rect `at`: the game puts
/// the strings `<table>LOW` and `<table>HGH` over the layout's own texts
/// (`0x42af60`, `0x42b950`), which are the wrong way round on the
/// Oppressometer and say "for you empire".
fn level_words(
    view: &mut View,
    strings: Option<&moo3_data::Strings>,
    at: &str,
    table: &str,
    levels: [i64; 2],
) {
    for ((end, place), level) in [("LOW", ""), ("HGH", "#2")].into_iter().zip(levels) {
        let Some(words) = strings.and_then(|s| s.get(&format!("{table}{end}"))) else {
            continue;
        };
        let mut v = View::default();
        v.values.insert(words.to_owned(), level.to_string());
        view.texts
            .insert(format!("{at}{place}"), crate::screen::fill(words, &v));
    }
}

/// The string SELECTED ITEM DETAILS shows for a policy category. Regional
/// zoning describes its chosen setting and Government Type the government
/// in its box (`0x42b490`: `EMPL4DE1` to `EMPL4DE9`, Unification's is
/// `EMPL4DE0`); the others have one description each.
pub fn policy_details(
    panel: usize,
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
    pick: Option<u8>,
) -> Option<String> {
    let &(rect, _, key) = POLICIES.get(panel)?;
    match rect {
        "RZoningR" => {
            let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
            let zoning = queued_zoning(queued, e.zoning);
            ZONING_TEXTS.get(zoning).map(|k| (*k).to_owned())
        }
        "GovTypeR" => {
            let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
            let g = pick.unwrap_or_else(|| queued_government(queued, e.government));
            (1..=10).contains(&g).then(|| format!("EMPL4DE{}", g % 10))
        }
        _ => Some(key.to_owned()),
    }
}

/// The open policy panel's view: the oppressometer and forced labour
/// sliders at the empire's (or the queued) setting with their low and high
/// marks, the government picked, and the colonization policy's On or Off
/// (`0x42ad60` lights the first button when the game's `+0x48` is set).
pub fn policy_panel(
    panel: usize,
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
    pick: Option<u8>,
    strings: Option<&moo3_data::Strings>,
) -> View {
    let mut view = View::default();
    let Some(e) = shown_empire(state, player).and_then(|id| state.empire(id)) else {
        return view;
    };
    let tables = state.races.as_ref().map(|r| &r.government);
    let species = species(state, e);
    match POLICIES.get(panel).map(|p| p.1) {
        Some("Emp_Policies_Colonization_Panel") => {
            let on = queued_colonization(queued, e.auto_colonize);
            view.radio
                .insert(COLONIZATION_GROUP.into(), usize::from(!on));
        }
        Some("Emp_Policies_Oppressometer_Panel") => {
            let level = queued_level(queued, false, e.oppression);
            let expected = tables.map_or(5, |t| {
                moo3_sim::government::expected_oppression(t, species, e.government)
            });
            let [low, high] = slider(&mut view, level, expected);
            level_words(&mut view, strings, "EUINRect@283,91", "EMPL2", [low, high]);
        }
        Some("Emp_Policies_Labor_Panel") => {
            let level = queued_level(queued, true, e.slave_oppression);
            let expected = tables.map_or(5, |t| {
                moo3_sim::government::slave_oppression(t, species, e.government)
            });
            let [low, high] = slider(&mut view, level, expected);
            let forbidden = queued_labour(queued, e.no_labourers);
            view.radio
                .insert(LABOUR_GROUP.into(), usize::from(forbidden));
            level_words(&mut view, strings, "EUINRect@447,91", "EMPL5", [low, high]);
        }
        Some("Emp_Policies_RegionalZoning_Panel") => {
            let zoning = queued_zoning(queued, e.zoning);
            view.radio.insert(COLONIZATION_GROUP.into(), zoning);
        }
        Some("Emp_Policies_GovernmentType_Panel") => {
            let g = pick.unwrap_or_else(|| queued_government(queued, e.government));
            let name = moo3_sim::government::NAMES
                .get(usize::from(g))
                .copied()
                .unwrap_or_default();
            view.texts.insert("GTypeDDM".into(), name.to_owned());
        }
        _ => {}
    }
    view
}

/// The government box's governments, and the place of the one it shows.
pub fn government_list(
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
    pick: Option<u8>,
) -> Option<(Vec<u8>, usize)> {
    let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
    let now = pick.unwrap_or_else(|| queued_government(queued, e.government));
    let all: Vec<u8> = government_choices(e.government).collect();
    let picked = all.iter().position(|&g| g == now).unwrap_or(0);
    Some((all, picked))
}

/// What a click on a policy panel's rect `rect` does: the arrows step the
/// slider by one (order 48 or 49), Change orders the government shown
/// (order 47; its box opens [`government_choices`]' list), and
/// the colonization panel's On and Off order the policy (order 80), as do
/// the zoning panel's three buttons and the labour panel's Allowed and
/// Disallowed (order 22 with setting 3; the original sends all three when
/// the screen closes, `0x42d9d0`).
/// Returns the order and the government now shown.
pub fn policy_click(
    panel: usize,
    rect: &str,
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
    pick: Option<u8>,
) -> (Option<Command>, Option<u8>) {
    let Some(e) = shown_empire(state, player).and_then(|id| state.empire(id)) else {
        return (None, pick);
    };
    let step = match rect {
        "HighrRct" => 1,
        "LowerRct" => -1,
        _ => 0,
    };
    match POLICIES.get(panel).map(|p| p.1) {
        Some("Emp_Policies_Colonization_Panel") => {
            let on = COLONIZATION_BUTTONS.iter().position(|b| *b == rect);
            (on.map(|i| Command::SetAutoColonize { on: i == 0 }), pick)
        }
        Some("Emp_Policies_RegionalZoning_Panel") => {
            let policy = ZONING_BUTTONS.iter().position(|b| *b == rect);
            let order = policy.map(|p| Command::SetZoning { policy: p as u8 });
            (order, pick)
        }
        Some("Emp_Policies_Oppressometer_Panel") if step != 0 => {
            let level = (queued_level(queued, false, e.oppression) + step).clamp(0, 10) as u8;
            (Some(Command::SetOppression { level }), pick)
        }
        Some("Emp_Policies_Labor_Panel") if step != 0 => {
            let level = (queued_level(queued, true, e.slave_oppression) + step).clamp(0, 10) as u8;
            (Some(Command::SetSlaveOppression { level }), pick)
        }
        Some("Emp_Policies_Labor_Panel") => {
            let button = COLONIZATION_BUTTONS.iter().position(|b| *b == rect);
            let order = button.map(|i| Command::SetForcedLabour { allowed: i == 0 });
            (order, pick)
        }
        Some("Emp_Policies_GovernmentType_Panel") => {
            let now = pick.unwrap_or_else(|| queued_government(queued, e.government));
            match rect {
                "ChgGovtR" => (Some(Command::SetGovernment { government: now }), Some(now)),
                _ => (None, pick),
            }
        }
        _ => (None, pick),
    }
}

/// The finance screen's two tabs: the layout each tab button names
/// (`SMRTAPTR`) and the whole screen layout that shows it.
pub const FINANCE_TABS: [(&str, &str); 2] = [
    ("BudgetBigItems", "BudgetScreen_BigItems"),
    ("BudgetLedger", "BudgetScreen"),
];

/// The budget tab's three financial policies (`0x4215c0`): the panel
/// layout, its radio group (none for tax levels), the picture beside the
/// list and the string list (or key) that describes the choice.
pub const BUDGET_POLICIES: [(&str, &str, &str, &str); 3] = [
    ("Budg_MilPolEco", "budPOMPE", "pic_militarypolicy", "BFMPE"),
    ("Budg_GenBudPol", "budPOGBP", "pic_budgetpolicy", "BFGBP"),
    ("Budg_TaxLevels", "", "pic_taxevels", "BUDGTAXD"),
];

/// Where the budget tab puts its pieces: the policy list, the open
/// policy's panel, and the four spending sliders' template.
pub const POLICY_LIST: &str = "budBISDR";
pub const POLICY_HOLDER: &str = "budPOHld";
pub const SPENDING_SLIDER: &str = "budSlidR";
/// The help of each slider's bar, top row first. The layout's hook is empty
/// and the game sets these (`0x421810`).
pub const SLIDER_HELPS: [&str; 4] = ["HTSLIRES", "HTSLIMIL", "HTSLIUNR", "HTSLIGRA"];

/// A policy list row (`Budget_Policy_Item`) and a slider row are this
/// high; the copies stack under the first.
pub const POLICY_ROW: f32 = 28.0;
pub const SLIDER_ROW: f32 = 36.0;

/// The tax spinners (`0x4222b0`): the row's place in `budPOTax`, the
/// highest rate in thousandths, and the order. The planet spinner the
/// original keeps elsewhere starts at 0 and orders nothing, and this
/// panel has no row for it.
pub const TAX_ROWS: [(f32, i64, bool); 2] = [(25.0, 200, false), (60.0, 300, true)];

/// The budget item each slider row sets, top to bottom (`0x421230`):
/// additional research, military grants, unrest, grants to planets.
pub const SLIDER_ITEMS: [usize; 4] = [2, 1, 3, 0];
/// A slider bar's place in its row (`budSlidR`).
pub const SLIDER_BAR: [f32; 2] = [17.0, 16.0];

/// The budget items' shares and costs as the player last queued them:
/// a queued share's cost is worked out from what the empire can spend
/// now, as the order will be.
pub fn budget_items(
    state: &GameState,
    e: &moo3_sim::Empire,
    queued: &[Command],
) -> ([u16; 4], [i64; 4]) {
    let mut shares = e.budget_shares;
    let mut items = e.budget_items;
    let available = state.budget_available(e.id).unwrap_or(0);
    for c in queued {
        if let Command::SetBudgetShare { item, share } = c {
            if let Some(i) = Some(usize::from(*item)).filter(|i| *i < 4) {
                shares[i] = *share;
                items[i] = moo3_sim::empire::budget_amount(*share, available);
            }
        }
    }
    (shares, items)
}

/// The spending sliders' shares, top to bottom, with this turn's orders.
pub fn slider_shares(
    state: &GameState,
    e: &moo3_sim::Empire,
    queued: &[Command],
) -> crate::budget_slider::Shares {
    let (shares, _) = budget_items(state, e, queued);
    SLIDER_ITEMS.map(|item| shares[item])
}

/// The unrest slider's marks (`HghUnrsR`, `MedUnrsR`, `LowUnrsR`), where
/// the layout has their left edges, and half how wide they are.
const UNREST_MARKS: [(&str, f32); 3] = [("HghUnrsR", 1.0), ("MedUnrsR", 15.0), ("LowUnrsR", 29.0)];
const UNREST_MARK_MIDDLE: f32 = 10.0;
/// The slider they are on, of the four.
const UNREST_SLIDER: usize = 2;

/// The smallest share, in thousandths, that pays `cost` out of
/// `available` (`0x677c30`). It is past 1000 when nothing would.
fn share_for(cost: i64, available: i64) -> i64 {
    if cost <= 0 {
        return 0;
    }
    let available = available.max(1);
    let mut share = cost.saturating_mul(1000) / available;
    for _ in 0..6 {
        if share.saturating_mul(available) / 1000 >= cost {
            break;
        }
        share += 1;
    }
    share
}

/// Where the unrest slider's marks start along its track (`0x421aa0`): the
/// shares that buy out the unrest of the worst planets, of those and the
/// middling, and of all (`0x679950`). With no unrest they are at its left
/// end, not hidden.
fn unrest_marks(costs: [i64; 3], available: i64) -> [f32; 3] {
    let mut cost = 0;
    costs.map(|c| {
        cost += c;
        let part = (share_for(cost, available) as f32 * 0.001).min(1.0);
        part * crate::budget_slider::WIDE - UNREST_MARK_MIDDLE
    })
}

/// The orders that leave the sliders at `shares`: one for each whose share
/// or whose cost now differs. The original gives all four as the tab opens
/// and closes and one at each move (`0x4220a0`, `0x4228b0`), so an item's
/// cost follows what can be spent this turn once the tab was looked at.
pub fn slider_orders(
    state: &GameState,
    e: &moo3_sim::Empire,
    shares: &crate::budget_slider::Shares,
    queued: &[Command],
) -> Vec<Command> {
    let (now, costs) = budget_items(state, e, queued);
    let available = state.budget_available(e.id).unwrap_or(0);
    std::iter::zip(SLIDER_ITEMS, *shares)
        .filter(|&(i, share)| {
            now[i] != share || costs[i] != moo3_sim::empire::budget_amount(share, available)
        })
        .map(|(i, share)| Command::SetBudgetShare {
            item: i as u8,
            share,
        })
        .collect()
}

/// The war footing, spending policy and the system and empire tax rates
/// (thousandths) the player last queued, or the empire's.
pub fn budget_settings(e: &moo3_sim::Empire, queued: &[Command]) -> (u8, u8, [i64; 2]) {
    let thousandths = |f: moo3_core::Fixed| (f * moo3_core::Fixed::from_int(1000)).round();
    let mut footing = e.war_footing;
    let mut policy = e.spending_policy;
    let mut taxes = [thousandths(e.taxes.system), thousandths(e.taxes.empire)];
    for c in queued {
        match c {
            Command::SetWarFooting { level } => footing = *level,
            Command::SetSpendingPolicy { policy: p } => policy = *p,
            Command::SetSystemTax { rate } => taxes[0] = i64::from(*rate),
            Command::SetEmpireTax { rate } => taxes[1] = i64::from(*rate),
            _ => {}
        }
    }
    (footing, policy, taxes)
}

/// The orders TAX LEVELS gives as it opens: its spinners are filled by a
/// press of nought each (`0x421430`), and every press gives both rates in
/// whole thousandths (`0x421de0`, `0x4226e0`). The game's own rates are
/// finer, so the taxes move by a little. Only what changes a rate is given.
pub fn tax_levels_open(
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
) -> Vec<Command> {
    let Some(e) = player.and_then(|id| state.empire(id)) else {
        return Vec::new();
    };
    let (_, _, taxes) = budget_settings(e, queued);
    let whole = |rate: i64| moo3_core::Fixed::from_int(rate).div_int(1000);
    let [system, empire] = taxes.map(|t| u16::try_from(t).unwrap_or(0));
    let mut out = Vec::new();
    if whole(taxes[0]) != e.taxes.system {
        out.push(Command::SetSystemTax { rate: system });
    }
    if whole(taxes[1]) != e.taxes.empire {
        out.push(Command::SetEmpireTax { rate: empire });
    }
    out
}

/// The views of the open policy's panel: one for a panel with a radio
/// group, and one a row for the tax spinners (their value rects have no
/// names, so each row is laid out on its own with the other hidden).
pub fn budget_panel_views(
    item: usize,
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
) -> Vec<View> {
    let Some(e) = shown_empire(state, player).and_then(|id| state.empire(id)) else {
        return Vec::new();
    };
    let (footing, policy, taxes) = budget_settings(e, queued);
    match item {
        0 | 1 => {
            let mut v = View::default();
            let chosen = if item == 0 { footing } else { policy };
            v.radio
                .insert(BUDGET_POLICIES[item].1.into(), usize::from(chosen));
            vec![v]
        }
        _ => TAX_ROWS
            .iter()
            .zip(taxes)
            .enumerate()
            .map(|(i, (_, rate))| {
                let mut v = View::default();
                let other = TAX_ROWS[1 - i].0;
                v.hide.push(format!("EUINRect@8,{other}"));
                v.texts.insert("@3,-1".into(), format!("{}%", rate / 10));
                v
            })
            .collect(),
    }
}

/// What a click on the open policy's panel orders: a radio button
/// (`index` of the group's buttons) or a tax spinner (`row`, up or down).
pub enum BudgetClick {
    Radio(usize),
    Tax { row: usize, up: bool },
}

/// The order for a click on the budget tab's policy panel. The original
/// gives both tax rates at each press of a spinner (`0x4222b0`, `0x4226e0`)
/// and the two policies as the screen closes (`0x4228b0`); the port gives
/// each as it is made, and the last of each kind wins.
pub fn budget_click(
    item: usize,
    click: BudgetClick,
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
) -> Option<Command> {
    let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
    let (_, _, taxes) = budget_settings(e, queued);
    match (item, click) {
        (0, BudgetClick::Radio(i)) => Some(Command::SetWarFooting {
            level: u8::try_from(i).ok()?,
        }),
        (1, BudgetClick::Radio(i)) => Some(Command::SetSpendingPolicy {
            policy: u8::try_from(i).ok()?,
        }),
        (2, BudgetClick::Tax { row, up }) => {
            let (_, max, empire) = *TAX_ROWS.get(row)?;
            let step = if up { 10 } else { -10 };
            let rate = u16::try_from((taxes[row] + step).clamp(0, max)).ok()?;
            Some(if empire {
                Command::SetEmpireTax { rate }
            } else {
                Command::SetSystemTax { rate }
            })
        }
        _ => None,
    }
}

/// The budget tab's own view: the chosen policy's picture, its
/// description and the four spending sliders' rows, each its own view to
/// lay `budSlidR` out again one row lower.
pub fn budget_tab(
    item: usize,
    sliders: &crate::budget_slider::Sliders,
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
    strings: Option<&moo3_data::Strings>,
) -> (View, Vec<View>) {
    let mut v = View::default();
    let Some(e) = shown_empire(state, player).and_then(|id| state.empire(id)) else {
        return (v, Vec::new());
    };
    let (footing, policy, _) = budget_settings(e, queued);
    let p = BUDGET_POLICIES[item.min(2)];
    v.pictures.insert("BudgIcnR".into(), p.2.into());
    let words = match item {
        0 | 1 => {
            let chosen = if item == 0 { footing } else { policy };
            strings
                .and_then(|s| s.list(p.3))
                .and_then(|l| l.get(usize::from(chosen)))
                .cloned()
        }
        _ => strings.and_then(|s| s.get(p.3)).map(str::to_owned),
    };
    v.texts
        .insert("budOptIR/@6,5".into(), words.unwrap_or_default());
    // The amounts are what the shares buy now (`0x422220`).
    let shares = slider_shares(state, e, queued);
    let available = state.budget_available(e.id).unwrap_or(0);
    let costs = shares.map(|s| moo3_sim::empire::budget_amount(s, available).max(0));
    v.values.insert(
        "TOTAL SPENT:  %value% AU".into(),
        crate::amounts::grouped(costs.iter().sum()),
    );
    // The first slider row is the layout's own; three copies go under it.
    let names = strings.and_then(|s| s.list("BFSLI"));
    let planets: Vec<_> = owned_planets(state, e.id)
        .map(|p| moo3_sim::budget::Planet {
            unrest: moo3_sim::government::planet_unrest(&p.body.regions),
            gross_product: p.economy.gross_product,
        })
        .collect();
    let marks = unrest_marks(moo3_sim::budget::unrest_costs(&planets), available);
    let row = |i: usize| {
        let mut r = View::default();
        if let Some(n) = names.and_then(|l| l.get(i)) {
            r.texts.insert("budSlidR/@7,0".into(), n.clone());
        }
        r.values
            .insert("%value% AU".into(), crate::amounts::grouped(costs[i]));
        let x = sliders.thumb(i, &shares);
        r.shift.insert("@104,0".into(), [x - 104.0, 0.0]);
        r.helps
            .insert("EUINRect@7,16".into(), SLIDER_HELPS[i].into());
        for ((mark, laid), at) in UNREST_MARKS.into_iter().zip(marks) {
            if i == UNREST_SLIDER {
                r.shift.insert(mark.into(), [at - laid, 0.0]);
            } else {
                r.hide.push(mark.into());
            }
        }
        r
    };
    let first = row(0);
    v.texts.extend(first.texts.clone());
    v.values.extend(first.values.clone());
    v.shift.extend(first.shift.clone());
    v.hide.extend(first.hide.clone());
    v.helps.extend(first.helps.clone());
    (v, (1..4).map(row).collect())
}

#[cfg(test)]
mod policy_tests {
    use super::*;

    #[test]
    fn food_and_minerals_are_coloured_by_what_came_and_went() {
        let c = |made, wanted, balance| {
            let f = moo3_core::Fixed::from_int;
            goods_colour(f(made), f(wanted), f(balance))
        };
        // Nothing moved: enough, just enough, too little.
        assert_eq!(c(10, 4, 6), [255, 255, 255]);
        assert_eq!(c(10, 10, 0), [255, 255, 255]);
        assert_eq!(c(10, 12, -2), RED);
        // Two sent away; two brought in, enough or not.
        assert_eq!(c(10, 4, 4), GREEN);
        assert_eq!(c(10, 12, 0), YELLOW);
        assert_eq!(c(10, 15, -3), YELLOW);
    }

    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig};

    fn state() -> GameState {
        let setups: Vec<_> = (0..2)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: i,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        GameState::with_empires(9, &GalaxyConfig::default(), &setups)
    }

    #[test]
    fn sliders_step_from_the_queued_setting() {
        let s = state();
        let e = s.empire(shown_empire(&s, None).unwrap()).unwrap().clone();
        let up = policy_click(1, "HighrRct", &s, None, &[], None).0;
        let level = (e.oppression + 1).clamp(0, 10) as u8;
        assert_eq!(up, Some(Command::SetOppression { level }));
        let top = [Command::SetOppression { level: 10 }];
        let up = policy_click(1, "HighrRct", &s, None, &top, None).0;
        assert_eq!(up, Some(Command::SetOppression { level: 10 }));
        let down = policy_click(4, "LowerRct", &s, None, &top, None).0;
        assert!(matches!(down, Some(Command::SetSlaveOppression { .. })));
        let v = policy_panel(1, &s, None, &top, None, None);
        assert_eq!(v.shift["Thumb"], [on_bar(10), 0.0]);
    }

    #[test]
    fn the_level_lines_are_the_games_own_low_first() {
        let strings = policy_strings();
        let s = state();
        let v = policy_panel(1, &s, None, &[], None, Some(&strings));
        assert!(v.texts["EUINRect@283,91"].ends_with("or below is low for your empire."));
        assert!(v.texts["EUINRect@283,91#2"].ends_with("or above is high for your empire."));
        let number = |t: &str| t.split(' ').nth(1).unwrap().parse::<i64>().unwrap();
        assert!(number(&v.texts["EUINRect@283,91"]) < number(&v.texts["EUINRect@283,91#2"]));
        let v = policy_panel(4, &s, None, &[], None, Some(&strings));
        assert!(v.texts["EUINRect@447,91"].starts_with("Slider "));
        assert!(v.texts["EUINRect@447,91#2"].ends_with("or above is high for your empire."));
    }

    fn policy_strings() -> moo3_data::Strings {
        let text = "\\*EMPL2LOW Set %oppressLow% or below is low for your empire.\n\
                    \\*EMPL2HGH Set %oppressHigh% or above is high for your empire.\n\
                    \\*EMPL5LOW Slider %laborLow% or below is low for your empire.\n\
                    \\*EMPL5HGH Slider %laborHigh% or above is high for your empire.\n";
        let mut strings = moo3_data::Strings::default();
        strings.insert(moo3_data::StringTable::parse_str("t.txt", text));
        strings
    }

    #[test]
    fn the_details_follow_the_government_in_the_box() {
        let s = state();
        let details = |queued: &[Command], pick| policy_details(3, &s, None, queued, pick);
        assert_eq!(details(&[], Some(9)).as_deref(), Some("EMPL4DE9"));
        assert_eq!(details(&[], Some(10)).as_deref(), Some("EMPL4DE0"));
        let queued = [Command::SetGovernment { government: 6 }];
        assert_eq!(details(&queued, None).as_deref(), Some("EMPL4DE6"));
        assert_eq!(details(&[], Some(0)), None);
        // The other categories keep their one text, zoning its choice's.
        let of = |panel| policy_details(panel, &s, None, &[], Some(9)).unwrap();
        assert_eq!([of(0), of(1), of(2)], ["EMPL1DSC", "EMPL2DSC", "EMPL3DE2"]);
    }

    #[test]
    fn the_colonization_panel_orders_the_policy() {
        let mut s = state();
        // Off at the start: the second button is lit.
        let v = policy_panel(0, &s, None, &[], None, None);
        assert_eq!(v.radio[COLONIZATION_GROUP], 1);
        let on = policy_click(0, "RBtnR001", &s, None, &[], None).0;
        assert_eq!(on, Some(Command::SetAutoColonize { on: true }));
        let off = policy_click(0, "RBtnR002", &s, None, &[], None).0;
        assert_eq!(off, Some(Command::SetAutoColonize { on: false }));
        assert_eq!(policy_click(0, "Header", &s, None, &[], None).0, None);
        // A click beside the panel's buttons orders nothing.
        assert_eq!(policy_click(1, "RBtnR001", &s, None, &[], None).0, None);
        // The queued order shows at once, then the empire's own setting.
        let queued = [on.unwrap()];
        let v = policy_panel(0, &s, None, &queued, None, None);
        assert_eq!(v.radio[COLONIZATION_GROUP], 0);
        let id = shown_empire(&s, None).unwrap();
        s.empires
            .iter_mut()
            .find(|e| e.id == id)
            .unwrap()
            .auto_colonize = true;
        assert_eq!(
            policy_panel(0, &s, None, &[], None, None).radio[COLONIZATION_GROUP],
            0
        );
        let queued = [off.unwrap()];
        assert_eq!(
            policy_panel(0, &s, None, &queued, None, None).radio[COLONIZATION_GROUP],
            1
        );
    }

    #[test]
    fn the_zoning_panel_orders_the_policy() {
        let mut s = state();
        let shown = |s: &GameState, queued: &[Command]| {
            (
                policy_panel(2, s, None, queued, None, None).radio[COLONIZATION_GROUP],
                policy_details(2, s, None, queued, None).unwrap(),
            )
        };
        assert_eq!(shown(&s, &[]), (1, "EMPL3DE2".to_owned()));
        for (i, button) in ZONING_BUTTONS.iter().enumerate() {
            let order = policy_click(2, button, &s, None, &[], None).0;
            assert_eq!(order, Some(Command::SetZoning { policy: i as u8 }));
            // The queued order shows at once.
            let text = format!("EMPL3DE{}", i + 1);
            assert_eq!(shown(&s, &[order.unwrap()]), (i, text));
        }
        assert_eq!(policy_click(2, "Header", &s, None, &[], None).0, None);
        let id = shown_empire(&s, None).unwrap();
        s.empires.iter_mut().find(|e| e.id == id).unwrap().zoning = 0;
        assert_eq!(shown(&s, &[]), (0, "EMPL3DE1".to_owned()));
    }

    #[test]
    fn the_labour_panel_allows_and_forbids() {
        let mut s = state();
        let at = POLICIES
            .iter()
            .position(|p| p.1 == "Emp_Policies_Labor_Panel")
            .unwrap();
        let shown = |s: &GameState, queued: &[Command]| {
            policy_panel(at, s, None, queued, None, None).radio[LABOUR_GROUP]
        };
        assert_eq!(shown(&s, &[]), 0);
        for (i, button) in COLONIZATION_BUTTONS.iter().enumerate() {
            let order = policy_click(at, button, &s, None, &[], None).0;
            let allowed = i == 0;
            assert_eq!(order, Some(Command::SetForcedLabour { allowed }));
            assert_eq!(shown(&s, &[order.unwrap()]), i);
        }
        let id = shown_empire(&s, None).unwrap();
        let e = s.empires.iter_mut().find(|e| e.id == id).unwrap();
        e.no_labourers = true;
        assert_eq!(shown(&s, &[]), 1);
    }

    #[test]
    fn the_government_box_lists_the_series() {
        let s = state();
        let e = s.empire(shown_empire(&s, None).unwrap()).unwrap().clone();
        let (all, picked) = government_list(&s, None, &[], None).unwrap();
        assert!(all.iter().copied().eq(government_choices(e.government)));
        assert_eq!(all[picked], e.government);
        let pick = *all.last().unwrap();
        let (_, picked) = government_list(&s, None, &[], Some(pick)).unwrap();
        assert_eq!(picked, all.len() - 1);
        // The box itself orders nothing.
        assert_eq!(
            policy_click(3, "GTypeDDM", &s, None, &[], None),
            (None, None)
        );
        let (order, _) = policy_click(3, "ChgGovtR", &s, None, &[], Some(pick));
        assert_eq!(order, Some(Command::SetGovernment { government: pick }));
        let v = policy_panel(3, &s, None, &[], Some(pick), None);
        assert_eq!(
            v.texts["GTypeDDM"],
            moo3_sim::government::NAMES[usize::from(pick)]
        );
        assert_eq!(government_choices(6), 5..=8);
        assert_eq!(government_choices(0), 0..=0);
    }

    #[test]
    fn the_budget_tab_orders_from_the_queued_settings() {
        let s = state();
        let e = s.empire(shown_empire(&s, None).unwrap()).unwrap().clone();
        let radio = |item, i| budget_click(item, BudgetClick::Radio(i), &s, None, &[]);
        assert_eq!(radio(0, 3), Some(Command::SetWarFooting { level: 3 }));
        assert_eq!(radio(1, 2), Some(Command::SetSpendingPolicy { policy: 2 }));
        assert_eq!(radio(2, 0), None);
        let tax = |row, up, queued: &[Command]| {
            budget_click(2, BudgetClick::Tax { row, up }, &s, None, queued)
        };
        let (_, _, now) = budget_settings(&e, &[]);
        let rate = u16::try_from(now[1] + 10).unwrap();
        assert_eq!(tax(1, true, &[]), Some(Command::SetEmpireTax { rate }));
        // Steps go from what was queued, and stop at the caps.
        let queued = [
            Command::SetSystemTax { rate: 200 },
            Command::SetEmpireTax { rate: 0 },
        ];
        assert_eq!(
            tax(0, true, &queued),
            Some(Command::SetSystemTax { rate: 200 })
        );
        assert_eq!(
            tax(1, false, &queued),
            Some(Command::SetEmpireTax { rate: 0 })
        );
        let views = budget_panel_views(2, &s, None, &queued);
        assert_eq!(views.len(), 2);
        assert_eq!(views[0].texts["@3,-1"], "20%");
        assert_eq!(views[0].hide, vec!["EUINRect@8,60".to_owned()]);
        let queued = [Command::SetSpendingPolicy { policy: 2 }];
        assert_eq!(
            budget_panel_views(1, &s, None, &queued)[0].radio["budPOGBP"],
            2
        );
        let (v, rows) = budget_tab(1, &Default::default(), &s, None, &queued, None);
        assert_eq!(v.pictures["BudgIcnR"], "pic_budgetpolicy");
        assert_eq!(rows.len(), 3);
    }

    #[test]
    fn opening_tax_levels_gives_both_rates_in_whole_thousandths() {
        let mut s = state();
        let id = shown_empire(&s, None).unwrap();
        let fine = |n: i64| moo3_core::Fixed::from_int(n).div_int(100_000);
        let taxes = &mut s.empires.iter_mut().find(|e| e.id == id).unwrap().taxes;
        (taxes.system, taxes.empire) = (fine(4_012), fine(10_468));
        assert_eq!(
            tax_levels_open(&s, Some(id), &[]),
            vec![
                Command::SetSystemTax { rate: 40 },
                Command::SetEmpireTax { rate: 105 },
            ]
        );
        // Whole rates stay as they are, and someone watching orders nothing.
        let taxes = &mut s.empires.iter_mut().find(|e| e.id == id).unwrap().taxes;
        (taxes.system, taxes.empire) = (fine(4_000), fine(10_500));
        assert_eq!(tax_levels_open(&s, Some(id), &[]), vec![]);
        assert_eq!(tax_levels_open(&s, None, &[]), vec![]);
    }

    /// A game whose player has a million to spend.
    fn rich() -> (GameState, moo3_sim::Empire) {
        let mut s = state();
        let id = shown_empire(&s, None).unwrap();
        let e = s.empires.iter_mut().find(|e| e.id == id).unwrap();
        e.treasury = 1_000_000;
        let e = s.empire(id).unwrap().clone();
        assert!(s.budget_available(id).unwrap() > 900_000);
        (s, e)
    }

    #[test]
    fn the_spending_amounts_are_what_the_shares_buy_with_commas() {
        let (s, e) = rich();
        let available = s.budget_available(e.id).unwrap();
        let queued = [Command::SetBudgetShare {
            item: 3,
            share: 400,
        }];
        let (v, rows) = budget_tab(0, &Default::default(), &s, None, &queued, None);
        let shares = slider_shares(&s, &e, &queued);
        assert_eq!(shares, [50, 50, 400, 100]);
        let costs = shares.map(|n| moo3_sim::empire::budget_amount(n, available));
        let total = crate::amounts::grouped(costs.iter().sum());
        assert_eq!(v.values["TOTAL SPENT:  %value% AU"], total);
        let shown = std::iter::once(&v).chain(&rows);
        let shown: Vec<_> = shown.map(|r| r.values["%value% AU"].clone()).collect();
        assert_eq!(shown, costs.map(crate::amounts::grouped));
        assert!(total.contains(','));
    }

    #[test]
    fn a_moved_slider_orders_what_changed_and_the_ledger_follows() {
        let (mut s, e) = rich();
        let available = s.budget_available(e.id).unwrap();
        // Looked at, the tab sets every cost anew.
        let opened = slider_orders(&s, &e, &slider_shares(&s, &e, &[]), &[]);
        assert_eq!(opened.len(), 4 - usize::from(e.budget_shares.contains(&0)));
        let shares = slider_shares(&s, &e, &opened);
        assert!(slider_orders(&s, &e, &shares, &opened).is_empty());
        // One of them moved is one order, and the ledger pays it at once.
        let mut to = shares;
        to[3] += 20;
        let mut queued = opened.clone();
        let more = slider_orders(&s, &e, &to, &queued);
        let share = to[3];
        assert_eq!(more, [Command::SetBudgetShare { item: 0, share }]);
        queued.extend(more);
        let line = |queued: &[Command]| ledger(&s, e.id, queued).1[4];
        let cost = |share| moo3_sim::empire::budget_amount(share, available);
        assert_eq!(line(&opened), cost(shares[3]));
        assert_eq!(line(&queued), cost(share));
        let me = s.empires.iter_mut().find(|o| o.id == e.id).unwrap();
        me.ledger.start_treasury = me.treasury;
        let net = |queued: &[Command]| {
            let c = screen_content("BudgetScreen", &s, None, &Names::default(), queued);
            let v = &c.view.values["NET SURPLUS/DEFICIT THIS CYCLE:  %value% AU"];
            v.replace(',', "").parse::<i64>().unwrap()
        };
        assert_eq!(net(&opened) - net(&queued), cost(share) - cost(shares[3]));
    }

    /// The top bar's estimate counts what the intelligence office was given
    /// where the ledger has the spies' upkeep (`0x678120`), and neither its
    /// income nor its costs go below 0.
    #[test]
    fn the_estimate_counts_the_intelligence_budget() {
        let (mut s, e) = rich();
        let me = e.id;
        let before = balance_estimate(&s, me, &[]);
        let (_, paid) = ledger(&s, me, &[]);
        s.spies.office_mut(me).budget += 40;
        assert_eq!(balance_estimate(&s, me, &[]), before - 40);
        assert_eq!(ledger(&s, me, &[]).1, paid);
        s.empires[me.0 as usize].tribute_received = -1_000_000;
        s.spies.office_mut(me).budget = -1_000_000;
        assert_eq!(balance_estimate(&s, me, &[]), 0);
    }

    /// In a game of 1.3 the ledger and the top bar show the tribute that the
    /// turn's end moves, not the original's totals.
    #[test]
    fn a_1_3_ledger_shows_the_tribute_paid() {
        use moo3_sim::diplomacy as d;
        let (mut s, e) = rich();
        s.edition = moo3_sim::Edition::V1_3;
        let me = e.id;
        let other = s.empires.iter().map(|e| e.id).find(|&id| id != me);
        let other = other.unwrap();
        for e in &mut s.empires {
            (e.tribute_received, e.tribute_paid, e.tribute_item) = (900, 800, 700);
        }
        let plain = s.clone();
        let party = |id| d::Party {
            id,
            species: 0,
            government: 0,
            no_slaves: false,
            mods: Default::default(),
            gross_product: 0,
            research: 0,
            taxes: 0,
            series: 0,
            member: false,
            stars: Default::default(),
        };
        if s.diplomacy.relation(me, other).is_none() {
            let (a, b) = (party(me), party(other));
            d::establish(&mut s.diplomacy, &Default::default(), &a, &b, 1);
        }
        let r = s.diplomacy.relation_mut(me, other).unwrap();
        r.contact = 1;
        for (from, to, amount) in [(me, other, 40), (other, me, 15)] {
            let mut m = d::Message::new(d::PAY_TRIBUTE, from, to, 3, true);
            m.tribute = amount;
            r.pronouncements.push(m);
        }
        for (id, paid, got) in [(me, 40, 15), (other, 15, 40)] {
            let (income, expenses) = ledger(&s, id, &[]);
            let (before, costs) = ledger(&plain, id, &[]);
            assert_eq!(income[3], got);
            assert_eq!(expenses[6] - costs[6], paid);
            assert_eq!(before[3], 0);
        }
        let (now, then) = (
            balance_estimate(&s, me, &[]),
            balance_estimate(&plain, me, &[]),
        );
        assert_eq!(now - then, 15 - 40);
    }

    /// A planet that broke away as the turn ended paid its taxes on it, so the
    /// estimate counts them until the next turn (QA: KLACKON's turn 203 at
    /// high taxes, -2.5k in the original and 10k to 20k less here).
    #[test]
    fn the_estimate_keeps_the_taxes_of_a_lost_planet() {
        let (mut s, e) = rich();
        let me = e.id;
        let kept = &mut s.empires[me.0 as usize];
        (kept.ledger.gross_product, kept.ledger.trade) = (100_000, 10_000);
        kept.taxes.empire = moo3_core::Fixed::from_int(3).div_int(10);
        kept.ledger.taxes = 33_000;
        let before = balance_estimate(&s, me, &[]);
        for p in s
            .galaxy
            .systems
            .iter_mut()
            .flatten()
            .flat_map(|s| &mut s.planets)
        {
            p.owner = None;
        }
        assert_eq!(balance_estimate(&s, me, &[]), before);
        let more = Command::SetEmpireTax { rate: 310 };
        // The rate is in fixed point, which rounds.
        let raised = balance_estimate(&s, me, std::slice::from_ref(&more)) - before;
        assert!((1_099..=1_101).contains(&raised), "{raised}");

        // In 1.3 they are gone at once (bug 223), and no rate brings them back.
        s.edition = moo3_sim::Edition::V1_3;
        assert_eq!(s.gross_product(me), (0, 0));
        let less = balance_estimate(&s, me, &[]);
        assert_eq!(less, balance_estimate(&s, me, &[more]));
        let (_, taken) = s.cash_flow(me);
        s.edition = moo3_sim::Edition::Original;
        assert_eq!(s.cash_flow(me).1 - taken, 33_000);
    }

    /// QA's figures of the original on the KLACKON save of turn 200: Grants
    /// to Planets before and after five clicks on its right arrow, and the
    /// ledger's net surplus after them.
    #[test]
    fn five_clicks_on_grants_come_out_as_the_originals_on_turn_200() {
        let Some((s, me, names)) = tests::turn_200() else {
            return;
        };
        let e = s.empire(me).unwrap();
        let mut sliders = crate::budget_slider::Sliders::default();
        let shares = slider_shares(&s, e, &[]);
        let mut queued = slider_orders(&s, e, &shares, &[]);
        let grants = |sliders: &crate::budget_slider::Sliders, queued: &[Command]| {
            let (_, rows) = budget_tab(0, sliders, &s, Some(me), queued, None);
            rows[2].values["%value% AU"].clone()
        };
        println!("shares {:?} costs {:?}", e.budget_shares, e.budget_items);
        println!("ordered as the tab opens: {queued:?}");
        assert_eq!(grants(&sliders, &queued), "9,855");
        for _ in 0..5 {
            let now = slider_shares(&s, e, &queued);
            let right = crate::budget_slider::WIDE + 3.0;
            let to = sliders.press(3, right, &now).unwrap();
            sliders.release();
            queued.extend(slider_orders(&s, e, &to, &queued));
        }
        assert_eq!(grants(&sliders, &queued), "49,277");
        let c = screen_content("BudgetScreen", &s, Some(me), &names, &queued);
        let (_, costs) = budget_items(&s, e, &queued);
        println!("costs then {costs:?} ledger {:?}", ledger(&s, me, &queued));
        // 31,331 before the clicks, less the 39,422 they add.
        let net = "NET SURPLUS/DEFICIT THIS CYCLE:  %value% AU";
        assert_eq!(c.view.values[net], "-8,091");
        // The top bar follows too; it leaves out the planets' gifts.
        assert_eq!(balance_estimate(&s, me, &[]), 9_587);
        assert_eq!(balance_estimate(&s, me, &queued), -29_835);
        // And an empire tax order, by what the new rate raises; the ledger
        // keeps the taxes of the last turn (`0x678050`).
        assert_eq!(taxes_now(&s, e, &[]), e.ledger.taxes);
        let press = |up, queued: &[Command]| {
            let click = BudgetClick::Tax { row: 1, up };
            budget_click(2, click, &s, Some(me), queued).unwrap()
        };
        let up = [press(true, &[])];
        let gross: i64 = owned_planets(&s, me)
            .map(|p| p.economy.gross_product + p.economy.trade)
            .sum();
        let more = balance_estimate(&s, me, &up) - 9_587;
        println!("one more percent of {gross}: {more}");
        assert!((more - gross / 100).abs() <= 2);
        assert_eq!(ledger(&s, me, &up), ledger(&s, me, &[]));
        let back = [up[0].clone(), press(false, &up)];
        assert_eq!(balance_estimate(&s, me, &back), 9_587);
        // The research estimate follows the budget and the planets' spending.
        assert_eq!(research_next(&s, me, &[]), 7_931);
        let more = |share| Command::SetBudgetShare {
            item: moo3_sim::empire::ADDITIONAL_RESEARCH as u8,
            share,
        };
        assert!(research_next(&s, me, &[more(0)]) < 7_931);
        assert!(research_next(&s, me, &[more(0), more(500)]) > 7_931);
        let spent = owned_planets(&s, me).map(|p| p.budget.shares[moo3_sim::spending::RESEARCH]);
        assert!(spent.max() > Some(0));
        let none: Vec<_> = s
            .galaxy
            .systems
            .iter()
            .enumerate()
            .flat_map(|(star, s)| s.iter().map(move |s| (star, s)))
            .flat_map(|(star, s)| s.planets.iter().map(move |p| (star, p)))
            .filter(|(_, p)| p.owner == Some(me))
            .map(|(star, p)| Command::PushSpendingShare {
                star: moo3_core::StarId(star as u32),
                orbit: p.orbit,
                category: moo3_sim::spending::RESEARCH as u8,
                share: 0,
            })
            .collect();
        assert!(research_next(&s, me, &none) < 7_931);
    }

    #[test]
    fn unrest_marks_are_at_the_shares_that_buy_it_out() {
        // The share is the least that pays for it.
        assert_eq!(share_for(0, 5000), 0);
        assert_eq!(share_for(-4, 5000), 0);
        assert_eq!(share_for(1, 5000), 1);
        assert_eq!(share_for(11, 5000), 3);
        assert_eq!(share_for(2500, 5000), 500);
        // Nothing to spend counts as one.
        assert_eq!(share_for(3, 0), 3000);
        let at = |parts: [f32; 3]| parts.map(|p| p * 243.0 - 10.0);
        assert_eq!(unrest_marks([0; 3], 5000), at([0.0; 3]));
        assert_eq!(unrest_marks([500, 0, 1000], 5000), at([0.1, 0.1, 0.3]));
        assert_eq!(unrest_marks([4000, 4000, 1], 5000), at([0.8, 1.0, 1.0]));
        // Only the unrest slider has them, unrest or not.
        let s = state();
        let (first, rows) = budget_tab(0, &Default::default(), &s, None, &[], None);
        for (i, r) in std::iter::once(&first).chain(&rows).enumerate() {
            for (mark, _) in UNREST_MARKS {
                assert_eq!(r.hide.iter().any(|h| h == mark), i != UNREST_SLIDER);
                assert_eq!(r.shift.contains_key(mark), i == UNREST_SLIDER);
            }
        }
    }

    /// QA's reading of the original's DEA Productivity from Population.
    #[test]
    fn productivity_reads_as_the_originals_on_turn_200() {
        let Some((s, me, names)) = tests::turn_200() else {
            return;
        };
        let mut seen = Vec::new();
        for star in 0..s.galaxy.systems.len() {
            let name = planet_name(&s, star, 0);
            if !["Achird ", "Bleoberis "]
                .iter()
                .any(|n| name.starts_with(n))
            {
                continue;
            }
            for p in &s.galaxy.systems[star].as_ref().unwrap().planets {
                let c = planet_info_content(&s, Some(me), &names, star, p.orbit, &[]);
                if let Some(c) = c.filter(|_| p.owner == Some(me)) {
                    seen.push(c.view.texts["PopProdR/EUINRect@190,0"].clone());
                }
            }
        }
        println!("{seen:?}");
        for planets in [
            &["148%", "148%", "134%", "106%", "141%", "135%"][..],
            &["157%", "161%"],
        ] {
            assert!(
                seen.windows(planets.len()).any(|w| w == planets),
                "{seen:?}"
            );
        }
    }
}
