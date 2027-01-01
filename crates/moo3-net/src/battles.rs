//! A turn's battles over the network (plan 4.8).
//!
//! When a turn has a space battle a person is in, every machine stops
//! after running the turn and before the hash check, and the battles are
//! fought: the people in them watch, and their orders go to every machine.
//!
//! * The turn's battles go in the original's three phases: space combat,
//!   bombardment and ground combat ([`PHASES`]). A machine says once in each
//!   that its person is done with it ([`BattleStep::Done`]), at once when they
//!   have nothing in it. When every machine has, the host ends the phase for
//!   all ([`BattleNews::PhaseOver`]), and after the last the turn goes on to
//!   the hash check as it now is. Nothing here runs out of time: the
//!   original waits for its people however long they take, unless the host's
//!   options limit the scheduler, which each machine sees to for its own
//!   person (`0x4b63c0`).
//! * A space battle starts when every person in it has committed
//!   ([`BattleStep::Commit`]), as in the original (`0x467680`, kind 0): the
//!   host gives the orders that say who watches or controls it
//!   (`Command::TakePart`) and tells everyone ([`BattleNews::Started`]).
//!   Until then a person may commit again otherwise: CEDE ALL does.
//!   Someone done with the phase has ceded what they had not started.
//! * The host keeps each battle's clock from its start, in hundredths of a
//!   second. A person's order says the moment it is for; the host moves one
//!   that is for a moment already gone up to the clock, so nobody's battle
//!   is changed behind where it is being watched.
//! * A machine sends its person's orders as `BattleInput`. The host checks
//!   that they are that empire's and battle orders only, stamps them, and
//!   sends them to every machine (the sender too) as `BattleTick`; its own
//!   person's go the same way. Every machine adds them to that empire's
//!   orders for the turn, in the order the ticks come, and plays the turn
//!   again from its start, so all come out the same.
//! * A battle is over ([`BattleNews::Settled`]) when its film has run by
//!   the clock, or everyone who saw it has closed it.
//!
//! A turn without a battle a person is in sends none of this.
//!
//! The combat scheduler's missions (`Command::BattleMission`) go the same
//! way as orders, each side's own person's, until the battle starts.
//!
//! What a person does in the bombardment phase (`Command::OrbitalAttack`)
//! goes the same way, and so do their orders in the ground phase
//! (`Command::GroundPlan`, `Command::GroundWeapons` and, in a game of version
//! 1.3, `Command::GroundIntensity`). A ground battle is
//! over once every person in it has committed
//! ([`BattleStep::CommitGround`]), as in the original (`0x59c6c0`): each
//! gives their orders once, and nobody sees how it ends before
//! ([`BattleNews::GroundOver`]).

use crate::conn::Connection;
use crate::message::Message;
use crate::session::Quiet;
use crate::turn::{dropped, listen_seat, lose_seat, unexpected, Heard, News, Seat, TurnError};
use crate::wire::{Reader, WireError, Writer};
use moo3_core::{EmpireId, StarId};
use moo3_sim::battle_missions::Scheduled;
use moo3_sim::ground::GroundRecord;
use moo3_sim::{Command, CommandBuffer, GameState, Issuer, TurnReport};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

/// Space combat, bombardment and ground combat.
pub const PHASES: u8 = 3;

/// The last of them.
const GROUND: u8 = 2;

/// A space battle of the turn: where, and the main empire of each side
/// ([`Scheduled::empires`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Meeting {
    pub star: StarId,
    pub empires: [EmpireId; 2],
}

impl Meeting {
    pub fn of(row: &Scheduled) -> Meeting {
        Meeting {
            star: row.star,
            empires: row.empires,
        }
    }
}

/// A ground battle of the turn: its planet, which has one at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Landing {
    pub star: StarId,
    pub orbit: u8,
}

impl Landing {
    pub fn of(battle: &GroundRecord) -> Landing {
        Landing {
            star: battle.star,
            orbit: battle.orbit,
        }
    }
}

/// How a person commits to a battle (`tCombatSchedulerActions` kind 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakesPart {
    Cede,
    Watch,
    Control,
}

/// A step of one person's through the turn's battles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleStep {
    /// The scheduler's COMMIT. Until the battle starts the last one counts.
    Commit(Meeting, TakesPart),
    /// They have closed a battle they watched or controlled.
    Closed(Meeting),
    /// They have committed to a ground battle, their orders for it given.
    CommitGround(Landing),
    /// They have nothing more to do in this phase.
    Done,
}

