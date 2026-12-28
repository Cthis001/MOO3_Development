//! Tests against a real install of the original game.
//!
//! These read the player's own files and so cannot run in CI. Point
//! `MOO3_INSTALL_DIR` at the install folder to run them, e.g.
//!
//! ```text
//! set MOO3_INSTALL_DIR=C:\GOG Games\Master of Orion 3
//! cargo test -p moo3-data --test real_install -- --nocapture
//! ```
//!
//! Without the variable each test prints a note and passes.

// Helpers outside #[test] fns may panic too: that is the failure report.
#![allow(clippy::expect_used)]

use moo3_data::{Install, MobArchive};

fn install() -> Option<Install> {
    match Install::from_env() {
        Some(r) => Some(r.expect("MOO3_INSTALL_DIR is set but is not a usable install")),
        None => {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            None
        }
    }
}

#[test]
fn spreadsheets_archive_reads_cleanly() {
    let Some(install) = install() else { return };
    let mut mob = MobArchive::open(install.spreadsheets_mob()).unwrap();
    let files: Vec<_> = mob.files().cloned().collect();
    assert_eq!(files.len(), 86, "the GOG v1.25 release has 86 rule files");
    for e in &files {
        // Reads every byte and checks every CRC.
        mob.read_entry(e).unwrap();
    }
}

#[test]
fn every_rule_table_parses() {
    let Some(install) = install() else { return };
    let rules = install.rules().unwrap();
    assert_eq!(rules.len(), 86);
    let tables: usize = rules.sheets().map(|s| s.tables.len()).sum();
    let rows: usize = rules
        .sheets()
        .flat_map(|s| &s.tables)
        .map(|t| t.rows.len())
        .sum();
    eprintln!("{} files, {tables} tables, {rows} rows", rules.len());
    for s in rules.sheets() {
        for w in &s.warnings {
            eprintln!("  {}: {w}", s.name);
        }
    }
    assert!(tables >= 590, "expected about 599 tables, got {tables}");
    for s in rules.sheets() {
        for t in &s.tables {
            assert!(
                !t.name.is_empty(),
                "{}: unnamed table at line {}",
                s.name,
                t.line
            );
        }
    }
}

#[test]
fn typed_rules_load() {
    let Some(install) = install() else { return };
    let g = install.rules().unwrap().game_rules().unwrap();
    eprintln!(
        "{} galaxy configurations, {} lane levels, {} species, {} races, {} schools, {} fields, {} techs",
        g.galaxy_configurations.len(),
        g.star_lanes.levels.len(),
        g.habitability.len(),
        g.races.len(),
        g.tech.schools.len(),
        g.tech.fields.len(),
        g.tech.applications.len(),
    );
    assert!(!g.galaxy_configurations.is_empty());
    assert!(g.races.iter().any(|r| r.name == "HUMAN"));
    assert!(g.tech.applications.len() > 100);
    // Spy missions: every row has a circle, a class and its reports.
    let m = &g.spies.missions;
    assert!(m.len() > 10);
    assert_eq!(g.spies.activity[0], moo3_core::Fixed::ONE);
    for r in m {
        assert!((1..=6).contains(&r.circle), "{}", r.id);
        assert!(r.class.starts_with("Ev") && r.turns >= 1, "{}", r.id);
        assert!(r.source.ends_with('S') && !r.target.is_empty(), "{}", r.id);
    }
    // Spy names: a comment on the sheet's heading line is row 0.
    let names = &g.spies.name_texts;
    assert_eq!(g.spies.names, 1087);
    assert_eq!(names[..2], ["No Name", "Achilles"]);
    assert!(names.iter().all(|n| !n.is_empty()));
    // Scandals: every table loads, and the levels' highest rolls climb.
    let c = &g.spies.scandals;
    assert!(c.die > 0 && c.cover_up[4] > moo3_core::Fixed::ZERO);
    assert!(c.fallout.windows(2).all(|w| w[0].max < w[1].max));
    assert!(c.attribution.iter().all(|r| r.iter().all(|&b| b > 0)));
    assert!(c.diplomatic.iter().all(|d| d.casus_belli_die > 0));
    // CUSTOMIZE: seventeen one-of picks and the special attributes, each
    // with a cost for every playable race and a free option for one-of
    // picks (the race's own).
    let picks = moo3_data::rules::race::picks(&install.rules().unwrap()).unwrap();
    assert_eq!(picks.tables.len(), 18);
    assert_eq!(picks.tables.iter().filter(|t| t.checkbox).count(), 1);
    for t in &picks.tables {
        assert!(t.options.len() >= 3, "{}", t.table);
        for r in g.races.iter().filter(|r| r.ui_species.is_some()) {
            let costs = t.costs((r.species, r.race)).unwrap();
            assert_eq!(costs.len(), t.options.len(), "{} {}", t.table, r.name);
            if !t.checkbox {
                assert!(costs.contains(&Some(0)), "{} {}", t.table, r.name);
            }
        }
    }
}

#[test]
fn loading_is_deterministic() {
    let Some(install) = install() else { return };
    assert_eq!(install.rules().unwrap(), install.rules().unwrap());
}

