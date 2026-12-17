pub mod restclient;

use crate::utils::DepsUtilsError;
use restclient::RestClient;
use std::collections::HashMap;

/// Environment variable that overrides the IPC endpoint.
const IPC_URL_ENV: &str = "DEPS_FILTER_IPC_URL";
const DEFAULT_IPC_URL: &str = "http://127.0.0.1:8036/";

pub fn send_data(
    deps_data: &HashMap<&str, i32>,
    path_info: &str,
    ipc: &str,
) -> Result<(), DepsUtilsError> {
    match ipc {
        "rest" => send_data_by_http(deps_data, path_info),
        other => Err(DepsUtilsError::OtherError(anyhow::Error::msg(format!(
            "unknown IPC mechanism '{}': expected 'rest'",
            other
        )))),
    }
}

fn send_data_by_http(
    deps_data: &HashMap<&str, i32>,
    path_info: &str,
) -> Result<(), DepsUtilsError> {
    let base_url = std::env::var(IPC_URL_ENV).unwrap_or_else(|_| DEFAULT_IPC_URL.to_string());
    let client = RestClient::new(&base_url);

    // Sending JSON data to a specific path
    client.send_data(deps_data, path_info)?;

    Ok(())
}
