//! A saved game of the original's, named by `MOO3_SAVE_SAMPLE` (one is
//! not shipped): its sections, header and each player's empire read.
//! Structure only, since the sample's figures are the player's own.

use moo3_data::gam::Save;

#[test]
fn a_real_save_reads() {
    let Some(path) = std::env::var_os("MOO3_SAVE_SAMPLE") else {
        eprintln!("skipped: set MOO3_SAVE_SAMPLE to one of the original's .gam files to run");
        return;
    };
    let data = std::fs::read(&path).unwrap();
    let file = path.to_string_lossy();
    let save = Save::parse(&file, &data).unwrap();
    for tag in ["HEADR3SV", "GAMMGRSV", "GALAXYSV", "PLAYERSV", "TECHNOSV"] {
        assert!(save.section(tag).is_some(), "{tag}");
    }
    let header = save.header(&file).unwrap();
    assert!(!header.players.is_empty());
    for p in &header.players {
        assert!(p.race.starts_with("RACE"), "{}", p.race);
        let e = save.empire(&file, &p.empire).unwrap();
        let e = e.unwrap_or_else(|| panic!("{} not found", p.empire));
        assert!(e.taxes >= 0 && e.gross >= e.taxes, "{e:?}");
        assert!(
            e.budget_shares.iter().all(|&s| (0..=1000).contains(&s)),
            "{e:?}"
        );
    }
}

/// Every `.gam` under the install's `SaveGameFiles` (none ship with the
/// game, so this runs only where someone has saved).
fn install_saves() -> Vec<std::path::PathBuf> {
    let Some(dir) = std::env::var_os("MOO3_INSTALL_DIR") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut dirs = vec![std::path::Path::new(&dir).join("SaveGameFiles")];
    while let Some(d) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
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
fn every_section_but_the_players_reads_exactly() {
    let saves = install_saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.to_string_lossy();
        let save = Save::parse(&file, &data).unwrap();
        let header = save.header(&file).unwrap();
        let s = save.small_sections(&file).unwrap_or_else(|e| panic!("{e}"));
        assert!(s.game.turn >= 1, "{file}");
        assert!(!s.species.is_empty());
        // The power graph lists the New Orions and every player.
        assert_eq!(s.power.empires.len(), header.players.len() + 1, "{file}");
        // A relation for every pair of empires that have met is at least
        // the New Orions' with each player.
        assert!(s.relations.len() >= header.players.len(), "{file}");
        assert_eq!(s.no_sync.notes.len(), 32);
        let t = save.technology(&file).unwrap_or_else(|e| panic!("{e}"));
        assert!(t.applications.len() > 100, "{file}");
        assert_eq!(t.research.len(), 32);
        // Every application has its own id, from 0 up.
        let mut ids: Vec<u32> = t.applications.iter().map(|a| a.id).collect();
        ids.sort_unstable();
        assert!(
            ids.iter().enumerate().all(|(i, &id)| id as usize == i),
            "{file}"
        );
        assert!(t.applications.iter().all(|a| a.by_empire.len() == 32));
        // Each player has six fields of study.
        let studying = t.research.iter().filter(|r| r.fields.len() == 6).count();
        assert_eq!(studying, header.players.len() + 1, "{file}");
        let g = save.galaxy(&file).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(g.stars.len(), g.settings[0] as usize, "{file}");
        let planets: Vec<_> = g.stars.iter().flat_map(|s| &s.planets).collect();
        assert!(!planets.is_empty());
        // Every player has a colony at least.
        let colonies = planets.iter().filter(|p| p.colony.is_some()).count();
        assert!(colonies >= header.players.len(), "{file}");
        // A lane joins the star it leaves.
        for (i, s) in g.stars.iter().enumerate() {
            for l in s.lanes.iter().flatten() {
                assert!(
                    usize::from(l.ends.0) == i || usize::from(l.ends.1) == i,
                    "{file}: {}",
                    s.name
                );
            }
        }
    }
}
