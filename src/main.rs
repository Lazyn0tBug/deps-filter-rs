// Clippy lints are treated as errors. Run `cargo clippy --workspace --all-targets`
// to see them; `cargo build` is unaffected.
#![deny(clippy::all)]

use clap::{Arg, Command, value_parser};
use color_eyre::Result;

use std::error::Error;
use std::path::PathBuf;
use tracing::{error, info};

use deps_parser::utils::{filter, log, path, types::ConcurrencyMode, wincall};

fn main() -> Result<(), Box<dyn Error>> {
    // 安裝 color-eyre 的 panic 处理句柄
    color_eyre::install()?;
    // 设置tracing订阅者
    log::init_logger();

    let (format, ipc, input_dir, policy, is_open) = process_arguments();
    // `to_str().unwrap()` panicked on paths that are not valid UTF-8.
    let input_dir_str = input_dir.to_string_lossy().to_string();

    info!(
        "starting the dependency filter: input_dir='{}', format='{}', policy='{:?}', ipc='{}'",
        path::display(&input_dir),
        format,
        policy,
        ipc
    );

    let filter_path = "filter.ini";
    // Failures are propagated so the process exits with a non-zero status.
    // Logging the error and returning Ok made a failed run indistinguishable
    // from a successful one.
    if let Err(err) = filter::process_dependencies(
        &input_dir_str,
        format.as_str(),
        filter_path,
        policy,
        ipc.as_str(),
    ) {
        error!(
            "the dependency filter failed for input directory '{}': {}. \
             No report was produced.",
            input_dir_str, err
        );
        return Err(err);
    }

    info!("the dependency filter finished successfully");

    if is_open {
        if let Err(err) = wincall::open_exported_file_with_api(&input_dir_str) {
            error!(
                "could not open the exported report in '{}': {}. \
                 The report was written, but it was not opened.",
                input_dir_str, err
            );
            return Err(err);
        }
        info!("opened the exported report");
    }

    Ok(())
}

// This function is intentionally synchronous.
//
// It used to be an `async fn` behind `#[tokio::main]`, but nothing in it
// awaits. The runtime mattered because the IPC client is a *blocking*
// `reqwest` client: building one inside a Tokio runtime drops a nested
// runtime, which Tokio rejects with "Cannot drop a runtime in a context where
// blocking is not allowed" — the process panicked on every run. The `Future`
// concurrency policy now creates its own runtime locally.
fn process_arguments() -> (String, String, PathBuf, ConcurrencyMode, bool) {
    let matches = Command::new("Dependency Filter")
        // Read the version from the manifest, so the two can never drift apart.
        .version(env!("CARGO_PKG_VERSION"))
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
                .help("Sets the mechanism of ipc[rest]")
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
        Some(dir) => {
            error!(
                "the input directory '{}' does not exist or is not a directory",
                dir.display()
            );
            std::process::exit(1);
        }
        None => {
            error!("no input directory was provided");
            std::process::exit(1);
        }
    };

    let format = match matches.get_one::<String>("format") {
        Some(f) if f == "xlsx" || f == "csv" => f.to_string(),
        Some(f) => {
            error!("unsupported output format '{}', falling back to 'xlsx'", f);
            "xlsx".to_string()
        }
        None => {
            error!("no output format was provided, falling back to 'xlsx'");
            "xlsx".to_string()
        }
    };

    let ipc = match matches.get_one::<String>("ipc") {
        Some(f) if f == "rest" => f.to_string(),
        Some(f) => {
            error!("unknown IPC mechanism '{}', falling back to 'rest'", f);
            "rest".to_string()
        }
        None => {
            error!("no IPC mechanism was provided, falling back to 'rest'");
            "rest".to_string()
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
        Some(other) => {
            error!(
                "unknown concurrency policy '{}'; supported values are \
                 single, threads, scope, crossbeam, pool, rayon, future, coro",
                other
            );
            std::process::exit(1);
        }
        None => {
            error!("no concurrency policy was provided");
            std::process::exit(1);
        }
    };

    let is_open = match matches.get_one::<String>("is_open").map(|s| s.as_str()) {
        Some("1") => true,
        Some("0") => false,
        Some(other) => {
            error!(
                "invalid value '{}' for --is_open, expected '0' or '1'; treating it as '0'",
                other
            );
            false
        }
        None => false,
    };

    (format, ipc, input_dir, policy, is_open)
}
