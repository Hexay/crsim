//! The state a card's unit starts in and how long it waits before deploying.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InitialDelay {
    pub state: i32,
    pub wait_ms: i32,
}

impl InitialDelay {
    pub const WAITING: i32 = 11;
    pub const DEPLOYING: i32 = 4;

    pub fn select(
        index: i32,
        primary_count: i32,
        deploy_time_ms: i32,
        summon_delay_ms: i32,
        secondary_delay_ms: i32,
        first_unit_is_building: bool,
        list_delay_ms: i32,
    ) -> InitialDelay {
        if deploy_time_ms < 1 {
            return InitialDelay {
                state: -1,
                wait_ms: -1,
            };
        }
        if list_delay_ms >= 1 {
            return InitialDelay {
                state: Self::WAITING,
                wait_ms: list_delay_ms,
            };
        }
        if summon_delay_ms >= 1 && first_unit_is_building {
            return InitialDelay {
                state: Self::WAITING,
                wait_ms: summon_delay_ms,
            };
        }
        if index != 0 && summon_delay_ms >= 1 {
            return InitialDelay {
                state: Self::WAITING,
                wait_ms: summon_delay_ms * index,
            };
        }
        if secondary_delay_ms >= 1 && index >= primary_count {
            return InitialDelay {
                state: Self::WAITING,
                wait_ms: secondary_delay_ms * (index - primary_count + 1),
            };
        }
        InitialDelay {
            state: Self::DEPLOYING,
            wait_ms: -1,
        }
    }
}
