use std::{env, fs, path::PathBuf};

#[derive(Clone, Debug)]
pub struct FileEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
}

/// State of the in-app file browser used to load a new particle layout.
pub struct FileBrowser {
    current_dir: PathBuf,
    entries: Vec<FileEntry>,
    selected: usize,
    error: Option<String>,
}

impl FileBrowser {
    pub fn new() -> Self {
        let current_dir = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self::from_dir(current_dir)
    }

    fn from_dir(current_dir: PathBuf) -> Self {
        let mut browser = Self {
            current_dir,
            entries: Vec::new(),
            selected: 0,
            error: None,
        };
        browser.reload();
        browser
    }

    pub fn current_dir(&self) -> &PathBuf {
        &self.current_dir
    }

    pub fn entries(&self) -> &[FileEntry] {
        &self.entries
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn set_error(&mut self, message: impl Into<String>) {
        self.error = Some(message.into());
    }

    pub fn selected_entry(&self) -> Option<&FileEntry> {
        self.entries.get(self.selected)
    }

    pub fn select_previous(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub fn select_next(&mut self) {
        if self.selected + 1 < self.entries.len() {
            self.selected += 1;
        }
    }

    pub fn select_first(&mut self) {
        self.selected = 0;
    }

    pub fn select_last(&mut self) {
        self.selected = self.entries.len().saturating_sub(1);
    }

    pub fn page_up(&mut self, page: usize) {
        self.selected = self.selected.saturating_sub(page.max(1));
    }

    pub fn page_down(&mut self, page: usize) {
        if !self.entries.is_empty() {
            self.selected = (self.selected + page.max(1)).min(self.entries.len() - 1);
        }
    }

    /// Activate the selected row. Directories are entered and return `None`;
    /// regular files return their path so the caller can load them.
    pub fn activate(&mut self) -> Option<PathBuf> {
        let entry = self.selected_entry()?.clone();
        if entry.is_dir {
            self.change_dir(entry.path);
            None
        } else {
            Some(entry.path)
        }
    }

    pub fn go_up(&mut self) {
        let Some(parent) = self.current_dir.parent().map(PathBuf::from) else {
            return;
        };
        self.change_dir(parent);
    }

    fn change_dir(&mut self, path: PathBuf) {
        match fs::read_dir(&path) {
            Ok(read_dir) => {
                self.current_dir = path;
                self.selected = 0;
                self.populate(read_dir);
                // Skip the `..` row when the directory has real entries.
                if self.entries.len() > 1 && self.entries[0].name == ".." {
                    self.selected = 1;
                }
            }
            Err(error) => {
                self.error = Some(format!("Cannot open {}: {}", path.display(), error));
            }
        }
    }

    fn reload(&mut self) {
        match fs::read_dir(&self.current_dir) {
            Ok(read_dir) => {
                self.populate(read_dir);
                if self.entries.len() > 1 && self.entries[0].name == ".." {
                    self.selected = 1;
                }
            }
            Err(error) => {
                self.error = Some(format!(
                    "Cannot read {}: {}",
                    self.current_dir.display(),
                    error
                ));
            }
        }
    }

    fn populate(&mut self, read_dir: fs::ReadDir) {
        self.error = None;
        let mut dirs = Vec::new();
        let mut files = Vec::new();

        for entry in read_dir.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            let item = FileEntry {
                name,
                is_dir: path.is_dir(),
                path,
            };
            if item.is_dir {
                dirs.push(item);
            } else {
                files.push(item);
            }
        }

        dirs.sort_by_key(|entry| entry.name.to_lowercase());
        files.sort_by_key(|entry| entry.name.to_lowercase());

        let mut entries = Vec::with_capacity(dirs.len() + files.len() + 1);
        if let Some(parent) = self.current_dir.parent() {
            entries.push(FileEntry {
                name: "..".into(),
                path: parent.to_path_buf(),
                is_dir: true,
            });
        }
        entries.extend(dirs);
        entries.extend(files);
        self.entries = entries;
        if self.entries.is_empty() {
            self.selected = 0;
        } else {
            self.selected = self.selected.min(self.entries.len() - 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!(
            "afluid_browser_{}_{}_{}",
            label,
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn browses_directories_and_selects_files() {
        let root = temp_dir("root");
        fs::create_dir(root.join("sub")).unwrap();
        fs::write(root.join("a.txt"), "....\n####\n").unwrap();
        fs::write(root.join("b.rs"), "fn main() {}\n").unwrap();
        fs::write(root.join(".hidden"), "secret").unwrap();
        fs::write(root.join("sub").join("nested.txt"), "##").unwrap();

        let mut browser = FileBrowser::from_dir(root.clone());
        let names: Vec<&str> = browser
            .entries()
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(names, vec!["..", "sub", "a.txt", "b.rs"]);
        assert_eq!(browser.selected_entry().unwrap().name, "sub");

        assert!(browser.activate().is_none());
        assert_eq!(browser.current_dir(), &root.join("sub"));
        assert_eq!(browser.entries().len(), 2);
        assert_eq!(browser.selected_entry().unwrap().name, "nested.txt");

        browser.go_up();
        assert_eq!(browser.current_dir(), &root);
        browser.select_last();
        let selected = browser.activate().unwrap();
        assert_eq!(selected, root.join("b.rs"));

        fs::remove_dir_all(&root).unwrap();
    }
}
