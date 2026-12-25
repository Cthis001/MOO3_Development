//! A game seen from one seat: the state, the empire the player runs, and
//! the orders queued for the turn.

use moo3_core::EmpireId;
use moo3_net::SaveGame;
use moo3_sim::state::is_design_order;
use moo3_sim::{Command, CommandBuffer, Controller, GameState, Issuer, TurnReport};

pub struct Session {
    pub state: GameState,
    /// The player's empire; `None` to watch the computer play.
    pub player: Option<EmpireId>,
    queued: Vec<Command>,
    /// The state with this turn's orders about ship designs done, while
    /// there are any ([`Session::view`]).
    shown: Option<Box<GameState>>,
    /// The game so far, to save: its start and every turn's orders. `None`
    /// where it is not kept (network games).
    pub record: Option<SaveGame>,
    /// Auto-run: the computer plays the player's empire until this turn
    /// (as the original numbers turns, from 1), then hands it back.
    pub auto_run: Option<u32>,
    /// The last turn played here: the state before it and its orders, so
    /// it can be played again with an order given in one of its battles.
    last: Option<(GameState, Vec<CommandBuffer>)>,
    /// `--battle` staged a battle in it ([`moo3_sim::staging`]): its
    /// record would replay without the staging, so it is not saved.
    pub staged: bool,
    /// The turn being played on its own thread ([`Session::begin_turn`]).
    playing: Option<Playing>,
}

/// A turn played on its own thread, so the window keeps drawing while a
/// big battle is fought (plan row 8.2: a turn with 130 ships in one battle
/// once held the window for a minute, and the clicks and keys made
/// meanwhile ended the next turn too).
struct Playing {
    before: GameState,
    buffers: Vec<CommandBuffer>,
    run: Run,
}

enum Run {
    Thread(std::thread::JoinHandle<(GameState, TurnReport)>),
    /// No thread could be had: it was played where it was ended.
    Played(Box<(GameState, TurnReport)>),
}

impl Session {
    pub fn new(state: GameState, player: Option<EmpireId>) -> Self {
        Session {
            state,
            player,
            queued: Vec::new(),
            shown: None,
            record: None,
            auto_run: None,
            last: None,
            staged: false,
            playing: None,
        }
    }

    /// Whether the computer is still to play turns for the player: the
    /// player has played turn 1 themselves (the original makes them end
    /// it; cthis's audit: a game that ran on at once could fail before
    /// the player saw it) and the turn now (counted from 1) is before the
    /// auto-run turn.
    pub fn auto_running(&self) -> bool {
        self.state.turn >= 1
            && self
                .auto_run
                .is_some_and(|t| self.state.turn.saturating_add(1) < t)
    }

    /// Auto-run's system order for this turn, if any. A change of hands
    /// takes effect from the next turn (the computers' orders are made
    /// before the turn's orders apply), so the empire goes to the
    /// computer with turn 1's orders and comes back with those of the
    /// turn before the auto-run turn. The original sets the local
    /// player's type to 3 before turn 1 (`0x4ac6c0`) and back when the
    /// turn counter reaches the auto-run turn (`tGameStatePlayingGame`
    /// slot 5); here turn 1 is the player's own advisers'.
    fn auto_run_order(&mut self) -> Option<CommandBuffer> {
        let me = self.player?;
        let target = self.auto_run?;
        let next = self.state.turn.saturating_add(2);
        let human = self
            .state
            .empire(me)
            .is_some_and(|e| e.controller == Controller::Human);
        let to = match (human, next < target) {
            (true, true) => Controller::Ai,
            (false, false) => Controller::Human,
            (true, false) => {
                self.auto_run = None;
                return None;
            }
            (false, true) => return None,
        };
        let mut b = CommandBuffer::new(Issuer::System, self.state.turn);
        b.push(Command::SetController {
            empire: me,
            controller: to,
        });
        if to == Controller::Human {
            // This is the computer's last turn.
            self.auto_run = None;
        }
        Some(b)
    }

