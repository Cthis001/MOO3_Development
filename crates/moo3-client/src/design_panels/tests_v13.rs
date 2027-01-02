//! SHIP DESIGN in version 1.3 against the original's, with made-up parts
//! (`docs/plans/ship-design-1.3.md`; the numbers are `original-bugs.md`'s).
#![allow(clippy::unwrap_used)]

use super::*;
use crate::made_up_yard::{catalog, design, guns, yard, ME as PLAYER};
use crate::main_screen::{
    bucket_lines, capacity_words, current_design_view, new_design_click, new_design_parts,
    new_design_view, pane_info, pick_current, seed_new_design, set_design_box, CurrentPicks,
    PartClick, CAPACITY, CLEAR_QUEUED, CONFIRM_AT, STEALTH_BOX,
};
use moo3_data::ShipDesign;

const ME: Option<EmpireId> = Some(PLAYER);
const BOTH: [Edition; 2] = [Edition::Original, Edition::V1_3];

fn shield() -> HandPart {
    HandPart::Defense {
        armor: 0,
        thickness: 2,
        shield: Some((1, 0)),
    }
}

/// NEW DESIGN just opened in a game of `edition` on the last of `designs`.
fn opened(edition: Edition, designs: &[ShipDesign]) -> (GameState, Catalog, NewDesign) {
    let state = yard(edition, &[], designs);
    let all = catalog(&state);
    let mut nd = NewDesign::default();
    seed_new_design(&state, ME, &mut nd);
    (state, all, nd)
}

fn picked(state: &GameState, nd: &mut NewDesign, line: usize) -> CurrentPicks {
    let picks = CurrentPicks {
        design: line,
        ..CurrentPicks::default()
    };
    pick_current(state, ME, picks, nd);
    picks
}

fn work(nd: &NewDesign) -> &ShipDesign {
    &nd.draft.as_ref().unwrap().design
}

fn has_shield(nd: &NewDesign) -> bool {
    let mut parts = work(nd).items.iter();
    parts.any(|c| matches!(c.item, Item::Shield { .. }))
}

/// 91.
#[test]
fn the_capacity_is_the_whole_hull() {
    let d = design("A", 2, &[]);
    for (edition, room) in BOTH.into_iter().zip(["99", "100"]) {
        let (state, _, nd) = opened(edition, std::slice::from_ref(&d));
        let (v, _) = new_design_view(&state, ME, &Names::default(), &nd).unwrap();
        assert_eq!(v.texts[CAPACITY], capacity_words(&d, edition));
        assert!(v.texts[CAPACITY].ends_with(&format!(" / {room}")));
    }
}

/// 137: ADD SHIELDS shows what the design has, and CONFIRM leaves in what it
/// shows.
#[test]
fn defense_shows_and_takes_off_the_shields() {
    let (plain, with) = (design("A", 2, &[]), design("B", 2, &[shield()]));
    for edition in BOTH {
        let newer = edition == Edition::V1_3;
        let (_, all, mut nd) = opened(edition, std::slice::from_ref(&plain));
        open(&mut nd, 2, &all);
        assert_eq!(nd.panel.as_ref().unwrap().shielded, !newer);
        let (_, all, mut nd) = opened(edition, std::slice::from_ref(&with));
        open(&mut nd, 2, &all);
        let panel = nd.panel.as_mut().unwrap();
        assert!(panel.shielded);
        assert_eq!(panel.shield, if newer { [1, 0] } else { [0, 0] });
        panel.shielded = false;
        confirm(&mut nd, &all);
        assert!(nd.panel.is_none() && nd.changed);
        assert_eq!(has_shield(&nd), !newer);
        // Put in again by the same panel.
        open(&mut nd, 2, &all);
        nd.panel.as_mut().unwrap().shielded = true;
        confirm(&mut nd, &all);
        assert!(has_shield(&nd));
    }
}

/// CONFIRM with nothing changed is no change in 1.3.
#[test]
fn the_same_again_is_no_change() {
    for edition in BOTH {
        let (state, all, mut nd) = opened(edition, &[design("A", 2, &[shield(), guns(1)])]);
        picked(&state, &mut nd, 0);
        // The design's own frame has the armour last once DEFENSE was there.
        open(&mut nd, 2, &all);
        confirm(&mut nd, &all);
        nd.changed = false;
        open(&mut nd, 2, &all);
        confirm(&mut nd, &all);
        assert_eq!(nd.changed, edition.is_original());
        // Nor is - on a single gun.
        nd.changed = false;
        nd.part_pick = 1;
        new_design_parts(PartClick::Fewer, &state, ME, &mut nd);
        assert_eq!(nd.changed, edition.is_original());
        new_design_parts(PartClick::More, &state, ME, &mut nd);
        assert!(nd.changed && designer::count_of(&work(&nd).items[1]) == 2);
    }
}

