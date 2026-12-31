use crate::reminders::RemindersStore;
use crate::settings::{SCHEMA_VERSION, Settings};
use crate::stats::StatsStore;
use serde::{Deserialize, Serialize};
use serde::de::DeserializeOwned;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub struct LoadedValue<T> {
    pub value: T,
    pub read_only: bool,
    pub warning: Option<String>,
}

pub struct Storage {
    dir: PathBuf,
}

impl Storage {
    pub fn default_dir() -> PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("EyePause")
    }

    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn webview_dir(&self) -> PathBuf {
        self.dir.join("webview")
    }

    fn settings_path(&self) -> PathBuf {
        self.dir.join("settings.json")
    }

    fn stats_path(&self) -> PathBuf {
        self.dir.join("stats.json")
    }

    fn reminders_path(&self) -> PathBuf {
        self.dir.join("reminders.json")
    }

    pub fn load_settings(&self) -> LoadedValue<Settings> {
        let mut loaded: LoadedValue<Settings> = load_versioned(&self.settings_path());
        loaded.value = loaded.value.sanitized();
        loaded
    }

    pub fn save_settings(&self, settings: &Settings) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        atomic_write_json(&self.settings_path(), settings)
    }

    pub fn load_stats(&self) -> LoadedValue<StatsStore> {
        load_versioned(&self.stats_path())
    }

    pub fn save_stats(&self, stats: &StatsStore) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        atomic_write_json(&self.stats_path(), stats)
    }

    pub fn load_reminders(&self) -> LoadedValue<RemindersStore> {
        load_versioned(&self.reminders_path())
    }

    pub fn save_reminders(&self, reminders: &RemindersStore) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        atomic_write_json(&self.reminders_path(), reminders)
    }

    /// Epoch-safe stats wipe: writes an empty store and removes the backup copy
    /// so deleted history cannot resurrect on restart.
    pub fn clear_stats(&self, empty: &StatsStore) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let path = self.stats_path();
        check_existing_schemas(&path)?;
        let bak = backup_path(&path);
        let tmp = tmp_path(&path);

        let bytes = serde_json::to_vec_pretty(empty).map_err(io::Error::other)?;
        write_and_sync(&tmp, &bytes)?;
        replace_file(&tmp, &path)?;
        if bak.exists() {
            fs::remove_file(&bak)?;
        }
        Ok(())
    }
}

fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".bak");
    path.with_file_name(name)
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

fn corrupt_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".corrupt");
    path.with_file_name(name)
}

fn load_versioned<T>(path: &Path) -> LoadedValue<T>
where
    T: DeserializeOwned + Default,
{
    if let Err(err) = check_existing_schemas(path) {
        return LoadedValue {
            value: T::default(),
            read_only: true,
            warning: Some(err.to_string()),
        };
    }

    if !path.exists() {
        let bak = backup_path(path);
        if bak.exists()
            && let Ok(val) = read_json::<T>(&bak)
        {
            return LoadedValue {
                value: val,
                read_only: false,
                warning: Some("Đã khôi phục dữ liệu từ bản sao lưu.".to_owned()),
            };
        }
        return LoadedValue {
            value: T::default(),
            read_only: false,
            warning: None,
        };
    }

    match read_json::<T>(path) {
        Ok(val) => LoadedValue {
            value: val,
            read_only: false,
            warning: None,
        },
        Err(_) => {
            let _ = fs::copy(path, corrupt_path(path));
            let bak = backup_path(path);
            if bak.exists()
                && let Ok(val) = read_json::<T>(&bak)
            {
                return LoadedValue {
                    value: val,
                    read_only: false,
                    warning: Some(
                        "Tệp dữ liệu bị lỗi, đã khôi phục từ bản sao lưu và giữ bản .corrupt."
                            .to_owned(),
                    ),
                };
            }
            LoadedValue {
                value: T::default(),
                read_only: false,
                warning: Some(
                    "Tệp dữ liệu bị lỗi, đã dùng giá trị mặc định và giữ bản .corrupt.".to_owned(),
                ),
            }
        }
    }
}

#[derive(Deserialize)]
struct SchemaHeader {
    schema_version: u64,
}

fn check_existing_schemas(path: &Path) -> io::Result<()> {
    for file in [path.to_path_buf(), backup_path(path)] {
        let bytes = match fs::read(&file) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
            Err(err) => return Err(err),
        };
        // Read the version independently so a new payload can use a different schema.
        if let Ok(header) = serde_json::from_slice::<SchemaHeader>(&bytes)
            && header.schema_version > u64::from(SCHEMA_VERSION)
        {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!(
                    "Tệp {} có phiên bản mới hơn ({} > {SCHEMA_VERSION}). Dữ liệu được giữ nguyên.",
                    file.file_name().unwrap_or_default().to_string_lossy(),
                    header.schema_version
                ),
            ));
        }
    }
    Ok(())
}

fn read_json<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    let content = fs::read(path)?;
    serde_json::from_slice(&content).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    check_existing_schemas(path)?;
    let bytes = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    let tmp = tmp_path(path);
    let bak = backup_path(path);

    write_and_sync(&tmp, &bytes)?;
    if path.exists() {
        let _ = fs::copy(path, &bak);
    }
    replace_file(&tmp, path)
}

fn write_and_sync(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn replace_file(tmp: &Path, dest: &Path) -> io::Result<()> {
    match fs::rename(tmp, dest) {
        Ok(()) => Ok(()),
        Err(first_err) => {
            // On Windows, rename fails if dest already exists.
            if dest.exists() {
                fs::remove_file(dest)?;
                fs::rename(tmp, dest)
            } else {
                Err(first_err)
            }
        }
    }
}
