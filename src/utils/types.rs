use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Dependency {
    group_id: String,
    artifact_id: String,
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