#[test]
fn string_tables_parse() {
    let Some(install) = install() else { return };
    let strings = install.strings("English").unwrap();
    assert_eq!(
        strings.len(),
        64,
        "the GOG v1.25 release has 64 string files"
    );
    let keys: usize = strings.tables().map(|t| t.strings.len()).sum();
    let lists: usize = strings.tables().map(|t| t.lists.len()).sum();
    eprintln!("{} files, {keys} strings, {lists} lists", strings.len());
    for t in strings.tables() {
        for w in &t.warnings {
            eprintln!("  {}: {w}", t.name);
        }
    }
    assert!(keys > 11_000, "expected about 11,900 strings, got {keys}");
    assert_eq!(strings.get("CMNDONE"), Some("DONE"));
    let govs = strings.list("GVTYP").expect("government type names");
    assert_eq!(govs.len(), 11);
    assert_eq!(govs[1], "Despotism");
}

#[test]
fn ship_designs_write_back_byte_for_byte() {
    let Some(install) = install() else { return };
    let mut archive = MobArchive::open(install.ships_mob()).unwrap();
    let entries: Vec<_> = archive
        .files()
        .filter(|e| e.name.to_ascii_lowercase().ends_with(".shp"))
        .cloned()
        .collect();
    assert_eq!(entries.len(), 19);
    for entry in entries {
        let bytes = archive.read_entry(&entry).unwrap();
        let d = moo3_data::ShipDesign::parse(&entry.name, &bytes).unwrap();
        assert!(d.to_bytes() == bytes, "{} does not write back", entry.name);
    }
}

#[test]
fn ship_designs_parse() {
    use moo3_data::ships::Item;
    let Some(install) = install() else { return };
    let designs = install.ship_designs().unwrap();
    assert_eq!(designs.len(), 19, "GOG v1.25 ships 19 premade designs");
    assert_eq!(designs.in_folder("General").count(), 8);
    assert_eq!(designs.in_folder("New Orions").count(), 11);
    let scout = designs.get("Ships/General/Scout Ship.shp").unwrap();
    assert_eq!(scout.name, "Scout Ship");
    let guardian = designs.get("Ships/New Orions/Guardian.shp").unwrap();
    assert_eq!(guardian.hull.as_str(), "TAHULL13");
    let racks = guardian
        .items
        .iter()
        .filter(|c| matches!(c.item, Item::MissileRack { .. }))
        .count();
    assert_eq!(racks, 2);
    for (path, d) in designs.iter() {
        eprintln!("{path}: {:?}, {} items", d.name, d.items.len());
        assert_eq!(d.frame.len(), 4, "{path}");
    }
}

#[test]
fn star_sheet_loads() {
    use moo3_core::Fixed;
    let Some(install) = install() else { return };
    let rules = install.rules().unwrap();
    let s = moo3_data::rules::starsheet::load(&rules).unwrap();
    assert_eq!(s.luminosity_class.limit, 81);
    assert_eq!(s.neighbour_classes["V"], ("IV".into(), "VI".into()));
    assert_eq!(
        s.spectral["G2"].temperature,
        s.spectral["G2"].temperature.max(1)
    );
    assert!(s.spectral["G2"].luminosity.contains_key("V"));
    assert_eq!(s.orbits.len(), 10);
    assert_eq!(s.orbits[2].au, Fixed::from_int(1));
    assert_eq!(s.planet_size.len(), 13);
    assert_eq!(s.atmosphere_factor.len(), 12);
    assert_eq!(s.greenhouse.len(), 12);
    assert_eq!(s.moon_size.len(), 12);
    assert_eq!(s.k_sb, Fixed::parse_decimal("8.84").unwrap());
    assert_eq!(s.region_divisor, 505);
    // Star names: a column per class, then BLANK and the special objects.
    for c in ["G V", "M Ia", "BLANK", "S NS", "S BH"] {
        assert!(s.names.column(c).is_some(), "{c}");
    }
    assert!(s.names.column("BLANK") < s.names.column("S BH"));
    assert!(!s.names.rows.is_empty());
    assert!(s
        .names
        .rows
        .iter()
        .all(|r| r.len() == s.names.columns.len()));
    eprintln!(
        "G2: {} K, V luminosity {}, mass {}..{}",
        s.spectral["G2"].temperature,
        s.spectral["G2"].luminosity["V"],
        s.spectral["G2"].mass_lower["V"],
        s.spectral["G2"].mass_upper["V"]
    );
}

#[test]
fn homeworlds_load() {
    use moo3_data::rules::homeworld::HomeworldKind;
    let Some(install) = install() else { return };
    let g = install.rules().unwrap().game_rules().unwrap();
    let hw = &g.homeworlds;
    for kind in HomeworldKind::ALL {
        assert_eq!(hw.templates(kind).len(), 5, "{kind:?}");
    }
    let b = hw.buildings(HomeworldKind::Standard).unwrap();
    assert_eq!(b.planet, vec!["BscSysMd", "SWLEMMod"]);
    let elder = hw.buildings(HomeworldKind::Elder).unwrap();
    assert_eq!(elder.planet.len(), 17);
    assert_eq!(elder.region.len(), 23);
    assert_eq!(elder.areas[3][0], "RegResNt");
    assert_eq!(elder.areas[4][0], "SecurBrd");
    let t = &hw.for_difficulty(HomeworldKind::Standard, 0)[0];
    assert_eq!((t.regions.len(), t.gravity), (6, None));
    assert_eq!(
        hw.for_difficulty(HomeworldKind::Elder, 0)[0].regions.len(),
        9
    );
    assert_eq!(hw.moons.len(), 21);
    // The moon table's Temp column repeats each species' Temp_factor.
    assert_eq!(
        hw.moon(0).unwrap().temperature,
        g.habitability[0].temperature_factor
    );
    assert_eq!(g.stars.ecosystem_density[2], (0, vec![6; 5]));
}

