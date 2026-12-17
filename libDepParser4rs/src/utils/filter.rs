use super::types::ConcurrencyMode;
use super::{depfiles, extract};
use std::error::Error;
use std::path::{Path, PathBuf};
use tracing::{debug, info};

pub fn process_dependencies(
    input_dir: &str,
    format: &str,
    filter_path: &str,
    concurrency_mode: ConcurrencyMode,
    ipc: &str,
) -> Result<(), Box<dyn Error>> {
    info!(
        "processing the dependencies found in '{}'",
        crate::utils::path::display(std::path::Path::new(input_dir))
    );
    let input_dir = PathBuf::from(input_dir);

    let dependency_types = vec!["whitelist", "blacklist"];
    let filter_lists = depfiles::import_filter(Path::new(filter_path), &dependency_types)?;

    let white_filter_list = filter_lists
        .get("whitelist")
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("the filter file '{filter_path}' has no [whitelist] section"),
            )
        })?
        .clone();
    let mut black_filter_list = filter_lists
        .get("blacklist")
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("the filter file '{filter_path}' has no [blacklist] section"),
            )
        })?
        .clone();

    // filter items if found in white list
    let before = black_filter_list.len();
    black_filter_list.retain(|item| !white_filter_list.contains(item));
    let shadowed = before - black_filter_list.len();
    if shadowed > 0 {
        debug!(
            "{} blacklist entry/entries are also on the whitelist and were removed from \
             the blacklist (the whitelist wins)",
            shadowed
        );
    }

    debug!(
        "the whitelist holds {} entries, the blacklist holds {} entries",
        white_filter_list.len(),
        black_filter_list.len()
    );

    let all_dependencies = extract::extract_all_dependencies(&input_dir, concurrency_mode, ipc)?;
    info!(
        "parsed {} unique dependencies from the POM files under '{}'",
        all_dependencies.len(),
        input_dir.display()
    );

    // The export result must be propagated. Dropping it made a failed export
    // indistinguishable from a successful run.
    depfiles::export_file(
        &all_dependencies,
        input_dir,
        format,
        ipc,
        &white_filter_list,
        &black_filter_list,
    )?;

    Ok(())
}
