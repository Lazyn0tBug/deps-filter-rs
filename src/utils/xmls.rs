#![allow(unused)]

use anyhow::{bail, Context, Result};
use async_std::task;
use clap::error;
use rayon::prelude::*;
use rust_xlsxwriter::{Workbook, XlsxError};
use smol::{future, Executor, Timer};
use tracing::{info, instrument};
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
use super::files;
use super::types::CurrencyMode;
use super::types::Dependency;
use super::DepsUtilsError;
// use crate::utils::DepsUtilsError;

use super::files::find_pom_files;

pub fn extract_all_dependencies(
    input_directory: &PathBuf,
    currency_mode: CurrencyMode,
) -> Result<Vec<Dependency>, DepsUtilsError> {
    let pom_files = find_pom_files(&input_directory)?;
    extract_all_dependencies_from_pom(pom_files, currency_mode).map(regular_dependencies)?
}

fn extract_all_dependencies_from_pom(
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

fn regular_dependencies(mut dependencies: Vec<Dependency>) -> Result<Vec<Dependency>, DepsUtilsError>
{
    dependencies.sort();
    dependencies.dedup();
    info!("you get {} dependencies from pom files", dependencies.len());
    Ok(dependencies)
}

fn extract_all_dependencies_by_single(
    pom_files: Vec<String>,
) -> Result<Vec<Dependency>, DepsUtilsError> {
    let mut all_dependencies: HashSet<Dependency> = HashSet::new();

    for pom_file in pom_files {
        let denpendencies = extract_dependencies_from_file(&pom_file)?;
        all_dependencies.extend(denpendencies);
    }

    let unique_dependencies: Vec<Dependency> = all_dependencies.into_iter().collect();

    Ok(unique_dependencies)
}

fn extract_all_dependencies_by_threads(
    pom_files: Vec<String>,
) -> Result<Vec<Dependency>, DepsUtilsError> {
    let mut all_dependencies: Arc<Mutex<Vec<Dependency>>> = Arc::new(Mutex::new(Vec::new()));
    let mut handles = vec![];
    for pom_file in pom_files {
        let all_dependencies_clone = all_dependencies.clone();
        let handle = thread::spawn(move || {
            let dependencies = extract_dependencies_from_file(&pom_file).unwrap();
            all_dependencies_clone.lock().unwrap().extend(dependencies);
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

#[instrument]
fn extract_dependencies_from_file(file_path: &str) -> Result<Vec<Dependency>, DepsUtilsError> {
    let file =
        BufReader::new(File::open(file_path).with_context(|| format!("Can't open {}", file_path))?);

    let mut xml_reader = ParserConfig::default()
        .ignore_root_level_whitespace(true)
        .ignore_comments(true)
        .cdata_to_characters(true)
        .coalesce_characters(true)
        .create_reader(file);

    let mut dependencies = Vec::new();
    let mut in_dependency = false;
    let mut in_group = false;
    let mut in_artifact = false;
    let mut current_dependency = Dependency::new();

    loop {
        let reader_event = xml_reader.next()?;

        match reader_event {
            xml::reader::XmlEvent::EndDocument => break,
            xml::reader::XmlEvent::StartElement { name, .. } => match name.local_name.as_str() {
                "dependency" | "plugin" => in_dependency = true,
                "groupId" => {
                    in_group = true;
                }
                "artifactId" => {
                    in_artifact = true;
                }
                _ => {}
            },
            xml::reader::XmlEvent::Characters(text) => {
                if in_dependency == true {
                    if in_group {
                        current_dependency.group_id.push_str(&text);
                        if current_dependency.is_full() {
                            dependencies.push(current_dependency.clone());
                            info!("push dependencies into vec");
                        }
                    }
                    if in_artifact {
                        current_dependency.artifact_id.push_str(&text);
                        if current_dependency.is_full() {
                            dependencies.push(current_dependency.clone());
                            info!("push dependencies into vec");
                        }
                    }
                }
            }
            xml::reader::XmlEvent::EndElement { name } => match name.local_name.as_str() {
                "dependency" | "plugin" => in_dependency = false,
                "groupId" => {
                    in_group = false;
                    if current_dependency.is_full() {
                        current_dependency = Dependency::new();
                    }
                }
                "artifactId" => {
                    in_artifact = false;
                    if current_dependency.is_full() {
                        current_dependency = Dependency::new();
                    }
                }
                _ => {}
            },
            // Err(e) => {
            //     return Err(DepsUtilsError::OtherError((anyhow::anyhow!("Error at position {}: {:?}", xml_reader.buffer_position(), e))));
            // }
            _ => {}
        }
    }

    info!("{:?}", dependencies.len());

    Ok(dependencies)
}