/// What the host tells every machine of the turn's battles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BattleNews {
    /// A person (by empire) has committed to a battle.
    Committed(Meeting, u8),
    /// Everyone has: it starts, and opens for these people.
    Started(Meeting, Vec<u8>),
    /// It is over.
    Settled(Meeting),
    /// A person (by empire) has committed to a ground battle.
    GroundCommitted(Landing, u8),
    /// Everyone in a ground battle has: it is over.
    GroundOver(Landing),
    /// Everyone is done with the phase.
    PhaseOver,
}

fn put_landing(w: &mut Writer, l: &Landing) {
    w.u32(l.star.0);
    w.u8(l.orbit);
}

fn get_landing(r: &mut Reader) -> Result<Landing, WireError> {
    Ok(Landing {
        star: StarId(r.u32()?),
        orbit: r.u8()?,
    })
}

fn put_meeting(w: &mut Writer, m: &Meeting) {
    w.u32(m.star.0);
    for e in m.empires {
        w.u32(e.0);
    }
}

fn get_meeting(r: &mut Reader) -> Result<Meeting, WireError> {
    Ok(Meeting {
        star: StarId(r.u32()?),
        empires: [EmpireId(r.u32()?), EmpireId(r.u32()?)],
    })
}

pub(crate) fn put_step(w: &mut Writer, step: Option<&BattleStep>) {
    match step {
        None => w.u8(0),
        Some(BattleStep::Commit(m, part)) => {
            w.u8(1);
            put_meeting(w, m);
            w.u8(*part as u8);
        }
        Some(BattleStep::Closed(m)) => {
            w.u8(2);
            put_meeting(w, m);
        }
        Some(BattleStep::Done) => w.u8(3),
        Some(BattleStep::CommitGround(l)) => {
            w.u8(4);
            put_landing(w, l);
        }
    }
}

pub(crate) fn get_step(r: &mut Reader) -> Result<Option<BattleStep>, WireError> {
    Ok(Some(match r.u8()? {
        0 => return Ok(None),
        1 => {
            let m = get_meeting(r)?;
            let part = match r.u8()? {
                0 => TakesPart::Cede,
                1 => TakesPart::Watch,
                2 => TakesPart::Control,
                b => return Err(r.err(format!("part in a battle {b}"))),
            };
            BattleStep::Commit(m, part)
        }
        2 => BattleStep::Closed(get_meeting(r)?),
        3 => BattleStep::Done,
        4 => BattleStep::CommitGround(get_landing(r)?),
        b => return Err(r.err(format!("battle step {b}"))),
    }))
}

pub(crate) fn put_news(w: &mut Writer, news: Option<&BattleNews>) {
    match news {
        None => w.u8(0),
        Some(BattleNews::Committed(m, e)) => {
            w.u8(1);
            put_meeting(w, m);
            w.u8(*e);
        }
        Some(BattleNews::Started(m, who)) => {
            w.u8(2);
            put_meeting(w, m);
            w.bytes(who);
        }
        Some(BattleNews::Settled(m)) => {
            w.u8(3);
            put_meeting(w, m);
        }
        Some(BattleNews::PhaseOver) => w.u8(4),
        Some(BattleNews::GroundCommitted(l, e)) => {
            w.u8(5);
            put_landing(w, l);
            w.u8(*e);
        }
        Some(BattleNews::GroundOver(l)) => {
            w.u8(6);
            put_landing(w, l);
        }
    }
}

pub(crate) fn get_news(r: &mut Reader) -> Result<Option<BattleNews>, WireError> {
    Ok(Some(match r.u8()? {
        0 => return Ok(None),
        1 => BattleNews::Committed(get_meeting(r)?, r.u8()?),
        2 => BattleNews::Started(get_meeting(r)?, r.bytes()?.to_vec()),
        3 => BattleNews::Settled(get_meeting(r)?),
        4 => BattleNews::PhaseOver,
        5 => BattleNews::GroundCommitted(get_landing(r)?, r.u8()?),
        6 => BattleNews::GroundOver(get_landing(r)?),
        b => return Err(r.err(format!("battle news {b}"))),
    }))
}

/// What a person does next in a turn's battles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BattleMove {
    /// Orders for the battles (only `Command::BattleOrder`,
    /// `Command::BattleMission`, `Command::BattleTarget`, `Command::OrbitalAttack`,
    /// `Command::GroundPlan`, `Command::GroundWeapons` and
    /// `Command::GroundIntensity`).
    Orders(Vec<Command>),
    Step(BattleStep),
}

