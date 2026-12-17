//! Business-logic tests for filter import, POM discovery and report export.

use calamine::{DataType, Reader, open_workbook};
use deps_parser::utils::depfiles::{export_file, find_pom_files, get_dest_filename, import_filter};
use deps_parser::utils::ipc;
use deps_parser::utils::path;
use deps_parser::utils::types::Dependency;

use std::path::{Path, PathBuf};

/// Creates an empty, uniquely named temporary directory.
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(name);
    path::remove_directory(&dir).expect("clean up temp dir");
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn write(dir: &Path, name: &str, content: &str) -> PathBuf {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create parent dir");
    }
    std::fs::write(&path, content).expect("write file");
    path
}

fn dep(group_id: &str, artifact_id: &str) -> Dependency {
    Dependency {
        group_id: group_id.to_string(),
        artifact_id: artifact_id.to_string(),
    }
}

/// The absolute path stem the report files are written under.
fn report_stem(dir: &Path) -> String {
    path::report_stem(dir)
        .expect("report stem")
        .to_string_lossy()
        .to_string()
}

/// Reads every row of a CSV file, *including* the header row.
///
/// A `csv::Reader` consumes the first record as its header by default, so
/// header handling is switched off to see the file exactly as it was written.
fn read_csv_rows(path: &Path) -> Vec<Vec<String>> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .from_path(path)
        .expect("open csv");
    reader
        .byte_records()
        .map(|record| {
            record
                .expect("csv record")
                .iter()
                .map(|field| String::from_utf8_lossy(field).to_string())
                .collect()
        })
        .collect()
}

// ---------------------------------------------------------------------------
// import_filter
// ---------------------------------------------------------------------------

#[test]
fn import_filter_reads_both_sections() {
    let dir = temp_dir("crg_import_filter_both");
    let filter = write(
        &dir,
        "filter.ini",
        "[whitelist]\norg.springframework\n\n[blacklist]\ncom.fasterxml\n",
    );

    let lists = import_filter(&filter, &["whitelist", "blacklist"]).expect("import filter");

    assert_eq!(
        lists.get("whitelist").expect("whitelist section"),
        &vec!["org.springframework".to_string()]
    );
    assert_eq!(
        lists.get("blacklist").expect("blacklist section"),
        &vec!["com.fasterxml".to_string()]
    );

    path::remove_directory(&dir).expect("clean up temp dir");
}

#[test]
fn import_filter_splits_comma_separated_entries_and_lowercases_them() {
    let dir = temp_dir("crg_import_filter_csv");
    let filter = write(
        &dir,
        "filter.ini",
        "[whitelist]\nSpring, SpringBoot , Nacos\n",
    );

    let lists = import_filter(&filter, &["whitelist", "blacklist"]).expect("import filter");

    assert_eq!(
        lists.get("whitelist").expect("whitelist section"),
        &vec![
            "spring".to_string(),
            "springboot".to_string(),
            "nacos".to_string()
        ]
    );

    path::remove_directory(&dir).expect("clean up temp dir");
}

#[test]
fn import_filter_requires_an_exact_section_name() {
    let dir = temp_dir("crg_import_filter_exact");
    // "[whitelist-extra]" contains "whitelist" but is a different section.
    let filter = write(
        &dir,
        "filter.ini",
        "[whitelist-extra]\nspring\n\n[blacklist]\njackson\n",
    );

    let lists = import_filter(&filter, &["whitelist", "blacklist"]).expect("import filter");

    assert!(
        lists
            .get("whitelist")
            .expect("whitelist section")
            .is_empty(),
        "a similarly named section must not enable the whitelist"
    );
    assert_eq!(
        lists.get("blacklist").expect("blacklist section"),
        &vec!["jackson".to_string()]
    );

    path::remove_directory(&dir).expect("clean up temp dir");
}

