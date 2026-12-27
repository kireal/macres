use super::{DAY, MINUTE};

pub(super) const USAGE: &str = "\
MacRes · Swarm hosts and local history

  macres swarm hosts [--json]
  macres swarm add TARGET [--label NAME] [--source auto|windows-wsl] [--dry-run] [--json]
  macres swarm containers TARGET --state on|off [--source auto|windows-wsl] [--dry-run] [--json]
  macres swarm remove TARGET [--source auto|windows-wsl] [--dry-run] [--json]

  macres swarm [load] [--since 15m] [--host NAME] [--json]
  macres swarm now [--json]
  macres swarm place [--cores N] [--ram-gib N] [--disk-gib N] [--since 15m]
                     [--min-coverage PERCENT] [--json]
  macres swarm top [--since 60m] [--host NAME] [--json]
  macres swarm report [--since 7d] [--until YYYY-MM-DD] [--by minute|hour|day] [--json]
  macres swarm runs [--since 7d] [--json]
  macres swarm sessions [--since 7d] [--host NAME] [--json]

Add and remove change saved SSH targets. Running MacRes picks up changes
when monitoring. Remove keeps recorded history. Use --dry-run to preview.
Container detail is off by default. It collects only when that machine is open.
All commands support --json and --private. --host accepts a display name or #ID.
Use m, h or d for minutes, hours or days. Reports use UTC bucket boundaries.
--until ends a report just before the specified UTC day.
Load is weighted by observed time. Coverage excludes pauses and missed intervals.
Placement compares fresh CPU and requested RAM and system volume space with
recent headroom. --min-coverage requires 0–100% observation time for each.
Top lists sampled leaders only. No query initiates a connection or starts MacRes.
Run macres settings --help to configure the dashboard, sampling and history.

Viewer controls use the running app. Run macres viewer --help.";

#[derive(PartialEq, Eq, Debug, Copy, Clone)]
pub(super) enum Action {
    Load,
    Now,
    Place,
    Top,
    Report,
    Runs,
    Sessions,
}
impl Action {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Load => "load",
            Self::Now => "now",
            Self::Place => "place",
            Self::Top => "top",
            Self::Report => "report",
            Self::Runs => "runs",
            Self::Sessions => "sessions",
        }
    }
}

pub(super) struct Options {
    pub(super) action: Action,
    pub(super) since: i64,
    pub(super) width: i64,
    pub(super) host: Option<String>,
    pub(super) json: bool,
    pub(super) private: bool,
    pub(super) need: [f64; 3],
    pub(super) coverage: f64,
    pub(super) until: Option<i64>,
}