/// This machine's person in a turn's battles: shown the turn as it now
/// comes out, and asked for their orders.
pub trait BattleSide {
    /// The turn's battles start, before they are first shown: also when a
    /// new host starts them again.
    fn begin(&mut self) {}

    /// The host's news of the battles.
    fn told(&mut self, _: &BattleNews) {}

    /// The turn as it now comes out, with `before` the state it started
    /// from: once when the battles start and after every order.
    fn shown(&mut self, before: &GameState, state: &GameState, report: &TurnReport);

    /// Their next move, waiting at most `wait` for one; `None` when they
    /// have made none.
    fn next(&mut self, wait: Duration) -> Option<BattleMove>;

    /// Something learned of the other players while the turn waits.
    fn news(&mut self, _: crate::turn::News) {}

    /// The host has said nothing for so long while this client waits for it.
    fn host_quiet(&mut self, _: Duration) {}

    /// The host has said something.
    fn host_heard(&mut self) {}

    /// The host has lost its last player while the turn's orders come in.
    /// Whether to stop the turn ([`TurnError::Alone`]), to look if they went
    /// on without this machine.
    fn alone(&mut self) -> bool {
        false
    }

    /// The host has lost its last player during the battles: whether they went on
    /// without this machine, which stops the turn ([`TurnError::Alone`]). If not,
    /// the battles go on as they stand.
    fn given_up(&mut self) -> bool {
        false
    }

    /// The host waits for the orders of some of `seats`: a player who comes
    /// back now to the game at `state` may be given a seat after theirs, and
    /// plays this turn.
    fn let_in(&mut self, _seats: &mut Vec<crate::turn::Seat>, _state: &GameState) {}

    /// What the person has said while the turn waits for the others, to
    /// send now.
    fn said(&mut self) -> Vec<(crate::message::Recipients, String)> {
        Vec::new()
    }
}

/// A machine with nobody to watch: done with each phase at once.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoBattles;

impl BattleSide for NoBattles {
    fn shown(&mut self, _: &GameState, _: &GameState, _: &TurnReport) {}

    fn next(&mut self, _: Duration) -> Option<BattleMove> {
        Some(BattleMove::Step(BattleStep::Done))
    }
}

/// A turn being fought: where it started, the orders it has now, and how
/// it comes out with them.
#[derive(Debug, Clone)]
pub(crate) struct Round {
    pub before: GameState,
    pub buffers: Vec<CommandBuffer>,
    pub state: GameState,
    pub report: TurnReport,
}

/// Whether a turn that came out as `report` has a battle a person is in, a
/// planet one attacks from orbit or a ground battle of theirs: then it is
/// fought before the hash check. A battle counts too when the computer's
/// missions would call it off: the scheduler asks the people in it first, and
/// only once they have committed are the missions paired (`0x467680`).
pub fn needed(report: &TurnReport) -> bool {
    report.attacks.iter().any(|a| a.person)
        || report.ground.iter().any(|g| g.person)
        || !report.schedule.is_empty()
}

impl Round {
    /// Add `orders` to their empire's for the turn and play it again.
    pub fn add(&mut self, orders: CommandBuffer) {
        match self.buffers.iter_mut().find(|b| b.issuer == orders.issuer) {
            Some(b) => b.commands.extend(orders.commands),
            None => self.buffers.push(orders),
        }
        let mut state = self.before.clone();
        self.report = state.advance(&self.buffers);
        self.state = state;
    }
}

/// The empire whose battle orders `b` holds, if it holds nothing else.
fn battle_orders(b: &CommandBuffer) -> Result<u8, TurnError> {
    let empire = match b.issuer {
        Issuer::Empire(e) => u8::try_from(e.0).unwrap_or(u8::MAX),
        Issuer::System => 0,
    };
    let only = b.commands.iter().all(|c| {
        matches!(
            c,
            Command::BattleOrder { .. }
                | Command::BattleMission { .. }
                | Command::BattleTarget { .. }
                | Command::TakePart { .. }
                | Command::OrbitalAttack { .. }
                | Command::GroundPlan { .. }
                | Command::GroundWeapons { .. }
                | Command::GroundIntensity { .. }
        )
    });
    match (b.issuer, only) {
        (Issuer::Empire(_), true) => Ok(empire),
        _ => Err(TurnError::Cheat { empire }),
    }
}

/// Hundredths of a second since `start`.
fn clock(start: Instant) -> u32 {
    u32::try_from(start.elapsed().as_millis() / 10).unwrap_or(u32::MAX)
}

