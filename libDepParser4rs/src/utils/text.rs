//! Semantic helpers for the text a report is built from.
//!
//! String handling is expressed as named operations here rather than as
//! `format!` calls and `split` expressions scattered over the crate. Each
//! function states *what* it produces, so that the rules of the report — how
//! a coordinate is compared, how a file is named — live in one place.

use std::collections::BTreeSet;

/// The prefix shared by every report file name.
const REPORT_NAME_PREFIX: &str = "统一技术栈使用情况说明";

/// Normalises one entry of the filter file.
///
/// Entries are compared case-insensitively, so they are trimmed and
/// lower-cased once, when they are read.
pub fn normalize_filter_entry(entry: &str) -> String {
    entry.trim().to_lowercase()
}

/// Splits a coordinate into the segments that are compared against the filter.
///
/// A coordinate is split on `.` and on whitespace, so `org.apache.commons`
/// yields `org`, `apache` and `commons`. Segments are lower-cased and empty
/// ones are dropped, so that surrounding whitespace or a trailing dot does
/// not change the outcome.
pub fn comparable_segments(value: &str) -> BTreeSet<String> {
    value
        .split(['.', ' ', '\t', '\n', '\r'])
        .filter(|segment| !segment.is_empty())
        .map(|segment| segment.to_lowercase())
        .collect()
}

/// True when two coordinates share at least one segment.
///
/// This is the rule the whitelist and the blacklist are applied with: a
/// dependency matches a filter entry when they have a segment in common.
pub fn shares_segment(left: &str, right: &str) -> bool {
    shares_any_segment(&comparable_segments(left), &comparable_segments(right))
}

/// True when two sets of segments have at least one segment in common.
///
/// This is the same rule as [`shares_segment`], for callers that have already
/// split their values and want to avoid doing it again per comparison.
pub fn shares_any_segment(left: &BTreeSet<String>, right: &BTreeSet<String>) -> bool {
    left.intersection(right).next().is_some()
}

/// The file name stem of the report for a project.
///
/// The project name is expected to be sanitised already — see
/// [`crate::utils::path::safe_file_component`].
pub fn report_file_name(project: &str) -> String {
    format!("{}-{}", REPORT_NAME_PREFIX, project)
}

/// The file name of one sheet of a CSV report.
///
/// `stem` is the report path without an extension.
pub fn report_sheet_file_name(stem: &str, sheet: &str) -> String {
    format!("{}-{}.csv", stem, sheet)
}

/// The file name of the xlsx report.
pub fn report_file_name_with_extension(stem: &str, extension: &str) -> String {
    format!("{}.{}", stem, extension)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_entries_are_trimmed_and_lowercased() {
        assert_eq!(normalize_filter_entry("  Spring  "), "spring");
        assert_eq!(normalize_filter_entry("SPRINGBOOT"), "springboot");
    }

    #[test]
    fn segments_split_on_dots_and_whitespace_and_are_lowercased() {
        let segments = comparable_segments("org.apache.Commons Lang");
        assert!(segments.contains("org"));
        assert!(segments.contains("apache"));
        assert!(segments.contains("commons"));
        assert!(segments.contains("lang"));
    }

    #[test]
    fn empty_segments_are_dropped() {
        // "a.b c" yields three segments; surrounding whitespace adds none.
        assert_eq!(comparable_segments("a.b c").len(), 3);
        assert_eq!(comparable_segments("  a.b  ").len(), 2);
        assert!(comparable_segments("").is_empty());
    }

    #[test]
    fn a_dash_is_not_a_separator() {
        // "spring-core" is a single segment, so the filter entry "spring"
        // does not match it.
        assert_eq!(comparable_segments("spring-core").len(), 1);
        assert!(!shares_segment("spring-core", "spring"));
        assert!(shares_segment("spring-core", "spring-core"));
    }

    #[test]
    fn segments_must_match_exactly() {
        let left = comparable_segments("org.springframework.boot");

        assert!(shares_any_segment(
            &left,
            &comparable_segments("springframework")
        ));
        assert!(shares_any_segment(
            &left,
            &comparable_segments("org springframework")
        ));
        assert!(!shares_any_segment(&left, &comparable_segments("jackson")));
        assert!(!shares_any_segment(
            &left,
            &comparable_segments("jackson.databind")
        ));
        // Neither a prefix nor a substring.
        assert!(!shares_any_segment(&left, &comparable_segments("spring")));
        assert!(!shares_any_segment(
            &left,
            &comparable_segments("springframeworkxyz")
        ));
    }

    #[test]
    fn report_names_are_built_from_the_project_name() {
        assert_eq!(
            report_file_name("my-project"),
            "统一技术栈使用情况说明-my-project"
        );
        assert_eq!(
            report_file_name_with_extension("/tmp/report", "xlsx"),
            "/tmp/report.xlsx"
        );
        assert_eq!(
            report_sheet_file_name("/tmp/report", "已确认依赖列表"),
            "/tmp/report-已确认依赖列表.csv"
        );
    }
}
