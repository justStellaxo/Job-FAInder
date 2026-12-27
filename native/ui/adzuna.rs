//! Attribution for stored ads and salary estimates. See docs/adzuna.md for asset sources.

use super::*;
use sources::adzuna::ESTIMATE;

const LOGO: &[u8] = include_bytes!("../data/adzuna.png");
const ICON: &[u8] = include_bytes!("../data/adzuna-brandmark.png");
const JOBSWORTH: &str = "https://www.adzuna.co.uk/jobs/salary-predictor.html";
const HINT: &str = "Salary estimate powered by Adzuna Jobsworth";

fn link(response: egui::Response, url: &str, hint: &str) {
    let link = as_link(response)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hint);
    link.ctx
        .accesskit_node_builder(link.id, |node| node.set_url(url));
    if link.clicked() || link.middle_clicked() {
        link.ctx.open_url(egui::OpenUrl::new_tab(url));
    }
}

fn image_link(ui: &mut Ui, png: &[u8], name: &str, url: &str, hint: &str) {
    let id = egui::Id::new(("adzuna", name));
    let texture = ui
        .data(|d| d.get_temp::<egui::TextureHandle>(id))
        .unwrap_or_else(|| {
            let icon = eframe::icon_data::from_png_bytes(png).expect("embedded Adzuna PNG");
            let size = [icon.width as usize, icon.height as usize];
            let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
            let texture = ui
                .ctx()
                .load_texture(name, image, egui::TextureOptions::LINEAR);
            ui.data_mut(|d| d.insert_temp(id, texture.clone()));
            texture
        });
    // Both PNGs are double size. Preserve the minimum pixel dimensions when zooming out.
    let size = texture.size_vec2() * (0.5 / ui.ctx().pixels_per_point().min(1.));
    let image = egui::Image::new((texture.id(), size))
        .alt_text(name)
        .sense(egui::Sense::click());
    link(ui.add(image), url, hint);
}

pub(super) fn logo(ui: &mut Ui, country: &str) {
    let url = match country {
        "de" => "https://www.adzuna.de",
        "at" => "https://www.adzuna.at",
        "ch" => "https://www.adzuna.ch",
        _ => "https://www.adzuna.co.uk",
    };
    image_link(ui, LOGO, "Jobs by Adzuna", url, url);
}

pub(super) fn attribution(ui: &mut Ui, job: &Job, board: Option<&Source>) {
    if job.source != "Adzuna" {
        return;
    }
    let country = board
        .filter(|s| s.name == "Adzuna")
        .map_or("", |s| s.board.as_str());
    ui.horizontal_wrapped(|ui| {
        logo(ui, country);
        if job.details.salary.starts_with(ESTIMATE) {
            image_link(ui, ICON, "Adzuna Jobsworth", JOBSWORTH, HINT);
            link(design::link(ui, "Adzuna Jobsworth"), JOBSWORTH, HINT);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, OutputCommand, RawInput};

    #[test]
    fn logo_and_estimate_links_open_provider_pages() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let board = Source::new("Adzuna", "at");
        let mut job = Job {
            source: "Adzuna".into(),
            ..Default::default()
        };
        job.details.salary = format!("{ESTIMATE}35000 EUR / Jahr");
        let frame = |job: &Job, events| {
            ctx.run(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        attribution(ui, job, Some(&board));
                    });
                },
            )
            .platform_output
        };
        let links = |job: &Job| {
            let update = frame(job, vec![]).accesskit_update.unwrap();
            let mut bounds: Vec<_> = update
                .nodes
                .iter()
                .filter(|(_, node)| node.role() == accesskit::Role::Link)
                .map(|(_, node)| node.bounds().unwrap())
                .collect();
            bounds.sort_by(|a, b| a.x0.total_cmp(&b.x0));
            bounds
        };
        let areas = links(&job);
        assert_eq!(areas.len(), 3);
        assert!(areas[0].width() >= 116. && areas[0].height() >= 23.);
        assert!(areas[1].width() >= 20. && areas[1].height() >= 20.);
        for (area, url) in areas
            .iter()
            .zip(["https://www.adzuna.at", JOBSWORTH, JOBSWORTH])
        {
            let pos = egui::pos2(
                (area.x0 + area.x1) as f32 * 0.5,
                (area.y0 + area.y1) as f32 * 0.5,
            );
            let button = |pressed| Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(&job, vec![Event::PointerMoved(pos), button(true)]);
            let output = frame(&job, vec![button(false)]);
            assert!(
                matches!(output.commands.as_slice(), [OutputCommand::OpenUrl(open)] if open.url == url)
            );
        }
        job.details.salary = "35000 EUR / Jahr".into();
        assert_eq!(links(&job).len(), 1);
        job.source = "Demo".into();
        assert!(links(&job).is_empty());
    }
}
