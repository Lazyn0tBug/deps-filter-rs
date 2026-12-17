//! Regression tests for the dependency parser and the concurrency backends.

use deps_parser::utils::concurrency::{
    coro, crossbeam, futures, pool, rayon, scope, single, threads,
};
use deps_parser::utils::depfiles::parse_dependencies_from_pom;
use deps_parser::utils::types::Dependency;

use std::path::PathBuf;

/// A POM whose only dependency declares an exclusion.
const POM_WITH_EXCLUSION: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<project>
  <dependencies>
    <dependency>
      <groupId>org.springframework</groupId>
      <artifactId>spring-core</artifactId>
      <version>5.3.0</version>
      <exclusions>
        <exclusion>
          <groupId>commons-logging</groupId>
          <artifactId>commons-logging</artifactId>
        </exclusion>
      </exclusions>
    </dependency>
    <dependency>
      <groupId>com.fasterxml.jackson.core</groupId>
      <artifactId>jackson-databind</artifactId>
      <version>2.15.0</version>
    </dependency>
  </dependencies>
</project>"#;

/// A POM whose first dependency is incomplete (no artifactId).
const POM_WITH_INCOMPLETE_DEPENDENCY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<project>
  <dependencies>
    <dependency><groupId>only.group</groupId></dependency>
    <dependency><groupId>good.group</groupId><artifactId>good-artifact</artifactId></dependency>
  </dependencies>
</project>"#;

fn write_temp_pom(name: &str, content: &str) -> PathBuf {
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, content).expect("write temp pom");
    path
}

fn parse(content: &str, name: &str) -> Vec<Dependency> {
    let path = write_temp_pom(name, content);
    let deps = parse_dependencies_from_pom(path.to_str().unwrap()).expect("parse pom");
    let _ = std::fs::remove_file(&path);
    deps
}

#[test]
fn exclusions_are_not_reported_as_dependencies() {
    let deps = parse(POM_WITH_EXCLUSION, "crg_exclusion_pom.xml");

    assert_eq!(
        deps.len(),
        2,
        "expected only the two real dependencies: {deps:?}"
    );
    assert!(
        !deps
            .iter()
            .any(|d| d.group_id.contains("commons-logging")
                || d.artifact_id.contains("commons-logging")),
        "the excluded artifact must not be reported as a dependency: {deps:?}"
    );
}

#[test]
fn incomplete_dependency_does_not_corrupt_the_next_one() {
    let deps = parse(POM_WITH_INCOMPLETE_DEPENDENCY, "crg_incomplete_pom.xml");

    assert_eq!(
        deps.len(),
        1,
        "only the complete dependency is usable: {deps:?}"
    );
    assert_eq!(deps[0].group_id, "good.group");
    assert_eq!(deps[0].artifact_id, "good-artifact");
}

#[test]
fn coordinates_are_trimmed() {
    let pom = "<project><dependencies><dependency><groupId>  org.example  </groupId>\
               <artifactId>\n  my-artifact\n</artifactId></dependency></dependencies></project>";
    let deps = parse(pom, "crg_trim_pom.xml");

    assert_eq!(deps.len(), 1, "{deps:?}");
    assert_eq!(deps[0].group_id, "org.example");
    assert_eq!(deps[0].artifact_id, "my-artifact");
}

/// Every backend must produce exactly the same result, so that switching
/// `--policy` cannot change the report.
#[test]
fn all_concurrency_backends_agree() {
    let path = write_temp_pom("crg_backends_pom.xml", POM_WITH_EXCLUSION);
    let files = vec![path.to_string_lossy().to_string()];

    let single = single::extract_all_dependencies(files.clone()).expect("single");
    let threads = threads::extract_all_dependencies(files.clone()).expect("threads");
    let scope = scope::extract_all_dependencies(files.clone()).expect("scope");
    let crossbeam =
        crossbeam::extract_all_dependencies_optimized(files.clone()).expect("crossbeam");
    let pool = pool::extract_all_dependencies(files.clone()).expect("pool");
    let rayon = rayon::extract_all_dependencies_optimized(files.clone()).expect("rayon");
    let future = tokio::runtime::Runtime::new()
        .expect("tokio runtime")
        .block_on(futures::extract_all_dependencies(files.clone()))
        .expect("future");
    let coro = smol::block_on(coro::extract_all_dependencies(files.clone())).expect("coro");

    let expected: Vec<String> = single
        .iter()
        .map(|d| format!("{}:{}", d.group_id, d.artifact_id))
        .collect();

    for (name, got) in [
        ("single", &single),
        ("threads", &threads),
        ("scope", &scope),
        ("crossbeam", &crossbeam),
        ("pool", &pool),
        ("rayon", &rayon),
        ("future", &future),
        ("coro", &coro),
    ] {
        let got: Vec<String> = got
            .iter()
            .map(|d| format!("{}:{}", d.group_id, d.artifact_id))
            .collect();
        assert_eq!(got, expected, "backend `{name}` disagreed with `single`");
        assert_eq!(got.len(), 2, "backend `{name}` returned the wrong count");
    }

    let _ = std::fs::remove_file(&path);
}

/// A backend must not abort the whole run when one file cannot be parsed.
#[test]
fn unreadable_file_is_skipped_not_fatal() {
    let good = write_temp_pom("crg_good_pom.xml", POM_WITH_EXCLUSION);
    let bad = std::env::temp_dir().join("crg_bad_pom.xml");
    std::fs::write(&bad, "<project><dependencies><dependency><groupId>a").expect("write bad pom");

    let files = vec![
        good.to_string_lossy().to_string(),
        bad.to_string_lossy().to_string(),
    ];

    for (name, result) in [
        ("single", single::extract_all_dependencies(files.clone())),
        ("threads", threads::extract_all_dependencies(files.clone())),
        ("scope", scope::extract_all_dependencies(files.clone())),
        (
            "crossbeam",
            crossbeam::extract_all_dependencies_optimized(files.clone()),
        ),
        ("pool", pool::extract_all_dependencies(files.clone())),
        (
            "rayon",
            rayon::extract_all_dependencies_optimized(files.clone()),
        ),
    ] {
        let deps = result.unwrap_or_else(|e| panic!("backend `{name}` failed: {e}"));
        assert_eq!(deps.len(), 2, "backend `{name}` returned the wrong count");
    }

    let _ = std::fs::remove_file(&good);
    let _ = std::fs::remove_file(&bad);
}

/// An empty file list must not panic any backend.
#[test]
fn empty_file_list_is_safe() {
    assert!(single::extract_all_dependencies(Vec::new()).is_ok());
    assert!(threads::extract_all_dependencies(Vec::new()).is_ok());
    assert!(scope::extract_all_dependencies(Vec::new()).is_ok());
    assert!(crossbeam::extract_all_dependencies_optimized(Vec::new()).is_ok());
    assert!(pool::extract_all_dependencies(Vec::new()).is_ok());
    assert!(rayon::extract_all_dependencies_optimized(Vec::new()).is_ok());
    assert!(
        tokio::runtime::Runtime::new()
            .expect("tokio runtime")
            .block_on(futures::extract_all_dependencies(Vec::new()))
            .is_ok()
    );
    assert!(smol::block_on(coro::extract_all_dependencies(Vec::new())).is_ok());
}
