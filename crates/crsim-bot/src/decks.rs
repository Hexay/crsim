//! Named decks: our starter and an opponent pool of common low/mid-ladder archetypes.

pub const STARTER: [&str; 8] = ["Giant", "Knight", "MiniPekka", "Musketeer", "Archer", "Minions", "Arrows", "Fireball"];

pub const POOL: [(&str, [&str; 8]); 9] = [
    ("starter", STARTER),
    ("hog", ["HogRider", "Musketeer", "Valkyrie", "Cannon", "IceSpirits", "Skeletons", "Fireball", "Log"]),
    ("golem", ["Golem", "BabyDragon", "Witch", "MegaMinion", "Tombstone", "Musketeer", "Lightning", "Zap"]),
    ("lavaloon", ["LavaHound", "Balloon", "MegaMinion", "Minions", "InfernoDragon", "Tombstone", "Arrows", "Fireball"]),
    ("pekka", ["Pekka", "BattleRam", "ElectroWizard", "Minions", "Knight", "Musketeer", "Zap", "Poison"]),
    ("bait", ["GoblinBarrel", "Princess", "GoblinGang", "Knight", "InfernoTower", "IceSpirits", "Log", "Rocket"]),
    ("xbow", ["Xbow", "Tesla", "Archer", "Knight", "Skeletons", "IceSpirits", "Log", "Fireball"]),
    ("royalgiant", ["RoyalGiant", "Hunter", "Bowler", "MegaMinion", "Skeletons", "ElectroSpirit", "Lightning", "Log"]),
    ("spam", ["Witch", "Wizard", "Prince", "BabyDragon", "SkeletonArmy", "MinionHorde", "Valkyrie", "Zap"]),
];

fn owned(cards: &[&str]) -> Vec<String> {
    cards.iter().map(|c| (*c).to_owned()).collect()
}

/// A pool deck by name, "pool" for every pool deck, or a comma list of card names.
pub fn parse(spec: &str) -> Vec<(String, Vec<String>)> {
    if spec == "pool" {
        return POOL.iter().map(|(n, d)| ((*n).to_owned(), owned(d))).collect();
    }
    if let Some((n, d)) = POOL.iter().find(|(n, _)| *n == spec) {
        return vec![((*n).to_owned(), owned(d))];
    }
    vec![("custom".to_owned(), spec.split(',').map(str::to_owned).collect())]
}
