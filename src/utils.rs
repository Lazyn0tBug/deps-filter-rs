use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::fs::read_to_string;
use std::io::BufReader;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::vec::Vec;
// use crate::utils::types;
use crate::utils::types::Dependency as Dependency;

pub mod types;

pub fn import_filter(filter_path: &PathBuf, dependency_type: &str) -> Vec<String> {
    let mut dependency_list = Vec::new();
    if filter_path.exists() && filter_path.is_file() {
        let filter_content = read_to_string(filter_path).unwrap();
        for line in filter_content.lines() {
            if line.starts_with("[") && line.ends_with("]") && line.contains(dependency_type) {
                let dependency_list_str = line[1..line.len() - 1].trim();
                println!("dependency list is {}", dependency_list_str);
                for dependency in dependency_list_str.split(",") {
                    println!("the dependency file is {}", dependency);
                    dependency_list.push(dependency.trim().to_string());
                }
            }
        }
    }
    return dependency_list;
}

pub fn find_pom_files(input_directory: &PathBuf) -> Result<Vec<String>, Box<dyn Error>> {
    let mut pom_files = Vec::new();

    for entry in fs::read_dir(input_directory.as_path())? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() {
            if let Some(extension) = path.extension() {
                if extension == "xml" {
                    if let Some(file_name) = path.file_name() {
                        if let Some(file_name_str) = file_name.to_str() {
                            pom_files.push(file_name_str.to_string());
                        }
                    }
                }
            }
        }
    }

    Ok(pom_files)
}

// fn extract_dependencies_from_file(file_path: &str) -> Result<Vec<Dependency>, Box<dyn Error>> {
//     // let file = fs::File::open(file_path)?;
//     // let reader = BufReader::new(file);
//     let mut xml_reader = Reader::from_file(Path::new(file_path))?;

//     let mut dependencies = Vec::new();
//     let mut in_dependency = false;
//     let mut dependency_end = false;
//     let mut group_id = String::new();
//     let mut artifact_id = String::new();

//     // let mut xml_reader = Reader::from_reader(reader);
//     xml_reader.trim_text(true);

//     let mut buf = Vec::new();

//     loop {
//         match xml_reader.read_event_into(&mut buf) {
//             Ok(Event::Start(ref e)) => match e.name().as_ref() {
//                 b"dependency" | b"plugin" => in_dependency = true,
//                 b"groupId" => {
//                     let end = e.to_end().into_owned();
//                     println!("{}", xml_reader.read_to_end_into(e.name(), buf).unwrap());
//                     dependency_end = false;
//                 },
//                 b"artifactId" => {
//                     let end = e.to_end().into_owned();
//                     println!("{}", xml_reader.read_to_end_into(e.name(), buf).unwrap());
//                 },
//                 _ => (),
//             },
//             Ok(Event::Text(e)) => match e.{
                
//             }
//             Ok(Event::End(ref e)) => match e.name().as_ref() {
//                 b"dependency" | b"plugin" => {
//                     in_dependency = false;
//                     dependencies.push(Dependency {
//                         group_id: group_id.clone(),
//                         artifact_id: artifact_id.clone(),
//                     });
//                     group_id.clear();
//                     artifact_id.clear();
//                 },
//                 b"artifactId" => {
//                     artifact_id = xml_reader.read_text(e.name(), &mut Vec::new())?;
//                     dependency_end = true;
//                 },
//                 _ => (),
//             },
//             Ok(Event::Eof) => break,
//             Err(e) => {
//                 return Err(From::from(format!(
//                     "Error at position {}: {:?}",
//                     xml_reader.buffer_position(),
//                     e
//                 )))
//             }
//             _ => (),
//         }
//         buf.clear();
//     }

//     Ok(dependencies)
// }


// fn is_valid_path(path: &PathBuf) -> bool {
//     path.exists() && path.is_dir()
// }

// fn is_valid_file(file: &PathBuf) -> bool {
//     let extension = file.as_path().extension().unwrap();

//     file.exists() && file.is_file() && extension == "xml"
// }

