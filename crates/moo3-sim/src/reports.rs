//! Situation reports (sitreps): what the turn tells each empire.
//!
//! The original posts a report (`0x587b30`, with the args built by
//! `0x587170` for a planet and `0x587410` for a technology) only when the
//! empire is the local player; the port raises it for every empire, so
//! each client keeps its own. A report names its `ReportType` row
//! (`moo3_data::rules::sitrep`) and fills the text's `%Value1%`,
//! `%Value2%`, `%subject%`, `%race1%` and `%race2%`; the frontend turns
//! the values into names and picks one of the row's three texts.
//!
//! Reports are not part of the game's state hash: they are what the turn
//! said, handed out in [`crate::TurnReport::reports`].

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x68dc60: Reports a spy trained or lost, or a special found.
// - 0x6c4680: Reports a spy trained or lost, or a special found.
// - 0x6c47d0: Reports a spy trained or lost, or a special found.
// - 0x6c6000: Reports a spy trained or lost, or a special found.

use crate::modifiers::Tag;
use moo3_core::{EmpireId, StarId};

/// A value a report's text shows.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Value {
    /// A planet, by its star and orbit (`0x587170`: a link to it).
    Planet { star: StarId, orbit: u8 },
    /// A star system.
    Star(StarId),
    /// An empire, by name.
    Empire(EmpireId),
    /// A string id from the string tables, such as a special's name.
    String(Tag),
    /// A technology, by its application id (`0x587410`: a link to it).
    Tech(String),
    /// A senate bill or law (`0x587560`: a link to it), with the empire it
    /// is about.
    Bill {
        id: crate::senate::BillId,
        target: Option<EmpireId>,
    },
    /// A research field, by its id (`Constr`).
    Field(String),
    /// A species, by its family number (its race name).
    Species(i64),
    /// A number.
    Number(i64),
    /// A spy, by its row in `OperativeNames` (`0x5876b0`: its name).
    Spy(i64),
    /// An entourage leader, by name (`0x587500`: a link to the leaders).
    Leader(String),
    /// Something named by the game itself, such as a ship design as it was
    /// called when it was built.
    Text(String),
    /// A region's area, by its kind's code (`DEANM`: "Industry DEA").
    Area(u16),
    /// `count` ground units of a type ([`crate::ground::unit`]).
    Units { kind: u16, count: u32 },
}

/// One report for one empire.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Report {
    /// Who is told.
    pub empire: EmpireId,
    /// The `ReportType` row, such as `SpecialDiscovered`.
    pub kind: String,
    pub value1: Option<Value>,
    pub value2: Option<Value>,
    /// `%Value3%`, which one text uses and `Definitions` does not name.
    pub value3: Option<Value>,
    pub subject: Option<Value>,
    pub race1: Option<EmpireId>,
    pub race2: Option<EmpireId>,
}

impl Report {
    pub fn new(empire: EmpireId, kind: impl Into<String>) -> Self {
        Self {
            empire,
            kind: kind.into(),
            value1: None,
            value2: None,
            value3: None,
            subject: None,
            race1: None,
            race2: None,
        }
    }

    pub fn value1(mut self, v: Value) -> Self {
        self.value1 = Some(v);
        self
    }

    pub fn value2(mut self, v: Value) -> Self {
        self.value2 = Some(v);
        self
    }

    pub fn value3(mut self, v: Value) -> Self {
        self.value3 = Some(v);
        self
    }

    pub fn subject(mut self, v: Value) -> Self {
        self.subject = Some(v);
        self
    }

    pub fn races(mut self, race1: EmpireId, race2: EmpireId) -> Self {
        self.race1 = Some(race1);
        self.race2 = Some(race2);
        self
    }
}

/// What a space battle tells each side (`tCombatResultsForPlayer`
/// slot 11, `0x468970`). A battle over a system gives the system reports:
/// `SBSystemWon` for the side left alone with ships and `SBSystemLost` for
/// the other. A battle for a planet (`assault`)
/// tells the attackers `SBAttackWon` or `SBAttackLost` and the planet's
/// side `SBDefendWon` or `SBDefendLost`; one that nothing defended gives
/// `TheirPlanetDefenseless`, and `OurPlanetDefenseless` to its owner. With no winner both give `SBNoFight`
/// when the missions called it off and `SBDraw` when time ran out. Value 1 is the star
/// or the planet, value 2 the casualties in percent, rounded and
/// kept to 0 to 100: the hull points of the empire's own ships lost over
/// those it had, so 0 when every ship got away and when only planets fought.
/// Every empire of a side is told, one with nothing in the fight too (its
/// planets, in a fight away from them), but of a planet that nothing
/// defended only its owner is, not the owner's allies.
pub fn battle(b: &crate::battle::BattleRecord, assault: Option<Assault>) -> Vec<Report> {
    let open = assault.and_then(|a| a.defenceless);
    let place = match assault {
        Some(a) => Value::Planet {
            star: b.star,
            orbit: a.orbit,
        },
        None => Value::Star(b.star),
    };
    (0..2)
        .flat_map(|i| b.shares(i).into_iter().map(move |own| (i, own)))
        .filter_map(|(i, own)| {
            let kind = match b.winner {
                Some(w) => match (assault.map(|a| a.defender == i), w == b.empires[i]) {
                    (Some(false), true) if open.is_some() => kind::THEIR_PLANET_DEFENSELESS,
                    (Some(false), true) => kind::SB_ATTACK_WON,
                    (Some(false), false) => kind::SB_ATTACK_LOST,
                    (Some(true), true) => kind::SB_DEFEND_WON,
                    (Some(true), false) if open == Some(own.empire) => kind::OUR_PLANET_DEFENSELESS,
                    (Some(true), false) if open.is_some() => return None,
                    (Some(true), false) => kind::SB_DEFEND_LOST,
                    (None, true) => kind::SB_SYSTEM_WON,
                    (None, false) => kind::SB_SYSTEM_LOST,
                },
                None if b.called_off => kind::SB_NO_FIGHT,
                None => kind::SB_DRAW,
            };
            let hurt = b.casualties.iter().find(|c| c.0 == own.empire);
            Some(
                Report::new(own.empire, kind)
                    .value1(place.clone())
                    .value2(Value::Number(hurt.map_or(0, |c| c.1))),
            )
        })
        .collect()
}

