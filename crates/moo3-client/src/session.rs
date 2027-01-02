//! A game seen from one seat: the state, the empire the player runs, and
//! the orders queued for the turn.

use moo3_core::{EmpireId, TaskForceId};
use moo3_net::SaveGame;
use moo3_sim::{Command, CommandBuffer, Controller, GameState, Issuer, TurnReport};

pub struct Session {
    pub state: GameState,
    /// The player's empire; `None` to watch the computer play.
    pub player: Option<EmpireId>,
    queued: Vec<Command>,
    /// The planets whose tax order this turn was already sent when their
    /// screen opened again (see [`Session::planet_loaded`]).
    sent_taxes: Vec<(moo3_core::StarId, u8)>,
    /// The game with the queued orders that show at once carried out
    /// ([`Command::shows_at_once`]), while there are any ([`Session::view`]).
    seen: Option<Box<GameState>>,
    /// The game with this turn opened for the player, where the computer has
    /// their empire as it opens and they end it: with its orders, on auto-run's
    /// turns ([`GameState::opened_by_computer`]), or else their advisers'
    /// ([`GameState::opened_for`]).
    opened: Option<Box<GameState>>,
    /// The number of the first task force in `seen` that is not made yet.
    first_new: usize,
    /// `seen` or else `opened` of the turn before, and its `first_new`, where
    /// this turn has one of its own ([`Session::made_as`]).
    shown_before: Option<(Box<GameState>, usize)>,
    /// The game so far: its start and every turn's orders. `None` where it is
    /// not kept. [`Session::keep`] takes one, and a save is
    /// [`Session::save`], with this turn's orders.
    pub record: Option<SaveGame>,
    /// Auto-run: the computer plays the player's empire until this turn
    /// (as the original numbers turns, from 1), then hands it back.
    auto_run: Option<u32>,
    /// The game was saved on a turn of auto-run's the player had to end, with
    /// the computer's orders for it given: they stand, and the empire is the
    /// player's.
    computer_ordered: bool,
    /// The last turn played here: the state before it and its orders, so
    /// it can be played again with an order given in one of its battles.
    last: Option<(GameState, Vec<CommandBuffer>)>,
    /// The state before the last turn, where that was not played here: over
    /// the network, or before the game was loaded ([`Session::before_last`]).
    pub came_from: Option<GameState>,
    /// `--battle` staged a battle in it ([`moo3_sim::staging`]): its
    /// record would replay without the staging, so it is not saved.
    pub staged: bool,
    /// The turn being played on its own thread ([`Session::begin_turn`]).
    playing: Option<Playing>,
    /// The last turn being played again on its own thread
    /// ([`Session::begin_replay`]).
    replaying: Option<Playing>,
    /// The orders that went out over the network with the turn, until it
    /// comes back played.
    sent: Vec<Command>,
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

impl Run {
    /// Plays the turn after `before` with `buffers`.
    fn begin(before: &GameState, buffers: &[CommandBuffer]) -> Run {
        let mut state = before.clone();
        let orders = buffers.to_vec();
        std::thread::Builder::new()
            .name("turn".into())
            // More room than a thread gets by default, to spare.
            .stack_size(16 << 20)
            .spawn(move || {
                let report = state.advance(&orders);
                (state, report)
            })
            .map_or_else(
                |_| {
                    let mut state = before.clone();
                    let report = state.advance(buffers);
                    Run::Played(Box::new((state, report)))
                },
                Run::Thread,
            )
    }

    fn is_done(&self) -> bool {
        match self {
            Run::Thread(t) => t.is_finished(),
            Run::Played(_) => true,
        }
    }

    /// The state after the turn and its report, once it is played.
    fn wait(self) -> (GameState, TurnReport) {
        match self {
            Run::Played(done) => *done,
            Run::Thread(t) => match t.join() {
                Ok(done) => done,
                // The turn's own panic, here where it would have been.
                Err(e) => std::panic::resume_unwind(e),
            },
        }
    }
}

impl Session {
    pub fn new(state: GameState, player: Option<EmpireId>) -> Self {
        let mut session = Session {
            state,
            player,
            queued: Vec::new(),
            sent_taxes: Vec::new(),
            seen: None,
            opened: None,
            first_new: 0,
            shown_before: None,
            record: None,
            auto_run: None,
            computer_ordered: false,
            last: None,
            came_from: None,
            staged: false,
            playing: None,
            replaying: None,
            sent: Vec::new(),
        };
        session.open_turn();
        session
    }

    /// Auto-run: the computer plays the player's empire until `turn` (as the
    /// original numbers turns, from 1). The game is a new one, which made the
    /// empire the computer's (`0x4aab60` makes the local player's type a
    /// computer's before the galaxy is there), so its orders for turn 1 show
    /// at once.
    pub fn run_until(&mut self, turn: u32) {
        if self.computer_plays(&self.state) {
            self.auto_run = Some(turn);
            self.open_turn();
        }
    }

    /// Who has the player's empire after this turn, where the computer gives
    /// its orders for it and the player's follow: on turn 1 of an auto-run, and
    /// on the turn it ends, when the empire is the player's again
    /// ([`Command::ShareTurn`]).
    fn shared_with(&self) -> Option<Controller> {
        let mine = self.player.and_then(|me| self.state.empire(me));
        let alive = mine.is_some_and(|e| e.alive);
        if !alive || self.auto_running() || !self.computer_plays(&self.state) {
            return None;
        }
        let now = self.state.turn.saturating_add(1);
        match self.auto_run {
            Some(target) if now < target => Some(Controller::Ai),
            Some(_) => Some(Controller::Human),
            None => self.computer_ordered.then_some(Controller::Human),
        }
    }

    /// The turn opens for the player to end while the computer has their
    /// empire: they see what it, or their advisers, order in it.
    fn open_turn(&mut self) {
        self.opened = None;
        self.first_new = self.state.fleets.task_forces.len();
        if let (Some(me), false) = (self.player, self.auto_running()) {
            if let Some(to) = self.shared_with() {
                self.opened = Some(Box::new(self.state.opened_by_computer(me, to)));
            } else if self.computer_plays(&self.state) {
                self.opened = Some(Box::new(self.state.opened_for(me)));
            }
        }
    }

    /// Auto-run's last turn opens: once the computer's orders are given, the
    /// task forces lose the duties it gave them (`0x624460`), ahead of the
    /// player's orders.
    fn end_auto_run(&mut self) {
        let last = self.auto_run.is_some() && self.shared_with() == Some(Controller::Human);
        if last && self.queued.first() != Some(&Command::EndDuties) {
            self.queued.insert(0, Command::EndDuties);
            self.look_again();
        }
    }

    /// The game before the player's orders of this turn.
    fn before_orders(&self) -> &GameState {
        let opened = self.opened.as_deref();
        opened
            .filter(|s| s.turn == self.state.turn)
            .unwrap_or(&self.state)
    }

