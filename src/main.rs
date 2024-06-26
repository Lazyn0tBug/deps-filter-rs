use clap::{value_parser, Arg, Command};
use std::error::Error;
use std::path::PathBuf;
use tracing::{error, info};

use deps_parser::utils::{self, files, log, types::CurrencyMode, xmls};
use eframe::egui;
use egui::{CentralPanel, Context, Window};

struct App {
    format: String,
    input_dir: String,
    filter_path: String,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            format: "xlsx".to_string(),
            input_dir: ".".to_string(),
            filter_path: "filter.ini".to_string(),
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        CentralPanel::default().show(ctx, |ui| {
                // ui.label("Format:");
                // ui.text_edit_singleline(&mut self.format);
                // ui.label("Filter Path:");
                // ui.text_edit_singleline(&mut self.filter_path);

                ui.horizontal(|ui| {
                    if ui.button("Select Dependencies Directory").clicked() {
                        if let Some(path) = rfd::FileDialog::new().pick_folder() {
                            self.input_dir = path.to_string_lossy().to_string();
                        }
                    }
                    ui.label(&self.input_dir);
                });

            if ui.button("parse dependencies").clicked() {
                if let Err(e) = self.process() {
                    eprintln!("Error processing: {}", e);
                }
            }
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
        let white_filter_list = files::import_filter(&PathBuf::from(filter_path), "whitelist")?;
        let black_filter_list = files::import_filter(&PathBuf::from(filter_path), "blacklist")?;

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

fn main() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "Dependency Processor",
        options,
        Box::new(|cc| Box::new(App::new(cc))),
    )
}
