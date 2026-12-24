//! A turn's battles over the network (plan 4.8).
//!
//! When a turn has a space battle a person is in, every machine stops
//! after running the turn and before the hash check, and the battles are
//! fought: the people in them watch, and their orders go to every machine.
//!
//! * The host keeps the battles' clock, from when it ran the turn, in
//!   hundredths of a second. A person's order says the moment it is for;
//!   the host moves one that is for a moment already gone up to the
//!   clock, so nobody's battle is changed behind where it is being
//!   watched.
//! * A machine sends its person's orders as `BattleInput`. The host checks
//!   that they are that empire's and battle orders only, stamps them, and
//!   sends them to every machine (the sender too) as `BattleTick`; its own
//!   person's go the same way. Every machine adds them to that empire's
//!   orders for the turn, in the order the ticks come, and plays the turn
//!   again from its start, so all come out the same.
//! * Each machine says once that its person is done (`BattleInput` with
//!   `done`): when they close the battle, when the battles are over by the
//!   clock, or at once when they are in none. Once every machine has, the
//!   host sends the last `BattleTick` (`done`, no orders) and the turn goes
//!   on to the hash check with the turn as it now is.
//!
//! A turn without a battle a person is in sends none of this.
//!
//! The combat scheduler's missions (`Command::BattleMission`) go the same
//! way. A mission changes how its whole battle goes, so the host lets one
//! through only for a battle no other person is in; where two people
//! meet, the computer's missions stand (the port's choice: the original
//! asks both in its scheduler, which the port does not share).
//!
//! How a person takes part (`Command::TakePart`) goes the same way too. In a
//! battle no other person is in it counts from the battle's start, as in
//! the original; where another person may be watching already, from the
//! host's clock (the port's choice, for the same reason).
//!
//! What a person does in the bombardment phase (`Command::OrbitalAttack`)
//! goes the same way, and so do their orders in the ground phase
//! (`Command::GroundPlan` and `Command::GroundWeapons`). Someone with a
//! planet to attack or a ground battle is not taken as done when the space
//! battles are over by the clock: the others wait for them, as in the
//! original.

use crate::conn::Connection;
use crate::message::Message;
use crate::session::HEARTBEAT_EVERY;
use crate::turn::{dropped, listen_seat, unexpected, Heard, Seat, TurnError};
use moo3_core::EmpireId;
use moo3_sim::{Command, CommandBuffer, GameState, Issuer, TurnReport};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// What a person does next in a turn's battles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BattleMove {
    /// Orders for the battles (only `Command::BattleOrder`,
    /// `Command::BattleMission`, `Command::TakePart`,
    /// `Command::OrbitalAttack`, `Command::GroundPlan` and
    /// `Command::GroundWeapons`).
    Orders(Vec<Command>),
    /// They are done with the battles.
    Done,
}

/// This machine's person in a turn's battles: shown the turn as it now
/// comes out, and asked for their orders.
pub trait BattleSide {
    /// The turn as it now comes out, with `before` the state it started
    /// from: once when the battles start and after every order.
    fn shown(&mut self, before: &GameState, state: &GameState, report: &TurnReport);

    /// Their next move, waiting at most `wait` for one; `None` when they
    /// have made none.
    fn next(&mut self, wait: Duration) -> Option<BattleMove>;

    /// Something learned of the other players while the turn waits.
    fn news(&mut self, _: crate::turn::News) {}

    /// What the person has said while the turn waits for the others, to
    /// send now.
    fn said(&mut self) -> Vec<(crate::message::Recipients, String)> {
        Vec::new()
    }
}

/// A machine with nobody to watch: done at once.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoBattles;

impl BattleSide for NoBattles {
    fn shown(&mut self, _: &GameState, _: &GameState, _: &TurnReport) {}

    fn next(&mut self, _: Duration) -> Option<BattleMove> {
        Some(BattleMove::Done)
    }
}

/// Hundredths of a second after the battles end before a machine says its
/// person is done of itself.
pub const AFTER_END: i64 = 300;