/// `orders` as empire `empire`'s buffer for the turn.
fn buffer(empire: u8, turn: u32, orders: Vec<Command>) -> CommandBuffer {
    let mut b = CommandBuffer::new(Issuer::Empire(EmpireId(empire.into())), turn);
    for c in orders {
        b.push(c);
    }
    b
}

/// A space battle as the host keeps it.
#[derive(Debug, Default)]
struct Kept {
    /// How each person in it has committed.
    parts: BTreeMap<u8, TakesPart>,
    started: Option<Instant>,
    /// Who has it open.
    open: BTreeSet<u8>,
    settled: bool,
}

/// The host's account of the turn's battles.
#[derive(Debug, Default)]
struct Table {
    battles: BTreeMap<Meeting, Kept>,
    /// Who has committed to each ground battle.
    ground: BTreeMap<Landing, BTreeSet<u8>>,
    /// The ground battles that are over.
    fought: BTreeSet<Landing>,
    /// Who is done with this phase.
    done: BTreeSet<u8>,
    phase: u8,
}

/// The people (of `people`) in a battle.
fn people_in(row: &Scheduled, people: &BTreeSet<u8>) -> Vec<u8> {
    let all = row.sides.iter().flatten();
    all.filter_map(|e| u8::try_from(e.0).ok())
        .filter(|e| people.contains(e))
        .collect()
}

/// How long the battle's film is, in hundredths of a second; none when it
/// was not fought.
fn film_length(report: &TurnReport, m: &Meeting) -> Option<i64> {
    let sides = |b: &moo3_sim::battle::BattleRecord| {
        let [a, z] = m.empires.map(|e| b.side_of(e));
        a.is_some() && z.is_some() && a != z
    };
    let mut fought = report.battles.iter();
    let b = fought.find(|b| b.star == m.star && sides(b))?;
    b.film.as_ref().map(|f| f.length)
}

impl Table {
    /// A person's step, and what there is to tell of it.
    fn step(&mut self, empire: u8, step: BattleStep, report: &TurnReport) -> Option<BattleNews> {
        match step {
            BattleStep::Commit(m, part) => {
                let row = report.schedule.iter().find(|r| Meeting::of(r) == m)?;
                let me = BTreeSet::from([empire]);
                if self.phase != 0 || people_in(row, &me).is_empty() {
                    return None;
                }
                let kept = self.battles.entry(m).or_default();
                if kept.started.is_some() {
                    return None;
                }
                let first = kept.parts.insert(empire, part).is_none();
                first.then_some(BattleNews::Committed(m, empire))
            }
            BattleStep::Closed(m) => {
                if let Some(k) = self.battles.get_mut(&m) {
                    k.open.remove(&empire);
                }
                None
            }
            BattleStep::CommitGround(l) => {
                let mut all = report.ground.iter();
                let battle = all.find(|b| Landing::of(b) == l)?;
                if self.phase != GROUND || !battle.empires.contains(&EmpireId(empire.into())) {
                    return None;
                }
                let first = self.ground.entry(l).or_default().insert(empire);
                first.then_some(BattleNews::GroundCommitted(l, empire))
            }
            BattleStep::Done => {
                self.leaves(empire);
                self.done.insert(empire);
                None
            }
        }
    }

    /// A person who is done with the phase, or gone, has ceded what has not
    /// started and closed what has (`0x475350`, `0x4b6c80`).
    fn leaves(&mut self, empire: u8) {
        for k in self.battles.values_mut() {
            k.open.remove(&empire);
            if k.started.is_none() {
                k.parts.insert(empire, TakesPart::Cede);
            }
        }
    }

    /// The orders of `b`, of `empire`, that still count: a mission until
    /// its battle starts, an order in a battle from then on, moved up to
    /// the battle's clock. Who takes part how is the host's to say.
    fn sift(&self, b: &mut CommandBuffer, empire: u8) {
        let me = EmpireId(empire.into());
        b.commands.retain_mut(|c| match c {
            Command::BattleMission { star, against, .. }
            | Command::BattleTarget { star, against, .. } => {
                let of = |m: &Meeting| {
                    // An ally names the other side's main empire too.
                    m.star == *star && m.empires.contains(against) && *against != me
                };
                let mut there = self.battles.iter().filter(|(m, _)| of(m));
                there.all(|(_, k)| k.started.is_none())
            }
            Command::BattleOrder { star, at, .. } => {
                let there = self.battles.iter().filter(|(m, _)| m.star == *star);
                let Some(start) = there.filter_map(|(_, k)| k.started).max() else {
                    return false;
                };
                *at = (*at).max(clock(start));
                true
            }
            Command::TakePart { .. } => false,
            // A person's first orders for a ground battle count, given
            // before they commit to it.
            Command::GroundPlan { star, orbit, .. }
            | Command::GroundWeapons { star, orbit, .. }
            | Command::GroundIntensity { star, orbit, .. } => {
                let at = Landing {
                    star: *star,
                    orbit: *orbit,
                };
                let there = self.ground.get(&at);
                !there.is_some_and(|who| who.contains(&empire))
            }
            _ => true,
        });
    }

