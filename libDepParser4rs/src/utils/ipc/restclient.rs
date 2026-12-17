use crate::utils::DepsUtilsError;
use reqwest::blocking::Client;
use std::collections::HashMap;
use std::time::Duration;
use tracing::debug;

/// Timeout applied to every IPC request.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// Timeout applied to establishing the connection.
///
/// Kept short so that a missing IPC server is reported quickly instead of
/// stalling the run.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);

pub struct RestClient {
    base_url: String,
    client: Client,
}

impl RestClient {
    pub fn new(base_url: &str) -> Self {
        RestClient {
            base_url: base_url.to_string(),
            // One client for the lifetime of the RestClient so connections are
            // pooled and reused. The timeout is mandatory: without it a hung
            // endpoint blocks the whole run indefinitely.
            client: Client::builder()
                .timeout(REQUEST_TIMEOUT)
                .connect_timeout(CONNECT_TIMEOUT)
                .build()
                .unwrap_or_else(|_| Client::new()),
        }
    }

    pub fn send_data(
        &self,
        deps_data: &HashMap<&str, i32>,
        path_info: &str,
    ) -> Result<(), DepsUtilsError> {
        let full_url = format!("{}{}", self.base_url, path_info);
        debug!("POSTing {:?} to '{}'", deps_data, full_url);

        let response = self
            .client
            .post(&full_url)
            .json(deps_data)
            .send()
            .map_err(DepsUtilsError::ReqwestError)?;

        let status = response.status();
        if !status.is_success() {
            return Err(DepsUtilsError::HttpError(status.as_u16()));
        }

        debug!("'{}' responded with {}", full_url, status);
        Ok(())
    }
}
