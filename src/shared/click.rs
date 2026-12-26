use std::time::{Duration, Instant};

/// Tracks repeated clicks on comparable targets to detect double-clicks.
#[derive(Debug, Clone)]
pub struct ClickTracker<T: PartialEq> {
    pub last_target: Option<T>,
    pub last_time: Option<Instant>,
}

impl<T: PartialEq> Default for ClickTracker<T> {
    fn default() -> Self {
        Self {
            last_target: None,
            last_time: None,
        }
    }
}

impl<T: PartialEq> ClickTracker<T> {
    /// Registers a click on `target` and returns `true` if it forms a double-click within `threshold`.
    pub fn register_click(&mut self, target: T, threshold: Duration) -> bool {
        let now = Instant::now();
        let is_double = self.last_target.as_ref() == Some(&target)
            && self
                .last_time
                .is_some_and(|prev| now.saturating_duration_since(prev) <= threshold);
        self.last_target = Some(target);
        self.last_time = Some(now);
        is_double
    }

    pub fn clear(&mut self) {
        self.last_target = None;
        self.last_time = None;
    }
}