/// What a ground battle tells each side (`0x5978a0`), whatever came of it:
/// value 1 is the other empire, value 2 the planet, value 3 how many
/// regions changed hands. The original has these in the program, not in the
/// report table.
pub fn ground(b: &crate::ground::GroundRecord) -> [Report; 2] {
    use crate::ground::{CONQUERED, REPULSED};
    let kinds = match b.result {
        CONQUERED => [kind::GROUND_ATTACK_WON, kind::GROUND_DEFENCE_LOST],
        REPULSED => [kind::GROUND_ATTACK_LOST, kind::GROUND_DEFENCE_WON],
        1.. => [kind::GROUND_ATTACK_GAIN, kind::GROUND_DEFENCE_LOSS],
        0 => [kind::GROUND_ATTACK_HELD, kind::GROUND_DEFENCE_HELD],
        _ => [kind::GROUND_ATTACK_LOSS, kind::GROUND_DEFENCE_GAIN],
    };
    [0, 1].map(|i| {
        Report::new(b.empires[i], kinds[i])
            .value1(Value::Empire(b.empires[1 - i]))
            .value2(Value::Planet {
                star: b.star,
                orbit: b.orbit,
            })
            .value3(Value::Number(b.result.abs()))
    })
}

/// The planet a battle was fought for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Assault {
    pub orbit: u8,
    /// The side (0 or 1) that holds it.
    pub defender: usize,
    /// Its owner, if nothing defended it and it fell without a fight.
    pub defenceless: Option<EmpireId>,
}

/// What a step of a spy's life tells its owner and, for the first ten, the
/// empire it works in (`0x68dbf0`, by its number less one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpyNews {
    Built,
    DeadNoLuck,
    DeadImprisonedKilled,
    DeadSuicideCaptured,
    DeadKilledCaptured,
    DeadSuicideEscaping,
    DeadKilledEscaping,
    DeadKilledSqueeze,
    PrisonEscapeCapture,
    PrisonSqueeze,
    EscapesPrison,
    EscapesCapture,
    SqueezeLetGo,
    InsertFailedEvades,
    MissionFailedEvades,
    ExtractFailedEvades,
    MissionFailed,
    InsertFailed,
    ExtractFailed,
    InsertSuccess,
    ExtractSuccess,
}

impl SpyNews {
    /// Its `ReportType` row.
    pub fn kind(self) -> String {
        format!("Spy{self:?}")
    }

    /// Whether the empire the spy works in hears of it too, under the
    /// row's name with an `E` (`0x68dae0`).
    pub fn both(self) -> bool {
        (Self::DeadImprisonedKilled as u8..=Self::EscapesCapture as u8).contains(&(self as u8))
    }
}

/// The reports of `news` about a spy of `owner` in `target`: the owner's
/// with the spy as value 1 and the target as value 2 (`0x68da20`), the
/// target's with the owner as value 1 (`0x68dae0`). A spy at home in its
/// own empire tells nothing (`0x68dbf0`).
pub fn spy(news: SpyNews, owner: EmpireId, target: Option<EmpireId>, name: i64) -> Vec<Report> {
    if target == Some(owner) {
        return Vec::new();
    }
    let mut own = Report::new(owner, news.kind()).value1(Value::Spy(name));
    own.value2 = target.map(Value::Empire);
    let mut out = vec![own];
    if let Some(t) = target.filter(|_| news.both()) {
        out.push(Report::new(t, format!("{}E", news.kind())).value1(Value::Empire(owner)));
    }
    out
}

/// A finished queue item (`0x665470`, `0x665980`): the planet, and what
/// was built, with how many when it is more than one (`0x665270`, `" x
/// %d"`; ships and ground units only). Ships, ground units and whatever
/// the military queue made are `MiltConstructionComplete`, the rest
/// `ConstructionComplete`.
pub fn built(
    owner: EmpireId,
    planet: Value,
    item: &crate::shipyard::BuildItem,
    military: bool,
    designs: &[crate::fleet::Design],
) -> Report {
    let ship = item.building.is_none() && !item.troop && military;
    let what = match item.building {
        Some((id, _)) => Value::Tech(id.to_string()),
        None if item.troop => Value::Units {
            kind: item.design,
            count: u32::from(item.count),
        },
        None if ship => {
            let name = designs
                .get(usize::from(item.design))
                .map_or("", |d| d.name.as_str());
            Value::Text(match item.count {
                0 | 1 => name.to_owned(),
                n => format!("{name} x {n}"),
            })
        }
        None => Value::Area(item.design),
    };
    let kind = if military || item.troop {
        kind::MILT_CONSTRUCTION_COMPLETE
    } else {
        kind::CONSTRUCTION_COMPLETE
    };
    Report::new(owner, kind).value1(planet).value2(what)
}

