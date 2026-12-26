//! Native messaging endpoint for Chromium and Firefox. Pass the selected URL and route only.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    process::Command,
};

#[derive(Deserialize, Serialize)]
struct Message {
    #[serde(default)]
    url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    links: Vec<String>,
    #[serde(default, skip_serializing)]
    options: bool,
    #[serde(default)]
    proxy: Option<serde_json::Value>,
}

fn parse(mut input: impl Read) -> Result<Message> {
    let mut len = [0u8; 4];
    input.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    ensure!((1..=65536).contains(&len), "Invalid message size");
    let mut raw = vec![0; len];
    input.read_exact(&mut raw)?;
    let msg: Message = serde_json::from_slice(&raw)?;
    if msg.options {
        return Ok(msg);
    }
    ensure!(msg.links.len() <= 500, "Too many links");
    for url in std::iter::once(&msg.url).chain(msg.links.iter()) {
        ensure!(
            url.len() <= 16384
                && (url.starts_with("https://") || url.starts_with("http://"))
                && !url
                    .chars()
                    .any(|c| c.is_control() || matches!(c, '\\' | '"')),
            "Invalid URL"
        );
    }
    Ok(msg)
}
fn launch() -> Result<String> {
    let msg = parse(io::stdin().lock())?;
    if msg.options {
        let path =
            std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").context("Local app data")?)
                .join("Nut/browser-options.json");
        if !path.exists() {
            return Ok("{}".into());
        }
        let data = std::fs::read_to_string(path)?;
        ensure!(data.len() < 1024 * 1024, "Options too large");
        return Ok(data);
    }
    let payload = serde_json::to_string(&msg)?;
    ensure!(payload.len() <= 30000, "Use smaller batches");
    let exe = std::env::current_exe()?
        .parent()
        .context("Missing app folder")?
        .join("Nut.exe");
    // The browser waits for EOF on its native-messaging pipe. Redirecting
    // stdio alone can still leave inherited copies open in the desktop app.
    use windows_sys::Win32::{
        Foundation::{HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE, SetHandleInformation},
        System::Console::{GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE},
    };
    for channel in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        unsafe {
            let h = GetStdHandle(channel);
            if !h.is_null() && h != INVALID_HANDLE_VALUE {
                SetHandleInformation(h, HANDLE_FLAG_INHERIT, 0);
            }
        }
    }
    // Firefox closes its Windows job when the native messaging host exits.
    // The download manager must outlive that job.
    use std::os::windows::process::CommandExt;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x01000000;
    let mut command = Command::new(exe);
    command
        .arg(payload)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if std::env::args_os()
        .nth(2)
        .is_some_and(|id| id == "integration@nut-download-manager.local")
    {
        command.creation_flags(CREATE_BREAKAWAY_FROM_JOB);
    }
    command.spawn()?;
    Ok(r#"{"accepted":true}"#.to_owned())
}
fn main() -> io::Result<()> {
    let reply = launch().unwrap_or_else(|_| r#"{"accepted":false}"#.to_owned());
    let mut out = io::stdout().lock();
    out.write_all(&(reply.len() as u32).to_le_bytes())?;
    out.write_all(reply.as_bytes())?;
    out.flush()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn wire(url: &str) -> Vec<u8> {
        let data = serde_json::to_vec(&serde_json::json!({"url":url})).unwrap();
        let mut bytes = (data.len() as u32).to_le_bytes().to_vec();
        bytes.extend(data);
        bytes
    }
    #[test]
    fn framed_messages() {
        let url = "https://example.com/سلام.pdf?x=1&y=2";
        assert_eq!(parse(wire(url).as_slice()).unwrap().url, url);
        for bad in [
            "file:///test.txt",
            "--install",
            "http://a\r\nbad",
            "javascript:alert(1)",
        ] {
            assert!(parse(wire(bad).as_slice()).is_err())
        }
        assert!(parse(&[0xffu8; 4][..]).is_err());
        assert!(parse(&[0x08u8, 0, 0, 0, 1][..]).is_err());
    }
}
