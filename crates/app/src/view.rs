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
    ][i]
        .clone()
}
impl Desktop {
    fn tr(&self, en: &'static str, vi: &'static str) -> &'static str {
        if self.settings.english { en } else { vi }
    }
    fn title(&self, i: usize) -> &'static str {
        self.tr(PAGES[i], VI[i])
    }
    fn field(&self, i: usize, width: f32) -> Div {
        div().w(px(width)).child(Input::new(&self.fields[i]))
    }
    fn button(&self, k: &'static str, cx: &Context<Self>) -> Stateful<Div> {
        let c = Colors::get(cx);
        let label = if k == "Start log" && self.log_task().is_some() {
            "Stop log"
        } else {
            k
        };
        let active = match label {
            "Replace" => self.replace,
            "Auto scroll" => self.follow.active(),
            "Regex" => self.regex,
            "All" => self.filter.is_empty(),
            "System apps" => self.filter == "System",
            "English" => self.settings.english,
            "Tiếng Việt" => !self.settings.english,
            "Install APK" | "Pair" | "Start log" | "+ Shell" | "Screenshot" | "Upload"
            | "Confirm" => true,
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
            .child(if self.settings.english {
                label
            } else {
                vi_action(label)
            })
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
    fn sidebar(&self, cx: &Context<Self>) -> Div {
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
        for i in 0..10 {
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
        side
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
                .child(bar().child(self.field(2, 210.)).child(self.buttons(
                    &[
                        "All",
                        "System apps",
                        "User",
                        "Disabled",
                        "Install APK",
                        "Replace",
                    ],
                    cx,
                )))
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
                        .child(c.caption(self.tr("Drop APK files here", "Thả tệp APK vào đây"))),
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
    fn content(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let c = Colors::get(cx);
        match self.page {
            0 => self.dashboard(cx),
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
                    (0..10)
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
            if (2..=5).contains(&self.page) {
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
            .on_drop(cx.listener(|s, p: &ExternalPaths, _, cx| {
                if s.confirm.is_none() {
                    s.upload(p.paths().to_vec());
                    cx.notify()
                }
            }))
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                let k = &e.keystroke;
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
                    .h(px(35.))
                    .flex_shrink_0()
                    .bg(c.panel)
                    .px_4()
                    .border_t_1()
                    .border_color(c.line)
                    .child(c.caption("ADB"))
                    .child(
                        grow()
                            .truncate()
                            .text_size(px(12.))
                            .child(self.status.clone()),
                    )
                    .child(c.caption(format!(
                        "{} {}    ·    ⌘ / Ctrl K",
                        self.devices.len(),
                        self.tr("device(s)", "thiết bị")
                    ))),
            )
    }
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
        "Install APK" => "Cài APK",
        "Replace" => "Cài đè",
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
    use super::metric;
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
