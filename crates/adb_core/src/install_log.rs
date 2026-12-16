use super::*;
use chrono::Local;
use std::collections::VecDeque;

const HISTORY_LIMIT: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstallState {
    Running,
    Success,
    Failed,
    Cancelled,
}

#[derive(Serialize, Deserialize)]
pub struct InstallEntry {
    pub id: u64,
    pub time: String,
    pub serial: String,
    pub file: String,
    pub state: InstallState,
    pub elapsed: String,
    pub output: String,
}

impl InstallEntry {
    pub fn text(&self) -> String {
        format!(
            "{} · {} · {} · {:?} {}\n{}",
            self.time, self.serial, self.file, self.state, self.elapsed, self.output
        )
    }
}

#[derive(Default)]
pub struct InstallLog {
    pub entries: VecDeque<InstallEntry>,
}

impl InstallLog {
    fn path() -> Result<PathBuf> {
        Ok(ProjectDirs::from("dev", "adb", "ADB Desktop")
            .context("Missing app data directory")?
            .data_local_dir()
            .join("install-log.json"))
    }

    pub fn load() -> Result<Self> {
        Self::load_from(&Self::path()?)
    }

    fn load_from(path: &Path) -> Result<Self> {
        let data = match fs::read(path) {
            Ok(data) => data,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        Ok(Self {
            entries: serde_json::from_slice(&data)?,
        })
    }

    pub fn save(&self) -> Result<()> {
        self.save_to(&Self::path()?)
    }

    fn save_to(&self, path: &Path) -> Result<()> {
        let parent = path.parent().context("Missing install log directory")?;
        fs::create_dir_all(parent)?;
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        let completed = self
            .entries
            .iter()
            .filter(|e| e.state != InstallState::Running)
            .collect::<Vec<_>>();
        use std::io::Write;
        let mut writer = std::io::BufWriter::new(&mut temp);
        serde_json::to_writer(&mut writer, &completed)?;
        writer.flush()?;
        drop(writer);
        temp.persist(path)?;
        Ok(())
    }

    pub fn begin(&mut self, id: u64, serial: &str, path: &Path) {
        self.entries.push_front(InstallEntry {
            id,
            time: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            serial: serial.to_owned(),
            file: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            state: InstallState::Running,
            elapsed: String::new(),
            output: String::new(),
        });
    }

    pub fn append(&mut self, id: u64, message: &str) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            if !entry.output.is_empty() {
                entry.output.push('\n');
            }
            entry.output.push_str(message.trim_end());
        }
    }

    pub fn finish(&mut self, id: u64, state: InstallState, elapsed: Duration, message: &str) {
        self.append(id, message);
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.elapsed = format!("{:.2}s", elapsed.as_secs_f32());
            entry.state = state;
        }
        let mut completed = 0;
        self.entries.retain(|entry| {
            if entry.state == InstallState::Running {
                return true;
            }
            completed += 1;
            completed <= HISTORY_LIMIT
        });
    }

    pub fn clear_completed(&mut self) {
        self.entries.retain(|e| e.state == InstallState::Running);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_output_survives_restart_and_active_installs_are_not_saved() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("log.json");
        let mut log = InstallLog::default();
        log.begin(1, "phone", Path::new("test.apk"));
        log.begin(2, "tablet", Path::new("other.aab"));
        log.append(1, "adb install -r test.apk");
        let error = format!("{}\nsecond line", "lỗi".repeat(900));
        log.finish(1, InstallState::Failed, Duration::from_secs(1), &error);
        log.save_to(&file)?;
        let loaded = InstallLog::load_from(&file)?;
        assert_eq!(loaded.entries.len(), 1);
        let item = &loaded.entries[0];
        assert_eq!(item.serial, "phone");
        assert_eq!(item.state, InstallState::Failed);
        assert_eq!(item.output, format!("adb install -r test.apk\n{error}"));
        log.clear_completed();
        assert_eq!(log.entries[0].id, 2);
        log.save_to(&file)?;
        assert!(InstallLog::load_from(&file)?.entries.is_empty());
        Ok(())
    }

    #[test]
    fn keeps_running_jobs_when_history_is_full() {
        let mut log = InstallLog::default();
        log.begin(0, "d", Path::new("active.apk"));
        for id in 1..=105 {
            log.begin(id, "d", Path::new("batch.apk"));
            log.finish(id, InstallState::Success, Duration::ZERO, "Success");
        }
        assert_eq!(log.entries.len(), 101);
        assert_eq!(log.entries.back().unwrap().id, 0);
        assert_eq!(log.entries.front().unwrap().id, 105);
    }
}
