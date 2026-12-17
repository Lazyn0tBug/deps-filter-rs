use crate::utils::DepsUtilsError;
use crate::utils::concurrency::common::parse_one;
use crate::utils::types::Dependency;
use crossbeam::scope;
use std::sync::{Arc, Mutex};

/// Extracts dependencies using crossbeam scoped threads.
pub fn extract_all_dependencies(pom_files: Vec<String>) -> Result<Vec<Dependency>, DepsUtilsError> {
    let all_dependencies: Arc<Mutex<Vec<Dependency>>> = Arc::new(Mutex::new(Vec::new()));

    scope(|s| {
        for pom_file in &pom_files {
            let all_dependencies_clone = Arc::clone(&all_dependencies);
            s.spawn(move |_| {
                let mut local_dependencies = Vec::new();
                local_dependencies.extend(parse_one(pom_file));
                let mut all_deps = all_dependencies_clone.lock().unwrap();
                all_deps.extend(local_dependencies);
            });
        }
    })
    .unwrap();

    let mut dependencies = Vec::new();
    let mut all_deps = all_dependencies.lock().unwrap();
    std::mem::swap(&mut dependencies, &mut *all_deps);

    Ok(dependencies)
}

/// Extracts dependencies using crossbeam scoped threads, batching the files to
/// reduce lock contention.
pub fn extract_all_dependencies_optimized(
    pom_files: Vec<String>,
) -> Result<Vec<Dependency>, DepsUtilsError> {
    let all_dependencies: Arc<Mutex<Vec<Dependency>>> = Arc::new(Mutex::new(Vec::new()));

    // 将文件分批处理，减少锁竞争
    let batch_size = 100;
    let batches = pom_files.chunks(batch_size).collect::<Vec<_>>();

    scope(|s| {
        for batch in batches {
            let all_dependencies_clone = Arc::clone(&all_dependencies);
            s.spawn(move |_| {
                let mut local_dependencies = Vec::new();
                for pom_file in batch {
                    local_dependencies.extend(parse_one(pom_file));
                }

                let mut all_deps = all_dependencies_clone.lock().unwrap();
                all_deps.extend(local_dependencies);
            });
        }
    })
    .unwrap();

    let mut dependencies = Vec::new();
    let mut all_deps = all_dependencies.lock().unwrap();
    std::mem::swap(&mut dependencies, &mut *all_deps);

    Ok(dependencies)
}
