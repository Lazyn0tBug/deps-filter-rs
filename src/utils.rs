#![allow(unused)]

use anyhow::{bail, Context, Result};
use async_std::task;
use clap::error;
use rayon::prelude::*;
use rust_xlsxwriter::{Workbook, XlsxError};
use smol::{future, Executor, Timer};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fs::{read_dir, read_to_string, File};
use std::future::Future;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::vec::Vec;
use thiserror::Error;
use xml::reader::ParserConfig;
// use crate::utils::types;
use crate::utils::types::CurrencyMode;
use crate::utils::types::Dependency;

pub mod types;

#[derive(Debug, Error)]
pub enum DepsUtilsError {
    #[error("Could not read {0}!")]
    IoError(#[from] std::io::Error),
    #[error("xml reader error")]
    XmlError(#[from] xml::reader::Error),
    #[error("xlsx reader error")]
    XlsError(#[from] XlsxError),
    #[error("dep file {0:?} is empty!")]
    EmptyUsername(u32),
    #[error(transparent)]
    OtherError(#[from] anyhow::Error),
}

pub fn import_filter(
    filter_path: &PathBuf,
    dependency_type: &str,
) -> Result<Vec<String>, DepsUtilsError> {
    let mut dependency_list = Vec::new();
    let mut parse_deps = false;

    if filter_path.exists() && filter_path.is_file() {
        let filter_content = read_to_string(filter_path)?;
        for line in filter_content.lines() {
            if line.starts_with("[") && line.ends_with("]") {
                parse_deps = line.contains(dependency_type);
                continue;
            }

            if parse_deps && !line.trim().is_empty() {
                dependency_list.extend(line.trim().split(',').map(|dep| dep.trim().to_string()));
            }
        }
    }
    Ok(dependency_list)
}

pub fn find_pom_files(input_directory: &PathBuf) -> Result<Vec<String>, Box<dyn Error>> {
    let pom_files: Vec<String> = read_dir(input_directory)?
        .filter_map(|entry| {
            let path = entry.unwrap().path();
            if is_deps_file(&path) {
                // path.file_name().map(|file_name| file_name.to_string_lossy().into_owned())
                path.file_name()
                    .and_then(|file_name| file_name.to_str().map(|s| s.to_string()))
            } else {
                None
            }
        })
        .collect();

    Ok(pom_files)
}

fn is_deps_file(file: &PathBuf) -> bool {
    file.extension().map_or(false, |ext| ext == "xml")
}

pub fn extract_all_dependencies(
    pom_files: Vec<String>,
    currency_mode: CurrencyMode,
) -> Result<Vec<Dependency>, DepsUtilsError> {
    match currency_mode {
        CurrencyMode::THREADS => extract_all_dependencies_by_threads(pom_files),
        CurrencyMode::THREAD_POOL => extract_all_dependencies_by_pool(pom_files),
        // CurrencyMode::FUTURE => task::block_on(extract_all_dependencies_by_future(pom_files).await),
        _ => extract_all_dependencies_by_single(pom_files),
    }
}

fn extract_all_dependencies_by_single(
    pom_files: Vec<String>,
) -> Result<Vec<Dependency>, DepsUtilsError> {
    let mut all_dependencies: Vec<Dependency> = Vec::new();

    for pom_file in pom_files {
        let denpendencies = extract_dependencies_from_file(&pom_file)?;
        all_dependencies.extend(denpendencies);
    }

    Ok(all_dependencies)
}

fn extract_all_dependencies_by_threads(
    pom_files: Vec<String>,
) -> Result<Vec<Dependency>, DepsUtilsError> {
    let mut all_dependencies: Arc<Mutex<Vec<Dependency>>> = Arc::new(Mutex::new(Vec::new()));
    let mut handles = vec![];
    for pom_file in pom_files {
        let all_dependencies_clone = all_dependencies.clone();
        let handle = thread::spawn(move || {
            let denpendencies = extract_dependencies_from_file(&pom_file).unwrap();
            all_dependencies_clone.lock().unwrap().extend(denpendencies);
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

fn extract_all_dependencies_by_pool(
    pom_files: Vec<String>,
) -> Result<Vec<Dependency>, DepsUtilsError> {
    let all_dependencies: Vec<Dependency> = pom_files
        .par_iter()
        .flat_map(|pom_file| extract_dependencies_from_file(pom_file).unwrap())
        .collect();

    Ok(all_dependencies)
}

// async fn extract_all_dependencies_by_future(pom_files: Vec<String>) -> impl Future<Output= Vec<Dependency>> {
//     let mut all_dependencies: Vec<Dependency> = Vec::new();
//     let mut handles = vec![];

//     for pom_file in pom_files {
//         let handle = task::spawn(async move { extract_dependencies_from_file(&pom_file).await.unwrap() });
//         handles.push(handle);
//     }

//     for handle in handles {
//         all_dependencies.extend(handle.await);
//     }
//     all_dependencies
// }

// async fn extract_all_dependencies_by_coro(pom_files: Vec<String>) -> Vec<Dependency> {
//     let mut all_dependencies: Vec<Dependency> = Vec::new();
//     let mut tasks = vec![];
//     let ex = Executor::new();

//     for pom_file in pom_files {
//         let task = ex.spawn(async move {
//             extract_dependencies_from_file(&pom_file).unwrap()
//         });
//         tasks.push(task);
//     }

//     for task in tasks {
//         thread::spawn(move || future::block_on(ex.run(future::pending::<()>()))).join().unwrap();
//         // all_dependencies.extend(task.await);
//     }

//     all_dependencies
// }

fn extract_dependencies_from_file(file_path: &str) -> Result<Vec<Dependency>, DepsUtilsError> {
    // let file = fs::File::open(file_path)?;
    // let reader = BufReader::new(file);
    // let mut xml_reader = Reader::from_file(Path::new(file_path)).context("context")?;
    // let reader = Reader::from_reader(xml_reader);
    let file =
        BufReader::new(File::open(file_path).with_context(|| format!("Can't open {}", file_path))?);

    let mut xml_reader = ParserConfig::default()
        .ignore_root_level_whitespace(true)
        .ignore_comments(false)
        .cdata_to_characters(true)
        .coalesce_characters(true)
        .create_reader(file);

    let mut dependencies = Vec::new();
    let mut in_dependency = false;
    let mut in_group = false;
    let mut in_artifact = false;
    let mut dependency_end = false;
    // let mut group_id = String::new();
    // let mut artifact_id = String::new();
    let mut current_dependency = Dependency {
        group_id: String::new(),
        artifact_id: String::new(),
    };

    // xml_reader.trim_text(true);

    let mut custom_entities: HashMap<String, String> = HashMap::new();
    loop {
        let reader_event = xml_reader.next()?;

        match reader_event {
            xml::reader::XmlEvent::EndDocument => break,
            xml::reader::XmlEvent::StartElement { name, .. } => match name.local_name.as_str() {
                "dependency" | "plugin" => in_dependency = true,
                "groupId" => {
                    in_group = true;
                    in_artifact = false;
                }
                "artifactId" => {
                    in_group = false;
                    in_artifact = true;
                }
                _ => {}
            },
            xml::reader::XmlEvent::Characters(text) => {
                if in_dependency == true {
                    if in_group == true {
                        current_dependency.group_id.push_str(&text);
                    }
                    if in_artifact == true {
                        current_dependency.artifact_id.push_str(&text);
                    }
                }
            }
            xml::reader::XmlEvent::EndElement { name } => match name.local_name.as_str() {
                "dependency" | "plugin" => in_dependency = false,
                "groupId" => in_group = false,
                "artifactId" => {
                    in_artifact = false;
                    dependencies.push(current_dependency);
                    current_dependency = Dependency::new();
                }
                _ => {}
            },
            // Err(e) => {
            //     return Err(DepsUtilsError::OtherError((anyhow::anyhow!("Error at position {}: {:?}", xml_reader.buffer_position(), e))));
            // }
            _ => {}
        }
    }

    print!("{:?}", dependencies.len());

    Ok(dependencies)
}

fn is_valid_path(path: &PathBuf) -> bool {
    path.exists() && path.is_dir()
}

pub fn filter_dependencies(
    all_dependencies: &Vec<Dependency>,
    filter_list_vec: &Vec<String>,
) -> (Vec<Dependency>, Vec<Dependency>) {
    let (new_deps, confirmed_deps): (Vec<Dependency>, Vec<Dependency>) =
        all_dependencies.iter().cloned().partition(|dep| {
            !filter_list_vec
                .iter()
                .any(|filter_dep_str| compare_artifact(&dep.artifact_id, filter_dep_str))
        });

    let result = (new_deps, confirmed_deps);
    result
}

fn extract_seq(deps: &str) -> HashSet<String> {
    deps.split(|c| c == '-' || c == ' ')
        .map(|s| s.to_string())
        .collect()
}

fn compare_artifact(deps: &str, filter: &str) -> bool {
    let deps_artifact_set: HashSet<String> = extract_seq(deps);
    let filter_artifact_set: HashSet<String> = extract_seq(filter);
    deps_artifact_set.intersection(&filter_artifact_set).count() > 0
}

// pub fn import_filter() -> Vec<String>
// {
//     let path = Path::new("filter.ini");
//     let file = match File::open(&path) {
//         Ok(file) => file,
//         Err(_) => return Vec::new(),
//     };

//     let reader = BufReader::new(file);
//     let mut result = Vec::new();

//     for line in reader.lines() {
//         if let Ok(line) = line {
//             if !line.trim().is_empty() && !line.trim().starts_with('#') {
//                 result.push(line.to_lowercase());
//             }
//         }
//     }

//     result
// }

pub fn export_file(dep_vecs: &(Vec<Dependency>, Vec<Dependency>), directory: &str, format: &str) {
    let separator = std::path::MAIN_SEPARATOR;
    let project_name = directory.replace(separator, "");
    let dest_filename = format!(
        "{}/统一技术栈使用情况说明-{}.{}",
        directory, project_name, format
    );

    match format {
        "csv" => {}
        "xlsx" => {
            export_xlsx_file(dep_vecs, &dest_filename);
        }
        _ => {
            export_xlsx_file(dep_vecs, &dest_filename);
        }
    }
}

fn export_xlsx_file(
    dep_vecs: &(Vec<Dependency>, Vec<Dependency>),
    dest_filename: &str,
) -> Result<(), DepsUtilsError> {
    let (new_dep_vec, confirmed_dep_vec) = dep_vecs;

    let mut new_dep_data = Vec::new();
    let mut confirmed_dep_data = Vec::new();
    let new_banner = vec!["group_id", "artifact_id", "符合性说明", "检查结果"];
    let confirmed_banner = vec!["group_id", "artifact_id"];

    new_dep_data.push(new_banner);
    confirmed_dep_data.push(confirmed_banner);

    for new_dep in new_dep_vec {
        let mut rowsData = Vec::new();
        rowsData.push(new_dep.group_id.as_str());
        rowsData.push(new_dep.artifact_id.as_str());
        new_dep_data.push(rowsData);
    }

    for confirm_dep in confirmed_dep_vec {
        let mut rowsData = Vec::new();
        rowsData.push(confirm_dep.group_id.as_str());
        rowsData.push(confirm_dep.artifact_id.as_str());
        confirmed_dep_data.push(rowsData);
    }

    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet().set_name("未知依赖列表说明")?;
    let mut row = 0;

    // worksheet.write_row(0, 0, new_banner)?;
    worksheet.write_row_matrix(0, 0, new_dep_data)?;

    let confirmed_sheet = workbook.add_worksheet().set_name("已确认依赖列表")?;
    // confirmed_sheet.write_row(0, 0, confirmed_banner)?;
    confirmed_sheet.write_row_matrix(0, 0, confirmed_dep_data)?;

    workbook.save(dest_filename);

    Ok(())
}
