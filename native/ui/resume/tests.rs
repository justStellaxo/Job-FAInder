//! Focused resume checks with synthetic profile data and pointer events.
use super::*;
use egui::{Context, Event as Input, Pos2, RawInput, Rect, Shape};

const NORMAL: [f32; 2] = [1180., 800.];
const SAMPLE: &str = "Entwicklung in Rust und Python. Kenntnisse in SQL, Git und Linux.";

fn profile(path: &Path) -> Result<(App, Context)> {
    let mut app = App::new(Store::open(path)?, false)?;
    app.new_name = "Testprofil".into();
    app.create()?;
    app.page = Page::Resume;
    let ctx = Context::default();
    ctx.enable_accesskit();
    style(&ctx);
    Ok((app, ctx))
}

fn frame(app: &mut App, ctx: &Context, size: [f32; 2], events: Vec<Input>) -> Vec<(String, Pos2)> {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size.into())),
        events,
        ..Default::default()
    };
    let out = ctx.run(input, |ctx| app.render(ctx));
    assert!(app.error.is_empty(), "{}", app.error);
    out.shapes
        .into_iter()
        .filter_map(|s| {
            let Shape::Text(t) = s.shape else { return None };
            let rect = t.visual_bounding_rect();
            let text = t.galley.text();
            if rect.is_positive() {
                assert!(
                    rect.left() >= s.clip_rect.left() - 1.
                        && rect.right() <= s.clip_rect.right() + 1.,
                    "{text} at {size:?}"
                );
            }
            Some((text.to_owned(), rect.center()))
        })
        .collect()
}

fn press(app: &mut App, ctx: &Context, label: &str) {
    let items = frame(app, ctx, NORMAL, vec![]);
    let pos = items
        .iter()
        .find(|(s, _)| s == label)
        .unwrap_or_else(|| panic!("{label} missing: {items:?}"))
        .1;
    let button = |pressed| Input::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(
        app,
        ctx,
        NORMAL,
        vec![Input::PointerMoved(pos), button(true)],
    );
    frame(app, ctx, NORMAL, vec![button(false)]);
}

#[test]
fn primary_action_is_visible_in_the_minimum_window_at_double_zoom() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = profile(dir.path())?;
    let size = [425., 295.];
    for (cv, action) in [("", "Lebenslauf laden"), (SAMPLE, "Lebenslauf ersetzen")] {
        app.w.profile.cv = cv.into();
        frame(&mut app, &ctx, size, vec![]);
        let shown = frame(&mut app, &ctx, size, vec![]);
        let pos = shown.iter().find(|(s, _)| s == action).expect(action).1;
        assert!(Rect::from_min_size(Pos2::ZERO, size.into()).contains(pos));
    }
    Ok(())
}

#[test]
fn shared_passage_shown_once_with_independent_choices_and_unchanged_cv() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = profile(dir.path())?;
    let empty = frame(&mut app, &ctx, NORMAL, vec![]);
    assert!(empty.iter().any(|(s, _)| s == "Lebenslauf laden"));
    assert!(!empty.iter().any(|(s, _)| s == REMOVE_CV));
    app.w.profile.cv = SAMPLE.into();
    press(&mut app, &ctx, "Kenntnisse prüfen");
    for width in [425., 850., 1180.] {
        frame(&mut app, &ctx, [width, 800.], vec![]);
        let shown = frame(&mut app, &ctx, [width, 800.], vec![]);
        for caption in [
            SAMPLE,
            "Rust",
            "Python",
            "SQL",
            "Git",
            "Linux",
            "Lebenslauf ersetzen",
            "Ausgelesener Text",
        ] {
            assert_eq!(
                shown.iter().filter(|(s, _)| s == caption).count(),
                1,
                "{caption} at {width}"
            );
        }
    }
    press(&mut app, &ctx, "SQL");
    assert_eq!(app.w.profile.confirmed, ["SQL"]);
    press(
        &mut app,
        &ctx,
        "Alle erkannten Kenntnisse bestätigen (4 offen)",
    );
    assert_eq!(
        app.w.profile.confirmed,
        ["SQL", "Rust", "Python", "Git", "Linux"]
    );
    press(&mut app, &ctx, "Python");
    drop(app);
    let restored = App::new(Store::open(dir.path())?, false)?;
    assert_eq!(restored.w.profile.cv, SAMPLE);
    assert_eq!(
        restored.w.profile.confirmed,
        ["SQL", "Rust", "Git", "Linux"]
    );
    Ok(())
}

#[test]
fn later_manual_skill_shares_its_passage_without_merging_distinct_quotes() {
    let found = vec![
        ("Rust".to_owned(), "Rust und Weben".to_owned()),
        ("SQL".to_owned(), "SQL im Team".to_owned()),
        ("Weben".to_owned(), "Rust und Weben".to_owned()),
    ];
    let groups = source_groups(&found);
    assert_eq!(groups.len(), 2);
    assert_eq!(
        groups[0],
        ("Rust und Weben", vec![&found[0].0, &found[2].0])
    );
    assert_eq!(groups[1], ("SQL im Team", vec![&found[1].0]));
}

#[test]
fn cancelling_or_leaving_disarms_optional_deletion_choices() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = profile(dir.path())?;
    app.w.profile.cv = SAMPLE.into();
    for leave in [false, true] {
        press(&mut app, &ctx, REMOVE_CV);
        press(
            &mut app,
            &ctx,
            "Auch exportierte und übergebene Fassungen entfernen",
        );
        press(
            &mut app,
            &ctx,
            "Auch Zeugnisse und andere Anlagen des Profils entfernen",
        );
        assert!(app.confirm_delete && app.erase.versions && app.erase.documents);
        if leave {
            app.open_page(Page::Search);
            app.open_page(Page::Resume);
            frame(&mut app, &ctx, NORMAL, vec![]);
        } else {
            press(&mut app, &ctx, "Abbrechen");
        }
        assert!(!app.confirm_delete && !app.erase.versions && !app.erase.documents);
        assert_eq!(app.w.profile.cv, SAMPLE);
    }
    Ok(())
}

#[test]
fn returning_to_resume_cannot_confirm_an_earlier_attachment_deletion() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = profile(dir.path())?;
    let file = app.db.add_file(
        app.id,
        "Zeugnis.pdf",
        &documents::pdf("Zeugnis", "Beispiel")?,
    )?;
    let id = file.id;
    app.w.profile.documents.push(file);
    app.persist_profile()?;
    press(&mut app, &ctx, "Anlagen (1)");
    press(&mut app, &ctx, "Löschen");
    assert_eq!(app.apply.resume.remove, Some(id));
    app.open_page(Page::Search);
    app.open_page(Page::Resume);
    assert_eq!(app.apply.resume.remove, None);
    press(&mut app, &ctx, "Anlagen (1)");
    let list = frame(&mut app, &ctx, NORMAL, vec![]);
    assert!(list.iter().any(|(s, _)| s == "Löschen"));
    assert_eq!(app.apply.resume.remove, None);
    assert!(!list.iter().any(|(s, _)| s == "Endgültig löschen"));
    assert_eq!(app.db.load(app.id)?.profile.documents[0].id, id);
    Ok(())
}
