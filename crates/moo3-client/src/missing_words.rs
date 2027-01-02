//! Words for what the original leaves unsaid, shown in a game of version 1.3
//! only (plan row 10.34, original bugs 22, 51, 94 and 127). The game's files
//! have none for these, so they are ours. They are all in the table of
//! `docs/plans/missing-reports-1.3.md`; a test keeps the two the same.

use moo3_data::rules::senate::LawRules;
use moo3_sim::reports::{kind, Report, Value};
use moo3_sim::senate::{kind as bill, BillId};

/// A report's words, and the report of the game's own table whose colour,
/// filter group and picture it takes.
pub struct Words {
    pub like: &'static str,
    pub text: &'static str,
}

/// The report kinds the game's table has no row for. `SocialMaintScrap` is in
/// it; these words are for an install whose row has no text.
const REPORTS: [(&str, Words); 4] = [
    (
        kind::OUTPOST_SHIP_LANDED,
        Words {
            like: kind::COLONY_SHIP_LANDED,
            text: "Our outpost ship has landed. We now have an outpost on %Value1%.",
        },
    ),
    (
        kind::COLONY_FAILED_GUARDIAN,
        Words {
            like: kind::COLONY_FAILED_COLONY_EXISTS,
            text: "Our ships could not settle %Value1%. The planet belongs to the Guardian, who lets nobody land.",
        },
    ),
    (
        kind::BILL_NOT_SECONDED,
        Words {
            like: kind::BILL_FAIL,
            text: "No member of the Orion Senate seconded our bill, so there will be no vote on it: %Value1%.",
        },
    ),
    (
        kind::SOCIAL_MAINT_SCRAP,
        Words {
            like: kind::ECON_MAINT_SCRAP,
            text: "%Value1% could not pay for the upkeep of its planetary buildings. Some of them have been scrapped.",
        },
    ),
];

/// A proposal that passed takes after a law that did.
const LAW_PASSED: &str = "LW01SSIT";

/// The Senate's proposals that passed, by [`bill`].
const PROPOSALS: [&str; bill::COUNT as usize] = [
    "The Orion Senate has passed a proposal: %Value1%. The empire now has a seat in the Senate.",
    "The Orion Senate has passed a proposal: %Value1%. Every punishment the Senate had laid on the empire is lifted.",
    "The Orion Senate has passed a proposal: %Value1%. It is a rebuke and brings no punishment.",
    "The Orion Senate has passed a proposal: %Value1%. The empire's seat now counts for only half in the Senate's trade.",
    "The Orion Senate has passed a proposal: %Value1%. The empire's seat no longer counts in the Senate's trade.",
    "The Orion Senate has passed a proposal: %Value1%. The members are called on to have no dealings with the empire.",
    "The Orion Senate has passed a proposal: %Value1%. The empire has lost its seat in the Senate.",
    "The Orion Senate has passed a proposal: %Value1%. The members are called on to wage a limited war on the empire.",
    "The Orion Senate has passed a proposal: %Value1%. The empire has no seat in the Senate any more, and the members are called on to wage total war on it.",
    "The Orion Senate has passed a proposal: %Value1%. The Senate's sanctions against the empire have ended.",
    "The Orion Senate has passed a proposal: %Value1%. The Senate's embargo against the empire has been eased to sanctions.",
    "The Orion Senate has passed a proposal: %Value1%. The Senate no longer calls for a limited war on the empire.",
    "The Orion Senate has passed a proposal: %Value1%. The Senate no longer calls for total war on the empire.",
    "The Orion Senate has passed a proposal: %Value1%. The empire has lost its seat in the Senate.",
    "The Orion Senate has passed a proposal: %Value1%. The empire's place in the Senate has been raised again.",
];

