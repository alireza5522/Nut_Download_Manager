use std::{env, fs, path::PathBuf, process::Command};

// A split pistachio with a pair of tilted orbits. Render each Explorer size
// separately so the thin strokes stay visible in the notification area.
fn pixel(x: f64, y: f64, thickness: f64) -> Option<[u8; 3]> {
    let ellipse = |u: f64, v: f64, w: f64, h: f64| (u / w).powi(2) + (v / h).powi(2);
    let mut col = None;
    let u = x * 0.937 + y * 0.349;
    let v = -x * 0.349 + y * 0.937;
    let a = ellipse(u, v, 48.0, 20.0);
    let b = ellipse(x * 0.937 - y * 0.349, x * 0.349 + y * 0.937, 48.0, 20.0);
    let ring = |r: f64| (r.sqrt() - 1.).abs() < thickness;
    if ring(a) {
        col = Some([41, 185, 173]);
    }
    if ring(b) {
        col = Some([246, 174, 48]);
    }
    let u = x * 0.94 + y * 0.341;
    let v = -x * 0.341 + y * 0.94;
    let shell = ellipse(u, v, 28.5 + v * 0.115, 43.0);
    if shell <= 1.0 {
        let light = (0.5 - u * 0.011 - v * 0.005).clamp(0., 1.);
        let shade = |dark: [u8; 3], bright: [u8; 3]| {
            std::array::from_fn(|i| {
                (dark[i] as f64 * (1. - light) + bright[i] as f64 * light) as u8
            })
        };
        let mut nut = shade([189, 115, 43], [255, 245, 191]);
        if shell > 0.88 {
            nut = [99, 62, 27];
        } else if u < 0. && shell > 0.58 {
            nut = [255, 243, 193];
        } else if u > 0. && shell > 0.72 {
            nut = [245, 192, 107];
        }
        let gap = ellipse(u + 2., v + 13., 18.5 - v * 0.1, 39.);
        if gap < 1.17 && shell < 0.86 {
            nut = [255, 243, 185];
        }
        if gap < 0.91 {
            nut = [85, 53, 31];
        }
        if ellipse(u + 2., v + 10., 15.4, 28.5) < 1. {
            nut = shade([59, 110, 15], [211, 248, 76]);
            if ellipse(u + 7.5, v + 18., 6., 14.) < 1. {
                nut = [206, 243, 85];
            }
            if ellipse(u + 9., v + 22., 2.8, 7.) < 1. {
                nut = [245, 255, 177];
            }
        }
        col = Some(nut);
    }
    if ring(a) && v > 0. {
        col = Some([39, 217, 180]);
    }
    if ring(b) && x * 0.349 + y * 0.937 > 0. {
        col = Some([255, 189, 56]);
    }
    col
}
fn classic_pixel(x: f64, y: f64) -> Option<[u8; 3]> {
    let u = x * 0.94 + y * 0.34;
    let v = -x * 0.34 + y * 0.94;
    let pod = (u / 34.).powi(2) + (v / 47.).powi(2);
    if pod > 1. {
        None
    } else if pod > 0.80 {
        Some([82, 60, 28])
    } else if (u / 20.).powi(2) + ((v + 10.) / 30.).powi(2) < 1. {
        Some(if u < -6. {
            [187, 236, 63]
        } else {
            [74, 151, 35]
        })
    } else {
        Some([250, 213, 134])
    }
}
fn arrows(x: f64, y: f64) -> Option<[u8; 3]> {
    for offset in [-1., 0., 1.] {
        let u = x + offset * 23.;
        let v = y - offset * 28.;
        if (-20.0..22.0).contains(&u) && v.abs() < (22. - u) * 0.45 {
            return Some(if v < 0. {
                [126, 255, 86]
            } else {
                [23, 175, 48]
            });
        }
    }
    None
}
fn icon(kind: u8) -> Vec<u8> {
    icon_sizes(kind, &[16, 20, 24, 32, 40, 48, 64, 96, 128, 256])
}
fn icon_sizes(kind: u8, sizes: &[u32]) -> Vec<u8> {
    let mut out = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut images = Vec::new();
    for &n in sizes {
        let offset = 6 + 16 * sizes.len() as u32 + images.len() as u32;
        let mask = n.div_ceil(32) * 4 * n;
        let len = 40 + n * n * 4 + mask;
        out.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        out.extend(len.to_le_bytes());
        out.extend(offset.to_le_bytes());
        for v in [40, n, 2 * n, 0x200001, 0, n * n * 4, 0, 0, 0, 0] {
            images.extend(v.to_le_bytes());
        }
        for y in (0..n).rev() {
            for x in 0..n {
                let mut rgb = [0u32; 3];
                let mut alpha = 0u32;
                let coord = |p: u32| (p as f64 + 0.5) * 25. / n as f64 - 50.;
                for j in 0..4 {
                    for i in 0..4 {
                        let color = if kind == 2 {
                            arrows(coord(x * 4 + i), coord(y * 4 + j))
                        } else if kind == 1 {
                            classic_pixel(coord(x * 4 + i), coord(y * 4 + j))
                        } else {
                            pixel(
                                coord(x * 4 + i),
                                coord(y * 4 + j),
                                if n <= 24 { 0.106 } else { 0.066 },
                            )
                        };
                        if let Some(color) = color {
                            for k in 0..3 {
                                rgb[k] += color[k] as u32;
                            }
                            alpha += 1;
                        }
                    }
                }
                for value in rgb.into_iter().rev() {
                    images.push((value / alpha.max(1)) as u8);
                }
                images.push(((alpha * 255 + 8) / 16) as u8);
            }
        }
        images.resize(images.len() + mask as usize, 0);
    }
    out.extend(images);
    out
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // Keep each translation catalog separate so the app only parses its active language.
    println!("cargo:rerun-if-changed=ui/dictionary.json");
    let languages: serde_json::Value =
        serde_json::from_str(include_str!("ui/dictionary.json")).unwrap();
    let mut arms = String::new();
    for (lang, words) in languages.as_object().unwrap() {
        let data = words.to_string();
        arms.push_str(&format!("{lang:?} => {{ static D: LazyLock<Value> = LazyLock::new(|| serde_json::from_str({data:?}).unwrap()); &D }},\n"));
    }
    fs::write(
        out.join("catalog.rs"),
        format!("match lang {{ {arms} _ => &Value::Null }}"),
    )
    .unwrap();
    // Assemble the embedded WebView document once, not every time a window opens.
    println!("cargo:rerun-if-changed=ui");
    let html = include_str!("ui/index.html")
        .replace("/*BASE*/", include_str!("ui/base.js"))
        .replace("/*LANGUAGES*/", include_str!("ui/languages.json"))
        .replace("/*OPTIONS*/", include_str!("ui/options.js"))
        .replace("/*SCHEDULE*/", include_str!("ui/schedule.js"))
        .replace("/*ORGANIZE*/", include_str!("ui/organize.js"))
        .replace("/*TREE*/", include_str!("ui/tree.js"))
        .replace("/*GUIDE*/", include_str!("ui/guide.js"))
        .replace("/*VIEW*/", include_str!("ui/view.js"))
        .replace("/*TASKS*/", include_str!("ui/tasks.js"))
        .replace("/*DOWNLOAD*/", include_str!("ui/download.js"))
        .replace("/*FORMS*/", include_str!("ui/forms.js"))
        .replace("/*NETWORK*/", include_str!("ui/network.js"))
        .replace("/*CSS*/", include_str!("ui/style.css"))
        .replace("/*JS*/", include_str!("ui/app.js"));
    fs::write(out.join("nut.html"), &html).unwrap();
    // The persistent main window never renders these secondary dialogs.
    let main = html
        .replace(include_str!("ui/guide.js"), "")
        .replace(include_str!("ui/network.js"), "")
        .replace(include_str!("ui/schedule.js"), "");
    fs::write(out.join("main.html"), main).unwrap();
    let platform = env::var("CARGO_CFG_TARGET_OS").unwrap();
    if platform != "windows" {
        println!("cargo:rerun-if-changed=native");
        fs::write(out.join("classic.ico"), icon_sizes(1, &[32, 16])).unwrap();
        // Cross-target cargo check only needs Rust metadata. Link on the native runner.
        if env::var("HOST") == env::var("TARGET") {
            compile_native(&out, &platform);
        }
        return;
    }
    let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
        .join("Windows Kits/10/bin");
    let rc = fs::read_dir(kits)
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| {
            let x64 = d.path().join("x64/rc.exe");
            if x64.exists() {
                x64
            } else {
                d.path().join("arm64/rc.exe")
            }
        })
        .filter(|p| p.exists())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    fs::write(out.join("nut.ico"), icon(0)).unwrap();
    fs::write(out.join("downloads.ico"), icon(2)).unwrap();
    fs::write(out.join("classic.ico"), icon(1)).unwrap();
    fs::write(
        out.join("nut.rc"),
        r#"1 ICON "nut.ico"
2 ICON "classic.ico"
3 ICON "downloads.ico"
1 VERSIONINFO
FILEVERSION @NUMERIC@
PRODUCTVERSION @NUMERIC@
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904b0"
  BEGIN
    VALUE "FileDescription", "Nut Download Manager\0"
    VALUE "ProductName", "Nut Download Manager\0"
    VALUE "ProductVersion", "@VERSION@\0"
    VALUE "FileVersion", "@VERSION@\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x0409, 1200
 END
END"#
            .replace(
                "@NUMERIC@",
                &format!("{},0", env!("CARGO_PKG_VERSION").replace('.', ",")),
            )
            .replace("@VERSION@", env!("CARGO_PKG_VERSION")),
    )
    .unwrap();
    let status = Command::new(rc)
        .current_dir(&out)
        .args(["/nologo", "/fo", "nut.res", "nut.rc"])
        .status();
    if status.is_ok_and(|s| s.success()) {
        println!(
            "cargo:rustc-link-arg-bin=nut={}",
            out.join("nut.res").display()
        );
    } else {
        println!("cargo:warning=Windows resource compiler unavailable. Building without icon.");
    }
}

