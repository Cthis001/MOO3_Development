//! The computer players.
//!
//! The AI runs inside the simulation on every machine, from the state at the
//! start of the turn, and produces the same [`Command`]s a person would.
//! Its orders never cross the network. It must be deterministic: random
//! choices come from `state.rng(streams::AI, empire)`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x61e230: tAIEmpire slot 9: the empire's AI turn.
// - 0x624380: tAIMilitary slot 10: deployments and build requests.
// - 0x6562e0: Order 19: the research goal's tag and weight.
// - 0x6575d0: The research ministry's school map (sliders, fixed point, truncated).
// - 0x658040: The school of an open field.
// - 0x6583e0: Slider bands, made only for fields and schools ordered this turn, so a computer has
//   none.
// - 0x659eb0: Sector admirals: task forces by order 73 kind.
// - 0x65b7d0: Sector admiral turn: splits the sector's task forces by order 73 kind (explore,
//   settle).
// - 0x626900: Order in which a computer empire's ministries and sector admirals act.
// - 0x659e40: Order in which a computer empire's ministries and sector admirals act.
// - 0x65c6b0: Order in which a computer empire's ministries and sector admirals act.
// - 0x6dadb0: What a computer empire knows of a system: its border, ships and capital.
// - 0x6db980: What a computer empire knows of a system: its border, ships and capital.

use moo3_core::{EmpireId, Fixed, GameRng};

use crate::command::Command;
use crate::economy::AreaKind;
use crate::governor;
use crate::planet_buildings::Queue;
use crate::research_requests::ResearchRequest;
use crate::state::GameState;

/// This turn's orders for an AI empire. Grows with the systems it can act
/// on (plan 5.x).
pub fn orders(state: &GameState, empire: EmpireId) -> Vec<Command> {
    let mut out = Vec::new();
    let mut rng = state.rng(crate::state::streams::AI, u64::from(empire.0));
    answer_messages(state, empire, &mut rng, &mut out);
    mark_held(state, empire, &mut out);
    let asks = planets(state, empire, true, &mut rng, &mut out);
    // The original carries these out at once. The rest of the turn's
    // orders know the new policies, which the war footing counts, and the
    // footing itself; and the new designs and the places left in the
    // queues: in the saves no colony is left with an old ship it has not
    // begun, and none is ordered (plan 9.36).
    let mut next = None;
    let carry_out = |next: &mut Option<GameState>, orders: &[Command]| {
        if !orders.is_empty() {
            let next = next.get_or_insert_with(|| state.clone());
            for c in orders {
                let _ = next.apply(crate::Issuer::Empire(empire), c);
            }
        }
    };
    let at_once = !state.past.before_prompt_footing;
    let from = out.len();
    border_policies(state, empire, &mut rng, &mut out);
    let changed = |c: &Command| matches!(c, Command::SetBorderPolicy { .. });
    if at_once && out[from..].iter().any(changed) {
        carry_out(&mut next, &out[from..]);
    }
    let from = out.len();
    redesign(state, empire, &mut out);
    carry_out(&mut next, &out[from..]);
    out.extend(crate::military_ai::oppression(state, empire));
    let footing = crate::military_ai::war_footing(next.as_ref().unwrap_or(state), empire);
    if at_once {
        carry_out(&mut next, footing.as_slice());
    }
    out.extend(footing);
    let state = next.as_ref().unwrap_or(state);
    // The finance adviser follows (`0x61e6d0`).
    let budget = crate::finance_ai::orders(state, empire, true, &out, &mut rng);
    out.extend(budget);
    // Then the administration's ministries think (`0x65e570`); of them
    // only intelligence acts here.
    send_spies(state, empire, &mut rng, &mut out);
    // The New Orions neither settle nor explore: slot 0 is left out of
    // `0x626900` (at `0x6242e0`) and of the sector admirals' own (`0x659e40`).
    if empire != crate::empire::NEW_ORIONS || state.past.orions_explore {
        send_settlers(state, empire, may_settle(state, empire), &mut rng, &mut out);
    }
    scout(state, empire, &mut rng, &mut out);
    ships(state, empire, &mut rng, &mut out);
    let deployed = crate::military_ai::deploy(state, empire, &out, &mut rng);
    out.extend(deployed);
    out.extend(crate::military_ai::spare_reserves(state, empire));
    let taken: Vec<u32> = out
        .iter()
        .flat_map(|c| match c {
            Command::FormTransport { units, .. } => units.clone(),
            Command::FormChosenTaskForce { army: Some(a), .. } => a.units.clone(),
            _ => Vec::new(),
        })
        .collect();
    out.extend(crate::military_ai::garrison(
        state, empire, &taken, &mut rng,
    ));
    if empire == crate::empire::NEW_ORIONS {
        out.extend(crate::military_ai::smackdown_arrival(state, empire, None));
    }
    foreign_office(state, empire, &mut rng, &mut out);
    // The administration's ministries send theirs last (`0x620100`), so
    // research knows what every planet asked for.
    research(state, empire, true, &asks, &mut rng, &mut out);
    // A computer empire's last steps (`0x654780`): an Antaran
    // expedition, an enemy, the senate, then for the New Orions their
    // punishment.
    if let Some(c) = crate::military_ai::expedition(state, empire, &out) {
        out.push(c);
    }
    out.extend(crate::military_ai::fight_target(state, empire, &mut rng));
    senate(state, empire, &mut rng, &mut out);
    let strike = crate::military_ai::smackdown(state, empire, &out, &mut rng);
    out.extend(strike);
    out
}

/// What a person's own AI player orders when their turn opens
/// (`0x4ac4b0` runs `0x654780` for the local person). Most of it is
/// for computer empires only; for a person it is:
///
/// * the territory's planet governors (`tAISystem` slot 18 runs every
///   planet's, for any player type), as for a computer empire;
/// * the border policies that follow a change of stance
///   ([`stance_policies`]);
/// * the finance adviser ([`crate::finance_ai`]): the budget on turn 1
///   only (after that it sends the person's own sliders back, which
///   works their amounts out again from this turn's income);
/// * the research ministry: its sliders on turn 1 only (`0x6585a0`
///   orders them for a computer empire or on turn 1), the split every
///   turn;
/// * the military's build step (`0x6297a0`): ships for every colony
///   whose ship queue holds fewer than three items, as for a computer
///   empire, but for colonies whose viceroy is off (planet `+0x178`,
///   order 72) or whose military queue repeats (its `+0x18`, order
///   102).
///
/// With the Colonization policy on ([`crate::Empire::auto_colonize`],
/// the game's `+0x48`), the military also sends the person's colony
/// ships out as a computer empire's (`0x6274c0`, and the sector
/// admirals' `0x65b200`). On or off, it sends ships to the planets on the
/// person's lists of colony and outpost targets ([`crate::targets`]).
///
/// The foreign office, the senate, the military's requests and
/// deployment, ship orders and scouts, and new designs are for computer
/// empires only.
pub fn advisers(state: &GameState, empire: EmpireId) -> Vec<Command> {
    let mut out = Vec::new();
    let mut rng = state.rng(crate::state::streams::AI, u64::from(empire.0));
    let asks = planets(state, empire, false, &mut rng, &mut out);
    if !state.past.person_keeps_policies {
        stance_policies(state, empire, &mut out);
    }
    let budget = crate::finance_ai::orders(state, empire, false, &out, &mut rng);
    out.extend(budget);
    let auto = state.empire(empire).is_some_and(|e| e.auto_colonize);
    let auto = auto && may_settle(state, empire);
    send_settlers(state, empire, auto, &mut rng, &mut out);
    ships(state, empire, &mut rng, &mut out);
    research(state, empire, state.turn == 0, &asks, &mut rng, &mut out);
    out
}

/// The original's turn from which every empire may settle
/// ([`may_settle`]).
const SETTLE_FREELY_TURN: u32 = 9;

/// Whether the empire's military may send colony ships yet (empire slot
/// 345, `0x626970`: the byte at `+0x2f8`). Each empire's turn sets it
/// (`0x6736f0`, first when the new game ages its galaxy): before the
/// original's turn 9, once every star a star lane away from its
/// capital's is explored ([`neighbours_explored`]); from turn 9, always.
/// It is set before that turn's ships explore, so the turn after the last
/// neighbour is explored is still one of waiting
/// ([`crate::Empire::may_settle`]).
pub fn may_settle(state: &GameState, empire: EmpireId) -> bool {
    if state.turn + 1 >= SETTLE_FREELY_TURN {
        return true;
    }
    match state.past.settles_by_map {
        true => neighbours_explored(state, empire),
        false => state.empire(empire).is_some_and(|e| e.may_settle),
    }
}

/// Whether the empire has a capital and has explored every star a star
/// lane away from it (off-road links do not count).
pub(crate) fn neighbours_explored(state: &GameState, empire: EmpireId) -> bool {
    let Some(home) = state.empire(empire).and_then(|e| e.capital.and(e.home)) else {
        return false;
    };
    state.galaxy.lanes.iter().all(|l| {
        let other = if l.from == home {
            l.to
        } else if l.to == home {
            l.from
        } else {
            return true;
        };
        state.fog.is_explored(empire, other)
    })
}

/// New ship designs (`0x6378a0`, after the border policies): every 16th
/// turn, order 53 for each mission the kinds of ship part learned since
/// the last time mark (`0x637da0`), then order 33 to forget them. Then
/// every colony's queue is cleared of outdated ships (`0x6a9510`).
/// The first redesign of a game is made as it is set up.
fn redesign(state: &GameState, empire: EmpireId, out: &mut Vec<Command>) {
    let designer = state.fleet_rules.as_ref().and_then(|f| f.design.as_ref());
    // The turn as the original counts it, from 1.
    if (state.turn + 1) % 16 != 0 || designer.is_none() {
        return;
    }
    let Some(e) = state.empire(empire) else {
        return;
    };
    if !e.tech.refits.is_empty() {
        for mission in crate::designer::refit_missions(&e.tech.refits) {
            out.push(Command::Redesign { mission });
        }
        out.push(Command::ForgetRefits);
    }
    let fresh = !e.tech.refits.is_empty();
    if fresh || e.designs.iter().any(|d| d.obsolete && !d.deleted) {
        out.push(Command::DropOldBuilds);
    }
}

/// The military's border policies (`0x6378a0` → `0x6378f0`, after the
/// planets' governors): for every other empire alive, lowest id first,
/// the stance it sees and a draw to keep, raise or lower its policy
/// ([`crate::military_ai::border_policy`]).
fn border_policies(state: &GameState, empire: EmpireId, rng: &mut GameRng, out: &mut Vec<Command>) {
    let Some(rules) = state.races.as_ref() else {
        return;
    };
    let floor = if state.past.before_seen_stances {
        Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO)
    } else {
        Fixed::ZERO
    };
    for id in 0..32u32 {
        let other = EmpireId(id);
        if other == empire || !state.empire(other).is_some_and(|e| e.alive) {
            continue;
        }
        let c = crate::military_ai::border_policy(
            &rules.military_build,
            &rules.diplomacy.casus_belli,
            &state.diplomacy,
            empire,
            other,
            floor,
            rng,
        );
        if let Some(stance) = c.note_stance {
            out.push(Command::NoteStance {
                empire: other,
                stance,
            });
        }
        if let Some(policy) = c.policy {
            out.push(Command::SetBorderPolicy {
                empire: other,
                policy,
            });
        }
    }
}

/// A person's border policies (`0x6378f0` for player type 2): towards every other
/// empire alive whose stance is not the one last seen, the stance's
/// `DefaultBorderPolicy`, with no draw. So a treaty or a trade agreement makes it a
/// quiet front, on which a ceded battle attacks no planet of the partner's, and a
/// war total war. The person's own choice (Rules of Engagement) stands until the
/// stance changes again.
fn stance_policies(state: &GameState, empire: EmpireId, out: &mut Vec<Command>) {
    let Some(rules) = state.races.as_ref() else {
        return;
    };
    for id in 0..32u32 {
        let other = EmpireId(id);
        if other == empire || !state.empire(other).is_some_and(|e| e.alive) {
            continue;
        }
        let Some(r) = state.diplomacy.relation(empire, other) else {
            continue;
        };
        let Some(side) = r.side(empire) else {
            continue;
        };
        let stance = r.stance.code();
        if i16::from(stance) == i16::from(side.seen_stance) {
            continue;
        }
        out.push(Command::NoteStance {
            empire: other,
            stance,
        });
        let default = rules.military_build.border_policy[usize::from(stance)];
        let Ok(policy) = u8::try_from(default) else {
            continue;
        };
        if policy != side.border_policy {
            out.push(Command::SetBorderPolicy {
                empire: other,
                policy,
            });
        }
    }
}

/// The foreign office's turn (`0x620620`; see `diplomacy.md`, "Pass 69",
/// and `senate.md`, "The AI in the senate"). A member first draws whether
/// it puts a proposal forward this turn (`0x5c0d00`). Then for every
/// empire, lowest id first: for itself, lifting its own punishments; for
/// each empire it is in contact with, at most one message (`0x6210b0`)
/// and the proposals that follow from it. One proposal is drawn from
/// those (`0x622180`).
fn foreign_office(state: &GameState, empire: EmpireId, rng: &mut GameRng, out: &mut Vec<Command>) {
    use crate::senate_ai as sa;
    let Some(rules) = state.races.as_ref() else {
        return;
    };
    let Some(me) = state.empire(empire) else {
        return;
    };
    let me = state.party(rules, me);
    let parties: Vec<crate::diplomacy::Party> = state
        .empires
        .iter()
        .map(|e| state.party(rules, e))
        .collect();
    let seated: Vec<(EmpireId, usize)> = parties.iter().map(|p| (p.id, p.species)).collect();
    let new_orions = state.empire(crate::empire::NEW_ORIONS).is_some();
    let may = sa::may_propose(&state.senate, &me, &seated, new_orions, rng);
    let view = crate::foreign_ai::View {
        state,
        rules: &rules.diplomacy,
        diplomacy: &state.diplomacy,
        senate: &state.senate,
        ranks: &state.events.ranks,
    };
    let senate_view = sa::View {
        diplomacy: &state.diplomacy,
        power: &state.events.power,
        ranks: &state.events.ranks,
    };
    let mut candidates = Vec::new();
    for id in 0..32u32 {
        let to = EmpireId(id);
        if to == empire {
            if may {
                sa::lift(&senate_view, &state.senate, empire, empire, &mut candidates);
            }
            continue;
        }
        if !state
            .diplomacy
            .relation(empire, to)
            .is_some_and(|r| r.contact > 0)
        {
            continue;
        }
        let Some(other) = parties
            .iter()
            .find(|p| p.id == to)
            .filter(|_| state.empire(to).is_some_and(|e| e.alive))
        else {
            continue;
        };
        let sent = crate::foreign_ai::choose(&view, &me, other, rng);
        let kind = sent.as_ref().map(|c| c.kind);
        if let Some(c) = sent {
            let goods = |list: &[crate::exchange::Item]| list.iter().map(|i| i.goods).collect();
            let [gives, asks] = &c.items;
            out.push(if let Some(against) = c.against {
                Command::CallAlly {
                    to,
                    against,
                    emphasis: c.emphasis,
                }
            } else if gives.is_empty() && asks.is_empty() {
                Command::SendMessage {
                    to,
                    kind: c.kind,
                    emphasis: c.emphasis,
                    justified: c.justified,
                }
            } else {
                Command::SendOffer {
                    to,
                    kind: c.kind,
                    emphasis: c.emphasis,
                    gives: goods(gives),
                    asks: goods(asks),
                }
            });
        }
        if may {
            sa::about(
                &senate_view,
                &state.senate,
                &rules.senate,
                &me,
                other,
                kind,
                rng,
                &mut candidates,
            );
        }
    }
    if may {
        if let Some((kind, target)) = sa::pick(&candidates, rng) {
            out.push(Command::SenatePropose { kind, target });
        }
    }
}

