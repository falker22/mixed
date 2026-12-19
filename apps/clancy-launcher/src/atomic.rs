//! Writing a file so a crash or reboot in the middle cannot leave half
//! of it new and half of it old.
//!
//! The bytes go to a temporary file in the same directory, are flushed
//! to disk, and are renamed over the target. The rename is the one
//! visible step: a reader sees the old file or the new one, never a
//! torn one. Progress files (map, achievements, settings) go through
//! here; a torn progress file reads back as "the map forgot", which is
//! the class of bug that already cost trust once.

use std::io::Write;
use std::path::Path;

/// Write `bytes` to `path` atomically (see the module docs). The parent
/// directory must exist; callers create it, as they did for `fs::write`.
pub fn write_atomic(path: &Path, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    let mut tmp_name = path
        .file_name()
        .map_or_else(|| "file".into(), |n| n.to_os_string());
    tmp_name.push(format!(".tmp-{}", std::process::id()));
    let tmp = path.with_file_name(tmp_name);
    let written = (|| {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(bytes.as_ref())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::write_atomic;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("mixed-atomic-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_new_file_and_a_replacement_both_land_whole() {
        let dir = scratch("land");
        let path = dir.join("pegos.txt");
        write_atomic(&path, "a\r\nb").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a\r\nb");
        write_atomic(&path, "c").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "c");
        // No temporary left behind.
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        assert_eq!(left.len(), 1, "{left:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_write_keeps_the_old_file_and_no_temporary() {
        let dir = scratch("fail");
        let path = dir.join("missing").join("pegos.txt");
        assert!(write_atomic(&path, "x").is_err(), "parent does not exist");
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        assert!(left.is_empty(), "{left:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
