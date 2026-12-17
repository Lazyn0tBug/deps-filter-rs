use crate::utils::DepsUtilsError;
use crate::utils::concurrency::common::parse_one;
use crate::utils::types::Dependency;
use futures::stream::{self, StreamExt};

/// Maximum number of POM files parsed at the same time.
const MAX_IN_FLIGHT: usize = 64;

/// Extracts dependencies using lightweight coroutine-style tasks.
///
/// Each file is handed to `smol::unblock`, which runs the (synchronous) parse
/// on a blocking worker thread while the awaiting task stays cheap. Unlike the
/// thread-based backends this does not create one OS thread per POM file.
pub async fn extract_all_dependencies(
    pom_files: Vec<String>,
) -> Result<Vec<Dependency>, DepsUtilsError> {
    let results: Vec<Vec<Dependency>> = stream::iter(
        pom_files
            .into_iter()
            .map(|pom_file| async move { smol::unblock(move || parse_one(&pom_file)).await }),
    )
    .buffer_unordered(MAX_IN_FLIGHT)
    .collect()
    .await;

    Ok(results.into_iter().flatten().collect())
}
