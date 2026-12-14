//! Print what the port reads from one of the original's saved games:
//! `cargo run -p moo3-data --example gam_ls -- "path/to/save.gam"`.

use moo3_data::gam::Save;

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: gam_ls SAVE.gam");
        std::process::exit(2);
    };
    let data = match std::fs::read(&path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{path}: {e}");
            std::process::exit(1);
        }
    };
    let save = match Save::parse(&path, &data) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    for s in &save.sections {
        println!("{} {:>8} bytes", s.tag, s.len);
    }
    let header = match save.header(&path) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    println!(
        "style {}, language {}, settings {:?}",
        header.style, header.language, header.settings
    );
    for p in &header.players {
        print!("{} ({}, {}): ", p.empire, p.race_name, p.race);
        match save.empire(&path, &p.empire) {
            Ok(Some(e)) => println!(
                "taxes {}, gross {}, treasury {}, items {:?}, shares {:?}, policy {}",
                e.taxes, e.gross, e.treasury, e.budget_items, e.budget_shares, e.budget_policy
            ),
            Ok(None) => println!("not found"),
            Err(e) => println!("{e}"),
        }
    }
    match save.small_sections(&path) {
        Ok(s) => {
            println!(
                "turn {}, {} species, {} power ratings, {} relations, {} laws, {} events, {} report lines",
                s.game.turn,
                s.species.len(),
                s.power.entries.len(),
                s.relations.len(),
                s.senate.laws.iter().flatten().count(),
                s.events.events.len(),
                s.sit_rep.items.len()
            );
            for e in &s.events.events {
                let names: Vec<&str> = e.effects.iter().map(|f| f.name.as_str()).collect();
                println!("  event: {}", names.join(", "));
            }
        }
        Err(e) => println!("the small sections: {e}"),
    }
    match save.technology(&path) {
        Ok(t) => {
            println!("{} technology applications", t.applications.len());
            for (slot, r) in t.research.iter().enumerate() {
                if r.fields.is_empty() {
                    continue;
                }
                let levels: Vec<String> = r
                    .fields
                    .iter()
                    .map(|f| format!("{} {}", f.tag.trim(), f.level))
                    .collect();
                println!(
                    "  slot {slot}: {}; {} applications researched or under way",
                    levels.join(", "),
                    r.progress.len()
                );
            }
        }
        Err(e) => println!("technology: {e}"),
    }
    match save.galaxy(&path) {
        Ok(g) => {
            let planets: Vec<_> = g.stars.iter().flat_map(|s| &s.planets).collect();
            let moons: usize = planets.iter().map(|p| p.moons.len()).sum();
            let colonies = planets.iter().filter(|p| p.colony.is_some()).count();
            let lanes = g
                .stars
                .iter()
                .flat_map(|s| s.lanes.iter().flatten())
                .count();
            println!(
                "{} stars, {} lane ends, {} planets, {} moons, {} colonies",
                g.stars.len(),
                lanes,
                planets.len(),
                moons,
                colonies
            );
        }
        Err(e) => println!("galaxy: {e}"),
    }
    match save.players(&path) {
        Ok(players) => {
            for p in &players {
                let e = &p.empire;
                let systems: usize = e.sectors.iter().map(|(_, s)| s.systems.len()).sum();
                let ships: usize = e.sectors.iter().map(|(_, s)| s.ships.items.len()).sum();
                println!(
                    "slot {:2} {:<16} {} designs, {} sectors, {} systems, {} ships",
                    p.slot,
                    e.name.trim(),
                    e.designs.items.len(),
                    e.sectors.len(),
                    systems,
                    ships
                );
            }
        }
        Err(e) => println!("players: {e}"),
    }
}