/// A turn being fought: where it started, the orders it has now, and how
/// it comes out with them.
#[derive(Debug, Clone)]
pub(crate) struct Round {
    pub before: GameState,
    pub buffers: Vec<CommandBuffer>,
    pub state: GameState,
    pub report: TurnReport,
}

/// Whether a turn that came out as `report` has a battle a person is in
/// (one with a film), a planet one attacks from orbit or a ground battle
/// of theirs: then it is fought before the hash check.
pub fn needed(report: &TurnReport) -> bool {
    report.attacks.iter().any(|a| a.person)
        || report.ground.iter().any(|g| g.person)
        || report.battles.iter().any(|b| b.film.is_some())
}

impl Round {
    /// Whether `empire` attacks a planet from orbit, or has a battle on
    /// the ground.
    pub fn attacks(&self, empire: u8) -> bool {
        let e = EmpireId(empire.into());
        self.report.attacks.iter().any(|a| a.by == e)
            || self.report.ground.iter().any(|g| g.empires.contains(&e))
    }

    /// Whether `empire` is in one of those battles, attacks a planet or
    /// fights on the ground.
    pub fn in_battle(&self, empire: u8) -> bool {
        let e = EmpireId(empire.into());
        self.attacks(empire)
            || self.report.battles.iter().any(|b| {
                b.film.is_some()
                    && (b.empires.contains(&e) || b.allies.iter().flatten().any(|a| a.empire == e))
            })
    }

    /// When the last of those battles is over, in hundredths of a second.
    pub fn end(&self) -> i64 {
        let films = self.report.battles.iter().filter_map(|b| b.film.as_ref());
        films.map(|f| f.length).max().unwrap_or(0)
    }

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
                | Command::TakePart { .. }
                | Command::OrbitalAttack { .. }
                | Command::GroundPlan { .. }
                | Command::GroundWeapons { .. }
        )
    });
    match (b.issuer, only) {
        (Issuer::Empire(_), true) => Ok(empire),
        _ => Err(TurnError::Cheat { empire }),
    }
}

/// Move every order in `b` that is for a moment before `clock` up to it.
fn stamp(b: &mut CommandBuffer, clock: u32) {
    for c in &mut b.commands {
        if let Command::BattleOrder { at, .. } = c {
            *at = (*at).max(clock);
        }
    }
}

/// Whether a person other than `empire` is in the battle at `star`
/// (`people` are the game's people); none when there is no such battle.
fn others_in(
    star: moo3_core::StarId,
    schedule: &[moo3_sim::battle_missions::Scheduled],
    people: &BTreeSet<u8>,
    empire: u8,
) -> Option<bool> {
    let row = schedule.iter().find(|r| r.star == star)?;
    Some(row.sides.iter().flatten().any(|e| {
        let id = u8::try_from(e.0).unwrap_or(u8::MAX);
        id != empire && people.contains(&id)
    }))
}

/// Move up to `clock` when `empire` takes part in a battle that another
/// person is in: they may be watching it already.
fn stamp_parts(
    b: &mut CommandBuffer,
    schedule: &[moo3_sim::battle_missions::Scheduled],
    people: &BTreeSet<u8>,
    empire: u8,
    clock: u32,
) {
    for c in &mut b.commands {
        if let Command::TakePart { star, at, .. } = c {
            if others_in(*star, schedule, people, empire) != Some(false) {
                *at = (*at).max(clock);
            }
        }
    }
}

