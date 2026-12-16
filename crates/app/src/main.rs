#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod controls;
mod install_popup;
mod jobs;
mod logcat;
mod signing;
mod terminal;
mod view;
use adb_core::*;
use gpui::*;
use gpui_component::{
    Root, Theme, ThemeMode,
    input::{InputEvent, InputState},
};
use install_popup::*;
use jobs::*;
use std::{
    collections::{BTreeSet, HashMap, VecDeque},
    path::PathBuf,
    time::{Duration, Instant},
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

const INSTALL_LOG: usize = 10;
const PAGES: [&str; 11] = [
    "Dashboard",
    "Devices",
    "Applications",
    "Files",
    "Logcat",
    "Terminal",
    "Screen",
    "Power",
    "Tasks",
    "Settings",
    "Install logs",
];
const VI: [&str; 11] = [
    "Tổng quan",
    "Thiết bị",
    "Ứng dụng",
    "Tệp tin",
    "Nhật ký",
    "Terminal",
    "Màn hình",
    "Nguồn",
    "Tác vụ",
    "Cài đặt",
    "Log cài đặt",
];
const FIELDS: [&str; 12] = [
    "IP:port",
    "Pairing code",
    "Search / regex",
    "Package",
    "Folder / new name",
    "WidthxHeight",
    "Bit/s",
    "Seconds",
    "Command",
    "PID",
    "Search…",
    "/sdcard/",
];
struct Task {
    label: String,
    serial: String,
    job: Job,
    stop: CancellationToken,
    start: Instant,
    progress: String,
}
struct ButtonHover {
    key: &'static str,
    position: Point<Pixels>,
    since: Instant,
    visible: bool,
}
struct Desktop {
    hover: Option<ButtonHover>,
    settings: Settings,
    devices: Vec<Device>,
    serial: String,
    version: String,
    page: usize,
    signing: signing::SigningForm,
    fields: Vec<Entity<InputState>>,
    info: String,
    rows: Vec<Row>,
    selected: BTreeSet<String>,
    filter: String,
    path: String,
    back: Vec<String>,
    forward: Vec<String>,
    tasks: HashMap<u64, Task>,
    lanes: HashMap<String, Lanes>,
    counter: u64,
    tx: mpsc::Sender<Event>,
    rx: mpsc::Receiver<Event>,
    last_scan: Instant,
    last_info: Instant,
    status: String,
    error_popup: Option<String>,
    history: VecDeque<String>,
    installs: InstallLog,
    selected_install: Option<u64>,
    install_log_error: Option<String>,
    confirm: Option<(String, Vec<Job>)>,
    install_popup: Option<InstallPopup>,
    detail: String,
    log_choices: logcat::Choices,
    tag_filter: BTreeSet<String>,
    open_filter: Option<logcat::Facet>,
    package_filter: tokio::sync::watch::Sender<Option<String>>,

    logs: VecDeque<logcat::Record>,
    visible: VecDeque<logcat::Record>,
    follow: logcat::LogFollow,
    regex: bool,
    log_scroll: ListState,
    log_widths: [f32; 6],
    tabs: Vec<terminal::Session>,
    tab: usize,
    focus: FocusHandle,
    term_scroll: UniformListScrollHandle,
    picture: Option<PathBuf>,
    palette: bool,
    conflict: usize,
    reverse: bool,
}
impl Desktop {
    fn new(w: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = Settings::load();
        let (installs, install_log_error) = match InstallLog::load() {
            Ok(log) => (log, None),
            Err(e) => (InstallLog::default(), Some(e.to_string())),
        };
        let fields = FIELDS
            .iter()
            .enumerate()
            .map(|(i, label)| {
                cx.new(|cx| InputState::new(w, cx).placeholder(*label).masked(i == 1))
            })
            .collect::<Vec<_>>();
        for (i, f) in fields.iter().enumerate() {
            cx.subscribe_in(f, w, move |s, _, e: &InputEvent, w, cx| {
                if matches!(e, InputEvent::Change) {
                    if s.page == 4 && [2, 9].contains(&i) {
                        s.refilter(cx)
                    }
                    cx.notify()
                }
                if matches!(e, InputEvent::PressEnter { .. }) {
                    if i == 10
                        && let Some(kind) = s.open_filter
                    {
                        if let Some(value) = s.log_options(kind, cx).first() {
                            s.choose_log_filter(kind, Some(value.clone()), cx)
                        }
                    } else if i == 11 {
                        s.action("Go", w, cx)
                    } else if i == 8 {
                        let q = s.value(8, cx).to_lowercase();
                        if let Some(i) = PAGES.iter().enumerate().position(|(i, n)| {
                            n.to_lowercase().contains(&q) || VI[i].to_lowercase().contains(&q)
                        }) {
                            s.nav(i, w, cx)
                        }
                    }
                }
            })
            .detach();
        }
        let log_scroll = ListState::new(0, ListAlignment::Top, px(200.));
        let desktop = cx.weak_entity();
        log_scroll.set_scroll_handler(move |_, _, cx| {
            // GPUI holds a mutable borrow of the list during the wheel callback.
            // Read the resulting pixel position once that borrow is released.
            let desktop = desktop.clone();
            cx.defer(move |cx| {
                let _ = desktop.update(cx, |s, cx| {
                    let max = s.log_scroll.max_offset_for_scrollbar().height;
                    let offset = -s.log_scroll.scroll_px_offset_for_scrollbar().y;
                    if max > px(0.) {
                        s.follow.user_scrolled(f32::from(max - offset));
                        cx.notify();
                    }
                });
            });
        });
        let (tx, rx) = mpsc::channel(128);
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                if weak.update(cx, |s, cx| s.tick(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        let past = Instant::now() - Duration::from_secs(20);
        Self {
            signing: signing::SigningForm::new(w, cx),
            hover: None,
            settings,
            fields,
            tx,
            rx,
            last_scan: past,
            last_info: past,
            focus: cx.focus_handle(),
            page: 0,
            devices: vec![],
            serial: String::new(),
            version: String::new(),
            info: String::new(),
            rows: vec![],
            selected: Default::default(),
            filter: String::new(),
            path: "/sdcard".into(),
            back: vec![],
            forward: vec![],
            tasks: Default::default(),
            lanes: Default::default(),
            counter: installs.entries.front().map_or(0, |entry| entry.id),
            installs,
            selected_install: None,
            install_log_error,
            status: "Ready".into(),
            error_popup: None,
            history: Default::default(),
            confirm: None,
            install_popup: None,
            detail: String::new(),
            log_choices: Default::default(),
            tag_filter: Default::default(),
            open_filter: None,
            package_filter: tokio::sync::watch::channel(None).0,

            logs: Default::default(),
            visible: Default::default(),
            follow: Default::default(),
            regex: false,
            log_scroll,
            log_widths: [158., 58., 58., 54., 150., 125.],
            tabs: vec![],
            tab: 0,
            term_scroll: UniformListScrollHandle::new(),
            picture: None,
            palette: false,
            conflict: 0,
            reverse: false,
        }
    }
    fn value(&self, i: usize, cx: &App) -> String {
        self.fields[i].read(cx).value().trim().to_owned()
    }
    fn set(&self, i: usize, value: &str, w: &mut Window, cx: &mut App) {
        self.fields[i].update(cx, |f, cx| f.set_value(value.to_owned(), w, cx))
    }
    fn online(&self) -> bool {
        self.devices
            .iter()
            .any(|d| d.serial == self.serial && d.state == "device")
    }
    fn switch(&mut self, serial: String) {
        if self.serial == serial {
            return;
        }
        for t in self.tasks.values() {
            if matches!(t.job, Job::Logs(_)) {
                t.stop.cancel()
            }
        }
        self.serial = serial;
        self.clear_logs();
        self.picture = None;
        self.info.clear();
        self.rows.clear();
        self.selected.clear();
        self.path = "/sdcard".into();
        self.back.clear();
        self.forward.clear();

        self.confirm = None;
        // Never submit a pending selection to a newly connected device.
        if matches!(self.install_popup, Some(InstallPopup::Options(_))) {
            self.install_popup = None;
            self.hover = None;
        }
        self.detail.clear();
        self.refresh()
    }
    fn log_task(&self) -> Option<&Task> {
        self.tasks
            .values()
            .find(|task| task.serial == self.serial && matches!(task.job, Job::Logs(_)))
    }

    fn clear_logs(&mut self) {
        self.follow.reset_view();
        self.logs.clear();
        self.visible.clear();
        self.log_scroll.reset(0);
        self.log_choices = Default::default();
        self.tag_filter.clear();
        self.package_filter.send_replace(None);
        self.open_filter = None;
    }
    fn nav(&mut self, page: usize, w: &mut Window, cx: &mut Context<Self>) {
        self.open_filter = None;
        self.hover = None;
        self.page = page;
        if page == INSTALL_LOG {
            self.selected_install = None;
        }
        self.palette = false;
        self.detail.clear();
        self.filter.clear();
        self.set(2, "", w, cx);
        self.set(8, "", w, cx);
        self.refresh();
        if page == 5 {
            self.focus.focus(w)
        }
        cx.notify()
    }
    fn refresh(&mut self) {
        self.rows.clear();
        self.selected.clear();
        if !self.online() {
            return;
        }
        match self.page {
            0 => {
                self.last_info = Instant::now();
                self.start("Overview", Job::Info)
            }
            2 => self.start("Packages", Job::Packages),
            3 => self.start("List", Job::Files(self.path.clone())),
            _ => {}
        }
    }
    fn start(&mut self, label: &str, job: Job) {
        self.enqueue(label, job);
    }

    fn enqueue(&mut self, label: &str, job: Job) -> Option<u64> {
        let host = matches!(job, Job::Scan | Job::Pair(..) | Job::Copy(_))
            || matches!(&job,Job::Run(args) if matches!(args[0].as_str(),"connect"|"disconnect"|"start-server"|"kill-server"|"version"));
        if !host && !self.online() {
            self.status = "Select a connected device".into();
            return None;
        }
        let bin = match self.settings.binary() {
            Ok(b) => b,
            Err(e) => {
                self.status = e.to_string();
                return None;
            }
        };
        let serial = if host {
            String::new()
        } else {
            self.serial.clone()
        };
        if matches!(job, Job::Scan | Job::Info | Job::Logs(_) | Job::Record(..))
            && self.tasks.values().any(|t| {
                t.serial == serial && std::mem::discriminant(&job) == std::mem::discriminant(&t.job)
            })
        {
            return None;
        }
        if matches!(job, Job::Files(_) | Job::Packages) {
            for t in self.tasks.values() {
                if matches!(t.job, Job::Files(_) | Job::Packages) {
                    t.stop.cancel()
                }
            }
        }
        self.counter += 1;
        let id = self.counter;
        if let Job::Install(path, ..) = &job {
            self.installs.begin(id, &serial, path);
            self.status = format!(
                "{} · {}",
                self.tr("Installing", "Đang cài"),
                path.file_name().unwrap_or_default().to_string_lossy()
            );
        }
        let stop = CancellationToken::new();
        let lanes = self.lanes.entry(serial.clone()).or_default().clone();
        let saved = match &job {
            Job::Pair(addr, _) => Job::Pair(addr.clone(), String::new()),
            Job::Install(path, options, tools, _) => {
                Job::Install(path.clone(), *options, tools.clone(), None)
            }
            _ => job.clone(),
        };
        self.tasks.insert(
            id,
            Task {
                label: match &job {
                    Job::Install(p, ..) => format!(
                        "Install · {}",
                        p.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    _ => label.to_owned(),
                },
                serial: serial.clone(),
                job: saved,
                stop: stop.clone(),
                start: Instant::now(),
                progress: String::new(),
            },
        );
        tokio::spawn(
            Work {
                adb: Adb { bin, serial },
                job,
                tx: self.tx.clone(),
                id,
                stop,
                lanes,
                output: self.settings.output.clone(),
            }
            .execute(),
        );
        Some(id)
    }
    fn save_installs(&mut self) {
        self.install_log_error = self.installs.save().err().map(|e| e.to_string());
    }

    fn done(&mut self, id: u64, result: anyhow::Result<Output>) {
        let Some(t) = self.tasks.remove(&id) else {
            return;
        };
        if matches!(t.job, Job::Install(..)) {
            let (state, text) = match &result {
                Ok(Output::Message(output)) => (InstallState::Success, output.clone()),
                _ if t.stop.is_cancelled() => (
                    InstallState::Cancelled,
                    self.tr("Cancelled", "Đã hủy").to_owned(),
                ),
                Err(e) => (InstallState::Failed, format!("{e:#}")),
                _ => (InstallState::Success, String::new()),
            };
            if let Some(InstallPopup::Progress(batch)) = &mut self.install_popup {
                batch.finish(id, state, &text);
            }
            self.installs.finish(id, state, t.start.elapsed(), &text);
            self.save_installs();
            if state == InstallState::Cancelled {
                self.status = format!("{} · {} · {}", t.serial, t.label, text);
            }
        }
        if t.stop.is_cancelled() && !matches!(t.job, Job::Record(..)) {
            return;
        }
        let current = t.serial == self.serial;
        let mut message = match result {
            Err(e) => {
                if matches!(t.job, Job::Scan) {
                    self.devices.clear();
                    self.switch(String::new());
                    self.status = format!("{e:#}");
                    return;
                }
                format!("Error · {e:#}")
            }
            Ok(Output::Devices(v, devices)) => {
                self.version = v.lines().nth(1).unwrap_or(&v).to_owned();
                self.devices = devices;
                let online = |serial: &str| {
                    self.devices
                        .iter()
                        .any(|d| d.serial == serial && d.state == "device")
                };
                self.tabs.retain(|t| online(&t.serial));
                self.tab = self.tab.min(self.tabs.len().saturating_sub(1));
                for t in self.tasks.values() {
                    if !t.serial.is_empty() && !online(&t.serial) {
                        t.stop.cancel()
                    }
                }
                if self.serial.is_empty() {
                    if let Some(d) = self.devices.iter().find(|d| d.state == "device") {
                        self.switch(d.serial.clone())
                    }
                } else if !self.online() {
                    self.switch(String::new());
                    self.status = "Device disconnected".into()
                }
                return;
            }
            Ok(Output::Rows(rows)) => {
                if current && matches!((&t.job, self.page), (Job::Packages, 2) | (Job::Files(_), 3))
                {
                    self.rows = rows
                }
                return;
            }
            Ok(Output::Info(info)) => {
                if current {
                    self.info = info
                }
                return;
            }
            Ok(Output::Terminal(session)) => {
                self.tabs.push(*session);
                self.tab = self.tabs.len() - 1;
                return;
            }
            Ok(Output::Picture(p)) => {
                if current {
                    self.picture = Some(p.clone())
                }
                p.display().to_string()
            }
            Ok(Output::None) => return,
            Ok(Output::Message(v)) => {
                if matches!(&t.job,Job::Package(a,_) if a=="Details") && current {
                    self.detail = v;
                    return;
                }
                if current
                    && matches!(self.page, 2 | 3)
                    && matches!(
                        t.job,
                        Job::Package(..)
                            | Job::Install(..)
                            | Job::Transfer(true, ..)
                            | Job::Run(..)
                    )
                {
                    self.refresh()
                }
                if v.is_empty() { "Done".to_string() } else { v }
            }
        };
        if message.len() > 600 {
            message = message.chars().take(600).collect()
        }
        self.status = format!("{}  {} · {}", t.serial, t.label, message.trim());
        self.history.push_front(self.status.clone());
        self.history.truncate(100);
    }
    fn log_options(&self, kind: logcat::Facet, cx: &App) -> Vec<String> {
        self.log_choices.search(
            kind,
            &self.value(10, cx),
            self.package_filter.borrow().as_deref(),
            &self.tag_filter,
        )
    }
    fn matcher(&self, cx: &App) -> impl Fn(&logcat::Record) -> bool + use<> {
        let q = self.value(2, cx);
        let pid = self.value(9, cx);
        let tags = self.tag_filter.clone();
        let level = self.filter.clone();
        let package = self.package_filter.borrow().clone();
        let r = regex::RegexBuilder::new(&if self.regex { q } else { regex::escape(&q) })
            .case_insensitive(true)
            .build();
        move |s| {
            if !s.matches_package(package.as_deref()) {
                return false;
            }
            if !r.as_ref().is_ok_and(|r| {
                r.is_match(&s.raw) || s.package.as_deref().is_some_and(|name| r.is_match(name))
            }) {
                return false;
            }
            if pid.is_empty() && level.is_empty() && tags.is_empty() {
                return true;
            }
            let entry = logcat::Entry::parse(&s.raw);
            (pid.is_empty() || entry.pid == pid)
                && (level.is_empty() || entry.level == level)
                && logcat::matches_tags(&tags, entry.tag)
        }
    }
    fn refilter(&mut self, cx: &App) {
        let test = self.matcher(cx);
        let anchor = self.log_scroll.logical_scroll_top();
        let old_top = self.visible.get(anchor.item_ix).map(|r| r.raw.clone());
        self.visible = self.logs.iter().filter(|l| test(l)).cloned().collect();
        self.log_scroll.reset(self.visible.len());
        self.follow.refilter(&self.visible);
        if self.follow.active() {
            self.scroll_to_latest();
        } else if let Some(top) = old_top.and_then(|line| {
            self.visible
                .iter()
                .position(|r| std::sync::Arc::ptr_eq(&line, &r.raw))
        }) {
            self.log_scroll.scroll_to(ListOffset {
                item_ix: top,
                offset_in_item: anchor.offset_in_item,
            });
        }
    }
    fn follow_logs(&self) {
        if self.follow.active() {
            self.scroll_to_latest();
        }
    }
    fn scroll_to_latest(&self) {
        if !self.visible.is_empty() {
            self.log_scroll.scroll_to(ListOffset {
                item_ix: self.visible.len(),
                offset_in_item: px(0.),
            });
        }
    }
    fn remeasure_logs(&self) {
        let anchor = self.log_scroll.logical_scroll_top();
        self.log_scroll.reset(self.visible.len());
        if self.follow.active() {
            self.follow_logs()
        } else {
            self.log_scroll.scroll_to(anchor)
        }
    }
    fn tick(&mut self, cx: &mut Context<Self>) {
        let mut dirty = false;
        if let Some(hover) = &mut self.hover
            && !hover.visible
            && hover.since.elapsed() >= Duration::from_secs(1)
        {
            hover.visible = true;
            dirty = true;
        }
        if self.last_scan.elapsed().as_secs() >= 2 {
            self.last_scan = Instant::now();
            if let Err(e) = self.settings.binary() {
                if !self.version.is_empty() || !self.devices.is_empty() {
                    self.version.clear();
                    self.devices.clear();
                    self.switch(String::new());
                    self.status = e.to_string();
                }
            } else {
                self.start("ADB", Job::Scan);
            }
            dirty = true
        }
        if self.page == 0 && self.online() && self.last_info.elapsed().as_secs() >= 5 {
            self.refresh()
        }
        let mut new = vec![];
        for _ in 0..32 {
            let Ok(event) = self.rx.try_recv() else { break };
            dirty = true;
            match event {
                Event::Done(id, result) => self.done(id, result),
                Event::Notice(text) => self.status = text,
                Event::Progress(id, p) => {
                    if let Some(t) = self.tasks.get_mut(&id) {
                        if matches!(t.job, Job::Install(..)) && t.progress != p {
                            self.installs.append(id, &p);
                        }
                        t.progress = p
                    }
                }
                Event::Logs(id, lines) => {
                    if self
                        .tasks
                        .get(&id)
                        .is_some_and(|t| t.serial == self.serial && !t.stop.is_cancelled())
                    {
                        new.extend(lines)
                    }
                }
            }
        }
        if !new.is_empty() {
            let test = self.matcher(cx);
            let mut removed = 0;
            for l in new {
                if test(&l) {
                    self.follow.received_line();
                    self.visible.push_back(l.clone())
                }
                self.log_choices.update(&l, true);
                self.logs.push_back(l);
                if self.logs.len() > self.settings.limit {
                    let old = self.logs.pop_front().unwrap();
                    self.log_choices.update(&old, false);
                    if test(&old) {
                        self.follow.remove_row(&old.raw);
                        self.visible.pop_front();
                        removed += 1;
                    }
                }
            }
            let old = self.log_scroll.item_count();
            let kept = old.saturating_sub(removed);
            if kept < old {
                self.log_scroll.splice(0..old - kept, 0)
            }
            if self.visible.len() > kept {
                self.log_scroll
                    .splice(kept..kept, self.visible.len() - kept)
            }
            self.follow_logs();
        }
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if t.poll() {
                dirty = true;
                if i == self.tab {
                    self.term_scroll
                        .scroll_to_item(t.lines() - 1, ScrollStrategy::Bottom)
                }
            }
        }
        if dirty {
            cx.notify()
        }
    }
}
fn main() {
    cleanup_signing_files();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let _guard = runtime.enter();
    Application::new()
        .with_assets(gpui_component_assets::Assets)
        .run(|cx| {
            gpui_component::init(cx);
            let settings = Settings::load();
            match settings.theme.as_str() {
                "Dark" => Theme::change(ThemeMode::Dark, None, cx),
                "Light" => Theme::change(ThemeMode::Light, None, cx),
                _ => {}
            }
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1180.), px(780.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("ADB Desktop".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |w, cx| {
                    let view = cx.new(|cx| Desktop::new(w, cx));
                    cx.new(|cx| Root::new(view, w, cx))
                },
            )
            .unwrap();
            cx.activate(true)
        });
}
