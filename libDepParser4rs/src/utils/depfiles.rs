use crate::utils::DepsUtilsError;
use crate::utils::ipc;
use crate::utils::path;
use crate::utils::text;
use crate::utils::types::Dependency;
use anyhow::Context;
use rust_xlsxwriter::Workbook;
use std::collections::{BTreeSet, HashMap};
use std::fs::{File, read_to_string};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use tracing::{debug, error, info, info_span, instrument, warn};
use walkdir::WalkDir;
use xml::reader::ParserConfig;

pub fn import_filter(
    filter_path: &Path,
    dependency_types: &[&str],
) -> Result<HashMap<String, Vec<String>>, DepsUtilsError> {
    // 初始化解析标志和依赖列表
    let mut dependency_lists = HashMap::new();
    let mut parse_deps = HashMap::new();

    // 读取过滤文件内容
    let filter_content = match read_to_string(filter_path) {
        Ok(content) => content,
        Err(err) => {
            error!("cannot read filter file {}: {}", filter_path.display(), err);
            return Err(DepsUtilsError::NotFoundError(String::from(
                "filter file not found",
            )));
        }
    };

    for dep_type in dependency_types {
        parse_deps.insert(dep_type, false);
        dependency_lists.insert(dep_type.to_string(), Vec::new());
    }

    for line in filter_content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            // Section names must match exactly. Substring matching used to let
            // "[whitelist-extra]" enable the whitelist section.
            let section = &trimmed[1..trimmed.len() - 1];
            for dep_type in dependency_types {
                parse_deps.insert(dep_type, section == *dep_type);
            }
        } else if !trimmed.is_empty() {
            for dep_type in dependency_types {
                let dep_type_string = dep_type.to_string();
                if *parse_deps.get(dep_type).unwrap() {
                    dependency_lists
                        .get_mut(&dep_type_string)
                        .unwrap()
                        .extend(trimmed.split(',').map(text::normalize_filter_entry));
                }
            }
        }
    }

    debug!("dep filter lists are \n {:?}", dependency_lists);
    for (section, entries) in &dependency_lists {
        info!(
            "filter section [{}] holds {} entries",
            section,
            entries.len()
        );
    }
    Ok(dependency_lists)
}

pub fn find_pom_files(input_directory: &Path, ipc: &str) -> Result<Vec<String>, DepsUtilsError> {
    info!(
        "scanning directory '{}' for Maven POM files",
        path::display(input_directory)
    );

    let mut pom_files: Vec<String> = Vec::new();
    let mut skipped_entries = 0usize;
    let mut ignored_files = 0usize;

    for entry in WalkDir::new(input_directory) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(err) => {
                // A directory entry that cannot be read (permissions, broken
                // symlink, ...) means its subtree may be missing from the report.
                skipped_entries += 1;
                warn!(
                    "failed to read a directory entry under '{}': {}. \
                     This entry was skipped, so the report may be incomplete.",
                    input_directory.display(),
                    err
                );
                continue;
            }
        };

        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if !is_deps_file(path) {
            ignored_files += 1;
            debug!(
                "ignoring '{}': only files named 'pom.xml' are treated as dependency descriptors",
                path.display()
            );
            continue;
        }

        let canonical = match path::resolve_file(path) {
            Ok(canonical) => canonical,
            Err(err) => {
                skipped_entries += 1;
                warn!(
                    "failed to resolve the absolute path of '{}': {}. \
                     This POM file was skipped, so the report may be incomplete.",
                    path.display(),
                    err
                );
                continue;
            }
        };

        let pom_file = canonical.to_string_lossy().to_string();
        debug!("collected POM file '{}'", path::display(&canonical));
        pom_files.push(pom_file);
    }

    if ignored_files > 0 {
        debug!(
            "ignored {} non-POM file(s) under '{}'",
            ignored_files,
            input_directory.display()
        );
    }
    if skipped_entries > 0 {
        warn!(
            "{} directory entry/entries could not be read under '{}'; \
             the report may be incomplete",
            skipped_entries,
            input_directory.display()
        );
    }

    let deps_data: HashMap<&str, i32> = HashMap::from([("filenum", pom_files.len() as i32)]);

    info!(
        "found {} POM file(s) under '{}'",
        pom_files.len(),
        path::display(input_directory)
    );
    if let Err(err) = ipc::send_data(&deps_data, "filenum", ipc) {
        warn!(
            "could not report the POM file count over IPC: {}. \
             The report itself is unaffected.",
            err
        );
    }

    Ok(pom_files)
}