/// Drop from `b` every mission for a battle that a person other than
/// `empire` is in (`people` are the game's people).
fn missions_alone(
    b: &mut CommandBuffer,
    schedule: &[moo3_sim::battle_missions::Scheduled],
    people: &BTreeSet<u8>,
    empire: u8,
) {
    b.commands.retain(|c| {
        let Command::BattleMission { star, .. } = c else {
            return true;
        };
        others_in(*star, schedule, people, empire) == Some(false)
    });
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

/// The host's side of the battles: `me` is its own person's empire.
pub(crate) fn host_round(
    round: &mut Round,
    seats: &mut Vec<Seat>,
    me: Option<u8>,
    side: &mut dyn BattleSide,
    heard: &mut Vec<Heard>,
) -> Result<(), TurnError> {
    let turn = round.before.turn;
    let start = Instant::now();
    side.shown(&round.before, &round.state, &round.report);
    let mut waiting: BTreeSet<u8> = seats.iter().map(|s| s.empire).collect();
    let people: BTreeSet<u8> = waiting.iter().copied().chain(me).collect();
    let mut mine_done = !me.is_some_and(|e| round.in_battle(e));
    let mut beat = Instant::now();
    loop {
        if waiting.is_empty() && mine_done {
            break;
        }
        // The clients hear from the host while people watch.
        if beat.elapsed() >= HEARTBEAT_EVERY {
            beat = Instant::now();
            crate::turn::host_heartbeat(seats, 0);
        }
        let mut inputs: Vec<(u8, CommandBuffer, bool)> = Vec::new();
        if mine_done {
            std::thread::sleep(Duration::from_millis(10));
        } else if let Some(e) = me {
            let over = i64::from(clock(start)) > round.end() + AFTER_END && !round.attacks(e);
            match side.next(Duration::from_millis(10)) {
                Some(BattleMove::Orders(o)) if !o.is_empty() => {
                    inputs.push((e, buffer(e, turn, o), false));
                }
                Some(BattleMove::Done) => mine_done = true,
                _ => mine_done |= over,
            }
        }
        let mut i = 0;
        while i < seats.len() {
            let wait = Duration::from_millis(1);
            match listen_seat(seats, i, &round.state, me, wait, heard, &mut Vec::new()) {
                Ok(()) => {}
                Err(e) if dropped(&e) => {
                    waiting.remove(&seats[i].empire);
                    seats.remove(i);
                    continue;
                }
                Err(e) => return Err(e),
            }
            for m in std::mem::take(&mut seats[i].held) {
                match m {
                    Message::BattleInput {
                        turn: t,
                        orders,
                        done,
                    } if t == turn => {
                        let empire = seats[i].empire;
                        if battle_orders(&orders)? != empire {
                            return Err(TurnError::Cheat { empire });
                        }
                        if done {
                            waiting.remove(&empire);
                        }
                        inputs.push((empire, orders, done));
                    }
                    other => return Err(unexpected(other)),
                }
            }
            i += 1;
        }
        for (empire, mut orders, _) in inputs {
            missions_alone(&mut orders, &round.report.schedule, &people, empire);
            if orders.commands.is_empty() {
                continue;
            }
            stamp(&mut orders, clock(start));
            let schedule = &round.report.schedule;
            stamp_parts(&mut orders, schedule, &people, empire, clock(start));
            let tick = Message::BattleTick {
                turn,
                orders: orders.clone(),
                done: false,
            };
            // A player who is gone is found and dropped when next read.
            for s in seats.iter_mut() {
                let _ = s.conn.send(&tick);
            }
            round.add(orders);
            side.shown(&round.before, &round.state, &round.report);
        }
    }
    let last = Message::BattleTick {
        turn,
        orders: CommandBuffer::new(Issuer::System, turn),
        done: true,
    };
    seats.retain_mut(|s| s.conn.send(&last).is_ok());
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
    let start = Instant::now();
    let mut beat = Instant::now();
    let mut last = Instant::now();
    side.shown(&round.before, &round.state, &round.report);
    let mut done = !round.in_battle(empire);
    let say_done = |conn: &mut Connection| {
        conn.send(&Message::BattleInput {
            turn,
            orders: buffer(empire, turn, Vec::new()),
            done: true,
        })
    };
    if done {
        say_done(conn)?;
    }
    loop {
        if done {
            std::thread::sleep(Duration::from_millis(10));
        } else {
            let over = i64::from(clock(start)) > round.end() + AFTER_END && !round.attacks(empire);
            match side.next(Duration::from_millis(10)) {
                Some(BattleMove::Orders(o)) if !o.is_empty() => {
                    conn.send(&Message::BattleInput {
                        turn,
                        orders: buffer(empire, turn, o),
                        done: false,
                    })?;
                }
                Some(BattleMove::Done) => done = true,
                _ => done = over,
            }
            if done {
                say_done(conn)?;
            }
        }
        // The host hears from this machine while its person watches.
        if beat.elapsed() >= HEARTBEAT_EVERY {
            beat = Instant::now();
            conn.send(&Message::Heartbeat { seq: 0 })?;
        }
        if last.elapsed() > crate::turn::HOST_SILENCE {
            return Err(TurnError::Net(crate::conn::NetError::Io(
                std::io::ErrorKind::TimedOut.into(),
            )));
        }
        while conn.ready(Duration::from_millis(1))? {
            last = Instant::now();
            match conn.recv()? {
                Message::Chat { to, text } => {
                    if let crate::message::Recipients::One(from) = to {
                        heard.push(Heard { from, text });
                    }
                }
                Message::Heartbeat { .. } => {}
                Message::BattleTick {
                    turn: t,
                    done: true,
                    ..
                } if t == turn => return Ok(()),
                Message::BattleTick {
                    turn: t,
                    orders,
                    done: false,
                } if t == turn => {
                    battle_orders(&orders)?;
                    round.add(orders);
                    side.shown(&round.before, &round.state, &round.report);
                }
                other => return Err(unexpected(other)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_core::{StarId, TaskForceId};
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
        let b = buffer(2, 5, vec![plan, weapons]);
        assert_eq!(battle_orders(&b).ok(), Some(2));
    }

    #[test]
    fn a_mission_goes_through_only_where_no_other_person_fights() {
        use moo3_sim::battle_missions::{Came, Scheduled};
        let row = |star: u32, other: u32| Scheduled {
            star: StarId(star),
            person: true,
            empires: [EmpireId(2), EmpireId(other)],
            sides: [vec![EmpireId(2)], vec![EmpireId(other)]],
            ships: [1, 1],
            strength: [vec![1], vec![1]],
            open: [[true; 5]; 2],
            computer: [0, 0],
            missions: [0, 0],
            came: Came::CalledOff,
        };
        let schedule = vec![row(3, 4), row(7, 6)];
        let mission = |star: u32| Command::BattleMission {
            star: StarId(star),
            against: EmpireId(4),
            mission: 1,
        };
        // Empires 2 and 6 are people; 4 is the computer's.
        let people: BTreeSet<u8> = [2, 6].into_iter().collect();
        let mut b = buffer(2, 5, vec![mission(3), mission(7), mission(9), order(10)]);
        missions_alone(&mut b, &schedule, &people, 2);
        assert_eq!(b.commands, vec![mission(3), order(10)]);
        // Who controls a battle alone does so from its start; with
        // another person in it, from the clock.
        let part = |star: u32, at: u32| Command::TakePart {
            star: StarId(star),
            against: EmpireId(4),
            control: true,
            at,
        };
        let mut b = buffer(2, 5, vec![part(3, 0), part(7, 0)]);
        assert_eq!(battle_orders(&b).ok(), Some(2));
        stamp_parts(&mut b, &schedule, &people, 2, 400);
        assert_eq!(b.commands, vec![part(3, 0), part(7, 400)]);
    }

    #[test]
    fn an_order_for_a_moment_gone_waits_for_the_clock() {
        let mut b = buffer(2, 5, vec![order(10), order(900)]);
        stamp(&mut b, 400);
        let at: Vec<u32> = b
            .commands
            .iter()
            .filter_map(|c| match c {
                Command::BattleOrder { at, .. } => Some(*at),
                _ => None,
            })
            .collect();
        assert_eq!(at, vec![400, 900]);
    }
}
