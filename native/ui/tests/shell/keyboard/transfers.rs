//! Returning from an operation must reveal a safe keyboard target.
use super::*;

const IMPORT: &str = "Tabelle (CSV) importieren";
const RESTORE: &str = "Sicherung wiederherstellen";
const REVIEW: &str = "Vor dem Wiederherstellen prüfen";
const BACKUP: &str = "Sicherung aller Profile erstellen";

fn checkpoint(ctx: &egui::Context, out: &FullOutput) -> String {
    let (id, role, label) = focused(ctx, out);
    assert_eq!(role, Role::Label);
    nodes(out)[&id].value().unwrap_or(&label).to_owned()
}

fn settings(dir: &std::path::Path, size: Vec2) -> Result<(App, egui::Context)> {
    let (mut app, ctx) = demo_app(dir)?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    app.navigate(Page::Settings, true);
    assert_eq!(focused(&ctx, &settled(&mut app, &ctx, size)).2, BACKUP);
    Ok((app, ctx))
}

/// Hold the real result until the progress panel has taken keyboard focus.
fn complete(app: &mut App, ctx: &egui::Context, size: Vec2) -> Result<()> {
    let (send, wait) = std::sync::mpsc::channel();
    let pending = app.pending.replace(wait).unwrap();
    let _ = settled(app, ctx, size);
    send.send(pending.recv_timeout(Duration::from_secs(8))?)
        .unwrap();
    finish(app)
}

#[test]
fn closing_the_csv_preview_returns_to_import_at_normal_and_double_size() -> Result<()> {
    for size in [MINIMUM, ZOOMED] {
        for keep in [true, false] {
            let dir = tempfile::tempdir()?;
            let (mut app, ctx) = settings(dir.path(), size)?;
            let path = dir.path().join("Liste.csv");
            std::fs::write(
                &path,
                format!("Stelle;Firma\n{}", "Koch;Meyer\n".repeat(25)),
            )?;
            let before = app.w.entries.len();
            app.read_table(&path)?;
            finish(&mut app)?;
            let button = if keep {
                "Zeilen übernehmen"
            } else {
                "Tabelle verwerfen"
            };
            tab_to(&mut app, &ctx, size, button);
            press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
            finish(&mut app)?;
            let out = settled(&mut app, &ctx, size);
            assert!(app.data.table.is_none());
            assert_eq!(app.w.entries.len(), before + usize::from(keep));
            assert_eq!(focused(&ctx, &out).2, IMPORT);
            assert!(!app.confirm_delete && !app.busy());
            assert!(app.status.contains(if keep {
                "24 Zeilen ausgelassen"
            } else {
                "verworfen"
            }));
            press(&mut app, &ctx, size, Modifiers::SHIFT, Key::Tab);
            assert!(
                focused(&ctx, &settled(&mut app, &ctx, size))
                    .2
                    .ends_with("als CSV exportieren")
            );
        }
    }
    Ok(())
}

#[test]
fn backup_review_starts_on_its_heading_and_cancelling_returns_to_the_picker() -> Result<()> {
    for size in [MINIMUM, ZOOMED] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = settings(dir.path(), size)?;
        let file = dir.path().join("Sicherung.sqlite3");
        app.db.backup(&file)?;
        app.check_backup(&file)?;
        complete(&mut app, &ctx, size)?;
        assert_eq!(checkpoint(&ctx, &settled(&mut app, &ctx, size)), REVIEW);
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Space);
        assert!(!app.data.confirmed);
        tab_to(&mut app, &ctx, size, "Wiederherstellung abbrechen");
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        let out = settled(&mut app, &ctx, size);
        assert_eq!(focused(&ctx, &out).2, RESTORE);
        assert!(!app.data.confirmed && !app.busy());
        assert!(app.status.contains("abgebrochen"));
        assert_eq!(app.w.entries.len(), 3);
    }
    Ok(())
}

