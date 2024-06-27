use clap::{value_parser, Arg, Command};
use std::error::Error;
use std::io;
use std::path::PathBuf;
use tokio::io::AsyncWriteExt;
use tracing::{error, info};

use deps_parser::utils::{self, files, filter, log, types::CurrencyMode, xmls};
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
                    if let Err(e) = filter::process_dependencies(
                        self.input_dir.as_str(),
                        self.format.as_str(),
                        self.filter_path.as_str(),
                    ) {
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
                    if let Err(e) = files::open_exported_file_with_api(input_dir) {
                        eprintln!("Error opening file: {}", e);
                    }
                }
            });
        });
    }
}

fn main() -> Result<(), eframe::Error> {
    log::init_logger();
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
