//! Fetch exactly one document. Offer links for review without running page scripts.
use crate::{http::Url, proxy::Proxy};
use anyhow::{Result, ensure};

pub fn read_page(address: &str, proxy: &Proxy) -> Result<String> {
    let mut res = Url::parse(address)?
        .route(proxy, None)?
        .request(None, None)?;
    ensure!(res.status == 200, "HTTP {}", res.status);
    let mut data = vec![];
    let mut buf = [0; 8192];
    loop {
        let n = res.read(&mut buf)?;
        if n == 0 {
            break;
        }
        ensure!(data.len() + n <= 2_000_000, "Page exceeds 2 MB");
        data.extend_from_slice(&buf[..n]);
    }
    Ok(String::from_utf8_lossy(&data).into_owned())
}
