use super::*;

// Shell notifications can be sent directly to the window procedure. Forward them
// to the desktop loop so nested Windows dispatchers never mutate Manager.
pub const CALLBACK: u32 = WM_APP + 20;
pub const EVENT: u32 = WM_APP + 23;
pub fn install(icon: &mut NOTIFYICONDATAW) -> bool {
    unsafe {
        if !Shell_NotifyIconW(NIM_ADD, icon).as_bool() {
            return false;
        }
        icon.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let _ = Shell_NotifyIconW(NIM_SETVERSION, icon);
        true
    }
}
pub fn event(msg: u32) -> Option<u32> {
    match msg & 0xffff {
        WM_LBUTTONUP | WM_LBUTTONDBLCLK | NIN_SELECT | 0x401 => Some(1),
        WM_RBUTTONUP if msg >> 16 == 0 => Some(0),
        WM_CONTEXTMENU => Some(0),
        _ => None,
    }
}
pub fn command(id: i32) -> Option<&'static str> {
    match id {
        3 => Some("help"),
        4 => Some("about"),
        5 | 7 => Some("license"),
        6 => Some("support"),
        8 => Some("limit:on"),
        9 => Some("limit:off"),
        10 => Some("speed"),
        11 => Some("drop"),
        _ => None,
    }
}
struct Menu(HMENU);
impl Drop for Menu {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyMenu(self.0);
        }
    }
}
fn build(lang: &str, enabled: bool) -> Result<Menu> {
    unsafe {
        let menu = Menu(CreatePopupMenu()?);
        let sub = Menu(CreatePopupMenu()?);
        let item =
            |target: HMENU, id: usize, en: &str, fa: &str, flags: MENU_ITEM_FLAGS| -> Result<()> {
                let title = if lang == "fa" {
                    fa
                } else {
                    crate::locale::label(lang, en)
                };
                AppendMenuW(target, MF_STRING | flags, id, &HSTRING::from(title))?;
                Ok(())
            };
        let sep = |target: HMENU| AppendMenuW(target, MF_SEPARATOR, 0, None);
        let row = |id, en, fa| item(menu.0, id, en, fa, MF_STRING);
        row(3, "Help", "راهنما")?;
        row(4, "About NDM", "دربارهٔ NDM")?;
        row(5, "NDM is free to use", "استفاده از NDM رایگان است")?;
        sep(menu.0)?;
        let contact = if support::has_repository() {
            MF_STRING
        } else {
            MF_GRAYED
        };
        item(menu.0, 6, "Contact us", "تماس با ما", contact)?;
        row(7, "Donate", "حمایت مالی")?;
        sep(menu.0)?;
        item(sub.0, 8, "Turn on", "روشن", MF_STRING)?;
        item(sub.0, 9, "Turn off", "خاموش", MF_STRING)?;
        CheckMenuRadioItem(sub.0, 8, 9, if enabled { 8 } else { 9 }, MF_BYCOMMAND.0)?;
        sep(sub.0)?;
        item(sub.0, 10, "Settings...", "تنظیمات…", MF_STRING)?;
        item(
            menu.0,
            sub.0.0 as usize,
            "Speed Limiter",
            "محدودیت سرعت",
            MF_POPUP,
        )?;
        std::mem::forget(sub); // Windows destroys attached submenus with their parent.
        sep(menu.0)?;
        row(11, "Show drop target", "نمایش محل رها کردن لینک")?;
        row(1, "Restore", "نمایش برنامه")?;
        sep(menu.0)?;
        row(2, "Exit", "خروج")?;
        Ok(menu)
    }
}
pub fn show(h: HWND, lang: &str, enabled: bool) -> Result<i32> {
    let menu = build(lang, enabled)?;
    unsafe {
        let mut pt = POINT::default();
        GetCursorPos(&mut pt)?;
        let _ = SetForegroundWindow(h);
        #[cfg(feature = "ui-test")]
        if test_port().is_some() {
            // Exercise the real popup loop with Up and Enter addressed only to this QA window.
            use windows::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VK_UP};
            let target = h.0 as usize;
            std::thread::spawn(move || {
                for key in [VK_UP, VK_RETURN] {
                    std::thread::sleep(std::time::Duration::from_millis(150));
                    let _ = PostMessageW(
                        Some(HWND(target as _)),
                        WM_KEYDOWN,
                        WPARAM(key.0 as usize),
                        LPARAM(1),
                    );
                }
            });
        }
        let action = TrackPopupMenu(
            menu.0,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            pt.x,
            pt.y,
            Some(0),
            h,
            None,
        )
        .0;
        let _ = PostMessageW(Some(h), WM_NULL, WPARAM(0), LPARAM(0));
        Ok(action)
    }
}
pub const FILE_CALLBACK: u32 = WM_APP + 24;
pub const FILE_EVENT: u32 = WM_APP + 25;
pub struct Downloads {
    icon: NOTIFYICONDATAW,
    hidden: Vec<HWND>,
    installed: bool,
}
impl Downloads {
    pub fn new(main: HWND, module: HINSTANCE) -> Self {
        let mut icon = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: main,
            uID: 2,
            uCallbackMessage: FILE_CALLBACK,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE | NIF_SHOWTIP,
            hIcon: unsafe { LoadIconW(Some(module), PCWSTR(3usize as _)).unwrap_or_default() },
            ..Default::default()
        };
        for (a, b) in icon.szTip.iter_mut().zip("NDM Downloads".encode_utf16()) {
            *a = b
        }
        Self {
            icon,
            hidden: vec![],
            installed: false,
        }
    }
    pub fn hide(&mut self, h: HWND) -> bool {
        if !self.installed {
            self.installed = install(&mut self.icon);
        }
        if self.installed && !self.hidden.contains(&h) {
            self.hidden.push(h);
            unsafe {
                let _ = ShowWindow(h, SW_HIDE);
            }
        }
        self.installed
    }
    pub fn restart(&mut self) {
        if !self.hidden.is_empty() {
            self.installed = install(&mut self.icon);
            if !self.installed {
                self.restore(None);
            }
        }
    }
    pub fn forget(&mut self, h: HWND) {
        self.hidden.retain(|v| *v != h);
        if self.installed && self.hidden.is_empty() {
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &self.icon);
            }
            self.installed = false;
        }
    }
    pub fn restore(&mut self, one: Option<HWND>) {
        for h in self.hidden.clone() {
            if one.is_none() || one == Some(h) {
                self.forget(h);
                unsafe {
                    let _ = ShowWindow(h, SW_RESTORE);
                    let _ = SetForegroundWindow(h);
                }
            }
        }
    }
    pub fn menu(&mut self, screens: &[Screen], manager: &Manager) -> Result<()> {
        if self.hidden.is_empty() {
            return Ok(());
        }
        unsafe {
            let menu = Menu(CreatePopupMenu()?);
            let fa = manager.data.settings.lang == "fa";
            AppendMenuW(
                menu.0,
                MF_STRING,
                1,
                if fa {
                    w!("بازگرداندن همهٔ پنجره‌های دانلود")
                } else {
                    w!("Restore all download windows")
                },
            )?;
            AppendMenuW(menu.0, MF_SEPARATOR, 0, None)?;
            for (i, h) in self.hidden.iter().enumerate() {
                if let Some(s) = screens.iter().find(|s| s.h == *h)
                    && let Some(j) = manager
                        .data
                        .jobs
                        .iter()
                        .find(|j| Some(j.id.as_str()) == s.params["id"].as_str())
                {
                    let pct = j
                        .total
                        .filter(|&n| n > 0)
                        .map(|n| format!("{}%", (j.done as u128 * 100 / n as u128).min(100)))
                        .unwrap_or_else(|| "…".into());
                    let title = format!("{} {}", pct, j.name.replace('&', "&&"));
                    AppendMenuW(menu.0, MF_STRING, i + 2, &HSTRING::from(title))?;
                }
            }
            let mut pt = POINT::default();
            GetCursorPos(&mut pt)?;
            let _ = SetForegroundWindow(self.icon.hWnd);
            let id = TrackPopupMenu(
                menu.0,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                Some(0),
                self.icon.hWnd,
                None,
            )
            .0;
            let _ = PostMessageW(Some(self.icon.hWnd), WM_NULL, WPARAM(0), LPARAM(0));
            if id == 1 {
                self.restore(None)
            } else if id >= 2
                && let Some(h) = self.hidden.get(id as usize - 2).copied()
            {
                self.restore(Some(h))
            }
        }
        Ok(())
    }
}
impl Drop for Downloads {
    fn drop(&mut self) {
        if self.installed {
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &self.icon);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shell_events_and_commands() {
        assert_eq!(event(WM_LBUTTONUP), Some(1));
        assert_eq!(event((1 << 16) | NIN_SELECT), Some(1));
        assert_eq!(event((1 << 16) | WM_CONTEXTMENU), Some(0));
        assert_eq!(event(WM_MOUSEMOVE), None);
        unsafe {
            for enabled in [true, false] {
                let tree = build("fa", enabled).unwrap();
                assert_eq!(GetMenuItemCount(Some(tree.0)), 13);
                let nested = GetSubMenu(tree.0, 7);
                assert_eq!(GetMenuItemCount(Some(nested)), 4);
                assert_eq!(GetMenuItemID(tree.0, 12), 2);
                assert_eq!(
                    GetMenuState(nested, 8, MF_BYCOMMAND) & MF_CHECKED.0 != 0,
                    enabled
                );
            }
        }
    }
}