    /// Goes on from `record`, whose turns led to the state: the orders that
    /// were waiting for the turn when it was saved wait again.
    pub fn keep(&mut self, mut record: SaveGame) {
        let me = self.player.map(Issuer::Empire);
        let waiting = record.waiting.take();
        if let Some(b) = waiting.filter(|b| Some(b.issuer) == me && b.turn == self.state.turn) {
            let mine = |c: &Command| !matches!(c, Command::ShareTurn { .. });
            self.computer_ordered = !b.commands.iter().all(mine);
            self.queued = b.commands.into_iter().filter(mine).collect();
            if self.computer_ordered {
                self.open_turn();
            }
            self.look_again();
        }
        self.record = Some(record);
    }

    /// The game as it is now, to save: the turns played, and the orders the
    /// player has given since, which the original's saves forget. The
    /// other players' network addresses stay out of it: a save may be passed
    /// on, and a game resumed is told where its players are then.
    ///
    /// On a turn the computer gave its orders for first, a
    /// [`Command::ShareTurn`] stands ahead of the player's and says so, so
    /// that those are kept too.
    pub fn save(&self) -> Option<SaveGame> {
        let mut save = self.record.clone()?;
        for person in &mut save.start.people {
            person.2.clear();
        }
        save.waiting = self.player.map(|me| {
            let mut b = CommandBuffer::new(Issuer::Empire(me), self.state.turn);
            if self.shared_with().is_some() {
                b.push(Command::ShareTurn {
                    empire: me,
                    controller: Controller::Human,
                });
            }
            b.commands.extend_from_slice(&self.queued);
            b
        });
        Some(save)
    }

    /// The game as this turn opened, for the autosave. The original makes that
    /// before the computer gives its orders on the player's own empire, so a
    /// game loaded from it has the advisers' orders alone.
    pub fn save_opening(&self) -> Option<SaveGame> {
        let mut save = self.save()?;
        if let Some(b) = save
            .waiting
            .as_mut()
            .filter(|_| self.shared_with().is_some())
        {
            b.commands.clear();
        }
        Some(save)
    }

    /// The state before the last turn, for a save to hold
    /// ([`SaveGame::store`], which checks that it is).
    pub fn before_last(&self) -> Option<&GameState> {
        let here = self.last.as_ref().map(|(before, _)| before);
        here.or(self.came_from.as_ref())
    }