    /// The next battle that everyone in it has committed to, with how they
    /// did. One waits while someone who is to see it has another open.
    fn ready(
        &self,
        schedule: &[Scheduled],
        people: &BTreeSet<u8>,
    ) -> Option<(Meeting, BTreeMap<u8, TakesPart>)> {
        let busy = |e: &u8| self.battles.values().any(|k| k.open.contains(e));
        schedule.iter().find_map(|row| {
            let m = Meeting::of(row);
            let here = people_in(row, people);
            let kept = self.battles.get(&m);
            if here.is_empty() || kept.is_some_and(|k| k.started.is_some()) {
                return None;
            }
            let part = |e: &u8| {
                let said = kept.and_then(|k| k.parts.get(e)).copied();
                said.or(self.done.contains(e).then_some(TakesPart::Cede))
            };
            let parts: Option<BTreeMap<u8, TakesPart>> =
                here.iter().map(|e| Some((*e, part(e)?))).collect();
            let parts = parts?;
            let sees = |(e, p): (&u8, &TakesPart)| *p != TakesPart::Cede && busy(e);
            (!parts.iter().any(sees)).then_some((m, parts))
        })
    }

    /// The ground battles everyone in them has committed to since the last
    /// call: who is done with the phase, or gone, has.
    fn ground_over(&mut self, battles: &[GroundRecord], people: &BTreeSet<u8>) -> Vec<Landing> {
        let mut out = Vec::new();
        for b in battles {
            let at = Landing::of(b);
            let there = self.ground.get(&at);
            let mut here = b.empires.iter().filter_map(|e| u8::try_from(e.0).ok());
            let all = here.all(|e| {
                !people.contains(&e)
                    || self.done.contains(&e)
                    || there.is_some_and(|who| who.contains(&e))
            });
            if all && self.fought.insert(at) {
                out.push(at);
            }
        }
        out
    }

    /// The battles that have come to their end since the last call.
    fn over(&mut self, report: &TurnReport) -> Vec<Meeting> {
        let mut out = Vec::new();
        for (m, k) in &mut self.battles {
            let Some(start) = k.started.filter(|_| !k.settled) else {
                continue;
            };
            let end = film_length(report, m).unwrap_or(0);
            if k.open.is_empty() || i64::from(clock(start)) > end {
                k.settled = true;
                out.push(*m);
            }
        }
        out
    }
}

