//! Synchronous WinHTTP. Each streaming response is confined to its worker.
use crate::proxy::{Curl, Mode, Proxy};
use anyhow::{Context, Result, bail, ensure};
use std::{
    ffi::c_void,
    io,
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::Networking::WinHttp::*;

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[derive(Clone)]
pub struct Url {
    adapter: Option<crate::network::Adapter>,
    raw: String,
    pub referer: Option<String>,
    pub agent: String,
    pub proxy_login: Option<(String, String)>,
    proxy: Proxy,
    auth: Option<(String, String)>,
    host: Vec<u16>,
    path: Vec<u16>,
    port: u16,
    secure: bool,
}

impl Url {
    pub fn parse(raw: &str) -> Result<Self> {
        ensure!(
            raw.len() <= 16384 && !raw.chars().any(|c| c.is_control() || c == '\\'),
            "Invalid URL"
        );
        let raw = raw.split('#').next().unwrap();
        let lower = raw.to_ascii_lowercase();
        ensure!(
            lower.starts_with("https://") || lower.starts_with("http://"),
            "HTTP or HTTPS required"
        );
        let authority = raw
            .split_once("://")
            .unwrap()
            .1
            .split(['/', '?'])
            .next()
            .unwrap();
        ensure!(
            !authority.is_empty() && !authority.contains(['@', ' ']),
            "Invalid host or embedded credentials"
        );
        let url = wide(raw);
        let mut parts = URL_COMPONENTS {
            dwStructSize: size_of::<URL_COMPONENTS>() as u32,
            dwHostNameLength: 1,
            dwUrlPathLength: 1,
            dwExtraInfoLength: 1,
            ..Default::default()
        };
        // WinHttpCrackUrl returns slices into url, which remains alive until copied.
        unsafe {
            check(WinHttpCrackUrl(url.as_ptr(), 0, 0, &mut parts)).context("Invalid address")?;
            ensure!(
                parts.dwHostNameLength != 0 && parts.nPort > 0,
                "Invalid address"
            );
            let copy = |p: *mut u16, n: u32| {
                if n == 0 {
                    Vec::new()
                } else {
                    std::slice::from_raw_parts(p, n as usize).to_vec()
                }
            };
            let mut host = copy(parts.lpszHostName, parts.dwHostNameLength);
            host.push(0);
            let mut path = copy(parts.lpszUrlPath, parts.dwUrlPathLength);
            if path.is_empty() {
                path.push(b'/' as u16);
            }
            path.extend(copy(parts.lpszExtraInfo, parts.dwExtraInfoLength));
            path.push(0);
            Ok(Self {
                adapter: None,
                raw: raw.to_owned(),
                referer: None,
                agent: "Nut/0.2".into(),
                proxy_login: None,
                proxy: Proxy::default(),
                auth: None,
                host,
                path,
                port: parts.nPort,
                secure: parts.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS,
            })
        }
    }

    pub fn route(mut self, proxy: &Proxy, auth: Option<(String, String)>) -> Result<Self> {
        proxy.validate()?;
        if let Some((u, p)) = &auth {
            ensure!(
                self.secure
                    && !u.is_empty()
                    && !u.contains(':')
                    && !u.chars().chain(p.chars()).any(char::is_control),
                "Use HTTPS and a valid login for authorization"
            );
        }
        self.auth = auth;
        self.proxy = proxy.clone();
        Ok(self)
    }

    pub fn on(&self, adapter: &crate::network::Adapter) -> Self {
        let mut u = self.clone();
        u.adapter = Some(adapter.clone());
        u
    }

    pub fn request(&self, range: Option<(u64, u64)>, validator: Option<&str>) -> Result<Response> {
        let local = ["127.0.0.1", "localhost", "::1", "[::1]"]
            .iter()
            .any(|s| wide(s) == self.host);
        let proxy = match self.proxy.mode {
            Mode::System if !local => WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            Mode::Http => WINHTTP_ACCESS_TYPE_NAMED_PROXY,
            _ => WINHTTP_ACCESS_TYPE_NO_PROXY,
        };
        let mut headers = String::from("Accept-Encoding: identity\r\n");
        if let Some(r) = &self.referer {
            Url::parse(r)?;
            headers.push_str(&format!("Referer: {r}\r\n"));
        }
        if let Some((a, b)) = range {
            headers.push_str(&format!("Range: bytes={a}-{b}\r\n"));
            if let Some(tag) = validator {
                ensure!(
                    !tag.chars().any(char::is_control),
                    "Invalid server validator"
                );
                headers.push_str(&format!("If-Range: {tag}\r\n"));
            }
        }
        if matches!(self.proxy.mode, Mode::Https | Mode::Socks5 | Mode::Socks4) {
            let curl = Curl::open(
                &self.raw,
                &self.proxy,
                &headers,
                self.auth.as_ref(),
                self.proxy_login.as_ref(),
                &self.agent,
                self.adapter.as_ref(),
            )?;
            let resp = Response {
                status: curl.status,
                body: Body::Curl(curl),
            };
            resp.check_encoding()?;
            return Ok(resp);
        }
        let headers = wide(&headers);
        let server = wide(&self.proxy.address);
        // No callback, asynchronous flag or shared handles. Parents outlive children.
        unsafe {
            let session = handle(WinHttpOpen(
                wide(&self.agent).as_ptr(),
                proxy,
                if self.proxy.mode == Mode::Http {
                    server.as_ptr()
                } else {
                    null()
                },
                null(),
                0,
            ))?;
            check(WinHttpSetTimeouts(session.0, 8000, 10000, 15000, 20000))?;
            if let Some(adapter) = &self.adapter {
                // Session-scoped affinity keeps redirects and the configured proxy on this route.
                check(WinHttpSetOption(
                    session.0,
                    WINHTTP_OPTION_NETWORK_INTERFACE_AFFINITY,
                    std::ptr::from_ref(&adapter.index).cast(),
                    size_of::<u32>() as u32,
                ))
                .context("Cannot bind this network")?;
            }
            let conn = handle(WinHttpConnect(session.0, self.host.as_ptr(), self.port, 0))?;
            let flags = if self.secure { WINHTTP_FLAG_SECURE } else { 0 };
            let request = handle(WinHttpOpenRequest(
                conn.0,
                null(),
                self.path.as_ptr(),
                null(),
                null(),
                null(),
                flags,
            ))?;
            if self.proxy.mode == Mode::Pac {
                let mut config = WINHTTP_AUTOPROXY_OPTIONS {
                    dwFlags: WINHTTP_AUTOPROXY_CONFIG_URL,
                    lpszAutoConfigUrl: server.as_ptr(),
                    ..Default::default()
                };
                let mut info = WINHTTP_PROXY_INFO::default();
                check(WinHttpGetProxyForUrl(
                    session.0,
                    wide(&self.raw).as_ptr(),
                    &mut config,
                    &mut info,
                ))
                .context("PAC resolution failed")?;
                let result = check(WinHttpSetOption(
                    request.0,
                    WINHTTP_OPTION_PROXY,
                    (&info as *const WINHTTP_PROXY_INFO).cast(),
                    size_of::<WINHTTP_PROXY_INFO>() as u32,
                ));
                for ptr in [info.lpszProxy, info.lpszProxyBypass] {
                    if !ptr.is_null() {
                        windows_sys::Win32::Foundation::GlobalFree(ptr.cast());
                    }
                }
                result?;
            }
            let disable = WINHTTP_DISABLE_COOKIES
                | if self.auth.is_some() {
                    WINHTTP_DISABLE_REDIRECTS
                } else if self.proxy_login.is_some() {
                    0
                } else {
                    WINHTTP_DISABLE_AUTHENTICATION
                };
            check(WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&disable as *const u32).cast(),
                4,
            ))?;
            if let Some((user, pass)) = &self.proxy_login {
                check(WinHttpSetCredentials(
                    request.0,
                    WINHTTP_AUTH_TARGET_PROXY,
                    WINHTTP_AUTH_SCHEME_BASIC,
                    wide(user).as_ptr(),
                    wide(pass).as_ptr(),
                    null_mut(),
                ))?;
            }
            if let Some((user, pass)) = &self.auth {
                check(WinHttpSetCredentials(
                    request.0,
                    WINHTTP_AUTH_TARGET_SERVER,
                    WINHTTP_AUTH_SCHEME_BASIC,
                    wide(user).as_ptr(),
                    wide(pass).as_ptr(),
                    null_mut(),
                ))?;
            }
            check(WinHttpSendRequest(
                request.0,
                headers.as_ptr(),
                (headers.len() - 1) as u32,
                null(),
                0,
                0,
                0,
            ))
            .context("Connection failed")?;
            check(WinHttpReceiveResponse(request.0, null_mut())).context("No response")?;
            if let Some(adapter) = &self.adapter {
                let mut len = size_of::<WINHTTP_CONNECTION_INFO>() as u32;
                let mut info = WINHTTP_CONNECTION_INFO {
                    cbSize: len,
                    ..Default::default()
                };
                check(WinHttpQueryOption(
                    request.0,
                    WINHTTP_OPTION_CONNECTION_INFO,
                    std::ptr::from_mut(&mut info).cast(),
                    &mut len,
                ))
                .context("Cannot verify network route")?;
                let local = crate::network::ip(std::ptr::from_ref(&info.LocalAddress).cast());
                ensure!(
                    local.is_some_and(|ip| adapter.ips.contains(&ip)),
                    "The proxy or VPN did not use the selected network"
                );
            }
            let mut resp = Response {
                body: Body::Native {
                    request,
                    _conn: conn,
                    _session: session,
                },
                status: 0,
            };
            resp.status = resp
                .header(WINHTTP_QUERY_STATUS_CODE)
                .context("Missing HTTP status")?
                .parse()?;
            resp.check_encoding()?;
            Ok(resp)
        }
    }
}

fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
struct Handle(*mut c_void);
fn handle(ptr: *mut c_void) -> io::Result<Handle> {
    if ptr.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(Handle(ptr))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

enum Body {
    Native {
        request: Handle,
        _conn: Handle,
        _session: Handle,
    },
    Curl(Curl),
}
pub struct Response {
    body: Body,
    pub status: u16,
}
impl Response {
    fn check_encoding(&self) -> Result<()> {
        if let Some(enc) = self.header(WINHTTP_QUERY_CONTENT_ENCODING)
            && !enc.eq_ignore_ascii_case("identity")
        {
            bail!("Unexpected content encoding: {enc}");
        }
        Ok(())
    }
    pub fn header(&self, id: u32) -> Option<String> {
        let request = match &self.body {
            Body::Native { request, .. } => request,
            Body::Curl(c) => return c.header(id),
        };
        let mut buf = [0u16; 4096];
        let mut bytes = 8192;
        let ok = unsafe {
            WinHttpQueryHeaders(
                request.0,
                id,
                null(),
                buf.as_mut_ptr().cast(),
                &mut bytes,
                null_mut(),
            )
        };
        (ok != 0).then(|| {
            String::from_utf16_lossy(&buf[..bytes as usize / 2])
                .trim()
                .to_owned()
        })
    }
    pub fn len(&self) -> Option<u64> {
        self.header(WINHTTP_QUERY_CONTENT_LENGTH)?.parse().ok()
    }
    pub fn disposition(&self) -> Option<String> {
        self.header(WINHTTP_QUERY_CONTENT_DISPOSITION)
    }
    pub fn tag(&self) -> Option<String> {
        self.header(WINHTTP_QUERY_ETAG)
            .filter(|s| s.starts_with('"') && s.ends_with('"'))
            .or_else(|| {
                self.header(WINHTTP_QUERY_LAST_MODIFIED)
                    .filter(|s| !s.is_empty())
            })
    }
    pub fn range(&self) -> Option<(u64, u64, u64)> {
        let h = self
            .header(WINHTTP_QUERY_CONTENT_RANGE)?
            .to_ascii_lowercase();
        let (span, total) = h.strip_prefix("bytes ")?.split_once('/')?;
        let (first, last) = span.split_once('-')?;
        Some((first.parse().ok()?, last.parse().ok()?, total.parse().ok()?))
    }
    pub fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let request = match &mut self.body {
            Body::Native { request, .. } => request,
            Body::Curl(c) => return c.read(buf),
        };
        let mut got = 0;
        unsafe {
            check(WinHttpReadData(
                request.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut got,
            ))?;
        }
        Ok(got as usize)
    }
}