/// Each owned planet's unrest, told to its owner every turn (planet
/// slot 358, `0x699150`, ends with `0x6aeb60`): the highest unrest state
/// of its regions (`+0x14c`, slot 359 `0x699630`) of 1, 2 or 3 gives
/// `Unrest1`, `Unrest2` or `Unrest3` with the planet; calm, revolt and
/// subjugation say nothing.
///
/// A planet that fell this turn tells nobody: its old owner still has it,
/// and its regions are Subjugated (5), of which there is no line.
///
/// Before that a planet tells how much its revolts pulled down
/// (`0x699630`, `RevoltDestroyBuildings`): `wrecked`, by star and orbit.
pub fn unrest(
    systems: &[Option<crate::system::StarSystem>],
    fallen: &[(StarId, u8)],
    wrecked: &[(StarId, u8, u32)],
) -> Vec<Report> {
    let mut out = Vec::new();
    for (i, s) in systems.iter().enumerate() {
        for p in s.iter().flat_map(|s| &s.planets) {
            let Some(owner) = p.owner else { continue };
            let star = StarId(i as u32);
            let orbit = p.orbit;
            let gone = wrecked.iter().find(|w| (w.0, w.1) == (star, orbit));
            if let Some(&(.., count)) = gone {
                out.push(
                    Report::new(owner, kind::REVOLT_DESTROY_BUILDINGS)
                        .value1(Value::Planet { star, orbit })
                        .value2(Value::Number(i64::from(count))),
                );
            }
            if fallen.contains(&(StarId(i as u32), p.orbit)) {
                continue;
            }
            let state = p.body.regions.iter().map(|r| r.unrest_state).max();
            let kind = match state {
                Some(1) => kind::UNREST[0],
                Some(2) => kind::UNREST[1],
                Some(3) => kind::UNREST[2],
                _ => continue,
            };
            out.push(Report::new(owner, kind).value1(Value::Planet {
                star: StarId(i as u32),
                orbit: p.orbit,
            }));
        }
    }
    out
}

/// The original's steps of a turn that tell something, in its order. A
/// report goes at the end of its list (`0x5879a0`) and nothing sorts the
/// lists (`0x5880b0`), so this is the order the SitRep shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Step {
    /// The orders and the answers to offers (turn step 5, `0x4ac530`).
    Orders,
    /// Then each empire's research (`0x55cf00`).
    Research,
    /// Its update (slot 78, `0x6777c0`): what the military cannot keep up
    /// (`0x632850`).
    ForceCuts,
    /// Forces marked to disband (sector slot 45, `0x6c34a0`).
    Disbands,
    /// Its planets spend and build (planet slot 45, `0x69be90`).
    Spending,
    /// The intelligence office trains (`0x68c900`).
    Training,
    /// Military grants build (`0x633990`).
    Grants,
    /// The spies' phases, the battles, bombardment and ground combat
    /// (steps 6 to 13).
    Fighting,
    /// Ageing the galaxy (step 14, `0x4ac190`): random events (`0x6baba0`).
    Events,
    /// Each empire's turn (slot 44, `0x6736f0`): worn out spies and leaders
    /// who die.
    Officers,
    /// Colony and outpost ships of the systems, then of task forces.
    SystemShips,
    TaskForceShips,
    /// Contact made or lost (`0x67b3b0`).
    Contact,
    /// A leader hired (`0x673340`).
    Hired,
    /// Antaran expeditions (`0x464160`).
    Expeditions,
    /// Every star's turn (`0x6d4bf0`), star by star: its planets, then what
    /// is found there, the whole system last.
    Stars,
    /// The planets' ownership check (`0x69c8b0`), star by star.
    Owners,
    /// The senate, then the relations (`0x5be770`).
    Diplomacy,
    /// Migration targets (`0x67cab0`).
    Migration,
    /// The empires' deaths, then the person's own advisers (`0x654780`).
    After,
}

/// Which [`Step`] each of a turn's reports belongs to. The port runs some
/// steps at another time than the original (its planets spend as the galaxy
/// ages), where nothing but the order of the reports can tell; this puts
/// them in the original's order.
#[derive(Debug, Default)]
pub(crate) struct Steps {
    /// The index of a step's first report.
    from: Vec<(usize, Step)>,
}

impl Steps {
    /// The reports from here on, after those in `reports`, are `step`'s.
    pub(crate) fn at(&mut self, step: Step, reports: &[Report]) {
        self.from.push((reports.len(), step));
    }

