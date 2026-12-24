//! Minimal synchronous, single-tab Chrome DevTools Protocol client.
use super::form;
use anyhow::{Result, anyhow, bail, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    net::{Ipv4Addr, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread::{self, sleep},
    time::{Duration, Instant},
};
use tempfile::TempDir;
use tungstenite::{Message, WebSocket};

pub(super) fn executable() -> Result<PathBuf> {
    #[cfg(windows)]
    let paths = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(std::env::var_os)
        .flat_map(|base| {
            [
                "Google/Chrome/Application/chrome.exe",
                "Chromium/Application/chrome.exe",
            ]
            .map(|name| Path::new(&base).join(name))
        });
    #[cfg(not(windows))]
    let paths = [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/usr/bin/google-chrome-stable",
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
        "/snap/bin/chromium",
        "/usr/bin/chromium-browser",
    ]
    .into_iter()
    .map(PathBuf::from);
    paths
        .filter(|p| p.is_absolute())
        .find(|p| p.is_file())
        .ok_or_else(|| anyhow!("Chrome"))
}

pub(super) const PROFILE: &str = "jobfinder-browser-";
/// Exists in a profile as long as a browser uses it.
const IN_USE: &str = if cfg!(windows) {
    "lockfile"
} else {
    "SingletonLock"
};

/// Snap packages see a private /tmp, but share this folder with other programs.
fn snap_folder() -> Option<PathBuf> {
    let dirs = directories::BaseDirs::new()?;
    Some(dirs.home_dir().join("snap/chromium/common"))
}

fn profile(browser: &Path) -> Result<TempDir> {
    let root = snap_folder()
        .filter(|_| browser.starts_with("/snap"))
        .unwrap_or_else(std::env::temp_dir);
    fs::create_dir_all(&root)?;
    Ok(tempfile::Builder::new().prefix(PROFILE).tempdir_in(root)?)
}

pub(super) fn cleanup() {
    for root in [Some(std::env::temp_dir()), snap_folder()]
        .into_iter()
        .flatten()
    {
        sweep(&root, Duration::from_secs(60));
    }
}

fn sweep(root: &Path, age: Duration) {
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let old = |meta: fs::Metadata| {
            meta.is_dir()
                && meta
                    .modified()
                    .is_ok_and(|time| time.elapsed().is_ok_and(|passed| passed >= age))
        };
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with(PROFILE)
            && entry.metadata().is_ok_and(old)
            && path.join(IN_USE).symlink_metadata().is_err()
        {
            let _ = fs::remove_dir_all(path);
        }
    }
}

const IO_TIMEOUT: Duration = Duration::from_secs(12);
const WORLD: &str = "jobfinder-form";

fn connect(child: &mut Child, dir: &Path) -> Result<WebSocket<TcpStream>> {
    let until = Instant::now() + IO_TIMEOUT;
    let endpoint = loop {
        ensure!(child.try_wait()?.is_none() && Instant::now() < until);
        if let Ok(s) = fs::read_to_string(dir.join("DevToolsActivePort"))
            && s.lines().count() == 2
        {
            break s;
        }
        sleep(Duration::from_millis(80));
    };
    let mut lines = endpoint.lines();
    let port = lines.next().unwrap_or_default().parse::<u16>()?;
    let path = lines.next().unwrap_or_default();
    ensure!(
        path.strip_prefix("/devtools/browser/")
            .is_some_and(super::uuid)
    );
    let address = (Ipv4Addr::LOCALHOST, port).into();
    let socket = TcpStream::connect_timeout(&address, IO_TIMEOUT)?;
    socket.set_read_timeout(Some(IO_TIMEOUT))?;
    socket.set_write_timeout(Some(IO_TIMEOUT))?;
    socket.set_nodelay(true)?;
    // Explicit loopback connection. No HTTP discovery, proxy or redirects.
    let (socket, _) = tungstenite::client(format!("ws://{address}{path}"), socket)?;
    Ok(socket)
}

