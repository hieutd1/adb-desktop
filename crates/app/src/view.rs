use super::*;
use gpui::prelude::FluentBuilder;
use gpui_component::menu::{ContextMenuExt, PopupMenuItem};
use gpui_component::{Icon, IconName as I, input::Input};
use std::ops::Range;

#[derive(Clone, Copy)]
struct Colors {
    bg: Rgba,
    panel: Rgba,
    line: Rgba,
    text: Rgba,
    muted: Rgba,
    accent: Rgba,
    tint: Rgba,
    red: Rgba,
}
impl Colors {
    fn get(cx: &App) -> Self {
        let [bg, panel, line, text, muted, accent, tint, red] = if Theme::global(cx).is_dark() {
            [
                0x10141c, 0x191f2a, 0x2c3544, 0xeaf0f8, 0x9baec3, 0x62e3c0, 0x193b37, 0xff8994,
            ]
        } else {
            [
                0xf4f6fa, 0xffffff, 0xe1e6ee, 0x172236, 0x60718a, 0x05775f, 0xdaf5ed, 0xbc3444,
            ]
        };
        Self {
            bg: rgb(bg),
            panel: rgb(panel),
            line: rgb(line),
            text: rgb(text),
            muted: rgb(muted),
            accent: rgb(accent),
            tint: rgb(tint),
            red: rgb(red),
        }
    }
    fn card(self) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .bg(self.panel)
            .border_1()
            .border_color(self.line)
            .rounded_xl()
            .p_4()
    }
    fn caption(self, s: impl Into<SharedString>) -> Div {
        div()
            .text_color(self.muted)
            .text_size(px(12.))
            .child(s.into())
    }
    fn pill(self, active: bool) -> Div {
        div()
            .px_3()
            .py_1p5()
            .rounded_md()
            .border_1()
            .border_color(if active { self.accent } else { self.line })
            .bg(if active { self.tint } else { self.panel })
            .text_color(if active { self.accent } else { self.text })
            .cursor_pointer()
            .hover(move |s| s.bg(self.tint).text_color(self.accent))
    }
}
fn row() -> Div {
    div().flex().flex_row().items_center().gap_2()
}
fn bar() -> Div {
    row().flex_wrap().flex_shrink_0()
}
fn grow() -> Div {
    div().flex_1().min_w_0()
}
fn icon(i: I) -> Icon {
    Icon::new(i).size(px(17.))
}
struct LogDivider(usize);
impl Render for LogDivider {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

const MIN_WIDTHS: [f32; 6] = [78., 38., 38., 40., 64., 60.];
fn fit_columns(mut widths: [f32; 6], available: f32) -> [f32; 6] {
    let minimum = MIN_WIDTHS.iter().sum::<f32>();
    let desired = widths.iter().sum::<f32>();
    if desired > available - 100. && desired > minimum {
        let scale = ((available - 100. - minimum) / (desired - minimum)).clamp(0., 1.);
        for (width, min) in widths.iter_mut().zip(MIN_WIDTHS) {
            *width = min + (*width - min) * scale;
        }
    }
    widths
}

fn log_row(font: f32, fields: [&str; 7], index: Option<usize>, c: Colors, widths: [f32; 6]) -> Div {
    let light = c.bg.r > 0.5;
    let color = match fields[3] {
        "F" | "E" => c.red,
        "W" => rgb(if light { 0x995500 } else { 0xffc169 }),
        "I" => c.accent,
        "D" => rgb(if light { 0x245eb4 } else { 0x8abaff }),
        _ => c.muted,
    };
    let mut d = row()
        .w_full()
        .gap_0()
        .min_h(px(font + 15.))
        .text_size(px(font))
        .border_b_1()
        .border_color(c.line)
        .when(index.is_some_and(|i| i % 2 == 1), |d| d.bg(c.bg));
    if index.is_some() {
        d = d
            .items_start()
            .py_1()
            .line_height(px(font + 6.))
            .font_family(if cfg!(target_os = "macos") {
                "Menlo"
            } else if cfg!(windows) {
                "Consolas"
            } else {
                "monospace"
            })
    }
    for (i, value) in fields.into_iter().enumerate() {
        let mut cell = div()
            .min_w_0()
            .px_1p5()
            .text_color(if i < 3 { c.muted } else { c.text });
        if i == 6 {
            cell = cell.flex_1().whitespace_normal()
        } else {
            cell = cell
                .w(px(widths[i]))
                .flex_shrink_0()
                .truncate()
                .border_r_1()
                .border_color(c.line)
        }
        if (1..=3).contains(&i) {
            cell = cell.text_center()
        }
        if index.is_some() && matches!(i, 3 | 6) {
            cell = cell
                .text_color(color)
                .when(i == 3, |d| d.font_weight(FontWeight::BOLD))
        }
        d = d.child(cell.child(value.to_owned()));
    }
    if index.is_none() {
        let mut edge = 0.;
        for (i, width) in widths.into_iter().enumerate() {
            edge += width;
            d = d.child(
                div()
                    .id(("log-divider", i))
                    .absolute()
                    .top_0()
                    .left(px(edge - 5.))
                    .w(px(10.))
                    .h_full()
                    .cursor_col_resize()
                    .flex()
                    .justify_center()
                    .items_center()
                    .hover(move |d| d.bg(c.tint))
                    .child(div().w(px(2.)).h(px(18.)).bg(c.muted))
                    .on_drag(LogDivider(i), |item, _, _, cx| {
                        cx.new(|_| LogDivider(item.0))
                    }),
            );
        }
    }
    d
}
fn nav_icon(i: usize) -> I {
    [
        I::LayoutDashboard,
        I::Bot,
        I::GalleryVerticalEnd,
        I::Folder,
        I::PanelBottomOpen,
        I::SquareTerminal,
        I::Frame,
        I::CircleX,
        I::CircleCheck,
        I::Settings,
        I::BookOpen,
    ][i]
        .clone()
}
// Read and change the pending jobs directly. Cancelling drops their selections.
#[derive(Clone, Copy)]
struct BundleOption {
    label: &'static str,
    aab_only: bool,
    field: fn(&mut InstallOptions) -> &mut bool,
}

const BUNDLE_OPTIONS: [BundleOption; 5] = [
    BundleOption {
        label: "Local testing",
        aab_only: true,
        field: |o| &mut o.local_testing,
    },
    BundleOption {
        label: "Allow downgrade",
        aab_only: false,
        field: |o| &mut o.allow_downgrade,
    },
    BundleOption {
        label: "Allow test-only",
        aab_only: false,
        field: |o| &mut o.allow_test_only,
    },
    BundleOption {
        label: "Grant runtime permissions",
        aab_only: false,
        field: |o| &mut o.grant_runtime_permissions,
    },
    BundleOption {
        label: "Install all modules",
        aab_only: false,
        field: |o| &mut o.all_modules,
    },
];

impl BundleOption {
    fn applies(self, path: &std::path::Path) -> bool {
        path.extension().is_some_and(|ext| {
            ext.eq_ignore_ascii_case("aab") || (!self.aab_only && ext.eq_ignore_ascii_case("apks"))
        })
    }

    fn checked(self, jobs: &[Job]) -> Option<bool> {
        jobs.iter().find_map(|job| match job {
            Job::Install(path, options, ..) if self.applies(path) => {
                let mut copy = *options;
                Some(*(self.field)(&mut copy))
            }
            _ => None,
        })
    }

