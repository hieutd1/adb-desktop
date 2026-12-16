use super::*;
use std::io::Write;
use zeroize::Zeroizing;

// Session-only values, intentionally neither serializable nor printable.
pub struct SigningKey {
    alias: String,
    store: Zeroizing<String>,
    key: Zeroizing<String>,
}

impl SigningKey {
    pub fn new(alias: String, store: String, key: String) -> Self {
        Self {
            alias,
            store: Zeroizing::new(store),
            key: Zeroizing::new(key),
        }
    }
}

fn parse_aliases(list: &str) -> Vec<String> {
    let mut alias = None;
    let mut names = Vec::new();
    for line in list.lines() {
        if let Some(value) = line.strip_prefix("Alias name: ") {
            alias = Some(value);
        } else if let Some(kind) = line.strip_prefix("Entry type: ")
            && let Some(name) = alias.take()
            && kind.trim() == "PrivateKeyEntry"
        {
            names.push(name.to_owned());
        }
    }
    names.sort();
    names
}

impl BundleTools {
    pub async fn aliases(&self, password: String) -> Result<Vec<String>> {
        let password = Zeroizing::new(password);
        ensure!(
            !password.is_empty() && !password.contains(['\r', '\n', '\0']),
            "Invalid store password"
        );
        ensure!(self.keystore.is_file(), "Keystore not found");
        let name = if cfg!(windows) {
            "keytool.exe"
        } else {
            "keytool"
        };
        let mut command = if self.java_home.as_os_str().is_empty() {
            Command::new(name)
        } else {
            Command::new(self.java_home.join("bin").join(name))
        };
        #[cfg(windows)]
        command.creation_flags(0x08000000);
        command
            .kill_on_drop(true)
            .args([
                "-J-Duser.language=en",
                "-J-Duser.country=US",
                "-J-Dfile.encoding=UTF-8",
                "-list",
                "-v",
                "-keystore",
            ])
            .arg(&self.keystore)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = command
            .spawn()
            .context("Cannot start keytool · check JAVA_HOME")?;
        let mut input = child.stdin.take().context("Missing keytool stdin")?;
        input.write_all(password.as_bytes()).await?;
        input.write_all(b"\n").await?;
        drop(input);
        let out = tokio::time::timeout(Duration::from_secs(30), child.wait_with_output())
            .await
            .context("keytool timed out")??;
        ensure!(
            out.status.success(),
            "Cannot open keystore · check Store Password and file format"
        );
        let names = parse_aliases(std::str::from_utf8(&out.stdout)?);
        ensure!(!names.is_empty(), "No private key aliases found");
        Ok(names)
    }

    pub(crate) fn signing(
        &self,
        cmd: &mut Command,
        key: Option<&SigningKey>,
    ) -> Result<Option<PasswordFiles>> {
        if self.keystore.as_os_str().is_empty() {
            return Ok(None);
        }
        let key = key.context("Select a signing alias in Settings")?;
        ensure!(
            self.keystore.is_file() && !key.alias.is_empty(),
            "Check keystore and alias in Settings"
        );
        self.prepare_password_files(cmd, key, &root()?).map(Some)
    }

    fn prepare_password_files(
        &self,
        cmd: &mut Command,
        key: &SigningKey,
        root: &Path,
    ) -> Result<PasswordFiles> {
        let files = PasswordFiles::new(root)?;
        let store = files.write("store.pwd", &key.store)?;
        cmd.arg(format!("--ks={}", self.keystore.display()))
            .arg(format!("--ks-key-alias={}", key.alias))
            .arg(format!("--ks-pass=file:{}", store.display()));
        if !key.key.is_empty() {
            let path = files.write("key.pwd", &key.key)?;
            cmd.arg(format!("--key-pass=file:{}", path.display()));
        }
        Ok(files)
    }
}

fn root() -> Result<PathBuf> {
    Ok(ProjectDirs::from("dev", "adb", "ADB Desktop")
        .context("Missing cache directory")?
        .cache_dir()
        .join("signing"))
}

pub(crate) struct PasswordFiles {
    _lock: fs::File,
    dir: tempfile::TempDir,
}

impl PasswordFiles {
    fn new(root: &Path) -> Result<Self> {
        fs::create_dir_all(root)?;
        let mut builder = tempfile::Builder::new();
        builder.prefix("sign-");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(fs::Permissions::from_mode(0o700));
        }
        let dir = builder.tempdir_in(root)?;
        let lock = fs::File::create_new(dir.path().join("active"))?;
        lock.try_lock()?;
        Ok(Self { _lock: lock, dir })
    }

    fn write(&self, name: &str, password: &str) -> Result<PathBuf> {
        ensure!(
            !password.is_empty() && !password.contains(['\r', '\n', '\0']),
            "Invalid signing password"
        );
        let path = self.dir.path().join(name);
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(&path)?.write_all(password.as_bytes())?;
        Ok(path)
    }
}

