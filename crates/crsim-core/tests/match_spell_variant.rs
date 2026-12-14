
use crsim_core::battle::r#match::spell_variant::{SpellVariant, SpellVariantOption};

const MAX_MANA: i32 = 10;
const FULL_BAR_1X: i32 = 28000;
const FULL_BAR_3X: i32 = 9300;

fn option(spell: &str, trigger: i32, precast: i32, cost: i32) -> SpellVariantOption {
    SpellVariantOption {
        spell: spell.to_owned(),
        trigger,
        precast_pending_time_ms: precast,
        cost,
        elixir_production_stop_time_ms: 0,
    }
}

fn maiden() -> SpellVariant {
    SpellVariant::new(
        true,
        vec![
            option("MergeMaiden_Mounted", 60000, 1200, 6),
            option("MergeMaiden_Normal", 30000, 1200, 3),
        ],
    )
    .expect("options")
}

#[test]
fn free_hundredths() {
    assert_eq!(SpellVariant::free_hundredths(60178, MAX_MANA), 601);
    assert_eq!(SpellVariant::free_hundredths(59999, MAX_MANA), 599);
    assert_eq!(SpellVariant::free_hundredths(120000, MAX_MANA), 1000);
    assert_eq!(SpellVariant::free_hundredths(0, MAX_MANA), 0);
    assert_eq!(SpellVariant::free_hundredths(-50, MAX_MANA), 0);
}

#[test]
fn the_first_option_reached_else_the_last() {
    let maiden = maiden();
    assert_eq!(maiden.pick(60000, FULL_BAR_1X, MAX_MANA), 0);
    assert_eq!(maiden.pick(100000, FULL_BAR_1X, MAX_MANA), 0);
    assert_eq!(maiden.pick(59999, FULL_BAR_1X, MAX_MANA), 1);
    assert_eq!(maiden.pick(30000, FULL_BAR_1X, MAX_MANA), 1);
    assert_eq!(maiden.pick(10000, FULL_BAR_1X, MAX_MANA), 1);
    assert_eq!(maiden.pick(59999, FULL_BAR_3X, MAX_MANA), 1);
}

#[test]
fn the_projection() {
    let odd = option("MergeMaiden_Mounted", 59901, 1200, 6);
    let last = option("MergeMaiden_Normal", 30000, 1200, 3);
    let projects = SpellVariant::new(true, vec![odd.clone(), last.clone()]).expect("options");
    let plain = SpellVariant::new(false, vec![odd, last]).expect("options");
    assert_eq!(projects.pick(59900, FULL_BAR_3X, MAX_MANA), 0);
    assert_eq!(projects.pick(59900, FULL_BAR_1X, MAX_MANA), 1);
    assert_eq!(plain.pick(59900, FULL_BAR_3X, MAX_MANA), 1);
}