    /// Queues an order for the end of this turn. Ignored when watching. A
    /// task force makes one attack a turn, so a new one takes the place of
    /// the last.
    pub fn queue(&mut self, command: Command) {
        use crate::main_screen::attack_of;
        if self.player.is_some() {
            if let Some((tf, ..)) = attack_of(&command) {
                self.queued
                    .retain(|c| attack_of(c).is_none_or(|a| a.0 != tf));
            }
            let mark = match command {
                Command::SetDesignObsolete { design, obsolete } => Some((design, obsolete)),
                _ => None,
            };
            if let Some((design, _)) = mark {
                self.queued.retain(
                    |c| !matches!(c, Command::SetDesignObsolete { design: d, .. } if *d == design),
                );
            }
            // A mark put back as it was needs no order.
            if mark.is_none_or(|(design, on)| self.is_obsolete(design) != on) {
                self.queued.push(command);
            }
            self.show_designs();
        }
    }

    /// Whether the player's design is obsolete as the turn began; one made
    /// this turn is not.
    fn is_obsolete(&self, design: u16) -> bool {
        let e = self.player.and_then(|me| self.state.empire(me));
        e.and_then(|e| e.designs.get(usize::from(design)))
            .is_some_and(|d| d.obsolete)
    }

    /// Takes back the last order queued this turn that equals `command`.
    pub fn withdraw(&mut self, command: &Command) {
        if let Some(at) = self.queued.iter().rposition(|c| c == command) {
            self.queued.remove(at);
            self.show_designs();
        }
    }

    /// The game as the screens show it: the state, with the orders about
    /// ship designs given this turn done. The original does an order at
    /// once on the player's own game (`0x6faf70`), so a design can be built
    /// from the moment it is confirmed. The state itself changes only as
    /// the turn is played.
    pub fn view(&self) -> &GameState {
        // One made before the state was replaced shows nothing.
        self.shown
            .as_deref()
            .filter(|s| s.turn == self.state.turn)
            .unwrap_or(&self.state)
    }

    fn show_designs(&mut self) {
        self.shown = None;
        let Some(me) = self.player else { return };
        let mut orders = self.queued.iter().filter(|c| is_design_order(c)).peekable();
        if orders.peek().is_some() {
            let mut shown = Box::new(self.state.clone());
            for c in orders {
                shown.show_design_order(me, c);
            }
            self.shown = Some(shown);
        }
    }

    pub fn queued(&self) -> &[Command] {
        &self.queued
    }

    /// Ends the turn: the player's orders go in with the turn, as they
    /// would over the network, and the computer empires play theirs.
    pub fn end_turn(&mut self) -> TurnReport {
        // One already being played is the turn ended.
        self.begin_turn();
        match self.finish_turn(true) {
            Some((_, report)) => report,
            None => unreachable!("a turn is being played after begin_turn"),
        }
    }

    /// Ends the turn as [`Session::end_turn`] does, on its own thread:
    /// [`Session::finish_turn`] takes the result. The state stays the one
    /// before the turn until then. Nothing happens while a turn is being
    /// played already, so a turn cannot be ended twice. Returns whether a
    /// turn was begun.
    pub fn begin_turn(&mut self) -> bool {
        if self.playing.is_some() {
            return false;
        }
        let buffers = self.turn_orders();
        let before = self.state.clone();
        let mut state = self.state.clone();
        let orders = buffers.clone();
        let run = std::thread::Builder::new()
            .name("turn".into())
            // More room than a thread gets by default, to spare.
            .stack_size(16 << 20)
            .spawn(move || {
                let report = state.advance(&orders);
                (state, report)
            })
            .map_or_else(
                |_| {
                    let mut state = self.state.clone();
                    let report = state.advance(&buffers);
                    Run::Played(Box::new((state, report)))
                },
                Run::Thread,
            );
        self.playing = Some(Playing {
            before,
            buffers,
            run,
        });
        true
    }

