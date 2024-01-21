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

use deps_parser::utils;
use deps_parser::utils::files;
use deps_parser::utils::log;
use deps_parser::utils::types::CurrencyMode;

use deps_parser::add;


fn main() -> Result<(), Box<dyn Error>> {
    // 设置tracing订阅者
    log::init_logger();
    // 安裝 color-eyre 的 panic 处理句柄

    let (format, input_dir) = process_arguments();

    let filter_path = "filter.ini";
    let dependency_type = "whitelist";
    let filter_list = utils::files::import_filter(&PathBuf::from(filter_path), &dependency_type)?;
    info!(
        "find {} confirmed deps from {}",
        filter_list.len(),
        dependency_type
    );

    let all_dependencies =
        utils::xmls::extract_all_dependencies(&input_dir, CurrencyMode::THREADS)?;
    info!("parse {} dependencies.", all_dependencies.len());

    utils::files::export_file(&all_dependencies, input_dir, format.as_str(), &filter_list);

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
                error!("Error: Invalid input directory provided");
                std::process::exit(1);
            }
        }
        None => {
            error!("Input directory not provided");
            std::process::exit(1);
        }
    };

    let format = match matches.get_one::<String>("format") {
        Some(f) => {
            if f == "xlsx" || f == "csv" {
                f.to_string()
            } else {
                error!("Error: Invalid format provided, using default format xlsx");
                "xlsx".to_string()
            }
        }
        _ => {
            error!("Format not provided, using default format");
            "xlsx".to_string()
        }
    };

    info!("Using input directory: {}", input_dir.display());
    info!("Output format: {}", format);

    (format, input_dir)
}
