use super::*;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::os::unix::ffi::OsStrExt;
use std::time::{Duration, UNIX_EPOCH};

pub fn next_weekday(event: u64, now: u64, days: &[u16]) -> u64 {
    if days.is_empty() {
        return 0;
    }
    let local = |ms: u64| unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        let seconds = (ms / 1000) as libc::time_t;
        libc::localtime_r(&seconds, &mut tm);
        tm
    };
    let old = local(event);
    let today = local(now);
    for offset in 0..=14 {
        let mut next = today;
        next.tm_mday += offset;
        next.tm_hour = old.tm_hour;
        next.tm_min = old.tm_min;
        next.tm_sec = old.tm_sec;
        next.tm_isdst = -1;
        let stamp = unsafe { libc::mktime(&mut next) };
        if stamp < 0 || next.tm_hour != old.tm_hour || !days.contains(&(next.tm_wday as u16)) {
            continue;
        }
        let ms = stamp as u64 * 1000 + event % 1000;
        if ms > now {
            return ms;
        }
    }
    0
}

unsafe extern "C" {
    fn curl_getdate(date: *const c_char, unused: *const libc::time_t) -> libc::time_t;
}
pub fn set_modified(file: &fs::File, date: &str) {
    if let Ok(date) = CString::new(date) {
        let s = unsafe { curl_getdate(date.as_ptr(), std::ptr::null()) };
        if s >= 0
            && let Some(time) = UNIX_EPOCH.checked_add(Duration::from_secs(s as u64))
        {
            let _ = file.set_modified(time);
        }
    }
}

// Publish a file without overwriting an unrelated download, even if another
// process creates the destination between the name check and the move.
pub fn publish(src: &Path, dest: &Path) -> std::io::Result<()> {
    let old = CString::new(src.as_os_str().as_bytes())?;
    let new = CString::new(dest.as_os_str().as_bytes())?;
    #[cfg(target_os = "linux")]
    let rc = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            old.as_ptr(),
            libc::AT_FDCWD,
            new.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    #[cfg(target_os = "macos")]
    let rc = unsafe { libc::renamex_np(old.as_ptr(), new.as_ptr(), libc::RENAME_EXCL) };
    if rc == 0 {
        return Ok(());
    }
    let err = std::io::Error::last_os_error();
    if matches!(
        err.raw_os_error(),
        Some(libc::ENOSYS | libc::EINVAL | libc::EOPNOTSUPP)
    ) {
        fs::hard_link(src, dest)?;
        return fs::remove_file(src);
    }
    Err(err)
}
pub fn move_file(old: &Path, new: &Path) -> Result<()> {
    match publish(old, new) {
        Ok(()) => Ok(()),
        Err(e) if e.raw_os_error() == Some(libc::EXDEV) => {
            let mut input = fs::File::open(old)?;
            let mut output = fs::File::create_new(new)?;
            if let Err(e) = std::io::copy(&mut input, &mut output).and_then(|_| output.sync_all()) {
                drop(output);
                let _ = fs::remove_file(new);
                return Err(e.into());
            }
            fs::remove_file(old)?;
            Ok(())
        }
        Err(e) => Err(e.into()),
    }
}

