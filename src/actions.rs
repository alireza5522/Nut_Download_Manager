use super::*;
pub fn open(h: HWND, path: &Path, choose: bool) -> Result<()> {
    ensure!(path.is_absolute() && path.is_file(), "File not found");
    let file = HSTRING::from(path.as_os_str());
    unsafe {
        if choose {
            let item = OPENASINFO {
                pcszFile: PCWSTR(file.as_ptr()),
                pcszClass: PCWSTR::null(),
                oaifInFlags: OAIF_EXEC,
            };
            SHOpenWithDialog(Some(h), &item)?;
        } else {
            let status = ShellExecuteW(Some(h), w!("open"), &file, None, None, SW_SHOWNORMAL);
            ensure!(status.0 as isize > 32, "Windows could not open this file");
        }
    }
    Ok(())
}
pub fn type_name(name: &str) -> String {
    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
    let mut info = SHFILEINFOW::default();
    let ext = Path::new(name)
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_uppercase();
    unsafe {
        SHGetFileInfoW(
            &HSTRING::from(format!("file.{ext}")),
            FILE_ATTRIBUTE_NORMAL,
            Some(&mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES,
        );
    }
    let text = String::from_utf16_lossy(&info.szTypeName)
        .trim_end_matches('\0')
        .to_string();
    if ext.is_empty() {
        text
    } else if text.is_empty() {
        ext
    } else {
        format!("{ext} - {text}")
    }
}
pub fn category(m: &mut Manager, q: &Value) -> Result<()> {
    let key = q["id"].as_str().context("Category")?;
    ensure!(
        (key.starts_with('@') && key.len() <= 160 && !key.contains(':'))
            || matches!(
                key,
                "archive" | "document" | "music" | "program" | "video" | "image" | "other"
            ),
        "Invalid category"
    );
    ensure!(
        Path::new(q["folder"].as_str().unwrap_or_default()).is_absolute(),
        "Choose an absolute folder"
    );
    let d = &mut m.data.settings.display;
    d["paths"][key] = q["folder"].clone();
    d["rules"][key] = q["rule"].clone();
    m.save()
}

#[link(name = "PowrProf")]
unsafe extern "system" {
    fn SetSuspendState(hibernate: u8, force: u8, disable_wake: u8) -> u8;
}

fn confirm(message: &str) -> bool {
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(message),
            TITLE,
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION | MB_SETFOREGROUND,
        ) == IDYES
    }
}
fn system_action(program: &str, args: &[&str]) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let status = std::process::Command::new(known_folder(&FOLDERID_System)?.join(program))
        .args(args)
        .creation_flags(0x08000000)
        .status()?;
    ensure!(status.success(), "{program} failed ({status})");
    Ok(())
}
fn after(h: HWND, label: &str, c: queue::Completion, fa: bool) -> Result<()> {
    if !c.file.is_empty()
        && confirm(&format!(
            "{label}\n{}\n{}",
            if fa {
                "فایل زیر باز شود؟"
            } else {
                "Open this file?"
            },
            c.file
        ))
    {
        open(h, Path::new(&c.file), false)?;
    }
    if c.hang
        && confirm(&format!(
            "{label}\n{}",
            if fa {
                "اتصال شماره‌گیری یا VPN ویندوز قطع شود؟"
            } else {
                "Disconnect Windows dial-up or VPN connections?"
            }
        ))
    {
        system_action("rasdial.exe", &["/disconnect"])?;
    }
    if matches!(c.power.as_str(), "shutdown" | "restart" | "sleep") {
        let prompt = match (c.power.as_str(), fa) {
            ("shutdown", true) => "رایانه خاموش شود؟",
            ("restart", true) => "رایانه راه‌اندازی مجدد شود؟",
            (_, true) => "رایانه به خواب برود؟",
            ("shutdown", false) => "Shut down the computer now?",
            ("restart", false) => "Restart the computer now?",
            _ => "Put the computer to sleep now?",
        };
        let warn = if c.force && c.power != "sleep" {
            if fa {
                "\nبرنامه‌ها به اجبار بسته می‌شوند و تغییرات ذخیره‌نشده از دست می‌روند."
            } else {
                "\nForce closing apps will discard unsaved changes."
            }
        } else {
            ""
        };
        if confirm(&format!("{label}\n{prompt}{warn}")) {
            if c.power == "sleep" {
                ensure!(unsafe { SetSuspendState(0, 0, 0) } != 0, "Sleep failed");
            } else {
                let mut args = vec![if c.power == "restart" { "/r" } else { "/s" }, "/t", "0"];
                if c.force {
                    args.push("/f")
                }
                system_action("shutdown.exe", &args)?;
            }
        }
    }
    Ok(())
}