#[test]
fn planet_specials_load() {
    let Some(install) = install() else { return };
    let g = install.rules().unwrap().game_rules().unwrap();
    let p = &g.planet_specials;
    // A row of chances for each climate past Paradise.
    assert_eq!(p.region_chance.len(), 7);
    assert!(!p.regional.rows.is_empty() && !p.planetary.rows.is_empty());
    assert!(p.regional_fewer < moo3_core::Fixed::ONE && p.regional_more > moo3_core::Fixed::ONE);
    assert!(p.planetary_fewer < 0 && p.planetary_more > 0);
    // Every row a table jumps to is there, and every class is named.
    for r in p.regional.rows.iter().chain(&p.planetary.rows) {
        assert!(r.class.starts_with("Sp"), "{r:?}");
        assert!(r.guard.is_some() && r.durable.is_some(), "{r:?}");
        if !r.jump_table.is_empty() {
            let t = p.jump(&r.jump_table).unwrap();
            assert!(!t.rows.is_empty(), "{}", t.name);
        }
    }
    let chance = p.region_chance_for(moo3_data::rules::specials::MORE);
    assert!(chance[0][1] >= p.region_chance[0][1].round());
    // A Guardian row for each of the five Antaran X systems.
    assert_eq!(p.guardians.len(), 5);
    for r in &p.guardians {
        assert!(!r.name.is_empty() && !r.star_name.is_empty() && !r.sitrep.is_empty());
        assert!((0..21).contains(&r.species), "{r:?}");
    }
}

#[test]
fn galactic_specials_load() {
    let Some(install) = install() else { return };
    let g = install.rules().unwrap().game_rules().unwrap();
    let b = &g.specials.black_holes;
    assert_eq!((b.min_number, b.max_number), (80, 50));
    assert_eq!(b.d12, [-2, -2, -1, -1, 0, 0, 0, 0, 1, 1, 2, 2]);
    assert_eq!((b.chance, g.specials.wormholes.chance), (None, Some(75)));
    // Fewer specials means more stars per special, and More fewer.
    let one = moo3_core::Fixed::ONE;
    assert!(g.specials.fewer > one && g.specials.more < one);
    let fewer = g.specials.for_setting(moo3_data::rules::specials::FEWER);
    assert!(fewer.black_holes.min_number > b.min_number);
    let st = g.start;
    assert_eq!(
        (
            st.min_homeworld_size,
            st.min_separation,
            st.min_star_lanes,
            st.cluster_mod
        ),
        (6, 3, 2, 4)
    );
    assert_eq!(st.ideal_planet, [5; 8]);
    let p = &g.population;
    // Decimals read with the fraction truncated, as the original does, so
    // 1.6² × 25 lands just under 64.
    assert_eq!(&p.ring_limits[..7], &[0, 63, 255, 575, 1023, 1600, 2303]);
    assert_eq!(p.fertility[4], [9, 8, 7, 6, 5, 4, 3, 2]);
    // Humans like middle gravity, Etherean crushing, Cybernetik low.
    assert_eq!(&p.preferred_gravity[..4], &[2, 4, 3, 1]);
    assert_eq!(
        p.growth_rate[9],
        moo3_core::Fixed::parse_decimal("0.05").unwrap()
    );
}

#[test]
fn dea_tables_load() {
    let Some(install) = install() else { return };
    let d = install.rules().unwrap().game_rules().unwrap().dea;
    let f = |v: &str| moo3_core::Fixed::parse_decimal(v).unwrap();
    assert_eq!(d.mine_efficiency, [1, 2, 3, 5, 8, 12]);
    assert_eq!(d.fertility_efficiency[8], f("12"));
    assert_eq!(d.base_capacity[2], [1, 20]);
    assert_eq!(d.base_cost, [50, 50, 150, 150, 100, 100, 50, 150]);
    assert_eq!(d.factory_conversion[0][0], f("4"));
    assert_eq!(d.base_value("Bio Food Value"), Some(f("20")));
    assert_eq!(d.base_values.len(), 24);
    // Planet gravity Negligible against each preference.
    assert_eq!(d.gravity_effects[0], [0, 1, 2, 2, 2]);
    assert_eq!(
        d.gravity_penalties.map(|p| p[0]),
        [f("1"), f("0.75"), f("0.5")]
    );
    assert_eq!(
        d.unrest_penalties,
        ["1", "0.75", "0.5", "0.25", "0", "0"].map(f)
    );
    assert_eq!(d.overdrive_production.len(), 8);
}