/// The foreign office's senate play (`0x620620`, run after the
/// ministries by `0x6202b0`; see `senate.md`, "The AI in the senate"):
/// a member seconds at most one bill (`0x622210`), then votes on every
/// bill it has not voted on, or during an election casts its ballot
/// (`0x622840`). Its proposals come before, with its messages
/// ([`foreign_office`]).
/// The intelligence ministry's think (`tAIIntelligence` slot 9,
/// `0x623180`, from the administration's slot 9 after the finance
/// adviser): it sends spies on the bench into other empires. A person's
/// empire sends none.
///
/// It sends at most the spies on the bench less half (towards zero) of
/// all the office's places. Two squared lists (floor 0.2 of the average)
/// are filled over every other slot the game has with a relation record
/// on this side:
///
/// * the first weighs a third of minus its casus belli, plus 20 for the
///   empire this one means to fight, plus
///   `10c` (`c` the artifacts it holds that this one does not), `10c`
///   more with the Antaran win on, and `10c` more for each of the
///   conquest and diplomatic wins that is off when it is on;
/// * the second the same plus five times how many more technologies
///   this one knows than that one (`0x55be80` state 3, allowance 5).
///
/// Each goes in rounded up when above 0. Then the office's spies in
/// order, while too few have gone: one on the bench draws from the
/// second list when it is of the Science circle (6) and that list has
/// anyone, else from the first when it has anyone (the AI's stream);
/// a draw of an empire that is alive gets the insert order (office slot
/// 32, `0x68a100`) and counts as sent.
fn send_spies(state: &GameState, empire: EmpireId, rng: &mut GameRng, out: &mut Vec<Command>) {
    use crate::projects::{ceil, state as pstate, status_with};
    use crate::victory::kind;
    let Some(me) = state.empire(empire) else {
        return;
    };
    if me.controller == crate::empire::Controller::Human {
        return;
    }
    let Some(office) = state.spies.office(empire) else {
        return;
    };
    let bench = office
        .spies
        .iter()
        .flatten()
        .filter(|s| s.status == crate::spies::status::BENCH)
        .count() as i64;
    let to_send = bench - office.spies.len() as i64 / 2;
    if to_send <= 0 {
        return;
    }
    let known = |e: &crate::empire::Empire| -> i64 {
        let Some(rules) = state.races.as_ref() else {
            return 0;
        };
        let research = &rules.research;
        let n = research.applications.len().min(e.tech.apps.len());
        (0..n)
            .filter(|&i| {
                status_with(research, &e.tech, i, 5) == pstate::COMPLETE
                    && e.tech.apps[i].project.is_some()
            })
            .count() as i64
    };
    let mine_known = known(me);
    let artifacts = &state.antarans;
    let holds = |x: EmpireId| -> Vec<usize> {
        (0..artifacts.holders.len())
            .filter(|&k| artifacts.holders[k].contains(&x))
            .collect()
    };
    let mine = holds(empire);
    let won = |k: u8| state.victory.enabled[k as usize];
    let d = &state.diplomacy;
    let mut grudges: Vec<(EmpireId, i64)> = Vec::new();
    let mut science: Vec<(EmpireId, i64)> = Vec::new();
    for o in state.empires.iter().filter(|o| o.id != empire && o.alive) {
        let Some(side) = d.relation(empire, o.id).and_then(|r| r.side(empire)) else {
            continue;
        };
        let mut w = Fixed::from_int(-i64::from(side.casus_belli)).div_int(3);
        if me.fight == Some(o.id) {
            w += Fixed::from_int(20);
        }
        let c = holds(o.id).iter().filter(|k| !mine.contains(k)).count() as i64;
        let mut add = c * 10;
        if won(kind::ANTARAN) {
            add += c * 10;
            if !won(kind::CONQUEST) {
                add += c * 10;
            }
            if !won(kind::DIPLOMATIC) {
                add += c * 10;
            }
        }
        w += Fixed::from_int(add);
        let w2 = w + Fixed::from_int((mine_known - known(o)) * 5);
        if w > Fixed::ZERO {
            grudges.push((o.id, ceil(w)));
        }
        if w2 > Fixed::ZERO {
            science.push((o.id, ceil(w2)));
        }
    }
    if grudges.is_empty() && science.is_empty() {
        return;
    }
    let floor = Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO);
    let mut sent = 0;
    for (slot, spy) in office.spies.iter().enumerate() {
        if sent >= to_send {
            break;
        }
        let Some(spy) = spy else { continue };
        if spy.status != crate::spies::status::BENCH {
            continue;
        }
        let list = if spy.circle == crate::spies::SCIENCE_CIRCLE && !science.is_empty() {
            &science
        } else if !grudges.is_empty() {
            &grudges
        } else {
            continue;
        };
        let Some(target) = crate::ground::weighted_pick(list, floor, rng) else {
            continue;
        };
        if target == empire || !state.empire(target).is_some_and(|t| t.alive) {
            continue;
        }
        let Ok(spy) = u16::try_from(slot) else {
            continue;
        };
        sent += 1;
        out.push(Command::InsertSpy { spy, target });
    }
}

fn senate(state: &GameState, empire: EmpireId, rng: &mut GameRng, out: &mut Vec<Command>) {
    use crate::senate::{self as s, BillId};
    let seat = state.senate.seat(empire);
    if seat < s::seat::MEMBER {
        return;
    }
    let view = crate::senate_ai::View {
        diplomacy: &state.diplomacy,
        power: &state.events.power,
        ranks: &state.events.ranks,
    };
    let name = |b: &s::Bill| match b.id {
        BillId::Proposal(k) => (false, u16::from(k)),
        BillId::Law(row) => (true, row),
    };
    if let Some(b) = crate::senate_ai::second(&view, &state.senate.bills, empire, rng) {
        let (law, id) = name(b);
        out.push(Command::SenateSecond {
            law,
            id,
            target: b.target,
        });
    }
    if state.senate.election {
        if let Some(candidate) = crate::senate_ai::ballot(&view, state.senate.leaders, empire) {
            out.push(Command::SenateBallot { candidate });
        }
        return;
    }
    for b in &state.senate.bills {
        let v = crate::senate_ai::vote(&view, b, empire, rng);
        if v != s::vote::NONE {
            let (law, id) = name(b);
            out.push(Command::SenateVote {
                law,
                id,
                target: b.target,
                vote: v,
            });
        }
    }
}

/// The military ministry's build step (`0x6297a0`; see `ai.md`, "Ordering
/// ships and troops"). Every colony whose ship queue holds fewer than
/// three items asks for the difference; that many items are drawn
/// ([`crate::building::next_item`]); then the colonies take them, the
/// half with the most industry first and any item, the rest only items
/// they can build in under 11 turns of what their military queue gets
/// ([`crate::spending::military_points`]; one with nothing queued gets
/// nothing, so takes nothing). A colony takes
/// the first item it can build (one whose hull is too large for it goes,
/// for a shipyard module in its place), at most one for each free place in its queue.
fn ships(state: &GameState, empire: EmpireId, rng: &mut GameRng, out: &mut Vec<Command>) {
    use crate::building::{self, Counts, Item};
    use crate::modifiers::Tag;
    use moo3_core::StarId;
    let Some(rules) = state.races.as_deref() else {
        return;
    };
    let Some(e) = state.empire(empire) else {
        return;
    };
    let Some(info) = rules.race_for(e.id, e.race) else {
        return;
    };
    let b = &rules.military_build;
    let effects = e.effects();
    let mods = info.modifiers(&effects);
    // A person's colonies with the viceroy off or a repeating military
    // queue order nothing (`0x6297a0` reads planet slots 241 and 286 for
    // player type 2).
    let person = e.controller == crate::empire::Controller::Human;
    // The largest hull the empire can build (empire slot `0x384`). A
    // colony's own limit is less until it has the shipyard modules.
    let known = e.tech.known_ids(&rules.research);
    let max_hull = e.tech.max_hull(&rules.research);
    // Each step sees the queues with the orders of the one before in them.
    let mut ordered = crate::local_defence::Ordered::default();
    let first = first_colony_ships(state, empire, max_hull);
    for c in &first {
        ordered.add(state, empire, c);
    }
    out.extend(first);
    // Each colony's local defence comes first (`0x629fd0`).
    out.extend(crate::local_defence::local_defence(
        state,
        empire,
        max_hull,
        &mut ordered,
        rng,
    ));
    let designs = &e.designs;
    // The New Orions order warships and ground units like anyone else
    // (their capital's queue fills with warships in the original's saves),
    // but no colony ships or transports.
    let mut c = Counts {
        new_orions: empire == crate::empire::NEW_ORIONS,
        ..Counts::default()
    };
    for s in state
        .fleets
        .ships
        .iter()
        .filter(|s| s.owner == empire && !s.gone && !state.fleets.away(s))
    {
        // Only starships are among the empire's free ships and its task
        // forces' (`0x679470`, `0x6c2aa0`); system ships and orbitals
        // belong to their systems and planets.
        let Some(m) = designs
            .get(usize::from(s.design))
            .filter(|d| d.kind == crate::fleet::HullKind::Star)
            .map(|d| d.mission as usize)
        else {
            continue;
        };
        if m >= building::mission::COUNT {
            continue;
        }
        match s.task_force {
            None => c.reserve[m] += 1,
            Some(_) => c.deployed[m] += 1,
        }
    }
    for u in e.troop_pool.iter().flatten() {
        if let Some(n) = c.troops.get_mut(u.rows.kind) {
            *n += 1;
        }
    }
    // What its planets' military queues held before these orders counts as
    // picked (sector slot `0x138`, `0x6c2aa0`): the starships, by entry,
    // and the ground units.
    let planets = state.galaxy.systems.iter().flatten();
    let queues = planets
        .flat_map(|s| &s.planets)
        .filter(|p| p.owner == Some(empire));
    for i in queues.flat_map(|p| &p.ship_queue) {
        let kind = usize::from(i.design);
        if i.building.is_some() {
            continue;
        }
        if i.troop {
            if let Some(n) = c.troops.get_mut(kind) {
                *n += 1;
            }
        } else if let Some(d) = designs.get(kind) {
            // Their room for troops counts too (planet slot `0x78`,
            // `0x6a93a0`).
            c.transport_capacity += d.troop_capacity;
            if let (crate::fleet::HullKind::Star, Some(n)) =
                (d.kind, c.queued.get_mut(d.mission as usize))
            {
                *n += 1;
            }
        }
    }
    // One more than the empires it wages total or holy war on by its border
    // policy (`0x5be080` reads 2 or 3).
    c.fronts = 1 + state
        .empires
        .iter()
        .filter(|o| o.id != empire)
        .filter_map(|o| state.diplomacy.relation(empire, o.id)?.side(empire))
        .filter(|s| (2..4).contains(&s.border_policy))
        .count() as i64;
    c.transport_capacity += state
        .fleets
        .task_forces
        .iter()
        .enumerate()
        .filter(|(_, t)| t.owner == empire && t.active())
        .map(|(i, _)| state.fleets.troop_capacity(i, designs))
        .sum::<i64>();
    // And its free ships' room (empire slot `0x78`, `0x673e20`).
    c.transport_capacity += state
        .fleets
        .ships
        .iter()
        .filter(|s| s.owner == empire && !s.gone && s.task_force.is_none())
        .filter_map(|s| designs.get(usize::from(s.design)))
        .map(|d| d.troop_capacity)
        .sum::<i64>();
    let knows = |u: usize| crate::ground::knows_unit(&rules.research, &e.tech, u);
    let mix = crate::ground::troop_mix(&rules.ground.troop_ratios, knows);
    // The colonies, and the places free in their ship queues.
    let mut colonies: Vec<(usize, crate::system::Planet)> =
        crate::local_defence::colonies_by_defence(state, empire)
            .into_iter()
            .map(|(star, p)| (star, ordered.applied(star, p)))
            .collect();
    let room = |p: &crate::system::Planet| {
        if person && (p.viceroy_off || p.repeat) {
            return 0;
        }
        3usize.saturating_sub(p.ship_queue.len())
    };
    let picks: usize = colonies.iter().map(|(_, p)| room(p)).sum();
    let mut items = Vec::new();
    for _ in 0..picks {
        // The level is the war footing (empire `+0x14c`).
        let level = usize::from(e.war_footing);
        match building::next_item(b, &mut c, level, designs, max_hull, &mix, &knows, rng) {
            Some(i) => items.push(i),
            None => break,
        }
    }
    if items.is_empty() {
        return;
    }
    let build = Tag::new("mBuildAU");
    let cost = |i: Item| match i {
        Item::Ship(d) => designs.get(usize::from(d)).map(|d| {
            crate::shipyard::BuildItem::new(0, 1, d.cost, mods.add(build), mods.mul(build)).cost
        }),
        Item::Troop(u) => {
            crate::ground::recruit_order(&rules.research, u, 1, mods.add(build), mods.mul(build))
                .map(|i| i.cost)
        }
    };
    // The picks are kept by cost, the cheapest first and ties as picked
    // (`0x63b4d0`), so the richest colonies take the cheap items and dear
    // ones, colony ships above all, are often left over and dropped.
    items.sort_by_key(|&i| cost(i).unwrap_or(0));
    // Most industry first (planet slot `0x2d4`), from the local defence's
    // order.
    crate::local_defence::most_first(&mut colonies, |(_, p)| p.economy.industry.trunc());
    let half = colonies.len().saturating_sub(1) / 2;
    for (i, (star, p)) in colonies.iter_mut().enumerate() {
        let places = room(p);
        if places == 0 {
            continue;
        }
        let largest = crate::planet_buildings::max_hull(&rules.research, p);
        let rate = if i > half {
            crate::spending::military_points(state, p)
        } else {
            0
        };
        for _ in 0..places {
            if items.is_empty() {
                break;
            }
            // The module it would build toward a larger ship.
            let module =
                crate::local_defence::shipyard_module(state, empire, &known, max_hull, *star, p);
            let fits = |&it: &Item| {
                if i > half {
                    let Some(c) = cost(it) else { return false };
                    if rate <= 0 || c / rate >= 11 {
                        return false;
                    }
                }
                match it {
                    Item::Ship(d) => {
                        designs
                            .get(usize::from(d))
                            .is_some_and(|d| !d.deleted && !d.obsolete && d.hull_size <= largest)
                            || module.is_some()
                    }
                    Item::Troop(_) => true,
                }
            };
            let Some(k) = items.iter().position(fits) else {
                continue;
            };
            let at = StarId(*star as u32);
            let item = items.remove(k);
            if let Item::Ship(d) = item {
                let size = designs.get(usize::from(d)).map(|d| d.hull_size);
                if size.map_or(true, |s| s > largest) {
                    // The ship is given up for a module.
                    if let Some(c) = module.flatten() {
                        if let Command::BuildBuilding { tech, .. } = &c {
                            let item = state.building_item(empire, at, p.orbit, *tech);
                            p.ship_queue.extend(item.ok().map(|(i, _)| i));
                        }
                        out.push(c);
                    }
                    continue;
                }
            }
            out.push(match item {
                Item::Ship(design) => Command::BuildShips {
                    star: at,
                    orbit: p.orbit,
                    design,
                    count: 1,
                },
                Item::Troop(u) => Command::RecruitTroops {
                    star: at,
                    orbit: p.orbit,
                    kind: u as u8,
                    count: 1,
                },
            });
        }
    }
}

