//! What the port makes of one of the original's saves (plan 7.5), to set
//! beside the original's own screens for that save: the person's home star
//! and capital, its system's planets, its task forces and reserve, the top
//! bar's treasury, estimate and research, the finance ledger, and the
//! save's own fields behind them.
//!
//! `cargo run --release -p moo3-client --example gam_dump -- SAVE.gam
//! [--all] [--turn] [--stars] [--header]` (needs the install:
//! `MOO3_INSTALL_DIR`). `--all` shows the computers' empires too;
//! `--turn` plays one turn instead and lists the reports the person's
//! empire gets, by kind and as written, the senate's bills and the people's treasuries;
//! `--stars` lists every star with its planet count; `--header` prints
//! the save's header, game numbers and the senate's saved items.

use std::sync::Arc;

use moo3_client::main_screen;
use moo3_sim::empire::Controller;

fn main() -> Result<(), String> {
    let path = std::env::args().nth(1).ok_or("usage: gam_dump SAVE.gam")?;
    let flag = |f: &str| std::env::args().any(|a| a == f);
    let install = moo3_data::install::Install::from_env()
        .ok_or("set MOO3_INSTALL_DIR")?
        .map_err(|e| e.to_string())?;
    let rules = install
        .rules()
        .map_err(|e| e.to_string())?
        .game_rules()
        .map_err(|e| e.to_string())?;
    let designs = install.ship_designs().map_err(|e| e.to_string())?;
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let data = std::fs::read(&path).map_err(|e| e.to_string())?;
    let mut state = moo3_sim::GameState::from_original(&data, &path, &config)?;
    let person = state
        .empires
        .iter()
        .find(|e| e.controller == Controller::Human)
        .map(|e| e.id);
    // The names and texts reports are written with.
    let set = install.rules().map_err(|e| e.to_string())?;
    let strings = install.strings("English").map_err(|e| e.to_string())?;
    let tree = moo3_data::rules::tech::load(&set).map_err(|e| e.to_string())?;
    let types = moo3_data::rules::sitrep::load(&set).map_err(|e| e.to_string())?;
    let mut names = main_screen::Names::from_tech(&tree).with_strings(&strings);
    moo3_client::sitrep::load_names(&mut names, &types, &strings);
    if flag("--turn") {
        let before = state.clone();
        let turn = state.advance_turn();
        println!("turn {} played", turn.turn + 1);
        for r in turn.reports.iter().filter(|r| Some(r.empire) == person) {
            println!("report {} {:?} {:?}", r.kind, r.value1, r.value2);
        }
        let items = person.map_or_else(Vec::new, |me| {
            moo3_client::sitrep::changes(&before, &state, &turn, me, &names)
        });
        for i in items {
            println!("{:?}: {}", i.severity, i.text);
        }
        print_bills(&state, &strings);
        for e in state
            .empires
            .iter()
            .filter(|e| e.controller == Controller::Human)
        {
            println!("{} {}: treasury {}", e.id.0, e.name, e.treasury);
        }
        return Ok(());
    }
    if flag("--stars") {
        for (i, name) in state.galaxy.names.iter().enumerate() {
            let planets = state.galaxy.systems[i]
                .as_ref()
                .map_or(0, |s| s.planets.len());
            println!("star {i} {name:?}: {planets} planets");
        }
        return Ok(());
    }
    let save = moo3_data::gam::Save::parse(&path, &data).map_err(|e| e.to_string())?;
    let players = save.players(&path).map_err(|e| e.to_string())?;
    let small = save.small_sections(&path).map_err(|e| e.to_string())?;
    if flag("--header") {
        println!("{:#?}", save.header(&path).map_err(|e| e.to_string())?);
        println!("{:#?}", small.game);
        let s = &small.senate;
        println!("bills {:?}\nlaws {:?}", s.bills, s.laws);
        return Ok(());
    }
    if flag("--power") {
        let p = &small.power;
        for e in &p.empires {
            println!("empire {:?} slot {} {:?}", e.name, e.field_1c, e);
        }
        for (turn, x) in p.entries.iter().enumerate() {
            for slot in 0..8 {
                println!(
                    "turn {turn} slot {slot}: power {:.2} place {} level {} planets {} regions {} sum {:.2}",
                    x.field_08[slot] as f64 / 65536.0,
                    x.field_108[slot],
                    x.field_128[slot],
                    x.field_148[slot],
                    x.field_1c8[slot],
                    x.field_1e8[slot] as f64 / 65536.0,
                );
            }
        }
        return Ok(());
    }
    if flag("--sitrep") {
        println!("sitrep of player {}", small.sit_rep.field_global);
        for i in &small.sit_rep.items {
            println!(
                "{} {:#x} {:#x} {:?} {}",
                i.kind, i.field_08, i.field_10, i.texts, i.field_last
            );
        }
        return Ok(());
    }
    let s = &small.senate;
    println!(
        "turn {} (shown {}); senate: next law in {}, election {}, term {}",
        state.turn,
        state.turn + 1,
        s.field_3c as i32,
        s.field_40,
        s.field_54 as i32
    );
    print_bills(&state, &strings);
    // The empires are the save's players in slot order, less the guardian.
    for (i, (e, p)) in state.empires.iter().zip(&players).enumerate() {
        if Some(e.id) != person && !flag("--all") {
            continue;
        }
        let star = e.home.map(|s| s.0 as usize);
        let home = star
            .and_then(|s| state.galaxy.names.get(s))
            .cloned()
            .unwrap_or_default();
        println!(
            "\nempire {i} {} ({:?}, slot {}, seat {:?}): home star {star:?} {home:?}, capital orbit {:?} (save {:#010x})",
            e.name,
            e.controller,
            p.slot,
            state.senate.seats.get(i),
            e.capital,
            p.empire.capital
        );
        println!("  holdings (star, orbits): {:?}", e.holdings);
        if let Some(Some(sys)) = star.map(|s| &state.galaxy.systems[s]) {
            for (k, planet) in sys.planets.iter().enumerate() {
                println!(
                    "  planet {k} orbit {} {} owner {:?}",
                    planet.orbit,
                    main_screen::planet_name(&state, star.unwrap_or(0), k),
                    planet.owner
                );
                if planet.owner == Some(e.id) {
                    let x = &planet.economy;
                    println!(
                        "    food {:.3}, minerals {:.3}, industry {:.3}",
                        x.bio.to_f64(),
                        x.minerals.to_f64(),
                        x.industry.to_f64()
                    );
                }
            }
        }
        let me = e.id;
        for t in state.fleets.task_forces.iter().filter(|t| t.owner == me) {
            println!(
                "  task force {:?} at {} {:?}: core {} escorts {} pickets {}, active {}, mission {}",
                t.name,
                t.star.0,
                state.galaxy.names.get(t.star.0 as usize),
                t.rings.core.len(),
                t.rings.escorts.len(),
                t.rings.pickets.len(),
                t.active(),
                t.mission,
            );
        }
        let reserve: Vec<_> = state
            .fleets
            .ships
            .iter()
            .filter(|s| s.owner == me && !s.gone && s.task_force.is_none())
            .map(|s| (s.star.0, s.design))
            .collect();
        println!("  reserve ships (star, design): {reserve:?}");
        println!(
            "  top bar: treasury {} ({:+}), research {}",
            e.treasury,
            main_screen::balance_estimate(&state, me),
            e.research
        );
        let (income, expenses) = main_screen::ledger(&state, me);
        println!("  ledger income {income:?}\n  ledger expenses {expenses:?}");
        let x = &p.empire;
        println!(
            "  save: treasury {}, last taxes {}, research {}, senate trade {}, budget items {:?}",
            x.treasury, x.unit.field_30[0], x.field_108[2], x.field_328[4] as i32, x.budget_items
        );
        let saved: usize = x.sectors.iter().map(|(_, s)| s.ships.items.len()).sum();
        println!(
            "  save: {saved} task forces, {} free ships",
            x.places.items.len()
        );
    }
    Ok(())
}

/// The bills before the senate and the laws in force, by name.
fn print_bills(state: &moo3_sim::GameState, strings: &moo3_data::Strings) {
    for (what, list) in [("bill", &state.senate.bills), ("law", &state.senate.laws)] {
        for b in list {
            println!(
                "senate {what} {:?} {:?}, proposer {:?}, stage {}",
                main_screen::bill_title(state, strings, b.id, b.target),
                b.id,
                b.proposer,
                b.stage
            );
        }
    }
}