#[test]
fn government_tables_load() {
    let Some(install) = install() else { return };
    let g = install.rules().unwrap().game_rules().unwrap();
    let gov = &g.government;
    assert_eq!(gov.preference.len(), 20);
    assert_eq!(gov.total_tax[6], 35);
    let series = |name: &str| {
        let i = g.races.iter().position(|r| r.name == name).unwrap();
        gov.race_series[i]
    };
    // Default picks: Humans Representative, Klackons Collectivist,
    // Ithkul Absolutist.
    assert_eq!(series("HUMAN"), Some(2));
    assert_eq!(series("KLACKON"), Some(3));
    assert_eq!(series("ITHKUL"), Some(1));
    assert_eq!(gov.tax_adjustment(0), 2);
    assert_eq!(gov.tax_adjustment(100), -4);
    // Ten points over normal: 5 x 6 + 5 x 10.
    assert_eq!(gov.tax_unrest(10), 80);
    assert_eq!(gov.tax_unrest(-5), -15);
    assert_eq!(gov.unrest_check.len(), 31);
    assert_eq!(gov.unrest_change(0, 15), -2);
    assert_eq!(gov.unrest_effects.len(), 6);
    assert_eq!(gov.unrest_bad.len(), 14);
    assert_eq!(gov.unrest_bad[0], moo3_core::Fixed::from_int(5));
    assert_eq!(gov.oppression_amount, moo3_core::Fixed::from_int(-10));
    assert_eq!(gov.slave_oppression.len(), gov.oppression.len());
    let r = install.rules().unwrap().game_rules().unwrap().research;
    assert_eq!(r.oppressometer, [1, 2, -3]);
    let g = install.rules().unwrap().game_rules().unwrap();
    assert!(g.modifier_scale.higher_is_better("ReseaEff"));
    assert!(!g.modifier_scale.higher_is_better("Cost"));
    assert_eq!(
        g.modifier_scale.scale("Employee"),
        Some(('+', moo3_core::Fixed::from_int(100)))
    );

    let start = &g.starting_ships;
    assert_eq!(start.designs.len(), 18);
    let generic: Vec<_> = start
        .designs
        .iter()
        .filter(|d| d.species < 0 && d.race < 0 && d.count > 0)
        .map(|d| (d.file.as_str(), d.count))
        .collect();
    assert_eq!(
        generic,
        [
            ("Colony Ship.shp", 1),
            ("Hawk Defense.shp", 3),
            ("Scout Ship.shp", 2)
        ]
    );
    assert_eq!(start.task_forces.len(), 2);
    assert_eq!(start.task_forces[0].mission, 6);
    assert_eq!(start.task_forces[1].count, 2);
    let tf = &g.task_forces;
    assert_eq!(tf.sizes.len(), 6);
    assert_eq!((tf.sizes[5].min, tf.sizes[5].max), (15, 18));
    assert_eq!(tf.ships.len(), 10);
    assert_eq!(tf.missions.len(), 8);
    assert_eq!(
        tf.missions[6].ships[8], 1,
        "colony forces take colony ships"
    );
    assert_eq!(g.colonists.colony[0], 1.1, "a pod lands 1.1 on a paradise");
    assert_eq!(g.colonists.colony[7], 0.35);
    assert_eq!(g.colonists.outpost[3], 0.05);
    assert_eq!(g.leaders.hire_chance, [0.1, 0.03, 0.02, 0.01]);
    assert_eq!(g.leaders.entourage.len(), 71);
    let human = &g.leaders.entourage[0];
    assert_eq!(human.name, "Human 1");
    assert_eq!(human.modifiers.len(), 3);
    assert_eq!((human.min_luck, human.max_luck), (50, 100));
    assert_eq!(g.leaders.kind[1].name, "Evil");
    assert_eq!(g.leaders.kind[1].weights[..3], [4, 1, 3]);
    assert_eq!(g.leaders.nature[0].name, "Garden Variety");
    assert_eq!(g.leaders.style.len(), 7);
    assert_eq!(g.leaders.ability[5].weights[0], 14);
    let atmo = g
        .tech
        .applications
        .iter()
        .find(|a| a.type_id == "AtmoProc")
        .unwrap();
    assert_eq!(atmo.class, "Achieve");
    assert_eq!(atmo.values.len(), 2);
    assert_eq!((r.discovery, r.overruns_mod), (76, 5));
    assert_eq!(r.fund_overrun, [0, 0, -3, -2, -1, 0, 10]);
    assert_eq!(r.project_overrun.len(), 8);
    assert_eq!(r.overrun_amount[0], (19, 1, 15));
    assert_eq!(r.overrun_bonus.len(), 6);
    // 0.13 is just under 13/100 in fixed point.
    assert_eq!(
        (r.percent_per_turn.0 * moo3_core::Fixed::from_int(100)).trunc(),
        12
    );
}

#[test]
fn design_weapons_match_their_rows() {
    use moo3_data::ships::Item;
    let Some(install) = install() else { return };
    let c = install.rules().unwrap().game_rules().unwrap().combat;
    let designs = install.ship_designs().unwrap();
    let mut n = 0;
    for (_, d) in designs.iter() {
        for item in &d.items {
            let Item::Weapon(w) = &item.item else {
                continue;
            };
            let row = c
                .weapons
                .iter()
                .find(|r| r.index == i64::from(w.kind))
                .unwrap_or_else(|| panic!("{}: no row {}", d.name, w.kind));
            let s = w.stats();
            // Modifications scale damage and reach, but the stats keep
            // their shape: near at least far and fall-offs in order. The
            // delta is the row's, never modified.
            assert!(s.near_damage >= s.far_damage, "{}", d.name);
            assert!(s.accuracy_falloff_start <= s.accuracy_falloff_end);
            assert!(s.damage_falloff_start <= s.damage_falloff_end);
            assert_eq!(
                s.damage_delta.to_f64().round(),
                row.stats.damage_delta.round(),
                "{} {}",
                d.name,
                row.stats.name
            );
            n += 1;
        }
    }
    eprintln!("{n} design weapons");
    assert!(n >= 30);
}