pub(super) struct Page {
    socket: WebSocket<TcpStream>,
    sequence: u64,
    session: Option<String>,
    controller: String,
    #[cfg(test)]
    reaper: Option<(PathBuf, thread::JoinHandle<()>)>,
}

impl Page {
    pub fn launch() -> Result<Self> {
        let browser = executable()?;
        let profile = profile(&browser)?;
        let mut command = Command::new(browser);
        command.args([
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-background-networking",
            "--disable-sync",
            "--disable-extensions",
            "--disable-background-mode",
            "--remote-debugging-address=127.0.0.1",
            "--remote-debugging-port=0",
        ]);
        #[cfg(test)]
        command.args([
            "--headless=new",
            "--host-resolver-rules=MAP * ~NOTFOUND",
            "--no-proxy-server",
        ]);
        let mut profile_arg = std::ffi::OsString::from("--user-data-dir=");
        profile_arg.push(profile.path());
        let mut child = command
            .arg(profile_arg)
            .arg("about:blank")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let result = connect(&mut child, profile.path()).and_then(Self::attach);
        if result.is_err() {
            let _ = child.kill();
        }
        #[cfg(test)]
        let path = profile.path().to_owned();
        // Manual handoff: the window outlives the CDP connection. Never
        // delete a profile that is still in use.
        let _reaper = thread::spawn(move || {
            let _ = child.wait();
            drop(profile);
        });
        #[cfg(test)]
        let result = result.map(|mut page| {
            page.reaper = Some((path, _reaper));
            page
        });
        result
    }

    fn attach(socket: WebSocket<TcpStream>) -> Result<Self> {
        let mut page = Self {
            socket,
            sequence: 0,
            session: None,
            controller: String::new(),
            #[cfg(test)]
            reaper: None,
        };
        page.call("Browser.setDownloadBehavior", json!({"behavior":"deny"}))?;
        let until = Instant::now() + IO_TIMEOUT;
        let target = loop {
            let targets = page.call("Target.getTargets", json!({}))?;
            let mut tabs = targets["targetInfos"]
                .as_array()
                .ok_or_else(|| anyhow!("targets"))?
                .iter()
                .filter(|tab| tab["type"] == "page");
            if let Some(tab) = tabs.next() {
                ensure!(tabs.next().is_none());
                if tab["url"] == "about:blank" && tab["attached"] == false {
                    break tab["targetId"].clone();
                }
            }
            ensure!(Instant::now() < until);
            sleep(Duration::from_millis(80));
        };
        let result = page.call(
            "Target.attachToTarget",
            json!({"targetId":target, "flatten":true}),
        )?;
        page.session = Some(string(&result["sessionId"])?);
        page.call("Page.enable", json!({}))?;
        Ok(page)
    }