    /// `reports` in the original's order; within a step they stay as they
    /// were raised.
    pub(crate) fn sort(self, reports: Vec<Report>) -> Vec<Report> {
        let mut from = self.from.into_iter().peekable();
        let mut step = Step::Orders;
        let mut place = Place::default();
        let mut keyed = Vec::with_capacity(reports.len());
        for (i, r) in reports.into_iter().enumerate() {
            while let Some((_, next)) = from.next_if(|f| f.0 <= i) {
                step = next;
                place = Place::default();
            }
            if matches!(step, Step::Stars | Step::Owners) {
                // One that names no place follows from the one before it.
                place = Place::of(&r).unwrap_or(place);
            }
            keyed.push(((step, place), r));
        }
        keyed.sort_by_key(|k| k.0);
        keyed.into_iter().map(|k| k.1).collect()
    }
}

/// Where in a pass over the stars a report comes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    star: u32,
    /// 0 for the planets' own turns, 1 for finds, 2 for a system explored.
    part: u8,
    orbit: u8,
}

impl Place {
    fn of(r: &Report) -> Option<Self> {
        let found = [kind::SPECIAL_DISCOVERED, kind::SPLINTER_COLONY].contains(&r.kind.as_str());
        [&r.value1, &r.value2]
            .into_iter()
            .flatten()
            .find_map(|v| match v {
                Value::Planet { star, orbit } => Some(Self {
                    star: star.0,
                    part: u8::from(found),
                    orbit: *orbit,
                }),
                Value::Star(star) => Some(Self {
                    star: star.0,
                    part: 2,
                    orbit: 0,
                }),
                _ => None,
            })
    }
}