/// The armor totals a design caches are its armor class times its
/// thickness.
#[test]
fn design_armor_totals() {
    use moo3_data::ships::Item;
    let Some(install) = install() else { return };
    let designs = install.ship_designs().unwrap();
    for (_, d) in designs.iter() {
        let mut class = None;
        let mut thick = None;
        for c in &d.frame {
            match &c.item {
                Item::ArmorClass { values, .. } => class = Some(*values),
                Item::ArmorThickness { values, .. } => thick = Some(*values),
                _ => {}
            }
        }
        let (c, t) = (class.unwrap(), thick.unwrap());
        let product = |a: f64, b: f64| (a * b).round();
        assert_eq!(
            d.totals[5].to_f64().round(),
            product(c[0].to_f64(), t[0].to_f64()),
            "{}",
            d.name
        );
        assert_eq!(
            d.totals[6].to_f64().round(),
            product(c[1].to_f64(), t[1].to_f64()),
            "{}",
            d.name
        );
        assert!(d.totals[2].to_f64() > 0.0, "{}", d.name);
    }
}

#[test]
fn combat_rules_load() {
    let Some(install) = install() else { return };
    let c = install.rules().unwrap().game_rules().unwrap().combat;
    eprintln!(
        "{} ship weapons, {} warheads, {} fighter weapons",
        c.weapons.len(),
        c.warheads.len(),
        c.fighter_weapons.len()
    );
    assert!(c.weapons.len() >= 20);
    assert!(c.warheads.len() >= 10);
    assert!(c.fighter_weapons.len() >= 10);
    // The laser's red beam and the fusion beam's blue one.
    let looks = c.fighter_weapons.iter().map(|f| f.visual);
    assert_eq!(looks.take(3).collect::<Vec<_>>(), [101, 102, 5]);
    assert!(c.constants.snapshot_length > 0.0);
    assert_eq!(c.constants.crew_quality.len(), 6);
    assert_eq!(c.constants.suppression.len(), 3);
    assert_eq!(c.constants.delays.len(), 3);
}

#[test]
fn ground_rules_load() {
    use moo3_data::rules::ground::stat;
    let Some(install) = install() else {
        return;
    };
    let g = install.rules().unwrap().game_rules().unwrap().ground;
    assert_eq!(g.levels().len(), 6);
    assert!(g.unit_types().len() >= 10);
    // Every unit type takes some hits and every level attacks.
    assert!(g.unit_types().iter().all(|u| u.stats[stat::HITS] > 0.0));
    assert!(g.levels().iter().all(|l| l.stats[stat::ATTACKS] > 0.0));
    assert_eq!(g.formations.len(), 6);
    // Militia are never built on purpose.
    assert_eq!(g.troop_ratios[5], 0.0);
    assert!(g.troop_ratios[0] > 0.0);
    // The shipped matrix, by attacker then defender plan: a massed
    // assault on a surrendering defender is 190, a failed attack on one
    // is 30.
    assert_eq!(g.plan_matrix[0][0], 100);
    assert_eq!(g.plan_matrix[0][1], 30);
    assert_eq!(g.plan_matrix[2][1], 190);
    // Every plan has the tag of its name.
    assert!(g.plan_tags.len() == 46 && g.plan_tags.iter().all(|t| !t.is_empty()));
    // Only the vertical envelopment needs units that can drop from orbit,
    // and plans of every intensity exist.
    use moo3_data::rules::ground::Intensity;
    let vertical = g.plan_limits.iter().filter(|l| l.vertical).count();
    assert!(vertical == 1 && g.plan_limits[3].vertical);
    for i in [Intensity::Low, Intensity::High, Intensity::Either] {
        assert!(g.plan_limits.iter().any(|l| l.intensity == i), "{i:?}");
    }
    // After combat: a 5-to-1 strength edge is the first ratio step, and
    // a score of -4 or less gains the attacker two regions.
    assert_eq!(g.strength_ratio[0], (-5, 500));
    assert_eq!(g.casualty_ratio.len(), 11);
    assert_eq!(g.advance[0], (-4, 2));
    // Three race tables, one row per species; the first species prefers
    // the surface (column 7) and rates it Green0.
    use moo3_data::rules::ground::RACE_COLUMNS;
    for t in &g.race_modifiers {
        assert!(t.len() > 10);
    }
    let first = g.race_modifiers[0][0];
    assert_eq!(first[5], 7);
    assert_eq!(first[7], 0);
    assert!(first[..5].iter().all(|&r| (0..6).contains(&r)));
    assert_eq!(RACE_COLUMNS[21], "VerticalEnv");
    // A massed assault takes four rounds.
    assert_eq!(g.plan_params[2][11], 4);
    for t in ["Armor Level", "Armor Material", "Combat Shields", "Weapons"] {
        assert!(g.table(t).is_some_and(|t| !t.rows.is_empty()), "{t}");
    }
}

