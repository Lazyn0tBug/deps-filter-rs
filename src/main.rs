use clap::{value_parser, Arg, Command};
use color_eyre::Result;

use std::error::Error;
use std::path::PathBuf;
use tracing::{error, info, warn};

use deps_parser::utils::{filter, log, types::ConcurrencyMode, wincall};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // 安裝 color-eyre 的 panic 处理句柄
    color_eyre::install()?;
    // 设置tracing订阅者
    log::init_logger();

    let (format, ipc, input_dir, policy, is_open) = process_arguments();
    let input_dir_str = input_dir.to_str().unwrap();

    let filter_path = "filter.ini";
    if let Err(err) = filter::process_dependencies(
        input_dir_str,
        format.as_str(),
        filter_path,
        policy,
        ipc.as_str(),
    ) {
        error!("Error processing: {}", err);
    }

    if is_open {
        if let Err(err) = wincall::open_exported_file_with_api(input_dir_str) {
            error!("Error opening file: {}", err);
        }
    }

    Ok(())
}

fn process_arguments() -> (String, String, PathBuf, ConcurrencyMode, bool) {
    let matches = Command::new("Dependency Filter")
        .version("0.85")
        .author("zombo, fuzombo@hotmail.com")
        .about("Filters dependencies based on a list")
        .arg(
            Arg::new("input_dir")
                .short('i')
                .long("input_dir")
                .value_parser(value_parser!(PathBuf))
                .value_name("INPUT_DIR")
                .help("Sets the input directory where pom files are located")
                .default_value(".")
                .required(true),
        )
        .arg(
            Arg::new("format")
                .short('f')
                .long("format")
                .value_parser(value_parser!(String))
                .value_name("FORMAT")
                .help("Sets the format of the output file")
                .default_value("xlsx"),
        )
        .arg(
            Arg::new("ipc")
                .short('c')
                .long("ipc")
                .value_parser(value_parser!(String))
                .value_name("IPC")
                .help("Sets the mechanism of ipc[rest, zmq]")
                .default_value("rest"),
        )
        .arg(
            Arg::new("policy")
                .short('p')
                .long("policy")
                .value_parser([
                    "single",
                    "threads",
                    "scope",
                    "crossbeam",
                    "pool",
                    "rayon",
                    "future",
                    "coro",
                ])
                .value_name("POLICY")
                .help("Sets the policy for dependency extraction")
                .default_value("scope"),
        )
        .arg(
            Arg::new("is_open")
                .short('o')
                .long("is_open")
                .value_parser(["0", "1"])
                .value_name("IS_OPEN")
                .help("whether open the output file when complete")
                .default_value("0"),
        )
        .get_matches();

    let input_dir = match matches.get_one::<PathBuf>("input_dir") {
        Some(dir) if dir.is_dir() => dir.clone(),
        _ => {
            error!("Error: Invalid input directory provided");
            std::process::exit(1);
        }
    };

    let format = match matches.get_one::<String>("format") {
        Some(f) if f == "xlsx" || f == "csv" => f.to_string(),
        _ => {
            error!(
                "Error: Invalid format provided or format not provided, using default format xlsx"
            );
            "xlsx".to_string()
        }
    };

    let ipc = match matches.get_one::<String>("ipc") {
        Some(f) if f == "zmq" || f == "rest" => f.to_string(),
        _ => {
            error!("Error: Invalid ipc mechanism, using default mechanism zmq");
            "zmq".to_string()
        }
    };

    let policy = match matches.get_one::<String>("policy").map(|s| s.as_str()) {
        Some("single") => ConcurrencyMode::Single,
        Some("threads") => ConcurrencyMode::Threads,
        Some("scope") => ConcurrencyMode::ThreadsScope,
        Some("crossbeam") => ConcurrencyMode::ThreadsCrossbeam,
        Some("pool") => ConcurrencyMode::ThreadPool,
        Some("rayon") => ConcurrencyMode::Rayon,
        Some("future") => ConcurrencyMode::Future,
        Some("coro") => ConcurrencyMode::Coro,
        _ => {
            error!("Error: Invalid policy provided");
            std::process::exit(1);
        }
    };

    let is_open = match matches.get_one::<String>("is_open").map(|s| s.as_str()) {
        Some("1") => true,
        Some("0") => false,
        _ => false,
    };

    info!("Using input directory: {}", input_dir.display());
    info!("Output format: {}", format);

    (format, ipc, input_dir, policy, is_open)
}