    /// Whether a turn is being played ([`Session::begin_turn`]).
    pub fn playing(&self) -> bool {
        self.playing.is_some()
    }

    /// The turn begun with [`Session::begin_turn`], once it is played
    /// (with `wait`, once it is): the state becomes the one after it, and
    /// this returns the state before it and its report. `None` while it
    /// is still being played, or when none was begun.
    pub fn finish_turn(&mut self, wait: bool) -> Option<(GameState, TurnReport)> {
        if let Run::Thread(t) = &self.playing.as_ref()?.run {
            if !wait && !t.is_finished() {
                return None;
            }
        }
        let Playing {
            before,
            buffers,
            run,
        } = self.playing.take()?;
        let (after, report) = match run {
            Run::Played(done) => *done,
            Run::Thread(t) => match t.join() {
                Ok(done) => done,
                // The turn's own panic, here where it would have been.
                Err(e) => std::panic::resume_unwind(e),
            },
        };
        self.state = after;
        self.show_designs();
        if let Some(r) = &mut self.record {
            r.record(&buffers, report.hash.full);
        }
        self.last = Some((before.clone(), buffers));
        Some((before, report))
    }

    /// The orders a turn ends with: auto-run's, then the player's.
    fn turn_orders(&mut self) -> Vec<CommandBuffer> {
        let mut buffers: Vec<CommandBuffer> = self.auto_run_order().into_iter().collect();
        // While the computer plays the empire, it gives the orders.
        let computer = self
            .player
            .and_then(|me| self.state.empire(me))
            .is_some_and(|e| e.controller == Controller::Ai);
        let mine = self.take_orders();
        if !computer {
            buffers.extend(mine);
        }
        buffers
    }

    /// Play the last turn again with `orders` added to the player's
    /// orders for it: orders in one of its battles. The battle comes out the
    /// same up to the order's moment. Returns the state before the turn
    /// and the turn's new report; `None` when there is no such turn, or
    /// the computer played it.
    pub fn replay_turn(&mut self, orders: Vec<Command>) -> Option<(GameState, TurnReport)> {
        let me = self.player?;
        let (before, mut buffers) = self.last.take()?;
        let issuer = Issuer::Empire(me);
        match buffers.iter_mut().find(|b| b.issuer == issuer) {
            Some(b) => b.commands.extend(orders),
            None => {
                let mut b = CommandBuffer::new(issuer, before.turn);
                for o in orders {
                    b.push(o);
                }
                buffers.push(b);
            }
        }
        let mut state = before.clone();
        let report = state.advance(&buffers);
        self.state = state;
        self.show_designs();
        if let Some(r) = &mut self.record {
            r.turns.pop();
            r.record(&buffers, report.hash.full);
        }
        self.last = Some((before.clone(), buffers));
        Some((before, report))
    }

    /// Whether the last turn can be played again with orders in its
    /// battles: it was played here, by the player.
    pub fn can_replay(&self) -> bool {
        self.player.is_some() && self.last.is_some()
    }

    /// A turn played over the network: keep its orders in the record.
    pub fn recorded(&mut self, orders: &[CommandBuffer], report: &TurnReport) {
        self.last = None;
        if let Some(r) = &mut self.record {
            r.record(orders, report.hash.full);
        }
    }