/// On the first turn (the game's turn counter is 1) every empire but the
/// New Orions fills its capital's ship queue to two items with colony
/// ships (`0x6297a0`, before the colonies' local defence): the starship
/// design of mission 8 (`0x62b400(8, 2)`, the last one, as colony ships
/// have no size range), one order for each free place. For a
/// design the capital cannot build it queues a shipyard module instead
/// (planet slot 206).
pub fn first_colony_ships(state: &GameState, empire: EmpireId, max_hull: i64) -> Vec<Command> {
    use crate::fleet::HullKind;
    if state.turn != 0 || empire == crate::empire::NEW_ORIONS {
        return Vec::new();
    }
    let Some(e) = state.empire(empire) else {
        return Vec::new();
    };
    let (Some(home), Some(orbit)) = (e.home, e.capital) else {
        return Vec::new();
    };
    let Some(p) = state
        .galaxy
        .systems
        .get(home.0 as usize)
        .and_then(|s| s.as_ref())
        .and_then(|s| s.planets.iter().find(|p| p.orbit == orbit))
        .filter(|p| p.owner == Some(empire))
    else {
        return Vec::new();
    };
    let Some(design) = crate::building::design_near(
        &e.designs,
        crate::building::mission::COLONY,
        HullKind::Star,
        -1,
    ) else {
        return Vec::new();
    };
    let Some(size) = e.designs.get(usize::from(design)).map(|d| d.hull_size) else {
        return Vec::new();
    };
    if let Some(rules) = state.races.as_deref() {
        if size > crate::planet_buildings::max_hull(&rules.research, p) && p.ship_queue.len() < 2 {
            let known = e.tech.known_ids(&rules.research);
            let star = home.0 as usize;
            return crate::local_defence::shipyard_module(state, empire, &known, max_hull, star, p)
                .flatten()
                .into_iter()
                .collect();
        }
    }
    (p.ship_queue.len()..2)
        .map(|_| Command::BuildShips {
            star: home,
            orbit,
            design,
            count: 1,
        })
        .collect()
}

/// The sector admiral's scouts (`0x65a0b0`; see `ai.md`, "Scouting"): the
/// task forces with an explore order. Up to four at a time head for
/// unexplored stars at the ends of known lanes; those between stars, or at
/// one not explored yet, count against the four and are left alone. While
/// there is room, each pass weighs every such star with a way to it from
/// the empire's colonies ([`crate::settling::scout_weight`], from the
/// nearest idle scout, or from the systems it gathers its fleets at for a
/// new one) and draws one from the squared list with a floor of 0.2 x the
/// average. That scout is routed there, or, when it is more than one step
/// further from it than a new one would be, disbanded (order 79). A new
/// one is made of the reserve's ships (`0x659fd0`): the smallest size of
/// the first mission they can form of 1, 0, 2, 3 and 4. Scouts not drawn
/// are disbanded, all of them when there is nothing to explore. The empire
/// is one sector.
fn scout(state: &GameState, empire: EmpireId, rng: &mut GameRng, out: &mut Vec<Command>) {
    use crate::settling::{self, Map, Ways};
    use moo3_core::StarId;
    let (Some(e), Some(rules)) = (state.empire(empire), state.fleet_rules.as_deref()) else {
        return;
    };
    const SCOUTS: usize = 4;
    /// The missions a new scout is tried as, in order.
    const AS: [u8; 5] = [1, 0, 2, 3, 4];
    let explored = |s: usize| state.fog.is_explored(empire, StarId(s as u32));
    let scouts: Vec<_> = state
        .fleets
        .task_forces
        .iter()
        .filter(|t| {
            let explorer = t
                .duty
                .is_some_and(|d| d.kind == crate::fleet::duty::EXPLORE);
            t.owner == empire && t.active() && !t.blocked && explorer
        })
        .collect();
    let idle: Vec<_> = scouts
        .iter()
        .filter(|t| t.travel.is_none() && explored(t.star.0 as usize))
        .copied()
        .collect();
    let mut free = SCOUTS.saturating_sub(scouts.len() - idle.len());
    let links = settling::links(&state.galaxy, &state.travel_costs());
    let map = Map {
        systems: &state.galaxy.systems,
        links: &links,
        fog: &state.fog,
        diplomacy: &state.diplomacy,
        home: e.home,
        inside: None,
        unexplored: crate::settling::Unexplored::Never,
    };
    // The stars across a lane or wormhole from an explored one that it has
    // not explored, in star order (empire slot `0x364`; star slot 53 adds
    // none across an off-road link). One a scout is sent to leaves the set
    // until that scout's order ends (`0x49bfa0`).
    let mut near = vec![false; state.galaxy.stars.len()];
    let lanes = state.galaxy.lanes.iter().map(|l| (l.from, l.to));
    let holes = state.galaxy.wormholes.iter().map(|w| (w.a, w.b));
    let holes = holes.filter(|_| !state.past.wormholes_unscouted);
    for (from, to) in lanes.chain(holes) {
        for (a, b) in [(from, to), (to, from)] {
            if explored(a.0 as usize) && !explored(b.0 as usize) {
                near[b.0 as usize] = true;
            }
        }
    }
    for d in scouts.iter().filter_map(|t| t.duty) {
        if let Some(n) = near.get_mut(d.target.0 as usize) {
            *n = false;
        }
    }
    // The New Orions never explore (`0x659e40`): scouts that a game of an older
    // build has out are called home.
    if empire == crate::empire::NEW_ORIONS && !state.past.orions_explore {
        near.fill(false);
    }
    let mut targets: Vec<usize> = (0..near.len()).filter(|&s| near[s]).collect();
    let colonies: Vec<usize> = state
        .galaxy
        .systems
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            s.as_ref()
                .is_some_and(|s| s.planets.iter().any(|p| p.owner == Some(empire)))
        })
        .map(|(i, _)| i)
        .collect();
    let mut left: Vec<usize> = (0..idle.len()).collect();
    let floor = Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO);
    if free > 0 && !targets.is_empty() {
        let from_colonies = settling::hops(&map, empire, &colonies);
        let gathers = crate::military_ai::gathering_systems(state, empire);
        let from_yards = Ways::from(&map, empire, &gathers);
        let from_scout: Vec<Ways> = idle
            .iter()
            .map(|t| Ways::from(&map, empire, &[t.star.0 as usize]))
            .collect();
        let steps = |w: &Ways, star: usize| w.to(star).map(|(_, p)| p.len() as u32);
        let mut fleets = crate::military_ai::fleets_after(state, empire, rules, &e.designs, out);
        let mut new = true;
        while free > 0 && !targets.is_empty() && (new || !left.is_empty()) {
            let mut entries = Vec::new();
            for &star in &targets {
                let Some(c) = from_colonies[star] else {
                    continue;
                };
                // A colony of the Guardian's, or of an empire it has met
                // and has no treaty with.
                let guarded = state.galaxy.systems[star].as_ref().is_some_and(|s| {
                    s.planets.iter().filter_map(|p| p.owner).any(|o| {
                        let met = |o| {
                            let r = state.diplomacy.relation(empire, o);
                            r.is_some_and(|r| r.contact != 0)
                        };
                        o == crate::guardian::GUARDIAN
                            || met(o) && !state.diplomacy.in_treaty(empire, o)
                    })
                });
                if guarded {
                    continue;
                }
                // A new one, then the nearest idle scout, the last one
                // first on a tie.
                let mut best: Option<(u32, Option<usize>)> = None;
                if new {
                    best = steps(&from_yards, star).map(|h| (h, None));
                }
                for &i in left.iter().rev() {
                    if let Some(h) = steps(&from_scout[i], star) {
                        if h >= 1 && best.map_or(true, |(b, _)| h < b) {
                            best = Some((h, Some(i)));
                        }
                    }
                }
                let Some((h, i)) = best.filter(|b| b.0 > 0) else {
                    continue;
                };
                entries.push(((star, i), settling::scout_weight(c, h)));
            }
            let Some((star, i)) = crate::ground::weighted_pick(&entries, floor, rng) else {
                break;
            };
            let target = StarId(star as u32);
            let yard = from_yards.to(star);
            let Some(i) = i else {
                let Some((source, path)) = yard else { break };
                let made = AS.iter().copied().find(|&m| {
                    crate::fleet::form_task_force(
                        &rules.task_forces,
                        state.past.ship_order(),
                        &mut fleets,
                        empire,
                        &e.designs,
                        source,
                        m,
                        0,
                        0,
                        None,
                    )
                    .is_some()
                });
                let Some(mission) = made else {
                    new = false;
                    continue;
                };
                out.push(Command::FormTaskForceFor {
                    star: source,
                    mission,
                    size: 0,
                    kind: crate::fleet::duty::EXPLORE,
                    target,
                    against: None,
                    route: path,
                });
                targets.retain(|&s| s != star);
                free -= 1;
                continue;
            };
            left.retain(|&x| x != i);
            free -= 1;
            let tf = idle[i];
            // Stars on each way, both ends counted; none without a way.
            let home = yard.map_or(0, |(_, p)| p.len() + 1);
            let path = from_scout[i].to(star).map(|(_, p)| p);
            let Some(path) = path.filter(|p| p.len() < home + 1) else {
                out.push(Command::DisbandTaskForce { task_force: tf.id });
                continue;
            };
            targets.retain(|&s| s != star);
            out.push(Command::SetDuty {
                task_force: tf.id,
                kind: crate::fleet::duty::EXPLORE,
                target,
                against: None,
            });
            out.push(Command::AddWaypoint {
                task_force: tf.id,
                star: None,
            });
            for s in path {
                out.push(Command::AddWaypoint {
                    task_force: tf.id,
                    star: Some(s),
                });
            }
        }
    }
    for i in left {
        out.push(Command::DisbandTaskForce {
            task_force: idle[i].id,
        });
    }
}

/// Which of the ships [`settle`] sends: those already at a star with a
/// target (its first steps), the free colony ships it makes task forces
/// of, or all.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Settle {
    All,
    There,
    New,
}

/// The military's settlers (`0x626900`, its slot 9). First those for the
/// planets on the empire's own lists ([`crate::targets`]): system ships
/// and idle task forces at a listed planet's star, colony (`0x626ad0`)
/// then outpost (`0x626fa0`), and new task forces (`0x6274c0`,
/// `0x627e30`), for a person whatever the Colonization policy says. With
/// `auto`, also the military's own choice ([`settle`]), its system ships
/// before the new task forces and its new colony task forces after the
/// listed ones. The original carries each order out at once, so the next
/// step sees it.
///
/// With both lists empty nothing is drawn for them.
fn send_settlers(
    state: &GameState,
    empire: EmpireId,
    auto: bool,
    rng: &mut GameRng,
    out: &mut Vec<Command>,
) {
    use crate::targets::List;
    let listed = state
        .empire(empire)
        .is_some_and(|e| !e.colony_targets.is_empty() || !e.outpost_targets.is_empty());
    if !listed || empire == crate::empire::NEW_ORIONS {
        if auto {
            settle(state, empire, Settle::All, rng, out);
        }
        return;
    }
    let Some(mut worth) = Worth::new(state, empire) else {
        return;
    };
    let mut next = state.advised();
    let own = |next: &mut GameState, part, rng: &mut GameRng, out: &mut Vec<Command>| {
        let from = out.len();
        if auto {
            settle(next, empire, part, rng, out);
        }
        for c in &out[from..] {
            let _ = next.apply(crate::Issuer::Empire(empire), c);
        }
    };
    settle_listed_there(&mut next, &mut worth, List::Colony, rng, out);
    settle_listed_there(&mut next, &mut worth, List::Outpost, rng, out);
    own(&mut next, Settle::There, rng, out);
    settle_listed_new(&mut next, &mut worth, List::Colony, rng, out);
    own(&mut next, Settle::New, rng, out);
    settle_listed_new(&mut next, &mut worth, List::Outpost, rng, out);
}

/// `0x626ad0` and `0x626fa0`: at each star with a listed planet that wants
/// ships, in the list's order and each star once, the empire's system
/// ships there with the right pods and no target, from the last, then its
/// task forces there with no mission and the right pods, from the last,
/// each draw one of the star's listed planets until none wants more.
///
/// A task force with stars still to go to is left alone: what the original
/// does with one is not traced.
fn settle_listed_there(
    next: &mut GameState,
    worth: &mut Worth<'_>,
    list: crate::targets::List,
    rng: &mut GameRng,
    out: &mut Vec<Command>,
) {
    let empire = worth.empire;
    // In 1.3 one that got away from a battle is not asked: it takes no order.
    let asks_all = !next.counts_settlers();
    let mut seen = Vec::new();
    for i in 0..listed(next, empire, list).len() {
        let t = listed(next, empire, list)[i];
        if !list.wants(&t) || seen.contains(&t.star) {
            continue;
        }
        seen.push(t.star);
        let Some(e) = next.empire(empire) else { return };
        let ships = crate::fleet::free_system_ships(&next.fleets, empire, &e.designs, t.star, list);
        for ship in ships.into_iter().rev() {
            worth.ask_for(aboard(next, ship));
            let Some((_, orbit)) = draw_listed(next, worth, list, |s| s == t.star, rng) else {
                break;
            };
            let c = Command::SettleInSystem {
                ship,
                orbit: Some(orbit),
            };
            if next.apply(crate::Issuer::Empire(empire), &c).is_ok() {
                out.push(c);
            }
        }
        let idle: Vec<_> = next
            .fleets
            .task_forces
            .iter()
            .filter(|tf| tf.owner == empire && tf.active() && tf.star == t.star)
            .filter(|tf| tf.colonize.is_none() && tf.duty.is_none())
            .filter(|tf| tf.travel.is_none() && tf.route.is_empty())
            .filter(|tf| asks_all || !tf.blocked)
            .filter(|tf| {
                let (colony, outpost) = next.pods_aboard(tf);
                match list {
                    crate::targets::List::Colony => colony > 0,
                    crate::targets::List::Outpost => outpost > 0,
                }
            })
            .map(|tf| tf.id)
            .collect();
        for task_force in idle.into_iter().rev() {
            let force = next.fleets.task_forces.iter().find(|t| t.id == task_force);
            worth.ask_for(force.and_then(|tf| settlers_aboard(next, tf)));
            let Some((star, orbit)) = draw_listed(next, worth, list, |s| s == t.star, rng) else {
                break;
            };
            let c = Command::Colonize {
                task_force,
                star,
                orbit,
            };
            if next.apply(crate::Issuer::Empire(empire), &c).is_ok() {
                out.push(c);
            }
        }
    }
}

