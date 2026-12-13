//! A game seen from one seat: the state, the empire the player runs, and
//! the orders queued for the turn.

use moo3_core::EmpireId;
use moo3_sim::{Command, CommandBuffer, GameState, Issuer, TurnReport};

pub struct Session {
    pub state: GameState,
    /// The player's empire; `None` to watch the computer play.
    pub player: Option<EmpireId>,
    queued: Vec<Command>,
}

impl Session {
    pub fn new(state: GameState, player: Option<EmpireId>) -> Self {
        Session {
            state,
            player,
            queued: Vec::new(),
        }
    }

    /// Queues an order for the end of this turn. Ignored when watching.
    pub fn queue(&mut self, command: Command) {
        if self.player.is_some() {
            self.queued.push(command);
        }
    }

    pub fn queued(&self) -> &[Command] {
        &self.queued
    }

    /// Ends the turn: the player's orders go in with the turn, as they
    /// would over the network, and the computer empires play theirs.
    pub fn end_turn(&mut self) -> TurnReport {
        let buffers: Vec<CommandBuffer> = self.take_orders().into_iter().collect();
        self.state.advance(&buffers)
    }

    /// The player's orders for this turn as they go over the network,
    /// emptying the queue; `None` when watching.
    pub fn take_orders(&mut self) -> Option<CommandBuffer> {
        let me = self.player?;
        let mut b = CommandBuffer::new(Issuer::Empire(me), self.state.turn);
        for c in self.queued.drain(..) {
            b.push(c);
        }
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
            })
            .collect();
        let state = GameState::with_empires(9, &GalaxyConfig::default(), &setups);
        let me = player.then(|| state.empires[1].id);
        Session::new(state, me)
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
