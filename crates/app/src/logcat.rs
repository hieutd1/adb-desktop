// Borrow fields from the original line so copy and export stay lossless.
#[derive(Debug, Default)]
pub struct Entry<'a> {
    pub time: &'a str,
    pub pid: &'a str,
    pub tid: &'a str,
    pub level: &'a str,
    pub tag: &'a str,
    pub message: &'a str,
}

impl<'a> Entry<'a> {
    pub fn parse(line: &'a str) -> Self {
        static THREADTIME: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new(r"^([0-9]{2}-[0-9]{2} +[0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]+) +([0-9]+) +([0-9]+) +([VDIWEFA]) +(.*)$").unwrap()
        });
        let Some([time, pid, tid, level, body]) = THREADTIME.captures(line).map(|c| c.extract().1)
        else {
            // Buffer markers and stack trace continuations have no threadtime fields.
            return Self {
                message: line,
                ..Self::default()
            };
        };
        let (tag, message) = body
            .split_once(": ")
            .or_else(|| body.strip_suffix(':').map(|tag| (tag, "")))
            .unwrap_or(("", body));
        Self {
            time,
            pid,
            tid,
            level,
            tag: tag.trim_end(),
            message,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Entry;
    #[test]
    fn threadtime_with_padded_tag_and_colons() {
        let e =
            Entry::parse("12-12 20:51:13.045   103  5012 W My App  :  URL: https://example.org");
        assert_eq!(
            (e.time, e.pid, e.tid, e.level, e.tag, e.message),
            (
                "12-12 20:51:13.045",
                "103",
                "5012",
                "W",
                "My App",
                " URL: https://example.org"
            )
        );
    }
    #[test]
    fn tag_with_process_suffix() {
        let e = Entry::parse("01-02 03:04:05.006  13  14 E app:remote: Lỗi");
        assert_eq!((e.tag, e.message), ("app:remote", "Lỗi"));
    }
    #[test]
    fn unstructured_lines_remain_visible() {
        for line in [
            "--------- beginning of system",
            "    at com.example.Main.run(Main.java:7)",
            "",
        ] {
            let e = Entry::parse(line);
            assert_eq!(e.message, line);
            assert_eq!(e.level, "");
        }
    }
}

use std::{collections::HashMap, sync::Arc};

#[derive(Clone)]
pub struct Record {
    pub raw: Arc<str>,
    pub package: Option<Arc<str>>,
}

// Snapshot process names on receipt. Later PID reuse must not rewrite earlier rows.
pub fn package_map(ps: &str) -> HashMap<String, Arc<str>> {
    ps.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let pid = words.next()?;
            pid.parse::<u32>().ok()?;
            let name = words.next()?.split(':').next()?;
            if !(name.contains('.') || name == "android")
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.'))
            {
                return None;
            }
            Some((pid.to_owned(), Arc::from(name)))
        })
        .collect()
}

#[cfg(test)]
mod process_tests {
    #[test]
    fn maps_app_processes_only() {
        let map = super::package_map(
            "PID ARGS\n 42 com.example.app:worker\n 43 /system/bin/service\n 44 system_server\n 45 org.example.app",
        );
        assert_eq!(map.len(), 2);
        assert_eq!(&*map["42"], "com.example.app");
        assert_eq!(&*map["45"], "org.example.app");
    }
}

impl Record {
    pub fn matches_package(&self, selected: Option<&str>) -> bool {
        selected.is_none() || self.package.as_deref() == selected
    }
}

#[test]
fn package_selection_matches_exactly_and_clears() {
    let mut row = Record {
        raw: "com.example.other".into(),
        package: Some("com.example".into()),
    };
    assert!(row.matches_package(Some("com.example")));
    assert!(!row.matches_package(Some("com.example.other")));
    assert!(row.matches_package(None));
    row.package = None;
    assert!(!row.matches_package(Some("com.example")));
    assert!(row.matches_package(None));
}

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Facet {
    Package,
    Tag,
}

/// Count each package/tag pair in the unfiltered ring buffer. Empty keys keep
/// one-sided records searchable without offering a synthetic dropdown choice.
#[derive(Default)]
pub struct Choices {
    by_package: BTreeMap<Arc<str>, BTreeMap<String, usize>>,
}

impl Choices {
    pub fn update(&mut self, row: &Record, adding: bool) {
        let tag = Entry::parse(&row.raw).tag;
        let package = row.package.as_deref().unwrap_or_default();
        if package.is_empty() && tag.is_empty() {
            return;
        }
        if adding {
            let counts = self
                .by_package
                .entry(row.package.clone().unwrap_or_default())
                .or_default();
            if let Some(count) = counts.get_mut(tag) {
                *count += 1;
            } else {
                counts.insert(tag.to_owned(), 1);
            }
        } else if let Some(counts) = self.by_package.get_mut(package) {
            if let Some(count) = counts.get_mut(tag) {
                *count -= 1;
                if *count == 0 {
                    counts.remove(tag);
                }
            }
            if counts.is_empty() {
                self.by_package.remove(package);
            }
        }
    }