/// `0x6274c0` and `0x627e30`: while a listed planet the empire can reach
/// wants ships, each free starship with the right pods becomes a task force
/// of the smallest size (mission 6 or 7) where the way there starts, of the
/// systems the empire gathers its fleets at, and goes at once.
///
/// The original counts the colony targets that want ships before it starts
/// and takes one off when a ship covers its planet, by the fraction rather
/// than the byte it keeps, which may have wrapped.
fn settle_listed_new(
    next: &mut GameState,
    worth: &mut Worth<'_>,
    list: crate::targets::List,
    rng: &mut GameRng,
    out: &mut Vec<Command>,
) {
    let empire = worth.empire;
    let entries = listed(next, empire, list).iter();
    let mut wanted = entries.filter(|t| list.wants(t)).count();
    let ships = free_settlers(next, empire, list);
    if wanted == 0 || ships.is_empty() {
        return;
    }
    let gathers = crate::military_ai::gathering_systems(next, empire);
    let ways = crate::settling::Ways::from(&worth.map(), empire, &gathers);
    for ship in ships {
        if wanted == 0 {
            break;
        }
        worth.ask_for(aboard(next, ship));
        let near = |s: moo3_core::StarId| ways.to(s.0 as usize).is_some();
        let Some(target) = draw_listed(next, worth, list, near, rng) else {
            break;
        };
        let Some((from, route)) = ways.to(target.0 .0 as usize) else {
            break;
        };
        let had = listed(next, empire, list)
            .iter()
            .find(|t| t.at() == target)
            .map_or(0, |t| i64::from(t.sent));
        let pods = next.fleets.ships.get(ship.0 as usize);
        let pods = pods.and_then(|s| {
            let designs = &next.empire(empire)?.designs;
            designs.get(usize::from(s.design)).map(|d| list.pods(d))
        });
        let share = next.colony_share(empire, target, pods.unwrap_or(0));
        let c = Command::FormColonyTaskForce {
            ship,
            star: Some(from),
            target: Some(target),
            route,
        };
        if next.apply(crate::Issuer::Empire(empire), &c).is_err() {
            break;
        }
        out.push(c);
        if list == crate::targets::List::Outpost
            || Fixed::from_int(had).div_int(100) + share >= Fixed::ONE
        {
            wanted -= 1;
        }
    }
}

/// The people aboard a ship, when not its owner's own.
fn aboard(state: &GameState, ship: moo3_core::ShipId) -> Option<crate::system::People> {
    let ships = &state.fleets.ships;
    ships.get(ship.0 as usize).and_then(|s| s.people)
}

/// The people aboard a task force's first colony or outpost ship, when not
/// its owner's own.
fn settlers_aboard(
    state: &GameState,
    tf: &crate::fleet::TaskForce,
) -> Option<crate::system::People> {
    let designs = &state.empire(tf.owner)?.designs;
    let rings = [&tf.rings.core, &tf.rings.escorts, &tf.rings.pickets];
    rings
        .into_iter()
        .flatten()
        .filter_map(|id| state.fleets.ships.get(id.0 as usize))
        .filter(|s| !s.gone)
        .find(|s| {
            designs
                .get(usize::from(s.design))
                .is_some_and(|d| d.colony_pods > 0 || d.outpost_pods > 0)
        })?
        .people
}

/// An empire's colony targets or its outpost targets.
fn listed(
    state: &GameState,
    empire: EmpireId,
    list: crate::targets::List,
) -> &[crate::targets::Target] {
    state.empire(empire).map_or(&[], |e| match list {
        crate::targets::List::Colony => &e.colony_targets,
        crate::targets::List::Outpost => &e.outpost_targets,
    })
}

/// Draw a listed planet that still wants ships, at a star `at` allows, by
/// its worth (`0x625a70`, `0x626210`): from those in systems where the
/// empire has no planet while there are any, else from the others. A planet
/// with an owner is worth nothing, nor is one with the empire's own outpost
/// to an outpost ship.
fn draw_listed(
    state: &GameState,
    worth: &mut Worth<'_>,
    list: crate::targets::List,
    at: impl Fn(moo3_core::StarId) -> bool,
    rng: &mut GameRng,
) -> Option<(moo3_core::StarId, u8)> {
    let empire = worth.empire;
    let (mut new, mut own) = (Vec::new(), Vec::new());
    for t in listed(state, empire, list) {
        if !list.wants(t) || !at(t.star) {
            continue;
        }
        let system = state.galaxy.systems.get(t.star.0 as usize);
        let Some(system) = system.and_then(Option::as_ref) else {
            continue;
        };
        let Some(p) = system.planets.iter().find(|p| p.orbit == t.orbit) else {
            continue;
        };
        if list == crate::targets::List::Outpost && p.outpost_of() == Some(empire) {
            continue;
        }
        let value = worth.of(t.star, p, true);
        if value > 0 {
            let settled = system.planets.iter().any(|p| p.owner == Some(empire));
            let entries = if settled { &mut own } else { &mut new };
            entries.push((t.at(), value));
        }
    }
    let entries = if new.is_empty() { own } else { new };
    crate::settling::draw(&entries, rng)
}

/// The empire's free starships with the pods `list` wants (the empire's
/// `+0x3ac` list), New Orions aside. Ships of an obsolete design still
/// count: a redesign only stops new ones being built. A ship with both
/// kinds of pods counts as a colony ship. The fastest come first, as the
/// builder that takes them has them ([`crate::fleet::ShipOrder`]).
fn free_settlers(
    state: &GameState,
    empire: EmpireId,
    list: crate::targets::List,
) -> Vec<moo3_core::ShipId> {
    let Some(e) = state.empire(empire).filter(|e| e.id.0 != 0) else {
        return Vec::new();
    };
    let ships = state.fleets.ships.iter();
    let mut free: Vec<_> = ships
        .filter(|s| s.owner == empire && !s.gone && s.task_force.is_none() && s.regroup == 0)
        .filter(|s| {
            e.designs.get(usize::from(s.design)).is_some_and(|d| {
                !d.deleted
                    && list.pods(d) > 0
                    && (list == crate::targets::List::Colony || d.colony_pods == 0)
                    && d.kind == crate::fleet::HullKind::Star
            })
        })
        .map(|s| s.id)
        .collect();
    let order = state.past.ship_order();
    order.sort(&e.designs, &state.fleets.ships, &mut free);
    free
}

/// What planets are worth to an empire's settlers (planet slot `0x264`,
/// `0x6a81e0`).
struct Worth<'a> {
    state: &'a GameState,
    empire: EmpireId,
    /// A person's ministry: a planet is worth its base value to it.
    person: bool,
    rules: &'a crate::RaceRules,
    info: crate::homeworld::RaceInfo<'a>,
    mods: crate::modifiers::Modifiers,
    /// The people aboard the ship that asks, when not the empire's own
    /// ([`Worth::ask_for`]): `info` and `mods` are theirs.
    aboard: Option<crate::system::People>,
    terraform: i64,
    links: crate::settling::Links,
    present: crate::settling::Present,
    /// By star, whether it lies inside the empire; `None` by the older rule.
    inside: Option<Vec<bool>>,
    /// The star reports made so far.
    reports: Vec<Option<crate::settling::Report>>,
}

impl<'a> Worth<'a> {
    fn new(state: &'a GameState, empire: EmpireId) -> Option<Self> {
        let rules = state.races.as_deref()?;
        let e = state.empire(empire)?;
        let info = rules.race_for(e.id, e.race)?;
        let mods = info.modifiers(&e.effects());
        let terraform_tag = crate::modifiers::Tag::new("TFormRin");
        let terraform = mods
            .level(terraform_tag)
            .unwrap_or_else(|| mods.add(terraform_tag))
            .trunc();
        Some(Self {
            state,
            empire,
            person: e.controller == crate::Controller::Human,
            rules,
            info,
            mods,
            aboard: None,
            terraform,
            links: crate::settling::links(&state.galaxy, &state.travel_costs()),
            present: crate::settling::present(&state.galaxy.systems),
            inside: (!state.past.known_is_inside).then(|| {
                let stars = 0..state.galaxy.systems.len();
                let at = |s| moo3_core::StarId(s as u32);
                stars
                    .map(|s| crate::frontier::inside(&state.galaxy, &state.fog, empire, at(s)))
                    .collect()
            }),
            reports: vec![None; state.galaxy.systems.len()],
        })
    }

    /// Weigh planets for `people`, those aboard a ship
    /// ([`crate::fleet::Ship::people`]), from now on: `None` for the empire's
    /// own. What a planet holds and grows, its climate class and which of its
    /// regions are free go by them (`0x4622c0` reads them off the ship for
    /// `0x6248f0` and `0x625a70`); terraforming goes by the empire.
    fn ask_for(&mut self, people: Option<crate::system::People>) {
        let Some(e) = self.state.empire(self.empire) else {
            return;
        };
        if people == self.aboard || self.state.past.settlers_unasked {
            return;
        }
        let own = self.rules.race_for(e.id, e.race);
        let info = match people {
            Some(p) => self.rules.people(p).or(own),
            None => own,
        };
        if let Some(info) = info {
            self.mods = info.modifiers(&e.effects());
            self.info = info;
            self.aboard = people;
        }
    }

    fn map(&self) -> crate::settling::Map<'_> {
        crate::settling::Map {
            systems: &self.state.galaxy.systems,
            links: &self.links,
            fog: &self.state.fog,
            diplomacy: &self.state.diplomacy,
            home: self.state.empire(self.empire).and_then(|e| e.home),
            inside: self.inside.as_deref(),
            unexplored: if self.state.counts_settlers() {
                crate::settling::Unexplored::ByOwner
            } else if self.state.past.unexplored_uncounted {
                crate::settling::Unexplored::Never
            } else {
                crate::settling::Unexplored::ByPlace
            },
        }
    }

    /// The worth of `p` at `star`, for the military's own list (mode 0) or
    /// the empire's (`listed`, mode 1); 0 for one no ship may go to.
    fn of(&mut self, star: moo3_core::StarId, p: &crate::system::Planet, listed: bool) -> i64 {
        use crate::settling;
        if p.owner.is_some()
            || p.body.regions.is_empty()
            || crate::fog::scan(p, self.empire) < crate::fog::Scan::Surface
        {
            return 0;
        }
        let star = star.0 as usize;
        let report = match self.reports[star] {
            Some(r) => r,
            None => {
                let r = self.map().report(&self.present, self.empire, star);
                self.reports[star] = Some(r);
                r
            }
        };
        let f = if listed {
            settling::listed_situation(&report)
        } else {
            settling::situation(&report)
        };
        if f == Fixed::ZERO && !self.person {
            return 0;
        }
        let own = Some(crate::migration::people_of(&self.info));
        // Where the empire's own people live no others may settle.
        let shut = |r: &crate::system::Region| {
            r.population > Fixed::ZERO && r.people.is_none() || !settling::free(r, self.empire, own)
        };
        if self.aboard.is_some() && p.body.regions.iter().all(shut) {
            return 0;
        }
        let Some(peopled) = settling::peopled(p, self.empire, own) else {
            return 0;
        };
        let f = f * Fixed::from_int(peopled);
        let (regions, gravity) =
            crate::homeworld::colony_regions(self.rules, &self.info, &self.mods, p);
        let base = settling::base_value(&regions, gravity, &self.rules.population.growth_rate);
        if self.person {
            return settling::listed_value(base, Fixed::ONE);
        }
        if listed {
            return settling::listed_value(base, f);
        }
        let class = i64::from(crate::population::climate_class(
            &self.rules.population,
            &p.body,
            self.info.habitability,
        ));
        settling::target_value(base, class, self.terraform, f)
    }
}