/// Returns true for Maven POM files.
///
/// Only files actually named `pom.xml` are considered. Matching on the
/// extension alone made every unrelated XML file in the tree look like a
/// dependency descriptor.
fn is_deps_file(file: &Path) -> bool {
    file.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.eq_ignore_ascii_case("pom.xml"))
        .unwrap_or(false)
}

/// The three dependency groups produced by the filter, in report order:
/// unconfirmed, confirmed, rejected.
pub type FilteredDependencies = (Vec<Dependency>, Vec<Dependency>, Vec<Dependency>);

/// Filters the dependencies based on the whitelist and blacklist.
///
/// Returns three vectors:
///   - `new_deps`: dependencies that are not in the whitelist or blacklist
///   - `confirmed_deps`: dependencies that are in the whitelist
///   - `rejected_deps`: dependencies that are in the blacklist
fn filter_dependencies(
    all_dependencies: &[Dependency],
    whitelist_vec: &[String],
    blacklist_vec: &[String],
    ipc: &str,
) -> Result<FilteredDependencies, DepsUtilsError> {
    // Split the filter lists into segments once instead of once per comparison:
    // the previous implementation rebuilt two sets for every dependency/filter
    // pair, which is O(deps * filters) allocations.
    let whitelist_segments: Vec<BTreeSet<String>> = whitelist_vec
        .iter()
        .map(|entry| text::comparable_segments(entry))
        .collect();
    let blacklist_segments: Vec<BTreeSet<String>> = blacklist_vec
        .iter()
        .map(|entry| text::comparable_segments(entry))
        .collect();

    // Partition the dependencies into two groups: those that are in the whitelist
    // and those that are not.
    let (mut confirmed_deps, mut unconfirmed_deps, mut rejected_deps) =
        (Vec::new(), Vec::new(), Vec::new());

    for dep in all_dependencies.iter() {
        let dep_segments = text::comparable_segments(&dep.artifact_id);
        if whitelist_segments
            .iter()
            .any(|filter| text::shares_any_segment(&dep_segments, filter))
        {
            // 如果在白名单中，直接加入 confirmed_deps
            confirmed_deps.push(dep.clone());
        } else if blacklist_segments
            .iter()
            .any(|filter| text::shares_any_segment(&dep_segments, filter))
        {
            // 如果在黑名单中，加入 rejected_deps
            debug!(
                "rejected dependency '{}:{}': it matches a blacklist entry",
                dep.group_id, dep.artifact_id
            );
            rejected_deps.push(dep.clone());
        } else {
            // 既不在白名单也不在黑名单，加入 unconfirmed_deps
            unconfirmed_deps.push(dep.clone());
        }
    }
    // Log the number of dependencies in each group.
    info!(
        "filter result: {} unconfirmed, {} confirmed, {} rejected ({} whitelist and {} blacklist entries)",
        unconfirmed_deps.len(),
        confirmed_deps.len(),
        rejected_deps.len(),
        whitelist_vec.len(),
        blacklist_vec.len()
    );

    let deps_data: HashMap<&str, i32> = HashMap::from([
        ("confirmed", confirmed_deps.len() as i32),
        ("unconfirmed", unconfirmed_deps.len() as i32),
        ("rejected", rejected_deps.len() as i32),
    ]);

    if let Err(err) = ipc::send_data(&deps_data, "deps", ipc) {
        warn!(
            "could not report the dependency counts over IPC: {}. \
             The report itself is unaffected.",
            err
        );
    }

    // Return the three vectors.
    Ok((unconfirmed_deps, confirmed_deps, rejected_deps))
}

pub fn export_file(
    all_dependencies: &[Dependency],
    directory: PathBuf,
    format: &str,
    ipc: &str,
    whitelist_vec: &[String],
    blacklist_vec: &[String],
) -> Result<(), DepsUtilsError> {
    let export_span = info_span!("export files").entered();
    let _enter = export_span.enter();

    let filtered_dependencies =
        filter_dependencies(all_dependencies, whitelist_vec, blacklist_vec, ipc)?;

    // The report is written into the output directory itself, so the
    // directory is part of the path rather than implied by the working
    // directory.
    let stem = path::report_stem(&directory)?;
    match format {
        "csv" => {
            info!(
                "exporting the report as CSV files into '{}'",
                path::display(&directory)
            );
            export_csv_files(&filtered_dependencies, &stem)
        }
        _ => {
            let path = text::report_file_name_with_extension(&stem.to_string_lossy(), "xlsx");
            info!("exporting the report as '{}'", path);
            export_xlsx_file(&filtered_dependencies, &path)
        }
    }
}