/// 138: what HOW MANY? shows goes in.
#[test]
fn another_gun_keeps_the_count() {
    for (edition, count) in BOTH.into_iter().zip([1, 3]) {
        let (_, all, mut nd) = opened(edition, &[design("A", 2, &[])]);
        open(&mut nd, 0, &all);
        let panel = nd.panel.as_mut().unwrap();
        panel.spin(0, true);
        panel.spin(0, true);
        panel.pick(0, 1, &all);
        assert_eq!(panel.counts[0], 3);
        confirm(&mut nd, &all);
        assert_eq!(designer::count_of(&work(&nd).items[1]), count);
    }
}

/// 139: a chassis option that is on shows its tick.
#[test]
fn a_chassis_option_on_shows_its_tick() {
    for edition in BOTH {
        let (_, all, mut nd) = opened(edition, &[design("A", 2, &[])]);
        nd.chassis_options[MISSILES] = vec![1];
        open(&mut nd, 0, &all);
        let (panel, options) = (nd.panel.as_mut().unwrap(), &mut nd.chassis_options);
        panel.open_tab(MISSILES, options);
        let on = !edition.is_original();
        assert_eq!(panel.ticks[4..], [false, on, false, false]);
        if on {
            panel.tick(5, Tick::Option(1), options);
            assert!(!panel.ticks[5] && options[MISSILES].is_empty());
        }
    }
}

/// 140: 40 for the warhead, halved by the chassis.
#[test]
fn a_missiles_recharge_is_a_time() {
    for (edition, time) in BOTH.into_iter().zip(["0.50 sec", "20.00 sec"]) {
        let (_, all, mut nd) = opened(edition, &[design("A", 2, &[])]);
        open(&mut nd, 0, &all);
        let panel = nd.panel.as_mut().unwrap();
        panel.open_tab(MISSILES, &nd.chassis_options);
        let names = Names::default();
        let lines = panel.figures(&all, &nd.chassis_options, &names).unwrap();
        assert_eq!(lines.lines.last().unwrap().1, time);
        confirm(&mut nd, &all);
        // The first line is the armour's, so the rack is the second.
        nd.part_pick = 1;
        nd.light();
        let info = pane_info(&names, &nd).unwrap();
        let again = info.iter().find(|l| l.0 == "Recharge:").unwrap();
        assert_eq!(again.1, time);
    }
}

/// 141, and 172's other half.
#[test]
fn a_size_picked_is_told_at_once() {
    for edition in BOTH {
        let (state, _, mut nd) = opened(edition, &[design("A", 2, &[])]);
        let line = |nd: &NewDesign| {
            let (v, _) = new_design_view(&state, ME, &Names::default(), nd).unwrap();
            v.texts["DetlRect/@9,58"].clone()
        };
        let before = line(&nd);
        set_design_box(0, 1, &state, ME, &mut nd);
        assert_eq!(line(&nd) == before, edition.is_original());
        assert!(!nd.changed);
    }
}

/// 169 and 172.
#[test]
fn auto_build_after_confirm_shows_its_design() {
    for edition in BOTH {
        let original = edition.is_original();
        let (state, _, mut nd) = opened(edition, &[design("A", 2, &[])]);
        (nd.stealth, nd.stealth_box) = (true, true);
        assert!(new_design_click(4, &state, ME, &mut nd).is_some());
        assert!(nd.confirmed && nd.draft.is_none());
        let (v, _) = new_design_view(&state, ME, &Names::default(), &nd).unwrap();
        assert_eq!(v.checks[STEALTH_BOX], original);
        new_design_click(3, &state, ME, &mut nd);
        assert_eq!(nd.draft.is_none(), original);
        assert_eq!(nd.confirmed, original);
        assert_eq!(nd.name.field.text.is_empty(), original);
    }
}