/// The report kinds the port raises so far.
pub mod kind {
    /// A special found (`tSpecialImp` slots 2 and 3): value 1 the planet,
    /// value 2 the special's name.
    pub const SPECIAL_DISCOVERED: &str = "SpecialDiscovered";
    /// Natives found in a splinter colony (`0x6c57e0`): value 1 their
    /// species, value 2 the planet.
    pub const SPLINTER_COLONY: &str = "SPLINCOL";
    /// A planet lost for want of people (`0x69c8b0`): value 1 the planet.
    pub const LOST_PLANET_POP_DOWN: &str = "LostPlanetPopDown";
    /// A planet the empire's people settled became its colony
    /// (`0x69c8b0`): value 1 the planet.
    pub const NEW_COLONY: &str = "NewColony";
    /// People migrated to a planet the empire made a migration target
    /// (`0x693b40`): value 1 the planet, value 2 how many, in
    /// thousandths of a unit.
    pub const TARGETED_MIGRATION: &str = "TargetedMigration";
    /// First contact with an empire (`0x5bd720`): value 1 the empire.
    pub const FIRST_CONTACT: &str = "FirstContact";
    /// Contact made again after it was lost: value 1 the empire.
    pub const REESTABLISH_CONTACT: &str = "ReestablishContact";
    /// A planet's unrest ([`unrest`]).
    pub const UNREST: [&str; 3] = ["Unrest1", "Unrest2", "Unrest3"];
    /// Diplomacy (`0x5b3a20`, a side's turn): value 2 the other empire.
    pub const ENFORCED_PEACE_EXPIRING: &str = "EnforcedPeaceExpiring";
    pub const ENFORCED_PEACE_EXPIRED: &str = "EnforcedPeaceExpired";
    pub const BROKEN_TRADE_AGREEMENT: &str = "BrokenTradeAgreement";
    pub const BROKEN_TREATY: &str = "BrokenTreaty";
    pub const DECLARED_WAR: &str = "DeclaredWar";
    pub const DECLINED_OFFER: &str = "DeclinedOffer";
    pub const COUNTER_OFFER: &str = "CounterOffer";
    pub const ACCEPTED_OFFER: &str = "AcceptedOffer";
    /// The galaxy's diplomacy (`0x5be770`): pronouncements read this
    /// turn other than broken agreements and wars. No values.
    pub const PENDING_MESSAGES: &str = "PendingMessages";
    /// The senate's bills: value 1 the bill.
    pub const BILL_PROPOSED: &str = "BillProposed";
    pub const BILL_SECONDED: &str = "BillSeconded";
    pub const BILL_FAIL: &str = "BillFail";
    /// The senate's elections: value 1 the title, or the president.
    pub const SENATE_ELECTION_STARTS: &str = "SenateElectionStarts";
    pub const NEW_PRESIDENT: &str = "NewPresident";
    pub const PRES_REELECTED: &str = "PresReelected";
    /// A war that lapses (`0x5b2420`) and contact lost (`0x5bdb90`): value
    /// 1 the other empire.
    pub const WAR_LAPSE: &str = "WarLapse";
    pub const LOSE_CONTACT: &str = "LoseContact";
    /// An empire destroyed (`0x675ec0`, to its conqueror) or eliminated
    /// (`0x675ec0` and `0x4ae1b0`, to the empires in contact with it):
    /// value 1 the empire.
    pub const EMPIRE_KILLED: &str = "EmpireKilled";
    pub const EMPIRE_DIED: &str = "EmpireDied";
    /// A research field's level done (`0x55cf00`): value 1 the field,
    /// value 2 the level.
    pub const TECH_LEVEL: &str = "TechTheoreticalComplete";
    /// A technology comes in sight, or can be researched (`0x55d3c0`):
    /// value 1 the technology, as in every report on a project.
    pub const TECH_VISIBLE: &str = "TechProjectVisible";
    pub const TECH_AVAILABLE: &str = "TechProjectAvailable";
    /// A project done (`0x55ec90`), the second when its overrun gave the
    /// first field a bonus.
    pub const TECH_COMPLETE: &str = "TechProjectComplete";
    pub const TECH_POSITIVE_OVERRUN: &str = "TechPositiveOverrun";
    /// A project overran and was held up (`0x55e740`): value 2 the turns
    /// it still needs.
    pub const TECH_OVERRUN: &str = "TechOverrun";
    /// A technology's project at 90% of its cost or more and not done
    /// (`0x55e740`), each turn it stays there.
    pub const TECH_PROTOTYPE: &str = "TechPrototype";
    /// Fewer than 11 turns of money left (`0x654780`): value 1 the turns.
    pub const EMPIRE_BANKRUPT: &str = "EmpireBankrupt";
    /// A leader joined the entourage (`0x673340`): value 1 the leader, a
    /// link.
    pub const ENTOURAGE_LEADER: &str = "EntourageLeader";
    /// A leader's luck ran out (`0x68e800`): value 1 the leader, whose name
    /// is no link here.
    pub const LEADER_DIED: &str = "LeaderDied";
    /// The military scraps forces its maintenance budget cannot pay for
    /// (`0x632850`): no values.
    pub const MILITARY_MAINT_RESERVE_SCRAP: &str = "MilitaryMaintReserveScrap";
    /// A planet scrapped improvements or defences it could not keep up
    /// (`0x6aa1a0`): value 1 the planet.
    pub const ECON_MAINT_SCRAP: &str = "EconDevMaintScrap";
    pub const SECURITY_MAINT_SCRAP: &str = "SecurityMaintScrap";
    /// The same for planetary buildings. The original asks for
    /// `PlanetMaintScrap`, which the table does not have, so nothing is told
    /// (original bug 51): only in version 1.3 ([`NEWER`]).
    pub const SOCIAL_MAINT_SCRAP: &str = "SocialMaintScrap";
    /// An outpost ship landed (`0x462bc0`): value 1 the planet. One of
    /// [`NEWER`], as the next two.
    pub const OUTPOST_SHIP_LANDED: &str = "OutpostShipLanded";
    /// A colony or outpost ship was sent to a planet of the Guardian's
    /// (`0x49aef0`): value 1 the planet, each turn it tries.
    pub const COLONY_FAILED_GUARDIAN: &str = "ColonyFailedGuardianPlanet";
    /// No one seconded a bill (`0x5c3c50`), told to its proposer: value 1 the
    /// bill.
    pub const BILL_NOT_SECONDED: &str = "BillNotSeconded";
    /// What only a game of version 1.3 tells. The original files these too,
    /// but its report table has no row for them (original bugs 22 and 51), so
    /// its player never hears. They are raised in every game and dropped
    /// from one of the original's as the turn ends.
    pub const NEWER: [&str; 4] = [
        SOCIAL_MAINT_SCRAP,
        OUTPOST_SHIP_LANDED,
        COLONY_FAILED_GUARDIAN,
        BILL_NOT_SECONDED,
    ];
    /// A colony task force got away from a space battle and turned back
    /// (`0x639770`). The text shows no value.
    pub const COLONY_SHIP_BLOCKED: &str = "ColonyShipBlocked";
    /// A planet lost to revolt (`0x6aeca0`): value 1 the planet.
    pub const REVOLT_PLANET_LEFT: &str = "RevoltPlanetLeft";
    /// What a planet's revolts pulled down this turn (`0x699630`): value 1
    /// the planet, value 2 how many buildings and areas went.
    pub const REVOLT_DESTROY_BUILDINGS: &str = "RevoltDestroyBuildings";
    /// A system explored by a task force (`0x6d7070`): value 1 the star.
    pub const EXP_ENTIRE_SYSTEM: &str = "ExpEntireSystem";
    /// A bombardment (`0x6a5970`): value 1 the other empire, value 2 the
    /// planet.
    pub const THEY_BOMBARDED: &str = "TheyBombarded";
    pub const WE_BOMBARDED: &str = "WeBombarded";
    /// A planet destroyed (`0x6a5970`), with the same values.
    pub const THEY_DESTROYED: &str = "TheyDestroyed";
    pub const WE_DESTROYED: &str = "WeDestroyed";
    /// Battles ([`battle`]).
    pub const SB_SYSTEM_WON: &str = "SBSystemWon";
    pub const SB_SYSTEM_LOST: &str = "SBSystemLost";
    pub const SB_ATTACK_WON: &str = "SBAttackWon";
    pub const SB_ATTACK_LOST: &str = "SBAttackLost";
    pub const SB_DEFEND_WON: &str = "SBDefendWon";
    pub const SB_DEFEND_LOST: &str = "SBDefendLost";
    pub const THEIR_PLANET_DEFENSELESS: &str = "TheirPlanetDefenseless";
    pub const OUR_PLANET_DEFENSELESS: &str = "OurPlanetDefenseless";
    pub const SB_DRAW: &str = "SBDraw";
    /// How a ground battle ended ([`super::ground`]), for the attacker and
    /// for the planet's owner. The names are the port's.
    pub const GROUND_ATTACK_WON: &str = "GroundAttackWon";
    pub const GROUND_ATTACK_LOST: &str = "GroundAttackLost";
    pub const GROUND_ATTACK_GAIN: &str = "GroundAttackGain";
    pub const GROUND_ATTACK_LOSS: &str = "GroundAttackLoss";
    pub const GROUND_ATTACK_HELD: &str = "GroundAttackHeld";
    pub const GROUND_DEFENCE_WON: &str = "GroundDefenceWon";
    pub const GROUND_DEFENCE_LOST: &str = "GroundDefenceLost";
    pub const GROUND_DEFENCE_GAIN: &str = "GroundDefenceGain";
    pub const GROUND_DEFENCE_LOSS: &str = "GroundDefenceLoss";
    pub const GROUND_DEFENCE_HELD: &str = "GroundDefenceHeld";
    pub const SB_NO_FIGHT: &str = "SBNoFight";
    /// A queue item finished ([`super::built`]).
    pub const CONSTRUCTION_COMPLETE: &str = "ConstructionComplete";
    pub const MILT_CONSTRUCTION_COMPLETE: &str = "MiltConstructionComplete";
    /// A colony ship landed (`0x4627c0`): value 1 the planet.
    pub const COLONY_SHIP_LANDED: &str = "ColonyShipLanded";
    /// A colony task force found its planet held (`0x49aef0`): value 1
    /// the planet, value 2 its owner.
    pub const COLONY_FAILED_COLONY_EXISTS: &str = "ColonyFailedColonyExists";
    /// The same for an outpost task force.
    pub const OUTPOST_FAILED_COLONY_EXISTS: &str = "OutpostFailedColonyExists";
    /// A colony ship found no region to land in: value 1 the planet.
    pub const COLONY_FAILED_NO_REGION: &str = "ColonyFailedNoRegion";
    /// The same for an outpost ship.
    pub const OUTPOST_FAILED_NO_REGION: &str = "OutpostFailedNoRegion";
    /// An outpost ship found an outpost on its planet (`0x462bc0`): value 1
    /// the planet, value 2 whose it is.
    pub const OWNED_OUTPOST_EXISTS: &str = "OwnedOutpostExists";
    /// The same when the outpost is nobody's any more.
    pub const UNOWNED_OUTPOST_EXISTS: &str = "UnownedOutpostExists";
    /// A task force disbanded into the reserve (`0x49c460`): value 1 the
    /// longest wait of its ships, value 2 its name, value 3 its ships.
    pub const TASK_FORCE_DISBAND: &str = "TaskForceDisband";
    /// A ground force broken up (`0x59d920`), with the same values for its
    /// units.
    pub const GROUND_FORCE_DISBAND: &str = "GroundForceDisband";
    /// A ground force formed on a planet (`0x591970`): value 1 the planet.
    pub const GROUND_FORCE_FORMED: &str = "GroundForceFormed";
    /// The ministry sends a colony ship (`0x6274c0`) or an outpost ship
    /// (`0x627e30`): value 1 the planet.
    pub const COLONY_TF_CHRISTENED: &str = "ColonyTFChristened";
    pub const OUTPOST_TF_CHRISTENED: &str = "OutpostTFChristened";
    /// The ministry gives up on a colony task force that failed to settle
    /// twice (`0x65b200`): value 1 the star.
    pub const COLONY_TF_DISBANDED: &str = "ColonyTFDisbanded";
    /// A person formed a task force (order 47, `0x61d170`; those the
    /// ministries form say nothing): value 1 the star.
    pub const TASK_FORCE_FORMED: &str = "TaskForceFormed";
    /// A scandal stirs unrest in an empire (`0x689ed0`): value 1 its
    /// capital.
    pub const CITIZEN_FEAR: &str = "CitizenFearT";
    /// A scandal, in a game of version 1.3 (the original has the texts and never
    /// posts them): to the empire that blames another (value 1), to the spy's
    /// owner rightly blamed and to an empire wrongly blamed (value 1 who blames
    /// it).
    pub const SCANDAL_ACCUSER: &str = "ScandalAccuser";
    pub const SCANDAL_CORRECT: &str = "ScandalCorrect";
    pub const SCANDAL_LIE: &str = "ScandalLie";
    /// A project sabotaged (`0x55fd80`): value 1 the technology, value 2
    /// the turns left, value 3 its points a turn. The table has no such
    /// row, so nothing shows.
    pub const TECH_OVERRUN_UNKNOWN: &str = "TechOverrunRaceUnknown";
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::battle::BattleRecord;