/// What each law does in version 1.3, by the number in its `SenLawNN`. See
/// `docs/plans/senate-laws-1.3.md`. Laws 3 and 25 change here once spaceport
/// efficiency counts (plan row 10.30).
const LAWS: [&str; 25] = [
    "Each turn, every two members move a step further from going to war with each other.",
    "The members' populations grow 20% more slowly.",
    "Meant to make the members' spaceports 10% more efficient. It has no effect yet, as the efficiency of spaceports does not count.",
    "The members' Heavy Foot of Government rises by 0.3.",
    "The members' rare minerals are worth 30% more. Their research capacity falls by 25%.",
    "The members' industry capacity falls by 1%. Unrest on their planets falls by 5%.",
    "The members' people pollute 15% less, and what they scrap pays back 15% more. The upkeep of their planets costs 2% more.",
    "The members' farming efficiency rises by 1, and their rare foods are worth 5% more. Planet and system taxes bring in 2% less.",
    "The members' mining efficiency rises by 1, and their rare minerals are worth 5% more. Planet and system taxes bring in 2% less.",
    "The members' industry efficiency rises by 2. Unrest on their planets falls by 3 points. Cleaning up pollution costs 15% more.",
    "Terraforming costs the members 20% more.",
    "The members' recreation efficiency rises by 2. The upkeep of their ships costs 10% more.",
    "The members' research efficiency rises by 1. Planet and system taxes bring in 2% less.",
    "The members' research projects are 5 points likelier to run over, and 5 points less likely to gain by it. Oppression has no cost of its own, so the lower cost changes nothing.",
    "Relations between every two members rise by 10 at once.",
    "The upkeep of the members' ships costs 20% less. Oppression has no cost of its own, so the higher cost changes nothing.",
    "Each member pays 500 AU, once.",
    "The members' defense against foreign spies rises by 2. Training a spy costs them 20% more.",
    "The members' defense against foreign spies falls by 2. Oppression has no cost of its own, so the higher cost changes nothing.",
    "A member that uses nuclear weapons in a ground battle has 7.5 more points of unrest on all its planets for a turn.",
    "A member that uses biological weapons in a ground battle has 7.5 more points of unrest on all its planets for a turn.",
    "A member that uses chemical weapons in a ground battle has 7.5 more points of unrest on all its planets for a turn.",
    "The members' planets see 50% farther.",
    "Unrest on the members' planets falls by 10 points, and relations between every two members rise by 1 each turn. Planet and system taxes bring in 5% less.",
    "The members' Heavy Foot of Government falls by 5%, and their industry efficiency by 2%. Their spaceports are meant to become 5% more efficient, which has no effect yet.",
];

/// The words for a report the game's own table has none for.
pub fn report(r: &Report) -> Option<Words> {
    if let Some((_, w)) = REPORTS.iter().find(|(k, _)| *k == r.kind) {
        return Some(Words { ..*w });
    }
    // Only a bill that passed is told under a name of its own row's.
    match r.value1 {
        Some(Value::Bill {
            id: BillId::Proposal(k),
            ..
        }) => PROPOSALS.get(usize::from(k)).map(|text| Words {
            like: LAW_PASSED,
            text,
        }),
        _ => None,
    }
}

/// What a law does.
pub fn law(rule: &LawRules) -> Option<&'static str> {
    let number: usize = rule.id.trim().strip_prefix("SenLaw")?.parse().ok()?;
    LAWS.get(number.checked_sub(1)?).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The plan's table has each text, word for word.
    #[test]
    fn the_plans_table_has_every_text() {
        let plan = include_str!("../../../docs/plans/missing-reports-1.3.md");
        let reports = REPORTS.iter().map(|(_, w)| w.text);
        for text in reports.chain(PROPOSALS).chain(LAWS) {
            assert!(plan.contains(&format!("| {text} |")), "not there: {text}");
        }
    }

    #[test]
    fn a_law_goes_by_its_number() {
        let law = |id: &str| {
            law(&LawRules {
                id: id.into(),
                ..Default::default()
            })
        };
        assert_eq!(law("SenLaw17"), Some("Each member pays 500 AU, once."));
        assert_eq!(law("SenLaw01"), Some(LAWS[0]));
        for id in ["SenLaw00", "SenLaw26", "Other", ""] {
            assert_eq!(law(id), None, "{id}");
        }
    }
}
