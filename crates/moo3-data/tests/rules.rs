//! Rule loading on synthetic spreadsheets (see `tests/fixtures`).

// Helpers outside #[test] fns may panic too: that is the failure report.
#![allow(clippy::unwrap_used)]

mod common;

use common::{build_zip, fixture_sheets, ZipFile};
use moo3_data::modifier::{Op, Value};
use moo3_data::rules::galaxy::GalaxyMenu;
use moo3_data::{MobArchive, RuleSet};

fn fixture_rules() -> RuleSet {
    let sheets = fixture_sheets();
    let files: Vec<_> = sheets
        .iter()
        .map(|(name, data)| ZipFile::stored(name, data))
        .collect();
    let mut mob = MobArchive::from_bytes(build_zip(&files)).unwrap();
    RuleSet::from_archive(&mut mob).unwrap()
}

#[test]
fn loads_every_sheet_from_archive() {
    let rules = fixture_rules();
    assert_eq!(rules.len(), 24);
    assert!(rules.sheet("starlane").is_some());
    assert!(rules.sheet("StarLane.txt").is_some());
    let hab = rules.sheet("habitability").unwrap();
    assert_eq!(hab.tables.len(), 13);
    assert_eq!(
        hab.table("SomeOtherTable")
            .unwrap()
            .get("x", "A")
            .unwrap()
            .as_i64(),
        Some(1)
    );
}

#[test]
fn archive_and_folder_give_same_result() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spreadsheets");
    let from_dir = RuleSet::from_dir(&dir).unwrap();
    // The folder copy has LF endings and the archive CRLF; parsing ignores
    // that, so the results must match exactly.
    assert_eq!(from_dir, fixture_rules());
}