fn export_xlsx_file(
    dep_vecs: &FilteredDependencies,
    dest_filename: &str,
) -> Result<(), DepsUtilsError> {
    let (new_dep_vec, confirmed_dep_vec, rejected_dep_vec) = dep_vecs;

    let mut new_dep_data: Vec<Vec<&str>> = new_dep_vec
        .iter()
        .map(|dep| vec![dep.group_id.as_str(), dep.artifact_id.as_str()])
        .collect();
    let mut confirmed_dep_data: Vec<Vec<&str>> = confirmed_dep_vec
        .iter()
        .map(|dep| vec![dep.group_id.as_str(), dep.artifact_id.as_str()])
        .collect();
    let mut rejected_dep_data: Vec<Vec<&str>> = rejected_dep_vec
        .iter()
        .map(|dep| vec![dep.group_id.as_str(), dep.artifact_id.as_str()])
        .collect();

    let new_banner = vec!["group_id", "artifact_id", "符合性说明", "检查结果"];
    let confirmed_banner = vec!["group_id", "artifact_id"];
    let rejected_banner = vec!["group_id", "artifact_id", "迁移计划说明"];

    new_dep_data.insert(0, new_banner);
    confirmed_dep_data.insert(0, confirmed_banner);
    rejected_dep_data.insert(0, rejected_banner);

    // `write_row_matrix` consumes the matrices, so the row counts are taken
    // before writing. Each matrix holds one header row plus one row per
    // dependency.
    let new_rows = new_dep_data.len() - 1;
    let confirmed_rows = confirmed_dep_data.len() - 1;
    let rejected_rows = rejected_dep_data.len() - 1;

    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet().set_name("未知依赖列表说明")?;

    worksheet.write_row_matrix(0, 0, new_dep_data)?;

    let confirmed_sheet = workbook.add_worksheet().set_name("已确认依赖列表")?;
    confirmed_sheet.write_row_matrix(0, 0, confirmed_dep_data)?;

    let rejected_sheet = workbook.add_worksheet().set_name("不建议依赖项")?;
    rejected_sheet.write_row_matrix(0, 0, rejected_dep_data)?;

    // The Result must be propagated: dropping it hid write failures (disk
    // full, locked file, bad path) behind a successful exit code.
    workbook.save(dest_filename)?;

    info!(
        "wrote '{}' with {} unconfirmed, {} confirmed and {} rejected dependencies",
        dest_filename, new_rows, confirmed_rows, rejected_rows
    );

    Ok(())
}

/// Writes the three sheets of the report as CSV files next to the xlsx output.
fn export_csv_files(dep_vecs: &FilteredDependencies, stem: &Path) -> Result<(), DepsUtilsError> {
    let (new_dep_vec, confirmed_dep_vec, rejected_dep_vec) = dep_vecs;

    export_csv(
        stem,
        "未知依赖列表说明",
        new_dep_vec,
        &["group_id", "artifact_id", "符合性说明", "检查结果"],
    )?;
    export_csv(
        stem,
        "已确认依赖列表",
        confirmed_dep_vec,
        &["group_id", "artifact_id"],
    )?;
    export_csv(
        stem,
        "不建议依赖项",
        rejected_dep_vec,
        &["group_id", "artifact_id", "迁移计划说明"],
    )?;

    Ok(())
}

fn export_csv(
    stem: &Path,
    sheet: &str,
    deps: &[Dependency],
    banner: &[&str],
) -> Result<(), DepsUtilsError> {
    let path = text::report_sheet_file_name(&stem.to_string_lossy(), sheet);
    let mut writer = csv::Writer::from_path(&path)?;
    writer.write_record(banner)?;
    for dep in deps {
        // The csv writer rejects records whose length differs from the header,
        // so the trailing "explain this" columns are padded with empty values.
        let mut row = vec![dep.group_id.as_str(), dep.artifact_id.as_str()];
        row.resize(banner.len(), "");
        writer.write_record(&row)?;
    }
    writer.flush()?;
    info!("wrote '{}' with {} dependency row(s)", path, deps.len());
    Ok(())
}

/// The full path of the report file for a project, with the given extension.
///
/// The report is written into the output directory itself: the directory is
/// part of the path rather than implied by the working directory.
pub fn get_dest_filename(dest_dir: &Path, format: &str) -> Result<String, DepsUtilsError> {
    let stem = path::report_stem(dest_dir)?;
    Ok(text::report_file_name_with_extension(
        &stem.to_string_lossy(),
        format,
    ))
}