/// The military ministry's colony ships (`0x6274c0`; see
/// [`crate::settling`]): each idle task force carrying colony pods, in id
/// order, draws an unowned planet the empire has scanned, weighted by its
/// worth to the people aboard ([`Worth::ask_for`]), and is routed there to settle it. A planet
/// drawn this turn, or already some task force's target, is not drawn
/// again, nor is one it sent a system colony ship to that nobody has owned since
/// ([`crate::Empire::settling`]), nor one on the empire's own list of
/// colony targets (`0x625240`). Then each free colony ship becomes a new task force, sent the
/// same way.
fn settle(
    state: &GameState,
    empire: EmpireId,
    part: Settle,
    rng: &mut GameRng,
    out: &mut Vec<Command>,
) {
    use crate::settling;
    use moo3_core::StarId;
    let Some(e) = state.empire(empire) else {
        return;
    };
    let owned = |star: StarId, orbit: u8| {
        state.galaxy.systems[star.0 as usize]
            .as_ref()
            .and_then(|s| s.planets.iter().find(|p| p.orbit == orbit))
            .map_or(true, |p| p.owner.is_some())
    };
    let pods = |tf: &crate::fleet::TaskForce| {
        tf.rings
            .core
            .iter()
            .chain(&tf.rings.escorts)
            .chain(&tf.rings.pickets)
            .filter_map(|id| state.fleets.ships.get(id.0 as usize))
            .filter(|s| !s.gone)
            .filter_map(|s| e.designs.get(usize::from(s.design)))
            .any(|d| d.colony_pods > 0)
    };
    let mut taken = e.settling.clone();
    taken.extend(e.colony_targets.iter().map(|t| t.at()));
    let mut idle = Vec::new();
    // Those standing at the star they were to settle, or short of it.
    let (mut there, mut short) = (Vec::new(), Vec::new());
    for tf in &state.fleets.task_forces {
        if tf.owner != empire || !tf.active() {
            continue;
        }
        match tf.colonize {
            Some(t) => {
                if !owned(t.0, t.1) {
                    taken.push(t);
                }
                if tf.travel.is_none() && tf.star == t.0 {
                    there.push((tf, t));
                } else if tf.travel.is_none() && tf.route.is_empty() {
                    short.push((tf, t));
                }
            }
            None => {
                if tf.travel.is_none() && tf.route.is_empty() && pods(tf) {
                    idle.push(tf);
                }
            }
        }
    }
    if part == Settle::New {
        idle.clear();
        there.clear();
        short.clear();
    }
    // Free colony ships (`0x6274c0`).
    let free = match part {
        Settle::There => Vec::new(),
        _ => free_settlers(state, empire, crate::targets::List::Colony),
    };
    // Its system colony ships not sent anywhere yet, by star (`0x6272e0`).
    let local = match part {
        Settle::New => Vec::new(),
        _ => crate::fleet::system_settlers_by_star(&state.fleets, empire, &e.designs),
    };
    let person = e.controller == crate::Controller::Human;
    // The sector admirals' part (`0x65b200`). One that has failed twice is
    // disbanded, and so is one with no colony ship left, unless it is a
    // person's.
    there.retain(|(tf, _)| {
        let keep = tf.landings < 2 && (person || pods(tf));
        if !keep {
            out.push(Command::DisbandTaskForce { task_force: tf.id });
        }
        keep && tf.landings > 0 && pods(tf)
    });
    let nothing = there.is_empty() && short.is_empty();
    if nothing && idle.is_empty() && free.is_empty() && local.is_empty() {
        return;
    }
    let Some(mut worth) = Worth::new(state, empire) else {
        return;
    };
    let views: Vec<_> = state
        .empires
        .iter()
        .map(|e| crate::colonize::EmpireView {
            race: e.race,
            designs: &e.designs,
            settles: false,
        })
        .collect();
    // Every candidate, by star then orbit, with its worth to a ship's people.
    // A system with another empire's colony and system ships has none, unless
    // they are full allies.
    let guards = crate::colonize::guards_by_star(&state.fleets, &views);
    let systems = state.galaxy.systems.iter().enumerate();
    let systems: Vec<_> = systems
        .filter_map(|(star, s)| Some((StarId(star as u32), s.as_ref()?)))
        .filter(|(star, s)| !crate::colonize::closed(&guards, s, &state.diplomacy, (*star, empire)))
        .collect();
    let ships = local.iter().flat_map(|(_, ships)| ships).chain(&free);
    let ships = ships.map(|&ship| aboard(state, ship));
    let mut crews = Vec::new();
    for crew in idle
        .iter()
        .map(|tf| settlers_aboard(state, tf))
        .chain(ships)
    {
        if !crews.contains(&crew) {
            crews.push(crew);
        }
    }
    let candidates: Vec<_> = crews
        .into_iter()
        .map(|crew| {
            worth.ask_for(crew);
            let mut list = Vec::new();
            for &(star, system) in &systems {
                for p in &system.planets {
                    let value = worth.of(star, p, false);
                    if value > 0 {
                        list.push(((star, p.orbit), value));
                    }
                }
            }
            (crew, list)
        })
        .collect();
    let candidates = |crew| {
        let of = candidates.iter().find(|(c, _)| *c == crew);
        of.map_or(&[][..], |(_, list)| list.as_slice())
    };
    // One that has failed once draws another planet of its star, or is
    // disbanded when there is none. One short of its star goes on.
    for (tf, target) in there {
        worth.ask_for(settlers_aboard(state, tf));
        let mut open = Vec::new();
        let system = state.galaxy.systems[target.0 .0 as usize].as_ref();
        for p in system.iter().flat_map(|s| &s.planets) {
            if p.orbit == target.1 {
                continue;
            }
            let value = worth.of(target.0, p, true);
            if value > 0 {
                open.push(((target.0, p.orbit), value));
            }
        }
        let Some((star, orbit)) = settling::draw(&open, rng) else {
            out.push(Command::DisbandTaskForce { task_force: tf.id });
            continue;
        };
        taken.push((star, orbit));
        out.push(Command::Colonize {
            task_force: tf.id,
            star,
            orbit,
        });
    }
    let map = worth.map();
    for (tf, (star, _)) in short {
        let path = settling::route(&map, empire, tf.star.0 as usize, star.0 as usize);
        for s in path.unwrap_or_default() {
            out.push(Command::AddWaypoint {
                task_force: tf.id,
                star: Some(s),
            });
        }
    }
    // System colony ships: each, from the last, draws one of the open planets of
    // its own system (`0x6248f0` for one star).
    for (star, ships) in local {
        for &ship in ships.iter().rev() {
            let here: Vec<_> = candidates(aboard(state, ship))
                .iter()
                .filter(|(t, _)| t.0 == star && !taken.contains(t))
                .copied()
                .collect();
            let Some(target) = settling::draw(&here, rng) else {
                break;
            };
            taken.push(target);
            out.push(Command::SettleInSystem {
                ship,
                orbit: Some(target.1),
            });
        }
    }
    for tf in idle {
        let from = tf.star.0 as usize;
        let open: Vec<_> = candidates(settlers_aboard(state, tf))
            .iter()
            .filter(|(t, _)| !taken.contains(t))
            .filter(|((s, _), _)| settling::route(&map, empire, from, s.0 as usize).is_some())
            .copied()
            .collect();
        let Some((star, orbit)) = settling::draw(&open, rng) else {
            continue;
        };
        taken.push((star, orbit));
        let path = settling::route(&map, empire, from, star.0 as usize).unwrap_or_default();
        out.push(Command::AddWaypoint {
            task_force: tf.id,
            star: None,
        });
        for s in path {
            out.push(Command::AddWaypoint {
                task_force: tf.id,
                star: Some(s),
            });
        }
        out.push(Command::Colonize {
            task_force: tf.id,
            star,
            orbit,
        });
    }
    // Each free colony ship, while a planet it can reach is open, becomes a
    // colony task force (mission 6, the smallest size) at the system the
    // way starts from, of those the empire gathers its fleets at, and goes
    // at once.
    if free.is_empty() {
        return;
    }
    let gathers = crate::military_ai::gathering_systems(state, empire);
    let ways = settling::Ways::from(&map, empire, &gathers);
    for ship in free {
        let open: Vec<_> = candidates(aboard(state, ship))
            .iter()
            .filter(|(t, _)| !taken.contains(t) && ways.to(t.0 .0 as usize).is_some())
            .copied()
            .collect();
        let Some(target) = settling::draw(&open, rng) else {
            break;
        };
        let Some((from, route)) = ways.to(target.0 .0 as usize) else {
            break;
        };
        taken.push(target);
        out.push(Command::FormColonyTaskForce {
            ship,
            star: Some(from),
            target: Some(target),
            route,
        });
    }
}

/// A planet's food and minerals as its governor counts them.
fn supplies(l: &crate::economy::Ledger) -> (governor::Supply, governor::Supply) {
    (
        governor::Supply {
            eaten: l.bio_food_needed,
            industry: l.industry_bio_wanted,
            produced: l.bio,
            balance: l.bio_balance,
        },
        governor::Supply {
            eaten: l.mineral_food_needed,
            industry: l.industry_minerals_wanted,
            produced: l.minerals,
            balance: l.mineral_balance,
        },
    )
}

/// The governor marks a farm, then a mine, it can do without
/// ([`governor::scrap`]) with order 2.
fn scrap_areas(
    rules: &crate::homeworld::RaceRules,
    e: &crate::empire::Empire,
    star: moo3_core::StarId,
    planet: &crate::system::Planet,
    estimate: bool,
    rng: &mut GameRng,
    out: &mut Vec<Command>,
) {
    let (food, minerals) = supplies(&planet.economy);
    // Most planets have nothing to spare; their areas are not worked out.
    let spare = |s: &governor::Supply, amount| s.balance > rules.planet_ai.get(amount);
    if !spare(&food, "ScrpFAmt") && !spare(&minerals, "ScrpMAmt") {
        return;
    }
    let areas = crate::homeworld::food_and_mineral_areas(rules, e, planet, estimate);
    for kind in [AreaKind::Farm, AreaKind::Mine] {
        let pick = governor::scrap(&rules.planet_ai, kind, &food, &minerals, &areas, rng);
        let Some((region, slot)) = pick else { continue };
        let (Ok(region), Ok(slot)) = (u8::try_from(region), u8::try_from(slot)) else {
            continue;
        };
        out.push(Command::MarkArea {
            star,
            orbit: planet.orbit,
            region,
            slot,
            on: true,
        });
    }
}

/// Each planet's governor (AI planet slot 18, `0x64f4a0`; see
/// [`crate::governor`]), for economy areas: one area at most per planet
/// and turn, ordered into the improvement queue at the place it earns.
/// Planets go by star, then orbit. The original draws from the game's
/// stream; here the empire's AI stream.
///
/// A `computer` also chooses its migration targets here
/// ([`migration_mark`]); a person sets their own.
///
/// Returns what the planets ask research for, planet by planet: better
/// research when they put more money into it than its capacity, then what
/// their governors want and cannot build ([`crate::research_requests`]).
fn planets(
    state: &GameState,
    empire: EmpireId,
    computer: bool,
    rng: &mut GameRng,
    out: &mut Vec<Command>,
) -> Vec<ResearchRequest> {
    let mut asks = Vec::new();
    let Some(rules) = state.races.as_deref() else {
        return asks;
    };
    let Some(e) = state.empire(empire) else {
        return asks;
    };
    let Some(info) = rules.race_for(e.id, e.race) else {
        return asks;
    };
    let effects = e.effects();
    let capital = e.home.zip(e.capital).filter(|&(home, orbit)| {
        state
            .galaxy
            .systems
            .get(home.0 as usize)
            .and_then(Option::as_ref)
            .and_then(|s| s.planets.iter().find(|p| p.orbit == orbit))
            .is_some_and(|p| p.owner == Some(empire))
    });
    // The buildings the empire knows for each of the governor's queues,
    // in map order: the same for every planet, so found once.
    let known = e.tech.known_ids(&rules.research);
    let offers = |queue: Queue| -> Vec<&crate::projects::AppRule> {
        rules
            .research
            .applications
            .iter()
            .filter(|a| crate::planet_buildings::queue_of(a) == Some(queue))
            .filter(|a| known.contains(a.id.as_str()))
            .collect()
    };
    let (improvements, planetary) = (offers(Queue::Improvements), offers(Queue::Planetary));
    // Every planet's goals start at the same figures, and look at how far
    // the empire uses its research capacity.
    let start = governor::Goals::start(&rules.research.priorities, e.war_footing);
    let capacity = state
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|s| &s.planets)
        .filter(|p| p.owner == Some(empire))
        .fold(Fixed::ZERO, |a, p| a + p.economy.research)
        .trunc();
    let over = info
        .modifiers(&effects)
        .add(crate::modifiers::Tag::new("OverRsch"));
    let research_use = governor::research_use(e.research, capacity, over);
    let values = crate::planet_value::Valuer::new(state);
    // A person's kept orders as this turn finds them.
    let mut kept = e.kept_orders.clone();
    if state.past.before_kept_orders {
        crate::government::age_kept_orders(&mut kept);
    }
    for (star, system) in state.galaxy.systems.iter().enumerate() {
        let Some(system) = system else {
            continue;
        };
        let main =
            main_planet(e, star, system).and_then(|o| system.planets.iter().find(|p| p.orbit == o));
        for planet in system.planets.iter().filter(|p| p.owner == Some(empire)) {
            let mut mods = info.modifiers(&effects);
            mods.0.extend_from_slice(&planet.event_effects);
            mods.0.extend(crate::specials::planet_effects(planet));
            for &b in &planet.buildings {
                mods.0
                    .extend_from_slice(crate::planet_buildings::values(&rules.research, b));
            }
            let military = system
                .planets
                .iter()
                .filter(|p| p.owner == Some(empire) && p.orbit != planet.orbit)
                .flat_map(|p| p.body.regions.iter().flat_map(|r| general(&r.areas)))
                .filter(|&k| k == AreaKind::Military)
                .count();
            let star = moo3_core::StarId(star as u32);
            // How far it is from the capital, in whole parsecs, comes off
            // what it asks research for.
            let distance = capital
                .and_then(|(home, _)| crate::travel::distance(&state.galaxy, home, star))
                .map_or(1, Fixed::trunc);
            let seats = seat_facts(planet, main, capital, star);
            // The improvement queue, then the planetary queue and the
            // spending split only while the viceroy is on (planet slot
            // 241, `+0x178`, set from the start; order 72 clears it).
            let viceroy = !planet.viceroy_off;
            // The governor's priorities of each queue's first items:
            // military, planetary, improvements. The military queue is not
            // the governor's, so its stay 0.
            let mut weights = [[0i64; 3]; 3];
            // The planet with this turn's new items in its queues: the
            // original queues them at once, before the split.
            let mut filled = planet.clone();
            // It sees the areas destroyed since the planet's last turn as
            // still there: they are cleared away only as the next begins.
            let seen = crate::planet_buildings::with_ruins(planet);
            // Where areas would go and who works, the same for both
            // queues.
            let sites = crate::homeworld::area_sites(
                rules,
                &info,
                &mods,
                &seen,
                crate::homeworld::SiteRules::of(&state.past),
            );
            let (population, jobs, _) =
                crate::economy::planet_staffing(&rules.dea, &rules.research, &seen);
            if computer && rules.migration.is_some() {
                let crowd = crate::migration::crowding(rules, planet, (&info, &effects), false);
                let on = crate::migration::targeted(planet, empire);
                if let Some(want) = migration_mark(&crowd, on, population, jobs) {
                    out.push(Command::SetMigrationTarget {
                        star,
                        orbit: planet.orbit,
                        on: want,
                    });
                }
            }
            let mut plan_goals = start.clone();
            e.plans.add_goals(
                &rules.development_plans,
                planet.standing.classes,
                &mut plan_goals,
            );
            let queues = if viceroy {
                &[Queue::Improvements, Queue::Planetary][..]
            } else {
                &[Queue::Improvements][..]
            };
            let defence = i64::from(values.value(star.0 as usize, planet).defence);
            if viceroy && !system.blockaded.contains(&empire) {
                scrap_areas(
                    rules,
                    e,
                    star,
                    planet,
                    state.past.scraps_by_estimate,
                    rng,
                    out,
                );
            }
            let general_facts = (research_use, defence, e.zoning);
            let goals = governor_goals(
                rules,
                plan_goals,
                (&sites, population, jobs),
                general_facts,
                &mods,
                &seen,
                military,
                &seats,
                rng,
            );
            // How many things the two queues could take serve each goal.
            let mut serving = std::collections::BTreeMap::new();
            for &queue in queues {
                let row = if queue == Queue::Planetary { 1 } else { 2 };
                let pick = governor_pick(
                    rules,
                    &goals,
                    &sites,
                    &mods,
                    &seen,
                    &seats,
                    if queue == Queue::Planetary {
                        &planetary
                    } else {
                        &improvements
                    },
                    queue,
                    rng,
                    (&mut weights[row], &mut serving),
                );
                let Some(Pick {
                    item,
                    at,
                    replaces,
                    priority,
                }) = pick
                else {
                    continue;
                };
                let (new, command) = match item {
                    governor::Item::Area(kind) => {
                        // Its place and region are settled as it is
                        // queued (`0x64b5e0`); with none, nothing is
                        // queued this turn.
                        if crate::zoning::queue_area(&mut filled, kind, &sites, &rules.placement)
                            .is_none()
                        {
                            continue;
                        }
                        let race = info.modifiers(&effects);
                        let tag = crate::modifiers::Tag::new("mBuildAU");
                        let new = crate::improvements::area_order(
                            &rules.dea.base_cost,
                            kind,
                            race.add(tag),
                            race.mul(tag),
                        );
                        let command = Command::BuildArea {
                            star,
                            orbit: planet.orbit,
                            kind: kind.code(),
                            at,
                        };
                        (new, command)
                    }
                    governor::Item::Building(tech) => {
                        let Ok((new, _)) = state.building_item(empire, star, planet.orbit, tech)
                        else {
                            continue;
                        };
                        let command = Command::BuildBuilding {
                            star,
                            orbit: planet.orbit,
                            tech,
                            at,
                        };
                        (new, command)
                    }
                };
                let items = if queue == Queue::Planetary {
                    &mut filled.planet_queue
                } else {
                    &mut filled.improvement_queue
                };
                let place = usize::from(at).min(items.len());
                if replaces && place < items.len() {
                    items.remove(place);
                    out.push(Command::RemoveBuild {
                        star,
                        orbit: planet.orbit,
                        queue: row as u8,
                        at,
                    });
                }
                items.insert(place, new);
                governor::push_weight(&mut weights[row], place, priority);
                out.push(command);
            }
            let wants = |asks: &mut Vec<ResearchRequest>| {
                let list: Vec<_> = goals
                    .iter()
                    .map(|(t, p)| (t, p, serving.get(&t).copied().unwrap_or(0)))
                    .collect();
                asks.extend(crate::research_requests::governor_asks(&list, distance));
            };
            if !viceroy {
                wants(&mut asks);
                continue;
            }
            // Then the spending split (`0x64c910`).
            let split = spending_split(
                rules,
                &info,
                &mods,
                &filled,
                (e.war_footing, e.spending_policy, &state.past),
                &weights,
                crate::government::kept_shares(&kept, star, planet.orbit),
            );
            asks.extend(crate::research_requests::capacity_asks(
                split.research,
                split.capacity,
                distance,
            ));
            wants(&mut asks);
            for (k, &share) in split.shares.iter().enumerate() {
                let share = u16::try_from(share.clamp(0, 1000)).unwrap_or(0);
                if planet.budget.shares[k] != share {
                    out.push(Command::SetSpendingShare {
                        star,
                        orbit: planet.orbit,
                        category: k as u8,
                        share,
                    });
                }
            }
            if split.ask > 0 {
                out.push(Command::AskMoney {
                    star,
                    orbit: planet.orbit,
                    amount: u32::try_from(split.ask).unwrap_or(u32::MAX),
                });
            }
        }
    }
    asks
}

