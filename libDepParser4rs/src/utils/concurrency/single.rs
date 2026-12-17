use crate::utils::DepsUtilsError;
use crate::utils::concurrency::common::parse_one;
use crate::utils::types::Dependency;

/// Extracts dependencies one file at a time.
pub fn extract_all_dependencies(pom_files: Vec<String>) -> Result<Vec<Dependency>, DepsUtilsError> {
    let mut all_dependencies = Vec::new();

    for pom_file in &pom_files {
        all_dependencies.extend(parse_one(pom_file));
    }

    Ok(all_dependencies)
}
