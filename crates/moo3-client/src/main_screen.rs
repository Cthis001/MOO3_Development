//! The main game screen (plan 6.4): the original's `MainUI_Screen` layout
//! with this game's numbers in it.

use moo3_core::EmpireId;
use moo3_sim::exchange::Goods;
use moo3_sim::{Command, GameState};

use crate::screen::View;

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
/// The middle of the panel's ring (`AnimTarg`, 94 square at 0, 34 in
/// `SystInfo`), which goes on the star.
pub const SYSTEM_PANEL_RING: [f32; 2] = [47.0, 81.0];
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
/// Where the matrix panel goes in the technology screen: in place of the
/// research panel (`RsrchRct`, inside `TechnRct`).
pub const TECH_PANEL: &str = "TechnRct";
pub const TECH_RESEARCH_PANEL: &str = "RsrchRct";

/// Funding levels as the screen names them (`FUNDING_PERCENT`): none,
/// cancel, a quarter to full, crash.
const FUNDING_NAMES: [&str; 7] = ["None", "Cancel", "25%", "50%", "75%", "100%", "Crash"];

/// A project's funding as the player last queued it.
fn queued_funding(queued: &[Command], technology: &str, now: u8) -> u8 {
    queued
        .iter()
        .rev()
        .find_map(|c| match c {
            Command::SetResearchFunding {
                technology: t,
                level,
            } if t == technology => Some(*level),
            _ => None,
        })
        .unwrap_or(now)
}

/// The next funding level up or down, skipping "cancel", which nothing in
/// the port does yet.
fn step_funding(level: u8, up: bool) -> u8 {
    match (level, up) {
        (0 | 1, true) => 2,
        (l, true) => (l + 1).min(6),
        (0..=2, false) => 0,
        (l, false) => l - 1,
    }
}

/// The technology screen's RESEARCH ITEMS (`RItmsRct`): the projects
/// being researched, with their funding and the turns left at its rate
/// (order 18 up on a click, down on a right click).
fn research_items(
    state: &GameState,
    e: &moo3_sim::Empire,
    names: &Names,
    queued: &[Command],
) -> Table {
    let mut t = Table::new("RItmsRct", &[0, 600, 840], &["ITEM", "FUND", "TURNS"]);
    let Some(rules) = state.races.as_ref().map(|r| &r.research) else {
        return t;
    };
    for (rule, app) in rules.applications.iter().zip(&e.tech.apps) {
        let Some(p) = app
            .project
            .filter(|p| p.state == moo3_sim::projects::state::AVAILABLE)
        else {
            continue;
        };
        let level = queued_funding(queued, &rule.id, p.funding);
        let turns = if p.rate > 0 {
            ((p.cost - p.points).max(0) + p.rate - 1) / p.rate
        } else {
            -1
        };
        let mark = if level == p.funding { "" } else { "*" };
        t.rows.push(vec![
            Names::get(&names.techs, &rule.id),
            format!("{}{mark}", FUNDING_NAMES[usize::from(level.min(6))]),
            if turns < 0 {
                "-".into()
            } else {
                turns.to_string()
            },
        ]);
        let set = |level: u8| Command::SetResearchFunding {
            technology: rule.id.clone(),
            level,
        };
        t.clicks.push((
            set(step_funding(level, true)),
            set(step_funding(level, false)),
        ));
    }
    t
}

/// What the RESEARCH tab has picked: the school (shared with the MATRIX
/// tab), an upcoming possibility and a research item, by technology.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResearchPicks {
    pub school: usize,
    pub upcoming: Option<usize>,
    pub item: Option<usize>,
    /// The first row the information pane shows.
    pub info_scroll: usize,
}

/// The RESEARCH tab's information pane's list: the picture and name,
/// then the description.
pub const INFO_LIST: &str = "UpInfLst";

/// The RESEARCH tab's list of projects being researched.
pub const RESEARCH_ITEMS: &str = "RItmsRct";

/// UPCOMING POSSIBILITIES' three boxes.
pub const UPCOMING: [&str; 3] = ["UpPossb0", "UpPossb1", "UpPossb2"];

/// The technologies the RESEARCH tab offers as upcoming possibilities for
/// `school`: shown but not yet open to research (`0x457b20` lists the
/// school's, skipping `HIDETHIS` ones, at most three), by technology.
pub fn upcoming(state: &GameState, e: &moo3_sim::Empire, school: usize) -> Vec<usize> {
    let Some(rules) = state.races.as_ref().map(|r| &r.research) else {
        return Vec::new();
    };
    rules
        .applications
        .iter()
        .zip(&e.tech.apps)
        .enumerate()
        .filter(|(_, (rule, app))| {
            app.project
                .is_some_and(|p| p.state == moo3_sim::projects::state::VISIBLE)
                && !rule.id.contains("HIDETHIS")
                && rule.requires.iter().any(|r| {
                    r.field
                        .and_then(|f| rules.fields.get(f))
                        .is_some_and(|f| f.school == Some(school))
                })
        })
        .map(|(i, _)| i)
        .take(UPCOMING.len())
        .collect()
}

/// The RESEARCH tab's school line template (`SchlFndR`, 284 by 25,
/// stacked 3 apart in `SchoolsR`) and how far apart its lines sit.
pub const SCHOOL_LINE: &str = "SchlFndR";
pub const SCHOOL_LINE_STEP: f32 = 28.0;
/// Inside a school line: the funding slider's arrows (left and right
/// edges of the `but_scroll_lt` / `_rt` boxes) and the end of the name.
pub const SCHOOL_DOWN: [f32; 2] = [104.0, 119.0];
pub const SCHOOL_UP: [f32; 2] = [192.0, 207.0];
pub const SCHOOL_NAME_END: f32 = 99.0;
/// How far the slider's thumb (14 wide) can travel along its 74-wide
/// track.
const SCHOOL_TRACK: f32 = 60.0;

/// The schools in the order the RESEARCH tab lists them, by school: the
/// empire's school map (`0x458de7`), whose ids sit right-aligned in eight
/// bytes and compare from the last letter back. The original's saves
/// keep the map in that order: EB, MC, EN, BS, PS, SS (Economics,
/// Mathematics, Energy, Biology, Physical, Social).
pub fn school_order(state: &GameState) -> Vec<usize> {
    let Some(rules) = state.races.as_ref().map(|r| &r.research) else {
        return Vec::new();
    };
    let key = |id: &str| {
        let mut padded = format!("{id:>8}").into_bytes();
        padded.reverse();
        padded
    };
    let mut order: Vec<usize> = (0..rules.schools.len()).collect();
    order.sort_by_key(|&k| key(&rules.schools[k].id));
    order
}