/// What a viceroy wants to spend on the next step of terraforming: its cost
/// for the people with the most there (planet slot `0x2a8`), rounded up
/// (`0x6f3bb0`), at most what finishing costs. With `for_owner` (an earlier
/// build's rule) for the owner's own people, cut.
fn terraform_want(
    rules: &crate::homeworld::RaceRules,
    info: &crate::homeworld::RaceInfo<'_>,
    mods: &crate::modifiers::Modifiers,
    planet: &crate::system::Planet,
    for_owner: bool,
) -> i64 {
    let mut terraform = crate::homeworld::terraform_of(rules, info, mods, planet);
    if for_owner {
        terraform.species = info.habitability;
    }
    if !terraform.possible(&planet.body) {
        return 0;
    }
    let step = terraform.cost(&planet.body, Fixed::ONE);
    let step = if for_owner {
        step.trunc()
    } else {
        crate::projects::ceil(step)
    };
    let finish = terraform.to_finish(&planet.body).trunc().max(0);
    finish.min(step.max(0))
}

/// A computer planet's spending shares for categories 0 to 5 (see
/// `crate::spending_ai`), from last turn's figures and the queues with
/// this turn's new items in them (but for the military's, which are
/// ordered later).
fn spending_split(
    rules: &crate::homeworld::RaceRules,
    info: &crate::homeworld::RaceInfo<'_>,
    mods: &crate::modifiers::Modifiers,
    planet: &crate::system::Planet,
    (footing, policy, past): (u8, u8, &crate::state::PastRules),
    weights: &[[i64; 3]; 3],
    requests: Vec<crate::spending_ai::Request>,
) -> crate::spending_ai::Split {
    use crate::spending_ai::{QueueItem, SplitInput};
    let level =
        |tag: &str| usize::try_from(mods.add(crate::modifiers::Tag::new(tag)).round()).unwrap_or(0);
    let l = &planet.economy;
    let industry = l.industry.trunc();
    let research = l.research.trunc();
    let build_level = level("OverProd");
    let money = |points: i64| {
        crate::spending::money_for(
            &rules.dea.overdrive_production,
            build_level,
            industry,
            points,
        )
    };
    let left = |q: &[crate::shipyard::BuildItem]| -> Vec<QueueItem> {
        q.iter()
            .take(crate::spending_ai::ITEMS)
            .map(|i| QueueItem {
                left: i.cost - i.progress,
            })
            .collect()
    };
    let (mil, plan, imp) = (
        left(&planet.ship_queue),
        left(&planet.planet_queue),
        left(&planet.improvement_queue),
    );
    let queue_costs = crate::spending_ai::queue_money([&mil, &plan, &imp], weights, money);
    let terraform_want = terraform_want(rules, info, mods, planet, past.terraforms_for_owner);
    let factory_first = industry < 15
        && planet.improvement_queue.first().is_some_and(|i| {
            i.building.is_none()
                && AreaKind::from_code(i64::from(i.design)) == Some(AreaKind::Industry)
        });
    let f = usize::from(footing.min(4));
    let mb = &rules.military_build;
    let mut pollution = planet.budget.pollution;
    pollution.refresh(l, &rules.base_values, mods);
    let budget = crate::spending::to_split(&planet.budget, l.gross_product);
    let asked_building = if past.asked_clean_up_on_top {
        requests
            .iter()
            .filter(|r| (1..=3).contains(&r.category))
            .map(|r| r.amount(budget))
            .sum()
    } else {
        crate::spending::planned_building(
            &rules.dea.overdrive_production,
            build_level,
            planet,
            Some(&crate::spending_ai::asked_shares(&requests, budget)),
            &pollution,
        )
    };
    crate::spending_ai::split_and_ask(&SplitInput {
        budget,
        // An earlier build's rule did not ask about the clean-up.
        cleaned: if past.before_lost_seats {
            i64::MAX
        } else {
            let money = crate::spending::available(&planet.budget, l.gross_product);
            pollution.spendable(money - planet.budget.upkeep[1..5].iter().sum::<i64>())
        },
        // The clean-up the planet starts with comes off twice: in its
        // fixed costs, and as that of the amounts set so far, none yet
        // (`0x64c890`).
        fixed: planet.budget.upkeep.iter().sum::<i64>() + 2 * pollution.cost(0),
        pollution,
        balance: planet.budget.balance,
        income: planet.budget.income,
        granted: planet.budget.granted,
        gross_product: l.gross_product,
        policy,
        military_floor: mb.mil_spending_floor[f],
        military_cap: mb.mil_spending_cap[f],
        military_upkeep: planet.budget.upkeep[crate::spending::MILITARY],
        queue_costs,
        weights: *weights,
        research_capacity: research,
        research_want: crate::spending::money_for(
            &rules.dea.overdrive_research,
            level("OverRsch"),
            research,
            research,
        ),
        terraform_want,
        factory_first,
        requests,
        asked_building,
    })
}

/// The orbit of `empire`'s main planet in the system at `star` (system
/// `+0x1c`), which is also the one its system tax goes to
/// ([`crate::system::collects`]): the first it gained there (`0x6d9d60`),
/// until that is lost or a system seat is finished on another.
pub(crate) fn main_planet(
    empire: &crate::Empire,
    star: usize,
    system: &crate::system::StarSystem,
) -> Option<u8> {
    let at = crate::system::collects(system, empire.id, star as u32, &empire.holdings)?;
    system.planets.get(at).map(|p| p.orbit)
}

/// A computer player's systems make each planet nobody owns where it
/// holds a region a migration target, so that more people follow
/// (`tAISystem` slot 18, `0x65ca10`, before the planets' governors). Only
/// a system where it owns a planet has that AI: in the saves a foothold
/// anywhere else is never marked (plan 9.6).
fn mark_held(state: &GameState, empire: EmpireId, out: &mut Vec<Command>) {
    for (star, system) in state.galaxy.systems.iter().enumerate() {
        let ours = system
            .iter()
            .filter(|s| s.planets.iter().any(|p| p.owner == Some(empire)));
        for p in ours.flat_map(|s| &s.planets) {
            if crate::migration::holds_region(p, empire) && !crate::migration::targeted(p, empire) {
                out.push(Command::SetMigrationTarget {
                    star: moo3_core::StarId(star as u32),
                    orbit: p.orbit,
                    on: true,
                });
            }
        }
    }
}

/// What a computer player orders about one of its planets as a migration
/// target, when that changes anything.
///
/// The planet's governor decides it (`0x644c70`, for a planet with
/// people). Planets nobody owns are [`mark_held`]'s.
fn migration_mark(
    crowd: &crate::migration::Crowding,
    on: bool,
    population: Fixed,
    jobs: Fixed,
) -> Option<bool> {
    if population <= Fixed::ZERO {
        return None;
    }
    crate::migration::governor_target(on, population, jobs, crowd.limit)
}

/// What the seat values read (see `governor::SeatFacts`).
fn seat_facts(
    planet: &crate::system::Planet,
    main: Option<&crate::system::Planet>,
    capital: Option<(moo3_core::StarId, u8)>,
    star: moo3_core::StarId,
) -> governor::SeatFacts {
    use crate::planet_buildings::{has, IMPERIAL_SEAT, SYSTEM_SEAT};
    let people = |p: &crate::system::Planet| {
        p.body
            .regions
            .iter()
            .fold(Fixed::ZERO, |a, r| a + r.population)
    };
    let is_capital = |p: &crate::system::Planet| capital == Some((star, p.orbit));
    let main = main.unwrap_or(planet);
    governor::SeatFacts {
        is_main: main.orbit == planet.orbit,
        is_capital: is_capital(planet),
        in_capital_system: capital.is_some_and(|(s, _)| s == star),
        main_system_seat: has(main, SYSTEM_SEAT),
        main_imperial_seat: has(main, IMPERIAL_SEAT),
        main_is_capital: is_capital(main) || has(main, crate::modifiers::Tag::new("MoblCent")),
        imperial_seat: has(planet, IMPERIAL_SEAT),
        population: people(planet),
        main_population: people(main),
        room: planet
            .body
            .regions
            .iter()
            .any(|r| general(&r.areas).count() < 2),
    }
}

/// A region's areas in its two general slots (region slot `0x80`).
fn general(a: &crate::economy::Areas) -> impl Iterator<Item = AreaKind> + '_ {
    a.0[..2].iter().flatten().copied()
}

/// What a governor adds to a queue.
struct Pick {
    item: governor::Item,
    at: u8,
    /// The item now at `at` makes way for it.
    replaces: bool,
    priority: Fixed,
}

/// A planet's goals for the turn (`0x644c70`), once for both queues.
#[allow(clippy::too_many_arguments)]
fn governor_goals(
    rules: &crate::homeworld::RaceRules,
    plans: governor::Goals,
    (sites, population, jobs): (&crate::homeworld::AreaSites, Fixed, Fixed),
    (research_use, defence, zoning): (Fixed, i64, u8),
    mods: &crate::modifiers::Modifiers,
    planet: &crate::system::Planet,
    system_military: usize,
    seats: &governor::SeatFacts,
    rng: &mut GameRng,
) -> governor::Goals {
    use crate::governor::PlanetFacts;
    use crate::modifiers::Tag;
    let l = &planet.economy;
    let (food, minerals) = supplies(l);
    // The regions an area could still go to (region slot `0x7c`).
    let roomy = || {
        sites
            .regions
            .iter()
            .filter(|r| general(&r.areas).count() < 2)
    };
    let mut f = PlanetFacts {
        population,
        jobs,
        food,
        minerals,
        asked: crate::zoning::asked(planet),
        usual_yield: planet.budget.usual_yield(),
        industry: l.industry.trunc(),
        mess: planet.budget.pollution.mess,
        food_regions: roomy().any(|r| r.food > Fixed::ZERO),
        mineral_regions: roomy().any(|r| r.minerals > Fixed::ZERO),
        unrest: sites
            .regions
            .iter()
            .fold(Fixed::ZERO, |a, r| a.max(r.unrest)),
        gov_mul: mods.mul(Tag::new("GovEff")) * mods.mul(Tag::new("GovCap")),
        rec_mul: mods.mul(Tag::new("RecEff")) * mods.mul(Tag::new("RecCap")),
        mil_mul: mods.mul(Tag::new("MilEff")) * mods.mul(Tag::new("MilCap")),
        system_military: u8::try_from(system_military).unwrap_or(u8::MAX),
        system_seat: governor::system_seat(seats),
        imperial_seat: governor::imperial_seat(seats),
        has_system_seat: crate::planet_buildings::has(planet, crate::planet_buildings::SYSTEM_SEAT),
        regions: planet.body.regions.len(),
        lush: sites.lush,
        rich: sites.rich,
        biodiversity: planet.body.biodiversity,
        climate: sites.climate,
        ecosystem: planet
            .body
            .regions
            .iter()
            .fold(2, |a, r| a.min(r.ecosystem)),
        gravity: sites.gravity,
        max_population: sites
            .regions
            .iter()
            .fold(Fixed::ZERO, |a, r| a + r.max_population),
        research_use,
        defence,
        terraform: sites.terraform,
        specialized: zoning == crate::empire::ZONING_SPECIALIZED,
        ..PlanetFacts::default()
    };
    for r in &planet.body.regions {
        for k in general(&r.areas) {
            f.counts[usize::from(k.code())] += 1;
        }
        // Areas marked to be pulled down do not count here.
        for (k, marked) in r.areas.0.iter().zip(&r.marked).take(2) {
            if let (Some(k), None) = (k, marked) {
                f.built += 1;
                f.built_research += usize::from(*k == AreaKind::Research);
            }
        }
    }
    // A queued farm or mine is counted at the best region's yield; the
    // original's queued area already has its region.
    let best_food = sites.regions.iter().fold(Fixed::ZERO, |a, r| a.max(r.food));
    let best_minerals = sites
        .regions
        .iter()
        .fold(Fixed::ZERO, |a, r| a.max(r.minerals));
    for k in queued_areas(planet) {
        let c = usize::from(k.code());
        f.counts[c] = f.counts[c].saturating_add(1);
        f.queued[c] = f.queued[c].saturating_add(1);
        match k {
            AreaKind::Farm => f.queued_food += best_food,
            AreaKind::Mine => f.queued_minerals += best_minerals,
            AreaKind::Industry => {
                // A queued factory also counts what it will use against
                // the planet's supplies.
                let column = AreaKind::Industry.column().unwrap_or(2);
                let use_ = governor::queued_factory(
                    rules.dea.base_capacity[column],
                    &rules.dea.factory_conversion,
                    mods,
                );
                f.queued_minerals -= use_.minerals;
                f.queued_food -= use_.bio;
                f.queued_industry += sites.factory;
            }
            _ => {}
        }
    }
    // The goals start at what the empire's development plans for the
    // planet's classes add (`0x643c80`).
    let mut goals = governor::score_from(plans, &rules.planet_ai, &f);
    governor::zone(&mut goals, &rules.planet_ai, &f, zoning, rng);
    goals
}