fn compile_native(out: &std::path::Path, os: &str) {
    let mac = os == "macos";
    let packages = ["webkit2gtk-4.1", "libsecret-1", "libcurl"];
    let pkg = |arg: &str| {
        let result = Command::new("pkg-config")
            .arg(arg)
            .args(packages)
            .output()
            .expect("Install pkg-config");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap()
    };
    let flags = if mac { String::new() } else { pkg("--cflags") };
    for file in [
        "native/transfer.c",
        if mac {
            "native/macos.m"
        } else {
            "native/linux.c"
        },
    ] {
        let mut cc = Command::new("cc");
        let obj = out.join(if file.ends_with("transfer.c") {
            "transport.o"
        } else {
            "desktop.o"
        });
        cc.args([
            "-c",
            file,
            "-O2",
            "-fPIC",
            "-Wall",
            "-Werror=implicit-function-declaration",
        ])
        .args(flags.split_whitespace());
        if file.ends_with(".m") {
            cc.args(["-fobjc-arc", "-fblocks"]);
        }
        assert!(
            cc.arg("-o")
                .arg(&obj)
                .status()
                .expect("Install a C compiler")
                .success(),
            "Native build failed: {file}"
        );
        println!("cargo:rustc-link-arg-bin=nut={}", obj.display());
    }
    if mac {
        for name in ["Cocoa", "WebKit", "Security"] {
            println!("cargo:rustc-link-arg-bin=nut=-Wl,-framework,{name}");
        }
        println!("cargo:rustc-link-arg-bin=nut=-lcurl");
    } else {
        for flag in pkg("--libs").split_whitespace() {
            println!("cargo:rustc-link-arg-bin=nut={flag}");
        }
        // Cargo appends our native objects after rustc's system libraries.
        // Revisit libc's linker script for their dependencies, including the
        // stack protector guard provided by the dynamic loader on glibc ARM64.
        println!("cargo:rustc-link-arg-bin=nut=-lc");
    }
}
