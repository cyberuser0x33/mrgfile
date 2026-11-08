//! Pausable monotonic stopwatch and duration formatting for `Execution-Time`.

use std::time::{Duration, Instant};

/// Monotonic stopwatch that can be paused (interactive prompts, downloads).
#[derive(Debug)]
pub struct Stopwatch {
    accumulated: Duration,
    started: Option<Instant>,
    laps: Vec<(&'static str, Duration)>,
    last_lap_total: Duration,
}

impl Stopwatch {
    pub fn start() -> Self {
        Self {
            accumulated: Duration::ZERO,
            started: Some(Instant::now()),
            laps: Vec::new(),
            last_lap_total: Duration::ZERO,
        }
    }

    pub fn pause(&mut self) {
        if let Some(t) = self.started.take() {
            self.accumulated += t.elapsed();
        }
    }

    pub fn resume(&mut self) {
        if self.started.is_none() {
            self.started = Some(Instant::now());
        }
    }

    /// Runs `f` with the stopwatch paused.
    pub fn paused<T>(&mut self, f: impl FnOnce() -> T) -> T {
        self.pause();
        let out = f();
        self.resume();
        out
    }

    /// Total running time (paused intervals excluded).
    pub fn elapsed(&self) -> Duration {
        self.accumulated + self.started.map_or(Duration::ZERO, |t| t.elapsed())
    }

    /// Records the running time since the previous lap under `name`.
    pub fn lap(&mut self, name: &'static str) {
        let total = self.elapsed();
        self.laps.push((name, total.saturating_sub(self.last_lap_total)));
        self.last_lap_total = total;
    }

    pub fn laps(&self) -> &[(&'static str, Duration)] {
        &self.laps
    }
}

/// Formats a duration for the `Execution-Time:` line.
///
/// * `< 10 000 ms`  -> milliseconds, one decimal only when non-zero: `5670 ms`, `9998.7 ms`
/// * `< 60 s`       -> seconds with one decimal: `12.3 s`
/// * `>= 60 s`      -> `1 m 12.3 s`
///
/// Rounding is done once, in integer arithmetic, so boundaries never print
/// values such as `10000 ms` or `60.0 s`.
pub fn format_duration(d: Duration) -> String {
    let nanos = d.as_nanos();
    let tenth_ms = (nanos + 50_000) / 100_000; // rounded to 0.1 ms
    if tenth_ms < 100_000 {
        let whole = tenth_ms / 10;
        let frac = tenth_ms % 10;
        return if frac == 0 { format!("{whole} ms") } else { format!("{whole}.{frac} ms") };
    }
    let tenth_s = (nanos + 50_000_000) / 100_000_000; // rounded to 0.1 s
    if tenth_s < 600 {
        format!("{}.{} s", tenth_s / 10, tenth_s % 10)
    } else {
        let minutes = tenth_s / 600;
        let rest = tenth_s % 600;
        format!("{minutes} m {}.{} s", rest / 10, rest % 10)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(v: f64) -> Duration {
        Duration::from_secs_f64(v / 1000.0)
    }

    #[test]
    fn milliseconds() {
        assert_eq!(format_duration(Duration::ZERO), "0 ms");
        assert_eq!(format_duration(ms(0.4)), "0.4 ms");
        assert_eq!(format_duration(Duration::from_millis(5670)), "5670 ms");
        assert_eq!(format_duration(ms(9998.7)), "9998.7 ms");
    }

    #[test]
    fn boundary_ms_to_s() {
        assert_eq!(format_duration(ms(9999.9)), "9999.9 ms");
        assert_eq!(format_duration(ms(9999.96)), "10.0 s");
        assert_eq!(format_duration(Duration::from_millis(10_000)), "10.0 s");
    }

    #[test]
    fn seconds() {
        assert_eq!(format_duration(Duration::from_millis(12_300)), "12.3 s");
        assert_eq!(format_duration(Duration::from_millis(59_940)), "59.9 s");
    }

    #[test]
    fn boundary_s_to_m() {
        assert_eq!(format_duration(Duration::from_millis(59_960)), "1 m 0.0 s");
        assert_eq!(format_duration(Duration::from_millis(72_340)), "1 m 12.3 s");
        assert_eq!(format_duration(Duration::from_secs(3600)), "60 m 0.0 s");
    }

    #[test]
    fn stopwatch_pause_excludes_time() {
        let mut sw = Stopwatch::start();
        sw.paused(|| std::thread::sleep(Duration::from_millis(60)));
        assert!(sw.elapsed() < Duration::from_millis(50));
        sw.lap("a");
        assert_eq!(sw.laps().len(), 1);
    }
}