/// The areas in a planet's improvement queue.
fn queued_areas(planet: &crate::system::Planet) -> impl Iterator<Item = AreaKind> + '_ {
    planet
        .improvement_queue
        .iter()
        .filter_map(|i| AreaKind::from_code(i64::from(i.design)))
}

/// What the governor adds to one of `planet`'s queues (`0x643280`), and
/// where: the improvement queue draws from its buildings and the areas,
/// the planetary queue from its buildings alone.
///
/// `weights` gets the priorities of the queue's first three items, and
/// `serving` counts what could be added for each goal (the governor asks
/// research for the goals that fewer than two serve).
#[allow(clippy::too_many_arguments)]
fn governor_pick(
    rules: &crate::homeworld::RaceRules,
    goals: &governor::Goals,
    sites: &crate::homeworld::AreaSites,
    mods: &crate::modifiers::Modifiers,
    planet: &crate::system::Planet,
    seats: &governor::SeatFacts,
    offers: &[&crate::projects::AppRule],
    queue: Queue,
    rng: &mut GameRng,
    (weights, serving): (
        &mut [i64; 3],
        &mut std::collections::BTreeMap<crate::modifiers::Tag, u32>,
    ),
) -> Option<Pick> {
    use crate::governor::Candidate;
    use crate::modifiers::Tag;
    let queued: Vec<AreaKind> = queued_areas(planet).collect();
    let port_room = sites
        .regions
        .iter()
        .filter(|r| r.areas.0[2].is_none())
        .count();
    let queued_ports = queued.iter().filter(|&&k| k == AreaKind::Spaceport).count();
    let tag = Tag::new("mBuildAU");
    let building_priority =
        |goals: &governor::Goals, planet: &crate::system::Planet, a: &crate::projects::AppRule| {
            let (cost, turns) = crate::planet_buildings::cost(
                a,
                planet.body.regions.len(),
                mods.add(tag),
                mods.mul(tag),
            );
            governor::building_priority(
                goals,
                &rules.planet_ai,
                &rules.research.scales,
                &a.id,
                &a.values,
                cost,
                turns,
            )
        };
    let cost = |k: AreaKind| {
        crate::improvements::area_order(&rules.dea.base_cost, k, mods.add(tag), mods.mul(tag)).cost
    };
    let items = match queue {
        Queue::Planetary => &planet.planet_queue,
        _ => &planet.improvement_queue,
    };
    // The buildings come first (`0x666020`), in map order: those the
    // empire knows that the queue takes.
    let rank = crate::planet_buildings::Rank {
        main: seats.is_main,
        capital: seats.is_capital,
        capital_system: seats.in_capital_system,
    };
    let placed = |a: &crate::projects::AppRule| {
        crate::planet_buildings::place_code(a, planet, &rules.placement, &sites.regions) != 0
    };
    let mut candidates: Vec<Candidate> = offers
        .iter()
        .copied()
        .filter(|a| crate::planet_buildings::takes(&rules.research, planet, queue, rank, a, placed))
        .map(|a| {
            let (priority, serves) = building_priority(goals, planet, a);
            Candidate {
                item: governor::Item::Building(Tag::new(&a.id)),
                priority,
                serves,
            }
        })
        .collect();
    candidates.extend(
        (1..=8)
            .filter_map(AreaKind::from_code)
            .filter(|_| queue == Queue::Improvements)
            .filter(|&k| {
                let room = if k == AreaKind::Spaceport {
                    port_room > queued_ports
                } else {
                    crate::zoning::offered(planet, k.code())
                };
                room && crate::improvements::pick_region(
                    &rules.placement,
                    k,
                    &sites.regions,
                    sites.spaceports,
                )
                .is_some()
            })
            .map(|k| {
                let jobs = crate::economy::jobs(&rules.dea, k);
                governor::area_candidate(goals, k, jobs, cost(k))
            }),
    );
    // The priorities of the queue's first three items (`0x643280`),
    // which the spending split weighs them by (`tAIPlanet +0x30`).
    let base: Vec<Fixed> = items
        .iter()
        .take(3)
        .map(|item| match item.building {
            Some((id, _)) => crate::planet_buildings::rule(&rules.research, id)
                .map_or(Fixed::ZERO, |a| building_priority(goals, planet, a).0),
            None => AreaKind::from_code(i64::from(item.design)).map_or(Fixed::ZERO, |k| {
                governor::area_priority(goals, k, crate::economy::jobs(&rules.dea, k), item.cost)
            }),
        })
        .collect();
    // With nothing it could build, the original leaves before it sets
    // them (`0x643280`: its list from `0x666650` and `0x652240` is
    // empty), so they stay cleared.
    if candidates.is_empty() {
        return None;
    }
    for &goal in candidates.iter().flat_map(|c| &c.serves) {
        *serving.entry(goal).or_default() += 1;
    }
    for (w, p) in weights.iter_mut().zip(&base) {
        *w = p.round().max(0);
    }
    let item = governor::draw(goals, &candidates, rng)?;
    let priority = candidates.iter().find(|c| c.item == item)?.priority;
    let standings: Vec<Fixed> = items
        .iter()
        .take(3)
        .zip(&base)
        .enumerate()
        .map(|(i, (item, &p))| {
            let share = Fixed::from_int(item.progress)
                .checked_div(Fixed::from_int(item.cost))
                .unwrap_or(Fixed::ZERO);
            governor::queued_priority(p, item.governor, i, share, item.turns)
        })
        .collect();
    let own = items.iter().filter(|i| i.governor).count();
    let replaces = queue == Queue::Improvements && own >= governor::OWN_IMPROVEMENTS;
    let at = if replaces {
        governor::replace(priority, &standings)?
    } else {
        governor::place(priority, &standings, items.len())?
    };
    Some(Pick {
        item,
        at: u8::try_from(at).unwrap_or(u8::MAX),
        replaces,
        priority,
    })
}

/// Most rounds spent bringing the sliders back to 100 (`0x2711`).
const MAX_ROUNDS: u32 = 10_001;

/// The research ministry (`tAIResearch` slot 10, `0x654ee0`; the sliders
/// are `0x6577a0` and the orders `0x6585a0`). It splits last turn's points
/// with the current sliders, nudges each field and school slider at
/// random toward an even share, brings each school's fields and then the
/// schools back to 100, and orders every new slider (raw, order 58 then
/// 57) and a fresh split of the points (order 93).
///
/// Before the sliders it settles its goal
/// ([`crate::research_requests::plan`]): a lottery over what last turn's
/// battles and this turn's planets asked for. A project the goal picks has the fields it is short
/// of pushed up by 10, and their schools with them, before the nudges.
/// The goal's tag and weight go out last, every turn (order 19).
///
/// The original also keeps a slider within 10 of a person's own order. It
/// changes nothing: a computer empire has none, and a person's ministry
/// sends no sliders after turn 1.
fn research(
    state: &GameState,
    empire: EmpireId,
    sliders: bool,
    asks: &[ResearchRequest],
    rng: &mut GameRng,
    out: &mut Vec<Command>,
) {
    let Some(rules) = state.races.as_ref() else {
        return;
    };
    let Some(e) = state.empire(empire) else {
        return;
    };
    let r = &rules.research;
    if r.schools.is_empty() || e.tech.schools.len() != r.schools.len() {
        return;
    }
    // Last turn's battles asked first, then this turn's planets. The job
    // the battles' requests come from has a leader; the distance to its
    // seat is 0, or 1 without a capital.
    let seat = e.home.is_some() && e.capital.is_some();
    let bonus = crate::research_requests::REQUESTER_BONUS - i64::from(!seat);
    let requests: Vec<ResearchRequest> = e
        .research_requests
        .iter()
        .map(|q| ResearchRequest {
            weight: q.weight + bonus,
            ..*q
        })
        .chain(asks.iter().copied())
        .collect();
    // Whether the empire got a technology from an Antaran artifact (its
    // research record's list, `+0x30`). One taken with an empire brings no
    // project, the New Orions' own five are not on the list, and what they
    // leave an empire that broke away from them is in state 0.
    let artifact = state.antarans.holders.iter().enumerate().any(|(k, list)| {
        let id = crate::antarans::tech_id(k);
        let app = r.applications.iter().position(|a| a.id == id);
        let project = app.and_then(|app| e.tech.apps.get(app)?.project);
        list.contains(&empire) && project.is_some_and(|p| p.state != crate::projects::state::NONE)
    });
    let plan = crate::research_requests::plan(r, &e.tech, &requests, artifact, rng);
    let points = e.research.clamp(0, i64::from(u32::MAX));
    let mut tech = e.tech.clone();
    tech.allocate(r, points, false);
    // The ministry goes over the fields its empire has.
    let open: Vec<usize> = (0..r.fields.len()).filter(|&f| r.opens(f)).collect();
    let mut s = Sliders {
        fields: open.iter().map(|&f| tech.fields[f].slider).collect(),
        schools: tech.schools.iter().map(|s| s.slider).collect(),
        field_school: open.iter().map(|&f| r.fields[f].school).collect(),
        field_target: (0..r.schools.len())
            .map(|k| {
                let n = open.iter().filter(|&&f| r.fields[f].school == Some(k));
                let n = n.count();
                Fixed::from_int(100).div_int(n as i64)
            })
            .collect(),
        school_target: Fixed::from_int(100).div_int(r.schools.len() as i64),
    };
    if let Some(app) = plan.project {
        for (f, _) in crate::research_requests::short_fields(r, &e.tech, app) {
            let Some(at) = open.iter().position(|&o| o == f) else {
                continue;
            };
            if let Some(k) = s.field_school[at] {
                s.move_field(at, 10, false);
                s.move_school(k, 10, false);
            }
        }
    }
    s.nudge(rng);
    s.balance();
    // A person's sliders are their own after turn 1 (`0x6585a0`).
    let fields = if sliders { &s.fields[..] } else { &[] };
    let schools = if sliders { &s.schools[..] } else { &[] };
    for (&f, &v) in open.iter().zip(fields) {
        out.push(Command::SetFieldSlider {
            field: r.fields[f].id.clone(),
            slider: v,
            raw: true,
        });
    }
    for (k, &v) in r.schools.iter().zip(schools) {
        out.push(Command::SetSchoolSlider {
            school: k.id.clone(),
            slider: v,
            raw: true,
        });
    }
    out.push(Command::SplitResearch {
        points: points as u32,
    });
    out.push(Command::SetResearchGoal {
        tag: plan.goal.tag,
        weight: plan.goal.weight,
    });
}

/// The research ministry's working copy of the sliders.
struct Sliders {
    fields: Vec<u8>,
    schools: Vec<u8>,
    field_school: Vec<Option<usize>>,
    /// An even share of each school among its fields: 100 / fields.
    field_target: Vec<Fixed>,
    /// An even share among the schools: 100 / schools.
    school_target: Fixed,
}

impl Sliders {
    /// Move a field's slider by `delta` (`0x658130`). Unless `force`d it
    /// stays between a third of its school's even share and twice it.
    /// Returns how far it moved.
    fn move_field(&mut self, i: usize, delta: i8, force: bool) -> i32 {
        let Some(school) = self.field_school[i] else {
            return 0;
        };
        let old = self.fields[i] as i8;
        let mut v = old.wrapping_add(delta);
        if !force {
            let t = self.field_target[school];
            let lo = i32::from(t.div_int(3).trunc() as u8);
            let hi = i32::from((t.raw().wrapping_mul(2) >> 16) as u8);
            let at_least = if lo <= i32::from(v) { i32::from(v) } else { lo };
            v = if i32::from(at_least as i8) <= hi {
                at_least as i8
            } else {
                hi as u8 as i8
            };
        }
        if v < 0 {
            v = 0;
        }
        self.fields[i] = v as u8;
        i32::from(v.wrapping_sub(old))
    }

    /// Move a school's slider by `delta` (`0x6582c0`). Unless `force`d it
    /// stays between 10 and twice the even share; the bounds are compared
    /// unsigned, so a slider pushed below 0 jumps to the top.
    fn move_school(&mut self, k: usize, delta: i8, force: bool) -> i32 {
        let old = self.schools[k] as i8;
        let mut v = (i32::from(old) + i32::from(delta)) as u32;
        if !force {
            let hi = (self.school_target.raw().wrapping_mul(2) >> 16) as i32 as u32;
            let at_least = v.max(10);
            v = at_least.min(hi);
        }
        if (v as i32) < 0 {
            v = 0;
        }
        self.schools[k] = v as u8;
        i32::from((v as u8 as i8).wrapping_sub(old))
    }

    /// Each field, then each school, has a 40% chance of a nudge of 1 to
    /// 11 less 8, 6 or 3, as its slider is above, at or below its even
    /// share.
    fn nudge(&mut self, rng: &mut GameRng) {
        for i in 0..self.fields.len() {
            if rng.range_i64(1, 101) <= 60 {
                continue;
            }
            let roll = rng.range_i64(1, 12) as i32;
            let delta = match self.field_school[i] {
                None => roll - 6,
                Some(k) => {
                    let t = i32::from(self.field_target[k].trunc() as u8);
                    lean(roll, t, i32::from(self.fields[i] as i8))
                }
            };
            if delta != 0 {
                self.move_field(i, delta as i8, false);
            }
        }
        for k in 0..self.schools.len() {
            if rng.range_i64(1, 101) <= 60 {
                continue;
            }
            let roll = rng.range_i64(1, 12) as i32;
            let t = i32::from(self.school_target.trunc() as u8);
            let delta = lean(roll, t, i32::from(self.schools[k] as i8));
            if delta != 0 {
                self.move_school(k, delta as i8, false);
            }
        }
    }

    /// Bring each school's fields, then the schools, back to 100, one
    /// point at a time from the first; a round where nothing moves lifts
    /// the bounds.
    fn balance(&mut self) {
        let mut rounds = 0;
        let mut school_sum = 0;
        for k in 0..self.schools.len() {
            let members: Vec<usize> = (0..self.fields.len())
                .filter(|&i| self.field_school[i] == Some(k))
                .collect();
            let sum: i32 = members.iter().map(|&i| i32::from(self.fields[i])).sum();
            if sum != 100 {
                rebalance(100 - sum, &mut rounds, &members, |i, step, force| {
                    self.move_field(i, step, force)
                });
            }
            school_sum += i32::from(self.schools[k]);
        }
        if school_sum != 100 {
            let all: Vec<usize> = (0..self.schools.len()).collect();
            let mut rounds = 0;
            rebalance(100 - school_sum, &mut rounds, &all, |k, step, force| {
                self.move_school(k, step, force)
            });
        }
    }
}

/// The nudge for a slider against its even share `t`.
fn lean(roll: i32, t: i32, slider: i32) -> i32 {
    if t < slider {
        roll - 8
    } else if t == slider {
        roll - 6
    } else {
        roll - 3
    }
}