// Only reclaim files left by interrupted runs, never an active second instance.
pub fn cleanup_signing_files() {
    if let Ok(root) = root() {
        cleanup(&root);
    }
}
fn cleanup(root: &Path) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with("sign-")
            || !entry.file_type().is_ok_and(|t| t.is_dir())
        {
            continue;
        }
        let dir = entry.path();
        let marker = dir.join("active");
        let Ok(lock) = fs::File::open(&marker) else {
            continue;
        };
        if lock.try_lock().is_err() {
            continue;
        }
        for name in ["store.pwd", "key.pwd"] {
            let _ = fs::remove_file(dir.join(name));
        }
        drop(lock);
        let _ = fs::remove_file(marker);
        let _ = fs::remove_dir(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_discard_legacy_password_paths() -> Result<()> {
        let settings: Settings = serde_json::from_str(
            r#"{"bundle":{"keystore":"example.jks","alias":"previous","store_pass_file":"store.pwd","key_pass_file":"key.pwd"}}"#,
        )?;
        let saved = serde_json::to_value(settings)?;
        let bundle = saved["bundle"].as_object().unwrap();
        assert_eq!(bundle["keystore"], "example.jks");
        assert_eq!(bundle.len(), 3);
        assert!(bundle.contains_key("java_home") && bundle.contains_key("jar"));
        Ok(())
    }

    #[test]
    fn only_signing_aliases_are_listed() {
        let list = "Alias name: z, release\nEntry type: PrivateKeyEntry\nAlias name: ca\nEntry type: trustedCertEntry\nAlias name: alpha\nEntry type: PrivateKeyEntry\n";
        assert_eq!(parse_aliases(list), ["alpha", "z, release"]);
    }

    #[test]
    fn password_files_are_private_scoped_and_optional() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let tools = BundleTools {
            keystore: temp.path().join("test.jks"),
            ..Default::default()
        };
        let mut cmd = Command::new("java");
        let key = SigningKey::new(
            "sample".into(),
            " store secret ".into(),
            "key secret".into(),
        );
        let files = tools.prepare_password_files(&mut cmd, &key, temp.path())?;
        let dir = files.dir.path().to_owned();
        assert_eq!(fs::read_to_string(dir.join("store.pwd"))?, " store secret ");
        assert_eq!(fs::read_to_string(dir.join("key.pwd"))?, "key secret");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(dir.metadata()?.permissions().mode() & 0o777, 0o700);
            for file in ["store.pwd", "key.pwd"] {
                assert_eq!(
                    dir.join(file).metadata()?.permissions().mode() & 0o777,
                    0o600
                );
            }
        }
        let args = cmd
            .as_std()
            .get_args()
            .map(|s| s.to_string_lossy())
            .collect::<Vec<_>>();
        assert!(args.iter().all(|a| !a.contains("secret")));
        assert!(args.iter().any(|a| a.starts_with("--ks-pass=file:")));
        assert!(args.iter().any(|a| a.starts_with("--key-pass=file:")));
        assert!(args.iter().any(|a| a == "--ks-key-alias=sample"));
        cleanup(temp.path());
        assert!(dir.join("store.pwd").exists());
        drop(files);
        assert!(!dir.exists());

        let mut cmd = Command::new("java");
        let key = SigningKey::new("shared".into(), "shared secret".into(), String::new());
        let files = tools.prepare_password_files(&mut cmd, &key, temp.path())?;
        assert!(!files.dir.path().join("key.pwd").exists());
        assert!(
            !cmd.as_std()
                .get_args()
                .any(|a| a.to_string_lossy().starts_with("--key-pass"))
        );
        Ok(())
    }

    #[tokio::test]
    async fn failed_or_cancelled_build_and_orphan_cleanup() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let key = SigningKey::new("test".into(), "example".into(), "bad\ninput".into());
        let result = BundleTools::default().prepare_password_files(
            &mut Command::new("java"),
            &key,
            temp.path(),
        );
        assert!(result.is_err());
        assert_eq!(fs::read_dir(temp.path())?.count(), 0);

        let files = PasswordFiles::new(temp.path())?;
        let path = files.write("store.pwd", "test")?;
        let task = tokio::spawn(async move {
            let _files = files;
            std::future::pending::<()>().await;
        });
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        assert!(!path.exists());

        let stale = PasswordFiles::new(temp.path())?;
        let dir = stale.dir.keep();
        drop(stale._lock);
        fs::write(dir.join("store.pwd"), b"test")?;
        cleanup(temp.path());
        assert!(!dir.exists());
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires JDK keytool"]
    async fn reads_real_keystores_and_rejects_wrong_password() -> Result<()> {
        let temp = tempfile::tempdir()?;
        for kind in ["JKS", "PKCS12"] {
            let path = temp.path().join(format!("sample store.{kind}"));
            for alias in ["release", "dev key"] {
                let output = Command::new("keytool")
                    .args([
                        "-genkeypair",
                        "-keyalg",
                        "EC",
                        "-storetype",
                        kind,
                        "-alias",
                        alias,
                        "-dname",
                        "CN=Test",
                        "-keystore",
                    ])
                    .arg(&path)
                    .args(["-storepass:env", "TEST_STORE", "-keypass:env", "TEST_KEY"])
                    .env("TEST_STORE", "test password")
                    .env(
                        "TEST_KEY",
                        if kind == "JKS" {
                            "other password"
                        } else {
                            "test password"
                        },
                    )
                    .output()
                    .await?;
                ensure!(output.status.success(), "keytool generation failed");
            }
            let tools = BundleTools {
                keystore: path,
                ..Default::default()
            };
            assert_eq!(
                tools.aliases("test password".into()).await?,
                ["dev key", "release"]
            );
            assert!(tools.aliases("invalid".into()).await.is_err());
        }
        Ok(())
    }
}