#[cfg(target_os = "linux")]
fn gateways() -> Vec<String> {
    let v4 = fs::read_to_string("/proc/net/route").unwrap_or_default();
    let v6 = fs::read_to_string("/proc/net/ipv6_route").unwrap_or_default();
    let mut list = Vec::new();
    for row in v4.lines().skip(1) {
        let fields: Vec<_> = row.split_whitespace().collect();
        if fields.len() > 7 && fields[1] == "00000000" && fields[7] == "00000000" {
            list.push(fields[0].to_owned());
        }
    }
    for line in v6.lines() {
        if line.starts_with("00000000000000000000000000000000 00 ")
            && let Some(name) = line.split_whitespace().last()
        {
            list.push(name.to_owned());
        }
    }
    list
}
#[cfg(target_os = "macos")]
fn gateways() -> Vec<String> {
    let Ok(data) = Command::new("/usr/sbin/netstat").arg("-rn").output() else {
        return vec![];
    };
    String::from_utf8_lossy(&data.stdout)
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            if fields.next()? != "default" {
                return None;
            }
            fields.nth(2).map(str::to_owned)
        })
        .collect()
}
pub fn adapters() -> Result<Vec<network::Adapter>> {
    let default = gateways();
    let mut list: Vec<network::Adapter> = vec![];
    let mut head = std::ptr::null_mut();
    // Addresses and names are borrowed from getifaddrs until freeifaddrs.
    unsafe {
        if libc::getifaddrs(&mut head) != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let mut cursor = head;
        while !cursor.is_null() {
            let row = &*cursor;
            cursor = row.ifa_next;
            let flags = row.ifa_flags as i32;
            if row.ifa_addr.is_null()
                || row.ifa_name.is_null()
                || flags & libc::IFF_UP == 0
                || flags & libc::IFF_LOOPBACK != 0
            {
                continue;
            }
            let ip = match (*row.ifa_addr).sa_family as i32 {
                libc::AF_INET => IpAddr::V4(Ipv4Addr::from(
                    (*row.ifa_addr.cast::<libc::sockaddr_in>())
                        .sin_addr
                        .s_addr
                        .to_ne_bytes(),
                )),
                libc::AF_INET6 => IpAddr::V6(Ipv6Addr::from(
                    (*row.ifa_addr.cast::<libc::sockaddr_in6>())
                        .sin6_addr
                        .s6_addr,
                )),
                _ => continue,
            };
            if ip.is_loopback()
                || ip.is_unspecified()
                || matches!(ip,IpAddr::V6(v) if v.is_unicast_link_local())
            {
                continue;
            }
            let id = CStr::from_ptr(row.ifa_name).to_string_lossy().into_owned();
            if let Some(a) = list.iter_mut().find(|a| a.id == id) {
                a.ips.push(ip);
                continue;
            }
            let vpn = ["tun", "utun", "wg", "tap", "vpn", "ppp", "tailscale"]
                .iter()
                .any(|k| id.starts_with(k));
            let gateway = default.contains(&id);
            let kind = if vpn {
                131
            } else if id.starts_with("wl") {
                71
            } else {
                6
            };
            list.push(network::Adapter {
                name: id.clone(),
                id,
                index: libc::if_nametoindex(row.ifa_name),
                kind,
                ips: vec![ip],
                gateway,
                automatic: gateway,
                vpn,
            });
        }
        libc::freeifaddrs(head);
    }
    if list.iter().any(|a| a.vpn) {
        for a in &mut list {
            a.automatic = a.vpn
        }
    }
    list.sort_by_key(|a| (!a.gateway, a.index));
    Ok(list)
}

pub fn startup(enabled: bool) -> Result<()> {
    let exe = std::env::current_exe()?;
    let exe = exe.to_str().context("Unsupported program path")?;
    ensure!(!exe.chars().any(char::is_control), "Invalid program path");
    let home = profile::home()?;
    #[cfg(target_os = "linux")]
    let (path, text) = {
        let dir = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or(home.join(".config"));
        let escaped = exe
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('$', "\\$")
            .replace('`', "\\`")
            .replace('%', "%%")
            .replace('\\', "\\\\");
        (
            dir.join("autostart/app.nut.download.desktop"),
            format!(
                "[Desktop Entry]\nType=Application\nName=Nut Download Manager\nExec=\"{escaped}\"\n"
            ),
        )
    };
    #[cfg(target_os = "macos")]
    let (path, text) = {
        let escaped = exe
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        (
            home.join("Library/LaunchAgents/app.nut.download.plist"),
            format!(
                r#"<plist version="1.0"><dict><key>Label</key><string>app.nut.download</string><key>ProgramArguments</key><array><string>{escaped}</string></array><key>RunAtLoad</key><true/></dict></plist>"#
            ),
        )
    };
    if enabled {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, text)?
    } else if path.try_exists()? {
        fs::remove_file(path)?
    }
    Ok(())
}