/// Step the sliders in `items` by one point at a time until `diff` is
/// made up, turning back if it overshoots. The round count is shared by
/// every call that passes the same `rounds`.
fn rebalance(
    diff: i32,
    rounds: &mut u32,
    items: &[usize],
    mut step_one: impl FnMut(usize, i8, bool) -> i32,
) {
    let mut step: i8 = if diff > 0 { 1 } else { -1 };
    let mut force = false;
    let mut left = diff;
    loop {
        if left == 0 {
            break;
        }
        let mut moved = false;
        for &i in items {
            if left == 0 {
                break;
            }
            let c = step_one(i, step, force);
            left -= c;
            moved |= c != 0;
            if diff >= 1 && left < 0 {
                step = -1;
            } else if diff < 0 && left > 0 {
                step = 1;
            }
        }
        if !moved {
            force = true;
        }
        *rounds += 1;
        if *rounds >= MAX_ROUNDS {
            break;
        }
    }
}

/// Whether `me` leaves a proposal of `from` unanswered whatever it thinks of it
/// (the end of slot 11, `0x5b78d0`): all but a peace offer, for the New
/// Orions, and for a member of the senate when the senate isolates `from`.
fn gives_no_answer(senate: &crate::senate::Senate, me: EmpireId, from: EmpireId, kind: u8) -> bool {
    let isolated = senate.is_punished(from, crate::senate::punish::ISOLATION);
    let silent = me == crate::empire::NEW_ORIONS || (isolated && senate.sits(me));
    silent && !crate::diplomacy::is_peace(kind)
}

/// Answer the proposals read last turn (`0x620a70`, part of the AI's
/// diplomacy turn `0x6210b0`): each gets the reply roll
/// ([`reply_roll`](crate::diplomacy::reply_roll)), but for a treaty or a
/// trade agreement of the kind the empire last sent itself, which it takes.
/// A refusal of an empire placed more than two below can turn into
/// acceptance, and an acceptance of one placed above into refusal, the
/// likelier the later in the game. A counter-offer asks for one thing
/// besides ([`exchange::counter`](crate::exchange::counter)); with none
/// that fits there is no order at all, and so no answer; in version 1.3 it
/// refuses ([`GameState::refuses_without_counter`]). A proposal of the
/// empire's own that came back with one is answered too
/// ([`exchange::takes_counter`](crate::exchange::takes_counter)).
///
/// Some proposals get no answer whatever the roll ([`gives_no_answer`]).
///
/// The original answers a proposal once more when the sender has answered
/// its counter-offer, and that answer is the one that counts; kept, but not in
/// version 1.3.
///
/// In version 1.3 ([`GameState::weighs_trades`]) a demand and an exchange are
/// also weighed by what they give and take ([`exchange::judge`](crate::exchange::judge)):
/// an unfair exchange is haggled over ([`exchange::make_fair`](crate::exchange::make_fair))
/// or refused. A gift is always accepted ([`GameState::gifts_need_a_yes`]).
fn answer_messages(state: &GameState, empire: EmpireId, rng: &mut GameRng, out: &mut Vec<Command>) {
    use crate::diplomacy::{is_pronouncement, reply_roll, status, weighed_reply_roll};
    let Some(rules) = state.races.as_ref() else {
        return;
    };
    let place = |e: EmpireId| {
        let rank = state.events.ranks.get(e.0 as usize);
        rank.map_or(0, |&v| i64::from(v))
    };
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
            // `0x620a70`: the New Orions mark an empire that declared war
            // on them (`0x638610`).
            if empire == crate::empire::NEW_ORIONS
                && m.from == other
                && m.kind == crate::diplomacy::DECLARE_WAR
            {
                out.push(Command::MarkSmackdown { target: other });
            }
            // A computer answers no gift (its slot 11 gives 6), but it does
            // answer a counter-offer to its own.
            let given = m.kind == crate::diplomacy::GIFT && m.from == other;
            if given && m.counter.is_empty() && state.gifts_need_a_yes() {
                // In version 1.3 it takes every gift, politely and without a
                // roll: none would arrive otherwise.
                out.push(Command::ReplyMessage {
                    to: other,
                    index: index as u32,
                    status: status::ACCEPTED,
                    emphasis: 2,
                });
                continue;
            }
            let told = is_pronouncement(m.kind) || given;
            if told || (m.from != other && m.counter.is_empty()) {
                continue;
            }
            let weighs = state.weighs_trades();
            let settled = [status::ACCEPTED, status::REFUSED].contains(&m.status);
            if weighs && m.from == other && !m.counter.is_empty() && settled {
                continue;
            }
            let same = side.last_sent == m.kind && (21..=30).contains(&m.kind);
            let (answer, emphasis) = if m.from == empire {
                // The New Orions let it lapse.
                let answer = if empire == crate::empire::NEW_ORIONS {
                    status::NO_ANSWER
                } else if crate::exchange::takes_counter(state, &rules.diplomacy, r, m, rng) {
                    status::ACCEPTED
                } else {
                    status::REFUSED
                };
                (answer, m.reply_emphasis.min(6))
            } else if same {
                (status::ACCEPTED, 2)
            } else {
                let product = |e: EmpireId| {
                    let party = state.empire(e).filter(|e| e.alive);
                    party.map_or(0, |e| state.gross_product(e.id).0)
                };
                let verdict = weighs.then(|| {
                    let full = state.planets_cost_full();
                    crate::exchange::judge(&rules.diplomacy, r, m, product(empire), full)
                });
                let (mut answer, mut emphasis) = match verdict {
                    Some(v) => weighed_reply_roll(&rules.diplomacy, r, m, v.points, rng),
                    None => reply_roll(&rules.diplomacy, r, m, rng),
                };
                if !state.past.before_seen_stances
                    && gives_no_answer(&state.senate, empire, other, m.kind)
                {
                    answer = status::NO_ANSWER;
                }
                let short = verdict.map_or(0, |v| v.short);
                if short > 0 && matches!(answer, status::ACCEPTED | status::COUNTER) {
                    use crate::exchange::make_fair;
                    match make_fair(state, empire, m, product(other), short, rng) {
                        Some(item) => out.push(Command::CounterMessage {
                            to: other,
                            index: index as u32,
                            emphasis,
                            asks: vec![item.goods],
                        }),
                        None => out.push(Command::ReplyMessage {
                            to: other,
                            index: index as u32,
                            status: status::REFUSED,
                            emphasis,
                        }),
                    }
                    continue;
                }
                if answer == status::COUNTER {
                    let product = product(other);
                    if let Some(item) = crate::exchange::counter(state, empire, m, product, rng) {
                        out.push(Command::CounterMessage {
                            to: other,
                            index: index as u32,
                            emphasis,
                            asks: vec![item.goods],
                        });
                    } else if state.refuses_without_counter() {
                        out.push(Command::ReplyMessage {
                            to: other,
                            index: index as u32,
                            status: status::REFUSED,
                            emphasis,
                        });
                    }
                    continue;
                }
                let (mine, theirs) = (place(empire), place(other));
                let mut changes =
                    |by: i64| by > 0 && rng.range_i64(1, 5001) < by * i64::from(state.turn) / 100;
                let mercy = verdict.map_or(100, |v| v.mercy);
                if answer == status::REFUSED && changes((theirs - mine - 2) * mercy) {
                    (answer, emphasis) = (status::ACCEPTED, 2);
                } else if answer == status::ACCEPTED && changes((mine - theirs) * 100) {
                    (answer, emphasis) = (status::REFUSED, 4);
                }
                (answer, emphasis)
            };
            out.push(Command::ReplyMessage {
                to: other,
                index: index as u32,
                status: answer,
                emphasis,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Terraforming is wanted for the people with the most on the planet, not
    /// for its owner's, as it was until network protocol 137.
    #[test]
    fn terraforming_is_wanted_for_the_most_numerous_people() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let set = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
        let mut rules = (*crate::homeworld::RaceRules::new(&set.game_rules().unwrap(), 2)).clone();
        let region = crate::planet_buildings::tests::region;
        let regions = (0..4).map(|_| region([None; 3], 3)).collect();
        let mut p = crate::planet_buildings::tests::planet(regions);
        // The climate is just what the guests like, and not the owner.
        let [t, a] = crate::population::climate(&p.body).map(Fixed::trunc);
        let mut like = rules.habitability[0].clone();
        like.species = 1;
        (like.temperature_factor, like.atmosphere_factor) = (t, a);
        rules.habitability[0].temperature_factor = if t > 50 { 0 } else { 100 };
        rules.habitability[0].atmosphere_factor = if a > 50 { 0 } else { 100 };
        rules.habitability.retain(|h| h.species != 1);
        rules.habitability.push(like);
        let info = rules.race(0).unwrap();
        let mut mods = info.modifiers(&[]);
        let level = crate::modifiers::Tag::new("TFormRin");
        mods.push(level, crate::modifiers::Combine::Add, Fixed::from_int(4));
        let want = |p: &crate::system::Planet, for_owner| {
            terraform_want(&rules, &info, &mods, p, for_owner)
        };
        let own = want(&p, false);
        assert!(own > 0);
        assert!((0..=1).contains(&(own - want(&p, true))), "only rounded up");
        for r in &mut p.body.regions[..3] {
            r.people = Some(crate::system::People {
                species: 1,
                race: 0,
            });
        }
        assert_eq!(want(&p, false), 0);
        assert!(want(&p, true) > 0);
    }

    /// The New Orions, and a member of the senate asked by an empire it
    /// isolates, answer peace offers only.
    #[test]
    fn some_leave_every_offer_but_peace_unanswered() {
        use crate::diplomacy::{is_peace, ECONOMIC_TRADE, NON_AGGRESSION_PACT};
        use crate::empire::NEW_ORIONS;
        use crate::senate::{punish, seat, Senate};
        let (one, two) = (EmpireId(1), EmpireId(2));
        let mut senate = Senate::default();
        let kinds = [ECONOMIC_TRADE, NON_AGGRESSION_PACT, 16, 20];
        let quiet = |senate: &Senate, me, from| kinds.map(|k| gives_no_answer(senate, me, from, k));
        assert_eq!(kinds.map(is_peace), [false, false, true, true]);
        assert_eq!(quiet(&senate, NEW_ORIONS, two), [true, true, false, false]);
        assert_eq!(quiet(&senate, one, two), [false; 4]);
        // Isolation binds the members only.
        senate.punished[two.0 as usize] = 1 << punish::ISOLATION;
        senate.seats[one.0 as usize] = seat::OUT;
        assert_eq!(quiet(&senate, one, two), [false; 4]);
        senate.seats[one.0 as usize] = seat::OBSERVER;
        assert_eq!(quiet(&senate, one, two), [true, true, false, false]);
    }

    #[test]
    fn computers_send_half_their_bench_where_they_hold_grudges() {
        use crate::empire::Controller;
        use crate::spies::{status, Spy};
        let config = crate::GalaxyConfig {
            star_count: 30,
            ..crate::GalaxyConfig::default()
        };
        let setups: Vec<_> = (0..3)
            .map(|i| crate::EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: i,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        let mut s = GameState::with_empires(3, &config, &setups);
        let ids: Vec<EmpireId> = s.empires.iter().map(|e| e.id).collect();
        let (me, foe, friend) = (ids[1], ids[2], ids[3]);
        use crate::diplomacy::{Relation, Side, Stance};
        for (o, cb) in [(foe, -90), (friend, 30)] {
            // `me` is the lower id: its side comes first.
            s.diplomacy.relations.push(Relation {
                empires: (me, o),
                stance: Stance::Neutral,
                contact: 1,
                relation: 0,
                base: 0,
                change: 0,
                war_turns: 0,
                peace_turns: 0,
                sides: [
                    Side {
                        casus_belli: cb,
                        ..Side::default()
                    },
                    Side::default(),
                ],
                war_declaration: None,
                peace: None,
                treaty: None,
                pronouncements: Vec::new(),
                trade: Vec::new(),
                trade_mult: Fixed::ONE,
            });
        }
        let bench = |circle| {
            let mut s = Spy::new(me);
            s.circle = circle;
            s.status = status::BENCH;
            Some(s)
        };
        let mut field = Spy::new(me);
        field.status = status::FIELD;
        field.target = Some(foe);
        let field = Some(field);
        // Four on the bench of five places: 4 - 5 / 2 = 2 go.
        s.spies.office_mut(me).spies = vec![bench(1), field, bench(6), bench(2), bench(3)];
        let mut out = Vec::new();
        send_spies(&s, me, &mut GameRng::new(5), &mut out);
        // Only the foe is weighed above 0 (30, against -10 for the friend).
        assert_eq!(
            out,
            vec![
                Command::InsertSpy {
                    spy: 0,
                    target: foe
                },
                Command::InsertSpy {
                    spy: 2,
                    target: foe
                },
            ]
        );
        // A dead empire is no target, and its grudge takes no spy's turn.
        let mut late = s.clone();
        late.empires[2].alive = false;
        late.diplomacy.relations[1].sides[0].casus_belli = -30;
        let mut out = Vec::new();
        send_spies(&late, me, &mut GameRng::new(5), &mut out);
        let target = friend;
        let sent = [0, 2].map(|spy| Command::InsertSpy { spy, target });
        assert_eq!(out, sent);
        // A person's empire sends none.
        s.empires[1].controller = Controller::Human;
        let mut out = Vec::new();
        send_spies(&s, me, &mut GameRng::new(5), &mut out);
        assert!(out.is_empty());
    }

    /// Three schools; the middle one has two fields.
    fn sliders(fields: &[u8], schools: &[u8]) -> Sliders {
        Sliders {
            fields: fields.to_vec(),
            schools: schools.to_vec(),
            field_school: vec![Some(0), Some(1), Some(1), Some(2)],
            field_target: vec![
                Fixed::from_int(100),
                Fixed::from_int(100).div_int(2),
                Fixed::from_int(100),
            ],
            school_target: Fixed::from_int(100).div_int(3),
        }
    }

    #[test]
    fn moves_stay_within_the_bounds() {
        let mut s = sliders(&[100, 50, 50, 100], &[34, 33, 33]);
        // A third of 50 is 16, twice it 100.
        assert_eq!(s.move_field(1, -40, false), -34);
        assert_eq!(s.fields[1], 16);
        assert_eq!(s.move_field(1, -40, true), -16);
        assert_eq!(s.fields[1], 0);
        // Schools: at least 10, at most twice 33.33, that is 66.
        assert_eq!(s.move_school(0, 40, false), 32);
        assert_eq!(s.schools[0], 66);
        assert_eq!(s.move_school(1, -30, false), -23);
        // Below 0, compared unsigned: the top.
        s.schools[2] = 3;
        assert_eq!(s.move_school(2, -5, false), 63);
        s.schools[2] = 3;
        assert_eq!(s.move_school(2, -5, true), -3);
    }

    #[test]
    fn every_turn_adds_back_up_to_100() {
        for seed in 0..50 {
            let mut rng = GameRng::stream(seed, &[1]);
            let mut s = sliders(&[0, 0, 0, 0], &[10, 10, 10]);
            s.nudge(&mut rng);
            s.balance();
            assert_eq!(s.fields[0], 100);
            assert_eq!(u32::from(s.fields[1]) + u32::from(s.fields[2]), 100);
            assert_eq!(s.fields[3], 100);
            let schools: u32 = s.schools.iter().map(|&v| u32::from(v)).sum();
            assert_eq!(schools, 100, "seed {seed}: {:?}", s.schools);
        }
    }
}