#[test]
fn typed_rules() {
    let g = fixture_rules().game_rules().unwrap();

    let gov = &g.government;
    assert_eq!(gov.preference.len(), 2);
    assert_eq!(gov.preference[0][5], 3);
    assert_eq!(gov.total_tax[6], 40);
    assert_eq!(gov.empire_tax[6], 25);
    assert_eq!(gov.system_tax[6], 15);
    // TESTRACE's default pick is Representative; OTHERS has none.
    assert_eq!(gov.race_series, vec![Some(2), None]);
    assert_eq!(gov.tax_adjustment(0), 3);
    assert_eq!(gov.oppression[1][1], 7);
    assert_eq!(gov.oppression_amount, moo3_core::Fixed::from_int(-8));
    assert_eq!(gov.heavy_foot, [12, 3].map(moo3_core::Fixed::from_int));
    assert_eq!(gov.tax_unrest(3), 12);
    assert_eq!(gov.unrest_check.len(), 4);
    assert_eq!(gov.unrest_check[3][0], 32767);
    assert_eq!(gov.unrest_effects.len(), 6);
    assert_eq!(
        gov.unrest_bad,
        vec![moo3_core::Fixed::from_int(4), moo3_core::Fixed::from_int(2)]
    );
    assert!(gov.unrest_effects[0].is_empty());
    assert_eq!(gov.unrest_effects[1].len(), 2);

    use moo3_data::rules::homeworld::HomeworldKind;
    let hw = &g.homeworlds;
    let easy = hw.for_difficulty(HomeworldKind::Standard, 0);
    assert_eq!(easy.len(), 1);
    assert_eq!(easy[0].regions.len(), 5);
    assert_eq!(easy[0].gravity, None, "-1 means the species' gravity");
    assert_eq!(easy[0].regions[0].population, 4);
    assert_eq!(
        hw.for_difficulty(HomeworldKind::Elder, 4)[0].tech,
        Some((10, 20))
    );
    let b = hw.buildings(HomeworldKind::Standard).unwrap();
    assert_eq!(b.planet, vec!["PlanBldA", "PlanBldB"]);
    assert!(b.region.is_empty());
    let b = hw.buildings(HomeworldKind::Elder).unwrap();
    assert_eq!(b.planet, vec!["PlanBldA"], "empty cells are left out");
    assert_eq!(b.region, vec!["RegBldA", "RegBldB"]);
    assert_eq!(b.areas[0], vec!["FarmBldA"]);
    assert_eq!(b.areas[3], vec!["LabBldA"]);
    assert_eq!(b.areas[4], vec!["GovBldA"]);
    assert_eq!(hw.moon(3).unwrap().temperature, 33);
    assert_eq!(hw.moon(3).unwrap().regions, vec![(1, 1), (2, 0)]);

    assert_eq!(g.specials.black_holes.min_number, 30);
    assert_eq!(g.specials.neutron_stars.d12[11], 1);
    // The specials setting scales the stars per special, truncated.
    use moo3_data::rules::specials::{AVERAGE, FEWER, MORE};
    let fewer = g.specials.for_setting(FEWER);
    assert_eq!(
        (fewer.nebulae.min_number, fewer.nebulae.max_number),
        (112, 52)
    );
    let more = g.specials.for_setting(MORE);
    assert_eq!((more.nebulae.min_number, more.nebulae.max_number), (56, 26));
    assert_eq!(more.nebulae.d12, g.specials.nebulae.d12);
    assert_eq!(g.specials.for_setting(AVERAGE), g.specials);
    assert_eq!((g.start.min_separation, g.start.cluster_mod), (2, 3));
    // `IdealValues` column 4 by row position.
    assert_eq!(g.start.ideal_planet, [5; 8]);
    let p = &g.population;
    // Read like the original: 0.2 is just under 0.2, so 0.2² × 25 truncates
    // to 0; 1.5² × 25 = 56.25.
    assert_eq!((p.ring_limits[0], p.ring_limits[1]), (0, 56));
    assert_eq!(p.cap_by_size[0], moo3_core::Fixed::ZERO);
    assert_eq!(p.cap_by_size[12], moo3_core::Fixed::from_int(9));
    // The original's off-by-one: slot 1 holds the size-2 row.
    assert_eq!(
        p.subterranean[1],
        moo3_core::Fixed::parse_decimal("5.5").unwrap()
    );
    assert_eq!(p.subterranean[12], moo3_core::Fixed::ZERO);
    assert_eq!((p.fertility[4][0], p.fertility[0][7]), (9, 1));
    assert_eq!(p.growth_rate[0], moo3_core::Fixed::from_int(-1));
    // First best column wins a tie.
    assert_eq!(p.preferred_gravity, vec![2, 0]);
    // TerraformCost: the step, the upkeep share (10 / 100), and each
    // level's multiplier and first price.
    let t = &p.terraform;
    assert_eq!(t.step, moo3_core::Fixed::from_int(6));
    assert_eq!(t.upkeep, moo3_core::Fixed::from_int(10).div_int(100));
    assert_eq!(t.levels[0].1, moo3_core::Fixed::from_int(100));
    assert_eq!(t.levels[8].1, moo3_core::Fixed::from_int(20));
    assert_eq!(
        t.levels[1].0,
        moo3_core::Fixed::parse_decimal("1.9").unwrap()
    );

    let stars = &g.stars;
    assert_eq!(stars.ecosystem_density[0], (2, vec![0, 1, 2, 3, 4]));
    assert_eq!(stars.luminosity_class.limit, 100);
    assert_eq!(stars.luminosity_class.pick_heading(30), Some("V"));
    assert_eq!(stars.neighbour_classes["V"], ("I".into(), "W".into()));
    assert_eq!(stars.spectral["K5"].temperature, 4000);
    assert_eq!(stars.spectral["A0"].luminosity.len(), 4);
    assert_eq!(stars.orbits.len(), 10);
    assert_eq!(stars.moon_size.len(), 12);
    assert_eq!(stars.moon_slots[&-2], 3);
    assert_eq!(
        stars
            .planet_size_row(moo3_core::Fixed::from_int(2))
            .map(|r| r.limit),
        Some(110)
    );

    assert_eq!(g.galaxy_configurations.len(), 3, "blank separator skipped");
    let spiral = &g.galaxy_configurations[0];
    assert_eq!(spiral.name, "Test Spiral, Tiny");
    assert_eq!(spiral.key, "A");
    assert_eq!(spiral.menu, GalaxyMenu::Shape);
    assert_eq!(spiral.stars.unwrap().total, 40);
    assert_eq!(spiral.arms.unwrap().arms, 2);
    assert_eq!(spiral.lanes, None);
    assert_eq!(spiral.distances.sprinkle_radius, Some(90));
    assert_eq!(spiral.distances.min_lane_separation, None);
    assert_eq!(spiral.initial_zoom, Some(1.0));
    assert_eq!(spiral.offroad.unwrap().long_max_per_star, 2);
    let lanes = &g.galaxy_configurations[2];
    assert_eq!(lanes.menu, GalaxyMenu::StarLanes);
    assert_eq!(lanes.stars, None);
    assert_eq!(lanes.lanes.unwrap().max_distance, 50);
    assert_eq!(lanes.initial_zoom, None);
    assert_eq!(lanes.offroad, None);

    let levels: Vec<_> = g.star_lanes.levels.iter().map(|l| l.level).collect();
    assert_eq!(levels, [-1, 0, 1], "sorted by level");
    assert_eq!(g.star_lanes.levels[0].travel_cost, None);
    assert_eq!(g.star_lanes.speed.wormhole, 0.5);

    assert_eq!(g.habitability[1].name, "Fixturians");
    assert_eq!(g.habitability[1].temperature_factor, 90);

    let race = &g.races[0];
    assert_eq!(race.name, "TESTRACE");
    assert_eq!(race.modifiers.len(), 3);
    assert_eq!(race.modifiers[2].op, Op::Mul);
    assert_eq!(race.bio_food, None, "blank trailing columns allowed");
    assert_eq!(g.races[1].ui_species, None);
    assert_eq!(g.races[1].techs, Some(50));

    assert_eq!(g.tech.schools[0].type_id, "TS");
    assert_eq!(
        g.tech.field("Fixtr").unwrap().research_cost_exponent_base,
        1.25
    );
    // RaceCreativity: TESTRACE's default pick is the `0` column.
    assert_eq!(g.races[0].creativity.len(), 2);
    assert_eq!(g.races[0].creativity[0].tag, "TechKnow");
    assert_eq!(g.races[1].creativity.len(), 1);
    // Every table RacePicks names adds its default picks, in its order:
    // the fixture names RaceGovernmentSeries, then RaceCreativity.
    assert_eq!(g.races[0].picks[0].tag, "_GSeries");
    assert_eq!(g.races[0].picks[1..], g.races[0].creativity[..]);
    // RacePicks: OTHERS (species 1, race 0) marks Plain in RaceCreativity.
    let traits = moo3_data::rules::race::traits(&fixture_rules()).unwrap();
    assert_eq!(traits.len(), 1);
    assert_eq!(traits[0].0, (1, 0));
    assert_eq!(
        traits[0].1,
        [moo3_data::rules::race::Trait {
            attribute: "Creativi".into(),
            level: "Plain".into()
        }]
    );
    // CUSTOMIZE's picks: points, each option's cost to each race.
    let picks = moo3_data::rules::race::picks(&fixture_rules()).unwrap();
    assert_eq!(picks.points((0, 0)), 5);
    assert_eq!(picks.points((1, 0)), 0);
    let names: Vec<_> = picks.tables.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(names, ["Governe", "Creativi", "Special1"]);
    let gov = &picks.tables[0];
    assert!(!gov.checkbox);
    assert_eq!(gov.options[1].name, "Represen");
    assert_eq!(gov.options[1].description, "RGOVERNR");
    assert_eq!(gov.options[1].modifiers[0].tag, "_GSeries");
    assert_eq!(gov.costs((0, 0)), Some(&[Some(10), Some(0), Some(20)][..]));
    // `R` costs nothing; the Custom row is no race's.
    assert_eq!(
        picks.tables[1].costs((1, 0)),
        Some(&[Some(10), Some(0)][..])
    );
    let special = &picks.tables[2];
    assert!(special.checkbox);
    assert_eq!(special.options.len(), 2, "the padding column is no option");
    assert_eq!(special.options[1].modifiers.len(), 2);
    assert_eq!(special.costs((0, 0)), Some(&[Some(5), None][..]));
    assert_eq!(special.costs((2, 0)), None);
    use moo3_core::Fixed;
    assert_eq!(Some(g.research.primary_field_cost), Fixed::from_ratio(1, 2));
    assert_eq!(
        g.research.percent_per_turn,
        (
            Fixed::parse_decimal("0.2").unwrap(),
            Fixed::parse_decimal("0.4").unwrap()
        )
    );
    assert!(g.modifier_scale.higher_is_better("FixEff"));
    assert!(!g.modifier_scale.higher_is_better("FixCost"));
    assert!(!g.modifier_scale.higher_is_better("FixNote"));
    assert!(g.modifier_scale.higher_is_better("Unlisted"));
    assert_eq!(
        g.modifier_scale.scale("FixCost"),
        Some(('-', moo3_core::Fixed::from_int(20)))
    );
    assert_eq!(g.modifier_scale.scale("Unlisted"), None);

    let start = &g.starting_ships;
    assert_eq!(start.designs.len(), 4);
    assert_eq!(start.designs[0].file, "Fix Colony.shp");
    assert_eq!(start.designs[0].count, 2);
    assert_eq!((start.designs[3].species, start.designs[3].race), (3, 1));
    assert_eq!(start.task_forces.len(), 2);
    let look = &start.task_forces[1];
    assert_eq!(
        (
            look.name.as_str(),
            look.mission,
            look.size,
            look.stealth,
            look.count
        ),
        ("Fix Lookouts", 1, 1, 1, 3)
    );
    let tf = &g.task_forces;
    assert_eq!(tf.sizes.len(), 2);
    let group = &tf.sizes[1];
    assert_eq!(
        (
            group.min,
            group.max,
            group.pickets,
            group.escorts,
            group.mission
        ),
        (3, 7, 1, 1, 1)
    );
    assert_eq!(tf.ships.len(), 10);
    assert_eq!((tf.ships[1].core, tf.ships[1].picket), (0, 1));
    assert_eq!((tf.ships[3].defense, tf.ships[3].speed), (3, 100));
    assert_eq!(tf.ships[0].mandatory, "InfoWeap");
    assert_eq!(tf.ships[2].maximize, "UniSpace");
    assert_eq!(tf.missions.len(), 3);
    assert!(tf.missions[0].escort_rules);
    assert_eq!(tf.missions[0].ships[..4], [1, 0, 0, 3]);
    assert_eq!(tf.missions[2].ships[2], 1);
    assert_eq!(g.colonists.colony[2], 1.5);
    assert_eq!(g.colonists.colony[7], 0.25);
    assert_eq!(g.colonists.outpost, [0.25; 8]);
    assert_eq!(g.research.oppressometer, [2, 1, -1]);
    assert_eq!(g.research.ability, [-2, 2]);
    assert_eq!((g.research.discovery, g.research.overruns_mod), (50, 4));
    assert_eq!(g.research.overrequired, [-3, -1]);
    assert_eq!(g.research.fund_overrun, [0, 0, -2, -1, 0, 0, 5]);
    assert_eq!(
        g.research.project_overrun[1],
        (60, Fixed::from_ratio(1, 2).unwrap())
    );
    assert_eq!(g.research.overrun_amount, [(50, 2, 10), (200, 5, 20)]);
    assert_eq!(g.research.overrun_bonus.len(), 2);
    assert_eq!(g.government.slave_oppression[0][4], -1);
    let fixtr = g.tech.field("Fixtr").unwrap();
    assert_eq!(Some(fixtr.cost_base), moo3_core::Fixed::from_ratio(5, 4));
    assert_eq!(fixtr.cost_multiplier, moo3_core::Fixed::from_int(50));
    let lab = g.tech.application("TstLab01").unwrap();
    assert_eq!(lab.requires.len(), 2);
    assert_eq!(lab.requires[1].level, 5);
    assert_eq!(lab.sort_tags, ["Planet"]);
    assert_eq!(lab.global_modifiers.len(), 1);
    assert_eq!(lab.values[1].op, Op::AtLeast);
    assert_eq!(lab.values[2].value, Value::Range(-3.0, 2.0));
    assert!(g
        .tech
        .application("TstPlate")
        .unwrap()
        .global_modifiers
        .is_empty());
    let plate = g.tech.application("TstPlate").unwrap();
    assert_eq!(plate.string_key, "TATest01");
    assert_eq!(plate.description_key, "TBTest01");
    assert_eq!(g.tech.class("ArmorCls").unwrap().pick_limit, 0);
}

