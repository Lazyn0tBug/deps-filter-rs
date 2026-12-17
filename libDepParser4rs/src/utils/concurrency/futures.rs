use crate::utils::DepsUtilsError;
use crate::utils::concurrency::common::parse_one;
use crate::utils::types::Dependency;
use tokio::sync::mpsc;
use tokio::task;

/// Extracts dependencies using Tokio tasks.
pub async fn extract_all_dependencies(
    pom_files: Vec<String>,
) -> Result<Vec<Dependency>, DepsUtilsError> {
    // Tokio's channel panics when created with a capacity of zero, which
    // happened whenever the input directory contained no POM files.
    let (tx, mut rx) = mpsc::channel(pom_files.len().max(1));

    for pom_file in pom_files {
        let tx = tx.clone();
        task::spawn(async move {
            let dependencies = parse_one(&pom_file);
            if let Err(e) = tx.send(dependencies).await {
                tracing::error!("Failed to send dependencies: {:?}", e);
            }
        });
    }

    drop(tx); // Drop the original sender to close the channel

    let mut all_dependencies = Vec::new();
    while let Some(dependencies) = rx.recv().await {
        all_dependencies.extend(dependencies);
    }

    Ok(all_dependencies)
}
