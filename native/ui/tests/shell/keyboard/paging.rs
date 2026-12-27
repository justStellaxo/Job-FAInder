use super::*;

fn save_list(dir: &std::path::Path, count: u32) -> Result<()> {
    let mut w = Workspace::default();
    w.profile.name = "Technik".into();
    for n in 1..=count {
        let job = Job {
            id: format!("t{n:02}"),
            source: "Manuell".into(),
            title: format!("Technik {n:02}"),
            company: format!("Team {n:02}"),
            ..Default::default()
        };
        let key = w.add(job, None).unwrap();
        w.entries.get_mut(&key).unwrap().status = "Merkliste".into();
    }
    let mut db = Store::open(dir)?;
    let id = db.create(&w.profile)?;
    db.save_entries(id, &w, w.entries.keys())?;
    Ok(())
}

#[test]
fn continuous_keyboard_paging_preserves_direction_and_reaches_the_first_row_at_each_end()
-> Result<()> {
    for page in [Page::Results, Page::Applications] {
        let dir = tempfile::tempdir()?;
        save_list(dir.path(), 45)?;
        for size in [MINIMUM, ZOOMED] {
            let mut app = App::new(Store::open(dir.path())?, false)?;
            app.open_page(page);
            let ctx = egui::Context::default();
            style(&ctx);
            ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
            settled(&mut app, &ctx, size);
            let forward = tab_to(&mut app, &ctx, size, "Weitere");
            press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
            let focus = focused(&ctx, &settled(&mut app, &ctx, size));
            assert_eq!(app.filter.page, 1);
            assert_eq!(
                focus,
                (forward, Role::Button, "Weitere".into()),
                "{page:?} {size:?}"
            );

            press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
            let first = focused(&ctx, &settled(&mut app, &ctx, size));
            assert_eq!(app.filter.page, 2);
            assert_eq!((first.1, first.2.as_str()), (Role::Link, "Technik 41"));
            press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
            let selected = app.selected.as_ref().unwrap();
            assert_eq!(app.w.entries[selected].job.title, "Technik 41");
            assert_eq!(
                focused(&ctx, &settled(&mut app, &ctx, size)).2,
                "← Zur Liste"
            );
            press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
            assert_eq!(focused(&ctx, &settled(&mut app, &ctx, size)), first);

            press(&mut app, &ctx, size, Modifiers::SHIFT, Key::Tab);
            let back = focused(&ctx, &settled(&mut app, &ctx, size));
            assert_eq!((back.1, back.2.as_str()), (Role::Button, "Vorherige"));
            press(&mut app, &ctx, size, Modifiers::NONE, Key::Space);
            assert_eq!(focused(&ctx, &settled(&mut app, &ctx, size)), back);
            assert_eq!(app.filter.page, 1);
            press(&mut app, &ctx, size, Modifiers::NONE, Key::Space);
            let first = focused(&ctx, &settled(&mut app, &ctx, size));
            assert_eq!(app.filter.page, 0);
            assert_eq!((first.1, first.2.as_str()), (Role::Link, "Technik 01"));
            assert!(app.selected.is_none());
        }
    }
    Ok(())
}

#[test]
fn paging_back_from_the_next_posting_reveals_the_first_row_after_a_long_scroll() -> Result<()> {
    for (page, next) in [
        (Page::Results, "Nächste Stelle"),
        (Page::Applications, "Nächster Eintrag"),
    ] {
        let dir = tempfile::tempdir()?;
        save_list(dir.path(), 25)?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.open_page(page);
        let ctx = egui::Context::default();
        style(&ctx);
        ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        let size = MINIMUM;
        settled(&mut app, &ctx, size);
        tab_to(&mut app, &ctx, size, "Technik 20");
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        assert_eq!(
            app.w.entries[app.selected.as_ref().unwrap()].job.title,
            "Technik 20"
        );
        tab_to(&mut app, &ctx, size, next);
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        assert_eq!(
            app.w.entries[app.selected.as_ref().unwrap()].job.title,
            "Technik 21"
        );
        assert_eq!(
            focused(&ctx, &settled(&mut app, &ctx, size)).2,
            "← Zur Liste"
        );
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        assert_eq!(
            focused(&ctx, &settled(&mut app, &ctx, size)).2,
            "Technik 21"
        );
        press(&mut app, &ctx, size, Modifiers::SHIFT, Key::Tab);
        let previous = focused(&ctx, &settled(&mut app, &ctx, size));
        assert_eq!(previous.2, "Vorherige");
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        settled(&mut app, &ctx, size);
        assert_eq!(app.filter.page, 0);
        let first = focused(&ctx, &settled(&mut app, &ctx, size));
        assert_eq!(first.2, "Technik 01");
        assert!(app.selected.is_none());
    }
    Ok(())
}