/// 174 and 211.
#[test]
fn an_empty_list_shows_no_design() {
    for edition in BOTH {
        let original = edition.is_original();
        let (state, _, mut nd) = opened(edition, &[design("A", 2, &[])]);
        picked(&state, &mut nd, 0);
        let picks = CurrentPicks {
            stealth: Some(true),
            ..CurrentPicks::default()
        };
        pick_current(&state, ME, picks, &mut nd);
        assert_eq!(nd.draft.is_some(), original);
        assert_eq!(nd.name.field.text.is_empty(), !original);
        let names = Names::default();
        assert_eq!(pane_info(&names, &nd).is_some(), original);
        let (v, parts, _, list, line) =
            current_design_view(&state, ME, &names, picks, &nd).unwrap();
        assert_eq!((list.rows[0][0].as_str(), line), ("NONE", None));
        assert!(v.hide.iter().any(|h| h == CLEAR_QUEUED));
        assert_eq!(parts.rows.is_empty(), !original);
        assert_eq!(v.buttons.get(CONFIRM_AT), Some(&3));
        assert_eq!(
            v.buttons.contains_key(PANEL_BUTTONS[0]),
            !original,
            "the item buttons"
        );
        new_design_parts(PartClick::More, &state, ME, &mut nd);
        assert!(original || nd.clear_hidden);
    }
}

/// 182: the armour when the design has no such line.
#[test]
fn a_shorter_design_has_its_armour_picked() {
    let designs = [
        design("Short", 2, &[]),
        design("Long", 2, &[guns(1), guns(2), guns(3)]),
    ];
    for edition in BOTH {
        let (state, _, mut nd) = opened(edition, &designs);
        nd.part_pick = bucket_lines(&Names::default(), work(&nd)).len() - 1;
        nd.light();
        let last = nd.part_pick;
        picked(&state, &mut nd, 0);
        let (told, line) = nd.pane.clone().unwrap();
        if edition.is_original() {
            assert_eq!((told.name.as_str(), line), ("Long", last));
        } else {
            assert_eq!((told.name.as_str(), line, nd.part_pick), ("Short", 0, 0));
        }
    }
}

/// 187 and 188.
#[test]
fn the_engine_picked_has_its_figures() {
    for edition in BOTH {
        let (_, all, mut nd) = opened(edition, &[design("A", 2, &[])]);
        let cost = |nd: &NewDesign| {
            let panel = nd.panel.as_ref().unwrap();
            let f = panel.figures(&all, &nd.chassis_options, &Names::default())?;
            Some(f.lines[0].1.clone())
        };
        open(&mut nd, 1, &all);
        let (fast, slow) = ("10 AU".to_owned(), "5 AU".to_owned());
        let newer = !edition.is_original();
        assert_eq!(cost(&nd), newer.then(|| fast.clone()));
        confirm(&mut nd, &all);
        open(&mut nd, 1, &all);
        assert_eq!(cost(&nd), Some(fast.clone()));
        nd.panel.as_mut().unwrap().pick(1, 1, &all);
        assert_eq!(cost(&nd), Some(if newer { slow } else { fast }));
    }
}

/// 208: armor not researched gives way to the best before it that is.
#[test]
fn armor_not_researched_cannot_be_had() {
    let made = design("Base", 1, &[]);
    let thickness = |d: &ShipDesign| {
        let mut frame = d.frame.iter();
        frame.find_map(|c| match &c.item {
            Item::ArmorThickness { base, .. } => Some(base.code.as_str().trim().to_owned()),
            _ => None,
        })
    };
    for edition in BOTH {
        let newer = !edition.is_original();
        let state = yard(edition, &["ThkThin"], std::slice::from_ref(&made));
        let all = catalog(&state);
        let mut nd = NewDesign::default();
        seed_new_design(&state, ME, &mut nd);
        let none = newer.then(|| "ThkNone".to_owned());
        assert_eq!(thickness(work(&nd)), none);
        // The design in the list shows as it is built, until it is changed.
        picked(&state, &mut nd, 0);
        if newer {
            assert_eq!(*work(&nd), made);
        }
        open(&mut nd, 0, &all);
        confirm(&mut nd, &all);
        assert_eq!(thickness(work(&nd)), none);
        let order = new_design_click(4, &state, ME, &mut nd);
        let Some(moo3_sim::Command::AddDesign { data }) = order else {
            unreachable!("{:?}", nd.asks)
        };
        let sent = ShipDesign::parse("order", &data).unwrap();
        assert_eq!(thickness(&sent), none);
    }
}

/// 212: the filters are grey under a panel.
#[test]
fn a_panel_greys_the_filters() {
    for edition in BOTH {
        let (state, all, mut nd) = opened(edition, &[design("A", 2, &[])]);
        let picks = picked(&state, &mut nd, 0);
        let grey = |nd: &NewDesign| {
            let names = Names::default();
            let (_, _, tab, ..) = current_design_view(&state, ME, &names, picks, nd).unwrap();
            main_screen::DESIGN_FILTER_BOXES.map(|b| tab.buttons.contains_key(b))
        };
        assert_eq!(grey(&nd), [false; 3]);
        open(&mut nd, 0, &all);
        assert_eq!(grey(&nd), [!edition.is_original(); 3]);
    }
}