/// The asset archives open; `fonts.txt` names fonts that are there, every
/// sound parses as AIFF, and the pictures are PNG files.
#[test]
fn asset_archives_read_cleanly() {
    let Some(install) = install() else { return };
    let mut fonts = MobArchive::open(install.fonts_mob()).expect("Fonts.mob");
    let table = moo3_data::assets::FontTable::parse(&String::from_utf8_lossy(
        &fonts.read("Fonts/fonts.txt").expect("fonts.txt"),
    ));
    assert!(!table.files.is_empty() && !table.names.is_empty());
    for f in &table.files {
        assert!(fonts.entry(&format!("Fonts/{f}")).is_some(), "{f}");
    }
    for mob in [install.sound_mob(), install.voice_mob("English")] {
        let mut a = MobArchive::open(&mob).expect("sound archive");
        let names: Vec<_> = a
            .files()
            .filter(|e| e.name.to_ascii_lowercase().ends_with(".aif"))
            .map(|e| e.name.clone())
            .collect();
        assert!(names.len() > 100, "{mob:?}");
        for n in names {
            let d = a.read(&n).expect("sound");
            let s = moo3_data::assets::Aiff::parse(&n, &d).expect("AIFF");
            assert!(s.sample_rate > 0 && s.frames() > 0, "{n}");
        }
    }
    let mut g = MobArchive::open(install.graphics_mob()).expect("Graphics.mob");
    let pngs: Vec<_> = g
        .files()
        .filter(|e| e.name.to_ascii_lowercase().ends_with(".png"))
        .map(|e| e.name.clone())
        .collect();
    assert!(pngs.len() > 1000);
    for n in pngs {
        let d = g.read(&n).expect("picture");
        assert_eq!(d.get(..8), Some(&b"\x89PNG\r\n\x1a\n"[..]), "{n}");
    }
}

/// Every screen layout reads (only the editor's own test file has layouts
/// that do not), and every rect's children point back at it.
#[test]
fn screen_layouts_read_cleanly() {
    let Some(install) = install() else { return };
    let files = moo3_data::layout::from_mob_file(install.layouts_mob()).expect("DataTags.mob");
    assert!(files.len() > 40);
    let mut nodes = 0;
    for (name, file) in &files {
        if !name.to_ascii_lowercase().ends_with("test/test.dat") {
            assert!(file.errors.is_empty(), "{name}: {:?}", file.errors);
        }
        for layout in &file.layouts {
            nodes += layout.nodes.len();
            for rect in layout.nodes.iter().filter(|n| n.links().is_some()) {
                for child in layout.children(rect) {
                    let parent = child.links().map(|l| l.parent);
                    assert_eq!(parent, Some(rect.id), "{name} {}", layout.name);
                }
                for hook in layout.hooks(rect) {
                    assert_eq!(hook.hook_links().map(|h| h.0), Some(rect.id), "{name}");
                }
            }
        }
    }
    assert!(nodes > 30_000, "{nodes}");
}

/// `Music.txt` names a track for every playable race and every mood, and
/// all but one exist (the original's names leave the folder out).
#[test]
fn music_table_names_tracks_that_exist() {
    use moo3_data::music::Mood;
    let Some(install) = install() else { return };
    let rules = install.rules().expect("rules");
    let table = moo3_data::music::table(&rules);
    let tracks = moo3_data::music::tracks(&install.music_dir()).expect("music");
    let races = rules.game_rules().expect("game rules").races;
    let playable: Vec<_> = races.iter().filter(|r| r.ui_species.is_some()).collect();
    assert!(playable.len() >= 16);
    let mut missing = std::collections::BTreeSet::new();
    for r in playable {
        for mood in [
            Mood::Buildup,
            Mood::Conflict,
            Mood::Defeat,
            Mood::Victory,
            Mood::Diplomatic,
            Mood::Navigation,
        ] {
            let name = table
                .track(mood, r.species, r.race, |_| 1)
                .unwrap_or_else(|| panic!("{mood:?} for {}", r.name));
            if moo3_data::music::find(&tracks, &name).is_none() {
                missing.insert(name);
            }
        }
    }
    // The one the shipped install lacks: the Humanoid family's victory
    // (`docs/original-bugs.md`).
    assert_eq!(missing.into_iter().collect::<Vec<_>>(), ["Victory0_1.aif"]);
}

/// Every music track parses as AIFF, each race-specific one names a race
/// `musicInfo.txt` lists, and every `.ifl` animation's frames exist.
#[test]
fn music_and_animations_read_cleanly() {
    let Some(install) = install() else { return };
    let dir = install.music_dir();
    let info = std::fs::read(dir.join("musicInfo.txt")).expect("musicInfo.txt");
    let codes = moo3_data::music::race_codes(&String::from_utf8_lossy(&info));
    assert!(codes.len() > 10);
    let tracks = moo3_data::music::tracks(&dir).expect("music");
    assert!(tracks.len() > 40);
    for t in &tracks {
        if let Some(code) = &t.race {
            assert!(codes.iter().any(|(c, _)| c == code), "{:?}", t.path);
        }
        let d = std::fs::read(&t.path).expect("track");
        let a = moo3_data::assets::Aiff::parse(&t.mood, &d).expect("AIFF");
        assert!(a.frames() > 0);
    }
    let mut g = MobArchive::open(install.graphics_mob()).expect("Graphics.mob");
    let ifls: Vec<_> = g
        .files()
        .filter(|e| e.name.to_ascii_lowercase().ends_with(".ifl"))
        .map(|e| e.name.clone())
        .collect();
    assert!(!ifls.is_empty());
    for n in ifls {
        let text = String::from_utf8_lossy(&g.read(&n).expect("ifl")).into_owned();
        let folder = &n[..n.rfind('/').map_or(0, |i| i + 1)];
        let frames = moo3_data::music::ifl_frames(&text);
        assert!(!frames.is_empty(), "{n}");
        for f in frames {
            let path = format!("{folder}{f}");
            let found = g.files().any(|e| e.name.eq_ignore_ascii_case(&path));
            assert!(found, "{path}");
        }
    }
}

