//! Pins the reach of 17.456's late drain: what the 17.456 references
//! leave queued after the tick's drain, by kind and row. A new entry fails, forcing a native check.

use std::collections::BTreeSet;

/// Natively checked: the spectrals (offB-27/29/30/31/33, offA-15) and the MiniPekka hero heal (crafts
/// HM1/HM2/HM3), and ActionDamage (the ElectroGiant evo natives 120338, 163120 and crafts EG1).
/// BarbLog's and Tombstone's heals (BL1, TB1) land at the tick's first drain. Travelling: MDR 013024's one
/// late projectile hit (step 1275) falls in an unobserved pause; only the frames after it check it.
const REACHED: &[&str] = &["ActionDamage", "Travelling", "heal MiniPekkaHero", "kill SkeletonArmy_EV1_Spectral"];

/// The late drain reached only the pinned rows; `reached` is what the strict pass collected.
pub fn check(reached: &BTreeSet<String>) {
    println!("late drain reached in play: {reached:?}");
    let pinned: BTreeSet<String> = REACHED.iter().map(|s| s.to_string()).collect();
    assert!(reached.is_subset(&pinned), "late drain reached unpinned rows: {:?}", reached.difference(&pinned));
}