#[test]
fn bad_data_is_reported_with_location() {
    let mut rules = fixture_rules();
    let text =
        "TableStart\tStarLaneInfo\nColumnHeadingsStart\tImproveToCost\tDegradeToCost\tTravelCost\n\
RowHeadingsStart\n0\t100\tlots\t50\nTableEnd\n";
    rules.insert(moo3_data::Spreadsheet::parse_str("StarLane.txt", text).unwrap());
    let err = rules.game_rules().unwrap_err().to_string();
    assert!(
        err.contains("StarLane") && err.contains("DegradeToCost") && err.contains("lots"),
        "{err}"
    );
}

#[test]
fn missing_file_is_reported() {
    let err = RuleSet::default().game_rules().unwrap_err().to_string();
    assert!(err.contains("GalaxyConfigurations"), "{err}");
}

#[test]
fn dea_tables_read_like_the_original() {
    use moo3_core::Fixed;
    let d = fixture_rules().game_rules().unwrap().dea;
    let f = |v: &str| Fixed::parse_decimal(v).unwrap();
    // Rows the file lacks stay 0.
    assert_eq!(d.mineral_terrain[2], [2, 3, 4]);
    assert_eq!(d.mineral_terrain[3], [0, 0, 0]);
    assert_eq!(d.fertility_terrain[3], [6, 3, 0]);
    assert_eq!(d.mine_efficiency, [1, 2, 3, 5, 7, 9]);
    assert_eq!(d.ecosystem[4], [Fixed::ONE, Fixed::from_int(160)]);
    assert_eq!(d.fertility_efficiency[8], Fixed::from_int(6));
    // Per-area tables include Spaceport.
    assert_eq!(d.population_req[0], [Fixed::ONE, Fixed::from_int(5)]);
    assert_eq!(d.population_req.len(), 8);
    assert_eq!(d.base_capacity[6], [17, 7]);
    assert_eq!(d.base_cost, [10, 20, 30, 40, 50, 60, 70, 99]);
    assert_eq!(d.factory_conversion[1], [f("2.5"), Fixed::from_int(5)]);
    assert_eq!(d.base_value("Value3"), Some(f("1.5")));
    assert_eq!(d.base_values.len(), 24);
    assert_eq!(d.gov_dim_ret[2], f("0.9"));
    assert_eq!(d.rec_dim_ret[0], [Fixed::ONE; 4]);
    assert_eq!(d.gov_tax_money[1], [1, 3, 5, 7, 9].map(Fixed::from_int));
    // Outreach is never read.
    assert_eq!(d.mil_dea.len(), 3);
    assert_eq!(
        d.mil_dea[1],
        [0, 1, 2, 3, 4].map(|i| Fixed::from_ratio(i, 2).unwrap())
    );
    assert_eq!(d.rec_dea[1], [0, 2, 4, 6].map(Fixed::from_int));
    assert_eq!(d.gravity_effects[0], [0, 1, 2, 2, 2]);
    assert_eq!(d.gravity_penalties[2], [f("0.6"), f("1.2")]);
    assert_eq!(d.unrest_penalties[4], f("0.5"));
    assert_eq!(d.port_distance[3], [f("0.25"); 12]);
    assert_eq!(d.pollution[19][1], Fixed::from_int(19));
    assert_eq!(d.overdrive_production.len(), 8);
    assert_eq!(
        d.overdrive_production[7],
        [7, 8, 9, 10, 11].map(Fixed::from_int)
    );
    assert_eq!(d.overdrive_research[1][0], Fixed::from_int(2));
}

