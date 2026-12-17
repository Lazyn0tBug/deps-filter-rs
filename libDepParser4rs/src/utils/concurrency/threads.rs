use crate::utils::DepsUtilsError;
use crate::utils::concurrency::common::parse_one;
use crate::utils::types::Dependency;
use std::sync::{Arc, Mutex};
use std::thread;

/// Extracts dependencies using detached OS threads.
///
/// The work is split into batches so that roughly one thread per available
/// core is created. Previously one thread was spawned per POM file, which
/// exhausted thread resources on large repositories.
pub fn extract_all_dependencies(pom_files: Vec<String>) -> Result<Vec<Dependency>, DepsUtilsError> {
    let all_dependencies: Arc<Mutex<Vec<Dependency>>> = Arc::new(Mutex::new(Vec::new()));

    let parallelism = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let batch_size = pom_files.len().div_ceil(parallelism).max(1);

    // Own the batches outright: `thread::spawn` requires 'static data.
    let mut batches: Vec<Vec<String>> = Vec::new();
    let mut iter = pom_files.into_iter();
    loop {
        let batch: Vec<String> = iter.by_ref().take(batch_size).collect();
        if batch.is_empty() {
            break;
        }
        batches.push(batch);
    }

    let mut handles = vec![];
    for batch in batches {
        let all_dependencies_clone = Arc::clone(&all_dependencies);
        let handle = thread::spawn(move || {
            let mut local_dependencies = Vec::new();
            for pom_file in &batch {
                local_dependencies.extend(parse_one(pom_file));
            }
            let mut all_deps = all_dependencies_clone.lock().unwrap();
            all_deps.extend(local_dependencies);
        });
        handles.push(handle);
    }

    for handle in handles {
        handle.join().unwrap();
    }

    let mut dependencies = Vec::new();
    std::mem::swap(&mut dependencies, &mut *all_dependencies.lock().unwrap());

    Ok(dependencies)
}