    #[test]
    fn unrest_is_told_each_turn_from_the_worst_region() {
        let mut p = crate::specials::tests::planet(3);
        p.owner = Some(EmpireId(2));
        p.body.regions[1].unrest_state = 2;
        p.body.regions[2].unrest_state = 1;
        let mut systems = vec![crate::specials::tests::system(p)];
        let out = unrest(&systems, &[], &[]);
        assert_eq!(out.len(), 1);
        assert_eq!(
            (out[0].empire, out[0].kind.as_str()),
            (EmpireId(2), "Unrest2")
        );
        // Nor of a planet conquered this turn.
        let here = (StarId(0), systems[0].as_ref().unwrap().planets[0].orbit);
        assert!(unrest(&systems, &[here], &[]).is_empty());
        // In revolt, or with no owner, nothing is said.
        {
            let p = &mut systems[0].as_mut().unwrap().planets[0];
            p.body.regions[1].unrest_state = crate::government::REVOLT;
            p.body.regions[2].unrest_state = 0;
        }
        assert!(unrest(&systems, &[], &[]).is_empty());
        {
            let p = &mut systems[0].as_mut().unwrap().planets[0];
            p.body.regions[1].unrest_state = 3;
            p.owner = None;
        }
        assert!(unrest(&systems, &[], &[]).is_empty());
    }

