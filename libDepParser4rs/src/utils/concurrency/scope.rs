use crate::utils::DepsUtilsError;
use crate::utils::concurrency::common::parse_one;
use crate::utils::types::Dependency;
use std::sync::{Arc, Mutex};
use std::thread;

/// Extracts dependencies using scoped threads.
pub fn extract_all_dependencies(pom_files: Vec<String>) -> Result<Vec<Dependency>, DepsUtilsError> {
    let all_dependencies: Arc<Mutex<Vec<Dependency>>> = Arc::new(Mutex::new(Vec::new()));

    thread::scope(|s| {
        for pom_file in &pom_files {
            let all_dependencies_clone = Arc::clone(&all_dependencies);
            s.spawn(move || {
                let mut local_dependencies = Vec::new();
                local_dependencies.extend(parse_one(pom_file));
                let mut all_deps = all_dependencies_clone.lock().unwrap();
                all_deps.extend(local_dependencies);
            });
        }
    });

    let mut dependencies = Vec::new();
    let mut all_deps = all_dependencies.lock().unwrap();
    std::mem::swap(&mut dependencies, &mut *all_deps);

    Ok(dependencies)
}
