//! `read_stats` (TD §5.8, §6.2): Duo reads the digest of recorded tasks.

use super::Engine;
use crate::event::Event;
use crate::time::Millis;
use crate::tool::{ErrorCode, ToolError, ToolOk, ToolResult};
use crate::usage::build_digest;

impl Engine {
    /// Where `read_stats` starts reading: while a review runs, from the answer of the review
    /// before it (so the tasks that raised its card are in); otherwise from the last answer.
    /// `None` when there is no such review: every retained row.
    fn stats_cutoff(&self) -> Option<Millis> {
        let answered = &self.review_answers;
        let skip = usize::from(self.open_review.is_some()) + 1;
        answered.len().checked_sub(skip).map(|i| answered[i])
    }

    /// `read_stats`: the digest as JSON, refused while recording is off.
    pub(super) fn read_stats(&mut self, since_review: bool, out: &mut Vec<Event>) -> ToolResult {
        if !self.settings.record_usage {
            return Err(ToolError::new(
                ErrorCode::RecordingOff,
                "usage recording is off: there are no figures to read",
            ));
        }
        let since = if since_review {
            self.stats_cutoff()
        } else {
            None
        };
        let Some(rows) = self.usage_write(out, |store| store.load_usage(since)) else {
            return Err(ToolError::new(
                ErrorCode::Refused,
                "couldn't read the recorded usage",
            ));
        };
        let digest = build_digest(&rows.raw, &rows.summaries, &rows.proposals, &rows.counters);
        serde_json::to_string(&digest)
            .map(|digest| ToolOk::Stats { digest })
            .map_err(|e| ToolError::new(ErrorCode::Refused, format!("couldn't encode: {e}")))
    }
}

#[cfg(test)]
mod tests;