#[test]
fn player_colours_load() {
    let Some(install) = install() else { return };
    let rules = install.rules().unwrap();
    let c = moo3_data::rules::player_colours(&rules);
    assert_eq!(c.len(), 32);
    assert!(c.iter().flatten().all(|&v| v <= 31));
}

#[test]
fn maintenance_rates_load() {
    use moo3_data::rules::fleet::upkeep;
    let Some(install) = install() else { return };
    let m = install.rules().unwrap().game_rules().unwrap().maintenance;
    // Every row has a rate, and a ship in service costs more than one in
    // reserve.
    assert!(m.iter().all(|r| *r > moo3_core::Fixed::ZERO), "{m:?}");
    assert!(m[upkeep::SHIPS_IN_SERVICE] > m[upkeep::SHIPS_IN_RESERVE]);
}

#[test]
fn scrap_values_load() {
    use moo3_data::rules::fleet::upkeep;
    let Some(install) = install() else { return };
    let s = install.rules().unwrap().game_rules().unwrap().scrap_values;
    // Each is a share of the price, and scrapped ships pay some of
    // theirs back.
    let one = moo3_core::Fixed::ONE;
    assert!(
        s.iter().all(|v| *v >= moo3_core::Fixed::ZERO && *v <= one),
        "{s:?}"
    );
    assert!(s[upkeep::SHIPS_IN_RESERVE] > moo3_core::Fixed::ZERO);
    assert!(s[upkeep::SHIPS_IN_SERVICE] > moo3_core::Fixed::ZERO);
}

#[test]
fn report_types_load() {
    use moo3_data::rules::sitrep;
    let Some(install) = install() else { return };
    let types = sitrep::load(&install.rules().unwrap()).unwrap();
    assert!(types.len() > 200, "{}", types.len());
    let strings = install.strings("English").unwrap();
    for key in ["SpecialDiscovered", "LostPlanetPopDown", "SpaceCombat"] {
        let t = sitrep::find(&types, key).unwrap();
        assert!(t.priority.is_some(), "{key}");
        for tag in &t.texts {
            assert!(strings.get(tag).is_some(), "{key}: {tag}");
        }
    }
}

#[test]
fn every_model_unpacks() {
    // Every object of every `.vsx` file: each level of detail has its
    // frames, and each frame's voxels lie in the box it gives, filling it
    // at the two finest levels (a coarse one may be a little loose).
    let Some(install) = install() else { return };
    let mut mob = MobArchive::open(install.objects_mob()).unwrap();
    let files: Vec<String> = mob
        .files()
        .map(|e| e.name.clone())
        .filter(|n| n.to_ascii_lowercase().ends_with(".vsx"))
        .collect();
    assert_eq!(files.len(), 27);
    for f in &files {
        let m = moo3_data::model::ModelFile::parse(f, mob.read(f).unwrap()).unwrap();
        assert_eq!(m.palette.len(), 256, "{f}");
        assert!(!m.names.is_empty() && m.levels >= 2, "{f}");
        for object in 0..m.names.len() as u32 {
            for level in 0..m.levels {
                let s = m.sequence(object, level).unwrap();
                assert_eq!(s.scale, 0.5f32.powi(level as i32), "{f}");
                for n in s.first_frame..s.first_frame + s.frames {
                    let frame = m.frame(n).unwrap();
                    assert!(!frame.voxels.is_empty(), "{f}");
                    for axis in 0..3 {
                        let at = || frame.voxels.iter().map(|v| i32::from(v.at[axis]));
                        let (low, high) = (at().min().unwrap(), at().max().unwrap());
                        let (from, to) = (frame.min[axis], frame.max[axis]);
                        assert!(from <= low && high < to, "{f} {n}");
                        assert!(level > 1 || (from, to) == (low, high + 1), "{f} {n}");
                    }
                }
            }
        }
    }
    // The ship sets hold every ship the game asks for.
    for species in 0..8 {
        for large in [false, true] {
            let name = moo3_data::model::ships_file(species, large);
            let f = files.iter().find(|f| f.ends_with(&name)).unwrap();
            let m = moo3_data::model::ModelFile::parse(f, mob.read(f).unwrap()).unwrap();
            for hull in 0..14 {
                let object = moo3_data::model::ship_object(hull);
                assert!(m.object(&object).is_some(), "{f} {object}");
            }
        }
    }
}

