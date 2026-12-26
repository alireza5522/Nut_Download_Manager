//! Multi-Network is scoped to the download's HTTP sessions. Never change OS routes.
#[cfg(unix)]
pub use crate::unix::adapters;
use crate::{http::Url, transfer::Limit};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::ffi::CStr;
use std::{
    collections::{BTreeMap, HashMap},
    net::IpAddr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_NO_DATA},
    NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp},
    Networking::WinSock::*,
};

#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Smart,
    Maximum,
    Equal,
    Manual,
    Backup,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub selected: bool,
    pub weight: u32,
    pub kib: u64,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub enabled: bool,
    pub automatic: bool,
    pub mode: Mode,
    pub primary: String,
    pub links: Vec<Rule>,
}

impl Config {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.links.len() <= 256
                && self.links.iter().all(|l| !l.id.is_empty()
                    && l.id.len() <= 256
                    && l.name.len() <= 1024
                    && l.kib <= 1_000_000
                    && l.weight <= 100),
            "Invalid network settings"
        );
        ensure!(
            !self.enabled || self.automatic || self.links.iter().any(|l| l.selected),
            "Select at least one network"
        );
        Ok(())
    }
    fn rule(&self, id: &str) -> Option<&Rule> {
        self.links.iter().find(|r| r.id == id)
    }
    fn includes(&self, a: &Adapter) -> bool {
        if self.automatic {
            a.automatic
        } else {
            self.rule(&a.id).is_some_and(|r| r.selected)
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Adapter {
    pub id: String,
    pub name: String,
    pub index: u32,
    pub kind: u32,
    pub ips: Vec<IpAddr>,
    pub gateway: bool,
    pub automatic: bool,
    pub vpn: bool,
}

// Addresses come from GetAdaptersAddresses or WINHTTP_CONNECTION_INFO.
#[cfg(windows)]
pub unsafe fn ip(addr: *const SOCKADDR) -> Option<IpAddr> {
    unsafe {
        match addr.as_ref()?.sa_family {
            AF_INET => Some(IpAddr::from(
                (*addr.cast::<SOCKADDR_IN>())
                    .sin_addr
                    .S_un
                    .S_addr
                    .to_ne_bytes(),
            )),
            AF_INET6 => {
                Some(IpAddr::from((*addr.cast::<SOCKADDR_IN6>()).sin6_addr.u.Byte).to_canonical())
            }
            _ => None,
        }
    }
}

#[cfg(windows)]
pub fn adapters() -> Result<Vec<Adapter>> {
    let mut bytes = 16_384u32;
    let mut list = Vec::new();
    // The returned pointers all refer into the same aligned allocation.
    let mut buf;
    loop {
        buf = vec![0u64; (bytes as usize).div_ceil(8)];
        let rc = unsafe {
            GetAdaptersAddresses(
                AF_UNSPEC as u32,
                GAA_FLAG_INCLUDE_GATEWAYS
                    | GAA_FLAG_SKIP_ANYCAST
                    | GAA_FLAG_SKIP_MULTICAST
                    | GAA_FLAG_SKIP_DNS_SERVER,
                std::ptr::null(),
                buf.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        if rc == ERROR_BUFFER_OVERFLOW {
            continue;
        }
        if rc == ERROR_NO_DATA {
            return Ok(list);
        }
        ensure!(rc == 0, "Network enumeration failed ({rc})");
        break;
    }
    unsafe {
        let mut next = buf.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        while let Some(a) = next.as_ref() {
            next = a.Next;
            if a.OperStatus != IfOperStatusUp
                || a.IfType == IF_TYPE_SOFTWARE_LOOPBACK
                || a.AdapterName.is_null()
            {
                continue;
            }
            let mut addr = a.FirstUnicastAddress;
            let mut ips = Vec::new();
            while let Some(u) = addr.as_ref() {
                if let Some(ip) = ip(u.Address.lpSockaddr)
                    && !ip.is_unspecified()
                    && !ip.is_loopback()
                {
                    ips.push(ip);
                }
                addr = u.Next;
            }
            let index = a.Anonymous1.Anonymous.IfIndex;
            let index = if index == 0 { a.Ipv6IfIndex } else { index };
            if index == 0 || ips.is_empty() {
                continue;
            }
            let id = CStr::from_ptr(a.AdapterName.cast())
                .to_string_lossy()
                .into_owned();
            let name = windows::core::PCWSTR(a.FriendlyName)
                .to_string()
                .unwrap_or_else(|_| id.clone());
            let description = windows::core::PCWSTR(a.Description)
                .to_string()
                .unwrap_or_default()
                .to_lowercase();
            let vpn = ["wireguard", "wintun", "tap-windows", "vpn", "tun adapter"]
                .iter()
                .any(|key| description.contains(key) || name.to_lowercase().contains(key));
            let gateway = !a.FirstGatewayAddress.is_null();
            list.push(Adapter {
                id,
                name,
                index,
                ips,
                kind: a.IfType,
                gateway,
                automatic: gateway,
                vpn,
            });
        }
    }
    // Never auto-add a physical path alongside an identified VPN. A tunnel
    // may use split routes and have no explicit gateway in the adapter list.
    if list.iter().any(|a| a.vpn) {
        for a in &mut list {
            a.automatic = a.vpn;
        }
    }
    list.sort_by_key(|a| (!a.gateway, a.index));
    Ok(list)
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Usage {
    name: String,
    pub bytes: u64,
    pub samples: Vec<(u64, u64)>,
    pub peak: u64,
}
pub type Stats = BTreeMap<String, Usage>;

// Use a real download source chosen by the user. No third-party test service,
// no temp file and no automatic probes in the background.
pub fn test_link(
    settings: &crate::model::Settings,
    job: Option<&crate::model::Job>,
    q: &serde_json::Value,
) -> Result<serde_json::Value> {
    let adapter = adapters()?
        .into_iter()
        .find(|a| a.id == q["adapter"])
        .context("Network disconnected")?;
    let raw = job
        .map(|j| j.url.as_str())
        .or_else(|| q["url"].as_str())
        .context("Choose a download URL")?;
    let route = job
        .and_then(|j| j.proxy.clone())
        .or_else(|| serde_json::from_value(q["proxy"].clone()).ok())
        .unwrap_or_else(|| crate::config::route(settings, raw));
    ensure!(
        !matches!(
            route.mode,
            crate::proxy::Mode::Https | crate::proxy::Mode::Socks4 | crate::proxy::Mode::Socks5
        ),
        "Native test unavailable with this proxy. Use live download statistics."
    );
    let mut url = crate::config::request(
        raw,
        &route,
        job.and_then(|j| j.auth.clone()),
        &settings.display["options"],
    )?;
    if let Some(j) = job.filter(|j| j.send_referer) {
        url.referer = Some(j.referer.clone());
    }
    let start = Instant::now();
    let mut resp = url.on(&adapter).request(Some((0, 524287)), None)?;
    ensure!(matches!(resp.status, 200 | 206), "HTTP {}", resp.status);
    let latency = start.elapsed().as_millis() as u64;
    let mut buf = vec![0; 32768];
    let mut total = 0usize;
    while total < 524288 && start.elapsed().as_secs() < 12 {
        let cap = buf.len().min(524288 - total);
        let n = resp.read(&mut buf[..cap])?;
        if n == 0 {
            break;
        }
        total += n;
    }
    ensure!(total > 0, "Empty test response");
    let speed = (total as f64 / start.elapsed().as_secs_f64().max(0.001)) as u64;
    Ok(serde_json::json!({"latency":latency,"speed":speed,"bytes":total}))
}

#[derive(Default)]
pub struct Counters {
    pub totals: Mutex<Stats>,
    pub lanes: Mutex<[String; 32]>,
}
impl Counters {
    pub fn record(&self, adapter: &Adapter, n: usize) {
        let now = crate::model::now() / 1000;
        let mut stats = self.totals.lock().unwrap();
        let usage = stats.entry(adapter.id.clone()).or_insert_with(|| Usage {
            name: adapter.name.clone(),
            ..Default::default()
        });
        usage.bytes += n as u64;
        if usage.samples.last().is_none_or(|s| s.0 != now) {
            usage.samples.retain(|s| s.0 + 60 > now);
            usage.samples.push((now, 0));
        }
        let sample = usage.samples.last_mut().unwrap();
        sample.1 += n as u64;
        usage.peak = usage.peak.max(sample.1);
    }
}

#[derive(Default)]
struct Load {
    assigned: u64,
    busy: usize,
    speed: f64,
    retry: Option<Instant>,
}
struct Pool {
    seen: Instant,
    available: Vec<Adapter>,
    loads: HashMap<String, Load>,
}

pub struct Plan {
    cfg: Config,
    pool: Mutex<Pool>,
}

impl Plan {
    pub fn new(cfg: &Config) -> Result<Option<Self>> {
        if !cfg.enabled {
            return Ok(None);
        }
        cfg.validate()?;
        Ok(Some(Self {
            cfg: cfg.clone(),
            pool: Mutex::new(Pool {
                seen: Instant::now(),
                available: adapters()?,
                loads: HashMap::new(),
            }),
        }))
    }

    pub fn take(&self, max_bytes: u64) -> Result<(Adapter, u64)> {
        let mut pool = self.pool.lock().unwrap();
        if pool.seen.elapsed() >= Duration::from_secs(3) {
            pool.available = adapters()?;
            pool.seen = Instant::now();
        }
        let Pool {
            available, loads, ..
        } = &mut *pool;
        let mut choice = None;
        let mut best = f64::INFINITY;
        for a in available.iter().filter(|a| self.cfg.includes(a)) {
            let load = loads.entry(a.id.clone()).or_default();
            if load.retry.is_some_and(|at| at > Instant::now()) {
                continue;
            }
            let score = match self.cfg.mode {
                Mode::Backup => {
                    if a.id == self.cfg.primary {
                        0.0
                    } else {
                        1.0
                    }
                }
                Mode::Equal => load.assigned as f64,
                Mode::Manual => {
                    let weight = self.cfg.rule(&a.id).map_or(1, |r| r.weight.max(1));
                    load.assigned as f64 / weight as f64
                }
                Mode::Maximum => load.busy as f64,
                Mode::Smart if load.busy == 0 => 0.0,
                Mode::Smart => {
                    let avg = if load.speed > 0.0 {
                        load.speed
                    } else {
                        1_048_576.0
                    };
                    (load.busy + 1) as f64 / avg
                }
            };
            if score < best {
                choice = Some(a.clone());
                best = score;
            }
        }
        let a = choice.context("Multi-Network: no selected network available")?;
        let load = loads.get_mut(&a.id).unwrap();
        // After a short warm-up, size Smart ranges for roughly two seconds of
        // work. A slow link should not hold the final merge for a large block.
        let bytes = if self.cfg.mode == Mode::Smart {
            let size = if load.speed == 0.0 {
                256 * 1024
            } else {
                (load.speed * 2.0) as u64
            };
            max_bytes.min(size.max(128 * 1024))
        } else {
            max_bytes
        };
        load.busy += 1;
        load.assigned += bytes;
        Ok((a, bytes))
    }

    pub fn finish(&self, a: &Adapter, size: u64, elapsed: Duration, ok: bool) {
        let mut pool = self.pool.lock().unwrap();
        let load = pool.loads.get_mut(&a.id).unwrap();
        load.busy -= 1;
        if !ok {
            load.assigned = load.assigned.saturating_sub(size);
            load.retry = Some(Instant::now() + Duration::from_secs(15));
        } else if size > 0 {
            let rate = size as f64 / elapsed.as_secs_f64().max(0.001);
            load.speed = if load.speed == 0.0 {
                rate
            } else {
                0.65 * load.speed + 0.35 * rate
            };
        }
    }

    pub fn probe(
        &self,
        url: &Url,
        range: Option<(u64, u64)>,
    ) -> Result<(crate::http::Response, Adapter)> {
        let mut last = None;
        let mut attempts = self.pool.lock().unwrap().available.len();
        loop {
            let (a, _) = self.take(0).map_err(|e| last.take().unwrap_or(e))?;
            let response = url.on(&a).request(range, None);
            let retry = response
                .as_ref()
                .map_or(true, |r| matches!(r.status, 403 | 408 | 429 | 500..=599));
            self.finish(&a, 0, Duration::ZERO, !retry);
            if !retry {
                return Ok((response?, a));
            }
            last = Some(match response {
                Err(e) => e,
                Ok(r) => anyhow::anyhow!("HTTP {}", r.status),
            });
            attempts = attempts.saturating_sub(1);
            if attempts == 0 || self.all_failed() {
                return Err(last.unwrap());
            }
        }
    }
    pub fn all_failed(&self) -> bool {
        let pool = self.pool.lock().unwrap();
        pool.available
            .iter()
            .filter(|a| self.cfg.includes(a))
            .all(|a| {
                pool.loads
                    .get(&a.id)
                    .is_some_and(|l| l.retry.is_some_and(|at| at > Instant::now()))
            })
    }
    pub fn retire(&self, a: &Adapter) {
        if let Some(load) = self.pool.lock().unwrap().loads.get_mut(&a.id) {
            load.retry = Some(Instant::now() + Duration::from_secs(15));
        }
    }
}

#[derive(Default)]
pub struct Limits(Mutex<HashMap<String, Arc<Limit>>>);
impl Limits {
    pub fn update(&self, cfg: &Config) {
        let mut limits = self.0.lock().unwrap();
        for (id, limit) in limits.iter() {
            limit.set(cfg.rule(id).map_or(0, |r| r.kib));
        }
        for r in cfg.links.iter().filter(|l| l.kib > 0) {
            limits.entry(r.id.clone()).or_default().set(r.kib);
        }
    }
    pub fn get(&self, id: &str) -> Arc<Limit> {
        self.0
            .lock()
            .unwrap()
            .entry(id.to_owned())
            .or_default()
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering::Relaxed;

    fn pool(mode: Mode) -> Plan {
        let links = ["a", "b", "local"].map(|id| Rule {
            id: id.into(),
            selected: id != "local",
            weight: if id == "a" { 3 } else { 1 },
            ..Default::default()
        });
        let available = links
            .iter()
            .map(|r| Adapter {
                id: r.id.clone(),
                name: r.id.clone(),
                index: 1,
                kind: 6,
                ips: vec![],
                gateway: r.id != "local",
                automatic: r.id != "local",
                vpn: false,
            })
            .collect();
        Plan {
            cfg: Config {
                enabled: true,
                mode,
                primary: "b".into(),
                links: links.to_vec(),
                automatic: false,
            },
            pool: Mutex::new(Pool {
                seen: Instant::now(),
                available,
                loads: HashMap::new(),
            }),
        }
    }
    #[test]
    fn disabled_and_selection() {
        assert!(Plan::new(&Config::default()).unwrap().is_none());
        let mut p = pool(Mode::Equal);
        p.cfg.links[0].selected = false;
        assert_eq!(p.take(42).unwrap().0.id, "b");
        p.cfg.links[1].selected = false;
        assert!(p.cfg.validate().is_err());
        assert!(p.take(42).is_err());
        p.cfg.automatic = true;
        assert_eq!(p.take(42).unwrap().0.id, "a");
        assert!(!p.cfg.includes(&p.pool.lock().unwrap().available[2]));
    }
    #[test]
    fn weighted_and_equal_shares() {
        for (mode, count) in [(Mode::Manual, 75), (Mode::Equal, 50)] {
            let p = pool(mode);
            let mut first = 0;
            for _ in 0..100 {
                let (a, n) = p.take(128).unwrap();
                if a.id == "a" {
                    first += 1;
                }
                p.finish(&a, n, Duration::from_secs(1), true);
            }
            assert_eq!(first, count);
        }
    }
    #[test]
    fn primary_failover_and_reconnection() {
        let p = pool(Mode::Backup);
        let (a, n) = p.take(100).unwrap();
        assert_eq!(a.id, "b");
        p.finish(&a, n, Duration::ZERO, false);
        let (other, n) = p.take(100).unwrap();
        assert_eq!(other.id, "a");
        p.finish(&other, n, Duration::ZERO, false);
        assert!(p.all_failed());
        assert!(p.take(100).is_err());
        p.pool.lock().unwrap().loads.get_mut("b").unwrap().retry = Some(Instant::now());
        assert_eq!(p.take(100).unwrap().0.id, "b");
    }
    #[test]
    fn maximum_balances_workers_smart_learns_rates() {
        for mode in [Mode::Maximum, Mode::Smart] {
            let p = pool(mode);
            let (a, n) = p.take(256 * 1024).unwrap();
            let (b, m) = p.take(256 * 1024).unwrap();
            assert_ne!(a.id, b.id);
            p.finish(&a, n, Duration::from_millis(100), true);
            p.finish(&b, m, Duration::from_secs(8), true);
            let (_, fast) = p.take(1024 * 1024).unwrap();
            let (_, slow) = p.take(1024 * 1024).unwrap();
            let third = p.take(1024 * 1024).unwrap();
            if mode == Mode::Smart {
                assert!(slow < fast);
                assert_eq!(third.0.id, a.id);
            } else {
                assert_eq!(fast, slow);
            }
        }
    }
    #[test]
    fn speed_cap_is_shared_and_removable() {
        let limits = Limits::default();
        let mut p = pool(Mode::Equal);
        p.cfg.links[0].kib = 128;
        limits.update(&p.cfg);
        let a = limits.get("a");
        assert!(Arc::ptr_eq(&a, &limits.get("a")));
        assert_eq!(a.kib.load(Relaxed), 128);
        assert_eq!(limits.get("b").kib.load(Relaxed), 0);
        limits.update(&Config::default());
        assert_eq!(a.kib.load(Relaxed), 0);
    }
}
