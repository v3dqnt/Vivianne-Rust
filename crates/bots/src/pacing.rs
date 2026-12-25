//! When a bot may speak without being asked. Answers to the person are not paced.

/// Unprompted messages in a day, unless the bot says otherwise.
pub const PER_DAY: u32 = 3;
/// Quiet from this minute of the person's day until [`QUIET_TO`].
pub const QUIET_FROM: u32 = 22 * 60;
pub const QUIET_TO: u32 = 8 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Say {
    Now,
    /// Keep it, and ask again later.
    Hold,
    /// It was said already.
    Drop,
}

/// `minute` is the minute of the day where the person is.
#[must_use]
pub fn may_speak(minute: u32, said_today: u32, per_day: u32, repeated: bool) -> Say {
    if repeated {
        Say::Drop
    } else if !(QUIET_TO..QUIET_FROM).contains(&minute) || said_today >= per_day {
        Say::Hold
    } else {
        Say::Now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_hours_cross_midnight_and_hold() {
        for minute in [QUIET_FROM, 0, QUIET_TO - 1] {
            assert_eq!(may_speak(minute, 0, PER_DAY, false), Say::Hold, "{minute}");
        }
        for minute in [QUIET_TO, QUIET_FROM - 1] {
            assert_eq!(may_speak(minute, 0, PER_DAY, false), Say::Now, "{minute}");
        }
        assert_eq!(may_speak(700, PER_DAY, PER_DAY, false), Say::Hold);
        assert_eq!(may_speak(700, 0, PER_DAY, true), Say::Drop);
    }
}
