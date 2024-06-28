use clap::{value_parser, Arg, Command};
use std::error::Error;
use std::path::PathBuf;
use tracing::{error, info};

use deps_parser::utils::{self, files, log, types::CurrencyMode, xmls, filter, wincall};

fn main() -> Result<(), Box<dyn Error>> {
    // 设置tracing订阅者
    log::init_logger();
    // 安裝 color-eyre 的 panic 处理句柄

    let (format, input_dir) = process_arguments();
    let input_dir_str = input_dir.to_str().unwrap();

    let filter_path = "filter.ini";
    if let Err(err) = filter::process_dependencies(input_dir_str, &format.as_str(), filter_path) {
        error!("Error processing: {}", err);
    }

    if let Err(err) = wincall::open_exported_file_with_api(input_dir_str) {
        error!("Error opening file: {}", err);
    }

    Ok(())
}

fn process_arguments() -> (String, PathBuf) {
    let matches = Command::new("Dependency Filter")
        .version("0.60")
        .author("zombo, fuzombo@hotmail.com")
        .about("Filters dependencies based on a list")
        .arg(
            Arg::new("input_dir")
                .short('i')
                .long("input_dir")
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