    pub(super) fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.sequence += 1;
        let mut req = json!({"id":self.sequence, "method":method});
        req["params"] = params;
        if let Some(session) = &self.session {
            req["sessionId"] = json!(session);
        }
        self.socket.send(Message::text(req.to_string()))?;
        let until = Instant::now()
            + if method == "Page.navigate" {
                Duration::from_secs(40)
            } else {
                IO_TIMEOUT
            };
        loop {
            let remaining = until.saturating_duration_since(Instant::now());
            ensure!(!remaining.is_zero());
            self.socket.get_mut().set_read_timeout(Some(remaining))?;
            let text = match self.socket.read()? {
                Message::Text(text) => text,
                Message::Ping(_) | Message::Pong(_) => continue,
                _ => bail!("CDP"),
            };
            let reply: Value = serde_json::from_str(&text)?;
            if reply["id"] != self.sequence {
                continue;
            }
            ensure!(reply["sessionId"].as_str() == self.session.as_deref());
            ensure!(
                reply["result"].is_object() && reply["result"].get("exceptionDetails").is_none()
            );
            return Ok(reply["result"].clone());
        }
    }

    pub fn navigate(&mut self, target: &str) -> Result<()> {
        #[cfg(test)]
        ensure!(target.starts_with("data:text/html,"));
        // Install before page scripts run. No contact or CV in this script.
        let source = format!("({})({})", form::INSTALL, serde_json::to_string(target)?);
        let hook = self.call(
            "Page.addScriptToEvaluateOnNewDocument",
            json!({"source":source, "worldName":WORLD}),
        )?;
        let nav = self.call("Page.navigate", json!({"url":target}))?;
        ensure!(nav.get("errorText").is_none() && nav["loaderId"].is_string());
        let until = Instant::now() + IO_TIMEOUT;
        loop {
            let tree = self.call("Page.getFrameTree", json!({}))?;
            let root = &tree["frameTree"]["frame"];
            if root["loaderId"] == nav["loaderId"] {
                ensure!(root["id"] == nav["frameId"] && root["url"] == target);
                break;
            }
            ensure!(root["url"] == "about:blank" && Instant::now() < until);
            sleep(Duration::from_millis(60));
        }
        self.call(
            "Page.removeScriptToEvaluateOnNewDocument",
            json!({"identifier":hook["identifier"]}),
        )?;
        let ctx = self.call(
            "Page.createIsolatedWorld",
            json!({
                "frameId":nav["frameId"],"worldName":WORLD
            }),
        )?;
        let remote = self.call(
            "Runtime.evaluate",
            json!({
                "contextId":ctx["executionContextId"],"expression":"globalThis.jobfinderForm"
            }),
        )?;
        // Pin all subsequent operations to this isolated object. Navigating or
        // replacing the document invalidates it; never reacquire it for a retry.
        ensure!(remote["result"]["type"] == "function");
        self.controller = string(&remote["result"]["objectId"])?;
        Ok(())
    }

    pub fn step(&mut self, operation: &str, arg: Value) -> Result<String> {
        let mut params = json!({
            "objectId":self.controller, "returnByValue":true,
            "functionDeclaration":"function(op,arg){return this(op,arg)}",
            "arguments":[{"value":operation},{}]
        });
        params["arguments"][1]["value"] = arg;
        let reply = self.call("Runtime.callFunctionOn", params)?;
        string(&reply["result"]["value"])
    }
}

fn string(value: &Value) -> Result<String> {
    value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| anyhow!("CDP"))
}

#[cfg(test)]
impl Drop for Page {
    fn drop(&mut self) {
        let _ = self.call("Browser.close", json!({}));
        if let Some((_, reaper)) = self.reaper.take() {
            let _ = reaper.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_abandoned_profiles_are_deleted() -> Result<()> {
        let root = tempfile::tempdir()?;
        let folder = |name: &str| -> Result<PathBuf> {
            let path = root.path().join(name);
            fs::create_dir(&path)?;
            fs::write(path.join("Cookies"), "synthetic")?;
            Ok(path)
        };
        let abandoned = folder("jobfinder-browser-a")?;
        let running = folder("jobfinder-browser-b")?;
        fs::write(running.join(IN_USE), "")?;
        let foreign = folder("other")?;
        sweep(root.path(), Duration::from_secs(60));
        assert!(abandoned.exists());
        sweep(root.path(), Duration::ZERO);
        assert!(!abandoned.exists() && running.exists() && foreign.exists());
        Ok(())
    }

    #[test]
    #[ignore = "requires installed Chrome/Chromium"]
    fn profile_is_locked_while_in_use_and_deleted_afterwards() -> Result<()> {
        let page = Page::launch()?;
        let profile = page.reaper.as_ref().map(|(path, _)| path.clone());
        let profile = profile.ok_or_else(|| anyhow!("profile"))?;
        assert!(profile.join(IN_USE).symlink_metadata().is_ok());
        drop(page);
        assert!(!profile.exists());
        Ok(())
    }
}
