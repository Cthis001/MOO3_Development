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
