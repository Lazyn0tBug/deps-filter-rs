use crate::utils::{
    DepsUtilsError,
    concurrency::{common, coro, crossbeam, futures, pool, rayon, scope, single, threads},
    depfiles,
    types::{ConcurrencyMode, Dependency},
};
use std::path::Path;
use tracing::{info, warn};

pub fn extract_all_dependencies(
    input_directory: &Path,
    currency_mode: ConcurrencyMode,
    ipc: &str,
) -> Result<Vec<Dependency>, DepsUtilsError> {
    let pom_files = depfiles::find_pom_files(input_directory, ipc)?;
    let dependencies = extract_all_dependencies_from_pom(pom_files, currency_mode)?;
    regular_dependencies(dependencies)
}

fn extract_all_dependencies_from_pom(
    pom_files: Vec<String>,
    currency_mode: ConcurrencyMode,
) -> Result<Vec<Dependency>, DepsUtilsError> {
    common::reset_skipped_count();

    let dependencies = match currency_mode {
        ConcurrencyMode::Single => single::extract_all_dependencies(pom_files),
        ConcurrencyMode::Threads => threads::extract_all_dependencies(pom_files),
        ConcurrencyMode::ThreadsScope => scope::extract_all_dependencies(pom_files),
        ConcurrencyMode::ThreadsCrossbeam => {
            crossbeam::extract_all_dependencies_optimized(pom_files)
        }
        ConcurrencyMode::ThreadPool => pool::extract_all_dependencies(pom_files),
        ConcurrencyMode::Rayon => rayon::extract_all_dependencies_optimized(pom_files),
        ConcurrencyMode::Future => {
            // `Future` needs a Tokio runtime. It is created here rather than
            // around `main` so that the blocking HTTP client used for IPC is
            // never created inside an async context.
            let runtime = tokio::runtime::Runtime::new()?;
            runtime.block_on(futures::extract_all_dependencies(pom_files))
        }
        ConcurrencyMode::Coro => smol::block_on(coro::extract_all_dependencies(pom_files)),
    }?;

    // Surface the files that could not be parsed instead of silently
    // producing an incomplete report.
    let skipped = common::skipped_count();
    if skipped > 0 {
        warn!(
            "{} POM file(s) could not be parsed and were skipped. \
             The dependency list is incomplete.",
            skipped
        );
    }

    Ok(dependencies)
}

fn regular_dependencies(
    mut dependencies: Vec<Dependency>,
) -> Result<Vec<Dependency>, DepsUtilsError> {
    let before = dependencies.len();
    dependencies.sort();
    dependencies.dedup();
    info!(
        "collected {} unique dependencies ({} duplicate entries removed)",
        dependencies.len(),
        before - dependencies.len()
    );
    Ok(dependencies)
}