/// The host's side of the battles: `me` is its own person's empire.
pub(crate) fn host_round(
    round: &mut Round,
    seats: &mut Vec<Seat>,
    me: Option<u8>,
    side: &mut dyn BattleSide,
    heard: &mut Vec<Heard>,
) -> Result<(), TurnError> {
    let turn = round.before.turn;
    side.begin();
    side.shown(&round.before, &round.state, &round.report);
    let mut table = Table::default();
    // A player who is gone is found and dropped when next read.
    let tell = |seats: &mut Vec<Seat>, side: &mut dyn BattleSide, news: BattleNews| {
        let tick = Message::BattleTick {
            turn,
            orders: CommandBuffer::new(Issuer::System, turn),
            news: Some(news.clone()),
        };
        for s in seats.iter_mut() {
            let _ = s.conn.send(&tick);
        }
        side.told(&news);
    };
    let fight = |round: &mut Round, seats: &mut Vec<Seat>, side: &mut dyn BattleSide, orders| {
        let tick = Message::BattleTick {
            turn,
            orders,
            news: None,
        };
        for s in seats.iter_mut() {
            let _ = s.conn.send(&tick);
        }
        if let Message::BattleTick { orders, .. } = tick {
            round.add(orders);
        }
        side.shown(&round.before, &round.state, &round.report);
    };
    while table.phase < PHASES {
        for (to, text) in side.said() {
            if let Some(me) = me {
                crate::turn::host_say(seats, &round.state, me, to, &text)?;
            }
        }
        let mut inputs: Vec<(u8, CommandBuffer, Option<BattleStep>)> = Vec::new();
        match me.filter(|e| !table.done.contains(e)) {
            None => std::thread::sleep(Duration::from_millis(10)),
            Some(e) => match side.next(Duration::from_millis(10)) {
                Some(BattleMove::Orders(o)) => inputs.push((e, buffer(e, turn, o), None)),
                Some(BattleMove::Step(s)) => {
                    inputs.push((e, buffer(e, turn, Vec::new()), Some(s)));
                }
                None => {}
            },
        }
        let mut i = 0;
        while i < seats.len() {
            let wait = Duration::from_millis(1);
            let mut news = Vec::new();
            match listen_seat(seats, i, &round.state, me, wait, heard, &mut news) {
                Ok(()) => {}
                Err(e) if dropped(&e) => {
                    table.leaves(seats[i].empire);
                    lose_seat(seats, i, side);
                    if seats.is_empty() && side.given_up() {
                        return Err(TurnError::Alone);
                    }
                    continue;
                }
                Err(e) => return Err(e),
            }
            for n in news {
                side.news(n);
            }
            for m in std::mem::take(&mut seats[i].held) {
                match m {
                    Message::BattleInput {
                        turn: t,
                        orders,
                        step,
                    } if t == turn => {
                        let empire = seats[i].empire;
                        if battle_orders(&orders)? != empire {
                            return Err(TurnError::Cheat { empire });
                        }
                        inputs.push((empire, orders, step));
                    }
                    other => return Err(unexpected(other)),
                }
            }
            i += 1;
        }
        for (empire, mut orders, step) in inputs {
            table.sift(&mut orders, empire);
            if !orders.commands.is_empty() {
                fight(round, seats, side, orders);
            }
            let news = step.and_then(|s| table.step(empire, s, &round.report));
            if let Some(news) = news {
                tell(seats, side, news);
            }
        }
        let people: BTreeSet<u8> = seats.iter().map(|s| s.empire).chain(me).collect();
        if table.phase == 0 {
            while let Some((m, parts)) = table.ready(&round.report.schedule, &people) {
                let mut open = BTreeSet::new();
                for (&e, &part) in parts.iter().filter(|p| *p.1 != TakesPart::Cede) {
                    let side_of = |e: u8| {
                        let mut rows = round.report.schedule.iter();
                        let row = rows.find(|r| Meeting::of(r) == m)?;
                        row.side_of(EmpireId(e.into()))
                    };
                    let Some(own) = side_of(e) else {
                        continue;
                    };
                    let orders = vec![Command::TakePart {
                        star: m.star,
                        against: m.empires[1 - own],
                        control: part == TakesPart::Control,
                        at: 0,
                    }];
                    fight(round, seats, side, buffer(e, turn, orders));
                    open.insert(e);
                }
                // Called off, or won without a fight: nothing to see.
                if film_length(&round.report, &m).is_none() {
                    open.clear();
                }
                tell(
                    seats,
                    side,
                    BattleNews::Started(m, open.iter().copied().collect()),
                );
                let kept = table.battles.entry(m).or_default();
                kept.started = Some(Instant::now());
                kept.open = open;
            }
            for m in table.over(&round.report) {
                tell(seats, side, BattleNews::Settled(m));
            }
        }
        if table.phase == GROUND {
            for l in table.ground_over(&round.report.ground, &people) {
                tell(seats, side, BattleNews::GroundOver(l));
            }
        }
        // The phase ends for everyone together, its battles over.
        let fought = table.phase != 0 || table.battles.values().all(|k| k.settled);
        if fought && people.is_subset(&table.done) {
            table.phase += 1;
            table.done.clear();
            tell(seats, side, BattleNews::PhaseOver);
        }
    }
    Ok(())
}

