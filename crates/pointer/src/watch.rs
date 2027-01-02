//! Did the person take the mouse back? Watched while a model is acting: if the pointer is somewhere the model did not
//! put it, the run stops.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Five pixels (never less than six): for a trackpad or a steady hand.
    Sensitive,
    /// Ten pixels. The default on Windows.
    Standard,
    /// Sixteen, and slow drift is forgiven (a stick), up to 64 pixels from where it started.
    Controller,
}

/// How far the pointer may be from where it was put before it is the person's.
#[must_use]
pub fn limit(mode: Mode) -> f64 {
    match mode {
        Mode::Sensitive => 5.0_f64,
        Mode::Standard => 10.0,
        Mode::Controller => 16.0,
    }
    .max(6.0)
}

#[derive(Debug)]
pub struct Watch {
    mode: Mode,
    origin: Option<(f64, f64)>,
    anchor: (f64, f64),
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

impl Watch {
    #[must_use]
    pub fn new(mode: Mode) -> Watch {
        Watch {
            mode,
            origin: None,
            anchor: (0.0, 0.0),
        }
    }

    /// The pointer is at `point`, `dt_ms` after the last sample. True when the person has taken over.
    pub fn moved(&mut self, point: (f64, f64), dt_ms: f64) -> bool {
        let Some(origin) = self.origin else {
            self.origin = Some(point);
            self.anchor = point;
            return false;
        };
        let limit = limit(self.mode);
        if distance(self.anchor, point) > limit {
            return true;
        }
        if self.mode == Mode::Controller {
            if distance(origin, point) > 64.0 {
                return true;
            }
            // One pixel per 40 ms of the slow drift of a stick is forgiven: the anchor follows the pointer.
            let offset = distance(self.anchor, point);
            if offset > 0.0 {
                let fraction = ((dt_ms.clamp(0.0, 150.0) / 40.0) / offset).min(1.0);
                self.anchor = (
                    self.anchor.0 + (point.0 - self.anchor.0) * fraction,
                    self.anchor.1 + (point.1 - self.anchor.1) * fraction,
                );
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_sample_is_where_the_pointer_started() {
        let mut watch = Watch::new(Mode::Standard);
        assert!(!watch.moved((500.0, 500.0), 0.0));
        assert!(!watch.moved((500.0, 500.0), 45.0));
    }

    #[test]
    fn standard_allows_ten_pixels_and_no_more() {
        let mut watch = Watch::new(Mode::Standard);
        watch.moved((100.0, 100.0), 0.0);
        assert!(!watch.moved((106.0, 108.0), 45.0), "exactly 10 away");
        assert!(watch.moved((100.0, 111.0), 45.0));
    }

    #[test]
    fn sensitive_is_six_pixels_never_less() {
        let mut watch = Watch::new(Mode::Sensitive);
        watch.moved((0.0, 0.0), 0.0);
        assert!(!watch.moved((6.0, 0.0), 45.0));
        assert!(watch.moved((6.5, 0.0), 45.0));
    }

    #[test]
    fn a_controller_may_drift_slowly_but_not_far() {
        let mut watch = Watch::new(Mode::Controller);
        watch.moved((0.0, 0.0), 0.0);
        // One pixel per 40 ms is within the forgiven drift, however long it goes on (up to 64 from the start).
        let mut x = 0.0;
        for _ in 0..50 {
            x += 1.0;
            assert!(!watch.moved((x, 0.0), 40.0), "drifted to {x}");
        }
        assert!(
            watch.moved((70.0, 0.0), 40.0),
            "more than 64 from where it started"
        );
    }

    #[test]
    fn a_controller_jump_is_a_takeover() {
        let mut watch = Watch::new(Mode::Controller);
        watch.moved((0.0, 0.0), 0.0);
        assert!(watch.moved((17.0, 0.0), 40.0));
    }
}