#[test]
fn import_filter_reports_a_missing_file() {
    let missing = std::env::temp_dir().join("crg-no-such-filter.ini");
    let _ = std::fs::remove_file(&missing);
    assert!(import_filter(&missing, &["whitelist", "blacklist"]).is_err());
}

// ---------------------------------------------------------------------------
// find_pom_files
// ---------------------------------------------------------------------------

#[test]
fn find_pom_files_collects_only_pom_xml() {
    let dir = temp_dir("crg_find_pom_files");
    write(&dir, "pom.xml", "<project/>");
    write(&dir, "other.xml", "<project/>");
    write(&dir, "sub/pom.xml", "<project/>");
    write(&dir, "pom.xml.bak", "<project/>");

    let found = find_pom_files(&dir, "rest").expect("find pom files");

    assert_eq!(
        found.len(),
        2,
        "expected exactly the two pom.xml files: {found:?}"
    );
    assert!(found.iter().all(|f| f.ends_with("pom.xml")), "{found:?}");

    path::remove_directory(&dir).expect("clean up temp dir");
}

#[test]
fn find_pom_files_on_an_empty_directory_finds_nothing() {
    let dir = temp_dir("crg_find_pom_files_empty");
    let found = find_pom_files(&dir, "rest").expect("find pom files");
    assert!(found.is_empty());
    path::remove_directory(&dir).expect("clean up temp dir");
}

// ---------------------------------------------------------------------------
// export_file
// ---------------------------------------------------------------------------

#[test]
fn export_file_partitions_dependencies_into_a_csv_report() {
    let dir = temp_dir("crg_export_csv");
    let deps = vec![
        dep("org.springframework", "spring-core"),
        dep("com.fasterxml.jackson.core", "jackson-databind"),
        dep("org.apache.commons", "commons-lang3"),
    ];
    let whitelist = vec!["spring-core".to_string()];
    let blacklist = vec!["jackson-databind".to_string()];

    export_file(&deps, dir.clone(), "csv", "rest", &whitelist, &blacklist).expect("export csv");

    // The report lands in the output directory, under this stem.
    let base = report_stem(&dir);

    let read_rows = |name: &str| -> Vec<Vec<String>> {
        let path = PathBuf::from(format!("{}-{}.csv", base, name));
        read_csv_rows(&path)
    };

    let new_rows = read_rows("未知依赖列表说明");
    assert_eq!(
        new_rows[0],
        vec!["group_id", "artifact_id", "符合性说明", "检查结果"]
    );
    assert_eq!(
        new_rows[1],
        vec!["org.apache.commons", "commons-lang3", "", ""],
        "only the unmatched dependency belongs to the unconfirmed sheet"
    );
    assert_eq!(new_rows.len(), 2, "header plus one row: {new_rows:?}");

    let confirmed = read_rows("已确认依赖列表");
    assert_eq!(confirmed[0], vec!["group_id", "artifact_id"]);
    assert_eq!(confirmed[1], vec!["org.springframework", "spring-core"]);

    let rejected = read_rows("不建议依赖项");
    assert_eq!(rejected[0], vec!["group_id", "artifact_id", "迁移计划说明"]);
    assert_eq!(
        rejected[1],
        vec!["com.fasterxml.jackson.core", "jackson-databind", ""]
    );

    path::remove_directory(&dir).expect("clean up temp dir");
}

