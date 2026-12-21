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

use crate::modifiers::Tag;
use moo3_core::{EmpireId, StarId};

/// A value a report's text shows.
#[derive(Debug, Clone, PartialEq, Eq)]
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
}

/// One report for one empire.
#[derive(Debug, Clone, PartialEq, Eq)]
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
/// slot 11, `0x468970`). The port's battles are fought over a whole
/// system, so they give the system reports: `SBSystemWon` for the side
/// left alone with ships, `SBSystemLost` for the other, and with no
/// winner `SBDraw` when a ship was lost and `SBNoFight` when none was.
/// Value 1 is the star, value 2 the casualties in percent, rounded and
/// kept to 0 to 100. The original weighs each ship lost by its value
/// (ship `+0x80`) against the side's total; the port counts ships.
/// Every empire of a side is told, with its own casualties.
pub fn battle(b: &crate::battle::BattleRecord) -> Vec<Report> {
    let fought = b.lost.iter().any(|n| *n > 0);
    (0..2)
        .flat_map(|i| b.shares(i).into_iter().map(move |own| (i, own)))
        .filter(|(_, own)| own.ships > 0 || own.planets > 0)
        .map(|(i, own)| {
            let kind = match b.winner {
                Some(w) if w == b.empires[i] => kind::SB_SYSTEM_WON,
                Some(_) => kind::SB_SYSTEM_LOST,
                None if fought => kind::SB_DRAW,
                None => kind::SB_NO_FIGHT,
            };
            let (ships, lost) = (u64::from(own.ships), u64::from(own.lost));
            let percent = if ships == 0 {
                0
            } else {
                ((lost * 200 + ships) / (2 * ships)).min(100) as i64
            };
            Report::new(own.empire, kind)
                .value1(Value::Star(b.star))
                .value2(Value::Number(percent))
        })
        .collect()
}

/// Each owned planet's unrest, told to its owner every turn (planet
/// slot 358, `0x699150`, ends with `0x6aeb60`): the highest unrest state
/// of its regions (`+0x14c`, slot 359 `0x699630`) of 1, 2 or 3 gives
/// `Unrest1`, `Unrest2` or `Unrest3` with the planet; calm, revolt and
/// subjugation say nothing.
pub fn unrest(systems: &[Option<crate::system::StarSystem>]) -> Vec<Report> {
    let mut out = Vec::new();
    for (i, s) in systems.iter().enumerate() {
        for p in s.iter().flat_map(|s| &s.planets) {
            let Some(owner) = p.owner else { continue };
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

/// The report kinds the port raises so far.
pub mod kind {
    /// A special found (`tSpecialImp` slots 2 and 3): value 1 the planet,
    /// value 2 the special's name.
    pub const SPECIAL_DISCOVERED: &str = "SpecialDiscovered";
    /// Natives found in a splinter colony (`0x6c57e0`): value 1 their
    /// species, value 2 the planet.
    pub const SPLINTER_COLONY: &str = "SPLINCOL";
    /// A spy in prison dies when its owner and its jailer lose contact
    /// (`0x68dc60` reason 2): the owner's report, value 1 the spy and
    /// value 2 the jailer; the jailer's, value 1 the owner.
    pub const SPY_DEAD_IMPRISONED_KILLED: &str = "SpyDeadImprisonedKilled";
    pub const SPY_DEAD_IMPRISONED_KILLED_E: &str = "SpyDeadImprisonedKilledE";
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
    /// A technology's project at 90% of its cost or more and not done
    /// (`0x55e740`), each turn it stays there.
    pub const TECH_PROTOTYPE: &str = "TechPrototype";
    /// Fewer than 11 turns of money left (`0x654780`): value 1 the turns.
    pub const EMPIRE_BANKRUPT: &str = "EmpireBankrupt";
    /// The military scraps forces its maintenance budget cannot pay for
    /// (`0x632850`): no values.
    pub const MILITARY_MAINT_RESERVE_SCRAP: &str = "MilitaryMaintReserveScrap";
    /// A planet scrapped improvements or defences it could not keep up
    /// (`0x6aa1a0`): value 1 the planet. For planetary buildings the
    /// original asks for `PlanetMaintScrap`, which the table does not
    /// have (it has `SocialMaintScrap`), so nothing is told.
    pub const ECON_MAINT_SCRAP: &str = "EconDevMaintScrap";
    pub const SECURITY_MAINT_SCRAP: &str = "SecurityMaintScrap";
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
    pub const SB_DRAW: &str = "SBDraw";
    pub const SB_NO_FIGHT: &str = "SBNoFight";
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
        let out = unrest(&systems);
        assert_eq!(out.len(), 1);
        assert_eq!(
            (out[0].empire, out[0].kind.as_str()),
            (EmpireId(2), "Unrest2")
        );
        // In revolt, or with no owner, nothing is said.
        {
            let p = &mut systems[0].as_mut().unwrap().planets[0];
            p.body.regions[1].unrest_state = crate::government::REVOLT;
            p.body.regions[2].unrest_state = 0;
        }
        assert!(unrest(&systems).is_empty());
        {
            let p = &mut systems[0].as_mut().unwrap().planets[0];
            p.body.regions[1].unrest_state = 3;
            p.owner = None;
        }
        assert!(unrest(&systems).is_empty());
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
            allies: Default::default(),
            film: None,
        };
        let out = battle(&r);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].kind, kind::SB_SYSTEM_WON);
        assert_eq!(out[0].value1, Some(Value::Star(StarId(7))));
        // One of three is 33 percent; all four, 100.
        assert_eq!(out[0].value2, Some(Value::Number(33)));
        assert_eq!(
            (out[1].empire, out[1].kind.as_str()),
            (b, kind::SB_SYSTEM_LOST)
        );
        assert_eq!(out[1].value2, Some(Value::Number(100)));
        r.winner = None;
        r.lost = [0, 0];
        r.ships = [2, 0];
        r.planets = [0, 1];
        let out = battle(&r);
        assert!(out.iter().all(|x| x.kind == kind::SB_NO_FIGHT));
        assert_eq!(out[1].value2, Some(Value::Number(0)));
        r.lost = [1, 0];
        assert!(battle(&r).iter().all(|x| x.kind == kind::SB_DRAW));
        // An ally is told its own losses: both of its two ships, and none
        // of the main empire's two.
        let c = EmpireId(3);
        r.winner = Some(b);
        r.ships = [4, 1];
        r.lost = [2, 0];
        r.allies[0].push(crate::battle::Ally {
            empire: c,
            ships: 2,
            planets: 0,
            lost: 2,
        });
        let out = battle(&r);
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
