//! The GUI and its headless successor share the normal exclusive workspace lock.
//! Holding foreground.lock asks a running worker to yield before opening SQLite.
use crate::{private_files, store::Store, ui::App};
use anyhow::{Context, Result, ensure};
use std::{
    fs::File,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

fn claim(dir: &Path) -> Result<Option<File>> {
    private_files::create_dir_all(dir)?;
    let file = private_files::writable()
        .create(true)
        .truncate(false)
        .read(true)
        .open(dir.join("foreground.lock"))?;
    match fs2::FileExt::try_lock_exclusive(&file) {
        Ok(()) => Ok(Some(file)),
        Err(e)
            if e.kind() == std::io::ErrorKind::WouldBlock
                || e.raw_os_error() == fs2::lock_contended_error().raw_os_error() =>
        {
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

pub fn foreground(dir: &Path) -> Result<(File, Store)> {
    let claim = claim(dir)?.context(tr!(
        "Workspace already open. Use the other JobFINDER window.",
        "Arbeitsbereich bereits geöffnet. Bitte das andere JobFINDER-Fenster verwenden."
    ))?;
    let limit = Instant::now() + Duration::from_secs(8);
    loop {
        match Store::open(dir) {
            Ok(db) => return Ok((claim, db)),
            Err(e)
                if e.to_string().starts_with(tr!(
                    "Workspace already open",
                    "Arbeitsbereich bereits geöffnet"
                )) && Instant::now() < limit =>
            {
                thread::sleep(Duration::from_millis(100))
            }
            Err(e) => return Err(e),
        }
    }
}

pub fn run(dir: &Path) -> Result<()> {
    // When started from on_exit the window may still be releasing its claim.
    let limit = Instant::now() + Duration::from_secs(8);
    while claim(dir)?.is_none() {
        if Instant::now() >= limit {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    let db = Store::open(dir)?;
    let mut app = App::new(db, false)?;
    app.feeds = Some(dir.join("feeds"));
    while app.background_enabled() && claim(dir)?.is_some() {
        app.automatic_tick();
        thread::sleep(Duration::from_millis(300));
    }
    Ok(())
}

fn silent(program: &std::ffi::OsStr) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

pub fn spawn() -> Result<()> {
    silent(std::env::current_exe()?.as_os_str())
        .arg("--background")
        .spawn()?;
    Ok(())
}

#[cfg(any(windows, test))]
fn startup_value(exe: &Path) -> Result<String> {
    let path = exe.to_str().context(tr!(
        "Invalid application path.",
        "Der Programmpfad ist ungültig."
    ))?;
    ensure!(
        !path.contains(['"', '\n', '\r']),
        tr!(
            "Invalid application path.",
            "Der Programmpfad ist ungültig."
        )
    );
    let value = format!("\"{path}\" --background");
    ensure!(
        value.encode_utf16().count() <= 260,
        tr!(
            "Application path too long for Windows startup.",
            "Der Programmpfad ist zu lang für den Windows-Start."
        )
    );
    Ok(value)
}

#[cfg(windows)]
fn register(key: &str, exe: Option<&Path>) -> Result<()> {
    let mut cmd = silent("reg.exe".as_ref());
    if let Some(exe) = exe {
        cmd.args([
            "add",
            key,
            "/v",
            "JobFINDER",
            "/t",
            "REG_SZ",
            "/d",
            &startup_value(exe)?,
            "/f",
        ]);
    } else {
        cmd.args(["delete", key, "/v", "JobFINDER", "/f"]);
    }
    ensure!(
        cmd.status()?.success(),
        tr!(
            "Could not change Windows startup settings.",
            "Windows-Start konnte nicht geändert werden."
        )
    );
    Ok(())
}

#[cfg(windows)]
pub fn startup(enable: bool) -> Result<()> {
    let exe = std::env::current_exe()?;
    register(
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
        enable.then_some(&exe),
    )
}

pub fn notify() -> Result<()> {
    #[cfg(windows)]
    let mut cmd = {
        let mut c = silent("powershell.exe".as_ref());
        c.env(
            "JOBFINDER_NOTICE",
            tr!(
                "New updates available. Open Today.",
                "Es gibt Neuigkeiten. Bitte die Tagesansicht öffnen."
            ),
        );
        c.args(["-NoProfile","-NonInteractive","-Command",r#"$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
$n = New-Object System.Windows.Forms.NotifyIcon
try {
 $n.Icon = [System.Drawing.SystemIcons]::Information
 $n.Visible = $true
 $n.ShowBalloonTip(5000, 'JobFINDER', $env:JOBFINDER_NOTICE, [System.Windows.Forms.ToolTipIcon]::Info)
 Start-Sleep -Seconds 6
} finally { $n.Dispose() }"#]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = silent("osascript".as_ref());
        c.args([
            "-e",
            tr!(
                r#"display notification "Open Today for new updates." with title "JobFINDER""#,
                r#"display notification "Bitte die Tagesansicht öffnen." with title "JobFINDER""#
            ),
        ]);
        c
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut cmd = {
        let mut c = silent("notify-send".as_ref());
        c.args([
            "JobFINDER",
            tr!(
                "New updates available. Open Today.",
                "Es gibt Neuigkeiten. Bitte die Tagesansicht öffnen."
            ),
        ]);
        c
    };
    ensure!(
        cmd.status()?.success(),
        tr!(
            "System notifications unavailable.",
            "Keine Systemmeldung möglich."
        )
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_startup_quotes_the_executable() -> Result<()> {
        assert_eq!(
            startup_value(Path::new(r"C:\Meine Programme\JobFINDER.exe"))?,
            r#""C:\Meine Programme\JobFINDER.exe" --background"#
        );
        assert!(startup_value(Path::new("x\"y")).is_err());
        assert!(startup_value(Path::new(&"x".repeat(260))).is_err());
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn register_and_remove_in_an_isolated_test_key() -> Result<()> {
        let key = format!(r"HKCU\Software\JobFINDERTest-{}", std::process::id());
        let exe = Path::new(r"C:\Meine Programme\JobFINDER.exe");
        register(&key, Some(exe))?;
        register(&key, Some(exe))?;
        let read = Command::new("reg.exe")
            .args(["query", &key, "/v", "JobFINDER"])
            .output()?;
        register(&key, None)?;
        let gone = silent("reg.exe".as_ref())
            .args(["query", &key, "/v", "JobFINDER"])
            .status()?;
        silent("reg.exe".as_ref())
            .args(["delete", &key, "/f"])
            .status()?;
        assert!(String::from_utf8_lossy(&read.stdout).contains(&startup_value(exe)?));
        assert!(!gone.success());
        Ok(())
    }
}
