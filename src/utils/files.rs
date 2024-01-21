#![allow(unused)]

use crate::utils::types::Dependency;
use crate::utils::DepsUtilsError;
use anyhow::{bail, Context, Result};
// use async_std::path::Components;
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
use std::io::{self, BufRead, BufReader};
use std::path::{Components, Path, PathBuf, MAIN_SEPARATOR};
use std::sync::{Arc, Mutex};
use std::thread;
use std::vec::Vec;
use thiserror::Error;
use tracing::{error, error_span, info, info_span};
use walkdir::WalkDir;
use xml::reader::ParserConfig;

pub fn import_filter(
    filter_path: &PathBuf,
    dependency_type: &str,
) -> Result<Vec<String>, DepsUtilsError> {
    let mut dependency_list = Vec::new();
    let mut parse_deps = false;

    let filter_content = match read_to_string(filter_path) {
        Ok(content) => content,
        Err(_) => {
            return Err(DepsUtilsError::NotFoundError(String::from(
                "filter file not found",
            )))
        } //(io::Error::new(io::ErrorKind::NotFound, "filter file not found")))),
    };

    let mut parse_deps = false;
    dependency_list.extend(
        filter_content
            .lines()
            .filter(|line| {
                if line.starts_with("[") && line.ends_with("]") {
                    parse_deps = line.contains(dependency_type);
                    false // 跳过标题行
                } else if parse_deps && !line.trim().is_empty() {
                    true // 处理依赖项
                } else {
                    false // 跳过空行或无关行
                }
            })
            .flat_map(|line| line.trim().split(','))
            .map(|dep| dep.trim().to_lowercase()),
    );

    info!("dep filter list is \n {:?}", dependency_list);
    Ok(dependency_list)
}

pub fn find_pom_files(input_directory: &PathBuf) -> Result<Vec<String>, DepsUtilsError> {
    let pom_files: Vec<String> = WalkDir::new(input_directory)
        .into_iter()
        .filter_map(|entry| {
            entry
                .ok()
                .and_then(|e| e.path().canonicalize().ok())
                .filter(|pom_path| pom_path.is_file() && is_deps_file(pom_path))
                .map(|pom_path| {
                    let pom_file = pom_path.to_string_lossy().to_string();
                    info!("push file {} into list", pom_file);
                    pom_file
                })
        })
        .collect();
    info!(
        "find {} pom files in {}",
        pom_files.len(),
        input_directory.display()
    );

    Ok(pom_files)
}

// fn visit_dirs(dir: &PathBuf, pom_files: &mut Vec<String>) -> Result<(), Box<dyn Error>> {
//     if dir.is_dir() {
//         for entry in read_dir(dir)? {
//             let entry = entry?;
//             let path = entry.path();
//             if path.is_dir() {
//                 visit_dirs(&path, pom_files)?;
//             } else if is_deps_file(&path) {
//                 if let Some(file_name) = path.file_name().and_then(|file_name| file_name.to_str().map(|s| s.to_string())) {
//                     pom_files.push(file_name);
//                 }
//             }
//         }
//     }
//     Ok(())
// }

fn is_deps_file(file: &PathBuf) -> bool {
    file.extension().map_or(false, |ext| ext == "xml")
}

fn is_valid_path(path: &PathBuf) -> bool {
    path.exists() && path.is_dir()
}

pub fn filter_dependencies(
    all_dependencies: &Vec<Dependency>,
    filter_list_vec: &Vec<String>,
) -> (Vec<Dependency>, Vec<Dependency>) {
    let (new_deps, confirmed_deps): (Vec<_>, Vec<_>) =
        all_dependencies.iter().cloned().partition(|dep| {
            !filter_list_vec
                .iter()
                .any(|filter_dep_str| compare_artifact(&dep.artifact_id, filter_dep_str))
        });

    info!("unconfirmed {} dependencies", new_deps.len());
    info!("unconfirmed {} dependencies", confirmed_deps.len());

    (new_deps, confirmed_deps)
}

fn extract_seq(deps: &str) -> HashSet<String> {
    deps.split(|c| c == '-' || c == ' ')
        .map(|s| s.to_lowercase())
        .collect()
}

fn compare_artifact(deps: &str, filter: &str) -> bool {
    let deps_artifact_set: HashSet<String> = extract_seq(deps);
    let filter_artifact_set: HashSet<String> = extract_seq(filter);
    deps_artifact_set
        .intersection(&filter_artifact_set)
        .next()
        .is_some()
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

pub fn export_file(
    all_dependencies: &Vec<Dependency>,
    directory: PathBuf,
    format: &str,
    filter_list_vec: &Vec<String>,
) {
    let export_span = info_span!("export files").entered();
    let _enter = export_span.enter();

    let mut dest_dir = directory.clone();
    if directory.is_relative() {
        if let Ok(abs_path) = directory.canonicalize() {
            dest_dir = abs_path;
        } else {
            error!("Failed to get absolute path for the directory");
            return;
        }
    }

    let filtered_dependencies = filter_dependencies(&all_dependencies, filter_list_vec);

    let separator = std::path::MAIN_SEPARATOR;
    let dir_str = dest_dir.to_string_lossy();
    let project_name = dest_dir.file_name().unwrap().to_string_lossy();
    let dest_filename = format!(
        "{0}{1}统一技术栈使用情况说明-{2}.{3}",
        dir_str, MAIN_SEPARATOR, project_name, format
    );

    info!("export deps filter file {}", dest_filename);

    match format {
        "csv" => {}
        "xlsx" => {
            export_xlsx_file(&filtered_dependencies, &dest_filename);
        }
        _ => {
            export_xlsx_file(&filtered_dependencies, &dest_filename);
        }
    }
}

fn export_xlsx_file(
    dep_vecs: &(Vec<Dependency>, Vec<Dependency>),
    dest_filename: &str,
) -> Result<(), DepsUtilsError> {
    let (new_dep_vec, confirmed_dep_vec) = dep_vecs;

    let mut new_dep_data: Vec<Vec<&str>> = new_dep_vec
        .iter()
        .map(|dep| vec![dep.group_id.as_str(), dep.artifact_id.as_str()])
        .collect();
    let mut confirmed_dep_data: Vec<Vec<&str>> = confirmed_dep_vec
        .iter()
        .map(|dep| vec![dep.group_id.as_str(), dep.artifact_id.as_str()])
        .collect();

    let new_banner = vec!["group_id", "artifact_id", "符合性说明", "检查结果"];
    let confirmed_banner = vec!["group_id", "artifact_id"];

    new_dep_data.insert(0, new_banner);
    confirmed_dep_data.insert(0, confirmed_banner);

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