    fn set(self, jobs: &mut [Job], enabled: bool) {
        for job in jobs {
            if let Job::Install(path, options, ..) = job
                && self.applies(path)
            {
                *(self.field)(options) = enabled;
            }
        }
    }
}

impl Desktop {
    pub(super) fn tr(&self, en: &'static str, vi: &'static str) -> &'static str {
        if self.settings.english { en } else { vi }
    }
    fn title(&self, i: usize) -> &'static str {
        self.tr(PAGES[i], VI[i])
    }
    fn field(&self, i: usize, width: f32) -> Div {
        div().w(px(width)).child(Input::new(&self.fields[i]))
    }
    fn bundle_settings(&self, cx: &Context<Self>) -> Div {
        let c = Colors::get(cx);
        let link = |label: &'static str, url: &'static str| {
            c.caption(label)
                .id(url)
                .text_color(c.accent)
                .underline()
                .cursor_pointer()
                .on_click(move |_, _, cx| cx.open_url(url))
        };
        let mut panel = div().flex().flex_col().gap_2()
            .child("AAB / APKS")
            .child(c.caption(self.tr(
                "1. Choose the JDK home folder containing bin/java (Contents/Home on macOS). Leave it empty to use Java from PATH.",
                "1. Chọn thư mục gốc JDK chứa bin/java (Contents/Home trên macOS). Để trống để dùng Java trong PATH.")))
            .child(c.caption(self.tr(
                "2. Download bundletool-all-*.jar and select it below. Leave the keystore empty for debug signing.",
                "2. Tải bundletool-all-*.jar và chọn tệp ở mục Bundletool JAR. Để trống keystore để ký bằng khóa debug.")))
            .child(c.caption(self.tr(
                "3. Connect your device, then open Applications → Install and select the AAB or APKS file.",
                "3. Kết nối thiết bị, mở Ứng dụng → Cài đặt rồi chọn tệp AAB hoặc APKS.")))
            .child(bar().gap_4()
                .child(link(self.tr("Google’s AAB installation guide ↗", "Hướng dẫn cài AAB của Google ↗"), "https://developer.android.com/tools/bundletool"))
                .child(link(self.tr("Download bundletool on GitHub ↗", "Tải bundletool trên GitHub ↗"), "https://github.com/google/bundletool/releases")));
        type PathField = fn(&mut BundleTools) -> &mut PathBuf;
        let fields: [(&str, &PathBuf, PathField); 3] = [
            ("JAVA_HOME", &self.settings.bundle.java_home, |t| {
                &mut t.java_home
            }),
            ("Bundletool JAR", &self.settings.bundle.jar, |t| &mut t.jar),
            ("Keystore", &self.settings.bundle.keystore, |t| {
                &mut t.keystore
            }),
        ];
        for (i, (name, path, field)) in fields.into_iter().enumerate() {
            let directory = name == "JAVA_HOME";
            panel = panel.child(
                row()
                    .child(
                        c.pill(false)
                            .id(("tool", i))
                            .child(name)
                            .on_click(cx.listener(move |_, _, w, cx| {
                                let selection = cx.prompt_for_paths(PathPromptOptions {
                                    files: !directory,
                                    directories: directory,
                                    multiple: false,
                                    prompt: None,
                                });
                                cx.spawn_in(w, async move |weak, cx| {
                                    let result = selection.await;
                                    let _ = weak.update_in(cx, |desktop, w, cx| {
                                        match result {
                                            Ok(Ok(Some(mut files))) => {
                                                if let Some(path) = files.pop() {
                                                    if directory
                                                        && let Err(error) =
                                                            BundleTools::java_launcher(&path)
                                                    {
                                                        desktop.status = error.to_string();
                                                        cx.notify();
                                                        return;
                                                    }
                                                    *field(&mut desktop.settings.bundle) = path;
                                                    desktop.signing =
                                                        signing::SigningForm::new(w, cx);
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
                            })),
                    )
                    .child(grow().child(c.caption(path.display().to_string())))
                    .when(!path.as_os_str().is_empty(), |r| {
                        r.child(
                            c.pill(false)
                                .id(("reset-tool", i))
                                .child(self.tr("Clear", "Bỏ chọn"))
                                .on_click(cx.listener(move |s, _, w, cx| {
                                    field(&mut s.settings.bundle).clear();
                                    s.signing = signing::SigningForm::new(w, cx);
                                    s.save();
                                    cx.notify();
                                })),
                        )
                    }),
            );
        }
        if self.settings.bundle.keystore.as_os_str().is_empty() {
            return panel;
        }
        let form = &self.signing;
        panel = panel.child(c.caption(self.tr(
            "Passwords stay in this session. Enter the store password, select a signing alias, then enter its password.",
            "Mật khẩu chỉ dùng trong phiên này. Nhập mật khẩu kho khóa, chọn alias rồi nhập mật khẩu khóa.")))
            .child(bar()
                .child(div().w(px(155.)).child(self.tr("Store Password","Mật khẩu kho khóa")))
                .child(div().w(px(250.)).child(Input::new(&form.store).mask_toggle()))
                .child(c.pill(false).id("read-aliases").child(self.tr("Load aliases","Đọc alias"))
                    .on_click(cx.listener(|s,_,_,cx| {s.lookup_aliases(true,cx);cx.notify();})))
                .child(c.pill(false).id("clear-signing").child(self.tr("Clear passwords","Xóa mật khẩu"))
                    .on_click(cx.listener(|s,_,w,cx| {s.signing = signing::SigningForm::new(w,cx);cx.notify();}))));
        if form.loading {
            return panel.child(c.caption(self.tr("Reading keystore…", "Đang đọc kho khóa…")));
        }
        if let Some(error) = &form.error {
            return panel.child(c.caption(error.clone()).text_color(c.red));
        }
        if !form.aliases.is_empty() {
            panel =
                panel.child(
                    bar()
                        .child(
                            div()
                                .w(px(155.))
                                .child(self.tr("Key Alias", "Bí danh khóa")),
                        )
                        .children(form.aliases.iter().enumerate().map(|(i, name)| {
                            let active = form
                                .selected
                                .as_ref()
                                .is_some_and(|(alias, _)| alias == name);
                            let name = name.clone();
                            c.pill(active)
                                .id(("sign-alias", i))
                                .child(name.clone())
                                .on_click(cx.listener(move |s, _, w, cx| {
                                    s.signing.select(name.clone(), w, cx)
                                }))
                        })),
                );
        }
        if let Some((_, field)) = &form.selected {
            panel = panel.child(
                bar()
                    .child(
                        div()
                            .w(px(155.))
                            .child(self.tr("Key Password", "Mật khẩu khóa")),
                    )
                    .child(div().w(px(250.)).child(Input::new(field).mask_toggle()))
                    .child(c.caption(self.tr(
                        "Required, even if identical to Store Password.",
                        "Bắt buộc, kể cả khi trùng mật khẩu kho khóa.",
                    ))),
            );
        }
        panel
    }
    fn bundle_options(&self, jobs: &[Job], cx: &Context<Self>) -> Option<Div> {
        let c = Colors::get(cx);
        let mut options = bar();
        let mut visible = false;
        for option in BUNDLE_OPTIONS {
            let Some(checked) = option.checked(jobs) else {
                continue;
            };
            visible = true;
            let label = option.label;
            let button = c
                .pill(checked)
                .id(label)
                .flex()
                .items_center()
                .gap_1()
                .child(if checked { "☑" } else { "☐" })
                .child(self.tr(label, vi_action(label)))
                .when(option.aab_only, |d| d.child(c.caption("(AAB)")))
                .on_click(cx.listener(move |s, _, _, cx| {
                    if let Some(InstallPopup::Options(jobs)) = &mut s.install_popup {
                        option.set(jobs, !checked);
                        cx.notify();
                    }
                }));
            options = options.child(self.app_tooltip(label, button, cx));
        }
        visible.then(|| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(c.caption(self.tr(
                    "Bundletool options · AAB / APKS",
                    "Tùy chọn bundletool · AAB / APKS",
                )))
                .child(options)
        })
    }

    fn app_tooltip(
        &self,
        key: &'static str,
        button: Stateful<Div>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        if self.page != 2 {
            return button;
        }
        let (en, vi) = match key {
            "device-picker" => ("Choose a connected device.", "Chọn thiết bị đang kết nối."),
            "Refresh" => (
                "Reload packages and clear the selection.",
                "Tải lại danh sách ứng dụng và bỏ chọn tất cả.",
            ),
            "All" => ("Show all installed apps.", "Hiện tất cả ứng dụng đã cài."),
            "System apps" => ("Show only system apps.", "Chỉ hiện ứng dụng hệ thống."),
            "User" => (
                "Show only user-installed apps.",
                "Chỉ hiện ứng dụng do người dùng cài.",
            ),
            "Disabled" => ("Show only disabled apps.", "Chỉ hiện ứng dụng đã bị tắt."),
            "Install" => (
                "Choose one or more APK, XAPK, AAB or APKS files to install.",
                "Chọn một hoặc nhiều tệp APK, XAPK, AAB hoặc APKS để cài đặt.",
            ),
            "Local testing" => (
                "AAB only. Build a set for testing on-demand features and asset packs without Google Play. Existing APKS keep their build settings.",
                "Chỉ áp dụng cho AAB. Tạo bộ APK để thử tải mô-đun và tài nguyên theo yêu cầu mà không cần Google Play. Tệp APKS có sẵn giữ cấu hình lúc tạo.",
            ),
            "Allow downgrade" => (
                "Allow installation of an older version. Android may restrict downgrades to debuggable apps. Older versions may not read newer data.",
                "Cho phép cài phiên bản cũ hơn. Android có thể chỉ cho phép với bản gỡ lỗi. Bản cũ có thể không đọc được dữ liệu mới.",
            ),
            "Allow test-only" => (
                "Allow installation of apps marked android:testOnly, such as test builds from Android Studio.",
                "Cho phép cài ứng dụng có cờ android:testOnly, chẳng hạn bản thử nghiệm từ Android Studio.",
            ),
            "Grant runtime permissions" => (
                "Automatically grant eligible runtime permissions requested by the app at installation, such as camera or location. Use only for trusted apps.",
                "Tự cấp các quyền lúc chạy mà ứng dụng yêu cầu và Android cho phép, như camera hoặc vị trí. Chỉ bật với ứng dụng đáng tin cậy.",
            ),
            "Install all modules" => (
                "Install all compatible feature modules, including on-demand features, up front. This may require more storage.",
                "Cài ngay mọi mô-đun tính năng tương thích, kể cả mô-đun thường tải theo yêu cầu. Có thể cần thêm dung lượng.",
            ),
            "Details" => (
                "View package details, including version and permissions.",
                "Xem thông tin gói, phiên bản và quyền ứng dụng.",
            ),
            "Extract APK" => (
                "Save APK files to the output folder on this computer.",
                "Lưu các tệp APK vào thư mục đầu ra trên máy tính.",
            ),
            "Stop app" => (
                "Force the selected apps to stop.",
                "Buộc dừng các ứng dụng đã chọn.",
            ),
            "Enable" => (
                "Enable the selected apps for the current Android user.",
                "Bật lại ứng dụng cho người dùng Android hiện tại.",
            ),
            "Disable" => (
                "Disable apps without deleting their data.",
                "Tắt ứng dụng và giữ lại dữ liệu.",
            ),
            "Clear data" => (
                "Erase all local app data for the current Android user.",
                "Xóa toàn bộ dữ liệu cục bộ của ứng dụng cho người dùng Android hiện tại.",
            ),
            "Remove for user" => (
                "Uninstall only for the current Android user.",
                "Chỉ gỡ ứng dụng cho người dùng Android hiện tại.",
            ),
            "Uninstall all" => (
                "Uninstall the selected apps for all Android users.",
                "Gỡ các ứng dụng đã chọn cho mọi người dùng trên thiết bị.",
            ),
            "Restore" => (
                "Reinstall existing packages for the current user. Clear the selection to use the typed name.",
                "Cài lại gói còn trên thiết bị cho người dùng hiện tại. Bỏ chọn tất cả để dùng tên gói đã nhập.",
            ),
            "Sort" => (
                "Reverse the order of package names.",
                "Đảo thứ tự tên gói giữa A–Z và Z–A.",
            ),
            "Copy" => (
                "Copy package details to the clipboard.",
                "Sao chép thông tin gói vào bộ nhớ tạm.",
            ),
            "Close" => ("Return to the app list.", "Quay lại danh sách ứng dụng."),
            "Cancel" => (
                "Cancel the pending action.",
                "Hủy thao tác đang chờ xác nhận.",
            ),
            "Confirm" => (
                "Run the displayed action on the selected device.",
                "Thực hiện thao tác trên thiết bị đã chọn.",
            ),
            _ => return button,
        };
        button
            .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button.is_some()
                    || s.hover
                        .as_ref()
                        .is_some_and(|h| h.key == key && h.position == e.position)
                {
                    return;
                }
                if s.hover.as_ref().is_some_and(|h| h.visible) {
                    cx.notify();
                }
                s.hover = Some(ButtonHover {
                    key,
                    position: e.position,
                    since: Instant::now(),
                    visible: false,
                });
            }))
            .on_hover(cx.listener(move |s, over: &bool, _, cx| {
                if !*over && s.hover.as_ref().is_some_and(|h| h.key == key) {
                    s.hover = None;
                    cx.notify();
                }
            }))
            .when_some(
                self.hover.as_ref().filter(|h| h.visible && h.key == key),
                |b, h| {
                    let c = Colors::get(cx);
                    b.child(deferred(
                        anchored()
                            .position(h.position + point(px(0.), px(20.)))
                            .child(
                                div()
                                    .max_w(px(320.))
                                    .whitespace_normal()
                                    .rounded_md()
                                    .shadow_md()
                                    .bg(c.panel)
                                    .border_1()
                                    .border_color(c.line)
                                    .text_color(c.text)
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .px_3()
                                    .py_2()
                                    .child(self.tr(en, vi)),
                            ),
                    ))
                },
            )
    }
    fn button(&self, k: &'static str, cx: &Context<Self>) -> Stateful<Div> {
        let c = Colors::get(cx);
        let label = if k == "Start log" && self.log_task().is_some() {
            "Stop log"
        } else {
            k
        };
        let active = match label {
            "Auto scroll" => self.follow.active(),
            "Regex" => self.regex,
            "All" => self.filter.is_empty(),
            "System apps" => self.filter == "System",
            "English" => self.settings.english,
            "Tiếng Việt" => !self.settings.english,
            "Install" | "Pair" | "Start log" | "+ Shell" | "Screenshot" | "Upload" | "Confirm" => {
                true
            }
            _ => k == self.settings.theme || k == self.filter,
        };
        c.pill(active)
            .id(k)
            .when(
                matches!(
                    label,
                    "Stop log"
                        | "Delete"
                        | "Clear data"
                        | "Uninstall all"
                        | "Kill server"
                        | "Bootloader"
                        | "Confirm"
                ),
                |d| d.text_color(c.red),
            )
            .child(self.tr(label, vi_action(label)))
            .map(|b| self.app_tooltip(k, b, cx))
            .on_click(cx.listener(move |s, _, w, cx| s.action(k, w, cx)))
    }
    fn buttons(&self, keys: &[&'static str], cx: &Context<Self>) -> Div {
        bar().children(keys.iter().map(|k| self.button(k, cx)))
    }
    fn link(&self, i: usize, cx: &Context<Self>) -> Stateful<Div> {
        let c = Colors::get(cx);
        row()
            .id(("link", i))
            .rounded_md()
            .px_3()
            .py_2()
            .gap_3()
            .cursor_pointer()
            .hover(move |d| d.bg(c.tint))
            .when(self.page == i, |d| {
                d.bg(c.tint)
                    .text_color(c.accent)
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .child(icon(nav_icon(i)))
            .child(self.title(i))
            .on_click(cx.listener(move |s, _, w, cx| s.nav(i, w, cx)))
    }
    fn sidebar(&self, cx: &Context<Self>) -> Stateful<Div> {
        let c = Colors::get(cx);
        let mut side = div()
            .flex()
            .flex_col()
            .w(px(197.))
            .flex_shrink_0()
            .bg(c.panel)
            .border_r_1()
            .border_color(c.line)
            .p_3()
            .gap_1()
            .child(
                row()
                    .h(px(52.))
                    .px_2()
                    .child(
                        div()
                            .rounded_lg()
                            .p_2()
                            .bg(c.tint)
                            .text_color(c.accent)
                            .child(icon(I::SquareTerminal)),
                    )
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::BOLD)
                            .child("ADB Desktop"),
                    ),
            );
        for i in [0, 1, 2, INSTALL_LOG, 3, 4, 5, 6, 7, 8, 9] {
            if i == 8 {
                side = side.child(grow())
            }
            if let Some(t) = match i {
                0 => Some(self.tr("WORKSPACE", "KHÔNG GIAN")),
                2 => Some(self.tr("MANAGEMENT", "QUẢN LÝ")),
                4 => Some(self.tr("TOOLS", "CÔNG CỤ")),
                _ => None,
            } {
                side = side.child(
                    c.caption(t)
                        .px_3()
                        .mt_4()
                        .mb_1()
                        .font_weight(FontWeight::MEDIUM),
                )
            }
            side = side.child(self.link(i, cx))
        }
        div()
            .id("sidebar-scroll")
            .w(px(197.))
            .flex_shrink_0()
            .h_full()
            .bg(c.panel)
            .overflow_y_scroll()
            .child(side.min_h_full())
    }
    fn dashboard(&self, cx: &Context<Self>) -> Div {
        let c = Colors::get(cx);
        let mut content = div().flex().flex_col().gap_4();
        if !self.online() {
            let missing = self.settings.binary().is_err();
            let (title, desc, idx) = if missing {
                (
                    self.tr("Choose ADB", "Chọn ADB"),
                    self.tr(
                        "Select the platform-tools folder in Settings.",
                        "Chọn thư mục platform-tools trong Cài đặt.",
                    ),
                    9,
                )
            } else {
                (self.tr("Connect an Android device","Kết nối thiết bị Android"),self.tr("Enable USB debugging and accept the prompt on your phone, or pair over Wi-Fi.","Bật gỡ lỗi USB và xác nhận trên điện thoại, hoặc ghép đôi qua Wi-Fi."),1)
            };
            content = content.child(
                c.card()
                    .p_6()
                    .gap_4()
                    .child(
                        row()
                            .text_color(c.accent)
                            .child(icon(I::Bot))
                            .child(self.tr("GET STARTED", "BẮT ĐẦU")),
                    )
                    .child(
                        div()
                            .text_size(px(23.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(div().text_color(c.muted).child(desc))
                    .child(
                        row().child(
                            c.pill(true)
                                .id("connect-now")
                                .child(format!("{}  →", self.title(idx)))
                                .on_click(cx.listener(move |s, _, w, cx| s.nav(idx, w, cx))),
                        ),
                    ),
            );
        } else {
            let mut lines = self.info.lines().filter(|l| !l.contains("powered:"));
            content = content.child(
                row()
                    .items_start()
                    .gap_4()
                    .child(
                        c.card()
                            .flex_1()
                            .child(c.caption(self.serial.clone()))
                            .child(
                                div()
                                    .text_size(px(21.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(lines.next().unwrap_or("Android").to_owned()),
                            )
                            .children(
                                lines.map(|l| div().child(metric(l.trim(), self.settings.english))),
                            ),
                    )
                    .child(self.preview(cx)),
            )
        }
        let mut tiles = row().gap_3();
        for i in [2, 3, 4, 5, 6] {
            tiles = tiles.child(
                c.card()
                    .flex_1()
                    .id(("tile", i))
                    .cursor_pointer()
                    .hover(move |d| d.border_color(c.accent))
                    .child(div().text_color(c.accent).child(icon(nav_icon(i))))
                    .child(self.title(i))
                    .on_click(cx.listener(move |s, _, w, cx| s.nav(i, w, cx))),
            )
        }
        content
            .child(c.caption(self.tr("QUICK ACCESS", "TRUY CẬP NHANH")))
            .child(tiles)
            .child(
                c.card()
                    .child(c.caption("Android Debug Bridge"))
                    .child(self.version.clone())
                    .child(
                        c.caption(
                            self.settings
                                .binary()
                                .map(|p| p.display().to_string())
                                .unwrap_or_default(),
                        ),
                    )
                    .children(self.history.iter().take(3).cloned()),
            )
    }
    fn preview(&self, cx: &Context<Self>) -> Div {
        let c = Colors::get(cx);
        let mut d = c.card().items_center();
        if let Some(p) = &self.picture {
            d = d.child(
                img(p.clone())
                    .w(px(205.))
                    .h(px(290.))
                    .object_fit(ObjectFit::Contain),
            )
        }
        d.child(self.buttons(&["Screenshot", "Copy PNG"], cx))
    }
    fn device_list(&self, cx: &Context<Self>) -> Div {
        let c = Colors::get(cx);
        let mut d = c
            .card()
            .child(c.caption(format!("{}  ·  USB / Wi-Fi / Emulator", self.devices.len())));
        for (i, dev) in self.devices.iter().enumerate() {
            let serial = dev.serial.clone();
            d = d.child(
                row()
                    .id(("device", i))
                    .cursor_pointer()
                    .rounded_md()
                    .p_3()
                    .bg(if serial == self.serial { c.tint } else { c.bg })
                    .child(icon(I::Bot))
                    .child(dev.model.clone())
                    .child(dev.serial.clone())
                    .child(grow())
                    .child(
                        div()
                            .text_color(if dev.state == "device" {
                                c.accent
                            } else {
                                c.red
                            })
                            .child(dev.state.clone()),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if s.devices
                            .iter()
                            .any(|d| d.serial == serial && d.state == "device")
                        {
                            s.switch(serial.clone())
                        } else {
                            s.status = "Check USB authorization on Android".into()
                        }
                        cx.notify()
                    })),
            )
        }
        d.child(self.buttons(&["State", "Start server", "Kill server"], cx))
            .child(c.caption(self.tr(
                "Wireless debugging · use the pairing port first, then the connection port.",
                "Gỡ lỗi Wi-Fi · ghép đôi bằng cổng pairing, sau đó nhập cổng kết nối.",
            )))
            .child(
                bar()
                    .child(self.field(0, 205.))
                    .child(self.field(1, 138.))
                    .child(self.buttons(&["Pair", "Connect", "Disconnect"], cx)),
            )
            .children(self.settings.history.iter().enumerate().map(|(i, a)| {
                let a = a.clone();
                c.caption(a.clone())
                    .id(("addr", i))
                    .cursor_pointer()
                    .on_click(cx.listener(move |s, _, w, cx| s.set(0, &a, w, cx)))
            }))
    }
    fn table(&self, cx: &Context<Self>) -> Div {
        let c = Colors::get(cx);
        let apps = self.page == 2;
        let q = self.value(2, cx).to_lowercase();
        let mut indices: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.name.to_lowercase().contains(&q) && r.detail.contains(&self.filter))
            .map(|(i, _)| i)
            .collect();
        if self.reverse {
            indices.reverse()
        }
        let mut d = div().flex().flex_col().gap_3().flex_1().min_h_0();
        if apps {
            d = d
                .child(bar().child(self.field(2, 210.)).child(
                    self.buttons(&["All", "System apps", "User", "Disabled", "Install"], cx),
                ))
                .child(self.buttons(
                    &[
                        "Details",
                        "Extract APK",
                        "Stop app",
                        "Enable",
                        "Disable",
                        "Clear data",
                        "Remove for user",
                        "Uninstall all",
                    ],
                    cx,
                ))
                .child(
                    bar()
                        .child(self.field(3, 210.))
                        .child(self.button("Restore", cx))
                        .child(c.caption(self.tr(
                            "Drop APK, XAPK, AAB or APKS here",
                            "Thả APK, XAPK, AAB hoặc APKS vào đây",
                        ))),
                );
        } else {
            d = d
                .child(
                    bar()
                        .child(self.buttons(&["Back ←", "Next →", "Up"], cx))
                        .child(self.field(11, 255.))
                        .child(self.button("Go", cx))
                        .child(self.field(2, 150.)),
                )
                .child(self.buttons(
                    &[
                        "Internal",
                        "Download",
                        "DCIM",
                        "Pictures",
                        "Movies",
                        "Documents",
                    ],
                    cx,
                ))
                .child(
                    bar()
                        .child(
                            self.buttons(&["Upload", "Folder", "Pull", "Copy path", "Delete"], cx),
                        )
                        .child(c.caption("Conflict"))
                        .child(
                            self.button(["Skip", "Overwrite", "Rename copy"][self.conflict], cx),
                        ),
                )
                .child(
                    bar()
                        .child(self.field(4, 185.))
                        .child(self.buttons(&["New folder", "Rename"], cx))
                        .child(c.caption(self.path.clone())),
                )
        }
        let n = indices.len();
        d = d.child(
            row()
                .child(self.button("Sort", cx))
                .child(c.caption(format!(
                    "{}   ·   {} {}",
                    n,
                    self.selected.len(),
                    self.tr("selected", "đã chọn")
                ))),
        );
        if n == 0 {
            return d.child(c.card().child(c.caption(if self.online() {
                self.tr("No items", "Không có dữ liệu")
            } else {
                self.tr("Connect a device", "Hãy kết nối thiết bị")
            })));
        }
        d.child(
            uniform_list(
                "items",
                n,
                cx.processor(move |s, range: Range<usize>, _, cx| {
                    range
                        .filter_map(|i| {
                            let r = s.rows.get(indices[i])?;
                            let name = r.name.clone();
                            let selected = s.selected.contains(&name);
                            let mut line = row()
                                .w_full()
                                .h(px(39.))
                                .px_3()
                                .bg(if selected { c.tint } else { c.panel })
                                .border_b_1()
                                .border_color(c.line);
                            let n = name.clone();
                            line = line.child(
                                div()
                                    .id(("check", i))
                                    .p_1()
                                    .cursor_pointer()
                                    .text_color(c.accent)
                                    .child(if selected { "☑" } else { "☐" })
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        if !s.selected.remove(&n) {
                                            s.selected.insert(n.clone());
                                        }
                                        cx.notify()
                                    })),
                            );
                            let dir = r.dir;
                            Some(
                                line.child(icon(if dir { I::Folder } else { I::File }))
                                    .child(
                                        grow()
                                            .truncate()
                                            .id(("name", i))
                                            .cursor_pointer()
                                            .child(name.clone())
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                if dir {
                                                    s.open_dir(&name)
                                                } else {
                                                    if !s.selected.remove(&name) {
                                                        s.selected.insert(name.clone());
                                                    }
                                                }
                                                cx.notify()
                                            })),
                                    )
                                    .child(c.caption(r.detail.clone()).w(px(if apps {
                                        155.
                                    } else {
                                        310.
                                    }))),
                            )
                        })
                        .collect()
                }),
            )
            .flex_1()
            .min_h_0(),
        )
    }
    pub fn choose_log_filter(
        &mut self,
        kind: logcat::Facet,
        value: Option<String>,
        cx: &mut Context<Self>,
    ) {
        match kind {
            logcat::Facet::Package => {
                self.package_filter.send_replace(value);
                self.open_filter = None;
            }
            logcat::Facet::Tag => match value {
                None => self.tag_filter.clear(),
                Some(tag) => {
                    if !self.tag_filter.remove(&tag) {
                        self.tag_filter.insert(tag);
                    }
                }
            },
        }
        self.refilter(cx);
        cx.notify();
    }

    fn log_picker(&self, kind: logcat::Facet, cx: &Context<Self>) -> Div {
        use gpui_component::{button::Button, popover::Popover};
        let tags = kind == logcat::Facet::Tag;
        let c = Colors::get(cx);
        let (id, all, width) = if tags {
            ("tags", self.tr("All tags", "Tất cả tag"), 180.)
        } else {
            ("packages", self.tr("All packages", "Tất cả gói"), 248.)
        };
        let package = self.package_filter.borrow().clone();
        let label = if tags {
            match self.tag_filter.len() {
                0 => None,
                1 => self.tag_filter.first().cloned(),
                count => Some(format!(
                    "{count} {}",
                    self.tr("tags selected", "tag đã chọn")
                )),
            }
        } else {
            package.clone()
        };
        let active = label.is_some();
        let open = self.open_filter == Some(kind);
        let button_width = if active { width - 27. } else { width };
        let label = label.unwrap_or_else(|| all.into());
        let trigger = Button::new(id)
            .outline()
            .w(px(button_width))
            .when(active, |button| button.tooltip(label.clone()))
            .child(
                row()
                    .w(px(button_width - 28.))
                    .overflow_hidden()
                    .child(
                        grow()
                            .truncate()
                            .when(active, |d| d.text_color(c.accent))
                            .child(label),
                    )
                    .child(icon(I::ChevronDown)),
            );
        let mut menu = Popover::new(id)
            .trigger(trigger)
            .open(open)
            .track_focus(&self.fields[10].read(cx).focus_handle(cx))
            .on_open_change(cx.listener(move |s, is_open: &bool, w, cx| {
                if *is_open {
                    s.set(10, "", w, cx);
                    s.open_filter = Some(kind);
                } else if s.open_filter == Some(kind) {
                    s.open_filter = None
                }
                cx.notify()
            }));
        if open {
            let options = self.log_options(kind, cx);
            let n = options.len();
            let empty = if self.logs.is_empty() {
                self.tr("Start log to collect options", "Đọc log để lấy danh sách")
            } else {
                self.tr("No matches", "Không có kết quả")
            };
            let mut body = div()
                .flex()
                .flex_col()
                .gap_2()
                .w(px(340.))
                .child(Input::new(&self.fields[10]))
                .child(
                    row()
                        .id(("all", kind as usize))
                        .cursor_pointer()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .hover(move |d| d.bg(c.tint))
                        .child(grow().child(all))
                        .child(c.caption(format!("{n}")))
                        .on_click(
                            cx.listener(move |s, _, _, cx| s.choose_log_filter(kind, None, cx)),
                        ),
                );
            if n == 0 {
                body = body.child(c.caption(empty).p_2());
            } else {
                body = body.child(
                    uniform_list(
                        ("filter-options", kind as usize),
                        n,
                        cx.processor(move |s, range: Range<usize>, _, cx| {
                            range
                                .map(|i| {
                                    let name = options[i].clone();
                                    let selected = if tags {
                                        s.tag_filter.contains(&name)
                                    } else {
                                        package.as_ref() == Some(&name)
                                    };
                                    row()
                                        .id(("option", i))
                                        .w_full()
                                        .h(px(31.))
                                        .px_2()
                                        .rounded_md()
                                        .cursor_pointer()
                                        .when(selected, |d| d.bg(c.tint).text_color(c.accent))
                                        .hover(move |d| d.bg(c.tint))
                                        .child(
                                            div()
                                                .w(px(17.))
                                                .child(icon(if selected {
                                                    I::Check
                                                } else {
                                                    I::Plus
                                                }))
                                                .text_color(if selected {
                                                    c.accent
                                                } else {
                                                    c.muted
                                                }),
                                        )
                                        .child(grow().truncate().child(name.clone()))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.choose_log_filter(kind, Some(name.clone()), cx)
                                        }))
                                })
                                .collect()
                        }),
                    )
                    .w_full()
                    .h(px(n.min(8) as f32 * 31.)),
                );
            }
            menu = menu.child(body);
        }
        row().gap_1().child(menu).when(active, |d| {
            d.child(
                div()
                    .id(("clear-filter", kind as usize))
                    .p_1()
                    .cursor_pointer()
                    .text_color(c.muted)
                    .hover(move |d| d.text_color(c.accent))
                    .child(icon(I::Close))
                    .on_click(cx.listener(move |s, _, _, cx| s.choose_log_filter(kind, None, cx))),
            )
        })
    }
    fn log_view(&self, w: &Window, cx: &Context<Self>) -> Div {
        let widths = fit_columns(self.log_widths, f32::from(w.viewport_size().width) - 239.);
        let c = Colors::get(cx);
        let font = self.settings.font as f32;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_h_0()
            .child(
                bar()
                    .child(self.log_picker(logcat::Facet::Package, cx))
                    .child(self.buttons(
                        &[
                            "Start log",
                            "Auto scroll",
                            "Clear",
                            "Clear device",
                            "Export",
                        ],
                        cx,
                    )),
            )
            .child(
                bar()
                    .child(self.field(2, 205.))
                    .child(self.field(9, 85.))
                    .child(self.log_picker(logcat::Facet::Tag, cx))
                    .child(self.buttons(&["Regex", "All", "V", "D", "I", "W", "E", "F"], cx)),
            )
            .child(
                row()
                    .child(c.caption(format!("{} / {}", self.visible.len(), self.logs.len())))
                    .child(grow())
                    .child(c.caption(if self.follow.has_selection() {
                        self.tr(
                            "Right-click to copy · Esc to deselect",
                            "Chuột phải để sao chép · Esc để bỏ chọn",
                        )
                    } else if self.follow.browsing() {
                        self.tr(
                            "Scroll to the bottom to resume auto scroll",
                            "Cuộn xuống cuối để tiếp tục tự cuộn",
                        )
                    } else {
                        self.tr(
                            "Cmd/Ctrl + click or drag to select rows",
                            "Cmd/Ctrl + nhấp hoặc kéo để chọn nhiều dòng",
                        )
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .rounded_lg()
                    .overflow_hidden()
                    .border_1()
                    .border_color(c.line)
                    .bg(c.panel)
                    .child(
                        log_row(
                            font,
                            [
                                self.tr("Time", "Thời gian"),
                                "PID",
                                "TID",
                                self.tr("Level", "Mức"),
                                "Package",
                                "Tag",
                                self.tr("Message", "Nội dung"),
                            ],
                            None,
                            c,
                            widths,
                        )
                        .on_drag_move(cx.listener(
                            move |s, e: &DragMoveEvent<LogDivider>, _, cx| {
                                let i = e.drag(cx).0;
                                let x = f32::from(e.event.position.x - e.bounds.origin.x);
                                let mut updated = widths;
                                let max = f32::from(e.bounds.size.width)
                                    - 100.
                                    - widths.iter().sum::<f32>()
                                    + widths[i];
                                updated[i] = (x - widths[..i].iter().sum::<f32>())
                                    .clamp(MIN_WIDTHS[i], max.max(MIN_WIDTHS[i]));
                                if updated != s.log_widths {
                                    s.log_widths = updated;
                                    s.remeasure_logs();
                                    cx.notify()
                                }
                            },
                        ))
                        .h(px(35.))
                        .flex_shrink_0()
                        .bg(c.bg)
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD),
                    )
                    .when(self.visible.is_empty(), |d| {
                        d.child(div().flex().flex_1().items_center().justify_center().child(
                            c.caption(if !self.logs.is_empty() {
                                self.tr("No matching logs", "Không có dòng khớp bộ lọc")
                            } else if self.log_task().is_some() {
                                self.tr("Waiting for logs…", "Đang chờ nhật ký…")
                            } else {
                                self.tr(
                                    "Select Start log to stream device logs",
                                    "Chọn Đọc log để xem nhật ký thiết bị",
                                )
                            }),
                        ))
                    })
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|s, _, _, _| s.follow.end_drag()),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|s, _, _, _| s.follow.end_drag()),
                    )
                    .child(
                        list(
                            self.log_scroll.clone(),
                            cx.processor(move |s, i, _, cx| {
                                let Some(record) = s.visible.get(i) else {
                                    return Empty.into_any_element();
                                };
                                let e = logcat::Entry::parse(&record.raw);
                                let package = record.package.as_deref().unwrap_or("—");
                                let text = record.raw.clone();
                                let tip = SharedString::from(format!("{package} · {text}"));
                                let desktop = cx.weak_entity();
                                let row = log_row(
                                    font,
                                    [e.time, e.pid, e.tid, e.level, package, e.tag, e.message],
                                    Some(i),
                                    c,
                                    widths,
                                )
                                .id(("log", i))
                                .cursor_pointer()
                                .when(s.follow.is_selected(&text), |d| {
                                    d.bg(c.tint).border_color(c.accent)
                                })
                                .hover(move |d| d.bg(c.tint))
                                .tooltip(move |w, cx| {
                                    gpui_component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                                })
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                                        w.focus(&s.focus);
                                        if let Some(row) = s.visible.get(i) {
                                            s.follow.begin_selection(
                                                i,
                                                &row.raw,
                                                e.modifiers.platform || e.modifiers.control,
                                            );
                                            cx.notify();
                                        }
                                    }),
                                )
                                .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                                    if e.pressed_button == Some(MouseButton::Left)
                                        && s.follow.extend_selection(i, &s.visible)
                                    {
                                        cx.notify();
                                    }
                                }))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |s, _, w, cx| {
                                        w.focus(&s.focus);
                                        s.follow.context_row(&text);
                                        cx.notify();
                                    }),
                                );
                                div()
                                    .id(("log-menu", i))
                                    .child(row.context_menu(move |menu, _, cx| {
                                        let Some(entity) = desktop.upgrade() else {
                                            return menu;
                                        };
                                        let s = entity.read(cx);
                                        let lines =
                                            std::rc::Rc::new(s.follow.selected_lines(&s.visible));
                                        let mut menu = menu;
                                        for (label, messages) in [
                                            (s.tr("Copy", "Sao chép"), false),
                                            (s.tr("Copy message", "Sao chép nội dung"), true),
                                        ] {
                                            let lines = lines.clone();
                                            menu = menu.item(PopupMenuItem::new(label).on_click(
                                                move |_, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(
                                                            logcat::clipboard_text(
                                                                &lines, messages,
                                                            ),
                                                        ),
                                                    );
                                                },
                                            ));
                                        }
                                        menu
                                    }))
                                    .into_any_element()
                            }),
                        )
                        .flex_1()
                        .min_h_0()
                        .w_full(),
                    )
                    .when(
                        (self.follow.browsing() || self.follow.unread() > 0)
                            && !self.visible.is_empty(),
                        |table| {
                            table.child(
                                row()
                                    .id("jump-to-latest")
                                    .absolute()
                                    .right_4()
                                    .bottom_4()
                                    .occlude()
                                    .cursor_pointer()
                                    .rounded_full()
                                    .shadow_lg()
                                    .bg(c.accent)
                                    .text_color(c.panel)
                                    .hover(|d| d.opacity(0.9))
                                    .px_4()
                                    .py_2()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(icon(I::ArrowDown))
                                    .child({
                                        let label = self.tr("Jump to latest", "Xuống cuối");
                                        match self.follow.unread() {
                                            0 => label.to_string(),
                                            count => format!("{label} ({count})"),
                                        }
                                    })
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.follow.resume();
                                        s.scroll_to_latest();
                                        cx.notify();
                                    })),
                            )
                        },
                    ),
            )
    }
    fn terminal_view(&mut self, w: &Window, cx: &Context<Self>) -> Div {
        let font = self.settings.font as f32;
        let mut d = div()
            .flex()
            .flex_col()
            .gap_2()
            .flex_1()
            .min_h_0()
            .child(self.buttons(&["+ Shell", "Close tab", "Copy terminal", "A-", "A+"], cx));
        let c = Colors::get(cx);
        d = d.child(bar().children(self.tabs.iter().enumerate().map(|(i, t)| {
            c.pill(self.tab == i)
                .id(("tab", i))
                .child(format!(
                    "{} · {} {}",
                    i + 1,
                    t.serial,
                    if t.closed { "closed" } else { "" }
                ))
                .on_click(cx.listener(move |s, _, w, cx| {
                    s.tab = i;
                    s.focus.focus(w);
                    cx.notify()
                }))
        })));
        let Some(t) = self.tabs.get_mut(self.tab) else {
            return d.child(c.card().child("adb shell"));
        };
        let size = w.viewport_size();
        t.resize(
            f32::from(size.width) - 270.,
            f32::from(size.height) - 258.,
            font,
        );
        d.child(
            uniform_list(
                "terminal",
                t.lines(),
                cx.processor(move |s, range: Range<usize>, _, _| {
                    range
                        .filter_map(|i| {
                            let t = s.tabs.get(s.tab)?;
                            if i >= t.lines() {
                                return None;
                            }
                            let (l, styles) = t.row(i);
                            Some(
                                div()
                                    .font_family(if cfg!(target_os = "macos") {
                                        "Menlo"
                                    } else if cfg!(windows) {
                                        "Consolas"
                                    } else {
                                        "monospace"
                                    })
                                    .text_size(px(font))
                                    .h(px(font + 5.))
                                    .line_height(px(font + 5.))
                                    .whitespace_nowrap()
                                    .child(StyledText::new(l).with_highlights(styles)),
                            )
                        })
                        .collect()
                }),
            )
            .track_scroll(self.term_scroll.clone())
            .flex_1()
            .text_color(rgb(0xe1e7ef))
            .bg(rgb(0x101622))
            .rounded_lg()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, w, _| s.focus.focus(w)),
            ),
        )
    }
    fn install_overlay(&self, popup: &InstallPopup, w: &Window, cx: &Context<Self>) -> Div {
        let c = Colors::get(cx);
        let max_height = (w.viewport_size().height - px(48.)).max(px(160.));
        let mut card = c
            .card()
            .w(px(600.))
            .max_w_full()
            .max_h(max_height)
            .shadow_lg()
            .p_5()
            .gap_4();
        let mut footer = row().flex_shrink_0().justify_end();
        let dismiss = |label: &'static str, active: bool| {
            c.pill(active)
                .id("dismiss-install")
                .child(label)
                .on_click(cx.listener(|s, _, _, cx| {
                    s.hover = None;
                    s.install_popup = None;
                    cx.notify();
                }))
        };
        let heading = |label: &'static str, serial: &str| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .flex_shrink_0()
                .child(
                    div()
                        .text_size(px(19.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(label),
                )
                .child(
                    row().text_color(c.muted).child(icon(I::Bot)).child(
                        grow()
                            .truncate()
                            .text_size(px(13.))
                            .child(if serial.is_empty() {
                                self.tr("No device selected", "Chưa chọn thiết bị")
                                    .to_owned()
                            } else {
                                serial.to_owned()
                            }),
                    ),
                )
        };
        match popup {
            InstallPopup::Options(jobs) => {
                let files = div()
                    .id("install-files")
                    .min_h_0()
                    .max_h(px(168.))
                    .overflow_y_scroll()
                    .children(jobs.iter().filter_map(|job| {
                        let Job::Install(path, ..) = job else {
                            return None;
                        };
                        let file = path.file_name().unwrap_or_default().to_string_lossy();
                        Some(
                            row()
                                .py_1()
                                .child(icon(I::File))
                                .child(grow().truncate().child(status_line(&file))),
                        )
                    }));
                let body = div()
                    .id("install-settings")
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(div().bg(c.bg).rounded_md().px_3().py_2().child(files))
                            .when_some(self.bundle_options(jobs, cx), |d, opts| d.child(opts))
                            .child(c.caption(self.tr(
                                "Installed apps will be updated if compatible.",
                                "Ứng dụng đã cài sẽ được cập nhật nếu phiên bản mới tương thích.",
                            ))),
                    );
                card = card
                    .child(heading(
                        self.tr("Installation options", "Tùy chọn cài đặt"),
                        &self.serial,
                    ))
                    .child(body);
                footer = footer
                    .child(dismiss(self.tr("Cancel", "Hủy"), false))
                    .child(
                        self.app_tooltip(
                            "Confirm",
                            c.pill(true)
                                .id("confirm-install")
                                .child(self.tr("Confirm", "Xác nhận"))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.confirm_install();
                                    cx.notify();
                                })),
                            cx,
                        ),
                    );
            }
            InstallPopup::Progress(batch) => {
                let total = batch.items.len();
                let complete = batch.completed();
                let finished = complete == total;
                let successful = batch
                    .items
                    .iter()
                    .filter(|item| item.state == InstallState::Success)
                    .count();
                let failed = batch
                    .items
                    .iter()
                    .find(|item| item.state == InstallState::Failed);
                let title = if !finished {
                    self.tr("Installing apps", "Đang cài đặt")
                } else if successful == total {
                    self.tr("Installation successful", "Cài đặt thành công")
                } else if failed.is_some() && successful == 0 {
                    self.tr("Installation failed", "Cài đặt thất bại")
                } else if successful == 0 {
                    self.tr("Installation cancelled", "Đã hủy cài đặt")
                } else {
                    self.tr("Installation results", "Kết quả cài đặt")
                };
                let summary = if finished {
                    format!(
                        "{successful}/{total} {}",
                        self.tr("installed", "đã cài thành công")
                    )
                } else {
                    format!("{complete}/{total} {}", self.tr("completed", "đã xử lý"))
                };
                card = card
                    .child(heading(title, &batch.serial))
                    .child(
                        row()
                            .flex_shrink_0()
                            .when(!finished, |r| {
                                r.child(gpui_component::spinner::Spinner::new())
                            })
                            .child(
                                grow()
                                    .h(px(6.))
                                    .rounded_full()
                                    .bg(c.line)
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(complete as f32 / total.max(1) as f32))
                                            .bg(if finished && failed.is_some() {
                                                c.red
                                            } else {
                                                c.accent
                                            }),
                                    ),
                            )
                            .child(c.caption(summary)),
                    )
                    .child(
                        div()
                            .id("install-results")
                            .max_h(px(380.))
                            .min_h_0()
                            .overflow_y_scroll()
                            .children(batch.items.iter().map(|item| {
                                let task = item.id.and_then(|id| self.tasks.get(&id));
                                let (label, color) = match item.state {
                                    InstallState::Running
                                        if task.is_some_and(|t| t.progress.is_empty()) =>
                                    {
                                        (self.tr("Queued", "Đang chờ"), c.muted)
                                    }
                                    InstallState::Running => {
                                        (self.tr("Installing", "Đang cài"), c.accent)
                                    }
                                    InstallState::Success => {
                                        (self.tr("Installed", "Đã cài"), c.accent)
                                    }
                                    InstallState::Failed => (self.tr("Failed", "Thất bại"), c.red),
                                    InstallState::Cancelled => {
                                        (self.tr("Cancelled", "Đã hủy"), c.muted)
                                    }
                                };
                                let info =
                                    task.map(|t| t.progress.as_str()).unwrap_or(&item.result);
                                div()
                                    .bg(c.bg)
                                    .rounded_md()
                                    .p_3()
                                    .mb_2()
                                    .child(
                                        row()
                                            .child(
                                                grow()
                                                    .truncate()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .child(status_line(&item.file)),
                                            )
                                            .child(
                                                c.caption(label).text_color(color).flex_shrink_0(),
                                            ),
                                    )
                                    .when(!info.is_empty(), |d| {
                                        d.child(
                                            c.caption(info.to_owned())
                                                .mt_1()
                                                .whitespace_normal()
                                                .overflow_hidden(),
                                        )
                                    })
                            })),
                    );
                if finished
                    && let Some(id) = failed
                        .and_then(|i| i.id)
                        .or_else(|| batch.items.iter().find_map(|i| i.id))
                {
                    footer = footer.child(
                        c.pill(false)
                            .id("view-install-log")
                            .child(self.tr("View log", "Xem nhật ký"))
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.install_popup = None;
                                s.nav(INSTALL_LOG, w, cx);
                                s.selected_install = Some(id);
                            })),
                    );
                }
                footer = footer.child(if finished {
                    dismiss(self.tr("Close", "Đóng"), true)
                } else {
                    dismiss(self.tr("Run in background", "Chạy nền"), false)
                });
            }
        }
        Self::modal(card.child(footer))
    }

    fn error_overlay(&self, message: &str, w: &Window, cx: &Context<Self>) -> Div {
        let c = Colors::get(cx);
        Self::modal(
            c.card()
                .w(px(460.))
                .max_w_full()
                .max_h((w.viewport_size().height - px(48.)).max(px(160.)))
                .p_5()
                .gap_4()
                .shadow_lg()
                .child(
                    div()
                        .flex_shrink_0()
                        .text_color(c.red)
                        .text_size(px(19.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.tr("Error", "Lỗi")),
                )
                .child(
                    div()
                        .id("error-message")
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(message.to_owned()),
                )
                .child(
                    row().flex_shrink_0().justify_end().child(
                        c.pill(true)
                            .id("dismiss-error")
                            .child(self.tr("Close", "Đóng"))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.error_popup = None;
                                cx.notify();
                            })),
                    ),
                ),
        )
    }

    fn modal(card: Div) -> Div {
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .bg(rgba(0x05091199))
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .child(card)
    }

    fn install_log_view(&self, w: &Window, cx: &Context<Self>) -> Div {
        let c = Colors::get(cx);
        let entries = &self.installs.entries;
        let current = entries
            .iter()
            .find(|e| Some(e.id) == self.selected_install)
            .or_else(|| entries.front());
        let mut panel = div().flex().flex_col().gap_3().flex_1().min_h_0().min_w_0();
        if let Some(error) = &self.install_log_error {
            panel = panel.child(
                c.caption(format!(
                    "{} · {error}",
                    self.tr("Install log storage error", "Lỗi lưu nhật ký cài đặt")
                ))
                .text_color(c.red),
            );
        }
        let Some(current) = current else {
            return panel.child(c.card().child(c.caption(self.tr(
                "No installations yet. Install a package from Applications to see its log here.",
                "Chưa có nhật ký. Khi cài ứng dụng từ mục Ứng dụng, bạn sẽ thấy kết quả ở đây.",
            ))));
        };
        panel = panel.child(
            bar()
                .child(c.caption(format!(
                    "{} · {}",
                    entries.len(),
                    self.tr("Most recent first", "Mới nhất trước")
                )))
                .child(grow())
                .when(
                    entries.iter().any(|e| e.state != InstallState::Running),
                    |bar| {
                        bar.child(
                            c.pill(false)
                                .id("clear-install-log")
                                .child(self.tr("Clear completed", "Xóa log đã kết thúc"))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.installs.clear_completed();
                                    s.selected_install = None;
                                    s.save_installs();
                                    cx.notify();
                                })),
                        )
                    },
                ),
        );
        let wide = w.viewport_size().width >= px(875.);
        let list = div()
            .id("install-history")
            .flex_shrink_0()
            .min_h_0()
            .overflow_y_scroll()
            .when(wide, |d| d.w(px(290.)).h_full())
            .when(!wide, |d| d.w_full().h(px(155.)))
            .children(entries.iter().map(|item| {
                let id = item.id;
                let active = current.id == id;
                let (state, color) = match item.state {
                    InstallState::Running => (self.tr("Running", "Đang chạy"), c.text),
                    InstallState::Success => (self.tr("Installed", "Đã cài"), c.accent),
                    InstallState::Failed => (self.tr("Failed", "Lỗi"), c.red),
                    InstallState::Cancelled => (self.tr("Cancelled", "Đã hủy"), c.muted),
                };
                div()
                    .id(("install", id as usize))
                    .cursor_pointer()
                    .rounded_md()
                    .p_3()
                    .mb_2()
                    .bg(if active { c.tint } else { c.panel })
                    .border_1()
                    .border_color(if active { c.accent } else { c.line })
                    .hover(move |d| d.border_color(c.accent))
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(status_line(&item.file)),
                    )
                    .child(
                        row()
                            .mt_1()
                            .child(grow().truncate().child(c.caption(item.time.clone())))
                            .child(c.caption(state).text_color(color).flex_shrink_0()),
                    )
                    .child(c.caption(item.serial.clone()).truncate())
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.selected_install = Some(id);
                        cx.notify();
                    }))
            }));
        let id = current.id;
        let detail = c
            .card()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(
                row()
                    .child(grow().truncate().child(status_line(&current.file)))
                    .child(c.caption(current.elapsed.clone()).flex_shrink_0())
                    .child(
                        c.pill(false)
                            .id("copy-install-log")
                            .flex_shrink_0()
                            .child(self.tr("Copy log", "Sao chép log"))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if let Some(item) = s.installs.entries.iter().find(|e| e.id == id) {
                                    cx.write_to_clipboard(ClipboardItem::new_string(item.text()));
                                }
                            })),
                    ),
            )
            .child(
                c.caption(format!("{}   ·   {}", current.time, current.serial))
                    .truncate(),
            )
            .child(
                div()
                    .id(("install-output", id as usize))
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_scroll()
                    .rounded_md()
                    .bg(c.bg)
                    .p_3()
                    .font_family(if cfg!(windows) {
                        "Consolas"
                    } else if cfg!(target_os = "macos") {
                        "Menlo"
                    } else {
                        "monospace"
                    })
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .whitespace_normal()
                    .child(if current.output.is_empty() {
                        self.tr("Queued…", "Đang chờ…").to_owned()
                    } else {
                        current.output.clone()
                    }),
            );
        panel.child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .gap_3()
                .when(!wide, |d| d.flex_col())
                .child(list)
                .child(detail),
        )
    }

    fn content(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let c = Colors::get(cx);
        match self.page {
            0 => self.dashboard(cx),
            INSTALL_LOG => self.install_log_view(w, cx),
            1 => self.device_list(cx),
            2 | 3 => self.table(cx),
            4 => self.log_view(w, cx),
            5 => self.terminal_view(w, cx),
            6 => row().items_start().gap_4().child(self.preview(cx)).child(
                c.card()
                    .flex_1()
                    .child(c.caption("MP4   /   screenrecord"))
                    .child(
                        bar()
                            .child(self.field(5, 145.))
                            .child(self.field(6, 125.))
                            .child(self.field(7, 105.)),
                    )
                    .child(self.buttons(&["Record", "Stop recording", "Open folder"], cx))
                    .child(c.caption(self.settings.output.display().to_string()))
                    .children(
                        self.tasks
                            .values()
                            .filter(|t| matches!(t.job, Job::Record(..)))
                            .map(|t| {
                                format!(
                                    "{}   ·   {}s   {}",
                                    t.serial,
                                    t.start.elapsed().as_secs(),
                                    t.progress
                                )
                            }),
                    ),
            ),
            7 => c
                .card()
                .child(c.caption(self.tr("Device controls", "Điều khiển thiết bị")))
                .child(self.buttons(&["Power", "Home", "Back", "Recent", "Vol +", "Vol -"], cx))
                .child(c.caption(self.tr("Restart device", "Khởi động lại thiết bị")))
                .child(self.buttons(&["Reboot", "Recovery", "Bootloader"], cx)),
            8 => {
                let mut d = c
                    .card()
                    .child(c.caption(format!("{} running", self.tasks.len())));
                for (&id, t) in &self.tasks {
                    if matches!(t.job, Job::Scan | Job::Info) {
                        continue;
                    }
                    d = d.child(
                        row()
                            .child(grow().child(format!(
                                "{}   {}   {}s   {}",
                                t.serial,
                                t.label,
                                t.start.elapsed().as_secs(),
                                t.progress
                            )))
                            .child(
                                c.pill(false)
                                    .id(("cancel", id as usize))
                                    .child("Cancel")
                                    .on_click(cx.listener(move |s, _, _, _| {
                                        if let Some(t) = s.tasks.get(&id) {
                                            t.stop.cancel()
                                        }
                                    })),
                            ),
                    )
                }
                d.child(c.caption(self.tr("Recent activity", "Hoạt động gần đây")))
                    .children(self.history.iter().cloned().map(|s| div().child(s)))
            }
            _ => c
                .card()
                .child(c.caption("Android Debug Bridge"))
                .child(c.caption("platform-tools"))
                .child(
                    row()
                        .child(self.button("Choose folder", cx))
                        .child(self.settings.platform_tools.display().to_string()),
                )
                .child(c.caption(self.version.clone()))
                .child(self.bundle_settings(cx))
                .child(c.caption(self.tr("Appearance", "Giao diện")))
                .child(self.buttons(&["Dark", "Light", "Auto", "English", "Tiếng Việt"], cx))
                .child(c.caption(format!(
                    "Terminal / Logcat   ·   {} px   ·   {} lines",
                    self.settings.font, self.settings.limit
                )))
                .child(self.buttons(&["A-", "A+", "Buffer"], cx))
                .child(c.caption(self.tr("Save files", "Thư mục lưu")))
                .child(
                    row()
                        .child(self.button("Output", cx))
                        .child(self.settings.output.display().to_string()),
                ),
        }
    }
}
impl Render for Desktop {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Colors::get(cx);
        let device = self
            .devices
            .iter()
            .find(|d| d.serial == self.serial)
            .map(|d| format!("{}  {}", d.model, d.serial))
            .unwrap_or_else(|| self.tr("No device", "Chưa kết nối").into());
        let mut main = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap_4()
            .p_5()
            .child(
                row()
                    .child(
                        div()
                            .text_size(px(23.))
                            .font_weight(FontWeight::BOLD)
                            .child(self.title(self.page)),
                    )
                    .child(grow())
                    .child(
                        c.pill(self.online())
                            .id("device-picker")
                            .map(|b| self.app_tooltip("device-picker", b, cx))
                            .child(format!("{device}   ▾"))
                            .on_click(cx.listener(|s, _, w, cx| {
                                if s.confirm.is_none() {
                                    s.nav(1, w, cx)
                                }
                            })),
                    )
                    .child(self.button("Refresh", cx)),
            );
        if let Some((text, _)) = &self.confirm {
            main = main.child(
                c.card()
                    .child(
                        div()
                            .text_color(c.red)
                            .child(self.tr("Confirm action", "Xác nhận thao tác")),
                    )
                    .child(
                        div()
                            .id("question")
                            .max_h(px(310.))
                            .overflow_y_scroll()
                            .child(text.clone()),
                    )
                    .child(self.buttons(&["Cancel", "Confirm"], cx)),
            )
        } else if !self.detail.is_empty() {
            main = main.child(self.buttons(&["Copy", "Close"], cx)).child(
                div()
                    .id("details")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(self.detail.clone()),
            )
        } else if self.palette {
            let q = self.value(8, cx).to_lowercase();
            main = main.child(
                c.card().child(self.field(8, 310.)).children(
                    (0..PAGES.len())
                        .filter(|&i| {
                            PAGES[i].to_lowercase().contains(&q)
                                || VI[i].to_lowercase().contains(&q)
                        })
                        .map(|i| {
                            div()
                                .id(("result", i))
                                .p_2()
                                .cursor_pointer()
                                .hover(move |d| d.bg(c.tint))
                                .child(self.title(i))
                                .on_click(cx.listener(move |s, _, w, cx| s.nav(i, w, cx)))
                        }),
                ),
            )
        } else {
            let content = self.content(w, cx);
            if (2..=5).contains(&self.page) || self.page == INSTALL_LOG {
                main = main.child(content)
            } else {
                main = main.child(
                    div()
                        .id(("page", self.page))
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(content),
                )
            }
        }
        let modal = self.confirm.is_some();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c.bg)
            .text_color(c.text)
            .text_size(px(14.))
            .track_focus(&self.focus)
            .on_any_mouse_down(cx.listener(|s, _, _, cx| {
                if s.hover.take().is_some() {
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|s, p: &ExternalPaths, w, cx| {
                if s.confirm.is_none() && s.install_popup.is_none() && s.error_popup.is_none() {
                    s.upload(p.paths().to_vec(), w, cx);
                    cx.notify()
                }
            }))
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                s.hover = None;
                let k = &e.keystroke;
                if s.error_popup.is_some() || s.install_popup.is_some() {
                    if k.key == "escape" {
                        if s.error_popup.take().is_none() {
                            s.install_popup = None;
                        }
                        cx.notify();
                    }
                    cx.stop_propagation();
                    return;
                }
                if k.key == "escape" && (s.palette || s.confirm.is_some() || !s.detail.is_empty()) {
                    s.palette = false;
                    s.confirm = None;
                    s.detail.clear();
                    cx.notify()
                } else if k.key == "escape"
                    && s.page == 4
                    && s.open_filter.is_none()
                    && s.follow.has_selection()
                {
                    s.follow.clear_selection();
                    cx.notify();
                } else if k.key == "k"
                    && (k.modifiers.platform || k.modifiers.control)
                    && s.confirm.is_none()
                {
                    s.palette = !s.palette;
                    if s.palette {
                        s.fields[8].update(cx, |f, cx| f.focus(w, cx))
                    }
                    cx.notify()
                } else if s.page == 5 && s.focus.is_focused(w) && !s.palette {
                    if let Some(t) = s.tabs.get(s.tab) {
                        t.key(k, cx)
                    }
                }
            }))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(!modal, |d| d.child(self.sidebar(cx)))
                    .child(main),
            )
            .child(
                row()
                    .id("status-bar")
                    .w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .h(px(35.))
                    .flex_shrink_0()
                    .bg(c.panel)
                    .px_4()
                    .border_t_1()
                    .border_color(c.line)
                    .when(!modal, |bar| {
                        bar.cursor_pointer()
                            .hover(move |d| d.bg(c.tint))
                            .on_click(cx.listener(|s, _, w, cx| s.nav(INSTALL_LOG, w, cx)))
                    })
                    .child(c.caption("ADB").flex_shrink_0())
                    .child(
                        grow()
                            .h(px(18.))
                            .line_height(px(18.))
                            .truncate()
                            .text_size(px(12.))
                            .child(status_line(&self.status)),
                    )
                    .when(!modal, |bar| {
                        bar.child(
                            row()
                                .flex_shrink_0()
                                .text_color(c.accent)
                                .text_size(px(12.))
                                .child(icon(I::BookOpen))
                                .child(self.title(INSTALL_LOG)),
                        )
                    })
                    .when(w.viewport_size().width > px(620.), |bar| {
                        bar.child(
                            c.caption(format!(
                                "{} {}    ·    ⌘ / Ctrl K",
                                self.devices.len(),
                                self.tr("device(s)", "thiết bị")
                            ))
                            .flex_shrink_0(),
                        )
                    }),
            )
            .when_some(self.install_popup.as_ref(), |d, popup| {
                d.child(self.install_overlay(popup, w, cx))
            })
            .when_some(self.error_popup.as_deref(), |d, message| {
                d.child(self.error_overlay(message, w, cx))
            })
    }
}

