use crate::proxy::{Mode, Proxy};
use anyhow::{Context, Result, bail, ensure};
use std::io;

#[cfg(windows)]
include!("windows_http.rs");
#[cfg(unix)]
include!("unix/http.rs");

impl Url {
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

    fn headers(&self, range: Option<(u64, u64)>, validator: Option<&str>) -> Result<String> {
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
        Ok(headers)
    }
}
impl Response {
    fn check_encoding(&self) -> Result<()> {
        if let Some(enc) = self.header(CONTENT_ENCODING)
            && !enc.eq_ignore_ascii_case("identity")
        {
            bail!("Unexpected content encoding: {enc}");
        }
        Ok(())
    }
    pub fn len(&self) -> Option<u64> {
        self.header(CONTENT_LENGTH)?.parse().ok()
    }
    pub fn disposition(&self) -> Option<String> {
        self.header(CONTENT_DISPOSITION)
    }
    pub fn tag(&self) -> Option<String> {
        self.header(ETAG)
            .filter(|s| s.starts_with('"') && s.ends_with('"'))
            .or_else(|| self.header(LAST_MODIFIED).filter(|s| !s.is_empty()))
    }
    pub fn range(&self) -> Option<(u64, u64, u64)> {
        let h = self.header(CONTENT_RANGE)?.to_ascii_lowercase();
        let (span, total) = h.strip_prefix("bytes ")?.split_once('/')?;
        let (first, last) = span.split_once('-')?;
        Some((first.parse().ok()?, last.parse().ok()?, total.parse().ok()?))
    }
}