    #[test]
    fn a_battle_for_a_planet_names_it_and_who_attacked() {
        let (a, b) = (EmpireId(1), EmpireId(2));
        let mut r = BattleRecord {
            star: StarId(7),
            empires: [a, b],
            ships: [3, 0],
            planets: [0, 1],
            hull: [30, 0],
            lost: [3, 0],
            retreated: [0, 0],
            winner: Some(b),
            called_off: false,
            allies: Default::default(),
            casualties: vec![(a, 40)],
            film: None,
            fought: Default::default(),
        };
        let mut at = Assault {
            orbit: 4,
            defender: 1,
            defenceless: None,
        };
        let kinds = |r: &BattleRecord, at| -> Vec<String> {
            let out = battle(r, Some(at));
            let planet = Value::Planet {
                star: StarId(7),
                orbit: 4,
            };
            assert!(out.iter().all(|x| x.value1.as_ref() == Some(&planet)));
            let hurt: Vec<_> = out.iter().map(|x| x.value2.clone()).collect();
            assert_eq!(hurt[0], Some(Value::Number(40)));
            assert!(hurt[1..].iter().all(|h| *h == Some(Value::Number(0))));
            out.into_iter().map(|x| x.kind).collect()
        };
        assert_eq!(kinds(&r, at), [kind::SB_ATTACK_LOST, kind::SB_DEFEND_WON]);
        r.winner = Some(a);
        assert_eq!(kinds(&r, at), [kind::SB_ATTACK_WON, kind::SB_DEFEND_LOST]);
        at.defenceless = Some(b);
        assert_eq!(
            kinds(&r, at),
            [kind::THEIR_PLANET_DEFENSELESS, kind::OUR_PLANET_DEFENSELESS]
        );
        r.winner = None;
        assert_eq!(kinds(&r, at), [kind::SB_DRAW, kind::SB_DRAW]);
        // An ally of the owner is told of a defence lost, but not that
        // nothing defended the planet.
        let ally = crate::battle::Ally {
            empire: EmpireId(3),
            ships: 0,
            planets: 1,
            lost: 0,
            retreated: 0,
        };
        r.winner = Some(a);
        r.planets[1] = 2;
        r.allies[1].push(ally);
        assert_eq!(kinds(&r, at).len(), 2);
        at.defenceless = None;
        assert_eq!(kinds(&r, at).len(), 3);
    }

    /// A person's planets are at the star, and their ally's ships meet the
    /// enemy away from them: the person hears how it went too.
    #[test]
    fn an_empire_with_nothing_in_the_fight_is_told_of_it() {
        let (a, b, c) = (EmpireId(1), EmpireId(2), EmpireId(3));
        let mut r = BattleRecord {
            star: StarId(7),
            empires: [a, b],
            ships: [18, 18],
            planets: [0, 0],
            hull: [30, 30],
            lost: [18, 16],
            retreated: [0, 0],
            winner: Some(b),
            called_off: false,
            allies: Default::default(),
            casualties: vec![(c, 100), (b, 86)],
            film: None,
            fought: Default::default(),
        };
        r.allies[0].push(crate::battle::Ally {
            empire: c,
            ships: 18,
            planets: 0,
            lost: 18,
            retreated: 0,
        });
        let told: Vec<_> = battle(&r, None)
            .into_iter()
            .map(|x| (x.empire, x.kind, x.value2))
            .collect();
        let percent = |n| Some(Value::Number(n));
        assert_eq!(
            told,
            [
                (a, kind::SB_SYSTEM_LOST.to_string(), percent(0)),
                (c, kind::SB_SYSTEM_LOST.to_string(), percent(100)),
                (b, kind::SB_SYSTEM_WON.to_string(), percent(86)),
            ]
        );
    }

    #[test]
    fn both_sides_hear_how_a_ground_battle_ended() {
        use crate::ground::{CONQUERED, REPULSED};
        let mut b = crate::radio::tests::even();
        let mut told = |result| {
            b.result = result;
            let r = ground(&b);
            assert_eq!([r[0].empire, r[1].empire], b.empires);
            assert_eq!(r[0].value1, Some(Value::Empire(b.empires[1])));
            let n = r[1].value3.clone();
            (r.map(|r| r.kind), n)
        };
        for (result, kinds) in [
            (CONQUERED, ["GroundAttackWon", "GroundDefenceLost"]),
            (REPULSED, ["GroundAttackLost", "GroundDefenceWon"]),
            (2, ["GroundAttackGain", "GroundDefenceLoss"]),
            (0, ["GroundAttackHeld", "GroundDefenceHeld"]),
            (-2, ["GroundAttackLoss", "GroundDefenceGain"]),
        ] {
            let number = Some(Value::Number(result.abs()));
            assert_eq!(told(result), (kinds.map(String::from), number));
        }
    }

