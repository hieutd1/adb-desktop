use super::*;
use async_zip::tokio::read::fs::ZipFileReader;
use tokio_util::compat::FuturesAsyncReadCompatExt;

pub const INSTALL_EXTENSIONS: &[&str] = &["apk", "xapk", "aab", "apks"];

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}
pub fn is_install_file(path: &Path) -> bool {
    INSTALL_EXTENSIONS.contains(&extension(path).as_str())
}

#[derive(Clone, Copy, Default)]
pub struct InstallOptions {
    pub local_testing: bool,
    pub allow_downgrade: bool,
    pub allow_test_only: bool,
    pub grant_runtime_permissions: bool,
    pub all_modules: bool,
}

impl InstallOptions {
    fn apply_install_flags(self, cmd: &mut Command) {
        for (enabled, flag) in [
            (self.allow_downgrade, "--allow-downgrade"),
            (self.allow_test_only, "--allow-test-only"),
            (
                self.grant_runtime_permissions,
                "--grant-runtime-permissions",
            ),
            (self.all_modules, "--modules=_ALL_"),
        ] {
            if enabled {
                cmd.arg(flag);
            }
        }
    }
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BundleTools {
    #[serde(alias = "java")]
    pub java_home: PathBuf,
    pub jar: PathBuf,
    pub keystore: PathBuf,
}

impl BundleTools {
    const JAVA: &'static str = if cfg!(windows) { "java.exe" } else { "java" };

    pub(crate) fn migrate_java_path(&mut self) {
        // Older settings stored the launcher itself.
        if self.java_home.ends_with(Path::new("bin").join(Self::JAVA)) && !self.java_home.is_dir() {
            self.java_home.pop();
            self.java_home.pop();
        }
    }

    pub fn java_launcher(home: &Path) -> Result<PathBuf> {
        if home.as_os_str().is_empty() {
            return Ok("java".into());
        }
        let launcher = home.join("bin").join(Self::JAVA);
        ensure!(
            launcher.is_file(),
            "JAVA_HOME · Missing {}",
            launcher.display()
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            ensure!(
                launcher.metadata()?.permissions().mode() & 0o111 != 0,
                "Cannot execute {}",
                launcher.display()
            );
        }
        Ok(launcher)
    }

    fn command(&self, action: &str) -> Result<Command> {
        ensure!(
            self.jar.is_file(),
            "Choose bundletool-all.jar in Settings for AAB/APKS"
        );
        let mut cmd = Command::new(Self::java_launcher(&self.java_home)?);
        #[cfg(windows)]
        cmd.creation_flags(0x08000000);
        cmd.arg("-jar").arg(&self.jar).arg(action);
        Ok(cmd)
    }

    fn device_args(cmd: &mut Command, adb: &Adb) {
        cmd.arg(format!("--adb={}", adb.bin.display()))
            .arg(format!("--device-id={}", adb.serial));
    }

    async fn install_bundle(
        &self,
        adb: &Adb,
        path: &Path,
        options: InstallOptions,
        key: Option<&SigningKey>,
        report: &impl Fn(String),
    ) -> Result<String> {
        let work;
        let set = if extension(path) == "aab" {
            work = tempfile::tempdir()?;
            report(
                if options.local_testing {
                    "bundletool build-apks --connected-device --local-testing"
                } else {
                    "bundletool build-apks --connected-device"
                }
                .into(),
            );
            let out = work.path().join("app.apks");
            let mut cmd = self.command("build-apks")?;
            cmd.arg(format!("--bundle={}", path.display()))
                .arg(format!("--output={}", out.display()))
                .arg("--connected-device");
            Self::device_args(&mut cmd, adb);
            if options.local_testing {
                cmd.arg("--local-testing");
            }
            let passwords = self.signing(&mut cmd, key)?;
            let result = run_tool(&mut cmd).await;
            // Do not forward raw output from a process with access to the signing secrets.
            if passwords.is_some() {
                drop(passwords);
                ensure!(
                    result.is_ok(),
                    "AAB build failed · check the bundle, key alias and Key Password"
                );
            } else {
                let output = result.context("Building APKs · check bundle and signing settings")?;
                if !output.is_empty() {
                    report(output);
                }
            }
            out
        } else {
            path.to_owned()
        };
        let mut cmd = self.command("install-apks")?;
        cmd.arg(format!("--apks={}", set.display()));
        Self::device_args(&mut cmd, adb);
        options.apply_install_flags(&mut cmd);

        let flags = cmd
            .as_std()
            .get_args()
            .filter_map(|s| s.to_str())
            .filter(|s| {
                s.starts_with("--allow-")
                    || s.starts_with("--grant-")
                    || s.starts_with("--modules=")
            })
            .collect::<Vec<_>>()
            .join(" ");
        report(format!("bundletool install-apks {flags}"));
        let output = run_tool(&mut cmd).await.context("Installing APK set")?;
        Ok(format!("Installed with bundletool\n{output}"))
    }
}

fn valid_package(name: &str) -> bool {
    name.split('.')
        .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
}

async fn run_tool(cmd: &mut Command) -> Result<String> {
    let out = tokio::time::timeout(
        Duration::from_secs(600),
        cmd.kill_on_drop(true).stdin(Stdio::null()).output(),
    )
    .await
    .context("bundletool timed out")?
    .context("Cannot launch Java · check Settings")?;
    ensure!(
        out.status.success(),
        "bundletool failed · {} {}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    Ok(install_output(
        &String::from_utf8_lossy(&out.stdout),
        &String::from_utf8_lossy(&out.stderr),
    ))
}

