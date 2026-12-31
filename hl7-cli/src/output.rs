//! Writing a file named by `--output`.
//!
//! The file may be the input itself, edited in place, and so the only copy of
//! an HL7® message. Emptying it before writing would lose the message if the
//! disk filled up. So an existing file is replaced whole, or not at all
//! (spec §1).

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Write `text` to the file at `path`, creating it if there is none.
///
/// An ordinary file is replaced by renaming a complete new one over it. A
/// failure leaves the old one as it was. Anything else, such as
/// `/dev/null` or a named pipe, is written to directly.
pub(crate) fn write(path: &str, text: &str) -> io::Result<()> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => {
            // Renaming would replace even a file that may not be written to.
            // This refuses one, and changes nothing.
            OpenOptions::new().write(true).open(path)?;
            // A symbolic link stays a link: the file it names is replaced.
            replace(&fs::canonicalize(path)?, text, metadata.permissions())
        }
        _ => fs::write(path, text),
    }
}

/// Put `text` in a new file beside `path`, then rename it to `path`.
fn replace(path: &Path, text: &str, permissions: Permissions) -> io::Result<()> {
    let (temporary, file) = create_temporary(path)?;
    let result = fill(file, text, permissions).and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        // The write has failed, and that is the error to report.
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// How many names are tried for the new file before giving up.
const NAMES: u32 = 100;

/// A new, empty file beside `path`, and its name. Only its owner can open it
/// until [`fill`] gives it the permissions of the file it replaces.
///
/// A file of that name may be left from an earlier run that was killed, so
/// further names are tried.
fn create_temporary(path: &Path) -> io::Result<(PathBuf, File)> {
    let mut options = OpenOptions::new();
    // `create_new` never opens a file, or a link, that is already there.
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let process = std::process::id();
    let mut taken = io::Error::from(io::ErrorKind::AlreadyExists);
    for number in 0..NAMES {
        let name = match number {
            0 => format!(".hl7-{process}.tmp"),
            _ => format!(".hl7-{process}-{number}.tmp"),
        };
        let temporary = path.with_file_name(name);
        match options.open(&temporary) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => taken = error,
            opened => return opened.map(|file| (temporary, file)),
        }
    }
    Err(taken)
}

/// Write `text` to disk, readable by nobody who could not read the original:
/// the permissions are set while the file is still empty.
fn fill(mut file: File, text: &str, permissions: Permissions) -> io::Result<()> {
    file.set_permissions(permissions)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new, empty directory for one test.
    fn directory(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("hl7-output-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    fn names(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_file_is_created_or_replaced_and_nothing_is_left_beside_it() {
        let directory = directory("replace");
        let path = directory.join("m.hl7");
        for text in ["a longer first message", "second"] {
            write(path.to_str().unwrap(), text).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
            assert_eq!(names(&directory), ["m.hl7"]);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    /// A file left behind by an earlier run does not block a later write, and
    /// is not touched.
    #[test]
    fn a_leftover_temporary_file_does_not_block_a_write() {
        let directory = directory("leftover");
        let path = directory.join("m.hl7");
        let leftover = format!(".hl7-{}.tmp", std::process::id());
        fs::write(&path, "original").unwrap();
        fs::write(directory.join(&leftover), "existing").unwrap();
        write(path.to_str().unwrap(), "replacement").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "replacement");
        assert_eq!(
            fs::read_to_string(directory.join(&leftover)).unwrap(),
            "existing"
        );
        assert_eq!(names(&directory), [leftover.as_str(), "m.hl7"]);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_write_gives_up_when_every_temporary_name_is_taken() {
        let directory = directory("taken");
        let path = directory.join("m.hl7");
        fs::write(&path, "original").unwrap();
        let mut taken = 0;
        let error = loop {
            match create_temporary(&path) {
                Ok(_) => taken += 1,
                Err(error) => break error,
            }
            assert!(taken <= 1000, "no limit on the names tried");
        };
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert!(write(path.to_str().unwrap(), "replacement").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "original");
        assert_eq!(names(&directory).len(), taken + 1);
        fs::remove_dir_all(directory).unwrap();
    }

    /// The new file may take the place of one that only its owner can read, so
    /// nobody else can open it, even before its permissions are set.
    #[cfg(unix)]
    #[test]
    fn a_new_temporary_file_is_readable_by_its_owner_only() {
        use std::os::unix::fs::PermissionsExt;

        let directory = directory("private");
        let (_, file) = create_temporary(&directory.join("m.hl7")).unwrap();
        let mode = file.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "{mode:o}");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_failed_replacement_leaves_the_old_file_and_no_temporary_one() {
        let directory = directory("failure");
        // A file cannot be renamed over a directory, so the last step fails.
        let target = directory.join("target");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("kept"), "message").unwrap();
        let permissions = fs::metadata(target.join("kept")).unwrap().permissions();
        assert!(replace(&target, "new", permissions).is_err());
        assert_eq!(names(&directory), ["target"]);
        assert_eq!(fs::read_to_string(target.join("kept")).unwrap(), "message");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_read_only_file_is_refused() {
        let directory = directory("read-only");
        let path = directory.join("m.hl7");
        fs::write(&path, "message").unwrap();
        let writable = fs::metadata(&path).unwrap().permissions();
        let mut read_only = writable.clone();
        read_only.set_readonly(true);
        fs::set_permissions(&path, read_only).unwrap();
        // Root may write to it all the same.
        let refused = write(path.to_str().unwrap(), "new").is_err();
        let expected = if refused { "message" } else { "new" };
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
        assert_eq!(names(&directory), ["m.hl7"]);
        fs::set_permissions(&path, writable).unwrap();
        fs::remove_dir_all(directory).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn permissions_and_links_are_kept_and_devices_are_not_replaced() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let directory = directory("unix");
        let path = directory.join("m.hl7");
        let link = directory.join("link");
        fs::write(&path, "message").unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o600)).unwrap();
        symlink("m.hl7", &link).unwrap();
        write(link.to_str().unwrap(), "new").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        fs::remove_dir_all(directory).unwrap();

        write("/dev/null", "text").unwrap();
        assert!(!fs::metadata("/dev/null").unwrap().is_file());
    }
}