    /// The player's orders for this turn as they go over the network,
    /// emptying the queue; `None` when watching.
    pub fn take_orders(&mut self) -> Option<CommandBuffer> {
        let me = self.player?;
        let mut b = CommandBuffer::new(Issuer::Empire(me), self.state.turn);
        for c in self.queued.drain(..) {
            b.push(c);
        }
        self.shown = None;
        Some(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig};

    fn session(player: bool) -> Session {
        let setups: Vec<_> = (0..2)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: if i == 0 && player {
                    Controller::Human
                } else {
                    Controller::Ai
                },
                start: Default::default(),
                race: i,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let state = GameState::with_empires(9, &GalaxyConfig::default(), &setups);
        let me = player.then(|| state.empires[1].id);
        Session::new(state, me)
    }

    #[test]
    fn a_turn_on_its_thread_cannot_be_ended_twice() {
        let mut s = session(true);
        let me = s.player.unwrap_or(EmpireId(1));
        let mut twin = session(true);
        s.queue(Command::SetOppression { level: 4 });
        twin.queue(Command::SetOppression { level: 4 });
        let turn = s.state.turn;
        assert!(s.begin_turn());
        assert!(s.playing());
        // END TURN again, or Enter, while it is played: nothing.
        assert!(!s.begin_turn());
        // The orders went with it; the map shows the turn before until
        // it is done.
        assert!(s.queued().is_empty());
        assert_eq!(s.state.turn, turn);
        let (before, report) = loop {
            if let Some(done) = s.finish_turn(false) {
                break done;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        };
        assert!(!s.playing());
        assert!(s.finish_turn(true).is_none());
        assert_eq!(before.turn, turn);
        assert_eq!(s.state.turn, turn + 1);
        // The same turn as ending it here.
        let here = twin.end_turn();
        assert_eq!(report.hash, here.hash);
        assert_eq!(s.state.state_hash(), twin.state.state_hash());
        assert!(report.applied.iter().any(|(i, _)| *i == Issuer::Empire(me)));
    }

    #[test]
    fn queued_orders_go_in_with_the_turn() {
        let mut s = session(true);
        let me = s.player.unwrap_or(EmpireId(1));
        s.queue(Command::SetOppression { level: 4 });
        assert_eq!(s.queued().len(), 1);
        let turn = s.state.turn;
        let report = s.end_turn();
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        assert_eq!(s.state.turn, turn + 1);
        assert!(s.queued().is_empty());
        assert_eq!(s.state.empire(me).map(|e| e.oppression), Some(4));
    }

    /// Orders about designs show at once, the state waits for the turn, and
    /// a mark put back as it was leaves nothing to do.
    #[test]
    fn design_orders_show_before_the_turn() {
        let mut s = session(true);
        let me = s.player.unwrap();
        let e = s.state.empires.iter_mut().find(|e| e.id == me).unwrap();
        e.designs.push(moo3_sim::fleet::Design {
            name: "Ship".into(),
            kind: moo3_sim::fleet::HullKind::Star,
            mission: 0,
            warp_speed: Default::default(),
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 1,
            bombard: Default::default(),
            cost: Default::default(),
            deleted: false,
            obsolete: false,
            combat: Default::default(),
            data: None,
        });
        let hash = s.state.state_hash();
        let shown = |s: &Session| s.view().empire(me).unwrap().designs[0].obsolete;
        assert!(std::ptr::eq(s.view(), &s.state));
        let mark = |obsolete| Command::SetDesignObsolete {
            design: 0,
            obsolete,
        };
        let was = shown(&s);
        s.queue(mark(!was));
        assert_eq!(shown(&s), !was);
        assert_eq!(s.state.state_hash(), hash);
        s.queue(mark(was));
        assert_eq!(shown(&s), was);
        assert!(s.queued().is_empty());
        // The other way about, one order stands for all the presses.
        for on in [!was, was, !was] {
            s.queue(mark(on));
        }
        assert_eq!(s.queued(), [mark(!was)]);
        s.withdraw(&mark(!was));
        assert_eq!(shown(&s), was);
        s.queue(mark(!was));
        let report = s.end_turn();
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        assert_eq!(s.state.empire(me).unwrap().designs[0].obsolete, !was);
        assert!(std::ptr::eq(s.view(), &s.state));
    }

    #[test]
    fn a_turn_plays_again_with_an_order_added() {
        let mut s = session(true);
        let start = s.state.clone();
        assert!(!s.can_replay() && s.replay_turn(vec![Command::Resign]).is_none());
        s.queue(Command::SetOppression { level: 3 });
        s.end_turn();
        let order = Command::BattleOrder {
            star: moo3_core::StarId(0),
            at: 100,
            who: moo3_sim::battle_orders::Party::Planet(0),
            order: moo3_sim::battle_orders::Order::Halt,
        };
        let (before, report) = s.replay_turn(vec![order.clone()]).unwrap();
        assert_eq!(before.state_hash(), start.state_hash());
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        // The same as playing the turn with both orders from the start.
        let me = s.player.unwrap();
        let mut b = CommandBuffer::new(Issuer::Empire(me), start.turn);
        b.push(Command::SetOppression { level: 3 });
        b.push(order);
        let mut again = start.clone();
        again.advance(&[b]);
        assert_eq!(again.state_hash(), s.state.state_hash());
    }

    #[test]
    fn a_recorded_game_replays_to_the_same_state() {
        let mut s = session(true);
        let start = moo3_net::StartGame {
            settings: moo3_net::Settings {
                galaxy: String::new(),
                lanes: None,
                stars: None,
                difficulty: 2,
                events: moo3_net::Settings::EVENTS,
                victories: moo3_net::Settings::VICTORIES,
                combat_timer: moo3_net::Settings::COMBAT_TIMER,
                specials: moo3_net::Settings::SPECIALS,
                turn_timer: moo3_net::Settings::TURN_TIMER,
                combats: moo3_net::Settings::COMBATS,
            },
            seed: 9,
            empires: Vec::new(),
            people: Vec::new(),
        };
        let first = s.state.clone();
        s.record = Some(SaveGame::new([0; 32], [0; 32], start));
        for level in [2, 5] {
            s.queue(Command::SetOppression { level });
            s.end_turn();
        }
        let saved = s.record.clone().unwrap_or_else(|| unreachable!());
        assert_eq!(saved.turns.len(), 2);
        let back = saved.replay(|_| first.clone()).unwrap();
        assert_eq!(back.state_hash(), s.state.state_hash());
    }

    #[test]
    fn auto_run_hands_the_empire_to_the_computer_and_back() {
        let mut s = session(true);
        let me = s
            .state
            .empires
            .iter()
            .find(|e| e.controller == Controller::Human)
            .map(|e| e.id)
            .unwrap();
        s.player = Some(me);
        // Auto-run to turn 4: the player ends turn 1, turns 2 and 3 end
        // by themselves, the computer playing them.
        s.auto_run = Some(4);
        let controller = |s: &Session| s.state.empire(me).map(|e| e.controller);
        assert!(!s.auto_running());
        s.end_turn();
        assert_eq!(controller(&s), Some(Controller::Ai));
        for _ in 0..1 {
            assert!(s.auto_running());
            s.end_turn();
            assert_eq!(controller(&s), Some(Controller::Ai));
        }
        assert!(s.auto_running());
        s.end_turn();
        // Turn 4 is the player's again.
        assert_eq!(s.state.turn, 3);
        assert_eq!(controller(&s), Some(Controller::Human));
        assert!(!s.auto_running());
        s.queue(Command::SetOppression { level: 4 });
        let report = s.end_turn();
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        assert_eq!(s.state.empire(me).map(|e| e.oppression), Some(4));
        assert_eq!(s.auto_run, None);
    }

    #[test]
    fn watching_queues_nothing_and_matches_a_plain_turn() {
        let mut s = session(false);
        s.queue(Command::SetOppression { level: 4 });
        assert!(s.queued().is_empty());
        let mut plain = s.state.clone();
        s.end_turn();
        plain.advance_turn();
        assert_eq!(s.state.state_hash(), plain.state_hash());
    }
}
