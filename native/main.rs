#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[macro_use]
mod language;
mod advisor;
mod ai;
mod background;
mod browser;
mod cv;
mod documents;
#[cfg(all(test, target_os = "linux"))]
mod linux_accessibility;
mod mail;
mod model;
mod private_files;
mod search;
mod sources;
mod store;
mod ui;

use anyhow::{Context, Result};
use directories::ProjectDirs;
use eframe::egui;
use model::Job;

fn run() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some(cv::PDF_WORKER) {
        cv::pdf_worker();
    }
    if std::env::args().any(|s| s == "--check-searxng") {
        return search::smoke();
    }
    let smoke = std::env::args().any(|s| s == "--smoke-test");
    let temp = smoke
        .then(|| private_files::tempdir_in(&std::env::temp_dir(), "jobfinder-smoke-"))
        .transpose()?;
    let dir = if let Some(tmp) = &temp {
        tmp.path().to_owned()
    } else {
        ProjectDirs::from("dev", "JobFAInder", "JobFAInder")
            .context(tr!("No local data folder", "Kein lokales Datenverzeichnis"))?
            .data_local_dir()
            .to_owned()
    };
    language::Preference::load(&dir).activate();
    if !smoke && std::env::args().nth(1).as_deref() == Some("--background") {
        return background::run(&dir);
    }
    let (_claim, db) = background::foreground(&dir)?;
    let mut app = ui::App::new(db, smoke)?;
    app.feeds = Some(dir.join("feeds"));
    // Only now is it certain that no other instance uses the folders.
    if !smoke {
        std::thread::spawn(browser::cleanup);
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180., 800.])
            .with_min_inner_size([850., 590.])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!(
                    "../packaging/windows/jobfinder.png"
                ))
                .context(tr!(
                    "Damaged application icon. Reinstall JobFINDER.",
                    "Das Programmsymbol ist beschädigt. Bitte JobFINDER neu installieren."
                ))?,
            ),
        ..Default::default()
    };
    eframe::run_native(
        "JobFINDER",
        options,
        Box::new(move |cc| {
            ui::style(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
    .map_err(|_| anyhow::anyhow!(tr!("Could not open window. Check your desktop session and graphics driver.", "Das Fenster konnte nicht geöffnet werden. Bitte die grafische Sitzung und den Grafiktreiber prüfen.")))
}

fn main() -> std::process::ExitCode {
    if let Err(err) = run() {
        // An underlying SQLite or JSON error can contain local paths or saved text.
        eprintln!("{err}");
        if !std::env::args().any(|s| s.starts_with("--")) {
            rfd::MessageDialog::new()
                .set_title("JobFINDER")
                .set_level(rfd::MessageLevel::Error)
                .set_description(err.to_string())
                .show();
        }
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