    /// The turn that went out over the network was never played, as the host
    /// is lost: its orders wait again. `before` is the state before it, where
    /// its battles were shown already.
    pub fn not_played(&mut self, before: Option<GameState>) {
        if let Some(before) = before {
            self.state = before;
        }
        // The time the turn took is told again when it ends.
        let told = |c: &Command| matches!(c, Command::TurnTimeUsed { .. });
        let sent = std::mem::take(&mut self.sent);
        self.queued
            .splice(..0, sent.into_iter().filter(|c| !told(c)));
        self.look_again();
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

    /// Ctrl+2 while a turn is played (`0x4d22e0`): the next turn to open is
    /// auto-run's last. Whether there was an auto-run to stop; the player's own
    /// turn takes no such key.
    pub fn stop_auto_run(&mut self) -> bool {
        // Between two turns the one that would run on by itself is the last.
        let next = self.state.turn + if self.playing() { 2 } else { 1 };
        let stopped = (self.playing() || self.auto_running()) && self.auto_run > Some(next);
        if stopped {
            self.auto_run = Some(next);
            if !self.playing() {
                self.open_turn();
                self.end_auto_run();
            }
        }
        stopped
    }

    /// The system's order for this turn, if any. The original has the local
    /// player's type the computer's from the start of an auto-run (`0x4aab60`)
    /// until the auto-run turn opens and the computer has given its orders for
    /// it (`0x4d0440`). The player ends that turn, and turn 1
    /// ([`Session::shared_with`]).
    ///
    /// The computer may have the empire with no auto-run on: the game was
    /// loaded from a save made during one. It is the player's from this turn.
    fn auto_run_order(&mut self) -> Option<CommandBuffer> {
        let me = self.player?;
        let order = match self.shared_with() {
            Some(controller) => Command::ShareTurn {
                empire: me,
                controller,
            },
            None if self.computer_plays(&self.state) && !self.auto_running() => {
                Command::SetController {
                    empire: me,
                    controller: Controller::Human,
                }
            }
            None => return None,
        };
        let mut b = CommandBuffer::new(Issuer::System, self.state.turn);
        b.push(order);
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
            // A budget order takes the place of the item's last (`0x422760`).
            if let Command::SetBudgetShare { item, .. } = command {
                self.queued.retain(
                    |c| !matches!(c, Command::SetBudgetShare { item: i, .. } if *i == item),
                );
            }
            // So does a tax rate: an arrow held down gives many.
            if let Some(tax) = tax_of(&command) {
                self.queued.retain(|c| tax_of(c) != Some(tax));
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
            let shows = command.shows_at_once();
            // A planet's tax rate put back as it was gives none either
            // (`0x578ba0` compares the two), unless the planet has the new
            // one already.
            let same_rate = match command {
                Command::SetPlanetTax { star, orbit, rate }
                    if !self.sent_taxes.contains(&(star, orbit)) =>
                {
                    let star = star.0 as usize;
                    crate::main_screen::planet_at(self.before_orders(), star, orbit)
                        .is_some_and(|p| crate::main_screen::planet_tax(p, star, &[]) == rate)
                }
                _ => false,
            };
            // A mark put back as it was needs no order.
            if !same_rate && mark.is_none_or(|(design, on)| self.is_obsolete(design) != on) {
                self.queued.push(command);
            }
            if shows {
                self.look_again();
            }
        }
    }

    /// A planet's figures came onto a screen: its own, or ECONOMICS of the
    /// star system's. The original forgets there which sliders were moved
    /// (`0x572c26`), and as the screen closes it sends every share again
    /// (`0x578ba0`), in place of the first orders (`0x572060`). So a slider
    /// moved before keeps its share but is no longer the person's: one of
    /// the original's bugs. The tax order stays, but as the planet has its
    /// rate by now, putting the old one back takes an order. In a game of
    /// version 1.3 opening a screen changes no order.
    pub fn planet_loaded(&mut self, star: moo3_core::StarId, orbit: u8) {
        if !self.state.edition.is_original() {
            return;
        }
        let here = (star, orbit);
        for c in &mut self.queued {
            match *c {
                Command::SetSpendingShare {
                    star,
                    orbit,
                    category,
                    share,
                } if (star, orbit) == here => {
                    *c = Command::PushSpendingShare {
                        star,
                        orbit,
                        category,
                        share,
                    };
                }
                Command::SetPlanetTax { star, orbit, .. }
                    if (star, orbit) == here && !self.sent_taxes.contains(&here) =>
                {
                    self.sent_taxes.push(here);
                }
                _ => {}
            }
        }
    }

    /// Whether the player's design is obsolete as the turn opened for them; one
    /// they made this turn is not.
    fn is_obsolete(&self, design: u16) -> bool {
        let e = self.player.and_then(|me| self.before_orders().empire(me));
        e.and_then(|e| e.designs.get(usize::from(design)))
            .is_some_and(|d| d.obsolete)
    }

    /// The game as the player sees it: with the task forces and ground forces
    /// they put together this turn, which the turn itself makes only at its
    /// end, and what they did to their ship designs. The original does an
    /// order at once on the player's own game (`0x6faf70`). A new task force's
    /// number here is the one orders name it by until then. Screens and clicks
    /// read this; the turn, saves and the network go by [`Session::state`].
    pub fn view(&self) -> &GameState {
        let seen = self.seen.as_deref();
        seen.filter(|s| s.turn == self.state.turn)
            .unwrap_or_else(|| self.before_orders())
    }

    /// Works [`Session::view`] out again after the queue has changed.
    fn look_again(&mut self) {
        let me = self
            .player
            .filter(|_| self.queued.iter().any(Command::shows_at_once));
        self.first_new = self.state.fleets.task_forces.len();
        let seen = me.map(|me| self.before_orders().with_orders_shown(me, &self.queued));
        self.seen = seen.map(Box::new);
    }

    /// Takes back the last order queued this turn that equals `command`,
    /// and with one that formed a task force the orders given to that.
    pub fn withdraw(&mut self, command: &Command) {
        if let Some(at) = self.queued.iter().rposition(|c| c == command) {
            let first = self.before_orders().fleets.task_forces.len();
            Command::take_back(&mut self.queued, at, first);
            if command.shows_at_once() {
                self.look_again();
            }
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
        self.finish_replay(true);
        let buffers = self.turn_orders();
        let before = self.state.clone();
        let run = Run::begin(&before, &buffers);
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
        if !wait && !self.playing.as_ref()?.run.is_done() {
            return None;
        }
        let Playing {
            before,
            buffers,
            run,
        } = self.playing.take()?;
        let (after, report) = run.wait();
        self.state = after;
        if let Some(r) = &mut self.record {
            r.record(&buffers, report.hash.full);
        }
        self.last = Some((before.clone(), buffers));
        self.computer_ordered = false;
        // The turn after auto-run's last.
        if self.auto_run.is_some_and(|t| t <= self.state.turn) {
            self.auto_run = None;
        }
        self.reopen();
        self.end_auto_run();
        Some((before, report))
    }

    /// Opens the turn that a turn just played leads to. What was shown of the
    /// one before stays, for [`Session::made_as`].
    fn reopen(&mut self) {
        if self.computer_plays(&self.state) && !self.auto_running() {
            let now = self.state.turn;
            let shown = self.seen.take_if(|s| s.turn + 1 == now);
            if let Some(shown) = shown.or_else(|| self.opened.take_if(|s| s.turn + 1 == now)) {
                self.shown_before = Some((shown, self.first_new));
            }
            self.open_turn();
        }
    }

    /// Whether the computer has the player's empire in `state`.
    fn computer_plays(&self, state: &GameState) -> bool {
        self.player
            .and_then(|me| state.empire(me))
            .is_some_and(|e| e.controller == Controller::Ai)
    }

    /// The orders a turn ends with: auto-run's, then the player's.
    fn turn_orders(&mut self) -> Vec<CommandBuffer> {
        // While the computer plays the empire, it gives the orders.
        let computer = self.auto_running() && self.computer_plays(&self.state);
        let mut buffers: Vec<CommandBuffer> = self.auto_run_order().into_iter().collect();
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
        if !self.begin_replay(orders) {
            return None;
        }
        self.finish_replay(true)
    }

    /// Plays the last turn again as [`Session::replay_turn`] does, on its own
    /// thread: [`Session::finish_replay`] takes the result. The state stays as
    /// it is until then. One already being played again is waited for first,
    /// and its orders go in this one too. Returns whether it was begun.
    pub fn begin_replay(&mut self, orders: Vec<Command>) -> bool {
        self.finish_replay(true);
        let (Some(me), Some((before, buffers))) = (self.player, &self.last) else {
            return false;
        };
        let (before, mut buffers) = (before.clone(), buffers.clone());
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
        let run = Run::begin(&before, &buffers);
        self.replaying = Some(Playing {
            before,
            buffers,
            run,
        });
        true
    }

    /// Whether the last turn is being played again
    /// ([`Session::begin_replay`]).
    pub fn replaying(&self) -> bool {
        self.replaying.is_some()
    }

    /// The turn begun with [`Session::begin_replay`], once it is played (with
    /// `wait`, once it is), as [`Session::finish_turn`] gives a turn.
    pub fn finish_replay(&mut self, wait: bool) -> Option<(GameState, TurnReport)> {
        if !wait && !self.replaying.as_ref()?.run.is_done() {
            return None;
        }
        let Playing {
            before,
            buffers,
            run,
        } = self.replaying.take()?;
        let (after, report) = run.wait();
        self.state = after;
        if let Some(r) = &mut self.record {
            r.turns.pop();
            r.record(&buffers, report.hash.full);
        }
        self.last = Some((before.clone(), buffers));
        self.reopen();
        // Orders already given for the turn after it show on the new state.
        if self.queued.iter().any(Command::shows_at_once) {
            self.look_again();
        }
        Some((before, report))
    }

    /// Whether the last turn can be played again with orders in its
    /// battles: it was played here, by the player.
    pub fn can_replay(&self) -> bool {
        let me = self.player;
        // The computer's, but the turn's own orders let the player's in.
        let back = |c: &Command| {
            matches!(c, Command::SetController { empire, controller: Controller::Human }
                | Command::ShareTurn { empire, .. } if Some(*empire) == me)
        };
        me.is_some()
            && self.last.as_ref().is_some_and(|(before, buffers)| {
                !self.computer_plays(before) || buffers.iter().flat_map(|b| &b.commands).any(back)
            })
    }

    /// A turn played over the network: keep its orders in the record.
    pub fn recorded(&mut self, orders: &[CommandBuffer], report: &TurnReport) {
        self.last = None;
        self.sent.clear();
        if let Some(r) = &mut self.record {
            r.record(orders, report.hash.full);
        }
    }

    /// The task force that was number `id` in [`Session::view`] during the
    /// last turn, by the number the turn gave it: `None` when it was not made
    /// or is gone already.
    pub fn made_as(&self, id: TaskForceId) -> Option<TaskForceId> {
        let first = |s: &&GameState| s.turn + 1 == self.state.turn;
        let shown = [self.seen.as_deref(), self.opened.as_deref()];
        let shown = shown.into_iter().flatten().map(|s| (s, self.first_new));
        let before = self.shown_before.iter().map(|(s, n)| (&**s, *n));
        let Some((seen, first_new)) = shown.chain(before).find(|s| first(&s.0)) else {
            return Some(id);
        };
        if (id.0 as usize) < first_new {
            return Some(id);
        }
        let rings = &seen.fleets.task_forces.get(id.0 as usize)?.rings;
        let mut ships = rings
            .core
            .iter()
            .chain(&rings.escorts)
            .chain(&rings.pickets);
        ships.find_map(|s| self.state.fleets.ships.get(s.0 as usize)?.task_force)
    }

    /// The player's orders for this turn to send over the network
    /// ([`Session::recorded`] or [`Session::not_played`] follows), emptying
    /// the queue; `None` when watching.
    pub fn send_orders(&mut self) -> Option<CommandBuffer> {
        let orders = self.take_orders()?;
        self.last = None;
        self.came_from = Some(self.state.clone());
        self.sent.clone_from(&orders.commands);
        Some(orders)
    }

    /// The player's orders for this turn, emptying the queue; `None` when
    /// watching.
    fn take_orders(&mut self) -> Option<CommandBuffer> {
        let me = self.player?;
        let mut b = CommandBuffer::new(Issuer::Empire(me), self.state.turn);
        self.sent_taxes.clear();
        for c in self.queued.drain(..) {
            b.push(c);
        }
        Some(b)
    }
}

/// Whose tax an order sets: the empire's, the systems' or a planet's.
fn tax_of(c: &Command) -> Option<(u8, Option<(moo3_core::StarId, u8)>)> {
    match *c {
        Command::SetEmpireTax { .. } => Some((0, None)),
        Command::SetSystemTax { .. } => Some((1, None)),
        Command::SetPlanetTax { star, orbit, .. } => Some((2, Some((star, orbit)))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_core::{ShipId, StarId};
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
    fn a_tax_rate_has_one_order_however_often_it_moves() {
        let mut s = session(true);
        let planet = |orbit, rate| Command::SetPlanetTax {
            star: StarId(3),
            orbit,
            rate,
        };
        s.queue(planet(2, 90));
        for rate in 1..20 {
            s.queue(planet(1, rate));
            s.queue(Command::SetEmpireTax { rate });
            s.queue(Command::SetSystemTax { rate: rate * 2 });
        }
        let last = [
            planet(2, 90),
            planet(1, 19),
            Command::SetEmpireTax { rate: 19 },
            Command::SetSystemTax { rate: 38 },
        ];
        assert_eq!(s.queued(), last);
    }

    /// A name typed over a planet's or a star's shows on every screen the same
    /// turn; the turn itself gives it only as it is played.
    #[test]
    fn a_new_name_is_there_at_once() {
        let (mut s, _) = scouts();
        let me = s.player.unwrap();
        let star = s.state.empire(me).unwrap().home.unwrap();
        let at = star.0 as usize;
        let system = s.state.galaxy.systems[at].as_ref().unwrap();
        let index = system.planets.iter().position(|p| p.owner == Some(me));
        let index = index.unwrap();
        let orbit = system.planets[index].orbit;
        let name = |state: &GameState| crate::main_screen::planet_name(state, at, index);
        let old = name(&s.state);
        s.queue(Command::SetPlanetName {
            star,
            orbit,
            name: "Terra".into(),
        });
        s.queue(Command::SetStarName {
            star,
            name: "Zed".into(),
        });
        assert_eq!(name(s.view()), "Terra");
        assert_eq!(s.view().galaxy.names[at], "Zed");
        assert_eq!(name(&s.state), old);
        s.end_turn();
        assert_eq!(name(&s.state), "Terra");
        assert_eq!(s.state.galaxy.names[at], "Zed");
    }

    #[test]
    fn a_planets_rate_put_back_leaves_no_order() {
        let (mut s, _) = scouts();
        let me = s.player.unwrap();
        let home = s.state.empire(me).unwrap().home.unwrap();
        let system = s.state.galaxy.systems[home.0 as usize].as_ref().unwrap();
        let p = system.planets.iter().find(|p| p.owner == Some(me)).unwrap();
        let own = crate::main_screen::planet_tax(p, home.0 as usize, &[]);
        let tax = |rate| Command::SetPlanetTax {
            star: home,
            orbit: p.orbit,
            rate,
        };
        let (up, back) = (tax(own + 10), tax(own));
        s.queue(up.clone());
        assert_eq!(s.queued(), [up]);
        s.queue(back);
        assert!(s.queued().is_empty(), "{:?}", s.queued());
    }

    /// The original's bug: the planet's screen opened again takes a moved
    /// slider for one that was pushed. The tax order stays the person's, and
    /// the old rate put back then is one too.
    #[test]
    fn a_planet_loaded_again_forgets_its_moved_sliders_but_not_its_tax() {
        let (mut s, _) = scouts();
        let me = s.player.unwrap();
        let home = s.state.empire(me).unwrap().home.unwrap();
        let system = s.state.galaxy.systems[home.0 as usize].as_ref().unwrap();
        let p = system.planets.iter().find(|p| p.owner == Some(me)).unwrap();
        let own = crate::main_screen::planet_tax(p, home.0 as usize, &[]);
        let (star, orbit) = (home, p.orbit);
        let share = 92;
        let moved = |orbit| Command::SetSpendingShare {
            star,
            orbit,
            category: 2,
            share,
        };
        let tax = |rate| Command::SetPlanetTax { star, orbit, rate };
        s.queue(moved(orbit));
        s.queue(moved(orbit + 1));
        s.queue(tax(own + 10));
        s.planet_loaded(star, orbit);
        let pushed = Command::PushSpendingShare {
            star,
            orbit,
            category: 2,
            share,
        };
        let sent = [pushed, moved(orbit + 1)];
        assert_eq!(s.queued()[..2], sent);
        assert_eq!(s.queued()[2..], [tax(own + 10)]);
        s.queue(tax(own));
        assert_eq!(s.queued()[2..], [tax(own)]);
        // The next turn begins afresh.
        s.end_turn();
        assert!(s.sent_taxes.is_empty());
        // In 1.3 a slider moved stays the person's, and the old tax rate put
        // back is no order.
        s.state.edition = moo3_sim::Edition::V1_3;
        s.queue(moved(orbit));
        s.queue(tax(own + 10));
        s.planet_loaded(star, orbit);
        assert_eq!(s.queued(), [moved(orbit), tax(own + 10)]);
        s.queue(tax(own));
        assert_eq!(s.queued(), [moved(orbit)]);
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

    /// A game on moo3-data's made-up rules between two people and the
    /// computer. The player is the second, so another's orders are played
    /// before theirs. Gives two scouts waiting at each one's home, the
    /// player's last.
    fn scouts() -> (Session, Vec<(EmpireId, StarId, ShipId)>) {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let rules = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
        let g = rules.game_rules().unwrap();
        let config = GalaxyConfig {
            star_count: 40,
            systems: Some(std::sync::Arc::new(g.stars.clone())),
            races: Some(moo3_sim::RaceRules::new(&g, 2)),
            fleet: Some(std::sync::Arc::new(moo3_sim::FleetRules::new(
                &g,
                &Default::default(),
            ))),
            ..GalaxyConfig::default()
        };
        let setups: Vec<_> = (0..3)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: match i {
                    2 => Controller::Ai,
                    _ => Controller::Human,
                },
                start: Default::default(),
                race: 0,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut state = GameState::with_empires(5, &config, &setups);
        let scout = moo3_sim::fleet::Design {
            data: None,
            name: "Scout".into(),
            kind: moo3_sim::fleet::HullKind::Star,
            mission: 1,
            warp_speed: moo3_core::Fixed::from_int(40),
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: moo3_core::Fixed::ZERO,
            cost: moo3_core::Fixed::from_int(50),
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        };
        let mut made = Vec::new();
        for e in [1, 1, 2, 2] {
            let empire = &mut state.empires[e];
            empire.designs = vec![scout.clone()];
            let (owner, star) = (empire.id, empire.home.unwrap());
            let id = ShipId(state.fleets.ships.len() as u32);
            state.fleets.ships.push(moo3_sim::fleet::Ship {
                id,
                owner,
                design: 0,
                star,
                task_force: None,
                gone: false,
                regroup: 0,
                settle: None,
                orbit: None,
                people: None,
            });
            made.push((owner, star, id));
        }
        let me = made[3].0;
        (Session::new(state, Some(me)), made)
    }

    fn form(star: StarId, ship: ShipId) -> Command {
        Command::FormChosenTaskForce {
            star,
            mission: 1,
            size: 0,
            name: format!("Of {}", ship.0),
            rings: moo3_sim::fleet::Rings {
                pickets: vec![ship],
                ..Default::default()
            },
            army: None,
        }
    }

    #[test]
    fn a_new_task_force_is_there_at_once_and_sent_the_same_turn() {
        use crate::orders::{planned_routes, send, task_forces_at};
        let (mut s, made) = scouts();
        let (me, home, first) = made[2];
        let second = made[3].2;
        let hash = s.state.state_hash();
        let old = task_forces_at(&s.state, me, home).len();
        s.queue(form(home, first));
        s.queue(form(home, second));
        let new = task_forces_at(s.view(), me, home)[old..].to_vec();
        assert_eq!(new.len(), 2);
        // The game itself waits for the turn.
        assert_eq!(s.state.state_hash(), hash);
        assert_eq!(task_forces_at(&s.state, me, home).len(), old);

        // Sent as any other, once the map lists them, but for the first.
        let lane = s.state.galaxy.lanes.iter();
        let mut ends = lane.flat_map(|l| [(l.from, l.to), (l.to, l.from)]);
        let to = ends.find(|e| e.0 == home).unwrap().1;
        for c in send(s.view(), me, home, to) {
            if !matches!(c, Command::AddWaypoint { task_force, .. } if task_force == new[0]) {
                s.queue(c);
            }
        }
        let goes = |s: &Session, id| {
            let routes = planned_routes(s.view(), s.queued());
            routes.iter().any(|r| r.0 == id)
        };
        assert!(!goes(&s, new[0]) && goes(&s, new[1]));

        // With the first taken back the second has its number, and goes.
        let mut fewer = scouts().0;
        s.queued().iter().for_each(|c| fewer.queue(c.clone()));
        fewer.withdraw(&form(home, first));
        assert_eq!(task_forces_at(fewer.view(), me, home).len(), old + 1);
        assert!(goes(&fewer, new[0]) && !goes(&fewer, new[1]));

        // Another player's new task forces are played first.
        let mut other = CommandBuffer::new(Issuer::Empire(made[0].0), s.state.turn);
        other.push(form(made[0].1, made[0].2));
        other.push(form(made[1].1, made[1].2));
        let mine = s.take_orders().unwrap();
        let report = s.state.advance(&[mine, other]);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        let real = new.iter().map(|&id| s.made_as(id).unwrap());
        for ((id, ship), known) in real.zip([first, second]).zip(&new) {
            assert_ne!(id, *known);
            let t = &s.state.fleets.task_forces[id.0 as usize];
            assert_eq!((t.owner, &t.rings.pickets), (me, &vec![ship]));
            let left = t.travel.is_some() || t.star != home;
            assert_eq!(left, ship == second);
        }
        // The turn is the game now.
        assert_eq!(s.view().state_hash(), s.state.state_hash());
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

    /// A design confirmed and a task force formed in one turn both show at
    /// once, whichever came first, and the turn makes both.
    #[test]
    fn a_new_design_and_a_new_task_force_show_together() {
        let t = moo3_data::ships::Tag::default();
        let data = moo3_data::ShipDesign {
            name: "Colony Ship".into(),
            hull: t,
            hull_style: t,
            hull_style_code: t,
            armor_thickness: t,
            armor_class: t,
            mission: 8,
            header_flag: 1,
            items: Vec::new(),
            frame: Vec::new(),
            tail_bytes: [0; 2],
            tail_u16: 0,
            tail_u32: 0,
            totals: Default::default(),
            tail_flags: [0; 3],
        };
        let design = Command::AddDesign {
            data: data.to_bytes(),
        };
        for design_first in [true, false] {
            let (mut s, made) = scouts();
            let (me, home, ship) = made[2];
            let forces = s.state.fleets.task_forces.len();
            let hash = s.state.state_hash();
            let mut orders = vec![design.clone(), form(home, ship)];
            if !design_first {
                orders.reverse();
            }
            orders.push(Command::SetDesignObsolete {
                design: 1,
                obsolete: true,
            });
            orders.into_iter().for_each(|c| s.queue(c));
            assert_eq!(s.queued().len(), 3);
            let both = |g: &GameState| {
                let designs = &g.empire(me).unwrap().designs;
                let new = designs.get(1).map(|d| (d.name.clone(), d.obsolete));
                (new, g.fleets.task_forces.len() - forces)
            };
            let want = (Some(("Colony Ship".to_owned(), true)), 1);
            assert_eq!(both(s.view()), want);
            assert_eq!(s.state.state_hash(), hash);
            // The force taken back leaves the design.
            s.withdraw(&form(home, ship));
            assert_eq!(both(s.view()), (want.0.clone(), 0));
            s.queue(form(home, ship));
            let mine = s.take_orders().unwrap();
            let report = s.state.advance(&[mine]);
            assert!(report.rejected.is_empty(), "{:?}", report.rejected);
            let new = s.made_as(TaskForceId(forces as u32)).unwrap();
            assert_eq!(
                s.state.fleets.task_forces[new.0 as usize].rings.pickets,
                [ship]
            );
            let designs = &s.state.empire(me).unwrap().designs;
            assert_eq!(
                (designs[1].name.as_str(), designs[1].obsolete),
                ("Colony Ship", true)
            );
        }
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

    /// On its own thread the turn comes out the same, and an order given
    /// meanwhile goes in after the first.
    #[test]
    fn a_turn_plays_again_on_its_own_thread() {
        let order = |at| Command::BattleOrder {
            star: moo3_core::StarId(0),
            at,
            who: moo3_sim::battle_orders::Party::Planet(0),
            order: moo3_sim::battle_orders::Order::Halt,
        };
        let (mut s, mut twin) = (session(true), session(true));
        assert!(!s.begin_replay(vec![order(100)]) && !s.replaying());
        for t in [&mut s, &mut twin] {
            t.queue(Command::SetOppression { level: 3 });
            t.end_turn();
        }
        let was = s.state.state_hash();
        assert!(s.begin_replay(vec![order(100)]));
        // The state stays until the result is taken.
        assert!(s.replaying() && s.can_replay());
        assert_eq!(s.state.state_hash(), was);
        assert!(s.begin_replay(vec![order(200)]));
        let (before, report) = s.finish_replay(true).unwrap();
        assert!(!s.replaying() && s.finish_replay(true).is_none());
        twin.replay_turn(vec![order(100)]).unwrap();
        let (then, here) = twin.replay_turn(vec![order(200)]).unwrap();
        assert_eq!(before.state_hash(), then.state_hash());
        assert_eq!(report.hash, here.hash);
        assert_eq!(s.state.state_hash(), twin.state.state_hash());
        // Ending the next turn waits for one that is still going.
        s.begin_replay(vec![order(300)]);
        twin.replay_turn(vec![order(300)]).unwrap();
        s.end_turn();
        twin.end_turn();
        assert_eq!(s.state.state_hash(), twin.state.state_hash());
    }

    #[test]
    fn a_recorded_game_replays_to_the_same_state() {
        let mut s = session(true);
        let start = moo3_net::StartGame {
            game: String::new(),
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
                scheduler: None,
                edition: moo3_sim::Edition::Original,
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

    /// A game to save, begun in the state `s` is in.
    fn recorded(s: &mut Session) {
        let people = s.player.map(|me| (0, me.0 as u8, "Me".into()));
        let start = moo3_net::StartGame {
            game: String::new(),
            settings: moo3_net::Settings::new("", None, 2),
            seed: 5,
            empires: Vec::new(),
            people: people.into_iter().collect(),
        };
        s.record = Some(SaveGame::new([0; 32], [0; 32], start));
    }

    /// A save passed on tells nobody where the others played from.
    #[test]
    fn a_save_leaves_out_the_players_addresses() {
        let (mut s, _) = scouts();
        recorded(&mut s);
        let people = &mut s.record.as_mut().unwrap().start.people;
        *people = vec![(0, 1, String::new()), (1, 2, "192.0.2.77".into())];
        let bytes = s.save().unwrap().encode();
        assert!(!bytes.windows(10).any(|w| w == b"192.0.2.77"));
        let people = SaveGame::decode(&bytes).unwrap().start.people;
        assert_eq!(people, [(0, 1, String::new()), (1, 2, String::new())]);
    }

    /// Saved before END TURN and loaded, the turn's orders wait as they did:
    /// a new task force shows and is on its way, and the turn comes out the same.
    #[test]
    fn a_save_in_the_middle_of_a_turn_keeps_its_orders() {
        use crate::orders::{planned_routes, send, task_forces_at};
        let (mut s, made) = scouts();
        let (me, home, ship) = made[2];
        recorded(&mut s);
        let first = s.state.clone();
        s.queue(Command::SetOppression { level: 3 });
        s.end_turn();
        let old = task_forces_at(&s.state, me, home).len();
        s.queue(form(home, ship));
        let lane = s.state.galaxy.lanes.iter();
        let mut ends = lane.flat_map(|l| [(l.from, l.to), (l.to, l.from)]);
        let to = ends.find(|e| e.0 == home).unwrap().1;
        for c in send(s.view(), me, home, to) {
            s.queue(c);
        }
        s.queue(Command::SetOppression { level: 5 });
        let bytes = s.save().unwrap().encode();

        let save = SaveGame::decode(&bytes).unwrap();
        let state = save.replay(|_| first).unwrap();
        // The true game is as the last turn left it.
        assert_eq!(state.state_hash(), s.state.state_hash());
        let mut back = Session::new(state, Some(me));
        back.keep(save);
        assert_eq!(back.queued(), s.queued());
        assert_eq!(back.view().state_hash(), s.view().state_hash());
        let new = task_forces_at(back.view(), me, home)[old..].to_vec();
        assert_eq!(new.len(), 1);
        let routes = planned_routes(back.view(), back.queued());
        assert!(routes.iter().any(|r| r.0 == new[0]));
        // Saved again it is the same save, and the record itself holds no
        // orders twice.
        assert_eq!(back.save().unwrap().encode(), bytes);
        let (a, b) = (s.end_turn(), back.end_turn());
        assert!(b.rejected.is_empty(), "{:?}", b.rejected);
        assert_eq!(a.hash, b.hash);
        assert_eq!(back.made_as(new[0]), s.made_as(new[0]));
        assert!(back.queued().is_empty());
        assert_eq!(back.save(), s.save());
        // One turn's orders do not go into another, nor another's to me.
        for (issuer, turn) in [
            (me, back.state.turn + 1),
            (EmpireId(me.0 - 1), back.state.turn),
        ] {
            let mut save = back.save().unwrap();
            let mut b = CommandBuffer::new(Issuer::Empire(issuer), turn);
            b.push(Command::SetOppression { level: 1 });
            save.waiting = Some(b);
            let mut s = Session::new(back.state.clone(), Some(me));
            s.keep(save);
            assert!(s.queued().is_empty());
        }
    }

    /// When the host is lost in a turn, its orders are there to save.
    #[test]
    fn a_turn_the_network_did_not_play_gives_its_orders_back() {
        let (mut s, made) = scouts();
        let (_, home, ship) = made[2];
        recorded(&mut s);
        let orders = [form(home, ship), Command::SetOppression { level: 5 }];
        orders.iter().for_each(|c| s.queue(c.clone()));
        let shown = s.view().state_hash();
        s.queue(Command::TurnTimeUsed { segment: 2 });
        let before = s.state.clone();
        let sent = s.send_orders().unwrap();
        assert_eq!(sent.commands.len(), 3);
        assert!(s.queued().is_empty());
        // Its battles were showing: the state was the one after it.
        s.state.advance(&[sent]);
        s.not_played(Some(before));
        assert_eq!(s.queued(), orders);
        assert_eq!(s.view().state_hash(), shown);
        assert_eq!(s.save().unwrap().waiting.unwrap().commands, orders);
        // Played, they are done with.
        let sent = s.send_orders().unwrap();
        let report = s.state.advance(std::slice::from_ref(&sent));
        s.recorded(&[sent], &report);
        s.not_played(None);
        assert!(s.queued().is_empty());
    }

    /// A new game with auto-run until `target`: the empire starts as the
    /// computer's.
    fn auto_run(mut state: GameState, me: EmpireId, target: u32) -> Session {
        state.empires[me.0 as usize].controller = Controller::Ai;
        let mut s = Session::new(state, Some(me));
        s.run_until(target);
        s
    }

    /// The orders a turn carried out for `me`.
    fn given(r: &TurnReport, me: EmpireId) -> Vec<Command> {
        let mine = r.applied.iter().filter(|(i, _)| *i == Issuer::Empire(me));
        mine.map(|(_, c)| c.clone()).collect()
    }

    /// The computer gives all its orders on every turn of an auto-run. The
    /// player ends turn 1 and the auto-run turn, whose orders of theirs
    /// follow; the turns between end by themselves.
    #[test]
    fn auto_run_has_the_computers_orders_and_the_players_on_its_first_and_last_turn() {
        for target in [2, 4] {
            let base = session(true);
            let me = base.player.unwrap();
            let mut s = auto_run(base.state, me, target);
            let mine = Command::SetOppression { level: 4 };
            let controller = |s: &Session| s.state.empire(me).unwrap().controller;
            for turn in 1..=target {
                assert_eq!(controller(&s), Controller::Ai);
                assert_eq!(s.auto_running(), turn > 1 && turn < target);
                let mut twin = s.state.clone();
                let mut all = given(&twin.advance_turn(), me);
                s.queue(mine.clone());
                let report = s.end_turn();
                assert_eq!(report.rejected, []);
                if turn == target {
                    all.push(Command::EndDuties);
                }
                if turn == 1 || turn == target {
                    all.push(mine.clone());
                }
                assert_eq!(given(&report, me), all, "turn {turn} of {target}");
                assert_eq!(s.can_replay(), turn == 1 || turn == target);
            }
            // The turn after is the player's alone.
            assert_eq!(controller(&s), Controller::Human);
            assert_eq!((s.auto_run, s.auto_running()), (None, false));
            s.queue(mine.clone());
            let report = s.end_turn();
            assert_eq!(report.rejected, []);
            assert_eq!(given(&report, me), [mine]);
        }
    }

    /// The planet's rate as `s` has it, in thousandths.
    fn rate_of(s: &GameState, star: StarId, orbit: u8) -> u16 {
        let p = crate::main_screen::planet_at(s, star.0 as usize, orbit).unwrap();
        crate::main_screen::planet_tax(p, star.0 as usize, &[])
    }

    /// What the player orders on the turn auto-run ends stands once it is
    /// played, and after the turn that follows: in both versions, played on or
    /// gone on from that turn's autosave.
    #[test]
    fn orders_given_on_auto_runs_last_turn_stand() {
        for (edition, loaded) in moo3_sim::Edition::ALL
            .into_iter()
            .flat_map(|e| [(e, false), (e, true)])
        {
            let (mut s, made) = scouts();
            let (me, home) = (made[2].0, made[2].1);
            s.state.edition = edition;
            // More scouts than the computer has a use for.
            for _ in 0..20 {
                let ships = &mut s.state.fleets.ships;
                let mut one = ships[made[2].2 .0 as usize].clone();
                one.id = ShipId(ships.len() as u32);
                ships.push(one);
            }
            let mut s = auto_run(s.state, me, 6);
            recorded(&mut s);
            while s.state.turn < 5 {
                s.end_turn();
            }
            if loaded {
                let save = s.save_opening().unwrap().encode();
                s = Session::new(s.state.clone(), Some(me));
                s.keep(SaveGame::decode(&save).unwrap());
            }
            let mine = s.state.empire(me).unwrap();
            assert_eq!(mine.controller, Controller::Ai);
            assert!(!s.auto_running());
            let system = s.state.galaxy.systems[home.0 as usize].as_ref();
            let mut planets = system.unwrap().planets.iter();
            let orbit = planets.find(|p| p.owner == Some(me)).unwrap().orbit;
            let mut ships = s.view().fleets.ships.iter();
            let free = ships.find(|x| x.owner == me && x.star == home && x.task_force.is_none());
            let ship = free.unwrap().id;
            let new = TaskForceId(s.view().fleets.task_forces.len() as u32);
            for c in [
                Command::SetEmpireTax { rate: 170 },
                Command::SetSystemTax { rate: 110 },
                Command::SetPlanetTax {
                    star: home,
                    orbit,
                    rate: 230,
                },
                Command::SetWarFooting { level: 4 },
                Command::SetOppression { level: 7 },
                Command::SetSpendingPolicy { policy: 2 },
                form(home, ship),
                Command::BuildShips {
                    star: home,
                    orbit,
                    design: 0,
                    count: 3,
                },
            ] {
                s.queue(c);
            }
            let report = s.end_turn();
            let case = format!("{edition:?}, loaded {loaded}");
            assert_eq!(report.rejected, [], "{case}");
            assert_eq!(rate_of(&s.state, home, orbit), 230, "{case}");
            let real = s.made_as(new).unwrap();
            let forces = &s.state.fleets.task_forces;
            assert_eq!(forces[real.0 as usize].rings.pickets, [ship], "{case}");
            let given = report.applied.iter().any(|(i, c)| {
                *i == Issuer::Empire(me) && matches!(c, Command::BuildShips { count: 3, .. })
            });
            assert!(given, "{case}");
            for _ in 0..2 {
                let e = s.view().empire(me).unwrap();
                assert_eq!(e.controller, Controller::Human, "{case}");
                let (footing, policy, taxes) = crate::main_screen::budget_settings(e, &[]);
                assert_eq!((footing, policy, taxes), (4, 2, [110, 170]), "{case}");
                assert_eq!(e.oppression, 7, "{case}");
                s.end_turn();
            }
        }
    }

    /// On a turn the computer gave its orders for first, what the player puts
    /// back is held against what they see, not against the turn before those.
    #[test]
    fn what_the_computer_changed_can_be_put_back() {
        let (s, made) = scouts();
        let (me, star) = (made[2].0, made[2].1);
        let mut s = auto_run(s.state, me, 2);
        s.end_turn();
        let system = s.state.galaxy.systems[star.0 as usize].as_ref().unwrap();
        let orbit = system
            .planets
            .iter()
            .find(|p| p.owner == Some(me))
            .unwrap()
            .orbit;
        let (before, seen) = (
            rate_of(&s.state, star, orbit),
            rate_of(s.view(), star, orbit),
        );
        assert_ne!(before, seen, "the viceroy moved it");
        let tax = |rate| Command::SetPlanetTax { star, orbit, rate };
        // As it is: no order. As it was: one.
        s.queue(tax(seen));
        assert_eq!(s.queued(), [Command::EndDuties]);
        s.queue(tax(before));
        assert_eq!(s.queued(), [Command::EndDuties, tax(before)]);
        assert_eq!(s.end_turn().rejected, []);
        assert_eq!(rate_of(&s.state, star, orbit), before);
        // A design's mark likewise.
        let mut s = auto_run(scouts().0.state, me, 2);
        s.end_turn();
        let opened = s.opened.as_mut().unwrap();
        opened.empires[me.0 as usize].designs[0].obsolete = true;
        let mark = Command::SetDesignObsolete {
            design: 0,
            obsolete: false,
        };
        s.queue(mark.clone());
        assert_eq!(s.queued(), [Command::EndDuties, mark]);
    }

    /// On turn 1 of an auto-run the player sees the task forces the computer
    /// forms, and one of their own beside them goes by the number it is shown
    /// with.
    #[test]
    fn a_task_force_of_the_players_follows_the_computers() {
        for (target, loaded) in [(5, false), (5, true), (2, false)] {
            let (mut s, made) = scouts();
            let (me, home) = (made[2].0, made[2].1);
            // More scouts than the computer has a use for.
            let ships = &mut s.state.fleets.ships;
            for _ in 0..20 {
                let mut one = ships[made[2].2 .0 as usize].clone();
                one.id = ShipId(ships.len() as u32);
                ships.push(one);
            }
            let mut s = auto_run(s.state, me, target);
            recorded(&mut s);
            let count = s.state.fleets.task_forces.len();
            let shown = s.view().fleets.task_forces.len();
            assert!(shown > count, "the computer forms some");
            let free = s.view().fleets.ships.iter();
            let free = free.filter(|x| x.owner == me && x.task_force.is_none());
            let Some(ship) = free.map(|x| x.id).next() else {
                panic!("no ship is left to the player");
            };
            s.queue(form(home, ship));
            let new = TaskForceId(shown as u32);
            let ring = |s: &GameState, id: TaskForceId| {
                s.fleets.task_forces[id.0 as usize].rings.pickets.clone()
            };
            assert_eq!(ring(s.view(), new), [ship]);
            let before = s.view().state_hash();
            if loaded {
                // Saved now, the computer's orders stand on loading.
                let save = s.save().unwrap();
                assert_eq!(s.save_opening().unwrap().waiting.unwrap().commands, []);
                s = Session::new(s.state.clone(), Some(me));
                s.keep(save);
                assert_eq!(ring(s.view(), new), [ship]);
                assert_eq!(s.queued().len(), 1);
                // It is the player's from then on.
                assert_ne!(s.view().state_hash(), before);
                assert!(!s.auto_running());
            }
            let report = s.end_turn();
            assert_eq!(report.rejected, []);
            let real = s.made_as(new).unwrap();
            assert_eq!(ring(&s.state, real), [ship]);
            let e = s.state.empire(me).unwrap();
            assert_eq!(e.controller == Controller::Human, loaded);
        }
    }

    /// Ctrl+2 while a turn is played: that turn goes on, and the next one is
    /// auto-run's last: the player's orders and battles count in it.
    #[test]
    fn auto_run_stopped_gives_the_player_the_next_turn() {
        // Pressed in the turn auto-run starts in, and in one of the computer's.
        for before in [0, 1] {
            let base = session(true);
            let me = base.player.unwrap();
            let mut s = auto_run(base.state, me, 9);
            // Not while the player still has turn 1.
            assert!(!s.stop_auto_run());
            assert_eq!(s.auto_run, Some(9));
            for _ in 0..before {
                s.end_turn();
            }
            assert!(s.begin_turn());
            assert!(s.stop_auto_run());
            s.finish_turn(true).unwrap();
            assert_eq!(s.state.turn, before + 1);
            assert!(!s.auto_running() && !s.stop_auto_run());
            assert_eq!(s.queued(), [Command::EndDuties]);
            s.queue(Command::SetOppression { level: 4 });
            let report = s.end_turn();
            assert_eq!(report.rejected, []);
            let e = s.state.empire(me).unwrap();
            assert_eq!((e.oppression, e.controller), (4, Controller::Human));
            assert!(s.can_replay(), "it was the player's turn");
        }
        let mut s = session(true);
        s.begin_turn();
        assert!(!s.stop_auto_run(), "no auto-run to stop");
    }

    /// Stopped with Ctrl+2, auto-run leaves the player's task forces without
    /// the computer's duties, seen at once, in a save, and once the turn ends.
    #[test]
    fn auto_run_stopped_ends_the_computers_duties() {
        // Pressed while a turn is played, and between two.
        for playing in [true, false] {
            let (mut s, made) = scouts();
            let me = s.player.unwrap();
            s.queue(form(made[2].1, made[2].2));
            s.end_turn();
            let mut s = auto_run(s.state, me, 9);
            // The computer sends the scout exploring.
            if playing {
                assert!(s.begin_turn() && s.stop_auto_run());
                s.finish_turn(true).unwrap();
            } else {
                s.end_turn();
                assert!(s.stop_auto_run());
            }
            let duties = |s: &GameState| {
                let tfs = s.fleets.task_forces.iter();
                let mine = tfs.filter(|t| t.owner == me && t.active());
                mine.filter(|t| t.duty.is_some()).count()
            };
            assert_eq!(s.queued(), [Command::EndDuties]);
            assert!(duties(&s.state) > 0);
            assert_eq!(duties(s.view()), 0);
            let report = s.end_turn();
            assert_eq!(report.rejected, []);
            assert_eq!(duties(&s.state), 0);
        }
    }

    /// A game loaded that was saved while auto-run went on is the player's.
    #[test]
    fn a_game_saved_during_auto_run_takes_orders_once_loaded() {
        let s = session(true);
        let me = s.player.unwrap();
        let mut s = auto_run(s.state, me, 9);
        s.end_turn();
        s.end_turn();
        let mut back = Session::new(s.state.clone(), s.player);
        back.queue(Command::SetOppression { level: 4 });
        let report = back.end_turn();
        assert_eq!(report.rejected, []);
        let me = back.state.empire(back.player.unwrap()).unwrap();
        assert_eq!((me.oppression, me.controller), (4, Controller::Human));
        assert!(!back.auto_running());
    }

    /// The turn the player is back for shows what the computer orders in it, or
    /// their advisers, so the ships are paid for: auto-run stopped, and a game
    /// loaded that was saved during one.
    #[test]
    fn the_turn_the_player_is_back_for_shows_its_orders() {
        for loaded in [false, true] {
            let (mut s, made) = scouts();
            let me = s.player.unwrap();
            let rules = std::sync::Arc::make_mut(s.state.fleet_rules.as_mut().unwrap());
            rules.maintenance = [moo3_core::Fixed::ONE; 10];
            let away = Command::HandOver {
                empire: me,
                controller: Controller::Ai,
            };
            let mut b = CommandBuffer::new(Issuer::System, s.state.turn);
            b.push(away);
            s.state.advance(&[b]);
            let mine = s.state.empires.iter_mut().find(|e| e.id == me);
            mine.unwrap().maintenance = 0;
            s.run_until(9);
            assert!(s.auto_running() && std::ptr::eq(s.view(), &s.state));
            if loaded {
                s = Session::new(s.state.clone(), s.player);
            } else {
                assert!(s.stop_auto_run());
            }
            let owed = s.state.unit_upkeep(me);
            assert!(owed > 1, "{owed}");
            let paid = |s: &GameState| s.empire(me).unwrap().maintenance;
            assert_eq!((paid(&s.state), paid(s.view())), (0, owed));
            // A new task force shows beside it, and is taken back.
            let (home, ship) = (made[2].1, made[2].2);
            let count = s.view().fleets.task_forces.len();
            s.queue(form(home, ship));
            assert_eq!(s.view().fleets.task_forces.len(), count + 1);
            assert_eq!(paid(s.view()), owed);
            s.withdraw(&form(home, ship));
            assert_eq!(s.view().fleets.task_forces.len(), count);
            let report = s.end_turn();
            assert_eq!(report.rejected, []);
            let scrap = moo3_sim::reports::kind::MILITARY_MAINT_RESERVE_SCRAP;
            let mut told = report.reports.iter();
            assert!(!told.any(|r| r.empire == me && r.kind == scrap));
            assert!(std::ptr::eq(s.view(), &s.state));
        }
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