/// The RESEARCH tab's school lines as the original fills them
/// (`0x458de7`), in [`school_order`]: the school's name, its funding
/// slider and per cent, its lock, and a level. The level is the level of
/// the school's last field in the empire's field list, as the original's
/// loop leaves it (each matching field overwrites the one before).
pub fn school_lines(
    state: &GameState,
    e: &moo3_sim::Empire,
    names: &Names,
    queued: &[Command],
) -> Vec<View> {
    let Some(rules) = state.races.as_ref().map(|r| &r.research) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for k in school_order(state) {
        let (Some(rule), Some(s)) = (rules.schools.get(k), e.tech.schools.get(k)) else {
            continue;
        };
        let to = school_slider(queued, &rule.id, s.slider);
        let level = rules
            .fields
            .iter()
            .zip(&e.tech.fields)
            .filter(|(f, _)| f.school == Some(k))
            .map(|(_, f)| f.level)
            .next_back()
            .unwrap_or(0);
        let mut v = View::default();
        v.texts
            .insert("SchlNmeR@0,0".into(), tech_school_name(names, &rule.id));
        v.texts.insert("FndPercR".into(), format!("{to}%"));
        v.texts.insert("SchlNmeR@261,0".into(), format!("L{level}"));
        v.checks.insert("FndLockR".into(), s.locked);
        v.shift.insert(
            "Thumb".into(),
            [f32::from(to.min(100)) / 100.0 * SCHOOL_TRACK, 0.0],
        );
        out.push(v);
    }
    out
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

/// The orders a school line's arrows give, line by line in
/// [`school_order`]: up a step, down a step.
pub fn school_orders(
    state: &GameState,
    e: &moo3_sim::Empire,
    queued: &[Command],
) -> Vec<(Command, Command)> {
    let Some(rules) = state.races.as_ref().map(|r| &r.research) else {
        return Vec::new();
    };
    school_order(state)
        .into_iter()
        .filter_map(|k| Some((rules.schools.get(k)?, e.tech.schools.get(k)?)))
        .map(|(rule, s)| {
            let to = school_slider(queued, &rule.id, s.slider);
            let set = |slider: u8| Command::SetSchoolSlider {
                school: rule.id.clone(),
                slider,
                raw: false,
            };
            (
                set(to.saturating_add(SLIDER_STEP).min(100)),
                set(to.saturating_sub(SLIDER_STEP)),
            )
        })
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
    // The information pane: the picked possibility's picture with its
    // name under it, then its description.
    match picked {
        Some(i) => {
            c.view.texts.insert("UpInfLst/Header@0,0".into(), name(i));
            c.view.texts.insert("InfoTxtR".into(), text(i));
            c.view.scroll.insert(INFO_LIST.into(), picks.info_scroll);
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
            c.view.texts.insert("OvervLst".into(), text(i));
            // The text's rect is lengthened to the text (`0x4588f0`); the
            // port shows what fits in the pane (`OvervRct`, less its bar).
            c.view.sizes.insert("OvervLst".into(), [262.0, 115.0]);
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
    let shown: Vec<(usize, u8, u8, bool)> = rules
        .applications
        .iter()
        .zip(&e.tech.apps)
        .enumerate()
        .filter_map(|(i, (rule, app))| {
            let p = app.project?;
            if !(VISIBLE..=COMPLETE).contains(&p.state) || rule.id.contains("HIDETHIS") {
                return None;
            }
            let first = rule.requires.first()?;
            let of = first.field.and_then(|f| rules.fields.get(f))?.school;
            (of == Some(school)).then_some((i, first.level, p.state, rule.requires.len() > 1))
        })
        .collect();
    let top = shown.iter().map(|s| s.1).max().unwrap_or(0).min(50);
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
            v.unlit = (0..3).map(|k| format!("TechApp{k}")).collect();
            let mut apps = Vec::new();
            for k in 0..3 {
                let slot = format!("TechApp{k}");
                let n = k + 1;
                let Some(&&(i, _, st, more)) = chunk.get(k) else {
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
                // The first box's name sits a point further right.
                let x = if k == 0 { 44 } else { 43 };
                v.texts.insert(
                    format!("{slot}/TechNmeR@{x},4"),
                    Names::get(&names.techs, id),
                );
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

/// The row the matrix first shows at the top (`0x45a4c0`): the last row
/// with a known technology, kept so the box is full.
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
    let last = rows
        .iter()
        .rposition(|r| r.apps.iter().any(known))
        .unwrap_or(0);
    last.min(rows.len().saturating_sub(MATRIX_ROWS_SHOWN))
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

/// The technology MATRIX panel around its rows ([`matrix_rows`]): the
/// picked school's button down, and SELECTED ITEM INFORMATION for the
/// picked technology, or else for the school's field (`0x45a4c0`).
pub fn matrix_content(
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    school: usize,
    pick: Option<usize>,
) -> ScreenContent {
    let mut c = ScreenContent::default();
    let e = shown_empire(state, player).and_then(|id| state.empire(id));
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
    c.view.texts.insert("MatRaceR".into(), e.name.clone());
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
                .insert("Header#2".into(), Names::get(&names.techs, &app.id));
            c.view.texts.insert("TechDLst".into(), text(i));
            // The game lengthens the description's list to its words.
            c.view.sizes.insert("TechDLst".into(), [454.0, 85.0]);
            match tech_pictures(names, &app.id) {
                Some([_, big]) => {
                    c.view.pictures.insert("FieldBpR".into(), big);
                }
                None => c.view.hide.push("FieldBpR".into()),
            }
        }
        None => {
            // The school's field: its level and how far to the next
            // (`TCHMSCHF`), and its picture.
            c.view.texts.insert("TechDLst".into(), String::new());
            let field = rules
                .fields
                .iter()
                .zip(&e.tech.fields)
                .find(|(f, _)| f.school == Some(school));
            if let (Some(s), Some((rule, f))) = (rules.schools.get(school), field) {
                let next = moo3_sim::research::level_cost(rule, f.level.saturating_add(1));
                let done = if next > 0 {
                    let left = (f.cost - f.points) as f64 / next as f64;
                    ((1.0 - left) * 100.0).min(100.0).round() as i64
                } else {
                    0
                };
                c.view.texts.insert(
                    "Header#2".into(),
                    format!(
                        "{}, Current Level: {}, Next Level: {done}% done.",
                        Names::get(&names.schools, &s.id),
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

/// The viewer's free star ships at `star` (in no task force), less those
/// a queued order already takes.
fn free_ships(
    state: &GameState,
    star: usize,
    viewer: EmpireId,
    queued: &[Command],
) -> Vec<moo3_core::ShipId> {
    let Some(e) = state.empire(viewer) else {
        return Vec::new();
    };
    let star_id = moo3_core::StarId(star as u32);
    let formed = queued.iter().any(|c| {
        matches!(c, Command::FormTaskForce { star: s, .. }
            | Command::FormTransport { star: s, .. } if *s == star_id)
    });
    if formed {
        return Vec::new();
    }
    moo3_sim::fleet::free_ships(&state.fleets, viewer, &e.designs, star_id)
        .into_iter()
        .filter(|id| {
            !queued
                .iter()
                .any(|c| matches!(c, Command::FormColonyTaskForce { ship } if ship == id))
        })
        .collect()
}

/// The ground units in the player's pool that queued orders already take.
pub(crate) fn queued_units(queued: &[Command]) -> Vec<u32> {
    let units = queued.iter().filter_map(|c| match c {
        Command::FormTransport { units, .. }
        | Command::LoadTroops { units, .. }
        | Command::GarrisonTroops { units, .. } => Some(units),
        _ => None,
    });
    units.flatten().copied().collect()
}

/// The order CREATE GROUND TRANSPORT gives at `star` for the ground force
/// `units` picked on the ground force screen, formed as `level`: the
/// viewer's free ships there form a transport (mission 5) that carries it,
/// to defend the star (order 55's transport form). The original asks for
/// the duty in a dialog, which is not traced. `None` when the free ships
/// cannot carry the force.
pub fn transport_order(
    state: &GameState,
    star: usize,
    viewer: EmpireId,
    queued: &[Command],
    units: &[u32],
    level: u8,
) -> Option<Command> {
    let e = state.empire(viewer)?;
    let free = free_ships(state, star, viewer, queued);
    if free.is_empty() || units.is_empty() {
        return None;
    }
    let rules = &state.fleet_rules.as_ref()?.task_forces;
    let star = moo3_core::StarId(star as u32);
    // Ships a queued colony order takes are not free for the transport.
    let mut fleets = state.fleets.clone();
    for ship in fleets.ships.iter_mut() {
        if ship.owner == viewer && !free.contains(&ship.id) && ship.task_force.is_none() {
            ship.task_force = Some(moo3_core::TaskForceId(u32::MAX));
        }
    }
    let carried = units.len() as i64;
    moo3_sim::fleet::form_transport(rules, &mut fleets, viewer, &e.designs, star, carried)?;
    Some(Command::FormTransport {
        star,
        units: units.to_vec(),
        level,
        kind: moo3_sim::fleet::duty::DEFEND,
        target: star,
        against: None,
        route: Vec::new(),
    })
}

/// The order DEPLOY TASK FORCE gives for the viewer's free ships at
/// `star`: a free colony ship becomes a colony task force on its own (as
/// the computer's colony step does, `0x6274c0`); otherwise the ships form
/// a task force of the first mission they can make, at the smallest size
/// (order 55). The original asks for the mission and size in a dialog,
/// which is not traced.
pub fn deploy_order(
    state: &GameState,
    star: usize,
    viewer: EmpireId,
    queued: &[Command],
) -> Option<Command> {
    let e = state.empire(viewer)?;
    let free = free_ships(state, star, viewer, queued);
    let colony = free.iter().find(|id| {
        state
            .fleets
            .ships
            .get(id.0 as usize)
            .and_then(|s| e.designs.get(usize::from(s.design)))
            .is_some_and(|d| d.colony_pods > 0)
    });
    if let Some(&ship) = colony {
        return Some(Command::FormColonyTaskForce { ship });
    }
    if free.is_empty() {
        return None;
    }
    let rules = &state.fleet_rules.as_ref()?.task_forces;
    let star_id = moo3_core::StarId(star as u32);
    (0..rules.missions.len())
        .filter_map(|m| u8::try_from(m).ok())
        .filter(|&m| m != moo3_sim::fleet::COLONY_TASK_FORCE)
        .find(|&m| {
            let mut fleets = state.fleets.clone();
            moo3_sim::fleet::form_task_force(
                rules,
                &mut fleets,
                viewer,
                &e.designs,
                star_id,
                m,
                0,
                0,
                None,
            )
            .is_some()
        })
        .map(|mission| Command::FormTaskForce {
            star: star_id,
            mission,
            size: 0,
        })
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
    let target = Some((moo3_core::StarId(star as u32), orbit));
    let sent = state
        .fleets
        .task_forces
        .iter()
        .any(|t| t.owner == viewer && t.active() && t.colonize == target);
    let ordered = queued.iter().any(|c| {
        matches!(c, Command::Colonize { star: s, orbit: o, .. }
            if s.0 as usize == star && *o == orbit)
    });
    // Its system ships too, by their latest order.
    let ships = state.fleets.ships.iter();
    let local = ships
        .filter(|s| s.owner == viewer && !s.gone && s.star.0 as usize == star)
        .any(|s| {
            let last = queued.iter().rev().find_map(|c| match c {
                Command::SettleInSystem { ship, orbit } if *ship == s.id => Some(*orbit),
                _ => None,
            });
            last.unwrap_or(s.settle) == Some(orbit)
        });
    sent || ordered || local
}

/// The order a click on line `row` of the system panel's list gives: for
/// a planet `viewer` sees no owner on, settle it (order 73) with the first
/// of its colony task forces idle at the star that is not already sent
/// or ordered to settle somewhere, or else with a colony ship that stays
/// in its system (order 65). The landing itself is the sim's
/// (`moo3_sim::colonize`).
pub fn settle_order(
    state: &GameState,
    star: usize,
    row: usize,
    viewer: EmpireId,
    queued: &[Command],
) -> Option<Command> {
    if !state
        .fog
        .is_explored(viewer, moo3_core::StarId(star as u32))
    {
        return None;
    }
    let p = state.galaxy.systems.get(star)?.as_ref()?.planets.get(row)?;
    if moo3_sim::fog::view(p, viewer)
        .surface
        .and_then(|s| s.owner)
        .is_some()
        || settling(state, star, p.orbit, viewer, queued)
    {
        return None;
    }
    let busy = |id: moo3_core::TaskForceId| {
        queued
            .iter()
            .any(|c| matches!(c, Command::Colonize { task_force, .. } if *task_force == id))
    };
    let tf = state.fleets.task_forces.iter().find(|t| {
        t.owner == viewer
            && t.active()
            && t.mission == moo3_sim::fleet::COLONY_TASK_FORCE
            && t.star.0 as usize == star
            && t.travel.is_none()
            && t.colonize.is_none()
            && !busy(t.id)
    });
    let star = moo3_core::StarId(star as u32);
    if let Some(tf) = tf {
        return Some(Command::Colonize {
            task_force: tf.id,
            star,
            orbit: p.orbit,
        });
    }
    let designs = &state.empire(viewer)?.designs;
    moo3_sim::fleet::free_system_settlers(&state.fleets, viewer, designs, star)
        .into_iter()
        .find(|id| {
            !queued
                .iter()
                .any(|c| matches!(c, Command::SettleInSystem { ship, .. } if ship == id))
        })
        .map(|ship| Command::SettleInSystem {
            ship,
            orbit: Some(p.orbit),
        })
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

/// The order a click on line `row` of the system panel's list gives on a
/// planet of an empire `viewer` is at war with, through a task force of
/// theirs waiting at the star. A left click lands the troops of the first
/// that carries some and has no attack to make yet. A right click has the
/// first armed one with none bombard the planet at full strength; once all have
/// one, the first that can destroys the planet instead. The original asks
/// on its space combat screen, which is not ported.
pub fn attack_order(
    state: &GameState,
    star: usize,
    row: usize,
    viewer: EmpireId,
    queued: &[Command],
    right: bool,
) -> Option<Command> {
    let p = state.galaxy.systems.get(star)?.as_ref()?.planets.get(row)?;
    let owner = moo3_sim::fog::view(p, viewer).surface?.owner?;
    let war = state
        .diplomacy
        .relation(viewer, owner)
        .is_some_and(|r| r.stance == moo3_sim::diplomacy::Stance::War);
    if !war {
        return None;
    }
    let (star, orbit) = (moo3_core::StarId(star as u32), p.orbit);
    let mut here = state
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.owner == viewer && t.active() && t.star == star && t.travel.is_none());
    let order = |id| {
        let mut all = queued.iter().rev();
        all.find(|c| attack_of(c).is_some_and(|a| a.0 == id))
    };
    if !right {
        let tf = here.find(|t| !t.troops.is_empty() && order(t.id).is_none())?;
        return Some(Command::LandTroops {
            task_force: tf.id,
            star,
            orbit,
        });
    }
    let armed = |t: &moo3_sim::fleet::TaskForce| {
        moo3_sim::ground::bombard_power(state, t) > moo3_core::Fixed::ZERO
    };
    let free = here.clone().find(|t| order(t.id).is_none() && armed(t));
    if let Some(tf) = free {
        return Some(Command::Bombard {
            task_force: tf.id,
            star,
            orbit,
            level: moo3_sim::ground::FULL_BOMBARDMENT,
        });
    }
    let destroys = |c: Option<&Command>| matches!(c, Some(Command::DestroyPlanet { .. }));
    let tf =
        here.find(|t| moo3_sim::destroy::carries_destroyer(state, t) && !destroys(order(t.id)))?;
    Some(Command::DestroyPlanet {
        task_force: tf.id,
        star,
        orbit,
    })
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

/// The order a right click on line `row` of the system panel's list
/// gives: make `viewer`'s own planet there a migration target, or stop
/// (order 36). The original has a Set Migration button for it, made at
/// run time (`SetMigrB`, `0x58ad41`), which like this does nothing,
/// either way, on a planet three quarters full.
pub fn migration_order(
    state: &GameState,
    star: usize,
    row: usize,
    viewer: EmpireId,
    queued: &[Command],
) -> Option<Command> {
    let p = state.galaxy.systems.get(star)?.as_ref()?.planets.get(row)?;
    let star_id = moo3_core::StarId(star as u32);
    state
        .may_target(star_id, p.orbit, viewer)
        .then(|| Command::SetMigrationTarget {
            star: star_id,
            orbit: p.orbit,
            on: !migration_target(p, star, viewer, queued),
        })
}

/// What marks a planet's line as a migration target.
const TARGET_MARK: &str = " <";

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

pub fn system_content(
    state: &GameState,
    star: usize,
    viewer: Option<EmpireId>,
    queued: &[Command],
) -> ScreenContent {
    let mut view = View::default();
    let name = state.galaxy.names.get(star).cloned().unwrap_or_default();
    view.texts.insert("Top".into(), name);
    // The title's second line (`StarTypT`) is the star's class, as
    // `0x490220` writes it.
    let class = state
        .galaxy
        .systems
        .get(star)
        .and_then(|s| s.as_ref())
        .map(|s| star_class(&s.star))
        .unwrap_or_default();
    view.texts.insert("Top#2".into(), class);
    let mut list = Table::new("SInfoRct", &[0, 720], &["SYSTEM", ""]);
    // The empires there (`SectorLevel_CivForcesInfo_Template`) come first;
    // the planets and task forces, the port's own, under them.
    list.gap = (system_civs(state, star, viewer).len() as f32 * CIV_LINE) as u16;
    let explored = viewer.is_none_or(|v| state.fog.is_explored(v, moo3_core::StarId(star as u32)));
    let system = state.galaxy.systems.get(star).and_then(|s| s.as_ref());
    if let (true, Some(system)) = (explored, system) {
        for (i, p) in system.planets.iter().enumerate() {
            let seen = match viewer {
                Some(v) => moo3_sim::fog::view(p, v).surface.and_then(|s| s.owner),
                None => p.owner,
            };
            let mut owner = seen
                .and_then(|e| state.empires.get(e.0 as usize))
                .map(|e| e.name.chars().take(3).collect::<String>())
                .unwrap_or_default();
            if let (None, Some(v)) = (seen, viewer) {
                if settling(state, star, p.orbit, v, queued) {
                    owner = "Settling".into();
                }
            }
            if let Some(word) = attack_shown(star, p.orbit, queued) {
                owner = word.into();
            } else if viewer.is_some_and(|v| {
                crate::ground_window::battle(state, star, p.orbit, v, queued).is_some()
            }) {
                owner = "Battle".into();
            }
            let mut name = roman(i as u32 + 1);
            if viewer.is_some_and(|v| p.owner == Some(v) && migration_target(p, star, v, queued)) {
                name.push_str(TARGET_MARK);
            }
            list.rows.push(vec![name, owner]);
        }
    }
    if let Some(v) = viewer {
        for tf in state.fleets.task_forces.iter().filter(|t| {
            t.owner == v && t.active() && t.star.0 as usize == star && t.travel.is_none()
        }) {
            list.rows
                .push(vec![tf.name.clone(), tf.rings.len().to_string()]);
        }
        // New ships wait here until DEPLOY TASK FORCE puts them in one.
        let free = free_ships(state, star, v, queued).len();
        if free > 0 {
            list.rows.push(vec!["Free ships".into(), free.to_string()]);
        }
    }
    ScreenContent {
        view,
        tables: vec![list],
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
    let code = format!("{} {}", info.spectral, info.luminosity_class);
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
}

/// How far apart the empires' lines are: the template's 32 and 2 more.
pub const CIV_LINE: f32 = 34.0;

/// The empires the viewer sees at `star`, the most planets first: those
/// holding a planet the viewer knows of there, and those with ships there
/// while the viewer can see them.
pub fn system_civs(state: &GameState, star: usize, viewer: Option<EmpireId>) -> Vec<CivLine> {
    let star_id = moo3_core::StarId(star as u32);
    let explored = viewer.is_none_or(|v| state.fog.is_explored(v, star_id));
    let sees_ships = viewer.is_none_or(|v| crate::scene::in_sight(state, v, star_id));
    let mut out: Vec<CivLine> = Vec::new();
    let line = |out: &mut Vec<CivLine>, e: EmpireId| -> Option<usize> {
        if let Some(i) = out.iter().position(|l| l.owner == e) {
            return Some(i);
        }
        let empire = state.empire(e)?;
        out.push(CivLine {
            owner: e,
            name: empire.name.clone(),
            flag: empire.flag,
            colour: empire.colour,
            colonies: 0,
            outposts: 0,
            ships: 0,
        });
        Some(out.len() - 1)
    };
    let system = state.galaxy.systems.get(star).and_then(|s| s.as_ref());
    if let (true, Some(system)) = (explored, system) {
        for p in &system.planets {
            let owner = match viewer {
                Some(v) => moo3_sim::fog::view(p, v).surface.and_then(|s| s.owner),
                None => p.owner,
            };
            let Some(i) = owner.and_then(|o| line(&mut out, o)) else {
                continue;
            };
            if p.outpost.is_some() {
                out[i].outposts += 1;
            } else {
                out[i].colonies += 1;
            }
        }
    }
    if sees_ships {
        for s in state
            .fleets
            .ships
            .iter()
            .filter(|s| !s.gone && s.star == star_id)
        {
            let moving = s.task_force.is_some_and(|t| {
                state
                    .fleets
                    .task_forces
                    .iter()
                    .any(|f| f.id == t && f.travel.is_some())
            });
            if moving {
                continue;
            }
            if let Some(i) = line(&mut out, s.owner) {
                out[i].ships += 1;
            }
        }
    }
    out.sort_by_key(|l| std::cmp::Reverse(l.colonies + l.outposts));
    out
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
/// each planet's rounded (`0x450220` rounds each planet's ledger field,
/// `0x6f3b50`, and sums them).
pub fn production(state: &GameState, empire: EmpireId) -> [i64; 3] {
    let mut sum = [0i64; 3];
    for e in owned_ledgers(state, empire) {
        sum[0] += e.bio.round();
        sum[1] += e.minerals.round();
        sum[2] += e.industry.round();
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

/// The space combat results (`combatResults`): one entry (`resEntry`, 745
/// by 90 at 21, 292 in its layout) a battle, stacked from `COMBAT_TOP`.
pub const COMBAT_RESULTS: &str = "combatResults";
pub const COMBAT_ENTRY: &str = "resEntry";
pub const COMBAT_ENTRY_AT: [f32; 2] = [21.0, 292.0];
pub const COMBAT_ENTRY_SIZE: [f32; 2] = [745.0, 90.0];
pub const COMBAT_TOP: f32 = 60.0;
pub const COMBAT_STEP: f32 = 95.0;
/// As many entries as fit above the bottom buttons.
pub const COMBAT_SHOWN: usize = 5;

/// Which of `shown` entries a layout point is on.
pub fn combat_entry(at: [f32; 2], shown: usize) -> Option<usize> {
    let [x, y] = [at[0] - COMBAT_ENTRY_AT[0], at[1] - COMBAT_TOP];
    if !(0.0..COMBAT_ENTRY_SIZE[0]).contains(&x) || y < 0.0 {
        return None;
    }
    let i = (y / COMBAT_STEP) as usize;
    let on = y - i as f32 * COMBAT_STEP < COMBAT_ENTRY_SIZE[1];
    (on && i < shown.min(COMBAT_SHOWN)).then_some(i)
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

/// One battle's results entry, seen by the side listed first: the
/// system, each side's empire, ships, hull points (the port's measure of
/// strength), losses and planets, and victory, defeat or a draw.
pub fn combat_result_content(
    state: &GameState,
    b: &moo3_sim::battle::BattleRecord,
) -> ScreenContent {
    let mut c = ScreenContent::default();
    let name = |id: EmpireId| state.empire(id).map(|e| e.name.clone()).unwrap_or_default();
    let star = state
        .galaxy
        .names
        .get(b.star.0 as usize)
        .cloned()
        .unwrap_or_else(|| format!("Star {}", b.star.0));
    let t = &mut c.view.texts;
    t.insert("SysNameR/@0,5".into(), star);
    t.insert("FriendsR/@169,7".into(), b.hull[0].to_string());
    t.insert("HostileR/@173,7".into(), b.hull[1].to_string());
    t.insert("AllysBkg/@21,1".into(), String::new());
    // The port's labels run wider than the original's: move the numbers
    // clear of "Allied Strength:" and "Enemy Strength:".
    c.view.shift.insert("@169,7".into(), [14.0, 0.0]);
    c.view.shift.insert("@173,7".into(), [14.0, 0.0]);
    t.insert("AllysBkg/@156,1".into(), String::new());
    let (result, picture) = match b.winner {
        Some(w) if w == b.empires[0] => ("VICTORY", "pic_victorycircle"),
        Some(_) => ("DEFEAT", "pic_defeatcircle"),
        None => ("DRAW", "pic_drawcircle"),
    };
    t.insert("BitmapsR/@0,27".into(), result.into());
    c.view.pictures.insert("BitmapsR".into(), picture.into());
    for (side, rect) in [(0, "AllysRct"), (1, "HostlRct")] {
        let count = |n: u32, one: &str| match n {
            1 => format!("1 {one}"),
            n => format!("{n} {one}s"),
        };
        let mut table = Table::new(rect, &[0, 600], &["", ""]);
        let names: Vec<String> = std::iter::once(b.empires[side])
            .chain(b.allies[side].iter().map(|a| a.empire))
            .map(name)
            .collect();
        table.headings = vec![names.join(" + "), count(b.ships[side], "ship")];
        table.rows.push(vec![
            format!("{} lost", b.lost[side]),
            count(b.planets[side], "planet"),
        ]);
        c.tables.push(table);
    }
    c
}

/// The screen a network game shows while the other players finish their
/// turn (`Waiting.dat`), and its one text.
pub const WAITING: &str = "waiting";
pub const WAITING_TEXT: &str = "waiting/@164,138";
/// The combat scheduler's word while the battles the player is not in
/// resolve (`0x47f840`: `SCHWAIT0`; `SCHWAIT1` and `2` are for bombardments
/// and ground combat), shown in the same `waiting` panel.
pub const RESOLVING_SPACE: &str = "SCHWAIT0";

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

/// About how wide a digit of the top bar's credits is, in layout pixels.
const TOP_BAR_DIGIT: f32 = 6.5;

/// The cycle's net for the treasury: the ledger's income less its
/// expenses, as the finance screen's NET SURPLUS/DEFICIT.
pub fn balance_estimate(state: &GameState, empire: EmpireId) -> i64 {
    let (income, expenses) = ledger(state, empire);
    let total_in: i64 = income.iter().filter(|v| **v >= 0).sum();
    let total_out: i64 = expenses.iter().filter(|v| **v >= 0).sum();
    total_in - total_out
}

/// The main screen's texts for `player`'s empire (or, watching, the first
/// living one).
pub fn view(state: &GameState, player: Option<EmpireId>) -> View {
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
    let treasury = empire.treasury.to_string();
    // The estimate beside the treasury (`0x4516b0`: empire slot `0x468`,
    // the cycle's net, as `(+%balanceEst%)`, or `(%balanceEst%)` below 0):
    // the finance ledger's net, as the original's ledger shows it.
    let net = balance_estimate(state, empire.id);
    let est = if net < 0 {
        format!("({net})")
    } else {
        format!("(+{net})")
    };
    // The two sit in a row (`BudgDspR`), the estimate after the
    // treasury however wide it is (`0x450220` sets each one's width).
    let wider = (treasury.len() as f32 * TOP_BAR_DIGIT + 4.0 - 19.0).max(0.0);
    text("EmpBudgR", treasury);
    text("EmpCEstR", est);
    // Food and minerals are `%s / %s`, made and needed, red when short
    // (`FoodPrdT`, `MinrPrdT`).
    text("FoodPrdR", format!("{food} / {food_need}"));
    text("MinrPrdR", format!("{minerals} / {minerals_need}"));
    text("IndProdR", industry.to_string());
    text("RschPrdR", empire.research.to_string());
    // Production points: industry after inefficiency and overdriving
    // (planet slot `0x30c`, summed).
    text(
        "PPntPrdR",
        moo3_sim::spending::production_points(state, empire.id).to_string(),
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
        .map(|p| {
            p.body
                .regions
                .iter()
                .map(|r| r.unrest_state)
                .max()
                .unwrap_or(0)
        })
        .collect();
    let average = states.iter().map(|&u| usize::from(u)).sum::<usize>() / states.len().max(1);
    text("UnrstLvR", unrest_word(average));
    let icon = match average {
        1..=3 => "ico_plnts_unrest2",
        4 => "ico_plnts_revolt2",
        _ => "ico_plnts_stable2",
    };
    v.pictures.insert("UnrstLvR".into(), icon.into());
    v.placed.push("UnrstLvR".into());
    v.shift.insert("EmpCEstR".into(), [wider, 0.0]);
    // The treasury is green, red when in debt (`0x4516b0`); the estimate
    // keeps the layout's black.
    v.colours.insert(
        "EmpBudgR".into(),
        if empire.treasury < 0 {
            RED
        } else {
            [0, 251, 0]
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
    (
        "MainUI_ForeignOfficePanel_Frame",
        "ForeignOffice_screen_Matrix",
    ),
    (PLANETS_FRAME, "Planets_Screen"),
    ("MainUI_ShipDesignPanel_Frame", "ShipDesignScreen"),
    ("MainUI_VictoryPanel_Frame", "Victory_screen"),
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

/// What one ground unit of type `kind` costs the empire, as the order
/// prices it (`mBuildAU`); `None` when it cannot recruit them.
fn unit_cost(state: &GameState, e: &moo3_sim::Empire, kind: usize) -> Option<i64> {
    let rules = state.races.as_deref()?;
    if !moo3_sim::ground::knows_unit(&rules.research, &e.tech, kind) {
        return None;
    }
    let mods = rules
        .race_for(e.id, e.race)
        .map(|i| i.modifiers(&e.effects()))
        .unwrap_or_default();
    let tag = moo3_sim::modifiers::Tag::new("mBuildAU");
    moo3_sim::ground::recruit_order(&rules.research, kind, 1, mods.add(tag), mods.mul(tag))
        .map(|i| i.cost)
}

/// Everything a planet's build list offers, in list order: the designs,
/// then the ground units the empire can recruit.
pub fn build_picks(state: &GameState, e: &moo3_sim::Empire) -> Vec<BuildPick> {
    let mut out: Vec<BuildPick> = buildable_designs(e)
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

/// The designs a planet can build: the empire's, less deleted and
/// obsolete ones, by index.
pub fn buildable_designs(e: &moo3_sim::Empire) -> Vec<u16> {
    e.designs
        .iter()
        .enumerate()
        .filter(|(_, d)| !d.deleted && !d.obsolete)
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
    let unit = |k: usize| UNIT_NAMES.get(k).copied().unwrap_or("Unit").to_owned();
    let mut lines: Vec<String> = military_queue(planet, star, queued)
        .into_iter()
        .filter_map(|i| planet.ship_queue.get(i))
        .map(|i| {
            let what = match i.building {
                Some(b) => Names::get(&names.techs, &b.0.to_string()),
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
    for p in build_picks(state, e) {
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

/// How far one click moves a research slider.
pub const SLIDER_STEP: u8 = 5;

/// A school's slider as it will be after this turn's queued orders.
fn school_slider(queued: &[Command], school: &str, now: u8) -> u8 {
    queued
        .iter()
        .rev()
        .find_map(|c| match c {
            Command::SetSchoolSlider {
                school: s, slider, ..
            } if s == school => Some(*slider),
            _ => None,
        })
        .unwrap_or(now)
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

/// Where a screen layout goes: where it says, except that screens made at
/// the top-left corner go where the others start.
pub fn screen_origin(screen: &moo3_data::layout::Layout) -> [f32; 2] {
    let at_corner = screen
        .roots()
        .next()
        .and_then(|r| r.position())
        .is_some_and(|p| p == [0.0, 0.0]);
    if screen.name == "Sitrep_screen" {
        // Its root sits at the frame's left edge, under the top bar.
        [0.0, FRAME_ORIGIN[1]]
    } else if at_corner {
        SCREEN_ORIGIN
    } else {
        [0.0, 0.0]
    }
}

/// Where most screen layouts put their top-left corner (`PlanetsS`,
/// `BudgetSc`).
pub const SCREEN_ORIGIN: [f32; 2] = [7.0, 26.0];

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
        for (id, name) in self.techs.iter_mut() {
            let key = |m: &std::collections::BTreeMap<String, String>| {
                m.get(id).and_then(|k| strings.get(k))
            };
            if let Some(s) = key(&self.tech_codes).or_else(|| key(&self.tech_keys)) {
                *name = s.to_owned();
            }
        }
        for (id, key) in &self.tech_codes {
            let text = key
                .get(2..)
                .and_then(|rest| strings.get(&format!("TB{rest}")));
            if let Some(t) = text {
                self.tech_texts.insert(id.clone(), t.to_owned());
            }
        }
        self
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
        "BudgetScreen" => finance(state, e, names, &mut c),
        "ForeignOffice_screen_Matrix" => foreign_office(state, e.id, &mut c.view),
        "ShipDesignScreen" => c.tables.push(design_list(e)),
        "Victory_screen" => {
            let them = analysed_empire(state, e.id);
            victory_overview(state, e.id, them, &mut c.view);
        }
        PLANETS_SCREEN => {
            let (view, table, _) = planets_list(state, id, [0, 0], 0);
            c.view = view;
            c.tables.push(table);
        }
        "Technology_screen" => {
            // The original fills these templates once per school and item.
            c.view.hide = ["SchlFndR", "RschItmR", "UpPossb0", "UpPossb1", "UpPossb2"]
                .map(String::from)
                .to_vec();
            // The labels stay the layout's; the figures go in the box at
            // their right (`EUINRect` at 275, 0), as the original's. The
            // estimate for next turn (empire slot `0x340`) is not ported:
            // a dash.
            c.view
                .texts
                .insert("RPAvailR/EUINRect@275,0".into(), e.research.to_string());
            c.view
                .texts
                .insert("RPExpecR/EUINRect@275,0".into(), "-".into());
            let rules = state.races.as_ref().map(|r| &r.research);
            let mut schools =
                Table::new("SchoolsR", &[0, 330, 540], &["SCHOOL", "FUNDING", "POINTS"]);
            if let Some(rules) = rules {
                let lines = school_order(state)
                    .into_iter()
                    .filter_map(|k| Some((rules.schools.get(k)?, e.tech.schools.get(k)?)));
                for (rule, s) in lines {
                    let to = school_slider(queued, &rule.id, s.slider);
                    let funding = if to == s.slider {
                        format!("{}%", s.slider)
                    } else {
                        format!("{}% > {to}%", s.slider)
                    };
                    schools.rows.push(vec![
                        Names::get(&names.schools, &rule.id),
                        funding,
                        s.allocation.to_string(),
                    ]);
                    let set = |slider: u8| Command::SetSchoolSlider {
                        school: rule.id.clone(),
                        slider,
                        raw: false,
                    };
                    schools.clicks.push((
                        set(to.saturating_add(SLIDER_STEP).min(100)),
                        set(to.saturating_sub(SLIDER_STEP)),
                    ));
                }
            }
            c.tables.push(schools);
            c.tables.push(research_items(state, e, names, queued));
        }
        _ => {}
    }
    c
}

/// Where an open screen's frame goes: the map's rect (`StarDspR`).
pub const FRAME_ORIGIN: [f32; 2] = [2.0, 22.0];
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

/// The `UNRST` list's word for an unrest state (`wsEnumsPlanetary`:
/// Content, Unrest Level 1 to 3, Revolt, Subjugated).
fn unrest_word(state: usize) -> String {
    [
        "Content",
        "Unrest Level 1",
        "Unrest Level 2",
        "Unrest Level 3",
        "Revolt",
        "Subjugated",
    ]
    .get(state)
    .copied()
    .unwrap_or("Subjugated")
    .to_owned()
}

fn unrest_name(state: u8) -> &'static str {
    match state {
        0 => "Content",
        1..=3 => "Unrest",
        4 => "Revolt",
        _ => "Subjugated",
    }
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

/// Panels of the planet screen the port does not fill yet, and the mask
/// over its buttons.
const PLANET_INFO_HIDDEN: [&str; 6] = [
    "DEACnTmp", "PlntEnvr", "PStrcDst", "PlntImgR", "RnmePltR", "BtnMaskR",
];

/// The tax spinner's arrows in the ECONOMICS panels (`PVAdjTax`, steps of
/// 1 and -1 at `0x577010`), the highest rate they reach (`0x910370`,
/// 45%) and the step, in thousandths.
pub const TAX_UP: &str = "AdjTaxUp";
pub const TAX_DOWN: &str = "AdjTaxDw";
pub const TAX_MOST: u16 = 450;
pub const TAX_STEP: u16 = 10;
/// The Planet Econ AI check box (`BuildAIR`): the planet's viceroy.
pub const ECON_AI: &str = "BuildAIR";

/// A planet's tax rate in thousandths, with the player's orders this turn.
pub fn planet_tax(p: &moo3_sim::system::Planet, star: usize, queued: &[Command]) -> u16 {
    queued
        .iter()
        .rev()
        .find_map(|c| match c {
            Command::SetPlanetTax {
                star: s,
                orbit,
                rate,
            } if s.0 as usize == star && *orbit == p.orbit => Some(*rate),
            _ => None,
        })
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
/// down, between none and 45%, as the original's spinner steps its
/// figure (a rate above 45% goes to 45% on either arrow's way up).
pub fn tax_order(
    state: &GameState,
    (star, orbit): (usize, u8),
    up: bool,
    queued: &[Command],
) -> Option<Command> {
    let p = planet_at(state, star, orbit)?;
    let now = planet_tax(p, star, queued);
    let rate = if up {
        now.saturating_add(TAX_STEP).min(TAX_MOST)
    } else {
        now.saturating_sub(TAX_STEP).min(TAX_MOST)
    };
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

/// The planet screen's larger MILITARY INFO panel: its heading in the
/// small panel (`ToMlInf2`) swaps it in, its own heading swaps it back.
/// The panel (`Military_info_panel2`, which places itself) holds the
/// military information (`Military_Info`) on its background, and the
/// PLANETARY FORCES box holds the ground forces list
/// (`Planet_GroundForces_Panel`).
pub const MILITARY_OPEN: &str = "ToMlInf2";
pub const MILITARY_CLOSE: &str = "ActivBtn";
pub const MILITARY_PANEL: &str = "Military_info_panel2";
pub const MILITARY_BACKGROUND: &str = "Military_Info_background";
pub const MILITARY_INFO: &str = "Military_Info";
pub const GROUND_FORCES_PANEL: &str = "Planet_GroundForces_Panel";
pub const GROUND_FORCES_AT: &str = "PlntFrcR";
pub const GROUND_FORCES_LIST: &str = "ArmyFRct";
pub const DISBAND_SELECTED: &str = "DsbndSlR";
/// What the military panel covers of the planet screen.
pub const MILITARY_COVERS: [&str; 4] = ["PlntEcon", "PlntStat", "PlntImgR", "PlntMtry"];

/// A ground force's size in the game's words (division, corps, army).
fn force_size(names: &Names, kind: u8) -> String {
    let (key, plain) = match kind {
        1 => ("GCSzCorp", "Corps"),
        2 => ("GCSzArmy", "Army"),
        _ => ("GCSzDvsn", "Division"),
    };
    names.strings.get(key).unwrap_or(plain).trim().to_owned()
}

/// The planet's military information and ground forces list: the
/// viewer's forces first (each with its place in the planet's list, for
/// [`Command::BreakUpForce`]), then a line for ENEMY FORCES and the forces
/// of others. `pick` is the picked line; forces already marked to break
/// up say so.
pub fn military_content(
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    star: usize,
    orbit: u8,
    pick: Option<usize>,
    queued: &[Command],
) -> Option<(ScreenContent, ScreenContent, Vec<Option<u16>>)> {
    let me = shown_empire(state, player)?;
    let p = planet_at(state, star, orbit)?;
    let mut info = ScreenContent::default();
    let mine: Vec<(usize, &moo3_sim::ground::GroundForce)> = p
        .troops
        .iter()
        .enumerate()
        .filter(|(_, f)| f.empire == me)
        .collect();
    let units: usize = mine.iter().map(|(_, f)| f.units.len()).sum();
    info.view
        .texts
        .insert("ArmyStrR/EUINRect@102,0".into(), units.to_string());
    info.view.hide.push("PlBseLst".into());
    let marked = |i: usize| {
        queued.iter().any(|c| {
            matches!(c, Command::BreakUpForce { star: s, orbit: o, force }
                if s.0 as usize == star && *o == orbit && usize::from(*force) == i)
        })
    };
    let mut forces = ScreenContent::default();
    let mut t = Table::new(GROUND_FORCES_LIST, &[0, 600], &["FORCE", "UNITS"]);
    let mut lines = Vec::new();
    for (i, f) in &mine {
        let mut name = force_size(names, f.kind);
        if f.breaking || marked(*i) {
            name.push_str(" (breaking up)");
        }
        t.rows.push(vec![name, f.units.len().to_string()]);
        lines.push(u16::try_from(*i).ok());
    }
    let theirs: Vec<_> = p.troops.iter().filter(|f| f.empire != me).collect();
    if !theirs.is_empty() {
        t.rows.push(vec!["ENEMY FORCES".into(), String::new()]);
        lines.push(None);
    }
    for f in theirs {
        let who = state
            .empire(f.empire)
            .map(|e| e.name.clone())
            .unwrap_or_default();
        t.rows.push(vec![
            format!("{} {}", who, force_size(names, f.kind)),
            f.units.len().to_string(),
        ]);
        lines.push(None);
    }
    forces.tables.push(t);
    let v = &mut forces.view;
    v.hide
        .extend(["ArmyFLst", "GrdInfoR", "MreGFDtR", "GFrcIcnR"].map(String::from));
    let own_pick = pick.and_then(|r| lines.get(r).copied().flatten());
    if own_pick.is_none() {
        v.hide.push(DISBAND_SELECTED.into());
    }
    Some((info, forces, lines))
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
    let (index, p) = system
        .planets
        .iter()
        .enumerate()
        .find(|(_, p)| p.orbit == orbit && p.owner == Some(me))?;
    let mut c = ScreenContent::default();
    c.view.hide = PLANET_INFO_HIDDEN.map(String::from).to_vec();
    // The planet's name is the panel's title, above its lines.
    c.view.top.push("PlntStat".into());
    let t = &mut c.view.texts;
    t.insert("PlntStat".into(), planet_name(state, star, index));
    let owner = state.empire(me).map(|e| e.name.clone()).unwrap_or_default();
    t.insert("CtrldByR#2".into(), owner);
    let b = &p.body;
    // Regions over size, as the original writes it (6 / 3).
    t.insert(
        "NumRegnR#2".into(),
        format!("{} / {}", b.regions.len(), b.size),
    );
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
    let most = rules.zip(info).map_or(0.0, |(r, i)| {
        i.limit(&r.population, p).to_f64() * b.regions.len() as f64
    });
    t.insert(
        "PopulatR#2".into(),
        format!("{} / {}", people.round() as i64, most.round() as i64),
    );
    // The planet's two classifications (`PLCLS`), in their drop-downs.
    for (rect, class) in ["PlClsD1R", "PlClsD2R"].iter().zip(p.standing.classes) {
        let name = names
            .strings
            .list("PLCLS")
            .and_then(|l| l.get(usize::from(class)))
            .cloned()
            .unwrap_or_default();
        t.insert((*rect).into(), name);
    }
    // Fertility for the viewer's race, shipyard capacity and specials as
    // the system panel's SURVEY words them (`0x572b30`).
    let class = rules
        .zip(info.as_ref())
        .map(|(r, i)| moo3_sim::population::climate_class(&r.population, b, i.habitability));
    let fertility = rules
        .zip(class)
        .and_then(|(r, cl)| crate::system_screen::fertility_word(r, p, cl, names));
    t.insert("AvgFertR#2".into(), fertility.unwrap_or_else(|| "-".into()));
    if let (Some(r), Some(i)) = (rules, info.as_ref()) {
        let colour = crate::system_screen::gravity_colour(r, b.gravity, i.gravity);
        c.view.colours.insert("GravityR#2".into(), colour);
    }
    let t = &mut c.view.texts;
    t.insert(
        "SYrdCapR#2".into(),
        crate::system_screen::shipyard_word(state, Some(me), names),
    );
    t.insert(
        "SpecialR#2".into(),
        crate::system_screen::specials(p, names),
    );
    let e = &p.economy;
    let n = |f: moo3_core::Fixed| (f.to_f64() as i64).to_string();
    let produced = "@121,0";
    let need = "@189,0";
    t.insert(format!("FoodProR/EUINRect{produced}"), n(e.bio));
    t.insert(format!("FoodProR/EUINRect{need}"), n(e.bio_food_needed));
    // Food made shows green when it is more than the need (cthis's
    // screenshot of the original: 30 against 11).
    if e.bio > e.bio_food_needed {
        c.view
            .colours
            .insert(format!("FoodProR/EUINRect{produced}"), [0, 251, 0]);
    }
    let t = &mut c.view.texts;
    t.insert(format!("MnrlProR/EUINRect{produced}"), n(e.minerals));
    t.insert(
        format!("MnrlProR/EUINRect{need}"),
        n(e.mineral_food_needed + e.industry_minerals_wanted),
    );
    t.insert(format!("CmntProR/EUINRect{produced}"), n(e.industry));
    // Production points: what this turn's building buys from the
    // industry (slot 195); test tubes the ledger's research (slot 182);
    // research points what the research share buys (slot 204).
    let (_, points) = moo3_sim::spending::planet_spending(state, p);
    t.insert(format!("ProdPtsR/EUINRect{produced}"), points.to_string());
    t.insert(format!("TestTbsR/EUINRect{produced}"), n(e.research));
    t.insert(
        format!("RsrcPtsR/EUINRect{produced}"),
        p.budget.research_points.to_string(),
    );
    // DEA employment: the employed over the jobs (slots 134 and 135);
    // productivity the colony factor (slot 136) as a percentage.
    if let Some(r) = rules {
        let (people, jobs, _) = moo3_sim::economy::planet_staffing(&r.dea, &r.research, p);
        t.insert(
            "DEAEmplR/EUINRect@190,0".into(),
            format!(
                "{} / {}",
                e.employed.to_f64().round() as i64,
                jobs.to_f64().round() as i64
            ),
        );
        let factor = moo3_sim::economy::colony_factor(people, e.employed, e.idle);
        t.insert(
            "PopProdR/EUINRect@190,0".into(),
            format!("{:.0}%", factor.to_f64() * 100.0),
        );
    } else {
        for k in ["DEAEmplR", "PopProdR"] {
            t.insert(format!("{k}/EUINRect@190,0"), "-".into());
        }
    }
    let worst = b.regions.iter().map(|r| r.unrest_state).max().unwrap_or(0);
    t.insert("UnrstLvR/EUINRect@190,0".into(), unrest_name(worst).into());
    // Its picture by the worst state, as the top bar's (`0x8f8da0`):
    // the layout's `ico_plnts_revolt2` only for a revolt.
    let icon = match worst {
        0 | 5.. => "ico_plnts_stable2",
        1..=3 => "ico_plnts_unrest2",
        _ => "ico_plnts_revolt2",
    };
    c.view.pictures.insert("UrstIcon".into(), icon.into());
    planet_economics(state, p, star, queued, names, &mut c);
    Some(c)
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

/// What a planet's REVENUE box shows.
pub fn revenue(state: &GameState, p: &moo3_sim::system::Planet) -> Revenue {
    let (expenses, _) = moo3_sim::spending::planet_spending(state, p);
    Revenue {
        gdp: p.economy.gross_product,
        tax: p.budget.income,
        trade: p.economy.trade,
        grants: p.budget.granted,
        expenses,
        start: p.budget.balance,
    }
}

/// The ECONOMICS panel: last turn's revenue and the planet's bank, and
/// its economy areas, built and in its improvement queue.
fn planet_economics(
    state: &GameState,
    p: &moo3_sim::system::Planet,
    star: usize,
    queued: &[Command],
    names: &Names,
    c: &mut ScreenContent,
) {
    let t = &mut c.view.texts;
    // Amounts in AU, as the original writes them (2743 AU).
    let money = |n: i64| format!("{n} AU");
    let r = revenue(state, p);
    t.insert("RevnuRct/@101,22".into(), money(r.gdp));
    let rate = (planet_tax(p, star, queued) + 5) / 10;
    t.insert("RevnuRct/EUINRect@116,36".into(), format!("{rate}%"));
    t.insert("RevnuRct/@101,53".into(), money(r.tax));
    t.insert("RevnuRct/@101,65".into(), money(r.trade));
    t.insert("RevnuRct/@101,78".into(), money(r.grants));
    t.insert("RevnuRct/@101,98".into(), money(r.income()));
    t.insert("RevnuRct/@118,117".into(), money(r.expenses.total()));
    t.insert("RevnuRct/@125,140".into(), money(r.start));
    t.insert("RevnuRct/@125,154".into(), money(r.end()));
    let kind = |code: u8| {
        names
            .area_kinds
            .get(usize::from(code))
            .cloned()
            .unwrap_or_else(|| format!("Area {code}"))
    };
    let mut built = [0usize; 9];
    for r in &p.body.regions {
        for a in r.areas.0.iter().flatten() {
            built[usize::from(a.code())] += 1;
        }
    }
    let mut have = Table::new("DEAsBltR", &[0, 780], &["BUILT", ""]);
    for (code, n) in built.iter().enumerate().filter(|(_, n)| **n > 0) {
        have.rows.push(vec![kind(code as u8), n.to_string()]);
    }
    let mut planned = Table::new("DEAsPrgR", &[0], &["PLANNED"]);
    for i in p.improvement_queue.iter().filter(|i| i.building.is_none()) {
        planned
            .rows
            .push(vec![kind(u8::try_from(i.design).unwrap_or(0))]);
    }
    c.tables.push(have);
    c.tables.push(planned);
    c.view
        .checks
        .insert(ECON_AI.into(), viceroy_on(p, star, queued));
}

/// The planet screen's larger ECONOMICS panel (`Planet_economics_2`),
/// which its ECONOMICS heading (`ToPF2Btn`) swaps in for the small one and
/// its own (`ToPF1Btn`) swaps back. It places itself on the screen.
pub const ECONOMICS_PANEL: &str = "Planet_economics_2";
pub const ECONOMICS_OPEN: &str = "ToPF2Btn";
pub const ECONOMICS_CLOSE: &str = "ToPF1Btn";
/// What the larger panel covers on the planet screen.
pub const ECONOMICS_COVERS: [&str; 3] = ["PlntEcon", "PlntStat", "PlntImgR"];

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

/// A slider's arrows step its share by this many thousandths.
pub const FUNDING_STEP: u16 = 50;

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
            } if s.0 as usize == star && *orbit == p.orbit && usize::from(*k) == category => {
                Some(*share)
            }
            _ => None,
        })
        .unwrap_or_else(|| p.budget.shares.get(category).copied().unwrap_or(0))
}

/// What the larger ECONOMICS panel shows for the viewer's planet: last
/// turn's revenue and costs, its bank, and its funding shares. The
/// sliders' thumbs are hidden (they share one name); each share is
/// written out, and the arrows beside a slider step it.
pub fn economics_content(
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    star: usize,
    orbit: u8,
    queued: &[Command],
) -> Option<ScreenContent> {
    let me = shown_empire(state, player)?;
    let p = planet_at(state, star, orbit).filter(|p| p.owner == Some(me))?;
    let mut c = ScreenContent::default();
    // Its income sources, as the small panel lists them.
    planet_economics(state, p, star, queued, names, &mut c);
    c.view.texts.clear();
    // The port draws no build queue pictures here (the planet's queues
    // are on its own screen).
    c.view.hide = ["Thumb", "DEADestR", "DntMiltR", "DntPlntR"]
        .into_iter()
        .chain(["DntEconR", "DntEnvrR", "DntRschR", "MltTurnR", "PltTurnR"])
        .chain(["MiltBldQ", "PlntBldQ", "DEACnTmp"])
        .map(String::from)
        .collect();
    let t = &mut c.view.texts;
    let money = |n: i64| n.to_string();
    let r = revenue(state, p);
    let x = r.expenses;
    let revenue = [
        ("@17,25#2", money(r.gdp)),
        ("@17,39#2", money(r.tax)),
        ("@17,53#2", money(r.trade)),
        ("@17,67#2", money(r.grants)),
        ("@39,86#2", money(r.income())),
        ("@17,108#2", money(x.production)),
        ("@17,122#2", money(x.maintenance)),
        ("@17,136#2", money(x.pollution)),
        ("@17,150#2", money(x.gift)),
        ("@39,171#2", money(x.total())),
        ("@16,194#2", money(r.start)),
        ("@16,210#2", money(r.end())),
    ];
    for (k, v) in revenue {
        t.insert(format!("RevnuRct/{k}"), v);
    }
    let rate = (planet_tax(p, star, queued) + 5) / 10;
    t.insert("Outline/EUINRect@16,0".into(), format!("{rate}%"));
    let words = [
        "Normal Economic Development:",
        "Terraforming:",
        "Research Development:",
    ];
    for (k, (_, category, at)) in FUNDING.iter().enumerate() {
        let share = spending_share(p, star, *category, queued);
        let pct = format!("{}%", (u32::from(share) + 5) / 10);
        let text = match words.get(k) {
            Some(w) => format!("{w} {pct}"),
            None => pct,
        };
        t.insert((*at).into(), text);
    }
    Some(c)
}

/// The order a click on one of a funding slider's arrows gives: `up` for
/// the right one.
pub fn funding_order(
    state: &GameState,
    (star, orbit): (usize, u8),
    slider: usize,
    up: bool,
    queued: &[Command],
) -> Option<Command> {
    let p = planet_at(state, star, orbit)?;
    let (_, category, _) = FUNDING.get(slider)?;
    let now = spending_share(p, star, *category, queued);
    let share = if up {
        now.saturating_add(FUNDING_STEP).min(1000)
    } else {
        now.saturating_sub(FUNDING_STEP)
    };
    let at = moo3_core::StarId(u32::try_from(star).ok()?);
    let category = u8::try_from(*category).ok()?;
    (share != now).then_some(Command::SetSpendingShare {
        star: at,
        orbit,
        category,
        share,
    })
}

/// The foreign office screen, its DIPLOMACY and FOREIGN MATRIX tabs (the
/// original's `SMRTAPTR` targets; the first holds the in-box panel),
/// where the tab's panel goes and the matrix it replaces, and the
/// in-box's parts.
pub const FOREIGN_OFFICE: &str = "ForeignOffice_screen_Matrix";
pub const DIPLOMACY_TAB: &str = "FO_Diplomacy_panel";
pub const MATRIX_TAB: &str = "FO_Foreign_Matrix_panel";
pub const DIPLOMACY_PANEL: &str = "FO_Diplomacy_MsgInbox_panel";
pub const FOREIGN_PANEL_AT: &str = "FODstRct";
pub const FOREIGN_MATRIX: &str = "ForMaRct";
pub const DIPLOMACY_LIST: &str = "DipEmpsR";
pub const NEW_EXCHANGE: &str = "InitXchR";
pub const VIEW_INCOMING: &str = "ViewIncR";

/// What the in-box lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiplomacyView {
    /// The empires the player is in contact with.
    #[default]
    Empires,
    /// The messages the picked empire sent, read this turn.
    Incoming,
    /// The messages the player can send it.
    Compose,
    /// What the player can give it or ask it for, and the offer being put
    /// together.
    Offer,
}

/// The offer the player is putting together on the DIPLOMACY tab.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    /// The order that would send it: a [`Command::SendOffer`] or a
    /// [`Command::CounterMessage`].
    pub order: Option<Command>,
    /// Which page of the goods is shown.
    pub page: usize,
    /// The turn it belongs to, as a counter-offer answers a message read
    /// that turn.
    pub turn: u32,
}

/// Goods on one page of the list of offers: `DipEmpsR` is 297 high, 15
/// rows and the headings, and the offer so far and the next page take one
/// each.
const GOODS_PAGE: usize = 13;

/// The goods of a draft, given and asked for, and the message it is a
/// counter-offer to.
fn draft_goods(order: Option<&Command>) -> ([Vec<Goods>; 2], Option<u32>) {
    match order {
        Some(Command::SendOffer { gives, asks, .. }) => ([gives.clone(), asks.clone()], None),
        Some(Command::CounterMessage { index, asks, .. }) => {
            ([Vec::new(), asks.clone()], Some(*index))
        }
        _ => Default::default(),
    }
}

/// The order that sends those goods: a gift, a demand, an exchange, or the
/// counter-offer to a message.
fn draft_order(to: EmpireId, [gives, asks]: [Vec<Goods>; 2], counter: Option<u32>) -> Command {
    use moo3_sim::diplomacy::{DEMAND, EXCHANGE, GIFT};
    if let Some(index) = counter {
        return Command::CounterMessage {
            to,
            index,
            emphasis: STATE,
            asks,
        };
    }
    let kind = match (gives.is_empty(), asks.is_empty()) {
        (false, true) => GIFT,
        (true, _) => DEMAND,
        _ => EXCHANGE,
    };
    Command::SendOffer {
        to,
        kind,
        emphasis: STATE,
        gives,
        asks,
    }
}

/// What `me` can offer `them`: the offer so far, which a click sends and a
/// right click drops, then a page of goods. A click on one sends it by
/// itself; a right click puts it in the offer or takes it out. A
/// counter-offer only asks. The last row turns the page.
fn offer_table(
    state: &GameState,
    (me, them): (EmpireId, EmpireId),
    queued: &[Command],
    draft: &Draft,
    goods_name: &dyn Fn(Goods) -> String,
) -> Table {
    let heading = "CLICK: SEND    RIGHT CLICK: ADD TO YOUR OFFER";
    let mut table = Table::new(DIPLOMACY_LIST, &[0, 800], &[heading, ""]);
    let (chosen, counter) = draft_goods(draft.order.as_ref());
    let sent = |order: &Command| {
        if queued.contains(order) {
            "Sent".to_string()
        } else {
            String::new()
        }
    };
    if chosen.iter().any(|l| !l.is_empty()) {
        let mut parts = Vec::new();
        for (word, list) in ["gives", "asks"].into_iter().zip(&chosen) {
            let all: Vec<String> = list.iter().map(|&g| goods_name(g)).collect();
            if !all.is_empty() {
                parts.push(format!("{word} {}", all.join(", ")));
            }
        }
        let what = match counter {
            Some(_) => "Counter-offer",
            None => "Your offer",
        };
        let order = draft_order(them, chosen.clone(), counter);
        let state = match sent(&order) {
            s if s.is_empty() => "Click to send".into(),
            s => s,
        };
        table
            .rows
            .push(vec![format!("{what}: {}", parts.join(", ")), state]);
        table
            .clicks
            .push((order, draft_order(them, Default::default(), counter)));
    }
    // Of the other empire's planets, those the player has seen.
    let seen = |goods: Goods| match goods {
        Goods::Tech(_) | Goods::Promise { .. } => true,
        Goods::Planet { star, orbit } => {
            let systems = &state.galaxy.systems;
            let system = systems.get(star.0 as usize).and_then(Option::as_ref);
            system.is_some_and(|s| {
                s.planets.iter().any(|p| {
                    p.orbit == orbit && moo3_sim::fog::scan(p, me) >= moo3_sim::fog::Scan::Surface
                })
            })
        }
    };
    let sides: &[_] = if counter.is_some() {
        &[("Ask for", 1, them, me, them)]
    } else {
        &[("Give", 0, me, them, me), ("Demand", 1, them, me, me)]
    };
    let mut goods = Vec::new();
    for &(word, side, giver, taker, sender) in sides {
        let all = moo3_sim::exchange::all_goods(state, giver, taker, sender);
        let all = all.into_iter().map(|e| e.0.goods).filter(|&g| seen(g));
        goods.extend(all.map(|g| (word, side, g)));
    }
    let pages = goods.len().div_ceil(GOODS_PAGE).max(1);
    let page = draft.page % pages;
    for &(word, side, g) in goods.iter().skip(page * GOODS_PAGE).take(GOODS_PAGE) {
        let mut single: [Vec<Goods>; 2] = Default::default();
        single[side].push(g);
        let alone = draft_order(them, single, counter);
        let mut with = chosen.clone();
        let added = with[side].contains(&g);
        if added {
            with[side].retain(|&x| x != g);
        } else if with[side].len() < moo3_sim::exchange::MAX_ITEMS {
            with[side].push(g);
        }
        table.rows.push(vec![
            format!("{word} {}", goods_name(g)),
            if added { "Added".into() } else { sent(&alone) },
        ]);
        table.clicks.push((alone, draft_order(them, with, counter)));
    }
    if pages > 1 {
        table.rows.push(vec![
            format!("More ({} of {pages})", page + 1),
            String::new(),
        ]);
    }
    table
}

/// What a click on a row of the DIPLOMACY tab's list does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiplomacyPick {
    /// It gives this order.
    Order(Command),
    /// The offer being put together becomes this.
    Draft(Command),
    /// It shows the next page of goods.
    NextPage,
}

/// What a click (`right` or left) on row `row` of `table` does, with the
/// tab showing `view`.
pub fn diplomacy_pick(
    view: DiplomacyView,
    table: &Table,
    row: usize,
    right: bool,
) -> Option<DiplomacyPick> {
    let offer = view == DiplomacyView::Offer;
    let Some((l, r)) = table.clicks.get(row) else {
        return (offer && row < table.rows.len()).then_some(DiplomacyPick::NextPage);
    };
    let order = if right { r } else { l }.clone();
    // A counter-offer that asks for nothing yet is there to be filled.
    let empty = matches!(&order, Command::CounterMessage { asks, .. } if asks.is_empty());
    Some(if empty || (offer && right) {
        DiplomacyPick::Draft(order)
    } else {
        DiplomacyPick::Order(order)
    })
}

/// The empires the viewer is in contact with, in empire order.
pub fn diplomacy_empires(state: &GameState, viewer: EmpireId) -> Vec<EmpireId> {
    analysable_empires(state, viewer)
        .into_iter()
        .filter(|e| *e != viewer)
        .collect()
}

/// Whether `them` has messages in `viewer`'s in-box (`0x434eb0` plays
/// their theme only then).
pub fn has_incoming(state: &GameState, viewer: EmpireId, them: EmpireId) -> bool {
    !read_from(state, viewer, them).is_empty()
}

/// The messages `viewer` read this turn that wait for its answer: those
/// from `them`, and its own proposals `them` answered with a counter-offer,
/// by their place in the read list (the index `ReplyMessage` takes).
fn read_from(
    state: &GameState,
    viewer: EmpireId,
    them: EmpireId,
) -> Vec<(u32, moo3_sim::diplomacy::Message)> {
    let Some(r) = state.diplomacy.relation(viewer, them) else {
        return Vec::new();
    };
    let i = usize::from(viewer != r.empires.0);
    r.sides[i]
        .read
        .iter()
        .enumerate()
        .filter(|(_, m)| (m.from == them) == m.counter.is_empty())
        .filter_map(|(n, m)| Some((u32::try_from(n).ok()?, m.clone())))
        .collect()
}

/// The emphasis the screen puts on what the player sends and answers:
/// `State`, the middle of `Beg` (0) to `Demand` (6).
const STATE: u8 = 3;

/// The DIPLOMACY tab's in-box: by `view`, the empires in contact (with
/// their stance and how many of their messages wait), the messages `them`
/// sent (a click accepts one, a right click refuses it, order 88), or the
/// messages the player can send `them` (a click sends one, order 90),
/// or what it could be given or asked for ([`offer_table`]).
pub fn diplomacy_content(
    state: &GameState,
    names: &Names,
    player: Option<EmpireId>,
    view: DiplomacyView,
    them: Option<EmpireId>,
    queued: &[Command],
    draft: &Draft,
) -> Option<ScreenContent> {
    let me = shown_empire(state, player)?;
    let mut c = ScreenContent::default();
    c.view.hide = ["DipEmprR", "FlagBox"].map(String::from).to_vec();
    let name = |id: EmpireId| state.empire(id).map(|e| e.name.clone()).unwrap_or_default();
    let kind_name = |k: u8| {
        state
            .races
            .as_ref()
            .and_then(|r| r.diplomacy.messages.get(usize::from(k)))
            .map(|m| m.name.clone())
            .unwrap_or_else(|| format!("Message {k}"))
    };
    if let Some(t) = them {
        c.view.texts.insert("Header#2".into(), name(t));
    }
    let tech_name = |app: u16| {
        let rules = state.races.as_ref();
        let rule = rules.and_then(|r| r.research.applications.get(usize::from(app)));
        rule.map_or_else(String::new, |a| {
            names.techs.get(&a.id).unwrap_or(&a.id).clone()
        })
    };
    let goods_name = |goods: Goods| match goods {
        Goods::Tech(app) => tech_name(app),
        Goods::Planet { star, orbit } => {
            let star = star.0 as usize;
            let system = state.galaxy.systems.get(star).and_then(Option::as_ref);
            let at = system.and_then(|s| s.planets.iter().position(|p| p.orbit == orbit));
            at.map_or_else(String::new, |i| planet_name(state, star, i))
        }
        Goods::Promise { kind, against } => {
            let about = against.map_or_else(String::new, |e| format!(" ({})", name(e)));
            format!("Promise: {}{about}", kind_name(kind))
        }
    };
    let listed = |items: &[moo3_sim::exchange::Item]| {
        let all: Vec<String> = items.iter().map(|i| goods_name(i.goods)).collect();
        all.join(", ")
    };
    let table = match (view, them) {
        (DiplomacyView::Incoming, Some(t)) => {
            let mut table = Table::new(DIPLOMACY_LIST, &[0, 600], &["MESSAGE", "ANSWER"]);
            for (index, m) in read_from(state, me, t) {
                let answer = queued.iter().rev().find_map(|c| match c {
                    Command::ReplyMessage {
                        to,
                        index: i,
                        status,
                        ..
                    } if *to == t && *i == index => Some(*status),
                    Command::CounterMessage { to, index: i, .. } if *to == t && *i == index => {
                        Some(moo3_sim::diplomacy::status::COUNTER)
                    }
                    _ => None,
                });
                // What the message gives the player, and what it asks for.
                let mut title = kind_name(m.kind);
                let [given, asked] = &m.items;
                let (gives, mut asks) = if m.from == me {
                    title = format!("Counter-offer: {title}");
                    (asked, given.clone())
                } else {
                    (given, asked.clone())
                };
                asks.extend(&m.counter);
                if let Some(e) = m.against {
                    title += &format!(" ({})", name(e));
                }
                for (word, items) in [("gives", gives), ("asks", &asks)] {
                    if !items.is_empty() {
                        title += &format!(", {word} {}", listed(items));
                    }
                }
                // A gift is simply received.
                if m.kind == moo3_sim::diplomacy::GIFT {
                    table.rows.push(vec![title, "Received".into()]);
                    let seen = Command::ReplyMessage {
                        to: t,
                        index,
                        status: 1,
                        emphasis: STATE,
                    };
                    table.clicks.push((seen.clone(), seen));
                    continue;
                }
                table.rows.push(vec![
                    title,
                    match answer {
                        Some(4) => "Accept".into(),
                        Some(0) => "Refuse".into(),
                        Some(3) => "Counter-offer".into(),
                        Some(_) => "Answered".into(),
                        None => "-".into(),
                    },
                ]);
                let reply = |status: u8| Command::ReplyMessage {
                    to: t,
                    index,
                    status,
                    emphasis: STATE,
                };
                table.clicks.push((reply(4), reply(0)));
                if m.from == t && moo3_sim::diplomacy::can_counter(m.kind) {
                    let row = "    Make a counter-offer".into();
                    table.rows.push(vec![row, String::new()]);
                    let start = draft_order(t, Default::default(), Some(index));
                    table.clicks.push((start.clone(), start));
                }
            }
            table
        }
        (DiplomacyView::Compose, Some(t)) => {
            let mut table = Table::new(DIPLOMACY_LIST, &[0, 600], &["SEND", ""]);
            let kinds = (0..=u8::MAX).filter(|k| moo3_sim::diplomacy::can_send(*k));
            for k in kinds {
                let sent = queued.iter().any(|c| {
                    matches!(c, Command::SendMessage { to, kind, .. } if *to == t && *kind == k)
                });
                table.rows.push(vec![
                    kind_name(k),
                    if sent { "Sent".into() } else { String::new() },
                ]);
                let send = Command::SendMessage {
                    to: t,
                    kind: k,
                    emphasis: STATE,
                    justified: false,
                };
                table.clicks.push((send.clone(), send));
            }
            // An ally can be called into each war it is not in yet.
            for enemy in moo3_sim::foreign_ai::obligations(&state.diplomacy, me, t) {
                let call = Command::CallAlly {
                    to: t,
                    against: enemy,
                    emphasis: STATE,
                };
                let sent = queued.contains(&call);
                let kind = kind_name(moo3_sim::diplomacy::FULFILL_OBLIGATION);
                table.rows.push(vec![
                    format!("{kind} ({})", name(enemy)),
                    if sent { "Sent".into() } else { String::new() },
                ]);
                table.clicks.push((call.clone(), call));
            }
            table
        }
        (DiplomacyView::Offer, Some(t)) => offer_table(state, (me, t), queued, draft, &goods_name),
        // The empires are boxes with their race pictures
        // ([`inbox_boxes`]), drawn by the window.
        _ => return Some(c),
    };
    c.tables.push(table);
    Some(c)
}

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
pub const SENATE_LAWS: &str = "LawsLstR";
pub const SENATE_BILLS: &str = "BllsLstR";
pub const SENATE_BILL: &str = "BillDtlR";
pub const SENATE_VOTE: &str = "CastVteR";
pub const SENATE_SECOND: &str = "CstVoteR";
pub const SENATE_CLOSE: &str = "BillClsR";

/// The PROPOSE NEW BILL panel (opened by its heading button over the
/// tab's foot) and its rects.
pub const PROPOSE_PANEL: &str = "FO_ProposeNewBill_P2";
pub const PROPOSE_OPEN: &str = "ToNwBll2";
pub const PROPOSE_SHUT: &str = "ToNwBll1";
pub const PROPOSE_LIST: &str = "BlLstRct";
pub const PROPOSE_EMPIRE: &str = "RegEmprR";
pub const PROPOSE_SEND: &str = "ProSBRct";
/// The presidential ballot, laid over the bill box while an election
/// runs, and its radio group (two candidates, then ABSTAIN).
pub const ELECTION_PANEL: &str = "FO_Orion_Senate_Election";
pub const ELECTION_AT: &str = "OSenateR";
pub const ELECTION_VOTE: &str = "EUINRect@0,193";

/// The empires a bill can be about: every living empire but the
/// proposer.
pub fn propose_targets(state: &GameState, me: EmpireId) -> Vec<EmpireId> {
    state
        .empires
        .iter()
        .filter(|e| e.alive && e.id != me)
        .map(|e| e.id)
        .collect()
}

/// The PROPOSE NEW BILL panel: the fifteen proposals, the empire the
/// picked one is about (`target`, else the first), its name and, when
/// it went in this turn, so. Only a member may propose.
pub fn propose_content(
    state: &GameState,
    player: Option<EmpireId>,
    pick: Option<u8>,
    target: Option<EmpireId>,
    queued: &[Command],
) -> Option<ScreenContent> {
    let me = shown_empire(state, player)?;
    let mut c = ScreenContent::default();
    // The list's row template.
    c.view.hide.push("AvlBillR".into());
    let mut list = Table::new(PROPOSE_LIST, &[0], &[]);
    for k in 0..moo3_sim::senate::kind::COUNT {
        let name = bill_title(state, moo3_sim::senate::BillId::Proposal(k), None);
        let mark = if pick == Some(k) { "> " } else { "" };
        list.rows.push(vec![format!("{mark}{name}")]);
    }
    c.tables.push(list);
    let target = target.or_else(|| propose_targets(state, me).first().copied());
    let t = &mut c.view.texts;
    t.insert(
        PROPOSE_EMPIRE.into(),
        target
            .and_then(|e| state.empire(e))
            .map(|e| e.name.clone())
            .unwrap_or_default(),
    );
    let detail = match (pick, target) {
        (Some(k), Some(e)) => {
            let title = bill_title(state, moo3_sim::senate::BillId::Proposal(k), Some(e));
            let sent = queued.iter().any(|c| {
                matches!(c, Command::SenatePropose { kind, target } if *kind == k && *target == e)
            });
            if sent {
                format!("{title}/pProposed this turn.")
            } else {
                title
            }
        }
        _ => String::new(),
    };
    t.insert("BlDtlLst".into(), detail);
    if !state.senate.can_vote(me) {
        c.view.hide.push(PROPOSE_SEND.into());
        t.insert(
            "BlDtlLst".into(),
            "Only members of the Orion Senate may propose bills.".into(),
        );
    }
    Some(c)
}

/// PROPOSE THIS BILL.
pub fn propose_order(
    state: &GameState,
    player: Option<EmpireId>,
    pick: Option<u8>,
    target: Option<EmpireId>,
) -> Option<Command> {
    let me = shown_empire(state, player)?;
    if !state.senate.can_vote(me) {
        return None;
    }
    let target = target.or_else(|| propose_targets(state, me).first().copied())?;
    Some(Command::SenatePropose {
        kind: pick?,
        target,
    })
}

/// The ballot while an election runs: the two candidates' names and
/// the player's vote, queued or cast. `None` without an election.
pub fn election_content(
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
) -> Option<ScreenContent> {
    let me = shown_empire(state, player)?;
    let senate = &state.senate;
    if !senate.election || !senate.can_vote(me) {
        return None;
    }
    let mut c = ScreenContent::default();
    let name = |e: Option<EmpireId>| {
        e.and_then(|e| state.empire(e))
            .map(|e| e.name.clone())
            .unwrap_or_default()
    };
    c.view
        .texts
        .insert("OrElectR//@40,150".into(), name(senate.leaders[0]));
    c.view
        .texts
        .insert("OrElectR//@163,150".into(), name(senate.leaders[1]));
    let slot = usize::try_from(me.0).unwrap_or(usize::MAX);
    let chosen = queued
        .iter()
        .rev()
        .find_map(|c| match c {
            Command::SenateBallot { candidate } => Some(*candidate),
            _ => None,
        })
        .or_else(|| senate.ballots.get(slot).copied().flatten());
    if let Some(i) = chosen.and_then(|c| senate.leaders.iter().position(|l| *l == Some(c))) {
        c.view.radio.insert(ELECTION_VOTE.into(), i);
    }
    Some(c)
}

/// The ballot's button `button` (0 and 1 the candidates; ABSTAIN sends
/// nothing, as the port has no order to take a vote back).
pub fn ballot_order(state: &GameState, button: usize) -> Option<Command> {
    let candidate = (*state.senate.leaders.get(button)?)?;
    Some(Command::SenateBallot { candidate })
}

/// A bill's or law's name: a proposal's `OrionProposals` row, with the
/// empire it is about, or an `Orion Senate Laws` row.
fn bill_name(state: &GameState, bill: &moo3_sim::senate::Bill) -> String {
    bill_title(state, bill.id, bill.target)
}

/// [`bill_name`] from the bill's id and the empire it is about.
pub fn bill_title(
    state: &GameState,
    id: moo3_sim::senate::BillId,
    target: Option<EmpireId>,
) -> String {
    let rules = state.races.as_ref().map(|r| &r.senate);
    let base = match id {
        moo3_sim::senate::BillId::Proposal(k) => rules
            .and_then(|r| r.proposals.get(usize::from(k)))
            .map(|p| p.name.clone())
            .unwrap_or_else(|| format!("Proposal {k}")),
        moo3_sim::senate::BillId::Law(row) => rules
            .and_then(|r| r.laws.get(usize::from(row)))
            .map(|l| l.name.clone())
            .unwrap_or_else(|| format!("Law {row}")),
    };
    match target.and_then(|t| state.empire(t)) {
        Some(e) => format!("{base}: {}", e.name),
        None => base,
    }
}

/// How the orders name a bill: whether it is a law, its id, its target.
fn bill_key(bill: &moo3_sim::senate::Bill) -> (bool, u16, Option<EmpireId>) {
    match bill.id {
        moo3_sim::senate::BillId::Proposal(k) => (false, u16::from(k), bill.target),
        moo3_sim::senate::BillId::Law(row) => (true, row, None),
    }
}

/// The vote buttons in `CastVteR`, by name order (`RBtnR001` Postpone,
/// `RBtnR002` Abstain, `RBtnR003` Nay, `RBtnR004` Yea): the vote each
/// gives, none for postponing.
pub const VOTE_BUTTONS: [Option<u8>; 4] = [
    None,
    Some(moo3_sim::senate::vote::ABSTAIN),
    Some(moo3_sim::senate::vote::AGAINST),
    Some(moo3_sim::senate::vote::FOR),
];

/// The ORION SENATE tab: the laws in force, the bills before the senate
/// and, for the picked bill (`pick`, by place among the bills), its
/// name, stage, the votes cast and the player's vote, queued or cast.
pub fn senate_content(
    state: &GameState,
    player: Option<EmpireId>,
    pick: Option<usize>,
    queued: &[Command],
) -> Option<ScreenContent> {
    let me = shown_empire(state, player)?;
    let senate = &state.senate;
    let mut c = ScreenContent::default();
    c.view.hide = ["LawDtlsR", "LawTempR"].map(String::from).to_vec();
    // The lists are narrow: one column each.
    let mut laws = Table::new(SENATE_LAWS, &[0], &["LAW"]);
    for l in &senate.laws {
        laws.rows.push(vec![bill_name(state, l)]);
    }
    let mut bills = Table::new(SENATE_BILLS, &[0], &["BILL"]);
    for (i, b) in senate.bills.iter().enumerate() {
        let mark = if pick == Some(i) { "> " } else { "" };
        bills
            .rows
            .push(vec![format!("{mark}{}", bill_name(state, b))]);
    }
    c.tables.push(laws);
    c.tables.push(bills);
    let Some(b) = pick.and_then(|i| senate.bills.get(i)) else {
        c.view.hide.push(SENATE_BILL.into());
        return Some(c);
    };
    let key = bill_key(b);
    let t = &mut c.view.texts;
    t.insert("BillNmeR".into(), bill_name(state, b));
    let slot = usize::try_from(me.0).unwrap_or(usize::MAX);
    let cast = b.votes.get(slot).copied().unwrap_or(0);
    let queued_vote = queued.iter().rev().find_map(|c| match c {
        Command::SenateVote {
            law,
            id,
            target,
            vote,
        } if (*law, *id, *target) == key => Some(*vote),
        _ => None,
    });
    let vote = queued_vote.unwrap_or(cast);
    if let Some(button) = VOTE_BUTTONS.iter().position(|v| *v == Some(vote)) {
        c.view.radio.insert(SENATE_VOTE.into(), button);
    }
    let seconded = queued.iter().any(
        |c| matches!(c, Command::SenateSecond { law, id, target } if (*law, *id, *target) == key),
    );
    let status = match b.stage {
        0 | 1 if seconded => "Seconded this turn".to_owned(),
        0 | 1 => "Waiting for a second".to_owned(),
        _ => format!("For {}, against {}", b.yes, b.no),
    };
    t.insert("VteStusR".into(), status);
    let mut votes = Table::new("BlVteRct", &[0, 380, 720], &["", "", ""]);
    for e in state.empires.iter().filter(|e| e.alive) {
        let i = usize::try_from(e.id.0).unwrap_or(usize::MAX);
        let seat = senate.seats.get(i).copied().unwrap_or(-1);
        if seat < moo3_sim::senate::seat::MEMBER {
            continue;
        }
        let v = match b.votes.get(i).copied().unwrap_or(0) {
            moo3_sim::senate::vote::FOR => "Yea",
            moo3_sim::senate::vote::AGAINST => "Nay",
            moo3_sim::senate::vote::ABSTAIN => "Abstain",
            _ => "-",
        };
        votes.rows.push(vec![
            e.name.clone(),
            senate.votes.get(i).copied().unwrap_or(0).to_string(),
            v.into(),
        ]);
    }
    c.tables.push(votes);
    Some(c)
}

/// The order a vote button gives on the picked bill.
pub fn senate_vote_order(state: &GameState, pick: usize, button: usize) -> Option<Command> {
    let b = state.senate.bills.get(pick)?;
    let vote = (*VOTE_BUTTONS.get(button)?)?;
    let (law, id, target) = bill_key(b);
    Some(Command::SenateVote {
        law,
        id,
        target,
        vote,
    })
}

/// The order SECOND THIS BILL gives on the picked bill.
pub fn senate_second_order(state: &GameState, pick: usize) -> Option<Command> {
    let b = state.senate.bills.get(pick)?;
    let (law, id, target) = bill_key(b);
    Some(Command::SenateSecond { law, id, target })
}

/// The planet screen's PLANETARY INFRASTRUCTURE panel, where it goes
/// (`PStrcDst`), and its parts.
pub const STRUCTURES_PANEL: &str = "Planetary_structures_panel";
pub const STRUCTURES_AT: &str = "PStrcDst";
pub const STRUCTURES_CLOSE: &str = "ClseBtnR";
pub const AREA_BOX: &str = "DEA2AddR";
pub const ADD_TO_REGION: &str = "AddToReg";

/// REMOVE THIS ITEM.
pub const REMOVE_STRUCTURE: &str = "ScrpBldR";
/// REGIONS AND STRUCTURES' list, and how many of its lines show.
pub const STRUCTURE_LIST: &str = "PlntBldg";
pub const STRUCTURE_ROWS: usize = 15;

/// What the infrastructure panel's drop-down offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructurePick {
    /// An economy area, by code (1 farm to 7 recreation).
    Area(u8),
    /// A building the empire knows and the planet has a place for.
    Building(moo3_sim::modifiers::Tag),
}

/// A line of REGIONS AND STRUCTURES (`0x583430` lays them with
/// `0x5815e0`, one block a region after the planet's own).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureLine {
    /// PLANETARY: (`PSTRPLNT`), over the planet's own buildings.
    Planetary,
    /// A building, the planet's or a region's.
    Building,
    /// REGION n: (`PSTRREGN`), with its fertility.
    Region(u8),
    /// The people of a region.
    People(u8),
    /// An economy area, by region and slot (0 and 1 general, 2 the
    /// spaceport).
    Area { region: u8, slot: u8 },
    /// A place zoned for an area not built yet (`Planet_DEARequest_Template`).
    Request { place: u8 },
}

impl StructureLine {
    /// The region a line belongs to.
    pub fn region(self, p: &moo3_sim::system::Planet) -> Option<u8> {
        match self {
            Self::Region(r) | Self::People(r) | Self::Area { region: r, .. } => Some(r),
            Self::Request { place } => {
                let z = moo3_sim::zoning::get(p, usize::from(place));
                (z.region != moo3_sim::zoning::NO_REGION).then_some(z.region)
            }
            Self::Planetary | Self::Building => None,
        }
    }
}

/// Everything the panel offers for the viewer's planet at `orbit` of
/// `star`: the seven area kinds the original's drop-down lists
/// (`DEATP` 1 to 7; spaceports are never zoned), then the buildings the
/// game would accept there ([`GameState::building_item`]), in technology
/// order (a port addition).
pub fn structure_offers(
    state: &GameState,
    empire: EmpireId,
    star: usize,
    orbit: u8,
) -> Vec<StructurePick> {
    let mut out: Vec<StructurePick> = (1..=7).map(StructurePick::Area).collect();
    let (Some(rules), Ok(at)) = (state.races.as_deref(), u32::try_from(star)) else {
        return out;
    };
    for a in &rules.research.applications {
        let tag = moo3_sim::modifiers::Tag::new(&a.id);
        if state
            .building_item(empire, moo3_core::StarId(at), orbit, tag)
            .is_ok()
        {
            out.push(StructurePick::Building(tag));
        }
    }
    out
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
fn area_cost(state: &GameState, e: &moo3_sim::Empire, kind: u8) -> Option<i64> {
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
fn area_name(names: &Names, code: u8) -> String {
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
fn own_planet(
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
            Command::ReplaceArea {
                star: ref s,
                orbit: ref o,
                region,
                slot,
                kind,
            } if here(s, o) => {
                moo3_sim::demolition::replace(&mut p, region, slot, kind);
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

/// REGIONS AND STRUCTURES' lines for the viewer's planet: PLANETARY: and
/// the planet's buildings, then for each region its heading with its
/// fertility for the owner's race, its people, its buildings, its areas
/// (one marked to be pulled down says so) and the places zoned for it.
pub fn structure_lines(
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    star: usize,
    orbit: u8,
    queued: &[Command],
) -> Option<Vec<(StructureLine, String)>> {
    let p = own_planet(state, player, star, orbit, queued)?;
    let p = &p;
    let e = p.owner.and_then(|o| state.empire(o))?;
    let rules = state.races.as_deref();
    let info = rules.and_then(|r| r.race_for(e.id, e.race));
    let class = rules
        .zip(info.as_ref())
        .map(|(r, i)| moo3_sim::population::climate_class(&r.population, &p.body, i.habitability));
    let word = |key: &str, or: &str| names.strings.get(key).unwrap_or(or).trim().to_owned();
    let building = |b: &moo3_sim::modifiers::Tag| Names::get(&names.techs, &b.to_string());
    let mut out = vec![(StructureLine::Planetary, word("PSTRPLNT", "PLANETARY:"))];
    for b in &p.buildings {
        out.push((StructureLine::Building, format!("    {}", building(b))));
    }
    let own_race = info.as_ref().map(|i| (i.race.species, i.race.race));
    for (i, r) in p.body.regions.iter().enumerate() {
        let Ok(ri) = u8::try_from(i) else { break };
        let heading =
            word("PSTRREGN", "REGION %regionNum%:").replace("%regionNum%", &(i + 1).to_string());
        let fertility = rules.zip(class).and_then(|(rules, cl)| {
            let level = moo3_sim::economy::fertility_level(&rules.population, r.ecosystem, cl);
            names
                .strings
                .list("PLFRT")
                .and_then(|l| l.get(level).cloned())
        });
        let heading = match fertility {
            Some(f) => format!("{heading} {f}"),
            None => heading,
        };
        out.push((StructureLine::Region(ri), heading));
        if r.population > moo3_core::Fixed::ZERO {
            let who = r
                .people
                .map(|x| (i64::from(x.species), i64::from(x.race)))
                .or(own_race);
            let name = who
                .and_then(|(s, k)| crate::system_screen::race_name(names, s, k))
                .unwrap_or_else(|| "People".into());
            out.push((
                StructureLine::People(ri),
                format!("    {name} {:.1}", r.population.to_f64()),
            ));
        }
        for b in &r.buildings {
            out.push((StructureLine::Building, format!("    {}", building(b))));
        }
        for (slot, a) in r.areas.0.iter().enumerate() {
            let Some(a) = a else { continue };
            let mut text = format!("    {}", area_name(names, a.code()));
            match r.marked[slot] {
                Some(0) => text.push_str(" (to pull down)"),
                Some(k) => text.push_str(&format!(" (to become {})", area_name(names, k))),
                None => {}
            }
            out.push((
                StructureLine::Area {
                    region: ri,
                    slot: slot as u8,
                },
                text,
            ));
            for b in &r.area_buildings[slot] {
                out.push((StructureLine::Building, format!("      {}", building(b))));
            }
        }
        for (place, z) in p.zones.iter().enumerate() {
            if z.kind == 0 || z.state == moo3_sim::zoning::BUILT || usize::from(z.region) != i {
                continue;
            }
            let Ok(place) = u8::try_from(place) else {
                continue;
            };
            let state = if z.state == moo3_sim::zoning::QUEUED {
                "queued"
            } else {
                "planned"
            };
            out.push((
                StructureLine::Request { place },
                format!("    {} ({state})", area_name(names, z.kind)),
            ));
        }
    }
    Some(out)
}

/// The words for ecosystem density -2 (very sparse) to 2 (very dense).
const ECOSYSTEMS: [&str; 5] = ["Very Sparse", "Sparse", "Average", "Dense", "Very Dense"];

/// The PLANETARY INFRASTRUCTURE panel for the viewer's planet at `orbit`
/// of `star`: REGIONS AND STRUCTURES from its line `first` with line
/// `line` picked, the drop-down's `pick` with its cost (`PLTDEACF`:
/// "Mining, 50 PP"), and the picked line's information.
#[allow(clippy::too_many_arguments)]
pub fn structures_content(
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    star: usize,
    orbit: u8,
    pick: StructurePick,
    line: Option<usize>,
    first: usize,
    queued: &[Command],
) -> Option<ScreenContent> {
    let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
    let p = own_planet(state, player, star, orbit, queued)?;
    let p = &p;
    let lines = structure_lines(state, player, names, star, orbit, queued)?;
    let kind = |code: u8| {
        names
            .area_kinds
            .get(usize::from(code))
            .cloned()
            .unwrap_or_else(|| format!("Area {code}"))
    };
    let mut c = ScreenContent::default();
    c.view.hide = ["StrucTmp", "ItmBmpR"].map(String::from).to_vec();
    let picked = line.and_then(|l| lines.get(l)).map(|(k, _)| *k);
    // REMOVE THIS ITEM only for an area or a zoned place.
    if !matches!(
        picked,
        Some(StructureLine::Area { .. } | StructureLine::Request { .. })
    ) {
        c.view.hide.push(REMOVE_STRUCTURE.into());
    }
    let mut list = Table::new(STRUCTURE_LIST, &[0], &[]);
    let first = first.min(lines.len().saturating_sub(STRUCTURE_ROWS));
    for (i, (_, text)) in lines.iter().enumerate().skip(first).take(STRUCTURE_ROWS) {
        let mark = if line == Some(i) { "> " } else { "" };
        list.rows.push(vec![format!("{mark}{text}")]);
    }
    c.tables.push(list);
    let t = &mut c.view.texts;
    let queues = || {
        p.improvement_queue
            .iter()
            .chain(&p.ship_queue)
            .chain(&p.planet_queue)
    };
    let count = |code: u8| {
        p.body
            .regions
            .iter()
            .flat_map(|r| r.areas.0.iter().flatten())
            .filter(|a| a.code() == code)
            .count()
    };
    // The drop-down: the kind and its price, or the building.
    let (box_text, name, built, planned, cost) = match pick {
        StructurePick::Area(area) => {
            let cost = area_cost(state, e, area);
            let text = names
                .strings
                .get("PLTDEACF")
                .unwrap_or("%DEA%, %cost% PP")
                .replace("%DEA%", &kind(area))
                .replace("%cost%", &cost.unwrap_or_default().to_string());
            (
                text,
                kind(area),
                count(area),
                p.improvement_queue
                    .iter()
                    .filter(|i| i.building.is_none() && u8::try_from(i.design).ok() == Some(area))
                    .count(),
                cost,
            )
        }
        StructurePick::Building(tag) => {
            let name = Names::get(&names.techs, &tag.to_string());
            (
                name.clone(),
                name,
                p.buildings.iter().filter(|b| **b == tag).count()
                    + p.body
                        .regions
                        .iter()
                        .flat_map(|r| r.buildings.iter())
                        .filter(|b| **b == tag)
                        .count(),
                queues()
                    .filter(|i| i.building.map(|b| b.0) == Some(tag))
                    .count(),
                u32::try_from(star).ok().and_then(|s| {
                    state
                        .building_item(e.id, moo3_core::StarId(s), orbit, tag)
                        .ok()
                        .map(|(i, _)| i.cost)
                }),
            )
        }
    };
    t.insert(AREA_BOX.into(), box_text);
    // The details are a scrolling list (`IDescRct`): its lines from the
    // first.
    c.view.scroll.insert("IDescLst".into(), 0);
    let t = &mut c.view.texts;
    // Selected Item Information: the picked line's, else the drop-down's.
    match picked {
        Some(StructureLine::Area { region, slot }) => {
            let r = &p.body.regions[usize::from(region)];
            let code = r.areas.0[usize::from(slot)].map_or(0, |a| a.code());
            t.insert("ItmNameR".into(), area_name(names, code));
            t.insert("ItmQuanR".into(), count(code).to_string());
            let mut d = format!("Region {}", region + 1);
            match r.marked[usize::from(slot)] {
                Some(0) => d.push_str("/pMarked to be pulled down"),
                Some(k) => d.push_str(&format!("/pTo be replaced by {}", area_name(names, k))),
                None => {}
            }
            t.insert("IDescLst".into(), d);
        }
        Some(StructureLine::Request { place }) => {
            let z = moo3_sim::zoning::get(p, usize::from(place));
            t.insert("ItmNameR".into(), area_name(names, z.kind));
            t.insert("ItmQuanR".into(), count(z.kind).to_string());
            let state = if z.state == moo3_sim::zoning::QUEUED {
                "In the improvement queue"
            } else {
                "Planned"
            };
            t.insert(
                "IDescLst".into(),
                format!("Region {}/p{state}", u16::from(z.region) + 1),
            );
        }
        Some(StructureLine::Region(r) | StructureLine::People(r)) => {
            t.insert("ItmNameR".into(), "N/A".into());
            t.insert("ItmQuanR".into(), "N/A".into());
            let region = &p.body.regions[usize::from(r)];
            let eco = ECOSYSTEMS
                .get(usize::try_from(i64::from(region.ecosystem) + 2).unwrap_or(2))
                .copied()
                .unwrap_or("Average");
            t.insert(
                "IDescLst".into(),
                format!(
                    "Population: {:.1}/pEcosystem: {eco}/pUnrest level of region: {}",
                    region.population.to_f64(),
                    unrest_name(region.unrest_state)
                ),
            );
        }
        _ => {
            t.insert("ItmNameR".into(), name);
            t.insert("ItmQuanR".into(), built.to_string());
            t.insert(
                "IDescLst".into(),
                format!("Cost: {} AU, {planned} queued", cost.unwrap_or_default()),
            );
        }
    }
    Some(c)
}

/// The order ADD TO REGION gives (`0x582da0`). An area kind goes by the
/// picked line: on a region (its heading or people) a place zoned for
/// it (order 62, action 0, the first free place); on a zoned place that
/// place's kind changed (action 1); on a built area of another kind, the
/// area marked to be pulled down and the kind zoned in its place (order
/// 103). With no such line the original's button is off. A building
/// (a port addition) goes to the end of its queue, the game picking its
/// place.
pub fn structure_order(
    state: &GameState,
    (star, orbit): (usize, u8),
    pick: StructurePick,
    line: Option<StructureLine>,
    queued: &[Command],
) -> Option<Command> {
    let p = own_planet(state, p_owner(state, star, orbit), star, orbit, queued)?;
    let p = &p;
    let at = moo3_core::StarId(u32::try_from(star).ok()?);
    let kind = match pick {
        StructurePick::Building(tech) => {
            return Some(Command::BuildBuilding {
                star: at,
                orbit,
                tech,
                at: u8::MAX,
            })
        }
        StructurePick::Area(kind) => kind,
    };
    match line? {
        StructureLine::Region(region) | StructureLine::People(region) => Some(Command::SetZone {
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
        StructureLine::Planetary | StructureLine::Building => None,
    }
}

/// The order REMOVE THIS ITEM gives: a built area marked to be pulled
/// down, or the mark taken off (order 2); a zoned place cleared (order
/// 62, action 1 with no kind, which takes a queued area out of the
/// queue too).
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
        _ => None,
    }
}

/// The viewer's planet before or after the one at `at`, in the planets
/// screen's unsorted order, going round.
pub fn step_planet(
    state: &GameState,
    empire: EmpireId,
    at: (usize, u8),
    back: bool,
) -> Option<(usize, u8)> {
    let all: Vec<(usize, u8)> = planet_rows(state, empire)
        .iter()
        .map(|r| (r.star, r.orbit))
        .collect();
    let n = all.len();
    let i = all.iter().position(|&p| p == at)?;
    let j = if back { (i + n - 1) % n } else { (i + 1) % n };
    all.get(j).copied()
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
/// The shipyards' NEW DESIGN tab (`Tab00006`): the ship size, class and
/// mission picked in its three boxes, and the design AUTO-BUILD made
/// from them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewDesign {
    pub hull: usize,
    pub style: usize,
    pub mission: u32,
    pub draft: Option<moo3_sim::designer::Draft>,
    /// AUTO-BUILD found no design for the choices.
    pub failed: bool,
    /// The hand list shown to add a part from (an index into
    /// [`ADD_PARTS`]), and the picked line of the design's parts.
    pub adding: Option<usize>,
    pub part_pick: Option<usize>,
    /// The tab has been opened: until then it shows, and a click starts
    /// from, what it opens on ([`seed_new_design`]).
    pub started: bool,
}

/// The shipyards' buttons that show a list of parts to add (in the
/// original each opens its own panel), in the order of
/// `moo3_sim::designer::hand_list`, and the words over each list.
pub const ADD_PARTS: [&str; 4] = [
    "AddWeaponsPanel",
    "AddEnginesPanel",
    "AddDefensePanel",
    "AddSpecialsPanel",
];
const ADD_HEADINGS: [&str; 4] = ["ADD WEAPON", "ADD ENGINE", "ADD DEFENSE", "ADD SPECIAL"];
/// The parts box's quantity buttons and REMOVE ITEM, by their places.
pub const PART_MORE: &str = "EUINRect@186,206";
pub const PART_FEWER: &str = "EUINRect@214,206";
pub const REMOVE_ITEM: &str = "REMOVE ITEM";

/// What a click in the shipyards' parts box does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartClick {
    /// One of [`ADD_PARTS`]: show its list.
    List(usize),
    /// A line of the box: add the listed part, or pick the design's part.
    Line(usize),
    More,
    Fewer,
    Remove,
}

/// A click in the parts box of the NEW DESIGN tab. A list's button
/// starts a design from the picked size, class and mission when there is
/// none; a line of a list adds its part (`moo3_sim::designer::add_by_hand`);
/// a line of the design picks it, and the quantity buttons and REMOVE
/// ITEM change the picked part.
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
    if nd.draft.is_none() {
        let owner = u8::try_from(e.id.0).unwrap_or(u8::MAX);
        let n = e.designs.len();
        let mut d = designer::Draft::new(&catalog, owner, n);
        d.set_mission(nd.mission);
        if d.set_style(&catalog, nd.style) && d.set_hull(&catalog, nd.hull) {
            d.name(n);
            nd.draft = Some(d);
            nd.failed = false;
        }
    }
    let Some(d) = nd.draft.as_mut() else { return };
    // The parts box's line r shows item r; line 0 is the armour.
    let item = nd.part_pick.filter(|r| *r > 0 && *r < d.design.items.len());
    match (click, nd.adding) {
        (PartClick::List(k), _) => {
            nd.adding = Some(k);
            nd.part_pick = None;
        }
        (PartClick::Line(r), Some(k)) => {
            designer::add_by_hand(d, &catalog, k, r);
            nd.adding = None;
        }
        (PartClick::Line(r), None) => nd.part_pick = Some(r),
        (PartClick::More | PartClick::Fewer, _) => {
            if let Some(at) = item {
                let now = d.design.items.get(at).map_or(0, designer::count_of);
                let next = if click == PartClick::More {
                    now + 1
                } else {
                    now.saturating_sub(1).max(1)
                };
                d.set_count(at, next);
            }
        }
        (PartClick::Remove, _) => {
            if let Some(at) = item {
                if designer::remove_by_hand(d, &catalog, at) {
                    nd.part_pick = None;
                }
            }
        }
    }
}

/// The tab's boxes (drop-down menus in the original; here a click steps
/// to the next choice and a right click back), its AUTO-BUILD button,
/// and the label of its CONFIRM DESIGN button.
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

/// Which drop-down is open.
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
    /// The drop-down open, if one is.
    pub menu: Option<FleetMenu>,
    /// The picked row of the ship list (`FleetList_ShipHL`), the first
    /// as a line is picked (`0x514770`).
    pub ship: usize,
}

impl Default for FleetPicks {
    /// Every Show box ticked, both lists by name.
    fn default() -> Self {
        Self {
            show: 0b111,
            line: None,
            sort: 0,
            ship_sort: 0,
            menu: None,
            ship: 0,
        }
    }
}

/// A line of the FLEETS tab's task force list (`0x513f70`): the reserve
/// ships ready to join a task force, those still waiting (the Delay Box),
/// a system's own ships (system ships and orbitals), or a task force.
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
    }
    picks
}

/// The ships of a line.
fn line_ships(state: &GameState, me: EmpireId, line: FleetLine) -> Vec<&moo3_sim::fleet::Ship> {
    let designs = state
        .empire(me)
        .map(|e| e.designs.as_slice())
        .unwrap_or(&[]);
    let star_ship = |s: &moo3_sim::fleet::Ship| {
        designs
            .get(usize::from(s.design))
            .is_none_or(|d| d.kind == moo3_sim::fleet::HullKind::Star)
    };
    state
        .fleets
        .ships
        .iter()
        .filter(|s| s.owner == me && !s.gone)
        .filter(|s| match line {
            FleetLine::TaskForce(id) => s.task_force == Some(id),
            FleetLine::Reserves => s.task_force.is_none() && star_ship(s) && s.regroup == 0,
            FleetLine::DelayBox => s.task_force.is_none() && star_ship(s) && s.regroup > 0,
            FleetLine::System(star) => s.task_force.is_none() && !star_ship(s) && s.star == star,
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
    /// A task force's size row (`ShipNumbers`, `0x513610`); 0 otherwise.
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
            (at.clone(), 0, "1: System".to_owned(), at)
        }
        FleetLine::TaskForce(id) => {
            let t = state.fleets.task_forces.get(id.0 as usize);
            let mission = t
                .and_then(|t| rules.and_then(|r| r.missions.get(usize::from(t.mission))))
                .map(|m| m.name.clone())
                .unwrap_or_default();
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
/// the rest by name, mission or location (A first), or by size, ships or
/// cost (largest first).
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
        1 => b.size.cmp(&a.size),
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
pub fn fleet_lines(
    state: &GameState,
    me: EmpireId,
    picks: FleetPicks,
    names: &Names,
) -> Vec<FleetLine> {
    let mut out = vec![FleetLine::Reserves, FleetLine::DelayBox];
    let mut stars: Vec<_> = state
        .fleets
        .ships
        .iter()
        .filter(|s| s.owner == me && !s.gone && s.task_force.is_none())
        .map(|s| s.star)
        .collect();
    stars.sort();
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
    facts.sort_by(|a, b| fleet_order(&a.0, &b.0, picks.sort));
    facts.into_iter().map(|(_, l)| l).collect()
}

/// The FLEETS list's rows (`FleetList_ForceItem`, 34 high, `0x514d50`):
/// an icon by kind (`Fleets_Starships` for a task force,
/// `Fleets_reserves` for the reserve and delay box, `Fleets_systemships`
/// for a system), the name, ships and upkeep cost, and in the `_vari`
/// slot `FleetList_VarTF` (size, mission, location), `FleetList_VarRes`
/// or `FleetList_VarSys`. Each column carries its own heading.
pub const FLEET_ITEM: &str = "FleetList_ForceItem";
pub const FLEET_ITEM_STEP: f32 = 34.0;
pub const FLEET_VAR_TF: &str = "FleetList_VarTF";
pub const FLEET_VAR_RESERVE: &str = "FleetList_VarRes";
pub const FLEET_VAR_SYSTEM: &str = "FleetList_VarSys";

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
    // The original's rows show the list's pale ground through their cells
    // (cthis's screenshot), not the template's grey backing.
    item.unlit.push("EUINRect@75,109".into());
    // Each cell cuts its words at its edge, as the original's do.
    let cells = [
        "sdfFINam", "sdfFISiz", "sdfFIMis", "sdfFILoc", "sdfFINum", "sdfFIMaC",
    ];
    item.clip = cells.map(String::from).to_vec();
    let mut var = View {
        clip: item.clip.clone(),
        ..View::default()
    };
    let (icon, layout) = match line {
        FleetLine::TaskForce(id) => {
            let t = state.fleets.task_forces.get(id.0 as usize)?;
            let size = state
                .fleet_rules
                .as_ref()
                .and_then(|r| r.task_forces.sizes.get(usize::from(t.size)))
                .map(|s| s.name.clone())
                .unwrap_or_default();
            let at = if t.travel.is_some() {
                format!("to {}", facts.location)
            } else {
                facts.location.clone()
            };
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
            var.texts.insert(
                "sdfFILoc".into(),
                if status.is_empty() { at } else { String::new() },
            );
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

/// A row of the ship list: a design of the picked line's ships.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ShipRow {
    name: String,
    size: i64,
    mission: String,
    count: usize,
    cost: moo3_core::Fixed,
    obsolete: bool,
}

/// The ship list's order by `sort` (`0x513790`): name and mission A
/// first, size and cost largest first, number of ships fewest first.
fn ship_order(a: &ShipRow, b: &ShipRow, sort: u8) -> std::cmp::Ordering {
    match sort {
        0 => a.name.cmp(&b.name),
        1 => b.size.cmp(&a.size),
        2 => a.mission.cmp(&b.mission),
        3 => a.count.cmp(&b.count),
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
/// picked line's ships by design (name, size, mission, how many, cost),
/// sorted by the ship list's drop-down. The task force list's rows are
/// drawn from [`fleet_item`].
pub fn fleets_content(
    state: &GameState,
    player: Option<EmpireId>,
    picks: FleetPicks,
    names: &Names,
) -> ScreenContent {
    fleets_content_and_marks(state, player, picks, names).0
}

/// The ship list's rows whose design is obsolete, which the original
/// marks OBSOLETE in red (`SDSRPLIO`, `0x514310`).
pub fn obsolete_ship_rows(
    state: &GameState,
    player: Option<EmpireId>,
    picks: FleetPicks,
    names: &Names,
) -> Vec<bool> {
    fleets_content_and_marks(state, player, picks, names).1
}

fn fleets_content_and_marks(
    state: &GameState,
    player: Option<EmpireId>,
    picks: FleetPicks,
    names: &Names,
) -> (ScreenContent, Vec<bool>) {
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
    let mut marks = Vec::new();
    let Some(me) = shown_empire(state, player) else {
        return (c, marks);
    };
    let Some(e) = state.empire(me) else {
        return (c, marks);
    };
    // The list draws a row of the original's own for each line
    // ([`fleet_item`]); this table only keeps the list's place.
    c.tables.push(Table::new(FLEET_LIST, &[0], &[]));
    let ship_missions = state.fleet_rules.as_ref().map(|f| &f.task_forces.ships);
    // The layout draws this list's headings itself.
    // The layout draws this list's headings itself; the rows start at
    // the list's top.
    let mut ships = Table::new(FLEET_SHIPS, &[0, 270, 480, 690, 875], &[]);
    if let Some(line) = picks.line {
        let reserve = matches!(line, FleetLine::Reserves | FleetLine::DelayBox);
        let mut by_design: Vec<(u16, usize)> = Vec::new();
        for s in line_ships(state, me, line) {
            match by_design.iter_mut().find(|(d, _)| *d == s.design) {
                Some((_, n)) => *n += 1,
                None => by_design.push((s.design, 1)),
            }
        }
        let mut rows: Vec<ShipRow> = by_design
            .into_iter()
            .filter_map(|(d, n)| {
                let design = e.designs.get(usize::from(d))?;
                let each = ship_upkeep(state, me, d, reserve);
                Some(ShipRow {
                    name: design.name.clone(),
                    size: design.hull_size,
                    mission: ship_missions
                        .and_then(|m| m.get(design.mission as usize))
                        .map(|m| m.name.clone())
                        .unwrap_or_default(),
                    count: n,
                    cost: each * moo3_core::Fixed::from_int(n as i64),
                    obsolete: design.obsolete,
                })
            })
            .collect();
        rows.sort_by(|a, b| ship_order(a, b, picks.ship_sort));
        marks = rows.iter().map(|r| r.obsolete).collect();
        ships.rows = rows
            .into_iter()
            .map(|r| {
                // The size column names the hull class ("Lancer",
                // `TAHULL00`), as the original's list does.
                let hull = names
                    .strings
                    .get(&format!("TAHULL{:02}", r.size - 1))
                    .map_or_else(|| r.size.to_string(), str::to_owned);
                vec![
                    r.name,
                    hull,
                    r.mission,
                    r.count.to_string(),
                    shown_cost(r.cost),
                ]
            })
            .collect();
    }
    c.tables.push(ships);
    (c, marks)
}

/// What the player's empire can design with: its catalog of parts
/// (`0x4fb980`) and the missions.
fn design_catalog(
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
fn part_name(names: &Names, c: &moo3_data::ships::Component) -> String {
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

/// A click on the NEW DESIGN tab: `target` is a box's index in
/// [`DESIGN_BOXES`], 3 for AUTO-BUILD or 4 for CONFIRM DESIGN. A box
/// steps its choice and drops the made design; AUTO-BUILD makes one the
/// way the computer empires do (`moo3_sim::designer::auto_design`), and
/// CONFIRM DESIGN gives the order that adds it (order 54) when it may be
/// built.
pub fn new_design_click(
    target: usize,
    back: bool,
    state: &GameState,
    player: Option<EmpireId>,
    nd: &mut NewDesign,
) -> Option<Command> {
    let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
    let (catalog, missions) = design_catalog(state, e)?;
    if !nd.started {
        seed_new_design(state, player, nd);
    }
    let step = |now: usize, n: usize| -> usize {
        match (n, back) {
            (0, _) => 0,
            (_, true) => (now % n + n - 1) % n,
            (_, false) => (now + 1) % n,
        }
    };
    match target {
        0 => nd.hull = step(nd.hull, catalog.hulls.len()),
        1 => nd.style = step(nd.style, catalog.styles.len()),
        2 => nd.mission = step(nd.mission as usize, missions.len()) as u32,
        3 => {
            let row = missions.get(nd.mission as usize)?;
            let owner = u8::try_from(e.id.0).unwrap_or(u8::MAX);
            // Colony and outpost ships go on the smallest hull that holds
            // their part (`0x506130`), as the computer's redesign does.
            let n = e.designs.len();
            nd.draft = moo3_sim::designer::auto_design(
                &catalog,
                row,
                nd.mission,
                Some(nd.hull),
                Some(nd.style),
                owner,
                n,
            )
            .or_else(|| {
                moo3_sim::designer::smallest_design(&catalog, row, nd.mission, nd.style, owner, n)
            })
            .map(|mut d| {
                moo3_sim::designer::recompute(&mut d.design);
                d
            });
            nd.failed = nd.draft.is_none();
            nd.part_pick = Some(0);
            return None;
        }
        4 => {
            let d = nd.draft.as_ref()?;
            if !moo3_sim::designer::check(&d.design, &catalog) {
                return None;
            }
            let data = d.design.to_bytes();
            nd.draft = None;
            return Some(Command::AddDesign { data });
        }
        _ => return None,
    }
    nd.draft = None;
    nd.failed = false;
    None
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
        let kind = match c.class.as_str().trim() {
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

/// The details lines (`0x5006a0`) of design `d`: its size, class and
/// mission; its cost rounded ("Cost: 470 AU"); its system and warp
/// speeds rounded, each only when above 0.
pub fn design_details(state: &GameState, names: &Names, d: &moo3_data::ShipDesign) -> [String; 3] {
    use moo3_data::ships::Item;
    use moo3_sim::designer::{total, total_of};
    let named = |k: fn(&Item) -> bool| {
        d.frame
            .iter()
            .find(|c| k(&c.item))
            .map(|c| part_name(names, c))
            .unwrap_or_default()
    };
    let mission = state
        .fleet_rules
        .as_ref()
        .and_then(|f| f.task_forces.ships.get(d.mission as usize))
        .map(|m| m.name.clone())
        .unwrap_or_default();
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
pub fn capacity_words(d: &moo3_data::ShipDesign) -> String {
    use moo3_sim::designer::{total, total_of};
    format!(
        "{} / {}",
        total_of(d, total::USED).trunc(),
        total_of(d, total::CAPACITY).trunc() - 1
    )
}

/// Fill the design panel's shared parts for design `d`: the NAME box, the
/// details lines, the capacity, and the parts box with line `part` picked
/// (its buttons greyed by its kind).
fn show_design(
    v: &mut View,
    state: &GameState,
    names: &Names,
    d: &moo3_data::ShipDesign,
    part: Option<usize>,
) -> (Table, Option<usize>) {
    v.texts.insert(DESIGN_NAME.into(), d.name.clone());
    let lines = design_details(state, names, d);
    for (k, words) in DETAIL_LINES.iter().zip(lines) {
        v.texts.insert(format!("DetlRect/{k}"), words);
    }
    v.texts.insert(CAPACITY.into(), capacity_words(d));
    let lines = bucket_lines(names, d);
    let picked = part.filter(|p| *p < lines.len());
    grey_part_buttons(v, picked.and_then(|p| lines.get(p)));
    let mut bucket = Table::new("SDBucket", &[0], &[]);
    bucket.rows = lines.into_iter().map(|l| vec![l.words]).collect();
    (bucket, picked)
}

/// Where the design panel writes the design's name (the NAME box), its
/// details lines, and its capacity.
pub const DESIGN_NAME: &str = "DetlRect/@57,35";
pub const DETAIL_LINES: [&str; 5] = ["@9,58", "@9,74", "@9,90", "@9,106", "@9,122"];
pub const CAPACITY: &str = "_capacit/@38,14";
/// CLEAR QUEUED, only on CURRENT DESIGNS (`ClrQuedB`, hidden on NEW
/// DESIGN by `0x516b40`), and CONFIRM DESIGN, greyed on CURRENT DESIGNS
/// (`0x516950`).
pub const CLEAR_QUEUED: &str = "ClrQuedR";
pub const CONFIRM_AT: &str = "_confirm@273,399";

/// The design NEW DESIGN starts from as it opens (`0x517320` with
/// `0x90b084` set): a copy of the empire's last design, obsolete ones
/// included (`0x5092b0(0, -1, -1, -1)`, `0x5099a0`), its size, class and
/// mission in the boxes, a new name, and the armour line picked.
pub fn seed_new_design(state: &GameState, player: Option<EmpireId>, nd: &mut NewDesign) {
    *nd = NewDesign {
        started: true,
        part_pick: Some(0),
        ..NewDesign::default()
    };
    let Some(e) = shown_empire(state, player).and_then(|id| state.empire(id)) else {
        return;
    };
    let Some((catalog, _)) = design_catalog(state, e) else {
        return;
    };
    let Some(last) = e
        .designs
        .iter()
        .rev()
        .filter(|d| !d.deleted)
        .find_map(|d| d.data.as_deref())
    else {
        return;
    };
    let design = last.clone();
    let same = |list: &[moo3_data::ships::Component], tag: &moo3_data::ships::Tag| {
        list.iter().position(|c| {
            moo3_sim::designer::base_of(&c.item).is_some_and(|b| b.application == *tag)
        })
    };
    let hull = same(&catalog.hulls, &last.hull);
    let style = same(&catalog.styles, &last.hull_style);
    let mut d = moo3_sim::designer::Draft {
        design,
        hull,
        style,
        mission: Some(last.mission),
    };
    d.name(e.designs.len());
    nd.hull = hull.unwrap_or(0);
    nd.style = style.unwrap_or(0);
    nd.mission = last.mission;
    nd.draft = Some(d);
}

/// The NEW DESIGN tab's boxes and the design being made: its name in the
/// NAME box, its details, capacity and parts (or, while a part list is
/// open, that list). Before the tab is opened it shows what it opens on
/// ([`seed_new_design`]).
pub fn new_design_view(
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    nd: &NewDesign,
) -> Option<(View, Table)> {
    let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
    let (catalog, missions) = design_catalog(state, e)?;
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
    // The Stealth box, not ticked (the port has no stealth designs yet).
    v.checks.insert(HIDE_OBSOLETE.into(), false);
    let pick = |list: &[moo3_data::ships::Component], i: usize| {
        list.get(i).map(|c| part_name(names, c)).unwrap_or_default()
    };
    v.texts
        .insert(DESIGN_BOXES[0].into(), pick(&catalog.hulls, nd.hull));
    v.texts
        .insert(DESIGN_BOXES[1].into(), pick(&catalog.styles, nd.style));
    v.texts.insert(
        DESIGN_BOXES[2].into(),
        missions
            .get(nd.mission as usize)
            .map(|m| m.name.clone())
            .unwrap_or_default(),
    );
    // The race family's ship of the picked size turns beside them.
    let species = state
        .races
        .as_ref()
        .and_then(|r| r.race_for(e.id, e.race))
        .map_or(0, |i| i.race.species);
    let hull = nd.draft.as_ref().and_then(|d| d.hull).unwrap_or(nd.hull);
    v.models.insert(
        DESIGN_MODEL.into(),
        (
            moo3_data::model::ships_file(species, true),
            moo3_data::model::ship_object(hull),
        ),
    );
    let mut parts = Table::new("SDBucket", &[0], &[]);
    match &nd.draft {
        Some(d) if nd.adding.is_some() => {
            let k = nd.adding.unwrap_or_default();
            let heading = ADD_HEADINGS.get(k).copied().unwrap_or_default();
            parts = Table::new("SDBucket", &[0], &[heading]);
            for c in moo3_sim::designer::hand_list(&catalog, k) {
                parts.rows.push(vec![part_name(names, c)]);
            }
            v.texts.insert(DESIGN_NAME.into(), d.design.name.clone());
        }
        Some(d) => {
            parts = show_design(&mut v, state, names, &d.design, nd.part_pick).0;
            if !moo3_sim::designer::check(&d.design, &catalog) {
                v.texts.insert(
                    format!("DetlRect/{}", DETAIL_LINES[4]),
                    "Cannot be built".into(),
                );
            }
        }
        None => {
            grey_part_buttons(&mut v, None);
            if nd.failed {
                v.texts.insert(
                    format!("DetlRect/{}", DETAIL_LINES[0]),
                    "No design fits these choices".into(),
                );
            }
        }
    }
    Some((v, parts))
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
/// menus in the original, here a click steps on and a right click back),
/// Hide Obsolete and MARK OBSOLETE, by their places in `Tab10006`.
pub const DESIGN_FILTER_BOXES: [&str; 3] = ["EUINRect@63,16", "EUINRect@63,40", "EUINRect@63,64"];
pub const HIDE_OBSOLETE: &str = "_chStl";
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

/// What CURRENT DESIGNS has picked: the line of its list, the line of the
/// parts box, Hide Obsolete (ticked as it opens, `0x90b088`), and the
/// Ship Size (a place in the empire's hull list) and Mission filters
/// (ALL when none).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrentPicks {
    pub design: usize,
    pub part: usize,
    pub hide_obsolete: bool,
    pub size: Option<usize>,
    pub mission: Option<u32>,
}

impl Default for CurrentPicks {
    fn default() -> Self {
        Self {
            design: 0,
            part: 0,
            hide_obsolete: true,
            size: None,
            mission: None,
        }
    }
}

/// The designs CURRENT DESIGNS lists, by their place in the empire's
/// designs (`0x5092b0`): not deleted, not obsolete while Hide Obsolete is
/// ticked, and of the picked size and mission.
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
        .filter(|(_, d)| match (picks.size, hull) {
            (None, _) => true,
            (Some(_), Some(h)) => d.data.as_deref().is_some_and(|x| x.hull == h),
            (Some(_), None) => false,
        })
        .map(|(i, _)| i)
        .collect()
}

/// A click on CURRENT DESIGNS' filter box `target` (0 Ship Size, 1
/// Mission): the next choice, or the one before with `back`, ALL between
/// the last and the first. The list goes back to its first line.
pub fn current_filter_click(
    state: &GameState,
    player: Option<EmpireId>,
    target: usize,
    back: bool,
    picks: &mut CurrentPicks,
) {
    let Some(e) = shown_empire(state, player).and_then(|id| state.empire(id)) else {
        return;
    };
    let Some((catalog, missions)) = design_catalog(state, e) else {
        return;
    };
    let n = if target == 0 {
        catalog.hulls.len()
    } else {
        missions.len()
    };
    // ALL is place n of a ring of n + 1.
    let now = match target {
        0 => picks.size.unwrap_or(n),
        _ => picks.mission.map_or(n, |m| m as usize),
    };
    let next = if back {
        (now + n) % (n + 1)
    } else {
        (now + 1) % (n + 1)
    };
    let next = (next < n).then_some(next);
    if target == 0 {
        picks.size = next;
    } else {
        picks.mission = next.map(|m| m as u32);
    }
    picks.design = 0;
    picks.part = 0;
}

/// MARK OBSOLETE (`0x518140`): the order that flips the picked design's
/// obsolete mark (the original's AI command `0x51`).
pub fn mark_obsolete_order(
    state: &GameState,
    player: Option<EmpireId>,
    picks: CurrentPicks,
) -> Option<Command> {
    let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
    let shown = current_designs(state, e, picks);
    let i = *shown.get(picks.design.min(shown.len().checked_sub(1)?))?;
    let d = e.designs.get(i)?;
    Some(Command::SetDesignObsolete {
        design: u16::try_from(i).ok()?,
        obsolete: !d.obsolete,
    })
}

/// The CURRENT DESIGNS tab for `picks` (the last design when its line is
/// past the end): the list's names in `SR000000`, the filter boxes and
/// Hide Obsolete (`Tab10006`'s view); the picked design's name, details,
/// capacity and parts with the picked part lit, CLEAR QUEUED shown and
/// CONFIRM DESIGN greyed. Returns the panel's view and bucket, the tab's
/// view and list, the picked line and the picked part.
#[allow(clippy::type_complexity)]
pub fn current_design_view(
    state: &GameState,
    player: Option<EmpireId>,
    names: &Names,
    picks: CurrentPicks,
) -> Option<(View, Table, View, Table, Option<usize>, Option<usize>)> {
    let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
    let shown = current_designs(state, e, picks);
    let mut tab = View::default();
    let (catalog, missions) = design_catalog(state, e).unzip();
    let size = picks
        .size
        .and_then(|i| catalog.as_ref()?.hulls.get(i).map(|c| part_name(names, c)));
    let mission = picks
        .mission
        .and_then(|m| missions.as_ref()?.get(m as usize).map(|r| r.name.clone()));
    for (box_at, words) in DESIGN_FILTER_BOXES.iter().zip([size, mission, None]) {
        tab.texts
            .insert((*box_at).into(), words.unwrap_or_else(|| "ALL".into()));
    }
    tab.checks.insert(HIDE_OBSOLETE.into(), picks.hide_obsolete);
    let mut list = Table::new(CURRENT_DESIGN_LIST, &[0], &[]);
    for &i in &shown {
        list.rows.push(vec![e.designs[i].name.clone()]);
    }
    let mut v = View::default();
    v.buttons.insert(CONFIRM_AT.into(), 3);
    let line = (!shown.is_empty()).then(|| picks.design.min(shown.len() - 1));
    let Some(design) = line.and_then(|l| e.designs.get(shown[l])) else {
        grey_part_buttons(&mut v, None);
        return Some((v, Table::new("SDBucket", &[0], &[]), tab, list, None, None));
    };
    v.texts.insert(DESIGN_NAME.into(), design.name.clone());
    let Some(d) = design.data.as_deref() else {
        grey_part_buttons(&mut v, None);
        return Some((v, Table::new("SDBucket", &[0], &[]), tab, list, line, None));
    };
    let (bucket, part) = show_design(&mut v, state, names, d, Some(picks.part));
    Some((v, bucket, tab, list, line, part))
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
/// The victory overview's empire box (`SelEmpDR`, a drop-down menu in the
/// original): a click picks the next empire to analyse.
pub const ANALYSED_BOX: &str = "SelEmpDR";
pub const VICTORY_SCREEN: &str = "Victory_screen";

/// The empires `viewer` can analyse on the victory overview: itself
/// first (the original opens on the player's own empire, cthis's
/// screenshot), then those it is in contact with, in empire order.
pub fn analysable_empires(state: &GameState, viewer: EmpireId) -> Vec<EmpireId> {
    let known: Vec<EmpireId> = std::iter::once(viewer)
        .chain(
            state
                .empires
                .iter()
                .filter(|o| o.id != viewer)
                .filter(|o| {
                    state
                        .diplomacy
                        .relation(viewer, o.id)
                        .is_some_and(|r| r.contact > 0)
                })
                .map(|o| o.id),
        )
        .collect();
    known
}

/// The empire `viewer` analyses at first: itself.
pub fn analysed_empire(state: &GameState, viewer: EmpireId) -> EmpireId {
    analysable_empires(state, viewer)
        .first()
        .copied()
        .unwrap_or(viewer)
}

/// The empire after `now` (or before it, `back`) in the box's list; the
/// first when `now` is not in it.
pub fn next_analysed(state: &GameState, viewer: EmpireId, now: EmpireId, back: bool) -> EmpireId {
    let all = analysable_empires(state, viewer);
    let n = all.len();
    let next = match all.iter().position(|&e| e == now) {
        Some(i) if back => all.get((i + n - 1) % n),
        Some(i) => all.get((i + 1) % n),
        None => all.first(),
    };
    next.copied().unwrap_or(viewer)
}

/// The victory overview's view with `them` analysed, when the viewer can
/// analyse it.
pub fn victory_view(state: &GameState, player: Option<EmpireId>, them: EmpireId) -> Option<View> {
    let me = shown_empire(state, player)?;
    if !analysable_empires(state, me).contains(&them) {
        return None;
    }
    let mut view = View::default();
    victory_overview(state, me, them, &mut view);
    Some(view)
}

/// Ships an empire has in service.
fn ship_count(state: &GameState, e: EmpireId) -> usize {
    state
        .fleets
        .ships
        .iter()
        .filter(|s| s.owner == e && !s.gone)
        .count()
}

/// The victory overview: on the left, the analysed empire's species,
/// government, Senate seat, interest rate and strongest friends and worst
/// enemies among those it has met; on the right, the viewer's relation
/// with it and its own unrest; above, the ships each has. What the sim
/// does not track yet (power rank, labour policy, the heavy foot of
/// government, rules of engagement) shows as "-".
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

/// The task forces the player could send on an Antaran expedition:
/// active, at a star, not already on one.
pub fn expedition_candidates(state: &GameState, me: EmpireId) -> Vec<moo3_core::TaskForceId> {
    let away: Vec<_> = state
        .antarans
        .expeditions
        .iter()
        .map(|x| x.task_force)
        .collect();
    state
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.owner == me && t.active() && t.travel.is_none() && !away.contains(&t.id))
        .map(|t| t.id)
        .collect()
}

/// What the STATUS tab shows: the victory conditions (other empires
/// still on the map, the player's share of the senate's votes; the port
/// keeps no victory points), who holds each Antaran X, the task force
/// picked to send on an expedition, and the player's expeditions by
/// phase.
pub fn victory_status(
    state: &GameState,
    player: Option<EmpireId>,
    expedition: Option<moo3_core::TaskForceId>,
) -> ScreenContent {
    let mut c = ScreenContent::default();
    let Some(me) = shown_empire(state, player) else {
        return c;
    };
    let t = &mut c.view.texts;
    let others = state
        .empires
        .iter()
        .filter(|e| e.alive && e.id.0 > 0 && e.id != me)
        .count();
    t.insert("CivsLftR".into(), others.to_string());
    let votes = |id: EmpireId| state.senate.votes.get(id.0 as usize).copied().unwrap_or(0);
    let total: i64 = state.senate.votes.iter().sum();
    let share = if total > 0 {
        format!("{}%", votes(me) * 100 / total)
    } else {
        "-".into()
    };
    t.insert("VotePctR".into(), share);
    for k in ["VctScreR", "VictPosR"] {
        t.insert(k.into(), "-".into());
    }
    let name = |id: EmpireId| state.empire(id).map(|e| e.name.clone()).unwrap_or_default();
    for (k, holders) in state.antarans.holders.iter().enumerate() {
        let words = if holders.contains(&me) {
            "Recovered".to_owned()
        } else if let Some(first) = holders.first() {
            format!("Recovered by {}", name(*first))
        } else {
            "Not Discovered".to_owned()
        };
        // The original's box names each X and who holds it; the
        // layout's copy of what an X does is not shown (cthis's
        // screenshots of the STATUS tab, QA report v16).
        t.insert(format!("AntrnX{k}R#2"), words);
        t.insert(format!("AntrnX{k}R#3"), String::new());
    }
    let tf_name = |id: moo3_core::TaskForceId| {
        state
            .fleets
            .task_forces
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.name.clone())
            .unwrap_or_default()
    };
    let picked = expedition
        .filter(|id| expedition_candidates(state, me).contains(id))
        .map_or_else(|| "None".to_owned(), tf_name);
    t.insert(EXPEDITION_BOX.into(), picked);
    let rows = [
        ("OutbondR", moo3_sim::antarans::phase::TRAVEL),
        ("DstinatR", moo3_sim::antarans::phase::DESTINATION),
        ("ArcheolR", moo3_sim::antarans::phase::ARCHEOLOGY),
        ("InbondR", moo3_sim::antarans::phase::INBOUND),
    ];
    // The table's first column is ACTIVITY in the original, and only
    // the phases with an expedition in them have a line.
    t.insert("Header1".into(), "ACTIVITY".into());
    for (rect, phase) in rows {
        let names: Vec<String> = state
            .antarans
            .expeditions
            .iter()
            .filter(|x| x.empire == me && x.phase == phase)
            .map(|x| tf_name(x.task_force))
            .collect();
        if names.is_empty() {
            c.view.hide.push(rect.into());
        }
        let t = &mut c.view.texts;
        t.insert(format!("{rect}/TFsListR@100,0"), names.join(", "));
    }
    c
}

/// The next task force the expedition box offers (`back`: the one
/// before), or none when there is none to send.
pub fn next_expedition(
    state: &GameState,
    me: EmpireId,
    now: Option<moo3_core::TaskForceId>,
    back: bool,
) -> Option<moo3_core::TaskForceId> {
    let list = expedition_candidates(state, me);
    if list.is_empty() {
        return None;
    }
    let n = list.len();
    let i = now.and_then(|id| list.iter().position(|t| *t == id));
    let next = match (i, back) {
        (None, false) => 0,
        (None, true) => n - 1,
        (Some(i), false) => (i + 1) % n,
        (Some(i), true) => (i + n - 1) % n,
    };
    list.get(next).copied()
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
/// The graph's rect (`PwGrfRct`), its X scroll bar and the Y scale's,
/// the Show Grid box and the turn arrows.
pub const GRAPH_RECT: &str = "PwGrfRct";
pub const Y_SCALE_DOWN: &str = "DecYAxsR";
pub const Y_SCALE_UP: &str = "IncYAxsR";
pub const SHOW_GRID: &str = "DspGridR";
pub const TURN_BACK: &str = "2PrvTrnR";
pub const TURN_ON: &str = "2NxtTrnR";
pub const GRAPH_BY: &str = "GraphByR";

/// How the player has set the HISTORY tab: what it graphs, the turn its
/// data box shows (none: this one), the Y scale (`0x8fb5c8`, 0.01 to 6),
/// the grid (`0x8fb5cc`, on at first) and the empires taken off the graph.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryView {
    pub by: usize,
    pub turn: Option<u32>,
    pub scale: f32,
    pub grid: bool,
    pub hidden: Vec<EmpireId>,
}

impl Default for HistoryView {
    fn default() -> Self {
        Self {
            by: 0,
            turn: None,
            scale: 1.0,
            grid: true,
            hidden: Vec::new(),
        }
    }
}

impl HistoryView {
    /// The turn the data box shows, 1 to this one.
    pub fn shown_turn(&self, state: &GameState) -> u32 {
        let now = state.turn + 1;
        self.turn.unwrap_or(now).clamp(1, now)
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
    }

    /// A Y scale arrow (`0x460af0`): 0.01, 0.1 with Shift, 1 with Ctrl,
    /// back to 1 with both; kept from 0.01 to 6.
    pub fn step_scale(&mut self, back: bool, shift: bool, ctrl: bool) {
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
    them: EmpireId,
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
    let Some(e) = state.empire(them) else {
        return c;
    };
    let race = state
        .races
        .as_ref()
        .and_then(|r| r.race(e.race))
        .map_or_else(|| "-".into(), |r| r.race.name.clone());
    t.insert("EmpRaceR#2".into(), race);
    // The figures are the snapshot after the turn's place (`0x6b9d90`,
    // turn + 1), whether they were met that of the turn itself (`0x6b9e50`).
    let id = them.0 as usize;
    let history = &state.events.history;
    let met = history
        .get(turn as usize - 1)
        .is_some_and(|s| met_by(s, viewer, them));
    let snap = history
        .get(turn as usize)
        .filter(|_| met && id < moo3_sim::events::SLOTS);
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
        turn_x: h.shown_turn(state) as f32 * GRAPH_TURN,
        ..Default::default()
    };
    let mut top = 0.0f32;
    let mut points: Vec<([u8; 3], Vec<[f32; 2]>)> = Vec::new();
    for them in history_empires(state, viewer) {
        let id = them.0 as usize;
        if h.hidden.contains(&them) || id >= moo3_sim::events::SLOTS {
            continue;
        }
        let c = crate::scene::empire_color(state, them);
        let colour = [c[0], c[1], c[2]].map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8);
        let mut line = Vec::new();
        for (k, s) in state.events.history.iter().enumerate() {
            // The k-th snapshot is turn k + 1; the newest is not drawn.
            let turn = k as u32 + 1;
            if turn > now || !met_by(s, viewer, them) {
                continue;
            }
            let y = (graphed(s, id, by) * unit).round();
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
        if !line.is_empty() {
            points.push((colour, line));
        }
    }
    let height = (top + 25.0).max(rect[1]);
    g.size = [(now as f32 * GRAPH_TURN).max(rect[0]), height];
    g.lines = points
        .into_iter()
        .map(|(c, l)| (c, l.into_iter().map(|[x, y]| [x, height - y]).collect()))
        .collect();
    let mut n = GRAPH_TURNS_NUMBERED;
    while n as f32 * GRAPH_TURN <= g.size[0] {
        g.columns.push((n as f32 * GRAPH_TURN, n.to_string()));
        n += GRAPH_TURNS_NUMBERED;
    }
    let spacing = GRAPH_STEP[by] * unit;
    let count = ((top + 25.0) / spacing).round() as i64;
    for k in 1..=count {
        let value = GRAPH_STEP[by] * k as f32;
        g.rows
            .push((height - k as f32 * spacing, format!("{value}")));
    }
    g
}

/// The HISTORY tab's list of empires (`EmprsLst`, rows of `EmprsTmp`, 25
/// high): the viewer and every empire it has met, each with its box to
/// graph it (ticked) and its flag in its colour. The analysed one is lit.
pub const HISTORY_LIST: &str = "EmprsRct";
pub const HISTORY_ROW: &str = "EmprsTmp";
pub const HISTORY_ROW_STEP: f32 = 25.0;
pub const HISTORY_ROWS: usize = 6;

/// The HISTORY tab's empires: the viewer first, then those it has met.
pub fn history_empires(state: &GameState, viewer: EmpireId) -> Vec<EmpireId> {
    let mut out = vec![viewer];
    out.extend(diplomacy_empires(state, viewer));
    out
}

/// A row of the HISTORY tab's list.
pub fn history_row(state: &GameState, id: EmpireId, picked: bool) -> View {
    let mut v = View::default();
    let Some(e) = state.empire(id) else {
        return v;
    };
    v.texts.insert(HISTORY_ROW.into(), e.name.clone());
    v.checks.insert("IncEmprR".into(), true);
    v.pictures
        .insert("EmprFlgR".into(), format!("pflag{:02}_g", e.flag));
    let c = crate::scene::empire_color(state, id);
    v.tints.insert(
        "EmprFlgR".into(),
        [c[0], c[1], c[2]].map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8),
    );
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

fn victory_overview(state: &GameState, me: EmpireId, them: EmpireId, view: &mut View) {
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
            view.tints
                .insert(format!("{rect}/c4black_wb_1pb"), [255, 255, 255]);
        }
    }
    let empire = |id: EmpireId| state.empires.get(id.0 as usize);
    let mut set = |k: &str, v: String| {
        view.texts.insert(k.into(), v);
    };
    if let Some(t) = empire(them) {
        set("SelEmpDR", t.name.clone());
        let species = state
            .races
            .as_ref()
            .and_then(|r| r.race(t.race))
            .map(|r| r.race.name.clone());
        set("SpeciesR#2", species.unwrap_or_else(|| "-".into()));
        let gov = moo3_sim::government::NAMES.get(t.government as usize);
        set("GovTypeR#2", gov.map_or("-", |g| *g).into());
        let seat = if state.senate.sits(them) {
            "Member"
        } else {
            "Not a member"
        };
        set("OrSnStsR#2", seat.into());
        let rate = moo3_sim::spending::debt_rate().to_f64() * 100.0;
        set("IntRateR#2", format!("{rate:.0}%"));
        // Who it likes most and least, best first and worst first.
        // Allies are those in alliance with it, enemies those at war with
        // it, best and worst first; with none, "None" (cthis's screenshots
        // of the original).
        let mut met: Vec<(i32, usize, String)> = state
            .empires
            .iter()
            .filter(|o| o.id != them)
            .filter_map(|o| {
                let r = state.diplomacy.relation(them, o.id)?;
                (r.contact > 0).then(|| (r.relation, relation_level(r), o.name.clone()))
            })
            .collect();
        met.sort();
        let worst: Vec<_> = met
            .iter()
            .filter(|m| m.1 == 5)
            .take(3)
            .map(|m| m.2.clone())
            .collect();
        let best: Vec<_> = met
            .iter()
            .rev()
            .filter(|m| m.1 == 0)
            .take(3)
            .map(|m| m.2.clone())
            .collect();
        // The layout's three name texts share one place, so the label's
        // own text carries the names on its next line.
        for (rect, label, names) in [
            ("StgAllsR", "Strongest Allies:", best),
            ("WrtEnesR", "Worst Enemies:", worst),
        ] {
            let list = if names.is_empty() {
                "None".to_string()
            } else {
                names.join(", ")
            };
            set(rect, format!("{label}/p{list}"));
            for i in 2..=4 {
                set(&format!("{rect}#{i}"), String::new());
            }
        }
    }
    for k in ["PwerGrfR#2", "RulsEngR#2"] {
        set(k, "-".into());
    }
    // Its war footing (the budget's Military-Political Economy), forced
    // labour (not in the sim: the original's start, Allowed) and Heavy
    // Foot, as the original shows them for any empire.
    if let Some(t) = empire(them) {
        let footing = WAR_FOOTINGS.get(usize::from(t.war_footing)).copied();
        set("M-PEconR#2", footing.unwrap_or("-").into());
        set("FLUPolcR#2", "Allowed".into());
        set("HFOGLvlR#2", format!("{:.1}", t.heavy_foot.to_f64()));
    }
    let relation = (them != me)
        .then(|| state.diplomacy.relation(me, them))
        .flatten();
    // About itself, the original says N/A.
    let none = if them == me { "N/A" } else { "-" };
    set(
        "CurrRelR#2",
        relation.map_or(none.into(), |r| r.relation.to_string()),
    );
    set("CRelStaR#2", relation.map_or(none, stance_label).into());
    set("CsBlEmpR#2", none.into());
    let worst = state
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|s| &s.planets)
        .filter(|p| p.owner == Some(me))
        .flat_map(|p| &p.body.regions)
        .map(|r| r.unrest_state)
        .max();
    set("UnrestLR#2", worst.map_or("-", unrest_name).into());
    // The layout names the Heavy Foot line UnrestLR too.
    let foot = empire(me).map_or("-".into(), |e| format!("{:.1}", e.heavy_foot.to_f64()));
    set("UnrestLR@16,125#2", foot);
    view.values
        .insert("Ours: %numShips%".into(), ship_count(state, me).to_string());
    view.values.insert(
        "Theirs: %numShips%".into(),
        ship_count(state, them).to_string(),
    );
}

/// The races' picture codes, in the order of `moo3.exe`'s picture tables
/// (`pic_cyn_off` to `pic_ant_off` at `0x8f53b0`, `pic_mtx_cyn_sm` on at
/// `0x8f5a8c`): alphabetical, the Antarans last.
pub const RACE_CODES: [&str; 17] = [
    "cyn", "eol", "evo", "gre", "hum", "ims", "ith", "kla", "mek", "nom", "psi", "raa", "sak",
    "sil", "tac", "tri", "ant",
];

/// An empire's race picture code (`hum`): the first three letters of its
/// race's name in the rules (`HUMAN`, `TACHDI`).
pub fn race_code(state: &GameState, id: EmpireId) -> Option<&'static str> {
    let e = state.empire(id)?;
    let race = state.races.as_ref()?.race_for(id, e.race)?.race;
    let low = race.name.to_ascii_lowercase();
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

/// One empire's box in the DIPLOMACY in-box (`0x4355a0` clones
/// `DipEmprR` for each empire in contact): its race picture, lit
/// (`pic_hum_on`) while its messages wait, the colour of the relation
/// round it, and how many messages wait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxBox {
    pub empire: EmpireId,
    pub picture: Option<String>,
    pub colour: [u8; 3],
    pub messages: usize,
}

/// The in-box's boxes are 85 by 70, stacked in rows across `DipEmpsR`
/// five apart.
pub const INBOX_BOX: &str = "DipEmprR";
pub const INBOX_STEP: [f32; 2] = [90.0, 75.0];
pub const INBOX_SIZE: [f32; 2] = [85.0, 70.0];
pub const INBOX_COLUMNS: usize = 8;

/// The in-box's boxes, in the order of [`diplomacy_empires`].
pub fn inbox_boxes(state: &GameState, me: EmpireId) -> Vec<InboxBox> {
    diplomacy_empires(state, me)
        .into_iter()
        .map(|t| {
            let messages = read_from(state, me, t).len();
            let lit = if messages > 0 { "on" } else { "off" };
            let level = state.diplomacy.relation(me, t).map_or(3, relation_level);
            InboxBox {
                empire: t,
                picture: race_code(state, t).map(|c| format!("pic_{c}_{lit}")),
                colour: relation_colour(level),
                messages,
            }
        })
        .collect()
}

/// The in-box box under `q`, by its place in [`inbox_boxes`].
pub fn inbox_box_at(list_at: [f32; 2], q: [f32; 2]) -> Option<usize> {
    let d = [q[0] - list_at[0], q[1] - list_at[1]];
    if d[0] < 0.0 || d[1] < 0.0 {
        return None;
    }
    let (col, row) = (
        (d[0] / INBOX_STEP[0]) as usize,
        (d[1] / INBOX_STEP[1]) as usize,
    );
    let inside = d[0] - col as f32 * INBOX_STEP[0] < INBOX_SIZE[0]
        && d[1] - row as f32 * INBOX_STEP[1] < INBOX_SIZE[1];
    (col < INBOX_COLUMNS && inside).then_some(row * INBOX_COLUMNS + col)
}

/// How the foreign office's legend names a relation.
pub fn stance_label(r: &moo3_sim::diplomacy::Relation) -> &'static str {
    use moo3_sim::diplomacy::{Stance, FULL_ALLIANCE};
    match r.stance {
        Stance::War => "At War",
        Stance::EnforcedPeace => "Enforced Peace",
        Stance::Treaty if r.treaty.as_ref().is_some_and(|t| t.kind == FULL_ALLIANCE) => "Alliance",
        Stance::Treaty => "Non-Aggression Pact",
        Stance::Neutral if !r.trade.is_empty() => "Trade Agreement",
        Stance::Neutral => "Diplomatic Channels",
    }
}

/// The foreign office matrix (`0x4368f0`): the player's empire in the
/// middle with its race's large picture and, in the cells around it,
/// each empire it is in contact with, by its race's small picture and
/// its name, joined to the middle by a line in its relation's colour.
/// Unused cells and their lines are left out.
fn foreign_office(state: &GameState, me: EmpireId, view: &mut View) {
    const CELLS: usize = 16;
    if !senate_tab_open(state, me) {
        view.buttons.insert(SENATE_BUTTON.into(), 3);
    }
    if let Some(e) = state.empires.get(me.0 as usize) {
        view.texts.insert("EmpNameR".into(), e.name.clone());
    }
    if let Some(c) = race_code(state, me) {
        view.pictures
            .insert("RacePicR".into(), format!("pic_mtx_{c}_lg"));
    }
    // The legend's lines in their relations' colours (`0x43745c`).
    for level in 0..6 {
        view.tints
            .insert(format!("FoMtrxL{level}"), relation_colour(level));
    }
    let known = state.empires.iter().filter(|o| o.id != me).filter_map(|o| {
        let r = state.diplomacy.relation(me, o.id)?;
        (r.contact > 0).then_some((o, r))
    });
    // The drop-downs show the empire in the middle and the first way to
    // pick the list (`FODRCS00`, "I have an alliance with"), as cthis's
    // screenshot of the original; with no more empires than cells, next
    // and previous are greyed.
    if let Some(e) = state.empires.get(me.0 as usize) {
        view.texts.insert("MatrxCnR".into(), e.name.clone());
    }
    view.texts
        .insert("ShowCvDR".into(), "I have an alliance with".into());
    let known: Vec<_> = known.collect();
    view.buttons.insert("PrvRcesR".into(), 3);
    if known.len() <= CELLS {
        view.buttons.insert("NxtRcesR".into(), 3);
    }
    let mut used = 0;
    for (cell, (other, r)) in known.into_iter().take(CELLS).enumerate() {
        // The cell names the empire (`EmpNameT`); its relation shows in
        // its line's colour.
        view.texts
            .insert(format!("MtrxRc{cell:02}"), other.name.clone());
        if let Some(c) = race_code(state, other.id) {
            view.pictures
                .insert(format!("MtrxRc{cell:02}"), format!("pic_mtx_{c}_sm"));
        }
        view.tints.insert(
            format!("RelLineR#{}", cell + 1),
            relation_colour(relation_level(r)),
        );
        used = cell + 1;
    }
    // The n-th line runs from the middle to the n-th cell.
    for cell in used..CELLS {
        view.hide.push(format!("MtrxRc{cell:02}"));
        view.hide.push(format!("RelLineR#{}", cell + 1));
    }
}

/// The finance ledger's figures for `empire` (`0x420b50`, `0x420c40`):
/// seven kinds of income and nine of expenses, by the lines of `BFINC`
/// and `BFEXP`. What the port does not have yet (the economy's robots,
/// scrapping) is 0.
pub fn ledger(state: &GameState, empire: EmpireId) -> ([i64; 7], [i64; 9]) {
    let Some(e) = state.empire(empire) else {
        return ([0; 7], [0; 9]);
    };
    let l = &e.ledger;
    let income = [
        l.taxes,
        e.trade_income.max(0),
        l.senate_trade,
        // Tribute received over the game (`+0x33c`).
        e.tribute_received,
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
    // A trade deficit plus item 7, the tribute paid over the game.
    let tribute = (-e.trade_income).max(0) + e.tribute_item;
    let interest = (-l.debt_interest).max(0);
    // The budget tab's items: military grants (1), additional research
    // (2), grants to planets (0) and unrest (3).
    let item = |i: usize| e.budget_items[i];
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
/// is left out, as the original does.
fn ledger_table(rect: &'static str, lines: &[String], figures: &[i64], total: &str) -> Table {
    let mut t = Table::new(rect, &[40, 720], &["", ""]);
    for (i, &v) in figures.iter().enumerate().filter(|(_, v)| **v >= 0) {
        let name = lines
            .get(i)
            .cloned()
            .unwrap_or_else(|| format!("{}", i + 1));
        t.rows.push(vec![name, v.to_string()]);
    }
    let sum: i64 = figures.iter().filter(|v| **v >= 0).sum();
    t.rows.push(vec![total.to_owned(), sum.to_string()]);
    t
}

/// The finance screen's two ledgers and its four balances (`0x422b30`).
fn finance(state: &GameState, e: &moo3_sim::empire::Empire, names: &Names, c: &mut ScreenContent) {
    let (income, expenses) = ledger(state, e.id);
    let total_in: i64 = income.iter().filter(|v| **v >= 0).sum();
    let total_out: i64 = expenses.iter().filter(|v| **v >= 0).sum();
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
        c.view.values.insert(template.into(), v.to_string());
    }
    c.tables.push(ledger_table(
        "budLIncR",
        &names.income_lines,
        &income,
        &names.totals[0],
    ));
    c.tables.push(ledger_table(
        "budLExpR",
        &names.expense_lines,
        &expenses,
        &names.totals[1],
    ));
}

/// The planets `empire` owns, by star and orbit.
pub const PLANETS_SCREEN: &str = "Planets_Screen";
/// The planets screen's PRIMARY and SECONDARY sort boxes (drop-down menus
/// in the original), its list, and the port's names for the orders it can
/// sort in (the original's own menu entries are not traced).
pub const PLANET_SORT_BOXES: [&str; 2] = ["plsSorRP", "plsSorRS"];
pub const PLANET_LIST: &str = "plsDSRct";
pub const PLANET_SORTS: [&str; 7] = [
    "None",
    "Planet",
    "Population",
    "Food",
    "Minerals",
    "Industry",
    "Unrest",
];

/// Two planets compared by sort `by` (an index into [`PLANET_SORTS`]):
/// names A to Z, figures and unrest largest first.
fn compare_planets(a: &PlanetRow, b: &PlanetRow, by: usize) -> std::cmp::Ordering {
    match by {
        1 => a.name.cmp(&b.name),
        2 => b.people.cmp(&a.people),
        3 => b.food.cmp(&a.food),
        4 => b.minerals.cmp(&a.minerals),
        5 => b.industry.cmp(&a.industry),
        6 => b.unrest_state.cmp(&a.unrest_state),
        _ => std::cmp::Ordering::Equal,
    }
}

/// The planets screen: its list sorted by `sort` (primary, then
/// secondary), the boxes naming the sorts, and each line's star.
pub fn planets_list(
    state: &GameState,
    empire: EmpireId,
    sort: [usize; 2],
    filters: u8,
) -> (View, Table, Vec<(usize, u8)>) {
    let mut rows = known_planet_rows(state, empire);
    rows.retain(|r| planet_passes(state, empire, r, filters));
    rows.sort_by(|a, b| {
        compare_planets(a, b, sort[0]).then_with(|| compare_planets(a, b, sort[1]))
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
    for (k, s) in PLANET_SORT_BOXES.iter().zip(sort) {
        let name = PLANET_SORTS.get(s).copied().unwrap_or_default();
        view.texts.insert((*k).into(), name.into());
    }
    (view, t, rows.iter().map(|r| (r.star, r.orbit)).collect())
}

/// The planets screen's DETAILS box (`plsShowR`, a drop-down menu in the
/// original; here a click steps on and a right click back), its choices,
/// and its VIEW BY box, whose one choice is Dominant.
pub const PLANET_DETAILS_BOX: &str = "plsShowR";
pub const PLANET_VIEW_BOX: &str = "plsSorRV";
/// The DETAILS box's next choice (`back`: the one before).
pub fn next_planet_details(now: usize, back: bool) -> usize {
    let n = PLANET_DETAILS.len();
    if back {
        (now + n - 1) % n
    } else {
        (now + 1) % n
    }
}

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
/// is a system where the empire holds a planet; an enemy is an empire at
/// war with it with a task force at the star. "Similar Environment" keeps
/// planets of climate class Paradise to Habitable for the empire's race
/// (an approximation: the original's rule is not traced yet).
fn planet_passes(state: &GameState, me: EmpireId, r: &PlanetRow, filters: u8) -> bool {
    let on = |k: u8| filters & (1 << k) != 0;
    let enemy_here = || {
        state.fleets.task_forces.iter().any(|tf| {
            tf.star.0 as usize == r.star
                && tf.travel.is_none()
                && tf.owner != me
                && state
                    .diplomacy
                    .relation(me, tf.owner)
                    .is_some_and(|rel| rel.stance == moo3_sim::diplomacy::Stance::War)
        })
    };
    let mine_in_system = || {
        state
            .galaxy
            .systems
            .get(r.star)
            .and_then(Option::as_ref)
            .is_some_and(|s| s.planets.iter().any(|p| p.owner == Some(me)))
    };
    let similar = || {
        let Some(rules) = state.races.as_deref() else {
            return false;
        };
        let (Some(e), Some(p)) = (state.empire(me), planet_at(state, r.star, r.orbit)) else {
            return false;
        };
        rules.race_for(e.id, e.race).is_some_and(|info| {
            moo3_sim::population::climate_class(&rules.population, &p.body, info.habitability) <= 2
        })
    };
    (!on(0) || r.unrest_state >= 4 && r.owner == Some(me))
        && (!on(1) || (1..=3).contains(&r.unrest_state) && r.owner == Some(me))
        && (!on(2) || r.owner.is_none())
        && (!on(3) || r.owner == Some(me))
        && (!on(4) || !enemy_here())
        && (!on(5) || mine_in_system())
        && (!on(6) || similar())
        && (!on(7) || r.owner == Some(me) && enemy_here())
}

fn planet_at(state: &GameState, star: usize, orbit: u8) -> Option<&moo3_sim::system::Planet> {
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
    // One list in system order, each system's planets by orbit, the
    // empire's own among the rest (`0x4ce690`): the original's turn-1
    // list starts with the home system's first planet, not the homeworld.
    out.sort_by_key(|r| (r.star, r.orbit));
    out
}

/// The planets screen's order buttons (`PlsOrder`), by their words.
pub const PLANET_ORDERS: [&str; 3] = ["Send Colony Ship", "Send Outpost Ship", "Set Migration"];

/// The order a planets screen button gives for the picked planet:
/// - Send Colony Ship and Send Outpost Ship send the first idle colony
///   task force of the viewer's that carries that kind of pod (colony or
///   outpost) to settle it (order 73), when no one holds it as far as the
///   viewer knows and nothing is on its way already;
/// - Set Migration makes it a migration target (order 36), or stops it
///   where it is one already.
pub fn planet_order(
    state: &GameState,
    viewer: EmpireId,
    button: usize,
    (star, orbit): (usize, u8),
    queued: &[Command],
) -> Option<Command> {
    let at = moo3_core::StarId(u32::try_from(star).ok()?);
    let p = planet_at(state, star, orbit)?;
    if button == 2 {
        let bit = 1u32.checked_shl(viewer.0)?;
        let on = p.migration_targets & bit == 0;
        return Some(Command::SetMigrationTarget {
            star: at,
            orbit,
            on,
        });
    }
    if moo3_sim::fog::view(p, viewer)
        .surface
        .and_then(|s| s.owner)
        .is_some()
        || settling(state, star, orbit, viewer, queued)
    {
        return None;
    }
    let designs = &state.empire(viewer)?.designs;
    let carries = |tf: moo3_core::TaskForceId| {
        state.fleets.ships.iter().any(|s| {
            s.task_force == Some(tf)
                && !s.gone
                && designs.get(usize::from(s.design)).is_some_and(|d| {
                    if button == 0 {
                        d.colony_pods > 0
                    } else {
                        d.outpost_pods > 0
                    }
                })
        })
    };
    let busy = |id: moo3_core::TaskForceId| {
        queued
            .iter()
            .any(|c| matches!(c, Command::Colonize { task_force, .. } if *task_force == id))
    };
    let tf = state.fleets.task_forces.iter().find(|t| {
        t.owner == viewer
            && t.active()
            && t.mission == moo3_sim::fleet::COLONY_TASK_FORCE
            && t.colonize.is_none()
            && !busy(t.id)
            && carries(t.id)
    })?;
    Some(Command::Colonize {
        task_force: tf.id,
        star: at,
        orbit,
    })
}

/// A sort box's next choice (`back`: the one before).
pub fn next_planet_sort(now: usize, back: bool) -> usize {
    let n = PLANET_SORTS.len();
    if back {
        (now % n + n - 1) % n
    } else {
        (now + 1) % n
    }
}

/// The planets screen's line template (`PlanStat2`, root `PlanStat`,
/// 716 by 79) and how far apart its lines sit: each line's bottom border
/// is the next one's top.
pub const PLANET_LINE: &str = "PlanStat2";
pub const PLANET_LINE_STEP: f32 = 77.0;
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
    pub climate: Option<([i64; 2], usize)>,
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

/// The DETAILS menu's choices, in the original's order (`0x4cbc60`'s
/// switch, strings `PLSSDE…`). A planet not the viewer's always shows
/// Special.
pub const PLANET_DETAILS: [&str; 5] = [
    "Build Queue",
    "Special",
    "Economic",
    "Classification",
    "Military",
];
/// The planets screen's tabs (`SMRTAPTR` targets): INFORMATION, and
/// LOCATION with its map, laid out in `PlanHold` of the screen's
/// LOCATION layout. The map's black box, and the scale of the galaxy map
/// in it (`0x4cc5e9`: 0.65), which sizes its star pictures and its
/// parsecs: the main map's opening 6 pixels a parsec times 0.65.
pub const PLANETS_INFORMATION: &str = "Planets_Info2";
pub const PLANETS_LOCATION: &str = "Planets_Location";
pub const PLANETS_LOCATION_SCREEN: &str = "Planets_Screen_Location";
pub const PLANETS_MAP: &str = "plsLocG1";
pub const PLANETS_MAP_STAR: f32 = 0.65;
pub const PLANETS_MAP_ZOOM: f32 = 6.0 * PLANETS_MAP_STAR;
/// How much larger the LOCATION map's star pictures are than 0.65 of the
/// main map's opening size, measured on cthis's `Planets_location.png`.
pub const PLANETS_MAP_GLOW: f32 = 1.1;

const PLANET_DETAIL_TEMPLATES: [&str; 5] = [
    "PlanStat_Det_Queue",
    "PlanStat_Det_Special",
    "PlanStat_Det_Econ",
    "PlanStat_Det_Class",
    "PlanStat_Det_Military",
];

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

/// A number with commas between thousands.
fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        out.insert(0, '-');
    }
    out
}

/// The line for the planet at `orbit` of `star`, as `me` sees it, with
/// details choice `details` (an index into [`PLANET_DETAILS`]).
pub fn planet_line(
    state: &GameState,
    me: EmpireId,
    names: &Names,
    (star, orbit): (usize, u8),
    details: usize,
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
    let empire = state.empire(me);
    let info = rules
        .zip(empire)
        .and_then(|(r, e)| r.race_for(e.id, e.race));
    let class = rules
        .zip(info)
        .map(|(r, i)| moo3_sim::population::climate_class(&r.population, b, i.habitability));
    let people: f64 = b.regions.iter().map(|r| r.population.to_f64()).sum();
    let most = rules.zip(info).map_or(0.0, |(r, i)| {
        i.limit(&r.population, p).to_f64() * b.regions.len() as f64
    });
    let mut line = PlanetLine {
        star,
        orbit,
        climate: (!b.destroyed).then(|| {
            let [t, a] = moo3_sim::population::climate(b);
            ([t.round(), a.round()], usize::from(p.variant))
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
    // The ring round the picture: how full the planet is, in twentieths
    // (`0x4c9120`, `pic_planetringsm_NN`); none on an empty planet.
    if people > 0.0 && most > 0.0 {
        let n = ((people / most * 20.0) as usize).min(19);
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
    // The species line and the dominant people's share are not ported
    // (the race's display names are not traced); they stay empty.
    v.texts.insert(format!("{pop}/@3,37"), String::new());
    if status <= 1 && people > 0.0 {
        let theirs: f64 = b
            .regions
            .iter()
            .filter(|r| r.people.is_none())
            .map(|r| r.population.to_f64())
            .sum();
        let pct = (theirs / people * 100.0).round() as i64;
        v.texts.insert(
            format!("{pop}/@4,53"),
            word("PLSRDPPC", "%value%%% of population")
                .replace("%value%", &pct.to_string())
                .replace("%%", "%"),
        );
    } else {
        v.texts.insert(format!("{pop}/@4,53"), String::new());
    }
    // The middle column (`0x4c9e70`).
    let m = &mut line.middle_view;
    if status == 0 {
        line.middle = "PlStInha";
        let e = &p.economy;
        let n = |f: moo3_core::Fixed| (f.to_f64().round() as i64).to_string();
        let item = "plstRItm";
        m.texts
            .insert(format!("{item}/@44,51"), format!("AU {}", grouped(e.au)));
        let need_food = e.bio_food_needed;
        let need_minerals = e.mineral_food_needed + e.industry_minerals_wanted;
        let colour = |made: moo3_core::Fixed, need: moo3_core::Fixed| {
            if need <= moo3_core::Fixed::ZERO {
                None
            } else if made > need {
                Some(GREEN)
            } else if made == need {
                Some(YELLOW)
            } else {
                Some(RED)
            }
        };
        let cells = [
            ("EUINRect@6,1/@1,24", n(e.bio), colour(e.bio, need_food)),
            (
                "EUINRect@40,1/@1,24",
                n(e.minerals),
                colour(e.minerals, need_minerals),
            ),
            ("EUINRect@73,1/@1,24", n(e.industry), None),
            ("EUINRect@105,1/@1,24", n(e.research), None),
        ];
        for (k, words, c) in cells {
            m.texts.insert(k.into(), words);
            if let Some(c) = c {
                m.colours.insert(k.into(), c);
            }
        }
        if e.au > 0 {
            m.colours.insert(format!("{item}/@44,51"), CYAN);
        }
        // Unrest (`0x4c9a70`): the regions' average and the worst state's
        // picture.
        let regions = b.regions.len().max(1) as f64;
        let unrest: f64 = b.regions.iter().map(|r| r.unrest.to_f64()).sum::<f64>() / regions;
        m.texts.insert(
            "plstRUnr/@0,53".into(),
            word("PLSRUNRE", "Unrest: %value%")
                .replace("%value%", &(unrest.round() as i64).to_string()),
        );
        let worst = b.regions.iter().map(|r| r.unrest_state).max().unwrap_or(0);
        let icon = match worst {
            0 => "ico_plnts_stable",
            1..=3 => "ico_plnts_unrest",
            _ => "ico_plnts_revolt",
        };
        m.pictures.insert("plstRUnr/EUINRect".into(), icon.into());
        // The picture sits at its own size in the middle of its box.
        m.placed.push("EUINRect".into());
    } else {
        line.middle = "PlStUnin";
        let fertility = rules.zip(class).map(|(r, c)| {
            let levels: Vec<usize> = b
                .regions
                .iter()
                .map(|g| moo3_sim::economy::fertility_level(&r.population, g.ecosystem, c))
                .collect();
            let sum: usize = levels.iter().sum();
            (sum as f64 / levels.len().max(1) as f64).round() as usize
        });
        let fertility_words = names.strings.list("PLFRT").unwrap_or_default();
        let gravity_colour = rules.zip(info).map(|(r, i)| {
            let f = moo3_sim::economy::gravity_factor(&r.dea, b.gravity, i.gravity).to_f64();
            if f >= 0.9 {
                GREEN
            } else if f >= 0.7 {
                YELLOW
            } else {
                RED
            }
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
                rating(&names.mineral_ratings, b.minerals),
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
            let designs = empire.map(|e| &e.designs);
            let military = match p.ship_queue.first() {
                Some(it) => {
                    let name = designs
                        .and_then(|d| d.get(usize::from(it.design)))
                        .map_or_else(|| "Ship".to_owned(), |d| d.name.clone());
                    word("PLSRBLDQ", "- %buildItem%, %numTurns% trn.")
                        .replace("%buildItem%", &name)
                        .replace("%numTurns%", &it.turns.max(1).to_string())
                }
                None => word("PLSRBQME", "- Military Queue Empty"),
            };
            let planetary = match p.planet_queue.len() {
                0 => word("PLSRBQPE", "- Planetary Queue Empty"),
                n => item(format!("{n} planetary")),
            };
            d.texts.insert("@7,50#2".into(), String::new());
            vec![military, planetary]
        }
        1 => {
            let mut specials: Vec<String> = Vec::new();
            let all = p
                .specials
                .iter()
                .chain(b.regions.iter().flat_map(|r| r.specials.iter()));
            for s in all {
                // The id is eight bytes, padded with nothing or spaces;
                // its words are in wsSpecials ("spVolc": Active Volcanoes).
                let key = s.name.to_string();
                let key = key.trim_matches(|c: char| c == '\0' || c == ' ');
                let name = names.strings.get(key).unwrap_or(key).to_owned();
                if !specials.contains(&name) {
                    specials.push(name);
                }
            }
            specials.truncate(2);
            specials.into_iter().map(item).collect()
        }
        2 => {
            use moo3_sim::spending::{IMPROVEMENTS, MILITARY, PLANETARY, RESEARCH, TERRAFORMING};
            let pct = |k: usize| {
                ((u32::from(p.budget.shares.get(k).copied().unwrap_or(0)) + 5) / 10).to_string()
            };
            let set = |d: &mut View, at: &str, key: &str, or: &str, v: String| {
                d.texts.insert(
                    at.into(),
                    word(key, or).replace("%value%", &v).replace("%%", "%"),
                );
            };
            set(d, "@7,22", "PLSDECMI", "Mil: %value%%%", pct(MILITARY));
            set(d, "@73,22", "PLSDECPL", "Plt: %value%%%", pct(PLANETARY));
            set(
                d,
                "@139,22",
                "PLSDECEC",
                "Econ: %value%%%",
                pct(IMPROVEMENTS),
            );
            set(d, "@7,36", "PLSDECTE", "Terr: %value%%%", pct(TERRAFORMING));
            set(
                d,
                "@73,36",
                "PLSDECRE",
                "Research: %value%%%",
                pct(RESEARCH),
            );
            let rate = (p.tax_rate.to_f64() * 100.0).round() as i64;
            set(
                d,
                "@7,52",
                "PLSDECTR",
                "Tax Rate: %value%%%",
                rate.to_string(),
            );
            Vec::new()
        }
        3 => {
            // Planet classes are not ported: the first class word.
            let classes = names.strings.list("PLCLS").unwrap_or_default();
            vec![item(classes.first().cloned().unwrap_or_default())]
        }
        _ => {
            let units: usize = p
                .troops
                .iter()
                .filter(|f| f.empire == me)
                .map(|f| f.units.len())
                .sum();
            vec![item(format!("Ground Units: {units}"))]
        }
    };
    let spots: &[&str] = match choice {
        0 => &["@7,22", "@7,36"],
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

pub fn planet_rows(state: &GameState, empire: EmpireId) -> Vec<PlanetRow> {
    let mut out = Vec::new();
    for (star, system) in state.galaxy.systems.iter().enumerate() {
        let Some(system) = system else { continue };
        let owned = system.planets.iter().enumerate();
        for (index, p) in owned.filter(|(_, p)| p.owner == Some(empire)) {
            let regions = &p.body.regions;
            let people: f64 = regions.iter().map(|r| r.population.to_f64()).sum();
            let worst = regions.iter().map(|r| r.unrest_state).max().unwrap_or(0);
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
                unrest: unrest_name(worst),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_the_original_screen() {
        assert_eq!(fit([800.0, 600.0]), (1.0, [0.0, 0.0]));
        assert_eq!(fit([1600.0, 900.0]), (1.5, [200.0, 0.0]));
    }

    #[test]
    fn a_click_finds_its_battle() {
        assert_eq!(combat_entry([100.0, 70.0], 2), Some(0));
        assert_eq!(combat_entry([100.0, 160.0], 2), Some(1));
        // Between two, past the last, and beside them.
        assert_eq!(combat_entry([100.0, 152.0], 2), None);
        assert_eq!(combat_entry([100.0, 260.0], 2), None);
        assert_eq!(combat_entry([10.0, 70.0], 2), None);
        assert_eq!(combat_entry([100.0, 70.0 + 95.0 * 5.0], 9), None);
    }

    fn region(people: i64, unrest_state: u8) -> moo3_sim::system::Region {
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
            infrastructure: moo3_core::Fixed::ONE,
            specials: Vec::new(),
            marked: Default::default(),
        }
    }

    fn planet(orbit: u8, owner: Option<EmpireId>) -> moo3_sim::system::Planet {
        use moo3_core::Fixed;
        let economy = moo3_sim::economy::Ledger {
            bio: Fixed::from_int(12),
            industry: Fixed::from_int(7),
            ..Default::default()
        };
        moo3_sim::system::Planet {
            migration_targets: 0,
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
                terraformed: None,
                destroyed: false,
                regions: vec![region(3, 0), region(2, 4)],
            },
            year: Fixed::ONE,
            moons: Vec::new(),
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
                star,
                planets: vec![planet(2, Some(me)), planet(3, None), planet(5, Some(me))],
            }),
        ];
        let rows = planet_rows(&state, me);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0].cells(),
            ["Star 1 I", "", "5.0", "12", "0", "7", "Revolt"].map(String::from)
        );
        assert_eq!(rows[1].name, "Star 1 III");
        state.galaxy.names = vec!["Alpha".into(), "Beta".into()];
        assert_eq!(planet_rows(&state, me)[1].name, "Beta III");
        // By unrest the worst comes first, by name A to Z; each line
        // keeps its star.
        let (view, t, stars) = planets_list(&state, me, [6, 1], 1 << 3);
        assert_eq!(view.texts["plsSorRP"], "Unrest");
        assert_eq!(view.texts["plsSorRS"], "Planet");
        assert_eq!(t.rows[0][6], "Revolt");
        assert_eq!(stars.iter().map(|s| s.0).collect::<Vec<_>>(), [1, 1]);
        let (_, t, _) = planets_list(&state, me, [1, 0], 1 << 3);
        assert_eq!(t.rows[0][0], "Beta I");
        // With the system explored, the list has its uncontrolled planet
        // too, and the filters pick lines out.
        state.fog.explored = vec![0, 1 << 1];
        let (view, t, _) = planets_list(&state, me, [0, 0], 0);
        assert_eq!(t.rows.len(), 3);
        assert!(!view.checks[PLANET_FILTERS[2]]);
        let (view, t, _) = planets_list(&state, me, [0, 0], 1 << 2);
        assert_eq!(t.rows.len(), 1);
        assert_eq!(t.rows[0][1], "Uncontrolled");
        assert!(view.checks[PLANET_FILTERS[2]]);
        let (_, t, _) = planets_list(&state, me, [0, 0], 1);
        assert_eq!(
            t.rows.len(),
            2,
            "the revolting planets, not the uncontrolled one"
        );
        let (_, t, _) = planets_list(&state, me, [0, 0], 1 << 5);
        assert_eq!(t.rows.len(), 3, "all in a system the empire holds");
        // A line shows the chosen details for the empire's own planets and
        // the specials for the rest, under the population heading.
        let names = Names::default();
        let own = planet_line(&state, me, &names, (1, 2), 4).unwrap();
        assert_eq!(own.middle, "PlStInha");
        assert_eq!(own.details, "PlanStat_Det_Military");
        assert_eq!(own.details_view.texts["@7,22"], "- Ground Units: 0");
        let other = planet_line(&state, me, &names, (1, 3), 4).unwrap();
        assert_eq!(other.middle, "PlStUnin");
        assert_eq!(other.details, "PlanStat_Det_Special");
        assert!(other.details_view.texts["@10,1"].starts_with("Population : "));
        assert_eq!(next_planet_details(0, true), PLANET_DETAILS.len() - 1);
        // Set Migration marks the picked planet, or unmarks it.
        let star1 = moo3_core::StarId(1);
        let order = planet_order(&state, me, 2, (1, 3), &[]);
        assert_eq!(
            order,
            Some(Command::SetMigrationTarget {
                star: star1,
                orbit: 3,
                on: true
            })
        );
        // With no colony task force, nothing is sent.
        assert_eq!(planet_order(&state, me, 0, (1, 3), &[]), None);
        // A funding slider's arrows step its share, counting this turn's
        // orders.
        let now = spending_share(planet_at(&state, 1, 2).unwrap(), 1, 5, &[]);
        let up = funding_order(&state, (1, 2), 2, true, &[]).unwrap();
        let share = |c: &Command| match c {
            Command::SetSpendingShare {
                category: 5, share, ..
            } => *share,
            other => panic!("{other:?}"),
        };
        assert_eq!(share(&up), (now + FUNDING_STEP).min(1000));
        let again = funding_order(&state, (1, 2), 2, false, std::slice::from_ref(&up)).unwrap();
        assert_eq!(share(&again), now.max(share(&up)) - FUNDING_STEP);
        let c = economics_content(&state, Some(me), &Names::default(), 1, 2, &[up]).unwrap();
        assert!(c.view.texts["RschText"].starts_with("Research Development:"));
        assert!(economics_content(&state, Some(me), &Names::default(), 1, 3, &[]).is_none());
        assert_eq!(next_planet_sort(6, false), 0);
        assert_eq!(next_planet_sort(0, true), 6);
        assert_eq!(production(&state, me), [24, 0, 14]);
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
        assert_eq!(rects, ["SchoolsR", "RItmsRct"]);
        assert!(tech.view.hide.iter().any(|h| h == "SchlFndR"));
        assert!(tech.view.texts.contains_key("RPAvailR/EUINRect@275,0"));
        // Knowing no one, an empire analyses itself.
        let me = shown_empire(&state, None).unwrap_or(EmpireId(0));
        assert_eq!(analysed_empire(&state, me), me);
        assert_eq!(next_analysed(&state, me, me, false), me);
        assert!(victory_view(&state, None, me).is_some());
        let stranger = state
            .empires
            .iter()
            .map(|e| e.id)
            .find(|&e| e != me)
            .unwrap();
        assert!(victory_view(&state, None, stranger).is_none());
        let victory = screen_content("Victory_screen", &state, None, &Names::default(), &[]);
        // About itself: its own ships on both sides, no allies.
        assert_eq!(
            victory.view.values["Theirs: %numShips%"],
            victory.view.values["Ours: %numShips%"]
        );
        assert_eq!(victory.view.texts["StgAllsR"], "Strongest Allies:/pNone");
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
        let (income, expenses) = ledger(&state, me);
        assert_eq!(income, [30, 0, 0, 0, 20, 0, 0]);
        assert_eq!(expenses[6], 4, "a trade deficit is tribute paid");
        state.empires[0].tribute_item = 6;
        state.empires[0].tribute_received = 9;
        let (income, expenses) = ledger(&state, me);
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
        assert_eq!(finance.tables[0].rows[7][1], "30");
        assert_eq!(finance.tables[1].rows[9], ["Out", "4"]);
        let v = &finance.view.values;
        assert_eq!(v["TREASURY BALANCE AT END OF CYCLE:  %value% AU"], "126");
        assert_eq!(v["NET SURPLUS/DEFICIT THIS CYCLE:  %value% AU"], "26");
        assert_eq!(v["AVAILABLE BALANCE FOR THIS CYCLE:  %value% AU"], "130");
    }

    #[test]
    fn rows_under_the_mouse_and_queued_sliders() {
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
        let set = |school: &str, slider| Command::SetSchoolSlider {
            school: school.into(),
            slider,
            raw: false,
        };
        let q = [set("EN", 30), set("BS", 10), set("EN", 35)];
        assert_eq!(school_slider(&q, "EN", 17), 35);
        assert_eq!(school_slider(&q, "MC", 17), 17);
    }

    #[test]
    fn the_system_panel_lists_planets_once_explored() {
        let mut state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
        let star = 0;
        state.galaxy.systems = vec![Some(moo3_sim::system::StarSystem {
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
        })];
        let rows = |c: ScreenContent| c.tables[0].rows.clone();
        let all = rows(system_content(&state, star, None, &[]));
        assert_eq!(all.len(), 2);
        assert_eq!(all[0][0], "I");
        assert_eq!(all[1][0], "II");
        // An empire that has not been there sees no planets.
        assert!(rows(system_content(&state, star, Some(EmpireId(1)), &[])).is_empty());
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
        r.stance = Stance::Treaty;
        assert_eq!(stance_label(&r), "Non-Aggression Pact");
        r.treaty = Some(Message::new(
            d::FULL_ALLIANCE,
            EmpireId(1),
            EmpireId(2),
            0,
            false,
        ));
        assert_eq!(stance_label(&r), "Alliance");
        r.stance = Stance::War;
        assert_eq!(stance_label(&r), "At War");
        // With no contacts every cell and line is left out.
        let state = GameState::new(3, &moo3_sim::GalaxyConfig::default());
        let mut view = View::default();
        foreign_office(&state, EmpireId(1), &mut view);
        assert_eq!(view.hide.len(), 32);
    }

    #[test]
    fn the_analysed_empire_steps_through_contacts() {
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
        // Itself first, then its contacts in empire order.
        assert_eq!(
            analysable_empires(&state, me),
            [me, EmpireId(0), EmpireId(3)]
        );
        assert_eq!(analysed_empire(&state, me), me);
        assert_eq!(next_analysed(&state, me, EmpireId(0), false), EmpireId(3));
        assert_eq!(next_analysed(&state, me, EmpireId(3), false), me);
        assert_eq!(next_analysed(&state, me, EmpireId(0), true), me);
        assert_eq!(next_analysed(&state, me, EmpireId(2), false), me);
        let view = victory_view(&state, Some(me), EmpireId(3)).unwrap();
        assert_eq!(view.texts["SelEmpDR"], state.empires[3].name);
        assert!(victory_view(&state, Some(me), EmpireId(2)).is_none());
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
        // Past the end picks the last; every listed design is current.
        let picks = CurrentPicks {
            design: usize::MAX,
            ..CurrentPicks::default()
        };
        let (v, bucket, tab, list, line, part) =
            current_design_view(&state, Some(me), &Names::default(), picks).unwrap();
        assert_eq!(line, Some(shown.len() - 1));
        // The armour line is picked, CLEAR QUEUED shows, CONFIRM DESIGN
        // is greyed (`0x516950`).
        assert_eq!(part, Some(0));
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

    #[test]
    fn the_new_design_tab_builds_and_adds_a_design() {
        // Without the ship rules there is nothing to design with.
        let bare = GameState::new(3, &moo3_sim::GalaxyConfig::default());
        let mut nd = NewDesign::default();
        assert_eq!(new_design_click(3, false, &bare, None, &mut nd), None);
        assert!(new_design_view(&bare, None, &Names::default(), &nd).is_none());
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = Some(EmpireId(1));
        let names = Names::default();
        // The tab opens on a copy of the empire's last design with a new
        // name, its size, class and mission in the boxes, the armour line
        // picked, and CLEAR QUEUED hidden (`0x517320`).
        let (v, list) = new_design_view(&state, me, &names, &nd).unwrap();
        let e = state.empire(EmpireId(1)).unwrap();
        let last = e.designs.iter().rev().find(|d| !d.deleted).unwrap();
        let data = last.data.as_deref().unwrap();
        assert!(!v.texts["_ddtop"].is_empty());
        assert!(list.headings.is_empty());
        assert_eq!(list.rows.len(), data.items.len().min(BUCKET_LINES));
        assert!(v.texts[DESIGN_NAME].ends_with(&format!("{:03}", e.designs.len() + 1)));
        assert_ne!(v.texts[DESIGN_NAME], last.name);
        assert!(v.hide.iter().any(|h| h == CLEAR_QUEUED));
        // The armour line: none of its buttons may be used.
        for key in PART_BUTTONS {
            assert_eq!(v.buttons.get(key), Some(&3));
        }
        // The ship shown follows the size picked.
        assert!(v.models[DESIGN_MODEL].0.ends_with("_all50.vsx"));
        nd.started = true;
        nd.hull = 4;
        let (v, _) = new_design_view(&state, me, &names, &nd).unwrap();
        assert_eq!(v.models[DESIGN_MODEL].1, "shp03");
        nd.hull = 0;
        new_design_click(2, true, &state, me, &mut nd);
        assert!(nd.mission > 0);
        new_design_click(2, false, &state, me, &mut nd);
        assert_eq!(nd.mission, 0);
        // AUTO-BUILD makes a buildable design for the first mission; its
        // parts take the place of the design list.
        assert_eq!(new_design_click(3, false, &state, me, &mut nd), None);
        assert!(nd.draft.is_some() && !nd.failed);
        let (v, parts) = new_design_view(&state, me, &names, &nd).unwrap();
        assert!(parts.rows.len() > 1);
        assert!(v.texts["DetlRect/@9,74"].starts_with("Cost: "));
        // CONFIRM DESIGN gives order 54, which the game takes.
        let order = new_design_click(4, false, &state, me, &mut nd).unwrap();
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

    #[test]
    fn a_right_click_on_the_system_panel_sets_a_migration_target() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let home = state.empires[1].home.unwrap().0 as usize;
        let planets = &state.galaxy.systems[home].as_ref().unwrap().planets;
        let row = planets.iter().position(|p| p.owner == Some(me)).unwrap();
        let free = planets.iter().position(|p| p.owner.is_none()).unwrap();
        assert_eq!(migration_order(&state, home, free, me, &[]), None);
        assert_eq!(migration_order(&state, home, row, EmpireId(2), &[]), None);
        let on = migration_order(&state, home, row, me, &[]).unwrap();
        assert!(matches!(on, Command::SetMigrationTarget { on: true, .. }));
        let shown = |s: &GameState, queued: &[Command]| {
            let content = system_content(s, home, Some(me), queued);
            content.tables[0].rows[row][0].ends_with(TARGET_MARK)
        };
        assert!(!shown(&state, &[]));
        assert!(shown(&state, std::slice::from_ref(&on)));
        // A second click takes it back.
        let off = migration_order(&state, home, row, me, std::slice::from_ref(&on)).unwrap();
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

    #[test]
    fn a_planet_line_on_the_system_panel_settles_it() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let home = state.empires[1].home.unwrap().0 as usize;
        let planets = &state.galaxy.systems[home].as_ref().unwrap().planets;
        let free: Vec<usize> = (0..planets.len())
            .filter(|&i| planets[i].owner.is_none())
            .collect();
        let owned = (0..planets.len()).find(|&i| planets[i].owner == Some(me));
        assert!(!free.is_empty());
        // Our own planet and other empires' stars give nothing.
        assert_eq!(settle_order(&state, home, owned.unwrap(), me, &[]), None);
        assert_eq!(settle_order(&state, home, free[0], EmpireId(2), &[]), None);
        let order = settle_order(&state, home, free[0], me, &[]).unwrap();
        let queued = [order.clone()];
        // Queued, the planet shows as being settled and the task force is
        // taken.
        assert_eq!(settle_order(&state, home, free[0], me, &queued), None);
        if let Some(&other) = free.get(1) {
            assert_eq!(settle_order(&state, home, other, me, &queued), None);
        }
        let content = system_content(&state, home, Some(me), &queued);
        assert_eq!(content.tables[0].rows[free[0]][1], "Settling");
        // A colony ship that stays in its system goes when no task force
        // is left.
        if let Some(&other) = free.get(1) {
            let mut s = state.clone();
            let at = s.empires.iter().position(|e| e.id == me).unwrap();
            let designs = &s.empires[at].designs;
            let local = |d: &moo3_sim::fleet::Design| {
                d.colony_pods > 0 && d.kind == moo3_sim::fleet::HullKind::System
            };
            let design = designs.iter().position(local).unwrap() as u16;
            let id = moo3_core::ShipId(s.fleets.ships.len() as u32);
            let mut ship = s.fleets.ships[0].clone();
            ship.id = id;
            ship.owner = me;
            ship.design = design;
            ship.star = moo3_core::StarId(home as u32);
            ship.task_force = None;
            s.fleets.ships.push(ship);
            let local = settle_order(&s, home, other, me, &queued);
            let orbit = Some(planets[other].orbit);
            assert_eq!(local, Some(Command::SettleInSystem { ship: id, orbit }));
            let both = [order.clone(), local.unwrap()];
            assert_eq!(settle_order(&s, home, other, me, &both), None);
        }
        // The game lands the colony at the end of the turn.
        let r = state.advance(&[moo3_sim::CommandBuffer {
            issuer: moo3_sim::Issuer::Empire(me),
            turn: state.turn,
            commands: vec![order],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        let planets = &state.galaxy.systems[home].as_ref().unwrap().planets;
        assert_eq!(planets[free[0]].owner, Some(me));
    }

    #[test]
    fn a_planet_line_on_the_system_panel_attacks_an_enemy() {
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let (me, them) = (EmpireId(1), EmpireId(2));
        let star = state.empire(them).unwrap().home.unwrap();
        let at = star.0 as usize;
        let planets = &state.galaxy.systems[at].as_ref().unwrap().planets;
        let row = planets.iter().position(|p| p.owner == Some(them)).unwrap();
        let orbit = planets[row].orbit;
        // Two of our task forces wait at their home, the second with troops.
        let mine: Vec<usize> = (0..state.fleets.task_forces.len())
            .filter(|&i| state.fleets.task_forces[i].owner == me)
            .collect();
        let first = mine[0];
        let second = state.fleets.task_forces.len();
        let mut copy = state.fleets.task_forces[first].clone();
        copy.id = moo3_core::TaskForceId(second as u32);
        copy.troops = vec![moo3_sim::ground::GroundForce {
            empire: me,
            units: Vec::new(),
            breaking: false,
            kind: 0,
            fought: false,
        }];
        state.fleets.task_forces.push(copy);
        for &i in mine.iter().chain([&second]) {
            state.fleets.task_forces[i].star = star;
        }
        for i in mine.into_iter().skip(1) {
            state.fleets.task_forces[i].star = moo3_core::StarId(star.0 ^ 1);
        }
        for e in [me, them] {
            state.fog.explored[at] |= 1 << e.0;
        }
        let planets = &mut state.galaxy.systems[at].as_mut().unwrap().planets;
        planets[row].scans = vec![moo3_sim::fog::Scan::Surface; 32];
        let click = |state: &GameState, queued: &[Command], right| {
            attack_order(state, at, row, me, queued, right)
        };
        // Nothing without a war.
        assert_eq!(click(&state, &[], false), None);
        assert_eq!(click(&state, &[], true), None);
        let mut r = state.diplomacy.relations[0].clone();
        r.empires = (me, them);
        state
            .diplomacy
            .relations
            .retain(|r| r.empires != (me, them));
        moo3_sim::diplomacy::start_war(&mut r);
        state.diplomacy.relations.push(r);
        state.diplomacy.relations.sort_by_key(|r| r.empires);
        let id = |i: usize| moo3_core::TaskForceId(i as u32);
        let land = click(&state, &[], false).unwrap();
        let task_force = id(second);
        assert_eq!(
            land,
            Command::LandTroops {
                task_force,
                star,
                orbit
            }
        );
        let mut queued = vec![land];
        let shown = |state: &GameState, queued: &[Command]| {
            let c = system_content(state, at, Some(me), queued);
            c.tables[0].rows[row][1].clone()
        };
        assert_eq!(shown(&state, &queued), "Invade");
        assert_eq!(click(&state, &queued, false), None);
        // The other bombards once armed; neither can destroy the planet.
        let i = state.empires.iter().position(|e| e.id == me).unwrap();
        for d in &mut state.empires[i].designs {
            d.bombard = moo3_core::Fixed::ZERO;
        }
        assert_eq!(click(&state, &queued, true), None);
        for d in &mut state.empires[i].designs {
            d.bombard = moo3_core::Fixed::ONE;
        }
        let bomb = click(&state, &queued, true).unwrap();
        assert_eq!(attack_of(&bomb), Some((id(first), star, orbit)));
        assert_eq!(shown(&state, std::slice::from_ref(&bomb)), "Bomb");
        queued.push(bomb);
        assert_eq!(click(&state, &queued, true), None);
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
        let picks = build_picks(&state, &state.empires[1]);
        let designs = buildable_designs(&state.empires[1]);
        assert_eq!(picks[0], BuildPick::Design(designs[0]));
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
    fn deploy_task_force_gathers_free_ships() {
        use moo3_sim::{CommandBuffer, Issuer};
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let home = state.empires[1].home.unwrap().0 as usize;
        // Every ship starts in a task force: nothing to deploy.
        assert_eq!(deploy_order(&state, home, me, &[]), None);
        // Disbanding them frees the ships at the end of the turn.
        let mine: Vec<_> = state
            .fleets
            .task_forces
            .iter()
            .filter(|t| t.owner == me && t.active() && t.star.0 as usize == home)
            .map(|t| t.id)
            .collect();
        assert!(!mine.is_empty());
        let send = |state: &mut GameState, commands: Vec<Command>| {
            let r = state.advance(&[CommandBuffer {
                issuer: Issuer::Empire(me),
                turn: state.turn,
                commands,
            }]);
            assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        };
        let disband = mine
            .iter()
            .map(|&t| Command::DisbandTaskForce { task_force: t })
            .collect();
        send(&mut state, disband);
        // The freed ships wait in the reserve before they may serve again.
        assert_eq!(free_ships(&state, home, me, &[]).len(), 0);
        for _ in 0..10 {
            state.advance(&[]);
        }
        let free = free_ships(&state, home, me, &[]).len();
        assert!(free > 0);
        let rows = system_content(&state, home, Some(me), &[]).tables[0]
            .rows
            .clone();
        assert_eq!(
            rows.last().unwrap(),
            &["Free ships".to_owned(), free.to_string()]
        );
        // The colony ship goes first, on its own; then the rest form a
        // task force; then nothing is left to deploy.
        let first = deploy_order(&state, home, me, &[]).unwrap();
        assert!(
            matches!(first, Command::FormColonyTaskForce { .. }),
            "{first:?}"
        );
        let queued = [first.clone()];
        let second = deploy_order(&state, home, me, &queued);
        assert!(second.is_some(), "the scouts form nothing");
        let mut orders = vec![first];
        if let Some(o) = second.clone() {
            assert!(matches!(o, Command::FormTaskForce { size: 0, .. }), "{o:?}");
            orders.push(o);
        }
        assert_eq!(deploy_order(&state, home, me, &orders), None);
        let before = state.fleets.task_forces.len();
        send(&mut state, orders);
        assert!(state.fleets.task_forces.len() > before);
    }

    #[test]
    fn create_ground_transport_boards_waiting_units() {
        use moo3_sim::{CommandBuffer, Issuer};
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let home = state.empires[1].home.unwrap().0 as usize;
        // No free ships yet.
        assert_eq!(transport_order(&state, home, me, &[], &[0], 0), None);
        let mine: Vec<_> = state
            .fleets
            .task_forces
            .iter()
            .filter(|t| t.owner == me && t.active() && t.star.0 as usize == home)
            .map(|t| Command::DisbandTaskForce { task_force: t.id })
            .collect();
        let r = state.advance(&[CommandBuffer {
            issuer: Issuer::Empire(me),
            turn: state.turn,
            commands: mine,
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        // The freed ships wait in the reserve first; skip the wait.
        for s in &mut state.fleets.ships {
            s.regroup = 0;
        }
        // The starting ships carry no troops.
        assert_eq!(transport_order(&state, home, me, &[], &[0], 0), None);
        // Put a unit in the pool, and make the free ships transports
        // that carry troops (the starting ones carry none).
        let unit = moo3_sim::ground::Trooper::default();
        let e = &mut state.empires[1];
        e.troop_pool.push(Some(unit));
        for d in e.designs.iter_mut() {
            d.troop_capacity = 2;
            d.mission = moo3_sim::fleet::TRANSPORT_SHIP;
        }
        let order = transport_order(&state, home, me, &[], &[0], 0).unwrap();
        let Command::FormTransport { units: aboard, .. } = &order else {
            panic!("{order:?}");
        };
        assert_eq!(aboard, &[0]);
        assert_eq!(queued_units(std::slice::from_ref(&order)), [0]);
        let before = state.fleets.task_forces.len();
        let r = state.advance(&[CommandBuffer {
            issuer: Issuer::Empire(me),
            turn: state.turn,
            commands: vec![order],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        assert!(state.fleets.task_forces.len() > before);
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
        let built = &c.tables[0];
        assert_eq!(built.rect, "DEAsBltR");
        let counted: usize = built
            .rows
            .iter()
            .map(|r| r[1].parse::<usize>().unwrap())
            .sum();
        assert_eq!(counted, areas);
        // The bank now, and after the turn: tax and grants in, the
        // expenses out (`0x576ac0`).
        let r = revenue(&state, planet);
        assert_eq!(
            t["RevnuRct/@125,140"],
            format!("{} AU", planet.budget.balance)
        );
        assert_eq!(
            t["RevnuRct/@125,154"],
            format!(
                "{} AU",
                planet.budget.balance + planet.budget.income + planet.budget.granted
                    - r.expenses.total()
            )
        );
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
            (planet.economy.research.to_f64() as i64).to_string()
        );
        // The tax arrows give order 4 a percent at a time, up to 45%; the
        // panel shows the ordered rate.
        let now = planet_tax(planet, at.0, &[]);
        let up = tax_order(&state, at, true, &[]).unwrap();
        let rate = |c: &Command| match c {
            Command::SetPlanetTax { star, orbit, rate } => {
                assert_eq!((star.0 as usize, *orbit), at);
                *rate
            }
            other => panic!("{other:?}"),
        };
        assert_eq!(rate(&up), (now + TAX_STEP).min(TAX_MOST));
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
        for _ in 0..n {
            p = step_planet(&state, me, p, false).unwrap();
        }
        assert_eq!(p, at);
        assert_eq!(
            step_planet(&state, me, at, true),
            Some((rows[n - 1].star, rows[n - 1].orbit))
        );
    }

    #[test]
    fn the_infrastructure_panel_adds_economy_areas() {
        assert_eq!(next_offer(0, 9, false), 1);
        assert_eq!(next_offer(8, 9, false), 0);
        assert_eq!(next_offer(0, 9, true), 8);
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let rows = planet_rows(&state, me);
        let (star, orbit) = (rows[0].star, rows[0].orbit);
        let at = (star, orbit);
        let names = Names::default();
        let industry_area = StructurePick::Area(3);
        let planet = |state: &GameState| planet_at(state, star, orbit).unwrap().clone();
        let content = |state: &GameState, line: Option<usize>| {
            structures_content(
                state,
                Some(me),
                &names,
                star,
                orbit,
                industry_area,
                line,
                0,
                &[],
            )
        };
        // The list: PLANETARY:, then a heading for each region, its
        // people and each of its areas.
        let lines = structure_lines(&state, Some(me), &names, star, orbit, &[]).unwrap();
        let p = planet(&state);
        assert_eq!(lines[0].0, StructureLine::Planetary);
        let regions: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, (k, _))| matches!(k, StructureLine::Region(_)))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(regions.len(), p.body.regions.len());
        assert!(lines[regions[0]].1.starts_with("REGION 1:"));
        let areas = lines
            .iter()
            .filter(|(k, _)| matches!(k, StructureLine::Area { .. }))
            .count();
        let built: usize = p
            .body
            .regions
            .iter()
            .map(|r| r.areas.0.iter().flatten().count())
            .sum();
        assert_eq!(areas, built);
        let c = content(&state, None).unwrap();
        assert_eq!(c.tables[0].rows.len(), lines.len().min(STRUCTURE_ROWS));
        assert_eq!(
            c.view.texts[AREA_BOX],
            format!("Area 3, {} PP", {
                let e = state.empire(me).unwrap();
                area_cost(&state, e, 3).unwrap()
            })
        );
        assert!(c.view.texts["IDescLst"].starts_with("Cost: "));
        // REMOVE THIS ITEM shows only for an area or a zoned place.
        assert!(c.view.hide.contains(&REMOVE_STRUCTURE.to_owned()));
        assert!(structures_content(
            &state,
            Some(EmpireId(2)),
            &names,
            star,
            orbit,
            industry_area,
            None,
            0,
            &[]
        )
        .is_none());
        // The drop-down: the seven zoned kinds, then the buildings the
        // game would take here.
        let offers = structure_offers(&state, me, star, orbit);
        assert_eq!(
            offers[..7],
            (1..=7).map(StructurePick::Area).collect::<Vec<_>>()[..]
        );
        let building = offers.iter().find_map(|o| match o {
            StructurePick::Building(t) => Some(*t),
            StructurePick::Area(_) => None,
        });
        // ADD TO REGION needs a line: none gives nothing for an area.
        assert_eq!(structure_order(&state, at, industry_area, None, &[]), None);
        // On region 1 it zones the first free place for it (order 62).
        let region = StructureLine::Region(0);
        let order = structure_order(&state, at, industry_area, Some(region), &[]).unwrap();
        let free = moo3_sim::zoning::free_place(&p).unwrap() as u8;
        assert_eq!(
            order,
            Command::SetZone {
                star: moo3_core::StarId(star as u32),
                orbit,
                place: free,
                action: 0,
                value: 3,
                region: 0,
            }
        );
        // A second one this turn takes the next place.
        let second = structure_order(
            &state,
            at,
            industry_area,
            Some(region),
            std::slice::from_ref(&order),
        )
        .unwrap();
        assert!(matches!(second, Command::SetZone { place, .. } if place != free));
        // On a built area of another kind it replaces it (order 103); of
        // the same kind, nothing.
        let (area_line, code) = lines
            .iter()
            .find_map(|(k, _)| match *k {
                StructureLine::Area { region, slot } => {
                    let a = p.body.regions[usize::from(region)].areas.0[usize::from(slot)]?;
                    Some((*k, a.code()))
                }
                _ => None,
            })
            .unwrap();
        let other = if code == 3 { 2 } else { 3 };
        let replace =
            structure_order(&state, at, StructurePick::Area(other), Some(area_line), &[]).unwrap();
        assert!(matches!(replace, Command::ReplaceArea { kind, .. } if kind == other));
        assert_eq!(
            structure_order(&state, at, StructurePick::Area(code), Some(area_line), &[]),
            None
        );
        // REMOVE THIS ITEM on an area marks it (order 2).
        let remove = remove_order(&state, at, area_line, &[]).unwrap();
        assert!(matches!(remove, Command::MarkArea { on: true, .. }));
        let i = lines.iter().position(|(k, _)| *k == area_line).unwrap();
        let c = content(&state, Some(i)).unwrap();
        assert!(!c.view.hide.contains(&REMOVE_STRUCTURE.to_owned()));
        assert_eq!(c.view.texts["ItmQuanR"], {
            let n: usize = p
                .body
                .regions
                .iter()
                .flat_map(|r| r.areas.0.iter().flatten())
                .filter(|a| a.code() == code)
                .count();
            n.to_string()
        });
        // The list shows this turn's orders at once: the zoned place under
        // region 1, the area marked; a second REMOVE takes the mark off.
        let both = [order.clone(), remove.clone()];
        let shown = structure_lines(&state, Some(me), &names, star, orbit, &both).unwrap();
        assert!(
            shown
                .iter()
                .any(|(k, t)| *k == StructureLine::Request { place: free }
                    && t.ends_with("(planned)"))
        );
        assert!(shown
            .iter()
            .any(|(k, t)| *k == area_line && t.ends_with("(to pull down)")));
        assert!(matches!(
            remove_order(&state, at, area_line, &both),
            Some(Command::MarkArea { on: false, .. })
        ));
        // The sim takes the zone and the mark; the zoned place then shows
        // under its region, and the marked area says so.
        let r = state.advance(&[moo3_sim::CommandBuffer {
            issuer: moo3_sim::Issuer::Empire(me),
            turn: state.turn,
            commands: vec![order, remove],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        let after = planet(&state);
        let z = moo3_sim::zoning::get(&after, usize::from(free));
        let lines = structure_lines(&state, Some(me), &names, star, orbit, &[]).unwrap();
        if z.kind == 3 && z.state != moo3_sim::zoning::BUILT {
            let line = lines
                .iter()
                .find(|(k, _)| *k == StructureLine::Request { place: free })
                .unwrap();
            assert!(line.1.contains("Area 3"));
            // REMOVE THIS ITEM on it clears the place (order 62, action 1).
            let clear = remove_order(&state, at, line.0, &[]).unwrap();
            assert!(matches!(
                clear,
                Command::SetZone {
                    action: 1,
                    value: 0,
                    ..
                }
            ));
        }
        if let StructureLine::Area { region, slot } = area_line {
            let r = &after.body.regions[usize::from(region)];
            if r.areas.0[usize::from(slot)].is_some() && r.marked[usize::from(slot)] == Some(0) {
                assert!(lines
                    .iter()
                    .any(|(k, t)| *k == area_line && t.ends_with("(to pull down)")));
            }
        }
        if let Some(tag) = building {
            let pick = StructurePick::Building(tag);
            let c = structures_content(&state, Some(me), &names, star, orbit, pick, None, 0, &[])
                .unwrap();
            assert!(c.view.texts["IDescLst"].starts_with("Cost: "));
            let order = structure_order(&state, at, pick, None, &[]).unwrap();
            let r = state.advance(&[moo3_sim::CommandBuffer {
                issuer: moo3_sim::Issuer::Empire(me),
                turn: state.turn,
                commands: vec![order],
            }]);
            assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        }
    }

    #[test]
    fn combat_results_show_the_viewers_side_first() {
        use moo3_sim::battle::BattleRecord;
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
        let state = GameState::with_empires(5, &GalaxyConfig::default(), &setups);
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
                allies: Default::default(),
                film: None,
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
                allies: Default::default(),
                film: None,
            },
        ];
        // Empire 2 fought only the first, on the second side.
        let mine = own_battles(&battles, b);
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].empires, [b, a]);
        assert_eq!((mine[0].ships, mine[0].hull), ([1, 3], [80, 300]));
        let view = combat_result_content(&state, &mine[0]);
        // A made-up galaxy names no stars.
        assert_eq!(view.view.texts["SysNameR/@0,5"], "Star 2");
        assert_eq!(view.view.texts["FriendsR/@169,7"], "80");
        assert_eq!(view.view.texts["BitmapsR/@0,27"], "DEFEAT");
        assert_eq!(view.view.pictures["BitmapsR"], "pic_defeatcircle");
        let ours = &view.tables[0];
        assert_eq!(
            ours.headings,
            [state.empires[2].name.clone(), "1 ship".into()]
        );
        assert_eq!(ours.rows[0], ["1 lost", "1 planet"]);
        let draw = combat_result_content(&state, &own_battles(&battles, c)[0]);
        assert_eq!(draw.view.texts["BitmapsR/@0,27"], "DRAW");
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
        });
        let theirs = own_battles(&[joined], c);
        assert_eq!(theirs[0].empires, [b, a]);
        assert_eq!(battle_mood(&theirs, c), Some(Mood::Defeat));
        let view = combat_result_content(&state, &theirs[0]);
        let names = format!("{} + {}", state.empires[2].name, state.empires[3].name);
        assert_eq!(view.tables[0].headings[0], names);
    }

    #[test]
    fn the_senate_tab_seconds_and_votes_on_bills() {
        use moo3_sim::senate::{seat, vote, Bill, BillId};
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let them = EmpireId(2);
        state.senate.seats[1] = seat::MEMBER;
        state.senate.seats[2] = seat::MEMBER;
        state.senate.bills = vec![
            Bill::new(
                BillId::Proposal(moo3_sim::senate::kind::COMMENDATION),
                Some(them),
                Some(me),
            ),
            Bill::new(BillId::Law(0), None, None),
        ];
        state.senate.bills[1].stage = 2;
        state.senate.bills[1].votes[2] = vote::FOR;
        let c = senate_content(&state, Some(me), None, &[]).unwrap();
        assert_eq!(c.tables[1].rows.len(), 2);
        assert!(c.view.hide.contains(&SENATE_BILL.to_owned()));
        let rules = &state.races.as_ref().unwrap().senate;
        let first = format!("{}: {}", rules.proposals[1].name, state.empires[1].name);
        assert_eq!(c.tables[1].rows[0][0], first);
        // The bill waiting for a second.
        let second = senate_second_order(&state, 0).unwrap();
        let c = senate_content(&state, Some(me), Some(0), std::slice::from_ref(&second)).unwrap();
        assert_eq!(c.view.texts["VteStusR"], "Seconded this turn");
        // The law being voted on: Yea is the fourth button.
        let yea = senate_vote_order(&state, 1, 3).unwrap();
        assert!(matches!(
            yea,
            Command::SenateVote {
                law: true,
                id: 0,
                vote: vote::FOR,
                ..
            }
        ));
        assert!(senate_vote_order(&state, 1, 0).is_none());
        let c = senate_content(&state, Some(me), Some(1), std::slice::from_ref(&yea)).unwrap();
        assert_eq!(c.view.radio[SENATE_VOTE], 3);
        // Every member is listed (the New Orions too); empire 2 voted for.
        let votes = &c.tables[2].rows;
        let theirs = votes
            .iter()
            .find(|r| r[0] == state.empires[2].name)
            .unwrap();
        assert_eq!(theirs[2], "Yea");
        assert!(votes.iter().any(|r| r[0] == state.empires[1].name));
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
        assert!(!c.tables[1].rows.is_empty());
        assert!(c.view.checks[FLEET_SHOW_KEYS[0]]);
        assert!(c.view.checks[FLEET_SHOW_KEYS[2]]);
        assert_eq!(c.view.texts[FLEET_SORT_BOX], "Name");
        // Nothing picked: the list's first line is (`0x515440`), and its
        // ships fill the ship list.
        let first = with_line(&state, me, picks, &names);
        assert_eq!(first.line, lines.first().copied());
        assert_eq!(first.ship, 0);
        let c0 = fleets_content(&state, Some(me), first, &names);
        assert!(!c0.tables[1].rows.is_empty());
        // Costs are whole numbers, cut down as the original's (fx_to_int).
        for row in c0.tables[1].rows.iter().chain(&c.tables[1].rows) {
            for cell in row {
                assert!(!cell.contains('.'), "{row:?}");
            }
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
            assert!(obsolete_ship_rows(&marked, Some(me), picked, &names)
                .iter()
                .any(|o| *o));
        }
        // The buttons' orders, and the marks they leave in the row.
        let disband = fleet_button_order(&state, id, 0, &[]);
        assert_eq!(disband, Command::DisbandTaskForce { task_force: id });
        let queued = vec![disband];
        let (_, _, var) =
            fleet_item(&state, me, FleetLine::TaskForce(id), &names, &queued).unwrap();
        assert_eq!(var.texts["sdfFISta"], "DISBAND");
        assert!(var.texts["sdfFILoc"].is_empty());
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
        // Size, ships and cost go largest first.
        lines.sort_by(|a, b| fleet_order(a, b, 1));
        assert_eq!(names(&lines)[2..], ["Charlie", "Bravo", "Alpha"]);
        lines.sort_by(|a, b| fleet_order(a, b, 4));
        assert_eq!(names(&lines)[2..], ["Bravo", "Alpha", "Charlie"]);
        lines.sort_by(|a, b| fleet_order(a, b, 5));
        assert_eq!(names(&lines)[2..], ["Alpha", "Bravo", "Charlie"]);
        assert_eq!(names(&lines)[..2], ["Reserves", "Delay Box"]);
    }

    #[test]
    fn the_shipyards_add_change_and_remove_parts_by_hand() {
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = Some(EmpireId(1));
        let names = Names::default();
        // From an empty design (the tab opened, its boxes then changed).
        let mut nd = NewDesign {
            started: true,
            ..NewDesign::default()
        };
        // WEAPONS starts a design and lists the weapons.
        new_design_parts(PartClick::List(0), &state, me, &mut nd);
        assert_eq!(nd.adding, Some(0));
        let (_, list) = new_design_view(&state, me, &names, &nd).unwrap();
        assert_eq!(list.headings[0], "ADD WEAPON");
        assert!(!list.rows.is_empty());
        let before = nd.draft.as_ref().unwrap().design.items.len();
        new_design_parts(PartClick::Line(0), &state, me, &mut nd);
        assert_eq!(nd.adding, None);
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
        // An engine makes the design one that may be built.
        new_design_parts(PartClick::List(1), &state, me, &mut nd);
        new_design_parts(PartClick::Line(0), &state, me, &mut nd);
        let (view, _) = new_design_view(&state, me, &names, &nd).unwrap();
        assert!(view.texts["_capacit/@38,14"].contains('/'));
    }

    #[test]
    fn the_military_panel_lists_ground_forces_and_breaks_one_up() {
        use moo3_sim::{CommandBuffer, Issuer};
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let names = Names::default();
        // A force of the empire's first waiting unit on its home planet.
        let (star, orbit) = state
            .galaxy
            .systems
            .iter()
            .enumerate()
            .find_map(|(s, sys)| {
                sys.as_ref()?
                    .planets
                    .iter()
                    .find(|p| p.owner == Some(me))
                    .map(|p| (s, p.orbit))
            })
            .unwrap();
        let unit = state
            .empire(me)
            .and_then(|e| e.troop_pool.iter().flatten().next().cloned());
        let force = moo3_sim::ground::GroundForce {
            empire: me,
            units: unit.into_iter().collect(),
            breaking: false,
            kind: 0,
            fought: false,
        };
        let planet = state.galaxy.systems[star]
            .as_mut()
            .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == orbit))
            .unwrap();
        planet.troops.retain(|f| f.empire != me);
        planet.troops.push(force);
        let (info, forces, lines) =
            military_content(&state, Some(me), &names, star, orbit, None, &[]).unwrap();
        assert!(info.view.texts.contains_key("ArmyStrR/EUINRect@102,0"));
        assert_eq!(forces.tables[0].rows[0][0], "Division");
        assert!(forces.view.hide.iter().any(|h| h == DISBAND_SELECTED));
        let force = lines[0].unwrap();
        let (_, forces, _) =
            military_content(&state, Some(me), &names, star, orbit, Some(0), &[]).unwrap();
        assert!(!forces.view.hide.iter().any(|h| h == DISBAND_SELECTED));
        let order = Command::BreakUpForce {
            star: moo3_core::StarId(star as u32),
            orbit,
            force,
        };
        let (_, forces, _) = military_content(
            &state,
            Some(me),
            &names,
            star,
            orbit,
            None,
            std::slice::from_ref(&order),
        )
        .unwrap();
        assert!(forces.tables[0].rows[0][0].contains("breaking up"));
        let r = state.advance(&[CommandBuffer {
            issuer: Issuer::Empire(me),
            turn: state.turn,
            commands: vec![order],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    }

    #[test]
    fn the_victory_tabs_show_status_history_and_expeditions() {
        use moo3_sim::{CommandBuffer, Issuer};
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let c = victory_status(&state, Some(me), None);
        let others = state
            .empires
            .iter()
            .filter(|e| e.alive && e.id.0 > 0 && e.id != me)
            .count();
        assert_eq!(c.view.texts["CivsLftR"], others.to_string());
        assert_eq!(c.view.texts["AntrnX0R#2"], "Not Discovered");
        assert_eq!(c.view.texts[EXPEDITION_BOX], "None");
        // As the original: no X's description, ACTIVITY over the first
        // column, and no phase lines while no expedition is out.
        assert_eq!(c.view.texts["AntrnX0R#3"], "");
        assert_eq!(c.view.texts["Header1"], "ACTIVITY");
        assert!(c.view.hide.iter().any(|h| h == "OutbondR"));
        // The box steps through the task forces that could go; sending
        // one puts it in the Outbound line.
        let first = next_expedition(&state, me, None, false).unwrap();
        assert_eq!(next_expedition(&state, me, Some(first), true), {
            let list = expedition_candidates(&state, me);
            list.iter()
                .position(|t| *t == first)
                .and_then(|i| list.get((i + list.len() - 1) % list.len()))
                .copied()
        });
        let r = state.advance(&[CommandBuffer {
            issuer: Issuer::Empire(me),
            turn: state.turn,
            commands: vec![Command::SendExpedition { task_force: first }],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        assert!(!expedition_candidates(&state, me).contains(&first));
        let c = victory_status(&state, Some(me), None);
        let tf = state
            .fleets
            .task_forces
            .iter()
            .find(|t| t.id == first)
            .unwrap();
        assert!(c.view.texts["OutbondR/TFsListR@100,0"].contains(&tf.name));
        assert!(!c.view.hide.iter().any(|h| h == "OutbondR"));
        // HISTORY: this turn's figures, from the power graph's snapshots.
        let view = HistoryView::default();
        let h = victory_history(&state, me, me, &view);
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
        // Taken off the graph, it has no line.
        let off = HistoryView {
            hidden: history_empires(&state, me),
            ..HistoryView::default()
        };
        assert!(history_graph(&state, me, &off, [518.0, 362.0])
            .lines
            .is_empty());
        // Its list: the viewer first, then the empires it has met, each
        // with its flag; only the analysed one is lit.
        let list = history_empires(&state, me);
        assert_eq!(list[0], me);
        assert_eq!(&list[1..], diplomacy_empires(&state, me).as_slice());
        let row = history_row(&state, me, false);
        assert_eq!(row.texts[HISTORY_ROW], state.empire(me).unwrap().name);
        assert!(row.pictures["EmprFlgR"].starts_with("pflag"));
        assert!(row.unlit.contains(&HISTORY_ROW.to_string()));
        assert!(history_row(&state, me, true).unlit.is_empty());
    }

    #[test]
    fn the_planets_list_runs_in_system_and_orbit_order() {
        let Some(state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let rows = known_planet_rows(&state, me);
        let spots: Vec<_> = rows.iter().map(|r| (r.star, r.orbit)).collect();
        let mut sorted = spots.clone();
        sorted.sort();
        assert_eq!(spots, sorted);
        // The homeworld is among its system's planets, not put first.
        let home = state.empire(me).and_then(|e| e.home).unwrap().0 as usize;
        assert!(rows.iter().any(|r| r.own && r.star == home));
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
            school: 1,
            upcoming: None,
            item: Some(first),
            info_scroll: 0,
        };
        research_details(&mut c, &state, Some(me), &names, picks);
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
            research_details(&mut c, &state, Some(me), &names, none);
            let rules = &state.races.as_ref().unwrap().research;
            let want = Names::get(&names.techs, &rules.applications[top].id);
            assert_eq!(c.view.texts["ItemNmeR"], want);
        }
        // The schools are listed in the original's map order, Economics
        // first (the saves keep EB, MC, EN, BS, PS, SS); school 1 is EB.
        let order = school_order(&state);
        let rules = &state.races.as_ref().unwrap().research;
        let ids: Vec<&str> = order.iter().map(|&k| rules.schools[k].id.trim()).collect();
        assert_eq!(ids, ["EB", "MC", "EN", "BS", "PS", "SS"]);
        assert!(c.tables[0].rows[0][0].starts_with("> "));
        // With none picked, the school's first possibility is the one
        // shown and marked.
        if let Some(&first) = upcoming(&state, e, 1).first() {
            let name = Names::get(&names.techs, &rules.applications[first].id);
            assert_eq!(c.view.texts["UpInfLst/Header@0,0"], name);
        }
        // The school lines: name, per cent, level and lock for each.
        let lines = school_lines(&state, e, &names, &[]);
        assert_eq!(lines.len(), e.tech.schools.len());
        for (v, &k) in lines.iter().zip(&order) {
            let s = &e.tech.schools[k];
            assert_eq!(v.texts["FndPercR"], format!("{}%", s.slider));
            assert!(v.texts["SchlNmeR@261,0"][1..].parse::<u8>().is_ok());
            assert_eq!(v.checks["FndLockR"], s.locked);
        }
        assert_eq!(school_orders(&state, e, &[]).len(), lines.len());
        // Every school's upcoming list is short, and empty boxes go.
        for school in 0..6 {
            let up = upcoming(&state, e, school);
            assert!(up.len() <= UPCOMING.len());
        }
        let shown = upcoming(&state, e, 1).len();
        let hidden = UPCOMING
            .iter()
            .filter(|r| c.view.hide.iter().any(|h| h == *r))
            .count();
        assert_eq!(shown + hidden, UPCOMING.len());
    }

    #[test]
    fn members_propose_bills_and_vote_for_president() {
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
        // Outside the senate there is nothing to propose.
        state.senate.seats[1] = seat::OUT;
        assert!(propose_order(&state, Some(me), Some(2), Some(them)).is_none());
        let c = propose_content(&state, Some(me), None, None, &[]).unwrap();
        assert_eq!(c.tables[0].rows.len(), 15);
        assert!(c.view.hide.iter().any(|h| h == PROPOSE_SEND));
        state.senate.seats[1] = seat::MEMBER;
        state.senate.seats[2] = seat::MEMBER;
        let order = propose_order(&state, Some(me), Some(2), Some(them)).unwrap();
        assert_eq!(
            order,
            Command::SenatePropose {
                kind: 2,
                target: them
            }
        );
        let c = propose_content(&state, Some(me), Some(2), Some(them), &[order]).unwrap();
        assert!(c.view.texts["BlDtlLst"].ends_with("Proposed this turn."));
        assert!(c.tables[0].rows[2][0].starts_with("> "));
        // No election, no ballot.
        assert!(election_content(&state, Some(me), &[]).is_none());
        // The ORION SENATE tab is greyed for an empire with no seat
        // (`0x43bb50`), and opens for an observer or a member.
        let greyed = |state: &GameState| {
            let mut view = View::default();
            foreign_office(state, me, &mut view);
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
        let ballot = ballot_order(&state, 1).unwrap();
        assert_eq!(ballot, Command::SenateBallot { candidate: me });
        assert!(ballot_order(&state, 2).is_none());
        let c = election_content(&state, Some(me), &[ballot]).unwrap();
        assert_eq!(c.view.radio[ELECTION_VOTE], 1);
        assert_eq!(c.view.texts["OrElectR//@40,150"], state.empires[2].name);
    }

    #[test]
    fn the_diplomacy_inbox_answers_and_sends_messages() {
        use moo3_sim::diplomacy::{self as d, Party};
        let Some(mut state) = crate::orders::tests::real_game() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let me = EmpireId(1);
        let them = EmpireId(2);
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
        let rules = state.races.as_ref().unwrap().diplomacy.clone();
        // In contact with empire 2 only.
        state.diplomacy.relations = vec![d::new_relation(&rules, &party(1), &party(2), 1)];
        // A message from them waits, read this turn.
        state
            .diplomacy
            .relation_mut(me, them)
            .unwrap()
            .side_mut(me)
            .unwrap()
            .read
            .push(d::Message::new(d::WARNING, them, me, 3, false));
        assert_eq!(diplomacy_empires(&state, me), [them]);
        let c = diplomacy_content(
            &state,
            &Names::default(),
            Some(me),
            DiplomacyView::Empires,
            Some(them),
            &[],
            &Draft::default(),
        )
        .unwrap();
        // The empires are boxes now, each with its waiting messages.
        assert!(c.tables.is_empty());
        let boxes = inbox_boxes(&state, me);
        assert_eq!(boxes.len(), 1);
        assert_eq!((boxes[0].empire, boxes[0].messages), (them, 1));
        assert_eq!(inbox_box_at([10.0, 10.0], [100.0, 20.0]), Some(1));
        assert_eq!(inbox_box_at([10.0, 10.0], [97.0, 20.0]), None);
        assert_eq!(inbox_box_at([10.0, 10.0], [20.0, 90.0]), Some(8));
        assert_eq!(c.view.texts["Header#2"], state.empires[2].name);
        let c = diplomacy_content(
            &state,
            &Names::default(),
            Some(me),
            DiplomacyView::Incoming,
            Some(them),
            &[],
            &Draft::default(),
        )
        .unwrap();
        assert_eq!(
            c.tables[0].rows[0][0],
            rules.messages[usize::from(d::WARNING)].name
        );
        let (accept, refuse) = c.tables[0].clicks[0].clone();
        assert!(matches!(refuse, Command::ReplyMessage { status: 0, .. }));
        // The player's own proposal waits too once it is countered, and
        // one of theirs the player countered does not.
        let mut countered = state.clone();
        let mut own = d::Message::new(d::NON_AGGRESSION_PACT, me, them, 3, false);
        own.counter = vec![moo3_sim::exchange::Item {
            goods: moo3_sim::exchange::Goods::Promise {
                kind: d::PAY_TRIBUTE,
                against: None,
            },
            worth: [1, 1],
        }];
        let mut theirs = own.clone();
        (theirs.from, theirs.to) = (them, me);
        let pair = countered.diplomacy.relation_mut(me, them).unwrap();
        pair.side_mut(me).unwrap().read = vec![theirs, own];
        let c = diplomacy_content(
            &countered,
            &Names::default(),
            Some(me),
            DiplomacyView::Incoming,
            Some(them),
            &[],
            &Draft::default(),
        )
        .unwrap();
        assert_eq!(c.tables[0].rows.len(), 1);
        assert!(c.tables[0].rows[0][0].starts_with("Counter-offer: "));
        assert!(c.tables[0].rows[0][0].contains(", asks Promise: "));
        assert!(matches!(
            c.tables[0].clicks[0].0,
            Command::ReplyMessage { index: 1, .. }
        ));
        let shown = diplomacy_content(
            &state,
            &Names::default(),
            Some(me),
            DiplomacyView::Incoming,
            Some(them),
            std::slice::from_ref(&accept),
            &Draft::default(),
        )
        .unwrap();
        assert_eq!(shown.tables[0].rows[0][1], "Accept");
        let c = diplomacy_content(
            &state,
            &Names::default(),
            Some(me),
            DiplomacyView::Compose,
            Some(them),
            &[],
            &Draft::default(),
        )
        .unwrap();
        let send = c.tables[0].clicks[0].0.clone();
        assert!(matches!(
            send,
            Command::SendMessage {
                kind: d::ATTABOY,
                ..
            }
        ));
        let r = state.advance(&[moo3_sim::CommandBuffer {
            issuer: moo3_sim::Issuer::Empire(me),
            turn: state.turn,
            commands: vec![accept, send],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);

        // A technology only the player knows can be given, and the other
        // empire knows it once the gift is read and settled.
        let rules = state.races.clone().unwrap();
        let offer = |state: &GameState| {
            let names = Names::default();
            let view = DiplomacyView::Offer;
            let c = diplomacy_content(
                state,
                &names,
                Some(me),
                view,
                Some(them),
                &[],
                &Draft::default(),
            )
            .unwrap();
            c.tables[0]
                .clicks
                .iter()
                .map(|c| c.0.clone())
                .find_map(|c| match c {
                    Command::SendOffer { ref gives, .. } => match gives.first() {
                        Some(&moo3_sim::exchange::Goods::Tech(app)) => Some((usize::from(app), c)),
                        _ => None,
                    },
                    _ => None,
                })
        };
        let n = rules.research.applications.len();
        let mut rng = moo3_core::rng::GameRng::new(3);
        for i in 0..n {
            if offer(&state).is_some() {
                break;
            }
            let e = state.empires.iter_mut().find(|e| e.id == me).unwrap();
            moo3_sim::projects::know(&rules.research, &mut e.tech, i, &mut rng);
        }
        let (app, give) = offer(&state).unwrap();
        for commands in [vec![give], Vec::new()] {
            assert!(!moo3_sim::exchange::knows(&state.empires[2].tech, app));
            let r = state.advance(&[moo3_sim::CommandBuffer {
                issuer: moo3_sim::Issuer::Empire(me),
                turn: state.turn,
                commands,
            }]);
            assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        }
        assert!(moo3_sim::exchange::knows(&state.empires[2].tech, app));

        // Right clicks put an exchange together, and the first row sends it.
        let mut draft = Draft::default();
        let show = |state: &GameState, draft: &Draft| {
            let names = Names::default();
            let view = DiplomacyView::Offer;
            let c = diplomacy_content(state, &names, Some(me), view, Some(them), &[], draft);
            c.unwrap().tables.remove(0)
        };
        let pick = |t: &Table, row, right| diplomacy_pick(DiplomacyView::Offer, t, row, right);
        for i in 0..n {
            for who in [me, them] {
                // Each knows every other technology.
                if i & 1 == who.0 as usize & 1 {
                    let e = state.empires.iter_mut().find(|e| e.id == who).unwrap();
                    moo3_sim::projects::know(&rules.research, &mut e.tech, i, &mut rng);
                }
            }
        }
        let first = show(&state, &draft);
        assert_eq!(first.rows.len(), GOODS_PAGE + 1);
        let last = first.rows.len() - 1;
        assert_eq!(pick(&first, last, false), Some(DiplomacyPick::NextPage));
        assert_eq!(pick(&first, last + 1, false), None);
        draft.page = 1;
        assert_ne!(show(&state, &draft).rows[0], first.rows[0]);
        let find = |word: &str, draft: &mut Draft| {
            for page in 0..1000 {
                draft.page = page;
                let t = show(&state, draft);
                let start = usize::from(draft.order.is_some());
                let row = (start..t.clicks.len()).find(|&r| t.rows[r][0].starts_with(word));
                if let Some(row) = row {
                    let Some(DiplomacyPick::Draft(c)) = pick(&t, row, true) else {
                        panic!("not a draft");
                    };
                    draft.order = Some(c);
                    return;
                }
            }
            panic!("no {word}");
        };
        draft.page = 0;
        find("Give ", &mut draft);
        find("Demand ", &mut draft);
        let t = show(&state, &draft);
        assert!(t.rows[0][0].starts_with("Your offer: gives "));
        assert!(t.rows.iter().any(|r| r[1] == "Added"));
        let Some(DiplomacyPick::Order(send)) = pick(&t, 0, false) else {
            panic!("not an order");
        };
        assert!(matches!(
            &send,
            Command::SendOffer { kind: d::EXCHANGE, gives, asks, .. }
                if gives.len() == 1 && asks.len() == 1
        ));
        // A right click on it drops it.
        let Some(DiplomacyPick::Draft(none)) = pick(&t, 0, true) else {
            panic!("not a draft");
        };
        draft.order = Some(none);
        assert!(!show(&state, &draft).rows[0][0].starts_with("Your offer"));
        let r = state.advance(&[moo3_sim::CommandBuffer {
            issuer: moo3_sim::Issuer::Empire(me),
            turn: state.turn,
            commands: vec![send],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);

        // A counter-offer starts in the in-box and only asks.
        assert!(!has_incoming(&state, me, them));
        let pair = state.diplomacy.relation_mut(me, them).unwrap();
        let pact = d::Message::new(d::NON_AGGRESSION_PACT, them, me, 3, false);
        pair.side_mut(me).unwrap().read = vec![pact];
        // Now their theme would play.
        assert!(has_incoming(&state, me, them));
        let names = Names::default();
        let view = DiplomacyView::Incoming;
        let none = Draft::default();
        let c = diplomacy_content(&state, &names, Some(me), view, Some(them), &[], &none).unwrap();
        let Some(DiplomacyPick::Draft(start)) = diplomacy_pick(view, &c.tables[0], 1, false) else {
            panic!("not a draft");
        };
        draft.order = Some(start);
        draft.page = 0;
        let t = show(&state, &draft);
        assert!(t.rows[0][0].starts_with("Ask for "));
        let Some(DiplomacyPick::Order(counter)) = pick(&t, 0, false) else {
            panic!("not an order");
        };
        let queued = std::slice::from_ref(&counter);
        let c = diplomacy_content(&state, &names, Some(me), view, Some(them), queued, &none);
        assert_eq!(c.unwrap().tables[0].rows[0][1], "Counter-offer");
        let r = state.advance(&[moo3_sim::CommandBuffer {
            issuer: moo3_sim::Issuer::Empire(me),
            turn: state.turn,
            commands: vec![counter],
        }]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    }

    #[test]
    fn research_items_and_the_matrix_give_research_orders() {
        assert_eq!(step_funding(5, true), 6);
        assert_eq!(step_funding(6, true), 6);
        assert_eq!(step_funding(0, true), 2);
        assert_eq!(step_funding(2, false), 0);
        assert_eq!(step_funding(4, false), 3);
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
        let items = research_items(&state, e, &names, &[]);
        assert!(!items.rows.is_empty());
        assert_eq!(items.rows.len(), items.clicks.len());
        let Command::SetResearchFunding { technology, level } = items.clicks[0].0.clone() else {
            panic!("not a funding order");
        };
        let queued = [Command::SetResearchFunding { technology, level }];
        let marked = research_items(&state, e, &names, &queued);
        assert!(marked.rows[0][1].ends_with('*'));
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
        let c = matrix_content(&state, me, &names, school, None);
        assert!(c.view.texts["Header#2"].contains("Current Level"));
        assert!(c.tables.is_empty());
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
        assert_eq!(unrest_name(0), "Content");
        assert_eq!(unrest_name(2), "Unrest");
        assert_eq!(unrest_name(4), "Revolt");
        assert_eq!(unrest_name(5), "Subjugated");
    }

    #[test]
    fn view_names_the_turn_and_hides_menus() {
        // The original opens on TURN 1, before any turn is played.
        let mut state = GameState::new(7, &moo3_sim::GalaxyConfig::default());
        let v = view(&state, None);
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

/// The regional zoning choice shown (Specialized, Natural, Balanced) and
/// each one's description (`wsEmpireScreen`), which the details box shows
/// for the chosen one.
pub const ZONING_START: usize = 1;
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

/// The open policy panel's view: the oppressometer and forced labour
/// sliders at the empire's (or the queued) setting with their low and high
/// marks, the government picked, and the colonization policy's On or Off
/// (`0x42ad60` lights the first button when the game's `+0x48` is set).
/// Zoning is not in the sim; its panel shows only its choices.
pub fn policy_panel(
    panel: usize,
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
    pick: Option<u8>,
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
            view.values.insert(
                "Currently a setting of %oppressHigh% or above is considered high for you empire."
                    .into(),
                high.to_string(),
            );
            view.values.insert(
                "Currently a setting of %oppressLow% or below is considered low for your empire."
                    .into(),
                low.to_string(),
            );
        }
        Some("Emp_Policies_Labor_Panel") => {
            let level = queued_level(queued, true, e.slave_oppression);
            let expected = tables.map_or(5, |t| {
                moo3_sim::government::slave_oppression(t, species, e.government)
            });
            let [low, high] = slider(&mut view, level, expected);
            // Forced labour's own Allowed or Disallowed is not in the sim:
            // the panel shows the original's start, Allowed (cthis's
            // screenshot).
            view.radio.insert("FLUChces".into(), 0);
            view.values.insert(
                "Currently a slider setting of %laborLow% or below is considered low for your empire."
                    .into(),
                low.to_string(),
            );
            view.values.insert(
                "Currently a slider setting of %laborHigh% or above is considered high for you empire."
                    .into(),
                high.to_string(),
            );
        }
        Some("Emp_Policies_RegionalZoning_Panel") => {
            // The empire-wide zoning choice is not in the sim: the panel
            // shows the original's start, Natural (cthis's screenshot).
            view.radio.insert(COLONIZATION_GROUP.into(), ZONING_START);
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

/// What a click on a policy panel's rect `rect` does: the arrows step the
/// slider by one (order 48 or 49), the government box steps to the next
/// government of the series, Change orders the one shown (order 47), and
/// the colonization panel's On and Off order the policy (order 80; the
/// original sends it when the screen closes, `0x42d9d0`).
/// Returns the order and the government now shown.
pub fn policy_click(
    panel: usize,
    rect: &str,
    right: bool,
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
        Some("Emp_Policies_Oppressometer_Panel") if step != 0 => {
            let level = (queued_level(queued, false, e.oppression) + step).clamp(0, 10) as u8;
            (Some(Command::SetOppression { level }), pick)
        }
        Some("Emp_Policies_Labor_Panel") if step != 0 => {
            let level = (queued_level(queued, true, e.slave_oppression) + step).clamp(0, 10) as u8;
            (Some(Command::SetSlaveOppression { level }), pick)
        }
        Some("Emp_Policies_GovernmentType_Panel") => {
            let now = pick.unwrap_or_else(|| queued_government(queued, e.government));
            match rect {
                "GTypeDDM" => {
                    let all: Vec<u8> = government_choices(e.government).collect();
                    let i = all.iter().position(|&g| g == now).unwrap_or(0);
                    let n = all.len().max(1);
                    let next = if right { i + n - 1 } else { i + 1 } % n;
                    (None, all.get(next).copied())
                }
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
/// A slider bar's place in its row (`budSlidR`), its width, and the
/// arrows either side of it (10 wide).
pub const SLIDER_BAR: [f32; 2] = [17.0, 16.0];
pub const SLIDER_WIDTH: f32 = 243.0;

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

/// The order for a click on slider row `row` at `x` along its bar (0 to
/// [`SLIDER_WIDTH`]), or on an arrow (`step` of -1 or 1, a 1% step). The
/// share goes to the nearest 1%. The original gives the other sliders'
/// shares up, first to last, when the four pass 1000 (`0x422a30`); the
/// port caps the one being moved instead.
pub fn slider_click(
    row: usize,
    at: Result<f32, i8>,
    state: &GameState,
    player: Option<EmpireId>,
    queued: &[Command],
) -> Option<Command> {
    let e = shown_empire(state, player).and_then(|id| state.empire(id))?;
    let item = *SLIDER_ITEMS.get(row)?;
    let (shares, _) = budget_items(state, e, queued);
    let now = i64::from(shares[item]);
    let wanted = match at {
        Ok(x) => ((f64::from(x) / f64::from(SLIDER_WIDTH) * 100.0).round() as i64) * 10,
        Err(step) => now + i64::from(step) * 10,
    };
    let others: i64 = shares
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != item)
        .map(|(_, s)| i64::from(*s))
        .sum();
    let share = wanted.clamp(0, (1000 - others).max(0));
    Some(Command::SetBudgetShare {
        item: u8::try_from(item).ok()?,
        share: u16::try_from(share).ok()?,
    })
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
/// sends the settings when the screen closes (`0x4228b0`); the port sends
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
/// lay `budSlidR` out again one row lower. Order 60 (what the sliders
/// set) is not in the sim yet, so they sit at 0.
pub fn budget_tab(
    item: usize,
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
    let (shares, items) = budget_items(state, e, queued);
    v.values.insert(
        "TOTAL SPENT:  %value% AU".into(),
        items.iter().sum::<i64>().to_string(),
    );
    // The first slider row is the layout's own; three copies go under it.
    let names = strings.and_then(|s| s.list("BFSLI"));
    let row = |i: usize| {
        let mut r = View::default();
        if let Some(n) = names.and_then(|l| l.get(i)) {
            r.texts.insert("budSlidR/@7,0".into(), n.clone());
        }
        let item = SLIDER_ITEMS[i];
        r.values
            .insert("%value% AU".into(), items[item].to_string());
        // The thumb centred on the share; the unrest slider's cost marks
        // (`0x679950`) are not drawn.
        let x = f32::from(shares[item]) / 1000.0 * SLIDER_WIDTH;
        r.shift.insert("@104,0".into(), [x - 104.0 - 7.5, 0.0]);
        for m in ["LowUnrsR", "MedUnrsR", "HghUnrsR"] {
            r.hide.push(m.into());
        }
        r
    };
    let first = row(0);
    v.texts.extend(first.texts.clone());
    v.values.extend(first.values.clone());
    v.shift.extend(first.shift.clone());
    v.hide.extend(first.hide.clone());
    (v, (1..4).map(row).collect())
}

#[cfg(test)]
mod policy_tests {
    use super::*;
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
        let up = policy_click(1, "HighrRct", false, &s, None, &[], None).0;
        let level = (e.oppression + 1).clamp(0, 10) as u8;
        assert_eq!(up, Some(Command::SetOppression { level }));
        let top = [Command::SetOppression { level: 10 }];
        let up = policy_click(1, "HighrRct", false, &s, None, &top, None).0;
        assert_eq!(up, Some(Command::SetOppression { level: 10 }));
        let down = policy_click(4, "LowerRct", false, &s, None, &top, None).0;
        assert!(matches!(down, Some(Command::SetSlaveOppression { .. })));
        let v = policy_panel(1, &s, None, &top, None);
        assert_eq!(v.shift["Thumb"], [on_bar(10), 0.0]);
        assert!(v.values.keys().any(|k| k.contains("%oppressLow%")));
    }

    #[test]
    fn the_colonization_panel_orders_the_policy() {
        let mut s = state();
        // Off at the start: the second button is lit.
        let v = policy_panel(0, &s, None, &[], None);
        assert_eq!(v.radio[COLONIZATION_GROUP], 1);
        let on = policy_click(0, "RBtnR001", false, &s, None, &[], None).0;
        assert_eq!(on, Some(Command::SetAutoColonize { on: true }));
        let off = policy_click(0, "RBtnR002", false, &s, None, &[], None).0;
        assert_eq!(off, Some(Command::SetAutoColonize { on: false }));
        assert_eq!(
            policy_click(0, "Header", false, &s, None, &[], None).0,
            None
        );
        // The other panels take no such click.
        assert_eq!(
            policy_click(2, "RBtnR001", false, &s, None, &[], None).0,
            None
        );
        // The queued order shows at once, then the empire's own setting.
        let queued = [on.unwrap()];
        let v = policy_panel(0, &s, None, &queued, None);
        assert_eq!(v.radio[COLONIZATION_GROUP], 0);
        let id = shown_empire(&s, None).unwrap();
        s.empires
            .iter_mut()
            .find(|e| e.id == id)
            .unwrap()
            .auto_colonize = true;
        assert_eq!(
            policy_panel(0, &s, None, &[], None).radio[COLONIZATION_GROUP],
            0
        );
        let queued = [off.unwrap()];
        assert_eq!(
            policy_panel(0, &s, None, &queued, None).radio[COLONIZATION_GROUP],
            1
        );
    }

    #[test]
    fn the_government_box_steps_through_the_series() {
        let s = state();
        let e = s.empire(shown_empire(&s, None).unwrap()).unwrap().clone();
        let choices: Vec<u8> = government_choices(e.government).collect();
        let (none, pick) = policy_click(3, "GTypeDDM", false, &s, None, &[], None);
        assert_eq!(none, None);
        let pick = pick.unwrap();
        assert!(choices.contains(&pick));
        if choices.len() > 1 {
            assert_ne!(pick, e.government);
        }
        let (order, _) = policy_click(3, "ChgGovtR", false, &s, None, &[], Some(pick));
        assert_eq!(order, Some(Command::SetGovernment { government: pick }));
        let v = policy_panel(3, &s, None, &[], Some(pick));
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
        let (v, rows) = budget_tab(1, &s, None, &queued, None);
        assert_eq!(v.pictures["BudgIcnR"], "pic_budgetpolicy");
        assert_eq!(rows.len(), 3);
    }

    #[test]
    fn the_spending_sliders_order_shares_within_the_whole() {
        let s = state();
        let e = s.empire(shown_empire(&s, None).unwrap()).unwrap().clone();
        assert_eq!(e.budget_shares, moo3_sim::empire::START_SHARES);
        // Row 0 is additional research (item 2): 40% along the bar.
        let x = SLIDER_WIDTH * 0.4;
        let set = slider_click(0, Ok(x), &s, None, &[]);
        let want = Command::SetBudgetShare {
            item: 2,
            share: 400,
        };
        assert_eq!(set, Some(want.clone()));
        // An arrow steps 1% from the queued share.
        let up = slider_click(0, Err(1), &s, None, std::slice::from_ref(&want));
        assert_eq!(
            up,
            Some(Command::SetBudgetShare {
                item: 2,
                share: 410
            })
        );
        // Unrest (row 2) can take only what the others leave: 1000 less
        // 400, 50 and 100.
        let all = slider_click(2, Ok(SLIDER_WIDTH), &s, None, std::slice::from_ref(&want));
        assert_eq!(
            all,
            Some(Command::SetBudgetShare {
                item: 3,
                share: 450
            })
        );
        let (shares, items) = budget_items(&s, &e, &[want]);
        assert_eq!(shares[2], 400);
        let available = s.budget_available(e.id).unwrap();
        assert_eq!(items[2], moo3_sim::empire::budget_amount(400, available));
    }
}
