//! `read_stats` (TD §5.8, §6.2): Duo reads the digest of recorded tasks.

use super::Engine;
use crate::event::Event;
use crate::tool::{ErrorCode, ToolError, ToolOk, ToolResult};
use crate::usage::build_digest;

impl Engine {
    /// `read_stats`: the digest as JSON. Refused while recording is off, and outside a review you
    /// approved: approving it is the consent to hand the figures to Duo.
    pub(super) fn read_stats(&mut self, since_review: bool, out: &mut Vec<Event>) -> ToolResult {
        if !self.settings.record_usage {
            return Err(ToolError::new(
                ErrorCode::RecordingOff,
                "usage recording is off: there are no figures to read",
            ));
        }
        let Some(review) = &self.open_review else {
            return Err(ToolError::new(
                ErrorCode::NoReview,
                "read_stats works only while a review you approved is open",
            ));
        };
        let since = if since_review { review.since } else { None };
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
