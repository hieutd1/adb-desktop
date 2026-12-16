use super::*;
use rfd::FileDialog;
use std::path::Path;
impl Desktop {
    pub(super) fn show_error(&mut self, message: impl Into<String>, w: &mut Window) {
        self.focus.focus(w);
        self.hover = None;
        self.status = message.into();
        self.error_popup = Some(self.status.clone());
    }

    fn ask(&mut self, text: String, jobs: Vec<Job>) {
        self.confirm = Some((format!("{} · {text}", self.serial), jobs))
    }
    fn cd(&mut self, path: String) {
        if path.starts_with('/') && !path.contains('\0') {
            self.back.push(self.path.clone());
            self.forward.clear();
            self.path = path;
            self.refresh()
        }
    }
    pub fn open_dir(&mut self, name: &str) {
        self.cd(format!("{}/{}", self.path.trim_end_matches('/'), name))
    }
    fn remote(&self, name: &str) -> String {
        format!("{}/{}", self.path.trim_end_matches('/'), name)
    }
    pub fn upload(&mut self, paths: Vec<PathBuf>, w: &mut Window, cx: &App) {
        if self.page == 2 {
            let tools = std::sync::Arc::new(self.settings.bundle.clone());
            let is_aab = |p: &Path| {
                p.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("aab"))
            };
            let has_aab = paths.iter().any(|p| is_aab(p));
            let key = if !tools.keystore.as_os_str().is_empty() && has_aab {
                use signing::Missing;
                match self.signing.key(cx) {
                    Ok(key) => Some(key),
                    Err(missing) => {
                        let message = match missing {
                            Missing::Store => self.tr(
                                "In Settings, enter Store Password, select a key alias, then enter Key Password to sign the AAB.",
                                "Trong Cài đặt, nhập mật khẩu kho khóa, chọn alias rồi nhập mật khẩu khóa để ký AAB.",
                            ),
                            Missing::Alias => self.tr(
                                "Select a key alias and enter Key Password in Settings to sign the AAB.",
                                "Chọn alias và nhập mật khẩu khóa trong Cài đặt để ký AAB.",
                            ),
                            Missing::Key => self.tr(
                                "Enter Key Password in Settings to sign the AAB.",
                                "Nhập mật khẩu khóa trong Cài đặt để ký AAB.",
                            ),
                        };
                        self.show_error(message, w);
                        return;
                    }
                }
            } else {
                None
            };
            let jobs = paths
                .into_iter()
                .filter(|p| is_install_file(p))
                .map(|p| {
                    let signing = if is_aab(&p) { key.clone() } else { None };
                    Job::Install(p, InstallOptions::default(), tools.clone(), signing)
                })
                .collect::<Vec<_>>();
            if jobs.is_empty() {
                self.status = "Choose APK, XAPK, AAB or APKS files".into();
            } else {
                self.focus.focus(w);
                self.hover = None;
                self.install_popup = Some(InstallPopup::Options(jobs));
            }
            return;
        }
        if self.page != 3 || self.tasks.values().any(|t| matches!(t.job, Job::Files(_))) {
            return;
        }
        let mut names: BTreeSet<_> = self.rows.iter().map(|r| r.name.clone()).collect();
        let mut jobs = vec![];
        let mut overwrite = false;
        for p in paths {
            let Some(n) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let mut name = n.to_owned();
            if names.contains(n) {
                match self.conflict {
                    0 => continue,
                    1 => {
                        if p.is_dir() || self.rows.iter().any(|r| r.name == n && r.dir) {
                            self.status = "Use Rename for directories".into();
                            continue;
                        }
                        overwrite = true
                    }
                    _ => {
                        let mut i = 1;
                        while names.contains(&name) {
                            name = format!("{i}-{n}");
                            i += 1
                        }
                    }
                }
            }
            let dest = self.remote(&name);
            names.insert(name);
            jobs.push(Job::Transfer(true, p, dest.into()))
        }
        self.transfers(jobs, overwrite)
    }
    fn transfers(&mut self, jobs: Vec<Job>, overwrite: bool) {
        if jobs.is_empty() {
            self.status = "Skipped · check conflicts".into()
        } else if overwrite {
            self.ask(
                format!("Overwrite existing files · {} transfers", jobs.len()),
                jobs,
            )
        } else {
            for j in jobs {
                self.start("Transfer", j)
            }
        }
    }
    pub(super) fn save(&mut self) {
        if let Err(e) = self.settings.save() {
            self.status = e.to_string()
        }
    }
    fn set_platform_tools(&mut self, folder: PathBuf) {
        if self
            .tasks
            .values()
            .any(|t| !matches!(t.job, Job::Scan | Job::Info))
            || !self.tabs.is_empty()
        {
            self.status = "Finish tasks and close terminals first".into();
            return;
        }
        let mut s = self.settings.clone();
        s.platform_tools = folder;
        if let Err(e) = s.binary() {
            self.status = e.to_string();
            return;
        }
        for t in self.tasks.values() {
            t.stop.cancel()
        }
        self.devices.clear();
        self.switch(String::new());
        self.settings = s;
        self.save();
        self.status = "Checking ADB…".into();
        self.version.clear();
        self.start("Version", Job::Run(vec!["version".into()]))
    }

    pub fn action(&mut self, k: &str, w: &mut Window, cx: &mut Context<Self>) {
        let v = |i| self.value(i, cx);
        let name = v(4);
        let addr = v(0);
        let mut args = vec![];
        match k {
            "Cancel" => self.confirm = None,
            "Confirm" => {
                if let Some((title, jobs)) = self.confirm.take() {
                    for job in jobs {
                        self.start(&title, job)
                    }
                }
            }
            "Close" => self.detail.clear(),
            "Copy" => cx.write_to_clipboard(ClipboardItem::new_string(self.detail.clone())),
            "Refresh" => {
                self.refresh();
                self.start("ADB", Job::Scan)
            }
            "State" => args = vec!["get-state"],
            "Start server" => args = vec!["start-server"],
            "Kill server" => self.ask(
                "Stop shared ADB server".into(),
                vec![Job::Run(vec!["kill-server".into()])],
            ),
            "Pair" | "Connect" | "Disconnect" => {
                if endpoint(&addr).is_err() {
                    self.status = "IP:port required".into();
                    return;
                }
                if k == "Pair" {
                    let code = v(1);
                    self.set(1, "", w, cx);
                    self.start(k, Job::Pair(addr, code))
                } else {
                    if k == "Connect" {
                        self.settings.history.retain(|s| s != &addr);
                        self.settings.history.insert(0, addr.clone());
                        self.settings.history.truncate(8);
                        self.save()
                    }
                    self.start(k, Job::Run(vec![k.to_lowercase(), addr]))
                }
            }
            "Install" => {
                // Opening a modal picker inside the click handler can re-enter GPUI on macOS.
                let serial = self.serial.clone();
                cx.spawn_in(w, async move |weak, cx| {
                    let Some(files) = rfd::AsyncFileDialog::new()
                        .add_filter("Android", INSTALL_EXTENSIONS)
                        .pick_files()
                        .await
                    else {
                        return;
                    };
                    let _ = weak.update_in(cx, |desktop, w, cx| {
                        if desktop.page == 2
                            && desktop.serial == serial
                            && desktop.confirm.is_none()
                            && desktop.install_popup.is_none()
                            && desktop.error_popup.is_none()
                        {
                            desktop.upload(
                                files.into_iter().map(|f| f.path().to_owned()).collect(),
                                w,
                                cx,
                            );
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
            "All" | "System apps" | "User" | "Disabled" | "V" | "D" | "I" | "W" | "E" | "F" => {
                self.filter = match k {
                    "All" => "",
                    "System apps" => "System",
                    s => s,
                }
                .into();
                self.refilter(cx)
            }
            "Sort" => self.reverse = !self.reverse,
            "Details" | "Clear data" | "Stop app" | "Disable" | "Enable" | "Remove for user"
            | "Uninstall all" | "Extract APK" | "Restore" => {
                let mut names = self.selected.clone();
                if k == "Restore" && names.is_empty() {
                    names.insert(v(3));
                }
                if names.is_empty() {
                    self.status = "Select packages".into();
                    return;
                }
                let jobs = names
                    .iter()
                    .map(|n| Job::Package(k.into(), n.clone()))
                    .collect::<Vec<_>>();
                if ["Details", "Extract APK"].contains(&k) {
                    for job in jobs {
                        self.start(k, job)
                    }
                } else {
                    self.ask(
                        format!(
                            "{k} · {}\nThis may affect Android or erase app data.",
                            names.into_iter().collect::<Vec<_>>().join(", ")
                        ),
                        jobs,
                    )
                }
            }
            "Go" => self.cd(v(11)),
            "Back ←" => {
                if let Some(p) = self.back.pop() {
                    self.forward.push(self.path.clone());
                    self.path = p;
                    self.refresh()
                }
            }
            "Next →" => {
                if let Some(p) = self.forward.pop() {
                    self.back.push(self.path.clone());
                    self.path = p;
                    self.refresh()
                }
            }
            "Up" => {
                if let Some((p, _)) = self.path.rsplit_once('/') {
                    self.cd(if p.is_empty() { "/".into() } else { p.into() })
                }
            }
            "Internal" | "Download" | "DCIM" | "Pictures" | "Movies" | "Documents" => {
                self.cd(if k == "Internal" {
                    "/sdcard".into()
                } else {
                    format!("/sdcard/{k}")
                })
            }
            "Upload" => {
                if let Some(p) = FileDialog::new().pick_files() {
                    self.upload(p, w, cx)
                }
            }
            "Folder" => {
                if let Some(p) = FileDialog::new().pick_folder() {
                    self.upload(vec![p], w, cx)
                }
            }
            "Skip" | "Overwrite" | "Rename copy" => self.conflict = (self.conflict + 1) % 3,
            "Pull" => {
                if let Some(dir) = FileDialog::new()
                    .set_directory(&self.settings.output)
                    .pick_folder()
                {
                    let mut jobs = vec![];
                    let mut overwrite = false;
                    for n in &self.selected {
                        if basename(n).is_err() || n.contains(['\\', ':']) {
                            continue;
                        }
                        let mut to = dir.join(n);
                        if to.exists() {
                            match self.conflict {
                                0 => continue,
                                1 => {
                                    if !to.is_file()
                                        || to.is_symlink()
                                        || self.rows.iter().any(|r| r.name == *n && r.dir)
                                    {
                                        continue;
                                    }
                                    overwrite = true
                                }
                                _ => {
                                    let mut i = 1;
                                    while to.exists() {
                                        to = dir.join(format!("{i}-{n}"));
                                        i += 1
                                    }
                                }
                            }
                        }
                        jobs.push(Job::Transfer(false, self.remote(n).into(), to))
                    }
                    self.transfers(jobs, overwrite)
                }
            }
            "New folder" | "Rename" => {
                if basename(&name).is_err() || self.rows.iter().any(|r| r.name == name) {
                    self.status = "Invalid or existing name".into();
                    return;
                }
                let dest = quote(&self.remote(&name));
                let cmd = if k == "Rename" {
                    if self.selected.len() != 1 {
                        return;
                    }
                    format!(
                        "mv -n {} {dest}",
                        quote(&self.remote(self.selected.first().unwrap()))
                    )
                } else {
                    format!("mkdir {dest}")
                };
                self.start(k, Job::Run(vec!["shell".into(), cmd]))
            }
            "Copy path" => {
                if let Some(n) = self.selected.first() {
                    cx.write_to_clipboard(ClipboardItem::new_string(self.remote(n)))
                }
            }
            "Delete" => {
                if !self.selected.is_empty() {
                    let paths = self
                        .selected
                        .iter()
                        .filter(|n| basename(n).is_ok())
                        .map(|n| quote(&self.remote(n)))
                        .collect::<Vec<_>>()
                        .join(" ");
                    self.ask(
                        format!("Delete permanently? {paths}"),
                        vec![Job::Run(vec!["shell".into(), format!("rm -r {paths}")])],
                    )
                }
            }
            "Start log" => {
                if let Some(task) = self.log_task() {
                    task.stop.cancel();
                } else {
                    self.start(k, Job::Logs(self.package_filter.subscribe()))
                }
            }
            "Stop recording" => {
                for t in self.tasks.values() {
                    if t.serial == self.serial && matches!(t.job, Job::Record(..)) {
                        t.stop.cancel()
                    }
                }
            }
            "Auto scroll" => {
                self.follow.toggle_auto();
                self.follow_logs()
            }
            "Regex" => {
                self.regex = !self.regex;
                self.refilter(cx)
            }
            "Clear" => self.clear_logs(),
            "Clear device" => self.ask(
                "Clear device log".into(),
                vec![Job::Run(vec!["logcat".into(), "-c".into()])],
            ),
            "Export" => {
                if let Some(p) = FileDialog::new().set_file_name("logcat.txt").save_file() {
                    let text = self
                        .visible
                        .iter()
                        .map(|l| l.raw.as_ref())
                        .collect::<Vec<_>>()
                        .join("\n");
                    let tx = self.tx.clone();
                    tokio::spawn(async move {
                        let status = match tokio::fs::write(&p, text).await {
                            Ok(()) => format!("Logcat → {}", p.display()),
                            Err(e) => format!("Logcat: {e}"),
                        };
                        let _ = tx.send(Event::Notice(status)).await;
                    });
                }
            }
            "+ Shell" => {
                self.start(k, Job::Terminal);
                self.focus.focus(w)
            }
            "Close tab" => {
                if self.tab < self.tabs.len() {
                    self.tabs.remove(self.tab);
                    self.tab = self.tab.saturating_sub(1)
                }
            }
            "Copy terminal" => {
                if let Some(t) = self.tabs.get(self.tab) {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        (0..t.lines())
                            .map(|i| t.row(i).0.trim_end().to_owned())
                            .collect::<Vec<_>>()
                            .join("\n"),
                    ))
                }
            }
            "Screenshot" => self.start(k, Job::Capture),
            "Copy PNG" => {
                if let Some(p) = self.picture.clone() {
                    self.start(k, Job::Copy(p))
                }
            }
            "Record" => self.start(k, Job::Record(v(5), v(6), v(7))),
            "Open folder" => {
                if let Some(s) = self.settings.output.to_str() {
                    cx.reveal_path(Path::new(s))
                }
            }
            "Reboot" | "Recovery" | "Bootloader" => {
                let mut a = vec!["reboot".into()];
                if k != "Reboot" {
                    a.push(k.to_lowercase())
                }
                self.ask(format!("{k} · ADB will disconnect"), vec![Job::Run(a)])
            }
            "Power" | "Home" | "Back" | "Recent" | "Vol +" | "Vol -" => {
                args = vec![
                    "shell",
                    "input",
                    "keyevent",
                    match k {
                        "Power" => "26",
                        "Home" => "3",
                        "Back" => "4",
                        "Recent" => "187",
                        "Vol +" => "24",
                        _ => "25",
                    },
                ]
            }
            "Choose folder" | "Output" => {
                let platform_tools = k == "Choose folder";
                // A blocking modal dialog can re-enter GPUI while this action borrows the app.
                let selection = cx.prompt_for_paths(PathPromptOptions {
                    files: false,
                    directories: true,
                    multiple: false,
                    prompt: None,
                });
                cx.spawn(async move |weak, cx| {
                    let result = selection.await;
                    let _ = weak.update(cx, |desktop, cx| {
                        match result {
                            Ok(Ok(Some(mut paths))) => {
                                let Some(folder) = paths.pop() else { return };
                                if platform_tools {
                                    desktop.set_platform_tools(folder);
                                } else {
                                    desktop.settings.output = folder;
                                    desktop.save();
                                }
                            }
                            Ok(Ok(None)) => return,
                            Ok(Err(e)) => desktop.status = e.to_string(),
                            Err(e) => desktop.status = e.to_string(),
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            "Dark" | "Light" | "Auto" => {
                match k {
                    "Auto" => Theme::sync_system_appearance(Some(w), cx),
                    "Dark" => Theme::change(ThemeMode::Dark, Some(w), cx),
                    _ => Theme::change(ThemeMode::Light, Some(w), cx),
                }
                self.settings.theme = k.into();
                self.save()
            }
            "English" | "Tiếng Việt" => {
                self.settings.english = k == "English";
                self.save()
            }
            "A+" | "A-" => {
                self.settings.font = (if k == "A+" {
                    self.settings.font + 1
                } else {
                    self.settings.font - 1
                })
                .clamp(12, 24);
                self.save()
            }
            "Buffer" => {
                self.settings.limit = if self.settings.limit == 50000 {
                    10000
                } else {
                    50000
                };
                while self.logs.len() > self.settings.limit {
                    if let Some(old) = self.logs.pop_front() {
                        self.log_choices.update(&old, false);
                    }
                }
                self.refilter(cx);
                self.save()
            }
            _ => {}
        }
        if !args.is_empty() {
            self.start(k, Job::Run(args.into_iter().map(str::to_owned).collect()))
        }
        cx.notify()
    }
}