fn status_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn metric(line: &str, en: bool) -> String {
    let Some((key, v)) = line.split_once(':') else {
        let parts = line.split_whitespace().collect::<Vec<_>>();
        if line.starts_with("/dev/") && parts.len() >= 5 {
            return format!(
                "{}    {} / {}  ({})",
                if en { "Storage" } else { "Bộ nhớ" },
                parts[2],
                parts[1],
                parts[4]
            );
        }
        return line.to_owned();
    };
    let Some(n) = v
        .split_whitespace()
        .next()
        .and_then(|s| s.parse::<f64>().ok())
    else {
        return line.to_owned();
    };
    match key {
        "level" => format!("{}    {n}%", if en { "Battery" } else { "Pin" }),
        "temperature" => format!(
            "{}    {:.1} °C",
            if en { "Temperature" } else { "Nhiệt độ" },
            n / 10.
        ),
        "MemTotal" => format!("RAM    {:.2} GiB", n / 1048576.),
        "MemAvailable" => format!(
            "{}    {:.2} GiB",
            if en {
                "Available RAM"
            } else {
                "RAM khả dụng"
            },
            n / 1048576.
        ),
        _ => line.to_owned(),
    }
}
fn vi_action(k: &'static str) -> &'static str {
    match k {
        "Refresh" => "Làm mới",
        "State" => "Trạng thái",
        "Pair" => "Ghép đôi",
        "Connect" => "Kết nối",
        "Disconnect" => "Ngắt kết nối",
        "Start server" => "Bật máy chủ",
        "Kill server" => "Dừng máy chủ",
        "Install" => "Cài đặt",
        "Local testing" => "Thử nghiệm cục bộ",
        "Allow downgrade" => "Cho hạ phiên bản",
        "Allow test-only" => "Cho cài bản test-only",
        "Grant runtime permissions" => "Tự cấp quyền lúc chạy",
        "Install all modules" => "Cài mọi mô-đun",
        "Details" => "Chi tiết",
        "Extract APK" => "Trích APK",
        "Stop app" => "Buộc dừng",
        "Enable" => "Bật",
        "Disable" => "Tắt",
        "Clear data" => "Xóa dữ liệu",
        "Remove for user" => "Gỡ cho người dùng",
        "Uninstall all" => "Gỡ toàn thiết bị",
        "Restore" => "Khôi phục",
        "All" => "Tất cả",
        "System apps" => "Hệ thống",
        "User" => "Người dùng",
        "Disabled" => "Đã tắt",
        "Sort" => "Đảo thứ tự",
        "Back ←" => "← Trước",
        "Next →" => "Sau →",
        "Up" => "Lên",
        "Go" => "Mở",
        "Internal" => "Bộ nhớ trong",
        "Upload" => "Tải lên",
        "Folder" => "Gửi thư mục",
        "Pull" => "Tải về",
        "Copy path" => "Chép đường dẫn",
        "Delete" => "Xóa",
        "New folder" => "Tạo thư mục",
        "Rename" => "Đổi tên",
        "Skip" => "Bỏ qua",
        "Overwrite" => "Ghi đè",
        "Rename copy" => "Đổi tên bản sao",
        "Start log" => "Đọc log",
        "Stop log" => "Dừng",
        "Auto scroll" => "Tự cuộn",
        "Clear" => "Xóa màn hình",
        "Clear device" => "Xóa log thiết bị",
        "Export" => "Xuất",
        "Close tab" => "Đóng tab",
        "Copy terminal" => "Chép nội dung",
        "Screenshot" => "Chụp màn hình",
        "Copy PNG" => "Chép PNG",
        "Record" => "Quay",
        "Stop recording" => "Dừng quay",
        "Open folder" => "Mở thư mục",
        "Power" => "Nguồn",
        "Home" => "Trang chính",
        "Back" => "Quay lại",
        "Recent" => "Gần đây",
        "Reboot" => "Khởi động lại",
        "Choose folder" => "Chọn thư mục",
        "Output" => "Chọn thư mục",
        "Dark" => "Tối",
        "Light" => "Sáng",
        "Auto" => "Tự động",
        "Buffer" => "Bộ đệm",
        "Cancel" => "Hủy",
        "Confirm" => "Xác nhận",
        "Copy" => "Sao chép",
        "Close" => "Đóng",
        _ => k,
    }
}
#[cfg(test)]
mod tests {
    use super::{BUNDLE_OPTIONS, BundleTools, InstallOptions, Job, metric};

    fn pending(name: &str) -> Job {
        Job::Install(
            name.into(),
            InstallOptions::default(),
            BundleTools::default().into(),
            None,
        )
    }

    #[test]
    fn confirmation_options_follow_file_type() {
        for (file, count) in [
            ("game.aAb", 5),
            ("game.APKS", 4),
            ("game.apk", 0),
            ("game.xapk", 0),
        ] {
            let jobs = [pending(file)];
            let visible: Vec<_> = BUNDLE_OPTIONS
                .iter()
                .filter(|o| o.checked(&jobs).is_some())
                .collect();
            assert_eq!(visible.len(), count);
            assert!(visible.iter().all(|o| o.checked(&jobs) == Some(false)));
            assert_eq!(
                visible.iter().any(|o| o.label == "Local testing"),
                file == "game.aAb"
            );
        }
    }

    #[test]
    fn mixed_confirmation_updates_only_matching_jobs() {
        let mut jobs = [
            "sample.apk",
            "one.apks",
            "two.aab",
            "three.xapk",
            "four.aab",
        ]
        .map(pending);
        for option in BUNDLE_OPTIONS {
            option.set(&mut jobs, true);
            assert_eq!(option.checked(&jobs), Some(true));
        }
        for (i, job) in jobs.iter().enumerate() {
            let Job::Install(_, options, ..) = job else {
                unreachable!()
            };
            assert_eq!(options.local_testing, matches!(i, 2 | 4));
            for flag in [
                options.allow_downgrade,
                options.allow_test_only,
                options.grant_runtime_permissions,
                options.all_modules,
            ] {
                assert_eq!(flag, matches!(i, 1 | 2 | 4));
            }
        }
        for option in BUNDLE_OPTIONS {
            option.set(&mut jobs, false);
            assert_eq!(option.checked(&jobs), Some(false));
        }
    }

    #[test]
    fn single_line_status_preserves_unicode_and_collapses_line_breaks() {
        let details = "lỗi".repeat(500);
        let text = format!("  adb\r\n  install\t{details}\nSuccess\r ");
        assert_eq!(
            super::status_line(&text),
            format!("adb install {details} Success")
        );
    }

    #[test]
    fn android_units() {
        assert_eq!(metric("temperature: 250", false), "Nhiệt độ    25.0 °C");
        assert_eq!(
            metric("MemAvailable: 1048576 kB", true),
            "Available RAM    1.00 GiB"
        );
        assert_eq!(metric("Android 13", false), "Android 13");
    }
}
