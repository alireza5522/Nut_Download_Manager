use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr::NonNull;

pub const CONTENT_TYPE: &str = "content-type";
pub const LAST_MODIFIED: &str = "last-modified";
const CONTENT_ENCODING: &str = "content-encoding";
const CONTENT_LENGTH: &str = "content-length";
const CONTENT_DISPOSITION: &str = "content-disposition";
const CONTENT_RANGE: &str = "content-range";
const ETAG: &str = "etag";

unsafe extern "C" {
    fn nut_curl_init() -> c_int;
    fn nut_request(
        url: *const c_char,
        agent: *const c_char,
        headers: *mut u8,
        proxy: *const c_char,
        auth: *const c_char,
        proxy_auth: *const c_char,
        ip: *const c_char,
        secure: c_int,
        status: *mut c_int,
        raw: *mut *const c_char,
        error: *mut c_char,
    ) -> *mut c_void;
    fn nut_read(stream: *mut c_void, dest: *mut u8, cap: usize) -> c_int;
    fn nut_close(stream: *mut c_void);
}

#[derive(Clone)]
pub struct Url {
    raw: String,
    secure: bool,
    local: bool,
    adapter: Option<crate::network::Adapter>,
    auth: Option<(String, String)>,
    proxy: Proxy,
    pub referer: Option<String>,
    pub agent: String,
    pub proxy_login: Option<(String, String)>,
}

impl Url {
    pub fn parse(raw: &str) -> Result<Self> {
        ensure!(
            raw.len() <= 16384 && !raw.chars().any(|c| c.is_control() || c == '\\'),
            "Invalid URL"
        );
        let raw = raw.split('#').next().unwrap();
        let (scheme, rest) = raw.split_once("://").context("Missing protocol")?;
        let secure = scheme.eq_ignore_ascii_case("https");
        ensure!(
            secure || scheme.eq_ignore_ascii_case("http"),
            "HTTP or HTTPS required"
        );
        let authority = rest.split(['/', '?']).next().unwrap();
        ensure!(
            !authority.contains(['@', ' ']),
            "Invalid host or embedded credentials"
        );
        let (host, tail) = if authority.starts_with('[') {
            let end = authority.find(']').context("Invalid IPv6 host")?;
            authority[1..end].parse::<std::net::Ipv6Addr>()?;
            authority.split_at(end + 1)
        } else {
            authority.split_at(authority.find(':').unwrap_or(authority.len()))
        };
        ensure!(
            !host.is_empty()
                && (tail.is_empty()
                    || tail
                        .strip_prefix(':')
                        .and_then(|v| v.parse::<u16>().ok())
                        .is_some_and(|p| p != 0)),
            "Invalid host or port"
        );
        let local = matches!(
            host.to_ascii_lowercase().as_str(),
            "localhost" | "127.0.0.1" | "[::1]"
        );
        Ok(Self {
            raw: raw.replace(' ', "%20"),
            secure,
            local,
            adapter: None,
            auth: None,
            proxy: Proxy::default(),
            referer: None,
            agent: concat!("Nut/", env!("CARGO_PKG_VERSION")).into(),
            proxy_login: None,
        })
    }

    pub fn request(&self, range: Option<(u64, u64)>, validator: Option<&str>) -> Result<Response> {
        static INIT: std::sync::OnceLock<c_int> = std::sync::OnceLock::new();
        ensure!(
            *INIT.get_or_init(|| unsafe { nut_curl_init() }) == 0,
            "libcurl initialization failed"
        );
        let address = &self.proxy.address;
        let proxy = match self.proxy.mode {
            Mode::System if !self.local => None,
            Mode::Direct | Mode::System => Some(String::new()),
            Mode::Http => Some(format!("http://{address}")),
            Mode::Https => Some(format!("https://{address}")),
            Mode::Socks4 => Some(format!("socks4a://{address}")),
            Mode::Socks5 => Some(format!("socks5h://{address}")),
            Mode::Pac => bail!("PAC scripts require an explicit proxy on this platform"),
        }
        .map(CString::new)
        .transpose()?;
        let src = self
            .adapter
            .as_ref()
            .map(|a| {
                let ip = a
                    .ips
                    .iter()
                    .find(|ip| ip.is_ipv4())
                    .or(a.ips.first())
                    .context("Network disconnected")?;
                Ok::<_, anyhow::Error>(CString::new(ip.to_string())?)
            })
            .transpose()?;
        let login = |v: &Option<(String, String)>| {
            v.as_ref()
                .map(|(u, p)| CString::new(format!("{u}:{p}")))
                .transpose()
        };
        let auth = login(&self.auth)?;
        let proxy_auth = login(&self.proxy_login)?;
        let ptr = |s: &Option<CString>| s.as_ref().map_or(std::ptr::null(), |v| v.as_ptr());
        let mut status = 0;
        let mut raw = std::ptr::null();
        let mut error = [0 as c_char; 512];
        let mut headers = CString::new(self.headers(range, validator)?)?.into_bytes_with_nul();
        // libcurl copies string options. The response owns the returned header buffer.
        let stream = unsafe {
            nut_request(
                CString::new(self.raw.as_str())?.as_ptr(),
                CString::new(self.agent.as_str())?.as_ptr(),
                headers.as_mut_ptr(),
                ptr(&proxy),
                ptr(&auth),
                ptr(&proxy_auth),
                ptr(&src),
                self.secure.into(),
                &mut status,
                &mut raw,
                error.as_mut_ptr(),
            )
        };
        let stream = NonNull::new(stream).with_context(|| {
            format!(
                "Transfer failed: {}",
                unsafe { CStr::from_ptr(error.as_ptr()) }.to_string_lossy()
            )
        })?;
        let response = Response {
            stream,
            status: status as u16,
            headers: unsafe { CStr::from_ptr(raw) }
                .to_string_lossy()
                .into_owned(),
        };
        response.check_encoding()?;
        Ok(response)
    }
}
pub struct Response {
    stream: NonNull<c_void>,
    pub status: u16,
    headers: String,
}
impl Response {
    pub fn header(&self, name: &str) -> Option<String> {
        self.headers
            .lines()
            .filter_map(|s| s.split_once(':'))
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.trim().to_owned())
    }
    pub fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let n = unsafe { nut_read(self.stream.as_ptr(), buf.as_mut_ptr(), buf.len()) };
        usize::try_from(n).map_err(|_| io::Error::other("Transfer interrupted"))
    }
}
impl Drop for Response {
    fn drop(&mut self) {
        unsafe { nut_close(self.stream.as_ptr()) };
    }
}