#[test]
fn a_changed_restore_candidate_reveals_the_new_comparison_without_consent() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let size = ZOOMED;
    let (mut app, ctx) = settings(dir.path(), size)?;
    let file = dir.path().join("Sicherung.sqlite3");
    app.db.backup(&file)?;
    app.check_backup(&file)?;
    finish(&mut app)?;
    settled(&mut app, &ctx, size);
    tab_to(
        &mut app,
        &ctx,
        size,
        "Aktuelle Daten durch diese Sicherung ersetzen",
    );
    press(&mut app, &ctx, size, Modifiers::NONE, Key::Space);
    assert!(app.data.confirmed);
    app.w.profile.query = "Neue Suche".into();
    app.db.save_profile(app.id, &app.w.profile)?;
    tab_to(&mut app, &ctx, size, "Jetzt wiederherstellen");
    press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
    finish(&mut app)?;
    let out = settled(&mut app, &ctx, size);
    assert!(app.status.contains("erneut prüfen"));
    assert_eq!(app.db.load(app.id)?.profile.query, "Neue Suche");
    assert!(!app.data.confirmed);
    assert_eq!(checkpoint(&ctx, &out), REVIEW);
    Ok(())
}

#[test]
fn after_a_modal_transfer_the_original_backup_or_export_button_is_visible() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let size = ZOOMED;
    let (mut app, ctx) = settings(dir.path(), size)?;
    app.create_backup(&dir.path().join("Sicherung.sqlite3"))?;
    complete(&mut app, &ctx, size)?;
    assert_eq!(focused(&ctx, &settled(&mut app, &ctx, size)).2, BACKUP);
    for (all, label) in [
        (true, "Stellen als CSV exportieren"),
        (
            false,
            "Bewerbungen, Merkliste und „In Arbeit“ als CSV exportieren",
        ),
    ] {
        tab_to(&mut app, &ctx, size, label);
        app.export_csv(&dir.path().join(format!("Test-{all}.csv")), all)?;
        complete(&mut app, &ctx, size)?;
        let out = settled(&mut app, &ctx, size);
        assert_eq!(focused(&ctx, &out).2, label);
    }
    Ok(())
}

#[test]
fn after_importing_an_old_database_the_report_is_in_view() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let size = ZOOMED;
    let (mut app, ctx) = settings(dir.path(), size)?;
    let old = dir.path().join("alt.db");
    rusqlite::Connection::open(&old)?
        .execute_batch(include_str!("../../../../store/legacy_0008.sql"))?;
    app.import_file(&old)?;
    complete(&mut app, &ctx, size)?;
    let out = settled(&mut app, &ctx, size);
    assert_eq!(app.page, Page::Settings);
    assert!(app.status.contains("Bericht prüfen"));
    assert_eq!(checkpoint(&ctx, &out), "Importbericht");
    press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
    assert!(!app.busy() && !app.confirm_delete);
    Ok(())
}

#[test]
fn returning_from_a_failed_read_restores_the_picker_without_losing_the_workspace() -> Result<()> {
    for restore in [false, true] {
        let dir = tempfile::tempdir()?;
        let size = ZOOMED;
        let (mut app, ctx) = settings(dir.path(), size)?;
        let path = dir.path().join("fehlt");
        if restore {
            app.check_backup(&path)?;
        } else {
            app.read_table(&path)?;
        }
        assert!(complete(&mut app, &ctx, size).is_err());
        assert_eq!(
            focused(&ctx, &settled(&mut app, &ctx, size)).2,
            if restore { RESTORE } else { IMPORT }
        );
        assert_eq!(app.w.entries.len(), 3);
        assert!(app.data.table.is_none() && !app.data.confirmed);
    }
    Ok(())
}

#[test]
fn a_restore_with_a_due_schedule_focuses_the_notice_without_opening_a_profile() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let size = ZOOMED;
    let (mut app, ctx) = settings(dir.path(), size)?;
    let file = dir.path().join("geplant.sqlite3");
    crate::ui::tests::backup::scheduled_backup(&file, false)?;
    app.check_backup(&file)?;
    finish(&mut app)?;
    app.data.confirmed = true;
    app.restore_backup()?;
    complete(&mut app, &ctx, size)?;
    let out = settled(&mut app, &ctx, size);
    assert!(app.choosing_profile());
    assert!(checkpoint(&ctx, &out).starts_with("Geplante Suchen bleiben aus"));
    for key in [Key::Enter, Key::Space] {
        press(&mut app, &ctx, size, Modifiers::NONE, key);
        assert!(app.choosing_profile() && !app.busy() && app.live.is_none());
    }
    Ok(())
}

