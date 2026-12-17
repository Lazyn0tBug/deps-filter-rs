#![allow(unused)]

use anyhow::{bail, Context, Result};
use async_std::task;
use clap::error;
use rayon::prelude::*;
use rust_xlsxwriter::{Workbook, XlsxError};
use smol::{future, Executor, Timer};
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

pub mod files;
pub mod log;
pub mod types;
pub mod xmls;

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
    #[error("dep file {0:?} is empty!")]
    EmptyUsername(u32),
    #[error(transparent)]
    OtherError(#[from] anyhow::Error),
}