#[test]
fn entourage_leaders() {
    let rules = fixture_rules().game_rules().unwrap();
    let l = &rules.leaders;
    assert_eq!(l.hire_chance, [0.5, 0.25, 0.125, 0.0625]);
    assert_eq!(l.entourage.len(), 3);
    let a = &l.entourage[0];
    assert_eq!(a.name, "Alpha");
    assert_eq!(a.modifiers.len(), 2);
    assert_eq!(a.modifiers[1].tag, "gTaxColl");
    assert_eq!((a.species, a.race, a.min_luck, a.max_luck), (0, 0, 10, 20));
    let g = &l.entourage[2];
    assert_eq!(
        (g.species, g.race, g.min_luck, g.max_luck),
        (-1, -1, 50, 100)
    );
    // Personality weights, by column position; missing tables read 0.
    assert_eq!(l.kind.len(), 9);
    assert_eq!(l.kind[1].name, "Bold");
    assert_eq!(l.kind[1].weights[..2], [-2, 4]);
    assert_eq!(l.kind[1].weights[20..22], [0, 5]);
    assert_eq!(l.kind[2].weights, [0; 49]);
    assert_eq!(l.nature.len(), 8);
    assert_eq!(l.ability[1].weights[0], 6);
    // Diplomatic is the third government block, after the base column.
    assert_eq!(l.ability[1].weights[1 + 2 * 11 + 1], -9);
}

