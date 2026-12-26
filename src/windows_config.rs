use std::ptr::{null, null_mut};
use windows_sys::Win32::{Media::Audio::*, NetworkManagement::Rras::*, Security::Cryptography::*};

pub fn pick(h: HWND, q: &Value) -> Result<Option<String>> {
    let kind = q["kind"].as_str().unwrap_or_default();
    #[cfg(feature = "ui-test")]
    if test_port().is_some() {
        return Ok(Some(
            match kind {
                "exe" => r"C:\QA\browser.exe",
                "wav" => r"C:\QA\bell.wav",
                "any" => r"C:\QA\scanner.dat",
                "folder" => q["initial"].as_str().unwrap_or_default(),
                _ => anyhow::bail!("Invalid picker"),
            }
            .to_owned(),
        ));
    }
    if kind == "folder" {
        return choose_folder(h, q["initial"].as_str().unwrap_or_default());
    }
    let (label, filter) = match kind {
        "wav" => (w!("Wave audio (*.wav)"), w!("*.wav")),
        "exe" => (w!("Applications (*.exe)"), w!("*.exe")),
        "any" => (w!("All files"), w!("*.*")),
        _ => anyhow::bail!("Unknown file type"),
    };
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        d.SetOptions(
            d.GetOptions()? | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM | FOS_DONTADDTORECENT,
        )?;
        d.SetFileTypes(&[Common::COMDLG_FILTERSPEC {
            pszName: label,
            pszSpec: filter,
        }])?;
        if d.Show(Some(h)).is_err() {
            return Ok(None);
        }
        let path =
            CoTaskMemPWSTR::from(d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?).to_string();
        ensure!(
            kind == "any" || path.to_ascii_lowercase().ends_with(&format!(".{kind}")),
            "Wrong file type"
        );
        Ok(Some(path))
    }
}
pub fn play(path: &str) -> Result<()> {
    ensure!(
        path.to_ascii_lowercase().ends_with(".wav") && Path::new(path).is_file(),
        "Select a valid WAV file"
    );
    if !cfg!(feature = "ui-test") {
        ensure!(
            unsafe {
                PlaySoundW(
                    http::wide(path).as_ptr(),
                    null_mut(),
                    SND_FILENAME | SND_ASYNC | SND_NODEFAULT,
                )
            } != 0,
            "Cannot play WAV file"
        );
    }
    Ok(())
}
// Protect saved credentials in the current Windows user account. Never return
// decrypted secrets to a webview, log or command line.
fn dpapi(mut data: Vec<u8>, encode: bool) -> Result<Vec<u8>> {
    ensure!(data.len() < 65536, "Password too long");
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_mut_ptr(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let success = if encode {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        data.fill(0);
        ensure!(success != 0, "Windows could not access the saved password");
        let result = if out.cbData == 0 {
            vec![]
        } else {
            let slice = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
            let bytes = slice.to_vec();
            slice.fill(0);
            bytes
        };
        windows_sys::Win32::Foundation::LocalFree(out.pbData.cast());
        Ok(result)
    }
}
pub fn seal(value: &str) -> Result<Value> {
    Ok(json!(dpapi(value.as_bytes().to_vec(), true)?))
}
fn password(blob: &Value) -> Result<String> {
    if blob.is_null() {
        return Ok(String::new());
    }
    Ok(String::from_utf8(dpapi(
        serde_json::from_value(blob.clone())?,
        false,
    )?)?)
}
pub fn ras_entries() -> Vec<String> {
    if cfg!(feature = "ui-test") {
        return vec!["QA VPN".into()];
    }
    let mut rows = vec![RASENTRYNAMEW::default(); 16];
    let mut count = 0;
    for _ in 0..2 {
        let mut bytes = size_of_val(&rows[..]) as u32;
        rows[0].dwSize = size_of::<RASENTRYNAMEW>() as u32;
        let rc =
            unsafe { RasEnumEntriesW(null(), null(), rows.as_mut_ptr(), &mut bytes, &mut count) };
        if rc == 0 {
            return rows
                .iter()
                .take(count as usize)
                .map(|r| {
                    String::from_utf16_lossy(&r.szEntryName)
                        .trim_end_matches('\0')
                        .to_owned()
                })
                .collect();
        }
        if rc != 603 || bytes > 8 * 1024 * 1024 {
            break;
        }
        rows.resize(
            (bytes as usize).div_ceil(size_of::<RASENTRYNAMEW>()),
            Default::default(),
        );
    }
    vec![]
}
fn wide_field<const N: usize>(s: &str) -> Result<[u16; N]> {
    let w = http::wide(s);
    ensure!(w.len() <= N, "Windows connection field too long");
    let mut buffer = [0; N];
    buffer[..w.len()].copy_from_slice(&w);
    Ok(buffer)
}
pub fn dial(q: &Value, s: &model::Settings) -> Result<()> {
    let name = q["dialName"].as_str().context("Select a connection")?;
    ensure!(
        ras_entries().iter().any(|e| e == name),
        "Unknown Windows VPN or dial-up connection"
    );
    let old = &s.display["options"];
    let mut pass = q["pass"].as_str().unwrap_or_default().to_owned();
    if pass.is_empty() && q["dialName"] == old["dialName"] && q["dialUser"] == old["dialUser"] {
        pass = password(&old["dialSecret"])?;
    }
    let user = q["dialUser"].as_str().unwrap_or_default().to_owned();
    let name = name.to_owned();
    let retries = q["dialRetries"].as_u64().unwrap_or(1);
    let seconds = q["dialSeconds"].as_u64().unwrap_or(30).clamp(1, 86400);
    if cfg!(feature = "ui-test") {
        return Ok(());
    }
    ensure!(
        user.encode_utf16().count() <= 256 && pass.encode_utf16().count() <= 256,
        "Windows connection field too long"
    );
    static DIALING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::SeqCst;
    ensure!(!DIALING.swap(true, SeqCst), "Already dialing");
    std::thread::spawn(move || {
        let mut params = RASDIALPARAMSW {
            dwSize: size_of::<RASDIALPARAMSW>() as u32,
            szEntryName: wide_field(&name).unwrap_or([0; 257]),
            szUserName: wide_field(&user).unwrap_or([0; 257]),
            szPassword: wide_field(&pass).unwrap_or([0; 257]),
            ..Default::default()
        };
        unsafe {
            let mut attempt = 0;
            loop {
                let mut conn = null_mut();
                let code = RasDialW(null(), null(), &params, 0, null(), &mut conn);

                if code != 0 {
                    if !conn.is_null() {
                        RasHangUpW(conn);
                    }
                    // Retry a busy or unavailable line only. Authentication errors stop here.
                    if matches!(code, 676 | 678 | 679 | 680 | 718 | 800)
                        && (retries == 0 || attempt < retries)
                    {
                        attempt += 1;
                        std::thread::sleep(std::time::Duration::from_secs(seconds));
                        continue;
                    }
                    MessageBoxW(
                        None,
                        &HSTRING::from(format!("Windows VPN / Dial Up · {name}\nError {code}")),
                        TITLE,
                        MB_OK | MB_ICONERROR,
                    );
                }
                break;
            }
            params.szPassword.fill(0);
            DIALING.store(false, SeqCst);
        }
    });
    Ok(())
}