/// Every ship weapon's look has a row in `SCD_Effects`, and every sound a
/// row names is in `Sound.mob` (the names compared at run time).
#[test]
fn every_weapon_sounds() {
    let Some(install) = install() else { return };
    let rules = install.rules().unwrap();
    let effects = moo3_data::rules::effects::load(&rules).unwrap();
    assert!(effects.iter().any(|e| e.beam) && effects.iter().any(|e| !e.beam));
    let combat = moo3_data::rules::combat::load(&rules).unwrap();
    for w in &combat.weapons {
        assert!(
            effects.iter().any(|e| e.id == w.visual),
            "{} {}",
            w.stats.name,
            w.visual
        );
    }
    let mob = MobArchive::open(install.sound_mob()).unwrap();
    let stems: Vec<&str> = mob
        .files()
        .filter(|e| e.name.contains("SpaceCombat/"))
        .map(|e| {
            e.name
                .rsplit('/')
                .next()
                .unwrap_or("")
                .trim_end_matches(".aif")
        })
        .collect();
    for e in &effects {
        for s in [&e.attack_sound, &e.hit_sound] {
            assert!(stems.contains(&s.as_str()), "{s:?}");
        }
    }
    for s in [
        "StackExplode",
        "HullHit",
        "ShieldHitA",
        "ShieldHitG",
        "win",
        "loss",
        "draw",
    ] {
        assert!(stems.contains(&s), "{s}");
    }
}

/// The ground battles' radio report: every tag `RadioShowTags` names
/// but a few slips in the sheet has its line in the strings and its
/// voice (the names compared at run time).
#[test]
fn the_radio_report_has_its_lines_and_voices() {
    let Some(install) = install() else { return };
    let tables = moo3_data::rules::radio::load(&install.rules().unwrap());
    let strings = install.strings("English").unwrap();
    let mob = MobArchive::open(install.voice_mob("English")).unwrap();
    let voices: Vec<String> = mob
        .files()
        .filter(|e| e.name.contains("GroundCombat/"))
        .map(|e| {
            let stem = e.name.rsplit('/').next().unwrap_or("");
            stem.rsplit_once('.')
                .map_or(stem, |(s, _)| s)
                .to_ascii_uppercase()
        })
        .collect();
    let all = [
        &tables.intro,
        &tables.win_lose_draw,
        &tables.by_unit_type,
        &tables.by_species,
        &tables.listener_plan,
        &tables.opponent_plan,
        &tables.events,
        &tables.results,
    ];
    let (mut silent, mut wordless) = (Vec::new(), Vec::new());
    let mut tags = 0;
    for t in all {
        assert!(t.columns > 0 && !t.rows.is_empty());
        for tag in t.rows.iter().flatten().filter(|c| !c.is_empty()) {
            tags += 1;
            if strings.get(tag).is_none() {
                wordless.push(tag.clone());
            }
            let file = moo3_data::rules::radio::voice(&tag.to_ascii_uppercase()).to_owned();
            if !voices.contains(&file) {
                silent.push(tag.clone());
            }
        }
    }
    eprintln!("{tags} tags; without a voice: {silent:?}; without words: {wordless:?}");
    assert!(tags > 300 && silent.is_empty() && wordless.len() < 10);
    assert_eq!(tables.by_unit_type.rows[0][2], "RSUINFW3");
    assert!(tables.listener_plan.rows.iter().any(|r| r[0] == "RSTSDW01"));
}

/// Every orbital base's model and its textures are in `Graphics.mob`, for
/// every family and hull.
#[test]
fn every_orbital_base_reads() {
    use moo3_data::qsm;
    let Some(install) = install() else { return };
    let mut mob = MobArchive::open(install.graphics_mob()).unwrap();
    let files: Vec<String> = mob
        .files()
        .map(|e| e.name.clone())
        .filter(|n| n.to_ascii_lowercase().ends_with(".qsm"))
        .collect();
    assert_eq!(files.len(), 26);
    for f in &files {
        let m = qsm::Mesh::parse(f, &mob.read(f).unwrap()).unwrap();
        assert!(!m.triangles.is_empty(), "{f}");
        for t in &m.textures {
            let path = format!("{}{t}", qsm::TEXTURES);
            assert!(mob.read(&path).is_ok(), "{f} {t}");
        }
    }
    for species in 0..20 {
        for hull in 0..14 {
            let name = qsm::orbital_file(species, hull);
            assert!(files.contains(&format!("{}{name}", qsm::FOLDER)), "{name}");
        }
    }
}

/// Every planet's small map (`_s`, what the lists draw) is there, and its
/// clouds' where it has any.
#[test]
fn every_planet_has_its_small_pictures() {
    let Some(install) = install() else { return };
    let rules = install.rules().unwrap();
    let pictures = moo3_data::rules::PlanetPictures::load(&rules).unwrap();
    let mob = MobArchive::open(install.graphics_mob()).unwrap();
    let names: std::collections::BTreeSet<String> = mob
        .files()
        .filter_map(|e| e.name.rsplit('/').next())
        .map(str::to_ascii_lowercase)
        .collect();
    let there = |n: &str| names.contains(&format!("{}_s.png", n.to_ascii_lowercase()));
    let mut clouds = 0;
    for warmth in (0..=400).step_by(10) {
        for air in 0..=100 {
            for variant in 0..6 {
                let ground = pictures.pick([warmth, air], variant, None).unwrap();
                assert!(there(ground), "{ground}");
                if let Some(c) = pictures.clouds([warmth, air], variant, None) {
                    clouds += 1;
                    assert!(there(c), "{c}");
                }
            }
        }
    }
    assert!(clouds > 0);
}
