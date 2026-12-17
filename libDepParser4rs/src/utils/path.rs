//! Semantic helpers for paths, files and directories.
//!
//! Every filesystem access in the crate goes through this module, so the
//! differences between Windows and Unix are handled in exactly one place
//! instead of being spread across the call sites.
//!
//! The libraries used here cover the platform specifics:
//!
//! * [`dunce`] resolves a path to an absolute one *without* the Windows
//!   verbatim prefix (`\\?\C:\...`). `std::fs::canonicalize` returns that
//!   prefix on Windows, which is unreadable in log messages and rejected by
//!   some Windows APIs.
//! * [`path_clean`] removes `.` and `..` segments lexically, using the
//!   separator of the current platform.
//! * [`pathdiff`] turns an absolute path into one relative to the working
//!   directory, which makes log messages far easier to read.
//! * [`sanitize_filename`] produces a file name that is valid on every
//!   supported platform.
//!
//! [`dunce`]: https://docs.rs/dunce
//! [`path_clean`]: https://docs.rs/path-clean
//! [`pathdiff`]: https://docs.rs/pathdiff
//! [`sanitize_filename`]: https://docs.rs/sanitize-filename

use crate::utils::DepsUtilsError;
use crate::utils::text::report_file_name;

use dunce::canonicalize;
use path_clean::PathClean;
use pathdiff::diff_paths;
use sanitize_filename::sanitize;

use std::path::{Path, PathBuf};

/// Resolves a directory to an absolute path that is safe to display and to
/// hand to other programs.
pub fn resolve_directory(path: &Path) -> Result<PathBuf, DepsUtilsError> {
    // `clean` removes "." and ".." segments without touching the file system.
    let cleaned = path.clean();
    canonicalize(&cleaned).map_err(|err| {
        DepsUtilsError::InvalidOperation(format!(
            "cannot resolve the directory '{}': {}",
            path.display(),
            err
        ))
    })
}

/// Resolves a file to an absolute path that is safe to display and to hand to
/// other programs.
pub fn resolve_file(path: &Path) -> Result<PathBuf, DepsUtilsError> {
    canonicalize(path).map_err(|err| {
        DepsUtilsError::InvalidOperation(format!(
            "cannot resolve the file '{}': {}",
            path.display(),
            err
        ))
    })
}

/// The final component of a path — the name of the project a report is about.
pub fn project_name_of(path: &Path) -> Result<String, DepsUtilsError> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.to_string())
        .ok_or_else(|| {
            DepsUtilsError::InvalidOperation(format!(
                "cannot determine the project name from '{}': the path has no usable file name",
                path.display()
            ))
        })
}

/// Makes a name safe to use as a single file-name component.
///
/// Windows forbids `<>:"/\|?*` in file names and reserves a handful of names
/// such as `CON` and `NUL`; other systems are more permissive. The same
/// sanitising is applied everywhere so that a report can be written on any
/// platform.
pub fn safe_file_component(name: &str) -> String {
    let cleaned = sanitize(name);
    if cleaned.is_empty() {
        "unnamed".to_string()
    } else {
        cleaned
    }
}

/// Renders a path for a log message.
///
/// A path relative to the working directory is preferred because it is much
/// easier to relate to the command that was run; the absolute path is used
/// when no relative path exists.
pub fn display(path: &Path) -> String {
    let cwd = std::env::current_dir().unwrap_or_default();
    match diff_paths(path, &cwd) {
        Some(relative) if !relative.as_os_str().is_empty() => relative.display().to_string(),
        _ => path.display().to_string(),
    }
}

/// Creates a directory (and its parents) if it does not exist yet, and
/// returns its resolved path.
pub fn ensure_directory(path: &Path) -> Result<PathBuf, DepsUtilsError> {
    std::fs::create_dir_all(path).map_err(|err| {
        DepsUtilsError::InvalidOperation(format!(
            "cannot create the directory '{}': {}",
            path.display(),
            err
        ))
    })?;
    resolve_directory(path)
}