#[test]
fn cancelling_a_pending_csv_read_returns_to_import_without_accepting_the_preview() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let size = ZOOMED;
    let (mut app, ctx) = settings(dir.path(), size)?;
    let path = dir.path().join("Liste.csv");
    std::fs::write(&path, "Stelle;Firma\nKoch;Meyer")?;
    app.read_table(&path)?;
    let (send, wait) = std::sync::mpsc::channel();
    let pending = app.pending.replace(wait).unwrap();
    let out = settled(&mut app, &ctx, size);
    assert_eq!(focused(&ctx, &out).2, "Vorgang abbrechen");
    press(&mut app, &ctx, size, Modifiers::NONE, Key::Escape);
    send.send(pending.recv_timeout(Duration::from_secs(8))?)
        .unwrap();
    finish(&mut app)?;
    let out = settled(&mut app, &ctx, size);
    assert!(app.status.contains("abgebrochen"));
    assert!(app.data.table.is_none());
    assert_eq!(focused(&ctx, &out).2, IMPORT);
    assert_eq!(app.db.load(app.id)?.entries.len(), 3);
    Ok(())
}

#[test]
fn a_new_csv_preview_returns_to_the_column_that_was_remapped() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let size = MINIMUM;
    let (mut app, ctx) = settings(dir.path(), size)?;
    let path = dir.path().join("Liste.csv");
    std::fs::write(&path, "Stelle;Firma;Einsatzort\nKoch;Meyer;Wien")?;
    app.read_table(&path)?;
    complete(&mut app, &ctx, size)?;
    let out = settled(&mut app, &ctx, size);
    assert_eq!(focused(&ctx, &out).2, IMPORT);
    let id = tab_to(&mut app, &ctx, size, "Ort");
    let out = settled(&mut app, &ctx, size);
    assert_eq!(nodes(&out)[&id].value(), Some("Nicht übernehmen"));
    press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
    press_at(&mut app, &ctx, size, "Einsatzort");
    finish(&mut app)?;
    let out = settled(&mut app, &ctx, size);
    assert_eq!(focused(&ctx, &out), (id, Role::ComboBox, "Ort".into()));
    assert_eq!(nodes(&out)[&id].value(), Some("Einsatzort"));
    assert_eq!(app.status, "Vorschau aktualisiert");
    assert_eq!(app.db.load(app.id)?.entries.len(), 3);
    Ok(())
}

#[test]
fn secondary_settings_open_only_on_request_and_keep_the_profile_name() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let size = egui::vec2(1180., 4000.);
    let (mut app, ctx) = settings(dir.path(), size)?;
    ctx.style_mut(|s| s.animation_time = 0.);
    let sections = [
        (
            "Daten aus der früheren Version",
            "Alte Datenbank importieren",
        ),
        ("Weiteres Suchprofil anlegen", "Neuer Profilname"),
        ("Version und Lizenz", "Nach neuer Version suchen"),
    ];
    for (title, control) in sections {
        let out = settled(&mut app, &ctx, size);
        assert!(find(&out, control).is_none());
        assert_eq!(find(&out, title).unwrap().is_expanded(), Some(false));
        press_at(&mut app, &ctx, size, title);
        let out = settled(&mut app, &ctx, size);
        assert_eq!(find(&out, title).unwrap().is_expanded(), Some(true));
        assert!(find(&out, control).is_some());
        if control == "Neuer Profilname" {
            press_at(&mut app, &ctx, size, control);
            output(&mut app, &ctx, size, vec![Input::Text("Studio".into())]);
        }
        press_at(&mut app, &ctx, size, title);
        assert!(find(&settled(&mut app, &ctx, size), control).is_none());
    }
    press_at(&mut app, &ctx, size, sections[1].0);
    let out = settled(&mut app, &ctx, size);
    assert_eq!(
        find(&out, "Neuer Profilname").unwrap().value(),
        Some("Studio")
    );
    assert_eq!(app.profiles.len(), 1);
    assert!(!app.busy());
    Ok(())
}
