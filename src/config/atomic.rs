use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(crate) fn atomic_write(path: &Path, contents: &[u8]) -> anyhow::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .ok_or_else(|| anyhow::anyhow!("configuration path has no file name"))?;
    let mut temp_path = None;
    let mut file = None;
    for _ in 0..100 {
        let id = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(
            ".{}.{}.{}.tmp",
            name.to_string_lossy(),
            std::process::id(),
            id
        ));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&candidate) {
            Ok(created) => {
                temp_path = Some(candidate);
                file = Some(created);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    let temp_path = temp_path
        .ok_or_else(|| anyhow::anyhow!("could not allocate unique temporary config file"))?;
    let result = (|| -> anyhow::Result<()> {
        let mut file = file.expect("temporary file created with path");
        file.write_all(contents)?;
        file.flush()?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp_path, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    result
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::config::test_support::sandbox;

    #[test]
    fn atomic_write_failure_keeps_target_directory_and_cleans_temp() {
        let dir = sandbox();
        let path = dir.join("config.toml");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("sentinel"), "preserve").unwrap();
        assert!(atomic_write(&path, b"replacement").is_err());
        assert_eq!(
            fs::read_to_string(path.join("sentinel")).unwrap(),
            "preserve"
        );
        assert_eq!(
            fs::read_dir(&dir).unwrap().count(),
            1,
            "failed rename must remove its temporary file"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn atomic_write_replaces_existing_file() {
        let dir = sandbox();
        let path = dir.join("config.toml");
        fs::write(&path, "before").unwrap();
        atomic_write(&path, b"after").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"after");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