    pub fn search(
        &self,
        kind: Facet,
        query: &str,
        package: Option<&str>,
        tags: &BTreeSet<String>,
    ) -> Vec<String> {
        let q = query.trim().to_lowercase();
        let matches =
            |name: &str| !name.is_empty() && (q.is_empty() || name.to_lowercase().contains(&q));
        match kind {
            Facet::Package => self
                .by_package
                .iter()
                .filter(|(name, counts)| {
                    matches(name)
                        && (tags.is_empty() || tags.iter().any(|tag| counts.contains_key(tag)))
                })
                .map(|(name, _)| name.to_string())
                .collect(),
            Facet::Tag => {
                if let Some(name) = package {
                    return self
                        .by_package
                        .get(name)
                        .into_iter()
                        .flat_map(|counts| counts.keys())
                        .filter(|tag| matches(tag))
                        .cloned()
                        .collect();
                }
                self.by_package
                    .values()
                    .flat_map(|counts| counts.keys())
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .filter(|tag| matches(tag))
                    .cloned()
                    .collect()
            }
        }
    }
}

pub fn matches_tags(tags: &BTreeSet<String>, tag: &str) -> bool {
    tags.is_empty() || tags.contains(tag)
}

#[cfg(test)]
mod choice_tests {
    use super::*;
    fn sample(tag: &str, package: Option<&str>) -> Record {
        Record {
            raw: format!("01-02 03:04:05.006  13  14 E {tag}: message").into(),
            package: package.map(Arc::from),
        }
    }
    #[test]
    fn choices_follow_retained_records() {
        let mut c = Choices::default();
        let a = sample("Network", Some("org.example.app"));
        let b = sample("UI", None);
        c.update(&a, true);
        c.update(&b, true);
        c.update(&a, true);
        c.update(
            &Record {
                raw: "--------- beginning of system".into(),
                package: None,
            },
            true,
        );
        assert_eq!(
            c.search(Facet::Tag, "", None, &BTreeSet::new()),
            ["Network", "UI"]
        );
        assert_eq!(
            c.search(Facet::Tag, "WORK", None, &BTreeSet::new()),
            ["Network"]
        );
        assert_eq!(
            c.search(Facet::Package, "EXAM", None, &BTreeSet::new()),
            ["org.example.app"]
        );
        c.update(&a, false);
        assert_eq!(
            c.search(Facet::Package, "", None, &BTreeSet::new()),
            ["org.example.app"]
        );
        c.update(&a, false);
        assert!(
            c.search(Facet::Package, "", None, &BTreeSet::new())
                .is_empty()
        );
        assert_eq!(c.search(Facet::Tag, "", None, &BTreeSet::new()), ["UI"]);
    }
    #[test]
    fn each_dropdown_filters_by_the_other_selection_only() {
        let mut c = Choices::default();
        let a = sample("Network", Some("app.alpha"));
        for row in [
            &a,
            &a,
            &sample("UI", Some("app.alpha")),
            &sample("Network", Some("app.beta")),
            &sample("Crash", Some("app.gamma")),
            &sample("Other", Some("app.delta")),
            &sample("NoPackage", None),
        ] {
            c.update(row, true);
        }
        let tags = BTreeSet::from(["Network".into(), "Crash".into()]);
        let selected = Some("app.alpha");
        assert_eq!(c.search(Facet::Tag, "", selected, &tags), ["Network", "UI"]);
        assert_eq!(c.search(Facet::Tag, "ui", selected, &tags), ["UI"]);
        assert_eq!(
            c.search(Facet::Package, "", selected, &tags),
            ["app.alpha", "app.beta", "app.gamma"]
        );
        assert_eq!(
            c.search(Facet::Package, "BE", selected, &tags),
            ["app.beta"]
        );
        assert!(
            c.search(Facet::Package, "delta", selected, &tags)
                .is_empty()
        );
        assert_eq!(
            c.search(Facet::Tag, "", None, &tags),
            ["Crash", "Network", "NoPackage", "Other", "UI"]
        );
        c.update(&a, false);
        assert_eq!(c.search(Facet::Tag, "", selected, &tags), ["Network", "UI"]);
        c.update(&a, false);
        assert_eq!(c.search(Facet::Tag, "", selected, &tags), ["UI"]);
        assert_eq!(
            c.search(Facet::Package, "", None, &tags),
            ["app.beta", "app.gamma"]
        );
        assert_eq!(
            c.search(Facet::Package, "", None, &BTreeSet::new()).len(),
            4
        );
    }
    #[test]
    fn multiple_tags_are_exact_alternatives() {
        let tags = BTreeSet::from(["UI".into(), "Network".into()]);
        assert!(matches_tags(&tags, "Network"));
        assert!(matches_tags(&tags, "UI"));
        assert!(!matches_tags(&tags, "UIThread"));
        assert!(!matches_tags(&tags, ""));
        assert!(matches_tags(&BTreeSet::new(), ""));
    }
}

/// Row selection is independent of scrolling and the manual follow preference.
pub struct LogFollow {
    enabled: bool,
    browsing: bool,
    unread: usize,
    selected: Option<Arc<str>>,
}

