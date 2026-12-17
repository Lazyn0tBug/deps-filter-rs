use crate::utils::depfiles;
use crate::utils::types::Dependency;
use std::sync::atomic::{AtomicUsize, Ordering};
use tracing::warn;

/// Number of POM files that could not be parsed during this run.
static SKIPPED_FILES: AtomicUsize = AtomicUsize::new(0);

/// Parses a single POM file, skipping (and counting) files that fail.
///
/// Every concurrency backend routes through this helper so that all of them
/// behave identically: a malformed POM is reported and skipped rather than
/// aborting the run or, as before, being handled differently depending on
/// which `-p` policy was selected.
pub fn parse_one(pom_file: &str) -> Vec<Dependency> {
    match depfiles::parse_dependencies_from_pom(pom_file) {
        Ok(dependencies) => dependencies,
        Err(err) => {
            SKIPPED_FILES.fetch_add(1, Ordering::Relaxed);
            warn!(
                "could not parse the POM file '{}': {}. \
                 Its dependencies are missing from the report.",
                pom_file, err
            );
            Vec::new()
        }
    }
}

/// Number of files skipped so far.
pub fn skipped_count() -> usize {
    SKIPPED_FILES.load(Ordering::Relaxed)
}

/// Resets the skipped counter.
pub fn reset_skipped_count() {
    SKIPPED_FILES.store(0, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skipped_counter_starts_at_zero_and_resets() {
        reset_skipped_count();
        assert_eq!(skipped_count(), 0);
        SKIPPED_FILES.fetch_add(3, Ordering::Relaxed);
        assert_eq!(skipped_count(), 3);
        reset_skipped_count();
        assert_eq!(skipped_count(), 0);
    }

    #[test]
    fn an_unreadable_file_is_counted_and_skipped() {
        reset_skipped_count();
        let deps = parse_one("this-file-does-not-exist-pom.xml");
        assert!(deps.is_empty(), "a missing file must yield no dependencies");
        assert_eq!(skipped_count(), 1, "the failure must be counted");
    }
}