/// The path of the report for a project, without a file extension.
///
/// The report is written into the output directory itself; the directory
/// component is part of the result, so the report never lands in whatever the
/// current working directory happens to be.
pub fn report_stem(output_dir: &Path) -> Result<PathBuf, DepsUtilsError> {
    let resolved = resolve_directory(output_dir)?;
    let project = project_name_of(&resolved)?;
    let mut stem = resolved;
    stem.push(report_file_name(&safe_file_component(&project)));
    Ok(stem)
}

/// Removes a directory and everything in it.
///
/// `fs_extra` is used because `std::fs::remove_dir_all` fails on read-only
/// files, which Windows refuses to delete.
pub fn remove_directory(path: &Path) -> Result<(), DepsUtilsError> {
    fs_extra::dir::remove(path).map_err(|err| {
        DepsUtilsError::InvalidOperation(format!(
            "cannot remove the directory '{}': {}",
            path.display(),
            err
        ))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(name);
        let _ = remove_directory(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn resolved_paths_are_absolute_and_have_no_verbatim_prefix() {
        let dir = temp_dir("crg_path_resolve");
        let resolved = resolve_directory(&dir).expect("resolve");

        assert!(resolved.is_absolute(), "{}", resolved.display());
        // The Windows verbatim prefix ("\\?\") is unreadable in log messages
        // and is rejected by some Windows APIs.
        let text = resolved.to_string_lossy();
        assert!(!text.starts_with(r"\\?\"), "{text}");

        let _ = remove_directory(&dir);
    }

    #[test]
    fn resolving_a_missing_directory_fails_with_a_clear_message() {
        let missing = std::env::temp_dir().join("crg-path-missing-xyz");
        let err = resolve_directory(&missing).expect_err("must fail");
        assert!(
            err.to_string().contains("cannot resolve the directory"),
            "{err}"
        );
    }

    #[test]
    fn project_name_is_the_last_component() {
        assert_eq!(
            project_name_of(Path::new("/a/b/my-project")).expect("name"),
            "my-project"
        );
    }

    #[test]
    fn file_components_are_made_valid_for_every_platform() {
        // Characters Windows forbids in file names.
        assert!(!safe_file_component("a<b>c:d\"e/f\\g|h?i*j").contains('<'));
        assert!(!safe_file_component("a<b>c:d\"e/f\\g|h?i*j").contains('/'));
        assert!(!safe_file_component("a<b>c:d\"e/f\\g|h?i*j").contains(':'));
        // A name that reduces to nothing still yields a usable component.
        assert_eq!(safe_file_component(""), "unnamed");
        assert_eq!(safe_file_component("..."), "unnamed");
        // Ordinary names are left alone.
        assert_eq!(safe_file_component("my-project"), "my-project");
        assert_eq!(safe_file_component("统一技术栈"), "统一技术栈");
    }

    #[test]
    fn the_report_stem_lives_in_the_output_directory() {
        let dir = temp_dir("crg_path_report_stem");
        let stem = report_stem(&dir).expect("stem");

        assert!(stem.is_absolute(), "{}", stem.display());
        assert_eq!(
            stem.parent(),
            Some(resolve_directory(&dir).unwrap().as_path()),
            "the report must land in the output directory: {}",
            stem.display()
        );
        assert!(
            stem.to_string_lossy().contains("统一技术栈使用情况说明-"),
            "{}",
            stem.display()
        );

        let _ = remove_directory(&dir);
    }

    #[test]
    fn directories_can_be_created_and_removed() {
        let dir = std::env::temp_dir().join("crg_path_ensure");
        let _ = remove_directory(&dir);

        let created = ensure_directory(&dir).expect("ensure");
        assert!(created.is_dir());
        assert!(created.is_absolute());

        remove_directory(&dir).expect("remove");
        assert!(!dir.exists());
    }

    #[test]
    fn removing_a_missing_directory_is_not_an_error() {
        let missing = std::env::temp_dir().join("crg-path-remove-missing");
        assert!(remove_directory(&missing).is_ok());
    }
}
