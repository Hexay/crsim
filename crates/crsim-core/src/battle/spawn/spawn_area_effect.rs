//! An area-effect spawn row: the area effect, its source, offsets, the location class's point
//! and the action run on what it spawns; its start (`me` is the action's ref).
use serde::Serialize;

use super::spawn_host;
use super::spawn_perform::{located_x, located_y};
use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::row_action;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::functions::IntSupplier;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::pathfinding::grid_entities::EntityRef;

/// A location row's AbsoluteX/Y, RelativeX/Y and MirroredX/Y (17.456 only, no position expression).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Place {
    pub absolute: [i32; 2],
    pub relative: [i32; 2],
    pub mirrored: [i32; 2],
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "SpawnAreaEffect", rename_all = "camelCase")]
pub struct SpawnAreaEffect {
    pub row: ActionRow,
    pub area_effect: String,
    pub parent_go_as_source: bool,
    pub offset_x: i32,
    pub offset_y: i32,
    pub x: Option<IntSupplier>,
    pub y: Option<IntSupplier>,
    pub on_spawned: Option<String>,
    pub share_context: bool,
    /// IsEnemy (17.456 only): the area effect takes the opponent's side.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_enemy: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
}

impl SpawnAreaEffect {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        row: ActionRow,
        area_effect: String,
        parent_go_as_source: bool,
        offset_x: i32,
        offset_y: i32,
        x: Option<IntSupplier>,
        y: Option<IntSupplier>,
        on_spawned: Option<String>,
        share_context: bool,
        is_enemy: bool,
    ) -> Self {
        SpawnAreaEffect {
            row,
            area_effect,
            parent_go_as_source,
            offset_x,
            offset_y,
            x,
            y,
            on_spawned,
            share_context,
            is_enemy,
            place: None,
        }
    }

    pub fn with_place(mut self, place: Option<Place>) -> Self {
        self.place = place;
        self
    }

    /// The :147/:152 overloads pass null for the missing arguments. Every slot is
    /// a SpawnHost, so the "cannot spawn" refusal never fires.
    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = holder;
        let source = if self.parent_go_as_source {
            owner
        } else if let Some(cause) = instigator {
            cause
        } else {
            crate::refuse!("{} has no source to spawn from", row_action::name(&self.row))
        };
        let name = row_action::name(&self.row);
        if let Some(place) = self.place {
            self.spawn_placed(w, owner, name, source, place);
            return None;
        }
        if self.x.is_some() || self.on_spawned.is_some() {
            let x = self.x.as_ref().map(|x| x.get_as_int(w));
            let y = self.y.as_ref().map(|y| y.get_as_int(w));
            let phase = action_holder::pass_phase(w, holder);
            spawn_host::spawn_area_effect_at(
                w,
                owner,
                name,
                &self.area_effect,
                source,
                x,
                y,
                self.offset_x,
                self.offset_y,
                self.on_spawned.as_deref(),
                if self.share_context { context } else { None },
                phase,
                self.is_enemy,
            );
            return None;
        }
        let phase = action_holder::pass_phase(w, holder);
        spawn_host::spawn_area_effect(
            w,
            owner,
            name,
            &self.area_effect,
            source,
            self.offset_x,
            self.offset_y,
            phase,
            self.is_enemy,
        );
        None
    }

    /// libg ActionSpawn_execute (0x11c1b74) places an area effect by the holder: start x/y
    /// (0x11c5314/0x11c540c) of the holder, then OffsetX and the holder's side sign times OffsetY.
    fn spawn_placed(&self, w: &mut BattleWorld, owner: EntityRef, name: &str, source: EntityRef, place: Place) {
        if !matches!(w.slot(owner), Slot::Tower(_) | Slot::Character(_) | Slot::AreaEffect(_))
            || self.on_spawned.is_some()
        {
            crate::refuse!(
                "{} places {} by a column from a projectile or owner, or runs an action on it, which is not modelled",
                spawn_host::name(w, owner),
                self.area_effect
            );
        }
        let side = spawn_host::side(w, owner);
        let flag = if w.team_vs_team() { side & 1 } else { side };
        let (hx, hy) = (spawn_host::x(w, owner), spawn_host::y(w, owner));
        let [ax, ay] = place.absolute;
        let [rx, ry] = place.relative;
        let [mx, my] = place.mirrored;
        let x = located_x([ax, rx, mx], || None, || (hx, flag));
        let y = located_y([ay, ry, my], || None, || (hy, flag));
        let phase = action_holder::pass_phase(w, owner);
        w.spawn_area_effect_at(
            owner,
            name,
            &self.area_effect,
            source,
            x,
            y,
            self.offset_x,
            self.offset_y,
            phase,
            self.is_enemy,
        );
    }
}
