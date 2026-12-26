use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Quota {
    pub enabled: bool,
    pub mb: u64,
    pub hours: u64,
    pub warn: bool,
    pub used: u64,
    pub start: u64,
    pub warned: bool,
}
impl Default for Quota {
    fn default() -> Self {
        Self {
            enabled: false,
            mb: 200,
            hours: 5,
            warn: true,
            used: 0,
            start: 0,
            warned: false,
        }
    }
}
impl Quota {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=10_000_000).contains(&self.mb) && (1..=8760).contains(&self.hours),
            "Invalid download limits"
        );
        Ok(())
    }
    pub fn cap(&self) -> u64 {
        self.mb * 1024 * 1024
    }
    pub fn advance(&mut self, now: u64) {
        if self.start == 0 || self.start > now || now - self.start >= self.hours * 3600000 {
            self.start = now;
            self.used = 0;
            self.warned = false;
        }
    }
    pub fn blocked(&self) -> bool {
        self.enabled && self.used >= self.cap()
    }
    pub fn reserve(&mut self, n: usize) -> (usize, u64) {
        if !self.enabled {
            return (n, 0);
        }
        let take = (self.cap().saturating_sub(self.used)).min(n as u64);
        self.used += take;
        (take as usize, self.start)
    }
}