fn browse_hint_pages(
    app: &mut App,
    ctx: &egui::Context,
    size: Vec2,
    role: Role,
    start: &str,
    end: &str,
) {
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    settled(app, ctx, size);
    let forward = tab_to(app, ctx, size, "Weitere Hinweise");
    let mut button = (forward, Role::Button, "Weitere Hinweise".to_string());
    for (key, first) in [(Key::Enter, end), (Key::Space, start)] {
        press(app, ctx, size, Modifiers::NONE, key);
        assert_eq!(focused(ctx, &settled(app, ctx, size)), button);
        press(app, ctx, size, Modifiers::NONE, key);
        let out = settled(app, ctx, size);
        let (id, actual, label) = focused(ctx, &out);
        assert_eq!(actual, role);
        let tree = nodes(&out);
        let caption = if label.is_empty() {
            tree[&id].value().unwrap()
        } else {
            &label
        };
        assert_eq!(caption, first);
        if role == Role::Label {
            // At either end a third key press must not import or discard the CSV.
            press(app, ctx, size, Modifiers::NONE, key);
            assert_eq!(focused(ctx, &settled(app, ctx, size)).0, id);
            assert!(!app.busy());
        }
        if first == end {
            press(app, ctx, size, Modifiers::SHIFT, Key::Tab);
            button = focused(ctx, &settled(app, ctx, size));
            assert_eq!(
                (button.1, button.2.as_str()),
                (Role::Button, "Vorherige Hinweise")
            );
        }
    }
}

#[test]
fn monthly_hint_pages_keep_direction_then_focus_the_first_missing_item() -> Result<()> {
    for size in [MINIMUM, ZOOMED] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        for n in 1..=45 {
            let title = format!("Stelle {n:02}");
            app.w.entries.insert(
                title.clone(),
                Entry {
                    job: Job {
                        title,
                        company: "Werk".into(),
                        source: "Manuell".into(),
                        ..Default::default()
                    },
                    status: "Beworben".into(),
                    applied_on: "2026-11-02".into(),
                    channel: "Portal".into(),
                    ..Default::default()
                },
            );
        }
        app.open_page(Page::Report);
        browse_hint_pages(
            &mut app,
            &ctx,
            size,
            Role::Link,
            "Stelle 01 · Werk: Fundort",
            "Stelle 41 · Werk: Fundort",
        );
        assert_eq!(app.page, Page::Report);
        assert!(app.selected.is_none());
    }
    Ok(())
}

#[test]
fn csv_hint_pages_keep_direction_without_importing_or_discarding_rows() -> Result<()> {
    for size in [MINIMUM, ZOOMED] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        let path = dir.path().join("Liste.csv");
        std::fs::write(
            &path,
            format!("Stelle;Firma\n{}", "Koch;Meyer\n".repeat(25)),
        )?;
        let before = app.w.entries.len();
        app.open_page(Page::Settings);
        app.read_table(&path)?;
        finish(&mut app)?;
        browse_hint_pages(
            &mut app,
            &ctx,
            size,
            Role::Label,
            "Zeile 3 · ausgelassen · doppelt mit Zeile 2",
            "Zeile 23 · ausgelassen · doppelt mit Zeile 2",
        );
        assert_eq!(app.w.entries.len(), before);
        let out = settled(&mut app, &ctx, size);
        assert!(find(&out, "Zeilen übernehmen").is_some());
        assert!(find(&out, "Tabelle verwerfen").is_some());
    }
    Ok(())
}
