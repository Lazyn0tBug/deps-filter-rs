use clap::{value_parser, Arg, Command};
use std::error::Error;
use std::io;
use std::path::PathBuf;
use std::process::Command as std_command;
use tokio::io::AsyncWriteExt;
use tracing::{error, info};

use deps_parser::utils::{self, files, log, types::CurrencyMode, xmls};
use eframe::egui;
use egui::{Align, Align2, CentralPanel, Context, Grid, Layout, Window};

struct App {
    format: String,
    input_dir: String,
    filter_path: String,
    file_exported: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            format: "xlsx".to_string(),
            input_dir: ".".to_string(),
            filter_path: "filter.ini".to_string(),
            file_exported: false,
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        CentralPanel::default().show(ctx, |ui| {
            Grid::new("settings_grid").num_columns(2).show(ui, |ui| {
                ui.label("Format:");
                ui.label(self.format.clone());
                ui.end_row();

                ui.label("Filter:");
                ui.label(&self.filter_path.clone());
                ui.end_row();

                ui.label("Input Directory:");
                ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                    ui.label(&self.input_dir);
                    if ui.button("..").clicked() {
                        if let Some(path) = rfd::FileDialog::new().pick_folder() {
                            self.input_dir = path.to_string_lossy().to_string();
                        }
                    }
                });
                ui.end_row();
            });

            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if ui.button("Parse Dependencies").clicked() {
                    if let Err(e) = self.process() {
                        eprintln!("Error processing: {}", e);
                    }
                } else {
                    self.file_exported = true;
                }

                if ui
                    .add_enabled(self.file_exported, egui::Button::new("Open Generated File"))
                    .clicked()
                {
                    let input_dir = self.input_dir.as_str();
                    if let Err(e) = open_exported_file(input_dir) {
                        eprintln!("Error opening file: {}", e);
                    }
                }
            });
        });
    }
}

impl App {
    fn process(&mut self) -> Result<(), Box<dyn Error>> {
        // 设置tracing订阅者
        log::init_logger();
        // 安裝 color-eyre 的 panic 处理句柄

        let input_dir = PathBuf::from(&self.input_dir);
        let format = self.format.clone();

        let filter_path = "filter.ini";

        let dependency_types = vec!["whitelist", "blacklist"];
        let filter_lists = files::import_filter(&PathBuf::from(filter_path), &dependency_types)?;

        let white_filter_list = filter_lists.get("whitelist").unwrap().clone();
        let black_filter_list = filter_lists.get("blacklist").unwrap().clone();

        info!(
            "find {} confirmed deps from whitelist",
            white_filter_list.len()
        );
        info!(
            "find {} rejected deps from blacklist",
            black_filter_list.len()
        );

        let all_dependencies = xmls::extract_all_dependencies(&input_dir, CurrencyMode::THREADS)?;
        info!("parse {} dependencies.", all_dependencies.len());

        files::export_file(
            &all_dependencies,
            input_dir,
            format.as_str(),
            &white_filter_list,
            &black_filter_list,
        );

        Ok(())
    }
}

fn open_exported_file(input_dir: &str) -> io::Result<()> {
    let file_path = files::get_dest_filename(&PathBuf::from(input_dir), "xlsx");
    info!("will open {}", file_path);
    let mut command = std_command::new("start");

    if cfg!(target_os = "windows") {
    info!("the current operating system is windows");
        command.arg("open").arg(file_path);
        // command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    } else if cfg!(target_os = "macos") {
        command.arg("open").arg(file_path);
    } else if cfg!(target_os = "linux") {
        command.arg("xdg-open").arg(file_path);
    } else {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            "Unsupported operating system",
        ));
    }

    let mut child = command.spawn()?;
    let mut _stdout = child.stdout.take().unwrap();
    let mut _stderr = child.stderr.take().unwrap();

    let status = command.status()?;

    if !status.success() {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            format!("Failed to open file: {}", status),
        ));
    }

    Ok(())
}

fn main() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_decorations(true) // Hide the OS-specific "chrome" around the window
            .with_inner_size([400.0, 150.0])
            .with_min_inner_size([400.0, 150.0])
            .with_transparent(true), // To have rounded corners we need transparency

        ..Default::default()
    };

    eframe::run_native(
        "Dependency Processor",
        options,
        Box::new(|cc| Box::new(App::new(cc))),
    )
}
