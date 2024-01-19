use clap::builder::ValueParser;
use clap::{value_parser, Arg, Command};
use std::error::Error;
use std::path::{Path, PathBuf};
use tracing::{dispatcher::set_global_default, error, info, instrument, Level, Subscriber};
use tracing_appender::{non_blocking, rolling};
use tracing_error::ErrorLayer;
use tracing_subscriber::{
    fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter, FmtSubscriber, Registry,
};

use crate::utils::types::CurrencyMode;
use crate::utils::log;

// pub mod logger;
pub mod utils;

fn main() -> Result<(), Box<dyn Error>> {
    // 设置tracing订阅者
    log::init_logger();
        // 安裝 color-eyre 的 panic 处理句柄

    let (format, input_dir) = process_arguments();

    // 使用tracing来记录信息
    info!("Using input directory: {}", input_dir.display());
    info!("Output format: {}", format);

    let filter_path = "filter.ini";
    let pom_files = utils::files::find_pom_files(&input_dir)?;
    info!(
        "find {} pom files in {}",
        pom_files.len(),
        input_dir.display()
    );

    let dependency_type = "whitelist";
    let filter_list = utils::files::import_filter(&PathBuf::from(filter_path), &dependency_type)?;
    info!("find {} deps from {}", filter_list.len(), dependency_type);

    let pom_files = utils::files::find_pom_files(&input_dir)?;
    info!("find {} pom files.", pom_files.len());
    let mut all_dependencies =
        utils::xmls::extract_all_dependencies(pom_files, CurrencyMode::THREADS)?;
    info!("parse {} dependencies.", all_dependencies.len());
    // println!("dependencies {:?}", all_dependencies);
    let filtered_dependencies = utils::files::filter_dependencies(&all_dependencies, &filter_list);
    // println!("confirmed dependencies {:?}", filtered_dependencies.0);
    // println!("unconfirmed dependencies {:?}", filtered_dependencies.1);
    utils::files::export_file(&filtered_dependencies, input_dir, "xlsx");
    // export_xlsx_file(
    //     &filtered_dependencies,
    //     "/path/to/export_directory",
    //     "filtered_dependencies.xlsx",
    // );

    Ok(())
}

fn process_arguments() -> (String, PathBuf) {
    let matches = Command::new("Dependency Filter")
        .version("0.01")
        .author("zombo, fuzombo@hotmail.com")
        .about("Filters dependencies based on a list")
        .arg(
            Arg::new("input_dir")
                .short('i')
                .long("input")
                .value_parser(value_parser!(PathBuf))
                .value_name("INPUT_DIR")
                .help("Sets the input directory where pom files are located")
                .required(true),
        )
        .arg(
            Arg::new("format")
                .short('f')
                .long("format")
                .value_parser(value_parser!(String))
                .value_name("FORMAT")
                .default_value("xlsx"),
        )
        .get_matches();

    let input_dir = match matches.get_one::<PathBuf>("input_dir") {
        Some(dir) => {
            if dir.is_dir() {
                dir.clone()
            } else {
                eprintln!("Error: Invalid input directory provided");
                std::process::exit(1);
            }
        }
        None => {
            eprintln!("Input directory not provided");
            std::process::exit(1);
        }
    };

    let format = match matches.get_one::<String>("format") {
        Some(f) => {
            if f == "xlsx" || f == "csv" {
                f.to_string()
            } else {
                eprintln!("Error: Invalid format provided, using default format xlsx");
                "xlsx".to_string()
            }
        }
        _ => {
            eprintln!("Format not provided, using default format");
            "xlsx".to_string()
        }
    };

    (format, input_dir)
}
