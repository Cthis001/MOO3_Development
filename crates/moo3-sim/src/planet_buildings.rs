//! Planetary buildings: technologies built on a planet, in a region or in
//! one economy area. A building is its technology's id; its effects are
//! that technology's own `Tag_Values`. See
//! `docs/reverse-engineering/economy-turn.md`, "Buildings (pass 91)".

use moo3_core::{Fixed, StateHasher};

use crate::modifiers::{Combine, Entry, Modifiers, Tag};
use crate::projects::AppRule;
use crate::research::{Research, ResearchRules};

/// Jobs a building brings (`Employee=`).
pub const EMPLOYEE: Tag = Tag::new("Employee");
/// The buildings every homeworld's government area gets (`0x4062d0`).
pub const IMPERIAL_SEAT: Tag = Tag::new("ImpeSeat");
pub const SYSTEM_SEAT: Tag = Tag::new("SystSeat");

/// The technology `id` names, found the way the original's map finds it.
pub fn rule(rules: &ResearchRules, id: Tag) -> Option<&AppRule> {
    let mut key = [0u8; 8];
    key[..4].copy_from_slice(&id.0[4..]);
    key[4..].copy_from_slice(&id.0[..4]);
    rules
        .applications
        .binary_search_by_key(&key, |a| crate::research::map_key(&a.id))
        .ok()
        .and_then(|i| rules.applications.get(i))
}

/// `0x6645e0`: whether `research` has every field at the level the
/// technology `id` needs. An unknown technology, or one needing a field
/// the empire does not have, does not qualify.
pub fn qualifies(rules: &ResearchRules, research: &Research, id: Tag) -> bool {
    rule(rules, id).is_some_and(|a| {
        a.requires.iter().all(|r| {
            r.field
                .and_then(|f| research.fields.get(f))
                .is_some_and(|f| f.level >= r.level)
        })
    })
}

/// What a building puts on the modifier list it is placed on: all of its
/// technology's own values (`tBuildingBase` slot 2).
pub fn values(rules: &ResearchRules, id: Tag) -> &[Entry] {
    rule(rules, id).map_or(&[], |a| a.values.as_slice())
}

/// `modifiers` with every building in `ids` added.
pub fn with_buildings(rules: &ResearchRules, modifiers: &Modifiers, ids: &[Tag]) -> Modifiers {
    let mut m = modifiers.clone();
    for &id in ids {
        m.0.extend_from_slice(values(rules, id));
    }
    m
}

/// The jobs the buildings in `ids` bring: their `Employee=` values added up
/// (`0x4181f0` adds the `=` entries of a tag).
pub fn jobs(rules: &ResearchRules, ids: &[Tag]) -> Fixed {
    ids.iter()
        .flat_map(|&id| values(rules, id))
        .filter(|e| e.tag == EMPLOYEE && e.op == Combine::Set)
        .fold(Fixed::ZERO, |a, e| a + e.value)
}

/// Hash a list of buildings.
pub(crate) fn hash(h: &mut StateHasher, ids: &[Tag]) {
    h.u64(ids.len() as u64);
    for id in ids {
        h.bytes(&id.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::Requirement;

    fn app(id: &str, level: u8, values: Vec<Entry>) -> AppRule {
        AppRule {
            id: id.into(),
            keep: false,
            antaran_x: false,
            requires: vec![Requirement {
                field: Some(0),
                antaran: false,
                level,
            }],
            effects: Vec::new(),
            cost: None,
            min_turns: None,
            hull_bld: 0,
            class: String::new(),
            values,
        }
    }

    fn entry(tag: &str, op: Combine, v: i64) -> Entry {
        Entry {
            tag: Tag::new(tag),
            op,
            value: Fixed::from_int(v),
        }
    }

    fn rules() -> ResearchRules {
        let mut apps = vec![
            app(
                "Farm",
                1,
                vec![
                    entry("Employee", Combine::Set, 2),
                    entry("BioHaCap", Combine::Add, 5),
                ],
            ),
            app(
                "Seat",
                3,
                vec![
                    entry("Employee", Combine::Set, 1),
                    entry("Employee", Combine::Add, 7),
                ],
            ),
        ];
        apps.sort_by_key(|a| crate::research::map_key(&a.id));
        ResearchRules {
            fields: vec![crate::research::FieldRule {
                id: "Const".into(),
                school: None,
                multiplier: Fixed::ONE,
                base: Fixed::ONE,
            }],
            applications: apps,
            ..ResearchRules::default()
        }
    }

    #[test]
    fn buildings_are_found_by_id() {
        let r = rules();
        assert_eq!(
            rule(&r, Tag::new("Seat")).map(|a| a.id.as_str()),
            Some("Seat")
        );
        assert!(rule(&r, Tag::new("Nothing")).is_none());
        assert!(values(&r, Tag::new("Nothing")).is_empty());
    }

    #[test]
    fn a_building_needs_its_field_levels() {
        let r = rules();
        let mut research = Research::new(&r);
        research.fields[0].level = 2;
        assert!(qualifies(&r, &research, Tag::new("Farm")));
        assert!(!qualifies(&r, &research, Tag::new("Seat")));
        assert!(!qualifies(&r, &research, Tag::new("Nothing")));
        research.fields.clear();
        assert!(!qualifies(&r, &research, Tag::new("Farm")), "no such field");
    }

    #[test]
    fn jobs_add_the_set_employee_values() {
        let r = rules();
        let ids = [Tag::new("Farm"), Tag::new("Seat"), Tag::new("Nothing")];
        assert_eq!(
            jobs(&r, &ids),
            Fixed::from_int(3),
            "the `+=` 7 is not a job"
        );
        let m = with_buildings(&r, &Modifiers::default(), &ids);
        assert_eq!(m.add(Tag::new("BioHaCap")), Fixed::from_int(5));
    }
}
