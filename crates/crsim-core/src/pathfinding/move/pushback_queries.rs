//! What a pushback request asks of the entity it would push beyond its position, flags, state and
//! movement component.

use super::pushback_request::MAX_PUSHBACK_LENGTH;

pub trait PushbackQueries {
    fn ignores_pushback(&self) -> bool;

    fn buff_refuses_pushback(&self) -> bool {
        false
    }

    fn hidden(&self) -> bool {
        false
    }

    fn dash_windup_ms(&self) -> i32 {
        0
    }

    fn resume_dash_windup(&mut self) {}

    fn max_pushback_length(&self) -> i32 {
        MAX_PUSHBACK_LENGTH
    }
}