fn install_output(stdout: &str, stderr: &str) -> String {
    let mut output = stdout.trim_end().to_string();
    if !stderr.trim().is_empty() {
        if !output.is_empty() {
            output.push('\n');
        }
        output.push_str("stderr · ");
        output.push_str(stderr.trim_end());
    }
    output
}

#[derive(Deserialize)]
struct Manifest {
    package_name: String,
    #[serde(default)]
    split_apks: Vec<Split>,
}
#[derive(Deserialize)]
struct Split {
    file: String,
}

#[derive(Default)]
struct Payload {
    apks: Vec<PathBuf>,
    obbs: Vec<(PathBuf, String)>,
}

async fn unpack(zip: &ZipFileReader, index: usize, dest: &Path, limit: u64) -> Result<()> {
    let meta = &zip.file().entries()[index];
    let size = meta.uncompressed_size();
    ensure!(size > 0 && size <= limit, "Invalid archive entry size");
    let mut stream = zip.reader_without_entry(index).await?.compat();
    let mut file = tokio::fs::File::create_new(dest).await?;
    let copied = tokio::io::copy(&mut (&mut stream).take(size + 1), &mut file).await?;
    file.flush().await?;
    ensure!(
        copied == size && stream.get_mut().compute_hash() == meta.crc32(),
        "Damaged archive entry"
    );
    Ok(())
}

async fn xapk(path: &Path, dir: &Path, report: &impl Fn(String)) -> Result<Payload> {
    report("Reading XAPK manifest".into());
    let zip = ZipFileReader::new(path)
        .await
        .context("Invalid XAPK archive")?;
    let entries = zip.file().entries();
    let manifest = entries
        .iter()
        .position(|e| e.filename().as_str().ok() == Some("manifest.json"))
        .context("XAPK missing manifest.json")?;
    let json = dir.join("manifest.json");
    unpack(&zip, manifest, &json, 1024 * 1024).await?;
    let info: Manifest =
        serde_json::from_slice(&fs::read(json)?).context("Invalid XAPK manifest")?;
    let package = info.package_name;
    ensure!(valid_package(&package), "Invalid XAPK package name");
    let mut result = Payload::default();
    let mut names = std::collections::HashSet::new();
    // Limit the total expanded payload, including OBB files.
    let mut remaining = 16_u64 << 30;
    for (i, entry) in entries.iter().enumerate() {
        let name = entry.filename().as_str()?;
        let ext = extension(Path::new(name));
        if !matches!(ext.as_str(), "apk" | "obb") {
            continue;
        }
        ensure!(names.insert(name), "Duplicate XAPK entry");
        if ext == "apk"
            && !info.split_apks.is_empty()
            && !info.split_apks.iter().any(|s| s.file == name)
            && name != format!("{package}.apk")
            && name != "base.apk"
        {
            continue;
        }
        // Never use an archive path as a local destination.
        let dest = dir.join(format!("{i}.{ext}"));
        if ext == "obb" {
            let file = name.rsplit('/').next().unwrap_or_default();
            let suffix = format!(".{package}.obb");
            ensure!(
                file.ends_with(&suffix)
                    && file
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)),
                "Invalid OBB filename"
            );
            let remote = format!("/sdcard/Android/obb/{package}/{file}");
            ensure!(
                !result.obbs.iter().any(|(_, p)| p == &remote),
                "Duplicate OBB destination"
            );
            result.obbs.push((dest.clone(), remote));
        } else {
            result.apks.push(dest.clone());
        }
        report(format!("Extracting {name}"));
        ensure!(
            entry.uncompressed_size() <= remaining,
            "XAPK exceeds 16 GiB expanded size"
        );
        unpack(&zip, i, &dest, remaining).await?;
        remaining -= entry.uncompressed_size();
    }
    ensure!(
        info.split_apks
            .iter()
            .all(|s| names.contains(s.file.as_str()) && extension(Path::new(&s.file)) == "apk"),
        "Missing split APK in XAPK"
    );
    Ok(result)
}

