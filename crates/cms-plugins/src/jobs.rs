//! Cron scheduling helpers for plugin jobs.
use chrono::{DateTime, Utc};
use cron::Schedule;
use std::str::FromStr;

/// Accepts 5-field (min hour dom mon dow) or 6/7-field (with seconds) cron expressions.
pub fn parse_schedule(expr: &str) -> Result<Schedule, String> {
    let fields = expr.split_whitespace().count();
    let full = match fields {
        5 => format!("0 {expr}"),
        6 | 7 => expr.to_string(),
        _ => return Err(format!("invalid cron expression '{expr}' (expected 5 fields)")),
    };
    Schedule::from_str(&full).map_err(|e| format!("invalid cron expression '{expr}': {e}"))
}

pub fn next_after(expr: &str, after: DateTime<Utc>) -> Option<DateTime<Utc>> {
    parse_schedule(expr).ok()?.after(&after).next()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses() {
        assert!(parse_schedule("*/10 * * * *").is_ok());
        assert!(parse_schedule("0 0 * * * *").is_ok());
        assert!(parse_schedule("nonsense").is_err());
        assert!(next_after("*/10 * * * *", Utc::now()).is_some());
    }
}
