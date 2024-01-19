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
use std::io::{BufRead, BufReader};
use std::path::{Components, Path, PathBuf, MAIN_SEPARATOR};
use std::sync::{Arc, Mutex};
use std::thread;
use std::vec::Vec;
use thiserror::Error;
use walkdir::WalkDir;
use xml::reader::ParserConfig;
use tracing::{info, info_span};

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
                dependency_list.extend(line.trim().split(',').map(|dep| dep.trim().to_lowercase()));
            }
        }
    }
    info!("dep filter list is \n {:?}", dependency_list);
    Ok(dependency_list)
}

pub fn find_pom_files(input_directory: &PathBuf) -> Result<Vec<String>, Box<dyn Error>> {
    let mut pom_files: Vec<String> = Vec::new();
    for entry in WalkDir::new(input_directory)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if let Ok(pom_path) = entry.path().canonicalize() {
            if pom_path.is_file() && is_deps_file(&pom_path) {
                let pom_file = pom_path.to_string_lossy().to_string();
                info!("push file {} into list", pom_file);
                pom_files.push(pom_file);
            }
        } else {
            eprintln!("find an not valid file");
        }
    }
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
    let (new_deps, confirmed_deps) = all_dependencies.iter().cloned().partition(|dep| {
        !filter_list_vec
            .iter()
            .any(|filter_dep_str| compare_artifact(&dep.artifact_id, filter_dep_str))
    });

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
    dep_vecs: &(Vec<Dependency>, Vec<Dependency>),
    directory: PathBuf,
    format: &str,
) {
    let export_span = info_span!("export files").entered();

    let mut dest_dir = directory.clone();
    if directory.is_relative() {
        if let Ok(abs_path) = directory.canonicalize() {
            dest_dir = abs_path;
        } else {
            println!("Failed to get absolute path for the directory");
            return;
        }
    }

    let separator = std::path::MAIN_SEPARATOR;
    let dir_str = dest_dir.to_string_lossy();
    let project_name = dest_dir.file_name().unwrap().to_string_lossy();
    let dest_filename = format!(
        "{0}{1}统一技术栈使用情况说明-{2}.{3}",
        dir_str, MAIN_SEPARATOR, project_name, format
    );

    println!("export deps filter file {}", dest_filename);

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

    // let mut new_dep_data = Vec::new();
    // let mut confirmed_dep_data = Vec::new();
    let new_banner = vec!["group_id", "artifact_id", "符合性说明", "检查结果"];
    let confirmed_banner = vec!["group_id", "artifact_id"];

    let mut new_dep_data: Vec<Vec<&str>> = new_dep_vec
        .iter()
        .map(|dep| vec![dep.group_id.as_str(), dep.artifact_id.as_str()])
        .collect();
    let mut confirmed_dep_data: Vec<Vec<&str>> = confirmed_dep_vec
        .iter()
        .map(|dep| vec![dep.group_id.as_str(), dep.artifact_id.as_str()])
        .collect();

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