/// A client's side of the battles, for its person's `empire`.
pub(crate) fn client_round(
    round: &mut Round,
    conn: &mut Connection,
    empire: u8,
    side: &mut dyn BattleSide,
    heard: &mut Vec<Heard>,
) -> Result<(), TurnError> {
    let turn = round.before.turn;
    let mut quiet = Quiet::new(Instant::now());
    side.begin();
    side.shown(&round.before, &round.state, &round.report);
    let (mut phase, mut done) = (0, false);
    while phase < PHASES {
        if done {
            std::thread::sleep(Duration::from_millis(10));
        } else {
            let (orders, step) = match side.next(Duration::from_millis(10)) {
                Some(BattleMove::Orders(o)) => (o, None),
                Some(BattleMove::Step(s)) => (Vec::new(), Some(s)),
                None => (Vec::new(), None),
            };
            done = step == Some(BattleStep::Done);
            if !orders.is_empty() || step.is_some() {
                conn.send(&Message::BattleInput {
                    turn,
                    orders: buffer(empire, turn, orders),
                    step,
                })?;
            }
        }
        for (to, text) in side.said() {
            crate::turn::client_say(conn, to, &text)?;
        }
        while phase < PHASES && conn.ready(Duration::from_millis(1))? {
            quiet.heard(Instant::now());
            let m = conn.recv()?;
            side.host_heard();
            match m {
                Message::Chat { to, text } => {
                    if let crate::message::Recipients::One(from) = to {
                        heard.push(Heard { from, text });
                    }
                }
                Message::Heartbeat { .. } => {}
                Message::BattleTick {
                    turn: t,
                    orders,
                    news,
                } if t == turn => {
                    if !orders.commands.is_empty() {
                        battle_orders(&orders)?;
                        round.add(orders);
                        side.shown(&round.before, &round.state, &round.report);
                    }
                    if let Some(news) = news {
                        if news == BattleNews::PhaseOver {
                            phase += 1;
                            done = false;
                        }
                        side.told(&news);
                    }
                }
                other => match News::of(&other, conn) {
                    Some(n) => side.news(n),
                    None => return Err(unexpected(other)),
                },
            }
        }
        let silence = quiet.nothing(Instant::now());
        if silence > crate::turn::HOST_SILENCE {
            return Err(crate::turn::too_quiet().into());
        }
        side.host_quiet(silence);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_core::TaskForceId;
    use moo3_sim::battle_orders::{Order, Party};

    fn order(at: u32) -> Command {
        Command::BattleOrder {
            star: StarId(3),
            at,
            who: Party::TaskForce(TaskForceId(1)),
            order: Order::Halt,
        }
    }

    #[test]
    fn only_an_empires_battle_orders_go_through() {
        assert_eq!(battle_orders(&buffer(2, 5, vec![order(10)])).ok(), Some(2));
        assert_eq!(battle_orders(&buffer(2, 5, Vec::new())).ok(), Some(2));
        let mut b = buffer(2, 5, vec![order(10)]);
        b.push(Command::Resign);
        assert!(battle_orders(&b).is_err());
        let mut b = CommandBuffer::new(Issuer::System, 5);
        b.push(order(10));
        assert!(battle_orders(&b).is_err());
        let mission = Command::BattleMission {
            star: StarId(3),
            against: EmpireId(4),
            mission: 1,
        };
        assert_eq!(battle_orders(&buffer(2, 5, vec![mission])).ok(), Some(2));
        let plan = Command::GroundPlan {
            star: StarId(3),
            orbit: 1,
            plan: 5,
        };
        let weapons = Command::GroundWeapons {
            star: StarId(3),
            orbit: 1,
            special: [false; 3],
            collateral: 2,
        };
        let intensity = Command::GroundIntensity {
            star: StarId(3),
            orbit: 1,
            high: true,
        };
        let b = buffer(2, 5, vec![plan, weapons, intensity]);
        assert_eq!(battle_orders(&b).ok(), Some(2));
    }

    fn turn<const N: usize>(rows: [Scheduled; N]) -> TurnReport {
        let mut report = GameState::new(5, &Default::default()).advance(&[]);
        report.schedule = rows.to_vec();
        report
    }

    fn row(star: u32, other: u32) -> Scheduled {
        use moo3_sim::battle_missions::Came;
        Scheduled {
            star: StarId(star),
            person: true,
            waits: Vec::new(),
            forces: Default::default(),
            empires: [EmpireId(2), EmpireId(other)],
            sides: [vec![EmpireId(2)], vec![EmpireId(other)]],
            ships: [1, 1],
            strength: [vec![1], vec![1]],
            left: Default::default(),
            recount: Default::default(),
            open: [[true; 5]; 2],
            computer: [0, 0],
            missions: [0, 0],
            targets: [None; 2],
            came: Came::CalledOff,
        }
    }

    #[test]
    fn a_battle_waits_for_everyone_in_it() {
        // Empires 2 and 6 are people; 4 is the computer's.
        let turn = turn([row(3, 4), row(7, 6)]);
        let schedule = &turn.schedule;
        let [alone, both] = [0, 1].map(|i| Meeting::of(&schedule[i]));
        let people = BTreeSet::from([2, 6]);
        let mut t = Table::default();
        assert_eq!(t.ready(schedule, &people), None);
        let commit = |m, p| BattleStep::Commit(m, p);
        let news = t.step(2, commit(both, TakesPart::Control), &turn);
        assert_eq!(news, Some(BattleNews::Committed(both, 2)));
        assert_eq!(t.ready(schedule, &people), None);
        // Not theirs to commit to.
        assert_eq!(t.step(6, commit(alone, TakesPart::Watch), &turn), None);
        // CEDE ALL takes back what has not started.
        let mut ceded = t.step(2, BattleStep::Done, &turn);
        assert_eq!(ceded.take(), None);
        t.done.clear();
        t.step(6, commit(both, TakesPart::Watch), &turn);
        let (m, parts) = t.ready(schedule, &people).unwrap();
        assert_eq!(
            (m, parts[&2], parts[&6]),
            (both, TakesPart::Cede, TakesPart::Watch)
        );
        // A person who is gone holds nobody up.
        let left = BTreeSet::from([6]);
        let mut t = Table::default();
        t.step(6, commit(both, TakesPart::Control), &turn);
        assert_eq!(t.ready(schedule, &people), None);
        assert_eq!(t.ready(schedule, &left).unwrap().0, both);
    }

    #[test]
    fn a_battle_waits_while_its_person_sees_another() {
        let turn = turn([row(3, 4), row(7, 6)]);
        let schedule = &turn.schedule;
        let [first, next] = [0, 1].map(|i| Meeting::of(&schedule[i]));
        let people = BTreeSet::from([2, 6]);
        let mut t = Table::default();
        t.step(2, BattleStep::Commit(next, TakesPart::Watch), &turn);
        t.step(6, BattleStep::Commit(next, TakesPart::Cede), &turn);
        let kept = t.battles.entry(first).or_default();
        (kept.started, kept.open) = (Some(Instant::now()), BTreeSet::from([2]));
        assert_eq!(t.ready(schedule, &people), None);
        t.step(2, BattleStep::Closed(first), &turn);
        assert_eq!(t.ready(schedule, &people).unwrap().0, next);
    }

    #[test]
    fn missions_count_until_the_start_and_orders_from_then() {
        let turn = turn([row(7, 6)]);
        let schedule = &turn.schedule;
        let m = Meeting::of(&schedule[0]);
        let mission = Command::BattleMission {
            star: StarId(7),
            against: EmpireId(6),
            mission: 1,
        };
        let orders = |at| Command::BattleOrder {
            star: StarId(7),
            at,
            who: Party::TaskForce(TaskForceId(1)),
            order: Order::Halt,
        };
        let mut t = Table::default();
        t.step(2, BattleStep::Commit(m, TakesPart::Control), &turn);
        let all = || buffer(2, 5, vec![mission.clone(), orders(10), orders(90_000)]);
        let mut b = all();
        t.sift(&mut b, 2);
        assert_eq!(b.commands, std::slice::from_ref(&mission));
        let began = Instant::now().checked_sub(Duration::from_secs(4));
        t.battles.entry(m).or_default().started = began;
        let mut b = all();
        t.sift(&mut b, 2);
        // One for a moment gone is moved up to the battle's clock.
        let at: Vec<u32> = b
            .commands
            .iter()
            .filter_map(|c| match c {
                Command::BattleOrder { at, .. } => Some(*at),
                _ => None,
            })
            .collect();
        assert_eq!((b.commands.len(), at[1]), (2, 90_000));
        assert!((400..90_000).contains(&at[0]), "{at:?}");
    }

    #[test]
    fn a_persons_first_orders_for_a_ground_battle_count() {
        let at = Landing {
            star: StarId(3),
            orbit: 1,
        };
        let plan = |orbit| Command::GroundPlan {
            star: at.star,
            orbit,
            plan: 5,
        };
        let intensity = |orbit| Command::GroundIntensity {
            star: at.star,
            orbit,
            high: true,
        };
        let mut t = Table::default();
        let left = |t: &Table, empire| {
            let all = vec![plan(1), plan(2), intensity(1), intensity(2)];
            let mut b = buffer(empire, 5, all);
            t.sift(&mut b, empire);
            b.commands.len()
        };
        assert_eq!(left(&t, 2), 4);
        // No such battle, or not the phase for it.
        let none = turn([]);
        assert_eq!(t.step(2, BattleStep::CommitGround(at), &none), None);
        t.ground.entry(at).or_default().insert(2);
        assert_eq!((left(&t, 2), left(&t, 6)), (2, 4));
    }
}
