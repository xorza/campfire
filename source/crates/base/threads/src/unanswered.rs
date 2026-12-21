use std::time::Duration;

/// A bounded wait ended with no answer: the worker is still at its job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unanswered {
    pub waited: Duration,
}