pub fn finish(h: HWND, m: &mut Manager) {
    let fa = m.data.settings.lang == "fa";
    for (key, c) in std::mem::take(&mut m.completed) {
        if cfg!(feature = "ui-test") {
            continue;
        }
        if let Some(j) = m.data.jobs.iter().find(|j| j.id == key) {
            let config = &m.data.settings.display["options"]["virus"];
            if let Some(exe) = config["path"].as_str().filter(|v| !v.is_empty()) {
                let path = j.folder.join(&j.name);
                let args = config["args"].as_str().unwrap_or_default();
                let intro = if fa {
                    "این فایل با برنامهٔ زیر بررسی شود؟"
                } else {
                    "Run this scanner on the downloaded file?"
                };
                if confirm(&format!("{intro}\n{exe} {args}\n{}", path.display()))
                    && let Err(e) = scan_file(exe, args, &path)
                {
                    unsafe {
                        MessageBoxW(
                            Some(h),
                            &HSTRING::from(e.to_string()),
                            TITLE,
                            MB_OK | MB_ICONERROR,
                        );
                    }
                }
            }
        }
        if c.dialog {
            if let Some(j) = m.data.jobs.iter().find(|j| j.id == key) {
                let path = j.folder.join(&j.name);
                let msg = if fa {
                    "دانلود تمام شد. پوشهٔ فایل باز شود؟"
                } else {
                    "Download complete. Show the file in its folder?"
                };
                std::thread::spawn(move || {
                    if confirm(&format!("{}\n\n{msg}", path.display())) {
                        unsafe {
                            if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() {
                                let _ = reveal(&path, true);
                                CoUninitialize();
                            }
                        }
                    }
                });
            }
            continue;
        }
        if c.exit
            && !m
                .data
                .jobs
                .iter()
                .any(|j| matches!(j.state, State::Running | State::Queued))
        {
            m.exit = true;
        }
        let label = m
            .data
            .jobs
            .iter()
            .find(|j| j.id == key)
            .map_or(key.as_str(), |j| j.name.as_str());
        if let Err(e) = after(h, label, c, fa) {
            unsafe {
                MessageBoxW(
                    Some(h),
                    &HSTRING::from(e.to_string()),
                    TITLE,
                    MB_OK | MB_ICONERROR,
                );
            }
        }
    }
}

fn scan_file(exe: &str, params: &str, path: &Path) -> Result<()> {
    let program = Path::new(exe);
    ensure!(
        program.is_absolute()
            && program.is_file()
            && exe.to_ascii_lowercase().ends_with(".exe")
            && !exe.starts_with(r"\")
            && program != path,
        "Choose a local virus scanner executable"
    );
    let mut command = std::process::Command::new(program);
    let mut has_file = false;
    unsafe {
        let mut count = 0;
        let argv = CommandLineToArgvW(&HSTRING::from(format!("scanner {params}")), &mut count);
        ensure!(!argv.is_null(), "Invalid scanner parameters");
        for token in std::slice::from_raw_parts(argv, count as usize)
            .iter()
            .skip(1)
        {
            let arg = token.to_string().unwrap_or_default();
            has_file |= arg.contains("[File]");
            command.arg(arg.replace("[File]", &path.to_string_lossy()));
        }
        let _ = LocalFree(Some(HLOCAL(argv.cast())));
    }
    if !has_file {
        command.arg(path);
    }
    command.spawn()?;
    Ok(())
}