impl Adb {
    pub async fn install(
        &self,
        path: &Path,
        options: InstallOptions,
        tools: &BundleTools,
        key: Option<&SigningKey>,
        report: impl Fn(String),
    ) -> Result<String> {
        ensure!(!self.serial.is_empty(), "Select a device");
        ensure!(path.is_file(), "File not found: {}", path.display());
        if matches!(extension(path).as_str(), "aab" | "apks") {
            return tools
                .install_bundle(self, path, options, key, &report)
                .await;
        }
        let temp = tempfile::tempdir()?;
        let payload = match extension(path).as_str() {
            "apk" => Payload {
                apks: vec![path.to_owned()],
                ..Default::default()
            },
            "xapk" => xapk(path, temp.path(), &report).await?,
            _ => bail!("Unsupported install format"),
        };
        let count = payload.apks.len();
        ensure!(count > 0, "No compatible APKs found");
        let mut args = vec![
            if count == 1 {
                "install"
            } else {
                "install-multiple"
            },
            "-r",
        ];
        for apk in &payload.apks {
            args.push(apk.to_str().context("Invalid APK path")?);
        }
        let names = payload
            .apks
            .iter()
            .filter_map(|file| file.file_name())
            .map(|name| format!("{name:?}"))
            .collect::<Vec<_>>()
            .join(" ");
        report(format!("adb -s {} {} -r {names}", self.serial, args[0]));
        let (stdout, stderr) = self.run_with_stderr(&args).await.map_err(|e| {
            let msg = e.to_string();
            if msg.contains("INSTALL_FAILED_UPDATE_INCOMPATIBLE")
                || msg.contains("INCONSISTENT_CERTIFICATES")
            {
                return e.context("Signing certificate mismatch · use the original signing key");
            }
            e
        })?;
        let output = install_output(&stdout, &stderr);
        let total = payload.obbs.len();
        if total > 0 && !output.is_empty() {
            report(output.clone());
        }
        for (i, (local, remote)) in payload.obbs.iter().enumerate() {
            let stage = format!("Copying OBB {}/{total}", i + 1);
            report(stage.clone());
            let parent = remote.rsplit_once('/').unwrap().0;
            self.shell(&format!("mkdir -p {}", quote(parent)))
                .await
                .context("APK installed, cannot create OBB directory")?;
            self.transfer("push", local, Path::new(remote), |s| {
                report(format!("{stage} {s}"))
            })
            .await
            .context("APK installed, OBB copy failed")?;
        }
        let mut summary = format!("Installed {count} APK(s) · {total} OBB");
        if total == 0 && !output.is_empty() {
            summary.push('\n');
            summary.push_str(&output);
        }
        Ok(summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_zip::{Compression, ZipEntryBuilder, base::write::ZipFileWriter};

    #[test]
    fn java_home_migration_and_fallback() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let launcher = dir.path().join("bin").join(BundleTools::JAVA);
        let mut tools: BundleTools = serde_json::from_value(serde_json::json!({"java": launcher}))?;
        tools.migrate_java_path();
        assert_eq!(tools.java_home, dir.path());
        assert!(BundleTools::java_launcher(&tools.java_home).is_err());
        assert_eq!(
            BundleTools::java_launcher(Path::new(""))?,
            Path::new("java")
        );
        Ok(())
    }

    #[test]
    fn accepts_only_supported_extensions() {
        for name in ["a.apk", "b.XAPK", "c.AaB", "d.apks"] {
            assert!(is_install_file(Path::new(name)));
        }
        for name in ["apk", "a.zip", "app.apkm", "test.apk.txt"] {
            assert!(!is_install_file(Path::new(name)));
        }
    }

    async fn archive(dir: &Path, manifest: &str) -> Result<PathBuf> {
        let mut writer = ZipFileWriter::new(Vec::new());
        for (name, data) in [
            ("manifest.json", manifest),
            ("base.apk", "base"),
            ("config.apk", "split"),
            ("Android/obb/org.app/main.1.org.app.obb", "data"),
        ] {
            writer
                .write_entry_whole(
                    ZipEntryBuilder::new(name.into(), Compression::Deflate),
                    data.as_bytes(),
                )
                .await?;
        }
        let path = dir.join("sample.xapk");
        fs::write(&path, writer.close().await?)?;
        Ok(path)
    }

    #[tokio::test]
    async fn extracts_split_and_obb() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = archive(dir.path(),r#"{"package_name":"org.app","split_apks":[{"file":"base.apk"},{"file":"config.apk"}]}"#).await?;
        let data = xapk(&path, dir.path(), &|_| {}).await?;
        assert_eq!(data.apks.len(), 2);
        assert_eq!(fs::read(&data.apks[1])?, b"split");
        assert_eq!(fs::read(&data.obbs[0].0)?, b"data");
        assert_eq!(
            data.obbs[0].1,
            "/sdcard/Android/obb/org.app/main.1.org.app.obb"
        );
        Ok(())
    }

    #[tokio::test]
    async fn rejects_invalid_package_and_missing_splits() -> Result<()> {
        for manifest in [
            r#"{"package_name":"../outside"}"#,
            r#"{"package_name":"org.app","split_apks":[{"file":"missing.apk"}]}"#,
        ] {
            let dir = tempfile::tempdir()?;
            let path = archive(dir.path(), manifest).await?;
            assert!(xapk(&path, dir.path(), &|_| {}).await.is_err());
        }
        Ok(())
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn routes_installations_to_selected_device() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir()?;
        let home = dir.path().join("test JDK");
        fs::create_dir_all(home.join("bin"))?;
        let stub = home.join("bin/java");
        fs::write(
            &stub,
            r#"#!/bin/sh
set -eu
echo "$@" >> "$0.log"
case "$3" in
  build-apks) cp "$0.apks" "${5#--output=}" ;;
  install-apks) test -f "${4#--apks=}"; echo "Bundle installed" ;;
  install) test -f "$5"; echo "Performing Streamed Install"; echo "Success"; echo "test warning" >&2 ;;
  install-multiple) test -f "$5"; test -f "$6" ;;
  push) test -f "$4" ;;
  shell) exit 0 ;;
  *) exit 1 ;;
