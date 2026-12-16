mod install_log;
pub use install_log::{InstallEntry, InstallLog, InstallState};
mod signing;
pub use signing::{SigningKey, cleanup_signing_files};
mod install;
use anyhow::{Context, Result, bail, ensure};
use directories::{BaseDirs, ProjectDirs};
pub use install::{BundleTools, INSTALL_EXTENSIONS, InstallOptions, is_install_file};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub platform_tools: PathBuf,
    pub bundle: BundleTools,
    pub output: PathBuf,
    pub theme: String,
    pub english: bool,
    pub history: Vec<String>,
    pub font: u16,
    pub limit: usize,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            platform_tools: PathBuf::new(),
            bundle: BundleTools::default(),
            output: PathBuf::new(),
            theme: String::new(),
            english: true,
            history: Vec::new(),
            font: 13,
            limit: 50_000,
        }
    }
}
impl Settings {
    fn path() -> PathBuf {
        ProjectDirs::from("dev", "adb", "ADB Desktop")
            .unwrap()
            .config_dir()
            .join("settings.json")
    }
    pub fn load() -> Self {
        let mut s: Self = fs::read(Self::path())
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default();
        s.bundle.migrate_java_path();
        if s.output.as_os_str().is_empty() {
            s.output = BaseDirs::new().unwrap().home_dir().join("Downloads")
        }
        s.font = s.font.clamp(13, 24);
        if s.limit == 0 {
            s.limit = 50000
        }
        s
    }
    pub fn save(&self) -> Result<()> {
        let p = Self::path();
        fs::create_dir_all(p.parent().unwrap())?;
        fs::write(p, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
    pub fn binary(&self) -> Result<PathBuf> {
        let name = if cfg!(windows) { "adb.exe" } else { "adb" };
        ensure!(
            self.platform_tools.is_absolute(),
            "Select the platform-tools folder in Settings"
        );
        let p = self.platform_tools.join(name);
        ensure!(p.is_file(), "Missing {}", p.display());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            ensure!(
                p.metadata()?.permissions().mode() & 0o111 != 0,
                "Cannot execute {}",
                p.display()
            );
        }
        Ok(p)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub serial: String,
    pub state: String,
    pub model: String,
}
pub fn devices(s: &str) -> Vec<Device> {
    s.lines()
        .filter(|l| !l.starts_with("List of devices") && !l.starts_with('*'))
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let serial = f.next()?.into();
            let state = f.next()?.into();
            let model = f
                .find_map(|a| a.strip_prefix("model:"))
                .unwrap_or("")
                .replace('_', " ");
            Some(Device {
                serial,
                state,
                model,
            })
        })
        .collect()
}
pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}
pub fn basename(s: &str) -> Result<&str> {
    ensure!(
        !s.is_empty() && ![".", ".."].contains(&s) && !s.contains(['/', '\0']),
        "Invalid filename"
    );
    Ok(s)
}
pub fn endpoint(s: &str) -> Result<&str> {
    let a = s.parse::<std::net::SocketAddr>().context("IP:port")?;
    ensure!(a.port() != 0, "Invalid port");
    Ok(s)
}
#[derive(Clone, Debug)]
pub struct Adb {
    pub bin: PathBuf,
    pub serial: String,
}
impl Adb {
    pub fn command(&self) -> Command {
        let mut c = Command::new(&self.bin);
        #[cfg(windows)]
        c.creation_flags(0x08000000);
        c.kill_on_drop(true).stdin(Stdio::null());
        if !self.serial.is_empty() {
            c.args(["-s", &self.serial]);
        }
        c
    }
    pub async fn run(&self, args: &[&str]) -> Result<String> {
        self.run_with_stderr(args).await.map(|(out, _)| out)
    }
    async fn run_with_stderr(&self, args: &[&str]) -> Result<(String, String)> {
        let o = tokio::time::timeout(Duration::from_secs(90), self.command().args(args).output())
            .await??;
        let out = String::from_utf8_lossy(&o.stdout).trim().to_owned();
        let err = String::from_utf8_lossy(&o.stderr);
        if !o.status.success() || out.starts_with("Failure") || out.starts_with("failed to") {
            bail!("{err} {out}")
        }
        Ok((out, err.trim().to_owned()))
    }
    pub async fn shell(&self, s: &str) -> Result<String> {
        ensure!(!self.serial.is_empty(), "Select a device");
        self.run(&["shell", s]).await
    }
    pub async fn pair(&self, addr: &str, code: &str) -> Result<String> {
        ensure!(
            code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()),
            "6 digits required"
        );
        let mut child = self
            .command()
            .args(["pair", endpoint(addr)?])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(format!("{code}\n").as_bytes())
            .await?;
        let o = tokio::time::timeout(Duration::from_secs(30), child.wait_with_output()).await??;
        let msg = format!(
            "{} {}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
        ensure!(
            o.status.success() && msg.contains("Successfully paired"),
            "{msg}"
        );
        Ok(msg)
    }
    pub async fn screenshot(&self, path: &Path) -> Result<()> {
        let o = tokio::time::timeout(
            Duration::from_secs(30),
            self.command()
                .args(["exec-out", "screencap", "-p"])
                .output(),
        )
        .await??;
        ensure!(
            o.status.success() && o.stdout.starts_with(b"\x89PNG\r\n\x1a\n"),
            "Screenshot failed"
        );
        tokio::fs::write(path, o.stdout).await?;
        Ok(())
    }
    pub async fn transfer(
        &self,
        verb: &str,
        from: &Path,
        to: &Path,
        mut report: impl FnMut(String),
    ) -> Result<()> {
        let mut child = self
            .command()
            .arg(verb)
            .arg(from)
            .arg(to)
            .stderr(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut stderr = child.stderr.take().unwrap();
        let mut stdout = child.stdout.take().unwrap();
        let mut buf = [0; 4096];
        let mut other = [0; 4096];
        let (mut a, mut b) = (true, true);
        let mut last = String::new();
        while a || b {
            let bytes = tokio::select! {
            n=stderr.read(&mut buf),if a=>{let n=n?;a=n>0;&buf[..n]},
            n=stdout.read(&mut other),if b=>{let n=n?;b=n>0;&other[..n]}
            };
            if !bytes.is_empty() {
                last = String::from_utf8_lossy(bytes).trim().to_string();
                report(last.clone())
            }
        }
        ensure!(child.wait().await?.success(), "{verb}: {last}");
        Ok(())
    }
    pub async fn record(
        &self,
        remote: &str,
        dest: &Path,
        options: &[String],
        stop: CancellationToken,
    ) -> Result<()> {
        let mut child = self
            .command()
            .args([
                "shell",
                &format!(
                    "echo $$; exec screenrecord {} {}",
                    options.join(" "),
                    quote(remote)
                ),
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        use tokio::io::{AsyncBufReadExt, BufReader};
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let pid = lines
            .next_line()
            .await?
            .context("screenrecord unavailable")?
            .trim()
            .parse::<u32>()?;
        tokio::select! {
        result=child.wait()=>{result?;},
        _=stop.cancelled()=>{self.shell(&format!("kill -2 {pid}")).await?;tokio::time::timeout(Duration::from_secs(15),child.wait()).await??;}
        }
        let mut err = String::new();
        child
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut err)
            .await?;
        ensure!(
            self.shell(&format!("test -s {}", quote(remote)))
                .await
                .is_ok(),
            "Recording failed {err}"
        );
        self.transfer("pull", Path::new(remote), dest, |_| {})
            .await?;
        ensure!(dest.metadata()?.len() > 0, "Empty recording");
        self.shell(&format!("rm {}", quote(remote))).await?;
        Ok(())
    }
}

#[derive(Clone, Default, Debug)]
pub struct Row {
    pub name: String,
    pub detail: String,
    pub dir: bool,
}
pub fn parse_files(out: &str) -> Vec<Row> {
    let mut rows: Vec<_> = out
        .split_terminator('\0')
        .collect::<Vec<_>>()
        .chunks_exact(3)
        .map(|f| Row {
            name: f[1].into(),
            dir: f[0] == "d",
            detail: f[2].trim().into(),
        })
        .collect();
    rows.sort_by(|a, b| b.dir.cmp(&a.dir).then(a.name.cmp(&b.name)));
    rows
}
impl Adb {
    pub async fn files(&self, path: &str) -> Result<Vec<Row>> {
        ensure!(path.starts_with('/'), "Absolute Android path required");
        let cmd = format!(
            r#"cd {} || exit 1
ls -a >/dev/null || exit 1
for f in ./* ./.[!.]* ./..?*; do
 [ -e "$f" ] || [ -L "$f" ] || continue
 if [ -d "$f" ]; then t=d; else t=f; fi
 printf '%s\0%s\0%s\0' "$t" "${{f#./}}" "$(stat -c '%A   %s B   %.19y' "$f" 2>/dev/null)"
done"#,
            quote(path)
        );
        Ok(parse_files(&self.shell(&cmd).await?))
    }
    pub async fn packages(&self) -> Result<Vec<Row>> {
        let s=self.shell("pm list packages; echo __SYS__; pm list packages -s; echo __DIS__; pm list packages -d").await?;
        let (all, rest) = s.split_once("__SYS__").context("package list")?;
        let (sys, dis) = rest.split_once("__DIS__").context("package states")?;
        let sys: std::collections::HashSet<_> = sys.lines().collect();
        let dis: std::collections::HashSet<_> = dis.lines().collect();
        let mut rows: Vec<_> = all
            .lines()
            .filter_map(|l| {
                Some(Row {
                    name: l.strip_prefix("package:")?.into(),
                    detail: format!(
                        "{}   {}",
                        if sys.contains(l) { "System" } else { "User" },
                        if dis.contains(l) {
                            "Disabled"
                        } else {
                            "Enabled"
                        }
                    ),
                    dir: false,
                })
            })
            .collect();
        rows.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(rows)
    }
    pub async fn package(&self, action: &str, name: &str, output: &Path) -> Result<String> {
        ensure!(
            !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._".contains(&b)),
            "Invalid package"
        );
        let user = self.shell("am get-current-user").await?.parse::<u32>()?;
        let cmd = match action {
            "Details" => format!("dumpsys package {name}"),
            "Stop app" => format!("am force-stop --user {user} {name}"),
            "Clear data" => format!("pm clear --user {user} {name}"),
            "Disable" => format!("pm disable-user --user {user} {name}"),
            "Enable" => format!("pm enable --user {user} {name}"),
            "Remove for user" => format!("pm uninstall --user {user} {name}"),
            "Restore" => format!("cmd package install-existing --user {user} {name}"),
            "Uninstall all" => return self.run(&["uninstall", name]).await,
            "Extract APK" => {
                let paths = self.shell(&format!("pm path {name}")).await?;
                let dir = output.join(name);
                fs::create_dir_all(&dir)?;
                let mut n = 0;
                for path in paths.lines().filter_map(|l| l.strip_prefix("package:")) {
                    let dst = dir.join(Path::new(path).file_name().context("APK path")?);
                    ensure!(!dst.exists(), "Exists: {}", dst.display());
                    self.transfer("pull", Path::new(path), &dst, |_| {}).await?;
                    n += 1
                }
                ensure!(n > 0, "No APK");
                return Ok(format!("{n} APK → {}", dir.display()));
            }
            _ => bail!("Unknown action"),
        };
        self.shell(&cmd).await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn default_language_respects_saved_preferences() {
        assert!(Settings::default().english);
        assert!(serde_json::from_str::<Settings>("{}").unwrap().english);
        assert!(
            !serde_json::from_str::<Settings>(r#"{"english":false}"#)
                .unwrap()
                .english
        );
    }

    use super::*;
    #[test]
    fn adb_requires_selected_folder() {
        let mut settings = Settings::default();
        assert!(settings.binary().is_err());
        let dir = std::env::temp_dir().join(format!("adb settings {}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        settings.platform_tools = dir.clone();
        assert!(settings.binary().is_err());
        let adb = dir.join(if cfg!(windows) { "adb.exe" } else { "adb" });
        fs::File::create(&adb).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert!(settings.binary().is_err());
            fs::set_permissions(&adb, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let json = serde_json::to_vec(&settings).unwrap();
        let saved: Settings = serde_json::from_slice(&json).unwrap();
        assert_eq!(saved.binary().unwrap(), adb);
        fs::remove_file(adb).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn serial_is_explicit() {
        let c = Adb {
            bin: "adb".into(),
            serial: "abc".into(),
        };
        let cmd = c.command();
        assert_eq!(cmd.as_std().get_args().collect::<Vec<_>>(), ["-s", "abc"])
    }
    #[test]
    fn discovery() {
        let d = devices(
            "List of devices attached\nabc\tdevice model:Pixel_9 transport_id:2\n10.1.1.1:5 offline\nx unauthorized\n",
        );
        assert_eq!(d.len(), 3);
        assert_eq!(d[0].model, "Pixel 9");
        assert_eq!(d[2].state, "unauthorized")
    }
    #[test]
    fn filenames() {
        let f = parse_files("f\0a b\n'\0stat\0d\0ảnh\0mode\0");
        assert!(f[0].dir);
        assert_eq!(f[1].name, "a b\n'");
        assert!(basename("../x").is_err());
        assert_eq!(quote("a'b"), "'a'\"'\"'b'")
    }
    #[test]
    fn wifi() {
        assert!(endpoint("192.168.1.2:34567").is_ok());
        assert!(endpoint("192.168.1.2:0").is_err());
        assert!(endpoint("host;cmd").is_err())
    }
}
