#[cfg(unix)]
use crate::unix::next_weekday;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::ptr::null;
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::Time::*,
};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Completion {
    pub dialog: bool,
    pub exit: bool,
    pub hang: bool,
    pub power: String,
    pub force: bool,
    pub file: String,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Queue {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub startup: bool,
    pub start: u64,
    pub stop: u64,
    pub every: u64,
    pub repeat_at: u64,
    pub overnight: bool,
    pub completion: Completion,
    pub days: Vec<u16>,
    pub retries: u64,
    pub parallel: usize,
    pub reveal: bool,
    pub exit: bool,
}
impl Default for Queue {
    fn default() -> Self {
        Self {
            id: "main".into(),
            name: "Main download queue".into(),
            enabled: true,
            startup: false,
            start: 0,
            stop: 0,
            every: 0,
            repeat_at: 0,
            overnight: false,
            completion: Completion::default(),
            days: vec![],
            retries: 2,
            parallel: 2,
            reveal: false,
            exit: false,
        }
    }
}
impl Queue {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.name.trim().is_empty() && self.name.chars().count() <= 80,
            "Choose a queue name"
        );
        ensure!(
            self.days.iter().all(|d| *d <= 6) && self.days.len() <= 7,
            "Invalid weekdays"
        );
        ensure!(
            self.start < 4_102_444_800_000 && self.stop < 4_102_444_800_000,
            "Choose a date before 2100"
        );
        ensure!(
            self.every <= 1440 && self.retries <= 20 && (1..=6).contains(&self.parallel),
            "Invalid retries or file limit"
        );
        Ok(())
    }
    pub fn advance(&mut self, instant: u64) -> Option<bool> {
        let start = self.start > 0 && self.start <= instant;
        let stop = self.stop > 0 && self.stop <= instant;
        let repeat = self.every > 0 && self.repeat_at > 0 && self.repeat_at <= instant;
        if !start && !stop {
            if repeat {
                self.repeat_at +=
                    ((instant - self.repeat_at) / (self.every * 60000) + 1) * self.every * 60000;
                return Some(true);
            }
            return None;
        }
        let run = start && (!stop || self.start > self.stop);
        if start {
            self.start = next_weekday(self.start, instant, &self.days);
        }
        if stop {
            let days = self
                .days
                .iter()
                .map(|d| if self.overnight { (d + 1) % 7 } else { *d })
                .collect::<Vec<_>>();
            self.stop = next_weekday(self.stop, instant, &days);
        }
        self.repeat_at = if run && self.every > 0 {
            instant + self.every * 60000
        } else {
            0
        };
        Some(run)
    }
}

#[cfg(windows)]
fn filetime(n: u64) -> FILETIME {
    FILETIME {
        dwHighDateTime: (n >> 32) as u32,
        dwLowDateTime: n as u32,
    }
}
#[cfg(windows)]
fn ticks(f: FILETIME) -> u64 {
    (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64
}
#[cfg(windows)]
const EPOCH: u64 = 116_444_736_000_000_000;

// Advance in local calendar days so a DST transition preserves the hour the user chose.
#[cfg(windows)]
fn next_weekday(event: u64, now: u64, days: &[u16]) -> u64 {
    if days.is_empty() {
        return 0;
    }
    unsafe {
        let local = |ms| {
            let mut utc = SYSTEMTIME::default();
            let mut wall = SYSTEMTIME::default();
            FileTimeToSystemTime(&filetime(EPOCH + ms * 10000), &mut utc);
            SystemTimeToTzSpecificLocalTime(null(), &utc, &mut wall);
            wall
        };
        let old = local(event);
        let mut day = local(now);
        day.wHour = old.wHour;
        day.wMinute = old.wMinute;
        day.wSecond = old.wSecond;
        day.wMilliseconds = old.wMilliseconds;
        let mut base = FILETIME::default();
        SystemTimeToFileTime(&day, &mut base);
        for i in 0..=14u64 {
            FileTimeToSystemTime(&filetime(ticks(base) + i * 864_000_000_000), &mut day);
            if !days.contains(&day.wDayOfWeek) {
                continue;
            }
            let mut utc = SYSTEMTIME::default();
            let mut next = FILETIME::default();
            if TzSpecificLocalTimeToSystemTime(null(), &day, &mut utc) == 0
                || SystemTimeToFileTime(&utc, &mut next) == 0
            {
                continue;
            }
            let stamp = (ticks(next) - EPOCH) / 10000;
            if stamp > now {
                return stamp;
            }
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeat_and_missed_window() {
        let now = crate::model::now();
        let mut q = Queue {
            start: now - 60000,
            stop: now - 1000,
            days: (0..7).collect(),
            ..Queue::default()
        };
        assert_eq!(q.advance(now), Some(false));
        assert!(q.start > now && q.stop > q.start);
        assert_eq!(q.advance(q.start), Some(true));
        assert!(q.start > q.stop);
        q.days.clear();
        assert_eq!(q.advance(q.stop), Some(false));
        assert_eq!(q.stop, 0);
    }
}
