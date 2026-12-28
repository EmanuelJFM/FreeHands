use anyhow::{Result, ensure};
use std::path::Path;
use std::process::{Command, Stdio};

#[cfg(target_os = "linux")]
pub fn unlocked() -> bool {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return false;
    }
    let session = std::env::var("XDG_SESSION_ID").unwrap_or_else(|_| "self".to_owned());
    let Ok(out) = Command::new("/usr/bin/loginctl")
        .args([
            "show-session",
            &session,
            "-p",
            "LockedHint",
            "-p",
            "Active",
            "-p",
            "Remote",
            "-p",
            "Type",
        ])
        .output()
    else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    out.status.success()
        && ["LockedHint=no", "Active=yes", "Remote=no"]
            .iter()
            .all(|key| text.lines().any(|v| v == *key))
        && text
            .lines()
            .any(|v| matches!(v, "Type=x11" | "Type=wayland"))
}
#[cfg(target_os = "windows")]
pub fn unlocked() -> bool {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenInputDesktop(flags: u32, inherit: i32, access: u32) -> *mut c_void;
        fn GetUserObjectInformationW(
            h: *mut c_void,
            index: i32,
            buffer: *mut c_void,
            len: u32,
            needed: *mut u32,
        ) -> i32;
        fn CloseDesktop(h: *mut c_void) -> i32;
    }
    // Only read the active desktop name. Never switch desktops or request elevation.
    unsafe {
        let h = OpenInputDesktop(0, 0, 1);
        if h.is_null() {
            return false;
        }
        let mut buf = [0u16; 128];
        let mut needed = 0;
        let ok = GetUserObjectInformationW(h, 2, buf.as_mut_ptr().cast(), 256, &mut needed);
        CloseDesktop(h);
        ok != 0
            && String::from_utf16_lossy(&buf)
                .trim_end_matches('\0')
                .eq_ignore_ascii_case("default")
    }
}
#[cfg(target_os = "macos")]
pub fn unlocked() -> bool {
    let Ok(o) = Command::new("/usr/sbin/ioreg")
        .args(["-n", "Root", "-d1"])
        .output()
    else {
        return false;
    };
    let t = String::from_utf8_lossy(&o.stdout);
    o.status.success()
        && t.contains("\"kCGSSessionOnConsoleKey\"=Yes")
        && !t.contains("\"CGSSessionScreenIsLocked\"=Yes")
        && t.matches("kCGSSessionOnConsoleKey").count() == 1
}
pub fn launch(target: &str) -> Result<()> {
    #[cfg(target_os = "windows")]
    let mut cmd = Command::new(
        std::path::PathBuf::from(
            std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()),
        )
        .join("explorer.exe"),
    );
    #[cfg(target_os = "macos")]
    let mut cmd = Command::new("/usr/bin/open");
    #[cfg(target_os = "linux")]
    let mut cmd = Command::new("/usr/bin/xdg-open");
    let mut child = cmd
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
pub fn directory(raw: &str) -> Result<String> {
    let p = Path::new(raw);
    ensure!(
        p.is_absolute() && !raw.starts_with("\\\\") && !raw.starts_with("//"),
        "Ruta local absoluta requerida"
    );
    let c = p.canonicalize()?;
    ensure!(c.is_dir() && c.parent().is_some(), "Carpeta inválida");
    #[cfg(target_os = "windows")]
    ensure!(
        matches!(c.components().next(),Some(std::path::Component::Prefix(prefix)) if matches!(prefix.kind(),std::path::Prefix::VerbatimDisk(_)|std::path::Prefix::Disk(_))),
        "Solo unidades locales"
    );
    let path = c.to_str().ok_or_else(|| anyhow::anyhow!("Ruta inválida"))?;
    #[cfg(target_os = "windows")]
    let path = path.strip_prefix("\\\\?\\").unwrap_or(path);
    Ok(path.to_owned())
}