#[test]
fn export_file_partitions_dependencies_into_an_xlsx_report() {
    let dir = temp_dir("crg_export_xlsx");
    let deps = vec![
        dep("org.springframework", "spring-core"),
        dep("com.fasterxml.jackson.core", "jackson-databind"),
        dep("org.apache.commons", "commons-lang3"),
    ];
    let whitelist = vec!["spring-core".to_string()];
    let blacklist = vec!["jackson-databind".to_string()];

    export_file(&deps, dir.clone(), "xlsx", "rest", &whitelist, &blacklist).expect("export xlsx");

    // The report lands in the output directory, under this stem.
    let base = report_stem(&dir);
    let path = PathBuf::from(format!("{}.xlsx", base));
    assert!(path.exists(), "{} was not written", path.display());

    let mut workbook: calamine::Xlsx<_> = open_workbook(&path).expect("open xlsx");

    let read_sheet = |workbook: &mut calamine::Xlsx<_>, name: &str| -> Vec<Vec<String>> {
        workbook
            .worksheet_range(name)
            .unwrap_or_else(|e| panic!("sheet '{name}' is missing: {e}"))
            .rows()
            .map(|r| {
                r.iter()
                    .map(|c| c.get_string().unwrap_or_default().to_string())
                    .collect()
            })
            .collect()
    };

    let rows = read_sheet(&mut workbook, "未知依赖列表说明");
    assert_eq!(
        rows[0],
        vec!["group_id", "artifact_id", "符合性说明", "检查结果"]
    );
    assert_eq!(rows[1][0], "org.apache.commons");
    assert_eq!(rows[1][1], "commons-lang3");
    assert_eq!(rows.len(), 2, "header plus one row: {rows:?}");

    let rows = read_sheet(&mut workbook, "已确认依赖列表");
    assert_eq!(rows[1][0], "org.springframework");
    assert_eq!(rows[1][1], "spring-core");

    let rows = read_sheet(&mut workbook, "不建议依赖项");
    assert_eq!(rows[1][0], "com.fasterxml.jackson.core");
    assert_eq!(rows[1][1], "jackson-databind");

    path::remove_directory(&dir).expect("clean up temp dir");
}

#[test]
fn whitelist_takes_precedence_over_blacklist() {
    let dir = temp_dir("crg_export_precedence");
    let deps = vec![dep("org.example", "spring-core")];
    // The same artifact is on both lists: the whitelist must win.
    let whitelist = vec!["spring-core".to_string()];
    let blacklist = vec!["spring-core".to_string()];

    export_file(&deps, dir.clone(), "csv", "rest", &whitelist, &blacklist).expect("export csv");

    // The report lands in the output directory, under this stem.
    let base = report_stem(&dir);
    let confirmed = PathBuf::from(format!("{}-已确认依赖列表.csv", base));
    let rejected = PathBuf::from(format!("{}-不建议依赖项.csv", base));

    let confirmed_rows = read_csv_rows(&confirmed).len();
    let rejected_rows = read_csv_rows(&rejected).len();

    assert_eq!(confirmed_rows, 2, "header plus the dependency");
    assert_eq!(rejected_rows, 1, "only the header, nothing may be rejected");

    path::remove_directory(&dir).expect("clean up temp dir");
}

#[test]
fn export_file_reports_a_missing_output_directory() {
    let deps = vec![dep("org.example", "artifact")];
    let missing = std::env::temp_dir().join("crg-missing-output-dir-xyz");
    let _ = std::fs::remove_dir_all(&missing);
    assert!(
        export_file(&deps, missing, "csv", "rest", &[], &[]).is_err(),
        "exporting into a missing directory must fail"
    );
}

#[test]
fn get_dest_filename_combines_the_project_name_and_the_format() {
    let dir = temp_dir("crg_dest_filename");
    let name = get_dest_filename(&dir, "xlsx").expect("dest filename");
    assert!(name.ends_with(".xlsx"), "{name}");
    assert!(name.contains("crg_dest_filename"), "{name}");
    path::remove_directory(&dir).expect("clean up temp dir");
}

// ---------------------------------------------------------------------------
// IPC
// ---------------------------------------------------------------------------

#[test]
fn send_data_rejects_an_unknown_mechanism() {
    let data = std::collections::HashMap::from([("filenum", 1i32)]);
    let err = ipc::send_data(&data, "filenum", "carrier-pigeon").expect_err("must fail");
    assert!(
        err.to_string().contains("carrier-pigeon"),
        "the error must name the offending mechanism: {err}"
    );
}
