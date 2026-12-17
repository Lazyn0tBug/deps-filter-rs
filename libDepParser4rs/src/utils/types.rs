use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Dependency {
    pub group_id: String,
    pub artifact_id: String,
}

impl Dependency {
    pub fn new() -> Self {
        Dependency {
            group_id: String::new(),
            artifact_id: String::new(),
        }
    }

    pub fn is_full(&self) -> bool {
        !self.group_id.is_empty() && !self.artifact_id.is_empty()
    }

    /// Trims surrounding whitespace from both coordinates.
    ///
    /// XML text nodes frequently carry indentation, which would otherwise end
    /// up in the report and in the filter comparison.
    pub fn trim(&mut self) {
        self.group_id = self.group_id.trim().to_string();
        self.artifact_id = self.artifact_id.trim().to_string();
    }
}

impl Default for Dependency {
    fn default() -> Self {
        Self::new()
    }
}

impl Ord for Dependency {
    fn cmp(&self, other: &Self) -> Ordering {
        let group_id_ordering = self.group_id.cmp(&other.group_id);
        if group_id_ordering != Ordering::Equal {
            return group_id_ordering;
        }
        self.artifact_id.cmp(&other.artifact_id)
    }
}

impl PartialOrd for Dependency {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConcurrencyMode {
    Single,
    Threads,
    ThreadsScope,
    ThreadsCrossbeam,
    ThreadPool,
    Rayon,
    Future,
    Coro,
}
