//! The computer players.
//!
//! The AI runs inside the simulation on every machine, from the state at the
//! start of the turn, and produces the same [`Command`]s a person would.
//! Its orders never cross the network. It must be deterministic: random
//! choices come from `state.rng(streams::AI, empire)`.

use moo3_core::EmpireId;

use crate::command::Command;
use crate::state::GameState;

/// This turn's orders for an AI empire. Grows with the systems it can act
/// on (plan 5.x).
pub fn orders(state: &GameState, empire: EmpireId) -> Vec<Command> {
    let mut out = Vec::new();
    answer_messages(state, empire, &mut out);
    out
}

/// Answer the proposals read last turn (`0x620a70`, part of the AI's
/// diplomacy turn `0x6210b0`): each gets the reply roll
/// ([`reply_roll`](crate::diplomacy::reply_roll)). A counter-offer needs
/// exchange items, which are not ported, so it becomes no order at all
/// (and so no answer). Not ported: accepting at once a treaty or trade
/// agreement of the kind the AI itself proposed, and the chance to turn a
/// refusal into acceptance (or the reverse) by the two empires' ranks.
fn answer_messages(state: &GameState, empire: EmpireId, out: &mut Vec<Command>) {
    use crate::diplomacy::{is_pronouncement, reply_roll, status};
    let Some(rules) = state.races.as_ref() else {
        return;
    };
    let mut rng = state.rng(crate::state::streams::AI, u64::from(empire.0));
    for r in &state.diplomacy.relations {
        let Some(side) = r.side(empire) else {
            continue;
        };
        let other = if r.empires.0 == empire {
            r.empires.1
        } else {
            r.empires.0
        };
        for (index, m) in side.read.iter().enumerate() {
            if m.from != other || is_pronouncement(m.kind) {
                continue;
            }
            let (answer, emphasis) = reply_roll(&rules.diplomacy, r, m, &mut rng);
            if answer == status::COUNTER {
                continue;
            }
            out.push(Command::ReplyMessage {
                to: other,
                index: index as u32,
                status: answer,
                emphasis,
            });
        }
    }
}