impl Default for LogFollow {
    fn default() -> Self {
        Self {
            enabled: true,
            browsing: false,
            unread: 0,
            selected: None,
        }
    }
}

impl LogFollow {
    pub fn active(&self) -> bool {
        self.enabled && !self.browsing
    }

    pub fn user_scrolled(&mut self, remaining_px: f32) {
        // Allow for fractional pixel rounding in wrapped rows.
        self.browsing = remaining_px > 0.5;
        if !self.browsing {
            self.resume();
        }
    }

    pub fn received_line(&mut self) {
        if !self.active() {
            self.unread = self.unread.saturating_add(1);
        }
    }

    pub fn unread(&self) -> usize {
        self.unread
    }

    pub fn browsing(&self) -> bool {
        self.browsing
    }

    pub fn reset_view(&mut self) {
        self.browsing = false;
        self.unread = 0;
        self.clear_selection();
    }

    pub fn has_selection(&self) -> bool {
        self.selected.is_some()
    }

    pub fn is_selected(&self, line: &Arc<str>) -> bool {
        // Each received line has its own allocation, shared with its visible copy.
        self.selected
            .as_ref()
            .is_some_and(|other| Arc::ptr_eq(other, line))
    }

    pub fn toggle_row(&mut self, line: &Arc<str>) {
        self.selected = (!self.is_selected(line)).then(|| line.clone());
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
    }

    pub fn resume(&mut self) {
        self.enabled = true;
        self.browsing = false;
        self.unread = 0;
    }

    pub fn toggle_auto(&mut self) {
        if self.active() {
            self.enabled = false;
        } else {
            self.resume();
        }
    }
}

#[cfg(test)]
mod follow_tests {
    use super::*;

    #[test]
    fn counts_new_rows_until_jump_bottom_or_clear() {
        let mut follow = LogFollow::default();
        follow.received_line();
        assert_eq!(follow.unread(), 0);
        follow.user_scrolled(30.);
        follow.received_line();
        follow.user_scrolled(15.);
        follow.received_line();
        assert_eq!(follow.unread(), 2);
        follow.user_scrolled(0.);
        assert_eq!(follow.unread(), 0);
        follow.toggle_auto();
        follow.received_line();
        assert_eq!(follow.unread(), 1);
        follow.resume();
        assert_eq!(follow.unread(), 0);
        follow.user_scrolled(30.);
        follow.received_line();
        follow.reset_view();
        assert_eq!(follow.unread(), 0);
    }

    #[test]
    fn browsing_holds_until_the_last_wrapped_row_is_fully_visible() {
        let mut follow = LogFollow::default();
        follow.user_scrolled(140.);
        assert!(!follow.active());
        follow.user_scrolled(1.);
        assert!(!follow.active());
        follow.user_scrolled(0.25);
        assert!(follow.active());
    }

    #[test]
    fn scrolling_to_bottom_resumes_even_with_a_selection() {
        let mut follow = LogFollow::default();
        let row: Arc<str> = "selected".into();
        follow.user_scrolled(120.);
        follow.toggle_row(&row);
        follow.toggle_row(&row);
        assert!(!follow.active());
        follow.toggle_row(&row);
        follow.user_scrolled(0.);
        assert!(follow.active());
        assert!(follow.is_selected(&row));
        follow.toggle_row(&row);
        assert!(follow.active());
    }

    #[test]
    fn explicit_resume_and_clear_release_the_scroll_hold() {
        let mut follow = LogFollow::default();
        follow.user_scrolled(20.);
        follow.toggle_auto();
        assert!(follow.active());
        follow.user_scrolled(24.);
        follow.reset_view();
        assert!(follow.active());
        follow.toggle_auto();
        follow.reset_view();
        assert!(!follow.active());
        follow.user_scrolled(0.);
        assert!(follow.active());
    }

    #[test]
    fn selecting_another_identical_line_keeps_follow_active() {
        let mut follow = LogFollow::default();
        let first: Arc<str> = "duplicate".into();
        let second: Arc<str> = "duplicate".into();
        follow.toggle_row(&first);
        assert!(follow.active());
        follow.toggle_row(&second);
        assert!(follow.active());
        assert!(!follow.is_selected(&first));
        assert!(follow.is_selected(&second.clone()));
        follow.toggle_row(&second);
        assert!(follow.active());
    }

    #[test]
    fn deselection_respects_manual_scroll_mode() {
        let mut follow = LogFollow::default();
        follow.toggle_auto();
        let row: Arc<str> = "two".into();
        follow.toggle_row(&"one".into());
        follow.toggle_row(&row);
        follow.toggle_row(&row);
        assert!(!follow.has_selection());
        assert!(!follow.active());
    }

    #[test]
    fn jump_to_latest_resumes_and_preserves_selection() {
        let mut follow = LogFollow::default();
        follow.toggle_auto();
        follow.user_scrolled(540.);
        let row: Arc<str> = "one".into();
        follow.toggle_row(&row);
        assert!(follow.browsing());
        follow.resume();
        assert!(follow.active());
        assert!(!follow.browsing());
        assert!(follow.is_selected(&row));
        follow.clear_selection();
        assert!(follow.active());
    }
}
