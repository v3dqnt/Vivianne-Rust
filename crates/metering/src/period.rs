//! Billing periods and days, in UTC. The server's clock decides, never a device's. A paid plan's period comes from the
//! payment provider; `utc_month` is for people with none (the free tier).

use serde::{Deserialize, Serialize};

const DAY: u64 = 86_400;

/// A span of time, `start` included and `end` excluded, in seconds since the epoch (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Period {
    pub start: u64,
    pub end: u64,
}

impl Period {
    #[must_use]
    pub fn contains(&self, at: u64) -> bool {
        self.start <= at && at < self.end
    }

    /// The calendar month (UTC) that holds `at`.
    #[must_use]
    pub fn utc_month(at: u64) -> Period {
        let (year, month, _) = civil_from_days(at / DAY);
        let (next_year, next_month) = if month == 12 {
            (year + 1, 1)
        } else {
            (year, month + 1)
        };
        Period {
            start: days_from_civil(year, month, 1) * DAY,
            end: days_from_civil(next_year, next_month, 1) * DAY,
        }
    }
}

/// The UTC day number (days since the epoch) that holds `at`.
#[must_use]
pub fn day_of(at: u64) -> u64 {
    at / DAY
}

// Howard Hinnant's civil-calendar algorithms, on days since 1970-01-01.
fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

fn days_from_civil(year: u64, month: u64, day: u64) -> u64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year / 400;
    let yoe = year - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    // Day numbers worked out by hand: 2026-01-01 is day 20454, so 2026-12-01 is 20454 + 334, and 2027-01-01 is 20819.
    #[test]
    fn a_month_runs_from_its_first_second_to_the_next_months() {
        let mid = 20_788 * DAY + 17 * DAY + 3600;
        assert_eq!(
            Period::utc_month(mid),
            Period {
                start: 20_788 * DAY,
                end: 20_819 * DAY
            }
        );
        assert_eq!(Period::utc_month(20_788 * DAY).start, 20_788 * DAY);
        assert_eq!(Period::utc_month(20_819 * DAY - 1).end, 20_819 * DAY);
    }

    #[test]
    fn a_leap_february_has_twenty_nine_days() {
        // 2028-01-01 is day 21184; February starts 31 days later and March 29 days after that.
        let february = Period::utc_month(21_215 * DAY + 5);
        assert_eq!(
            february,
            Period {
                start: 21_215 * DAY,
                end: 21_244 * DAY
            }
        );
    }

    #[test]
    fn an_end_is_not_inside_its_period() {
        let p = Period { start: 10, end: 20 };
        assert!(p.contains(10) && p.contains(19) && !p.contains(20) && !p.contains(9));
    }
}
