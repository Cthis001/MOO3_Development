//! The map built from the original's own saves (plan 7.5). Needs the
//! install (`MOO3_INSTALL_DIR`) and its saves; checks structure only.

#![allow(clippy::unwrap_used)]

use moo3_data::gam::Save;
use moo3_sim::galaxy::StarKind;

fn saves() -> Vec<std::path::PathBuf> {
    let Ok(dir) = std::env::var("MOO3_INSTALL_DIR") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut dirs = vec![std::path::Path::new(&dir).join("SaveGameFiles")];
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("gam")) {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

#[test]
fn the_map_comes_from_the_save() {
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.to_string_lossy();
        let save = Save::parse(&file, &data).unwrap();
        let g = save.galaxy(&file).unwrap();
        let players = save.players(&file).unwrap();
        let orion = moo3_sim::original::new_orions_star(&players);
        assert!(orion.is_some(), "{file}");
        let m = moo3_sim::original::galaxy(&g, orion);
        assert_eq!(m.stars.len(), g.stars.len(), "{file}");
        assert_eq!(m.systems.len(), m.stars.len());
        assert_eq!(m.names.len(), m.stars.len());
        let n = m.stars.len() as u32;
        // Every lane joins two stars of the map, and no two are the same.
        for l in m.lanes.iter().chain(&m.offroad) {
            assert!(l.from.0 < n && l.to.0 < n && l.from != l.to, "{file}");
        }
        let mut ends: Vec<_> = m
            .lanes
            .iter()
            .map(|l| (l.from.min(l.to), l.from.max(l.to)))
            .collect();
        let before = ends.len();
        ends.sort();
        ends.dedup();
        assert_eq!(ends.len(), before, "{file}");
        assert!(!m.lanes.is_empty());
        for (star, system) in m.stars.iter().zip(&m.systems) {
            assert_eq!(system.is_some(), star.kind == StarKind::Normal, "{file}");
            let Some(system) = system else { continue };
            assert!(!system.star.luminosity_class.is_empty());
            // Planets take orbits from the first usable one, in order.
            for (i, p) in system.planets.iter().enumerate() {
                assert_eq!(
                    usize::from(p.orbit),
                    usize::from(system.star.first_orbit) + i,
                    "{file}"
                );
                assert!((1..=12).contains(&p.body.size));
                assert_eq!(p.body.regions.len(), usize::from(p.body.size));
                assert!(p
                    .body
                    .regions
                    .iter()
                    .all(|r| r.terrain <= 3 && (-2..=2).contains(&r.ecosystem)));
                assert!(p.body.minerals <= 4 && p.body.gravity <= 4 && p.body.biodiversity <= 4);
                assert!((10..=120).contains(&p.body.atmosphere), "{file}");
            }
        }
        // Each planet an empire's system names by orbit is on the map.
        for player in &players {
            for (_, sector) in &player.empire.sectors {
                for (_, star, system) in &sector.systems {
                    let planets = &m.systems[usize::from(*star)].as_ref().unwrap().planets;
                    for (orbit, _) in &system.planets {
                        assert!(planets.iter().any(|p| p.orbit == *orbit), "{file}");
                    }
                }
            }
        }
    }
}
