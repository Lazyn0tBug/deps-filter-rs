use crate::utils::DepsUtilsError;
use crate::utils::concurrency::common::parse_one;
use crate::utils::types::Dependency;
use rayon::prelude::*;

/// Extracts dependencies using a rayon-backed thread pool.
///
/// The previous implementation unwrapped the parse result, so a single
/// malformed POM aborted the entire run. Parsing now goes through the shared
/// helper, matching every other backend.
pub fn extract_all_dependencies(pom_files: Vec<String>) -> Result<Vec<Dependency>, DepsUtilsError> {
    let all_dependencies: Vec<Dependency> = pom_files
        .par_iter()
        .flat_map(|pom_file| parse_one(pom_file))
        .collect();

    Ok(all_dependencies)
}