impl Options {
    pub(super) fn parse(args: &[String], now: i64) -> Result<Self, &'static str> {
        let mut input = args.iter().map(String::as_str).peekable();
        let action = match input.peek().copied() {
            Some("now") => Action::Now,
            Some("top") => Action::Top,
            Some("place") => Action::Place,
            Some("runs") => Action::Runs,
            Some("sessions") => Action::Sessions,
            Some("report") => Action::Report,
            Some(s) if !s.starts_with('-') && s != "load" => return Err("Unknown Swarm command."),
            _ => Action::Load,
        };
        if input.peek().is_some_and(|s| !s.starts_with('-')) {
            input.next();
        }
        let mut opt = Self {
            action,
            since: match action {
                Action::Runs | Action::Sessions | Action::Report => 7 * DAY,
                Action::Top => 60 * MINUTE,
                _ => 15 * MINUTE,
            },
            width: 60 * MINUTE,
            host: None,
            json: false,
            private: false,
            need: [0.; 3],
            coverage: 0.,
            until: None,
        };
        while let Some(flag) = input.next() {
            let mut value = || input.next().ok_or("Missing option value.");
            match flag {
                "--json" => opt.json = true,
                "--private" => opt.private = true,
                "--host" if action != Action::Runs => {
                    let name = value()?.trim();
                    if name.is_empty() || name.starts_with("--") {
                        return Err("Provide a display name or #ID.");
                    }
                    opt.host = Some(name.to_lowercase());
                }
                "--since" if action != Action::Now => {
                    let s = value()?;
                    let (n, unit) = if let Some(v) = s.strip_suffix('d') {
                        (v, DAY)
                    } else if let Some(v) = s.strip_suffix('h') {
                        (v, 60 * MINUTE)
                    } else {
                        (s.strip_suffix('m').unwrap_or(s), MINUTE)
                    };
                    opt.since = n
                        .parse::<i64>()
                        .ok()
                        .and_then(|n| n.checked_mul(unit))
                        .filter(|n| (MINUTE..=3650 * DAY).contains(n))
                        .ok_or("Choose a duration from 1m to 3650d.")?;
                }
                "--until" if action == Action::Report => {
                    opt.until =
                        Some(midnight(value()?).filter(|end| *end <= now).ok_or(
                            "Choose an existing UTC date in YYYY-MM-DD format, up to today.",
                        )?);
                }
                "--min-coverage" if action == Action::Place => {
                    opt.coverage = value()?
                        .parse::<f64>()
                        .ok()
                        .filter(|v| (0.0..=100.0).contains(v))
                        .ok_or("Choose a percentage from 0 to 100 for --min-coverage.")?;
                }
                "--by" if action == Action::Report => {
                    opt.width = match value()? {
                        "minute" => MINUTE,
                        "hour" => 60 * MINUTE,
                        "day" => DAY,
                        _ => return Err("Choose minute, hour or day."),
                    }
                }
                "--cores" | "--ram-gib" | "--disk-gib" if action == Action::Place => {
                    let i = match flag {
                        "--cores" => 0,
                        "--ram-gib" => 1,
                        _ => 2,
                    };
                    opt.need[i] = value()?
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite() && (0.0..=1e9).contains(v))
                        .ok_or("Resource thresholds must be nonnegative finite numbers.")?;
                }
                _ => return Err("Unknown option for this command. Run macres swarm --help."),
            }
        }
        if action == Action::Top && opt.since > 7 * DAY {
            return Err("Process history covers the past 7 days.");
        }
        if action == Action::Report
            && (opt.since / opt.width > 10_080
                || (opt.width == MINUTE && opt.until.unwrap_or(now) - opt.since < now - 30 * DAY))
        {
            return Err(
                "Choose a shorter interval or a coarser report, up to 10080 buckets per host.",
            );
        }
        Ok(opt)
    }
}

// Convert a UTC calendar date without implicitly applying the user's
// local time zone or normalizing invalid dates into the next month.
fn midnight(s: &str) -> Option<i64> {
    if s.len() != 10
        || !s.is_ascii()
        || &s[4..5] != "-"
        || &s[7..8] != "-"
        || !s[..4]
            .bytes()
            .chain(s[5..7].bytes())
            .chain(s[8..].bytes())
            .all(|ch| ch.is_ascii_digit())
    {
        return None;
    }
    let year: i64 = s[..4].parse().ok()?;
    let month: usize = s[5..7].parse().ok()?;
    let day: i64 = s[8..].parse().ok()?;
    let leaps = |y: i64| y / 4 - y / 100 + y / 400;
    let february = 28 + leaps(year) - leaps(year - 1);
    let months = [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if year < 1970 || !(1..=12).contains(&month) || !(1..=months[month - 1]).contains(&day) {
        return None;
    }
    let days = (year - 1970) * 365 + leaps(year - 1) - leaps(1969)
        + months[..month - 1].iter().sum::<i64>()
        + day
        - 1;
    Some(days * DAY)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exclusive_dates_reject_invalid_utf8_boundaries_and_bad_leap_days() {
        assert_eq!(midnight("1970-01-01"), Some(0));
        assert_eq!(midnight("2027-07-02"), Some(21_001 * DAY));
        assert_eq!(midnight("2000-02-29"), Some(11_016 * DAY));
        for value in [
            "1900-02-29",
            "2100-02-29",
            "2025-02-29",
            "2025-02-00",
            "0000-01-01",
            "2000-01-+1",
            "200中-01-a",
            "2000+01+12",
        ] {
            assert!(midnight(value).is_none(), "{value}");
        }
    }
}
