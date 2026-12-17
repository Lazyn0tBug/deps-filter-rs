use crate::utils::DepsUtilsError;
use crate::utils::concurrency::common::parse_one;
use crate::utils::types::Dependency;
use rayon::prelude::*;

/// Extracts dependencies using the rayon thread pool.
pub fn extract_all_dependencies(pom_files: Vec<String>) -> Result<Vec<Dependency>, DepsUtilsError> {
    let all_dependencies: Vec<Dependency> = pom_files
        .par_iter()
        .flat_map(|pom_file| parse_one(pom_file))
        .collect();

    Ok(all_dependencies)
}

/// Extracts dependencies using the rayon thread pool, batching the files to
/// reduce lock contention.
pub fn extract_all_dependencies_optimized(
    pom_files: Vec<String>,
) -> Result<Vec<Dependency>, DepsUtilsError> {
    let all_dependencies: Vec<Dependency> = pom_files
        .par_chunks(20)
        .flat_map(|batch| {
            let mut local_dependencies = Vec::new();
            for pom_file in batch {
                local_dependencies.extend(parse_one(pom_file));
            }
            local_dependencies
        })
        .collect();

    Ok(all_dependencies)
}
