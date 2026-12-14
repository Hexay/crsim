//! Pins the spawn-tick countdown rule's reach on client 17.456 content: every pending row the skip
//! holds back is a 17.456 delay cut (or a member of one), or one of the rows pinned below from the
//! sweep (DATA/crsim-corpus/17.456-sweep). A new reachable row fails,
//! forcing a re-check.

use std::collections::BTreeSet;

use crsim_tables::battle::data::game_tables::GameTables;
use crsim_tables::jnode::JNode;

/// Skipped rows outside the cut set: a cloned MegaMinionHero's rows (no observed state moves) and
/// giantbuffer_collect_friend_troops (a cloned GiantBuffer: natives 20261201-161256, 161444, 161626
/// and 161809 show the clone's collect one tick late, t139, as the rule predicts), and
/// BarbarianKing_Pull_Execute (scheduled on the pull area's spawn tick; the 21 BK natives match
/// with it held back).
const BEYOND_CUT_ROWS: [&str; 5] = [
    "BarbarianKing_Pull_Execute",
    "MegaMinion_hero_ability_action",
    "MegaMinion_hero_mark_target",
    "MegaMinion_set_override_button",
    "giantbuffer_collect_friend_troops",
];

/// The actions whose delays 17.456 changed, with every action they reach through SubActions.
fn cut_rows(old: &GameTables, new: &GameTables) -> BTreeSet<String> {
    let delays = |t: &GameTables, n: &str| {
        let f = t.action(n).expect("action").fields();
        format!("{:?}|{:?}", f.get("ActionDelay"), f.get("SubActionsDelay"))
    };
    let olds: BTreeSet<String> = old.action_names().into_iter().collect();
    let mut todo: Vec<String> =
        new.action_names().into_iter().filter(|n| olds.contains(n) && delays(old, n) != delays(new, n)).collect();
    let mut rows = BTreeSet::new();
    while let Some(n) = todo.pop() {
        if !rows.insert(n.clone()) {
            continue;
        }
        let Ok(action) = new.action(&n) else { continue };
        for part in action.fields().get("SubActions").into_iter().flat_map(JNode::elements) {
            let member = part.get("action").unwrap_or(part);
            if member.is_textual() {
                todo.push(member.as_text());
            }
        }
    }
    rows
}

/// The skip reached only cut rows and the pinned rows; `reached` is what the strict pass collected.
pub fn check(old: &GameTables, new: &GameTables, reached: &BTreeSet<String>) {
    let cuts = cut_rows(old, new);
    let beyond: Vec<&String> = reached.iter().filter(|n| !cuts.contains(*n)).collect();
    let pinned: Vec<String> = BEYOND_CUT_ROWS.iter().map(|s| s.to_string()).collect();
    assert_eq!(beyond, pinned.iter().collect::<Vec<_>>(), "rows reached beyond the 17.456 cuts");
    assert!(reached.iter().any(|n| cuts.contains(n)), "no cut row reached: the scenarios lost their evidence");
}
