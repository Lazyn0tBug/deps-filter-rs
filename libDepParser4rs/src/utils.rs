pub mod concurrency;
pub mod depfiles;
pub mod extract;
pub mod filter;
pub mod ipc;
pub mod log;
pub mod path;
pub mod text;
pub mod types;
pub mod wincall;

use rust_xlsxwriter::XlsxError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DepsUtilsError {
    #[error("Could not read {0}!")]
    NotFoundError(String),
    #[error("I/O error!")]
    IoError(#[from] std::io::Error),
    #[error("xml reader error")]
    XmlError(#[from] xml::reader::Error),
    #[error("xlsx reader error")]
    XlsError(#[from] XlsxError),
    #[error("csv writer error: {0}")]
    CsvError(#[from] csv::Error),
    #[error("reqwest error: {0}")]
    ReqwestError(reqwest::Error),
    #[error("dep file {0:?} is empty!")]
    EmptyUsername(u32),
    #[error("Invalid UTF-8 response: {0}")]
    InvalidUtf8Response(#[from] std::str::Utf8Error),
    #[error("Json Error: {0}")]
    JsonError(#[from] serde_json::Error),
    #[error("Invalid operation: {0}")]
    InvalidOperation(String),
    #[error("Unknown HTTP error with status code: {0}")]
    HttpError(u16),
    #[error(transparent)]
    OtherError(#[from] anyhow::Error),
}
