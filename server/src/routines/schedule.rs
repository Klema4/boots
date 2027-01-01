//! When a routine runs next.

use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, TimeZone};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    Once,
    Daily,
    Weekly,
    Monthly,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    pub timezone: String,
    pub start: NaiveDate,
    pub times: Vec<String>,
    pub repeat: Repeat,
    #[serde(default)]
    pub weekdays: Vec<u32>,
    pub until: Option<NaiveDate>,
}

impl Schedule {
    pub fn next(&self, after: i64) -> Result<Option<i64>> {
        let tz: Tz = self.timezone.parse().context("Use an IANA timezone")?;
        let mut times = self
            .times
            .iter()
            .map(|t| NaiveTime::parse_from_str(t, "%H:%M"))
            .collect::<Result<Vec<_>, _>>()
            .context("Use HH:MM times")?;
        ensure!(!times.is_empty(), "Specify a time");
        times.sort();
        ensure!(
            self.until.is_none_or(|d| d >= self.start),
            "End date precedes start"
        );
        ensure!(
            self.weekdays.iter().all(|d| (1..=7).contains(d)),
            "Weekdays must be 1..7"
        );
        ensure!(
            (self.repeat == Repeat::Weekly) == !self.weekdays.is_empty(),
            "Specify weekdays only for weekly schedules"
        );
        let today = DateTime::from_timestamp(after, 0)
            .context("Invalid timestamp")?
            .with_timezone(&tz)
            .date_naive();
        let mut day = today.max(self.start);
        // Longest gap is a monthly 31st skipping a short month.
        for _ in 0..=62 {
            if self.until.is_some_and(|end| day > end)
                || (self.repeat == Repeat::Once && day > self.start)
            {
                return Ok(None);
            }
            let matches = match self.repeat {
                Repeat::Once | Repeat::Daily => true,
                Repeat::Weekly => self.weekdays.contains(&day.weekday().number_from_monday()),
                Repeat::Monthly => day.day() == self.start.day(),
            };
            if matches {
                for time in &times {
                    // Run once on a clock fold. A missing spring-forward time is skipped.
                    if let Some(at) = tz.from_local_datetime(&day.and_time(*time)).earliest()
                        && at.timestamp() > after
                    {
                        return Ok(Some(at.timestamp()));
                    }
                }
            }
            day = day.succ_opt().context("Invalid date")?;
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(s: &str) -> i64 {
        DateTime::parse_from_rfc3339(s).unwrap().timestamp()
    }
    fn schedule(repeat: Repeat, time: &str) -> Schedule {
        Schedule {
            timezone: "Europe/Prague".into(),
            start: "2026-01-31".parse().unwrap(),
            times: vec![time.into()],
            repeat,
            weekdays: vec![],
            until: None,
        }
    }

    #[test]
    fn prague_clock_changes() {
        let s = schedule(Repeat::Daily, "08:00");
        assert_eq!(
            s.next(at("2026-03-28T07:00:00Z")).unwrap(),
            Some(at("2026-03-29T06:00:00Z"))
        );
        let s = schedule(Repeat::Daily, "02:30");
        assert_eq!(
            s.next(at("2026-03-28T01:30:00Z")).unwrap(),
            Some(at("2026-03-30T00:30:00Z"))
        );
        assert_eq!(
            s.next(at("2026-10-25T00:30:00Z")).unwrap(),
            Some(at("2026-10-26T01:30:00Z"))
        );
    }

    #[test]
    fn repeat_dates_and_end() {
        let start = at("2026-01-31T07:00:00Z");
        let mut s = schedule(Repeat::Monthly, "08:00");
        assert_eq!(s.next(start).unwrap(), Some(at("2026-03-31T06:00:00Z")));
        s.repeat = Repeat::Weekly;
        assert!(s.next(start).is_err());
        s.weekdays = vec![1, 3];
        assert_eq!(s.next(start).unwrap(), Some(at("2026-02-02T07:00:00Z")));
        s.until = Some("2026-02-01".parse().unwrap());
        assert_eq!(s.next(start).unwrap(), None);
        let mut s = schedule(Repeat::Once, "08:00");
        s.times.push("09:00".into());
        assert_eq!(s.next(start).unwrap(), Some(start + 3600));
        assert_eq!(s.next(start + 3600).unwrap(), None);
    }
}