#[test]
fn combat_rules() {
    let c = fixture_rules().game_rules().unwrap().combat;
    assert_eq!(c.weapons.len(), 2);
    let slug = &c.weapons[1];
    assert_eq!(slug.stats.name, "Test Slug");
    assert_eq!(slug.kind, "Mass");
    assert_eq!((slug.level, slug.index), (5, 1));
    assert_eq!(slug.stats.multifire, 2.0);
    assert_eq!(slug.stats.shield_penetration, 0.5);
    assert_eq!(slug.size_fudge, 1.25);
    assert_eq!(c.weapons[0].stats.armor_piercing, 0.5);
    assert_eq!(c.warheads[0].stats.fire_delay, 40.0);
    assert_eq!(c.warheads[0].size_mod, 0.5);
    let f = &c.fighter_weapons[0];
    assert_eq!(
        (f.min_size, f.damage_capacity, f.fragility),
        (5.0, 8.0, 16.0)
    );
    let k = &c.constants;
    assert_eq!(k.snapshot_length, 500_000.0);
    assert_eq!(k.shield_turns_back_on, 0.5);
    assert_eq!(k.excess_to_generator, 0.25);
    assert_eq!(k.flanking_accuracy, 1.5);
    assert_eq!(k.suppression[1], ("Speed".into(), [0.0, 0.1, 0.3, 0.6]));
    assert_eq!(
        k.crew_quality,
        [("Green".into(), 1.5), ("Seasoned".into(), 1.0)]
    );
    assert_eq!(k.delays[0].1.max, Some(2_000_000.0));
    assert_eq!(k.delays[1].1.max, None);
}

