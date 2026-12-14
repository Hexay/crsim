//! What one targeting visit asks the rest of the tick to do: resume moving, plan a route. The
//! route preparer is the `route_preparer` flag plus the host's `TargetViews::prepare_route`.

use super::target_view::TargetViews;
use super::targeting_state::TargetingState;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TargetingOutcome {
    pub resume_requested: bool,
    pub route_preparation_requested: bool,
    /// Whether a route preparer is set.
    pub route_preparer: bool,
}

impl TargetingOutcome {
    pub fn request_route_preparation(&mut self, host: &mut impl TargetViews, t: &TargetingState) {
        self.route_preparation_requested = true;
        if self.route_preparer {
            host.prepare_route(t);
        }
    }

    pub fn clear(&mut self) {
        self.resume_requested = false;
        self.route_preparation_requested = false;
    }
}