    #[test]
    fn a_turns_reports_come_in_the_originals_order() {
        let at = |star, orbit| Value::Planet {
            star: StarId(star),
            orbit,
        };
        let told = |kind: &str| Report::new(EmpireId(1), kind);
        let mut all = vec![told("TaskForceFormed")];
        let mut steps = Steps::default();
        steps.at(Step::Fighting, &all);
        all.push(told("SpyPrisonSqueezeE"));
        all.push(told(kind::SB_DRAW));
        steps.at(Step::Spending, &all);
        all.push(told("first"));
        all.push(told("second"));
        // A step that told nothing.
        steps.at(Step::Contact, &all);
        steps.at(Step::Stars, &all);
        all.push(told("Unrest1").value1(at(3, 2)));
        all.push(told("Unrest2").value1(at(4, 1)));
        all.push(told(kind::EXP_ENTIRE_SYSTEM).value1(Value::Star(StarId(3))));
        all.push(told(kind::SPECIAL_DISCOVERED).value1(at(3, 1)));
        // What a find gave has no place of its own.
        all.push(told(kind::TECH_AVAILABLE));
        steps.at(Step::Disbands, &all);
        all.push(told(kind::GROUND_FORCE_DISBAND));
        let kinds: Vec<String> = steps.sort(all).into_iter().map(|r| r.kind).collect();
        assert_eq!(
            kinds,
            [
                "TaskForceFormed",
                kind::GROUND_FORCE_DISBAND,
                "first",
                "second",
                "SpyPrisonSqueezeE",
                kind::SB_DRAW,
                "Unrest1",
                kind::SPECIAL_DISCOVERED,
                kind::TECH_AVAILABLE,
                kind::EXP_ENTIRE_SYSTEM,
                "Unrest2",
            ]
        );
    }

    #[test]
    fn spies_tell_their_owner_and_sometimes_their_target() {
        let (a, b) = (EmpireId(1), EmpireId(2));
        let out = spy(SpyNews::EscapesCapture, a, Some(b), 5);
        assert_eq!(out.len(), 2);
        assert_eq!(
            (out[0].empire, out[0].kind.as_str()),
            (a, "SpyEscapesCapture")
        );
        assert_eq!(out[0].value1, Some(Value::Spy(5)));
        assert_eq!(out[0].value2, Some(Value::Empire(b)));
        assert_eq!(
            (out[1].empire, out[1].kind.as_str()),
            (b, "SpyEscapesCaptureE")
        );
        assert_eq!(out[1].value1, Some(Value::Empire(a)));
        assert_eq!(spy(SpyNews::SqueezeLetGo, a, Some(b), 5).len(), 1);
        assert_eq!(spy(SpyNews::DeadNoLuck, a, Some(b), 5).len(), 1);
        assert_eq!(spy(SpyNews::Built, a, None, 5).len(), 1);
        assert!(spy(SpyNews::DeadNoLuck, a, Some(a), 5).is_empty());
    }

    #[test]
    fn battles_tell_both_sides_with_their_losses() {
        let (a, b) = (EmpireId(1), EmpireId(2));
        let mut r = BattleRecord {
            star: StarId(7),
            empires: [a, b],
            ships: [3, 4],
            planets: [0, 0],
            hull: [30, 40],
            lost: [1, 4],
            retreated: [0, 0],
            winner: Some(a),
            called_off: false,
            allies: Default::default(),
            casualties: vec![(a, 33), (b, 100)],
            film: None,
            fought: Default::default(),
        };
        let out = battle(&r, None);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].kind, kind::SB_SYSTEM_WON);
        assert_eq!(out[0].value1, Some(Value::Star(StarId(7))));
        assert_eq!(out[0].value2, Some(Value::Number(33)));
        assert_eq!(
            (out[1].empire, out[1].kind.as_str()),
            (b, kind::SB_SYSTEM_LOST)
        );
        assert_eq!(out[1].value2, Some(Value::Number(100)));
        r.winner = None;
        r.called_off = true;
        r.lost = [0, 0];
        r.casualties.clear();
        r.ships = [2, 0];
        r.planets = [0, 1];
        let out = battle(&r, None);
        assert!(out.iter().all(|x| x.kind == kind::SB_NO_FIGHT));
        assert_eq!(out[1].value2, Some(Value::Number(0)));
        r.called_off = false;
        assert!(battle(&r, None).iter().all(|x| x.kind == kind::SB_DRAW));
        // An ally is told its own losses: both of its two ships, and none
        // of the main empire's two.
        let c = EmpireId(3);
        r.winner = Some(b);
        r.ships = [4, 1];
        r.lost = [2, 0];
        r.casualties = vec![(c, 100)];
        r.allies[0].push(crate::battle::Ally {
            empire: c,
            ships: 2,
            planets: 0,
            lost: 2,
            retreated: 0,
        });
        let out = battle(&r, None);
        let told: Vec<_> = out
            .iter()
            .map(|x| (x.empire, x.kind.as_str(), x.value2.clone()))
            .collect();
        let percent = |n| Some(Value::Number(n));
        assert_eq!(
            told,
            [
                (a, kind::SB_SYSTEM_LOST, percent(0)),
                (c, kind::SB_SYSTEM_LOST, percent(100)),
                (b, kind::SB_SYSTEM_WON, percent(0)),
            ]
        );
    }
}