#[test]
fn ground_rules() {
    use moo3_data::rules::ground::stat;
    let g = fixture_rules().game_rules().unwrap().ground;
    // The icon table has no stats and is left out.
    let names: Vec<_> = g.tables.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["UnitLevels", "UnitTypes", "SpecialAttacks"]);
    assert_eq!(g.levels()[1].name, "Hardened");
    assert_eq!(g.levels()[1].stats[stat::ATTACKS], 2.0);
    let walker = &g.unit_types()[1];
    assert_eq!(walker.tag, "TSTWalk");
    assert_eq!(walker.stats[stat::TARGET_PRIORITY], 3.0);
    assert_eq!(walker.stats[stat::HITS], 9.0);
    assert_eq!(walker.stats[stat::RACE_TABLE], 2.0);
    assert_eq!(walker.special, "Stomps");
    assert_eq!(
        g.table("SpecialAttacks").unwrap().rows[0].special,
        "Hurts, a lot"
    );
    assert_eq!(g.formations[1].army, 21);
    assert_eq!(g.formations[0].division, 2);
    assert_eq!(g.troop_ratios[1], 20.0);
    assert_eq!(g.troop_ratios[10], 5.0);
    // No battle plan files in the fixtures: every matchup is even.
    assert_eq!(g.plan_matrix.len(), 23);
    assert!(g.plan_matrix.iter().flatten().all(|&v| v == 100));
    assert!(g.plan_params.iter().flatten().all(|&v| v == 0));
    assert!(g.plan_tags.len() == 46 && g.plan_tags.iter().all(String::is_empty));
    assert_eq!(g.plan_limits.len(), 46);
    assert!(g.plan_limits.iter().all(|l| *l == Default::default()));
    assert_eq!(g.advance, vec![(0, 0)]);
    assert_eq!(g.strength_ratio, vec![(0, 0)]);
    assert!(g.race_modifiers.iter().all(|t| t.is_empty()));
}

#[test]
fn advantage_needed_fills_missing_cells_as_the_original() {
    use moo3_core::Fixed;
    let g = fixture_rules().game_rules().unwrap();
    let need = g.military_build.advantage_needed;
    let d = |s: &str| Fixed::parse_decimal(s).unwrap();
    // By border policy: the fixture gives the quiet front both columns
    // and the defensive front only the first.
    assert_eq!([need[0][0], need[1][0]], [d("1.25"), d("0.75")]);
    assert_eq!([need[0][1], need[1][1]], [d("1.5"), d("0.9")]);
    for policy in 2..5 {
        assert_eq!([need[0][policy], need[1][policy]], [d("1.5"), d("0.9")]);
    }
}
