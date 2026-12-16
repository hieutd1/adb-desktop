use super::*;

pub(super) enum InstallPopup {
    Options(Vec<Job>),
    Progress(InstallBatch),
}

pub(super) struct InstallBatch {
    pub serial: String,
    pub items: Vec<InstallItem>,
}

pub(super) struct InstallItem {
    pub id: Option<u64>,
    pub file: String,
    pub state: InstallState,
    pub result: String,
}

impl InstallBatch {
    pub fn completed(&self) -> usize {
        self.items
            .iter()
            .filter(|item| item.state != InstallState::Running)
            .count()
    }

    pub fn finish(&mut self, id: u64, state: InstallState, text: &str) {
        // Keep this popup independent of the size limit on persisted install history.
        if let Some(item) = self.items.iter_mut().find(|item| item.id == Some(id)) {
            item.state = state;
            item.result = text.chars().take(1200).collect();
            if text.len() > item.result.len() {
                item.result.push('…');
            }
        }
    }
}

impl Desktop {
    pub(super) fn confirm_install(&mut self) {
        if !matches!(self.install_popup, Some(InstallPopup::Options(_))) {
            return;
        }
        let Some(InstallPopup::Options(jobs)) = self.install_popup.take() else {
            return;
        };
        self.hover = None;
        let mut items = Vec::with_capacity(jobs.len());
        for job in jobs {
            let Job::Install(path, ..) = &job else {
                continue;
            };
            let file = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let id = self.enqueue("Install", job);
            let (state, result) = if id.is_some() {
                (InstallState::Running, String::new())
            } else {
                (InstallState::Failed, self.status.clone())
            };
            items.push(InstallItem {
                id,
                file,
                state,
                result,
            });
        }
        self.install_popup = Some(InstallPopup::Progress(InstallBatch {
            serial: self.serial.clone(),
            items,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::{InstallBatch, InstallItem, InstallState};

    #[test]
    fn only_current_batch_changes_and_startup_errors_count_as_complete() {
        let mut batch = InstallBatch {
            serial: "phone".into(),
            items: [Some(23), Some(24), None]
                .map(|id| InstallItem {
                    id,
                    file: "same.apk".into(),
                    state: if id.is_some() {
                        InstallState::Running
                    } else {
                        InstallState::Failed
                    },
                    result: String::new(),
                })
                .into(),
        };
        batch.finish(22, InstallState::Failed, "earlier job");
        assert_eq!(batch.completed(), 1);
        batch.finish(24, InstallState::Success, "Success");
        assert_eq!(batch.completed(), 2);
        assert_eq!(batch.items[0].state, InstallState::Running);
        batch.finish(23, InstallState::Cancelled, "Cancelled");
        assert_eq!(batch.completed(), 3);
        assert_eq!(batch.items[1].result, "Success");
        assert_eq!(batch.items[0].result, "Cancelled");
    }
}
