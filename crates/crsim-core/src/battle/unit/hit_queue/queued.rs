//! The queued hit records and the sealed `QueuedHit` they make.
//! Entity fields are EntityRefs (a TargetView is its entity's ref).

use crate::battle::action::damage_type::DamageType;
use crate::battle::action::action_ref::TreeId;
use crate::battle::action::take_damage::Damage;
use crate::battle::unit::area_damage_type::AreaDamageType;
use crate::battle::unit::buff_instance::BuffInstance;

use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug)]
pub struct TypedHit {
    pub source: Option<EntityRef>,
    pub target: EntityRef,
    /// None for an area effect's damage (`queueAreaDamage`).
    pub kind: Option<DamageType>,
    pub amount: i32,
    pub direction_x: i32,
    pub direction_y: i32,
    pub area_source: Option<EntityRef>,
    pub area_damage: Option<AreaDamageType>,
    /// The adopted tree `kind`'s action ids belong to; None
    /// from a queue whose caller has no adopted tree, whose type's actions then refuse at the drain.
    pub tree: Option<TreeId>,
    /// Client 17.456: an area hit's target DamageReduction percent at the pulse
    /// (`HitQueue::reduction_at_queue`).
    pub pulse_reduction: Option<i32>,
}

impl TypedHit {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        source: Option<EntityRef>,
        target: EntityRef,
        kind: Option<DamageType>,
        tree: Option<TreeId>,
        amount: i32,
        direction_x: i32,
        direction_y: i32,
        area_source: Option<EntityRef>,
    ) -> Self {
        TypedHit {
            source, target, kind, amount, direction_x, direction_y, area_source, area_damage: None, tree,
            pulse_reduction: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DirectHitDue {
    pub attacker: Option<EntityRef>,
    pub target: EntityRef,
    pub damage: i32,
    pub direction_x: i32,
    pub direction_y: i32,
    pub side: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct ReflectedHitDue {
    pub reflecting: EntityRef,
    pub attacker: EntityRef,
    pub source: EntityRef,
    pub struck: EntityRef,
    pub hit_speed: i32,
    pub level: i32,
    pub damage: i32,
    pub direction_x: i32,
    pub direction_y: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct AreaHitDue {
    pub attacker: EntityRef,
    pub victim: EntityRef,
    pub damage: i32,
    pub hit_id: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct TetherHitDue {
    pub owner: EntityRef,
    pub victim: EntityRef,
    pub damage: i32,
    pub direction_x: i32,
    pub direction_y: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct CarriedPushHitDue {
    pub attacker: Option<EntityRef>,
    pub target: EntityRef,
    pub damage: i32,
    pub direction_x: i32,
    pub direction_y: i32,
    pub no_counter: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ProjectileAreaHitDue {
    pub projectile: EntityRef,
    pub victim: EntityRef,
    pub damage: i32,
    pub hit_id: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct ProjectileHitDue {
    pub projectile: EntityRef,
    pub target: EntityRef,
    pub damage: i32,
    pub hit_id: i32,
    pub direction_x: i32,
    pub direction_y: i32,
}

/// A buff's heal tick, queued at its visit (`HitQueue::buff_heals_queued`).
#[derive(Clone, Debug)]
pub struct BuffHealDue {
    pub target: EntityRef,
    pub buff: BuffInstance,
    pub heal: i32,
}

#[derive(Clone, Debug)]
pub struct BuffHitDue {
    pub target: EntityRef,
    /// Gotcha: the event renders it as it stands at the drain
    /// (possibly removed from the target's list by then); here it is found by key.
    pub buff_key: String,
    /// The instance as it was queued, rendered when the carrier no longer lists the key.
    pub buff: BuffInstance,
    pub damage: i32,
    /// A SpawnHost, as the instance held it when the hit was queued.
    pub source: Option<EntityRef>,
    pub side: i32,
    /// The target's DamageReduction at the buff's visit (`HitQueue::reduction_at_queue`).
    pub queued_reduction: Option<i32>,
}

#[derive(Clone, Copy, Debug)]
pub struct CaptureHitDue {
    pub owner: EntityRef,
    pub unit: EntityRef,
    pub damage: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct CircleKillDue {
    pub target: EntityRef,
    pub radius: i32,
    pub amount: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct KamikazeKillDue {
    pub unit: EntityRef,
    pub amount: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct KamikazeDrainDue {
    pub unit: EntityRef,
    pub damage: i32,
}

/// An action heal whose amount was read when the action started (`HitQueue.late_drain`).
#[derive(Clone, Copy, Debug)]
pub struct ActionHealDue {
    pub owner: EntityRef,
    pub amount: i32,
    pub max_over_heal_percent: i32,
    pub king_tower: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ActionKillDue {
    pub target: EntityRef,
    pub killer: Option<EntityRef>,
    pub amount: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct ClearingKillDue {
    pub target: EntityRef,
    pub amount: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct TravellingHitDue {
    pub projectile: EntityRef,
    pub target: EntityRef,
    pub damage: i32,
    pub hit_id: i32,
    pub direction_x: i32,
    pub direction_y: i32,
    pub deflection: bool,
}

#[derive(Clone, Debug)]
pub struct ActionDamageDue {
    pub source: Option<EntityRef>,
    pub area_source: Option<EntityRef>,
    pub projectile_source: Option<EntityRef>,
    pub target: EntityRef,
    pub damage: Damage,
    pub added: i32,
    pub direction_x: i32,
    pub direction_y: i32,
    /// The target's DamageReduction when the hit was queued (`HitQueue::reduction_at_queue`).
    pub queued_reduction: Option<i32>,
}

#[derive(Clone, Debug)]
pub enum QueuedHit {
    Typed(TypedHit),
    Direct(DirectHitDue),
    Reflected(ReflectedHitDue),
    Area(AreaHitDue),
    Tether(TetherHitDue),
    CarriedPush(CarriedPushHitDue),
    ProjectileArea(ProjectileAreaHitDue),
    Projectile(ProjectileHitDue),
    Travelling(TravellingHitDue),
    ActionDamage(ActionDamageDue),
    Buff(BuffHitDue),
    Capture(CaptureHitDue),
    CircleKill(CircleKillDue),
    KamikazeKill(KamikazeKillDue),
    KamikazeDrain(KamikazeDrainDue),
    ActionKill(ActionKillDue),
    ClearingKill(ClearingKillDue),
    ActionHeal(ActionHealDue),
    BuffHeal(BuffHealDue),
}

impl QueuedHit {
    /// A heal, which a 17.456 drain deals before the hits (`HitQueue::heals_drain_first`).
    pub fn is_heal(&self) -> bool {
        matches!(self, QueuedHit::ActionHeal(_) | QueuedHit::BuffHeal(_))
    }
}