esac
"#,
        )?;
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o700))?;
        let tools = BundleTools {
            java_home: home.clone(),
            jar: stub.clone(),
            ..Default::default()
        };
        let adb = Adb {
            bin: stub,
            serial: "test-123".into(),
        };
        let defaults = InstallOptions::default();
        let all = InstallOptions {
            local_testing: true,
            allow_downgrade: true,
            allow_test_only: true,
            grant_runtime_permissions: true,
            all_modules: true,
        };

        let apk = dir.path().join("one app.apk");
        fs::write(&apk, b"test")?;
        let output = adb.install(&apk, defaults, &tools, None, |_| {}).await?;
        assert!(output.contains("Performing Streamed Install\nSuccess"));
        assert!(output.contains("stderr · test warning"));
        let xapk = archive(dir.path(), r#"{"package_name":"org.app"}"#).await?;
        adb.install(&xapk, all, &tools, None, |_| {}).await?;

        let aab = dir.path().join("two.aab");
        fs::write(&aab, b"test")?;
        let apks = home.join("bin/java.apks");
        fs::write(&apks, b"handled by bundletool")?;
        for path in [&aab, &apks] {
            let output = adb.install(path, defaults, &tools, None, |_| {}).await?;
            assert!(output.contains("Bundle installed"));
            adb.install(path, all, &tools, None, |_| {}).await?;
        }
        let log = fs::read_to_string(home.join("bin/java.log"))?;
        assert_eq!(log.matches("-s test-123 install -r ").count(), 1);
        assert!(log.contains("-s test-123 install-multiple -r "));
        assert!(log.contains("-s test-123 push "));
        assert!(!log.contains("pm list packages"));
        assert!(!log.contains(" -R "));
        assert_eq!(log.matches("--device-id=test-123").count(), 6);
        assert_eq!(log.matches("--adb=").count(), 6);
        assert_eq!(log.matches(" build-apks ").count(), 2);
        assert_eq!(log.matches("--connected-device").count(), 2);
        assert_eq!(log.matches("--local-testing").count(), 1);
        assert!(!log.contains("extract-apks"));
        let installs = log
            .lines()
            .filter(|line| line.contains(" install-apks "))
            .collect::<Vec<_>>();
        assert_eq!(installs.len(), 4);
        assert!(
            installs
                .iter()
                .all(|line| !line.contains("--local-testing"))
        );
        for flag in [
            "--allow-downgrade",
            "--allow-test-only",
            "--grant-runtime-permissions",
            "--modules=_ALL_",
        ] {
            for pair in installs.chunks_exact(2) {
                assert!(!pair[0].contains(flag));
                assert!(pair[1].contains(flag));
            }
            assert_eq!(log.matches(flag).count(), 2);
        }
        Ok(())
    }
}