/// Parses a single Maven POM file into its dependencies.
///
/// Only `groupId`/`artifactId` elements that are *direct children* of a
/// `<dependency>` or `<plugin>` element are collected. Nested occurrences —
/// `<exclusions><exclusion><artifactId>`, plugin `<configuration>` payloads —
/// belong to something else and were previously reported as dependencies of
/// their own.
#[instrument(name = "parse_pom_span", level = "debug")]
pub fn parse_dependencies_from_pom(file_path: &str) -> Result<Vec<Dependency>, DepsUtilsError> {
    let file = BufReader::new(
        File::open(file_path)
            .with_context(|| format!("cannot open the POM file '{}'", file_path))?,
    );

    let mut xml_reader = ParserConfig::default()
        .ignore_root_level_whitespace(true)
        .ignore_comments(true)
        .cdata_to_characters(true)
        .coalesce_characters(true)
        .create_reader(file);

    let mut dependencies = Vec::new();
    let mut depth = 0usize;
    // Depth of the <dependency>/<plugin> element currently being collected.
    let mut dep_depth: Option<usize> = None;
    let mut current_dependency = Dependency::new();
    let mut in_group = false;
    let mut in_artifact = false;

    loop {
        let reader_event = xml_reader.next()?;

        match reader_event {
            xml::reader::XmlEvent::EndDocument => break,
            xml::reader::XmlEvent::StartElement { name, .. } => {
                depth += 1;
                match name.local_name.as_str() {
                    "dependency" | "plugin" => {
                        // A plugin may declare its own <dependencies>; finalize the
                        // outer entry before descending into the nested one.
                        finalize_dependency(&mut dependencies, &mut current_dependency);
                        dep_depth = Some(depth);
                    }
                    "groupId" if is_direct_child(dep_depth, depth) => in_group = true,
                    "artifactId" if is_direct_child(dep_depth, depth) => in_artifact = true,
                    _ => {}
                }
            }
            xml::reader::XmlEvent::Characters(text) => {
                if in_group {
                    current_dependency.group_id.push_str(&text);
                } else if in_artifact {
                    current_dependency.artifact_id.push_str(&text);
                }
            }
            xml::reader::XmlEvent::EndElement { name } => {
                match name.local_name.as_str() {
                    "dependency" | "plugin" if dep_depth == Some(depth) => {
                        finalize_dependency(&mut dependencies, &mut current_dependency);
                        dep_depth = None;
                    }
                    "groupId" => in_group = false,
                    "artifactId" => in_artifact = false,
                    _ => {}
                }
                depth -= 1;
            }
            _ => {}
        }
    }

    debug!(
        "parsed {} dependency/dependencies from '{}'",
        dependencies.len(),
        file_path
    );

    Ok(dependencies)
}

/// True when the element at `depth` is a direct child of the dependency
/// element currently being collected.
fn is_direct_child(dep_depth: Option<usize>, depth: usize) -> bool {
    matches!(dep_depth, Some(parent) if depth == parent + 1)
}

/// Emits the dependency collected so far (if complete) and resets the buffer.
fn finalize_dependency(dependencies: &mut Vec<Dependency>, current: &mut Dependency) {
    current.trim();
    if current.is_full() {
        debug!(
            "collected dependency '{}:{}'",
            current.group_id, current.artifact_id
        );
        dependencies.push(current.clone());
    } else if !current.group_id.is_empty() || !current.artifact_id.is_empty() {
        // A dependency without both coordinates is malformed. Surfacing it
        // makes the offending POM easy to find.
        warn!(
            "ignored an incomplete dependency: group_id='{}', artifact_id='{}'. \
             Both coordinates are required; the entry was skipped.",
            current.group_id, current.artifact_id
        );
    }
    *current = Dependency::new();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(name: &str) -> PathBuf {
        PathBuf::from(name)
    }

    #[test]
    fn is_deps_file_only_accepts_pom_xml() {
        assert!(is_deps_file(&path("pom.xml")));
        assert!(is_deps_file(&path("POM.XML")));
        assert!(is_deps_file(&path("/a/b/pom.xml")));
        assert!(!is_deps_file(&path("other.xml")));
        assert!(!is_deps_file(&path("pom.xml.bak")));
        assert!(!is_deps_file(&path("pom")));
    }

    #[test]
    fn get_dest_filename_reports_a_missing_directory() {
        let missing = std::env::temp_dir().join("crg-does-not-exist-xyz");
        assert!(get_dest_filename(&missing, "xlsx").is_err());
    }
}
