use super::*;

const FILTER: &str = "Arbeitgeber nach Name oder Branche filtern";

fn open(path: &std::path::Path, size: Vec2) -> Result<(App, egui::Context)> {
    let mut app = App::new(Store::open(path)?, false)?;
    app.new_name = "Test".into();
    app.create()?;
    app.finder.sample_probe = Some(|_, _| Ok("Gefunden".into()));
    let ctx = egui::Context::default();
    style(&ctx);
    ctx.style_mut(|s| {
        s.animation_time = 0.;
        s.scroll_animation = egui::style::ScrollAnimation::none();
    });
    app.open_page(Page::Search);
    settled(&mut app, &ctx, size);
    tab_to(&mut app, &ctx, size, "Arbeitgeber wählen");
    press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
    let heading = focused(&ctx, &settled(&mut app, &ctx, size)).2;
    assert!(heading.starts_with("Arbeitgeber auswählen"), "{heading}");
    press(&mut app, &ctx, size, Modifiers::NONE, Key::Tab);
    assert_eq!(focused(&ctx, &settled(&mut app, &ctx, size)).2, FILTER);
    Ok((app, ctx))
}

fn choice(index: usize) -> String {
    let (name, sector, ..) = sources::EMPLOYERS[index];
    format!("{name} · {sector}")
}

fn board(index: usize) -> Source {
    let (_, _, platform, id) = sources::EMPLOYERS[index];
    Source::new(platform, id)
}

#[test]
fn adding_an_employer_moves_to_the_next_unused_board_or_the_filter() -> Result<()> {
    for size in [NORMAL, MINIMUM, ZOOMED] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = open(dir.path(), size)?;
        app.w.profile.sources.push(board(1));
        tab_to(&mut app, &ctx, size, &choice(0));
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        finish(&mut app)?;
        // Draw the reply first. It may have arrived after the key release.
        settled(&mut app, &ctx, size);
        assert_eq!(app.db.load(app.id)?.profile.sources, [board(1), board(0)]);
        assert_eq!(focused(&ctx, &settled(&mut app, &ctx, size)).2, choice(2));
        let button = ctx
            .read_response(ctx.memory(|m| m.focused()).unwrap())
            .unwrap();
        assert_eq!(button.interact_rect, button.rect, "{size:?}");
        press(&mut app, &ctx, size, Modifiers::SHIFT, Key::Tab);
        // Shift-Tab is resolved in the following pass, before scrolling.
        settled(&mut app, &ctx, size);
        let filter = focused(&ctx, &settled(&mut app, &ctx, size));
        assert_eq!(filter.2, FILTER);
        output(
            &mut app,
            &ctx,
            size,
            vec![Input::Text(sources::EMPLOYERS[2].0.into())],
        );
        tab_to(&mut app, &ctx, size, &choice(2));
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Space);
        finish(&mut app)?;
        settled(&mut app, &ctx, size);
        assert_eq!(
            app.db.load(app.id)?.profile.sources,
            [board(1), board(0), board(2)]
        );
        assert_eq!(focused(&ctx, &settled(&mut app, &ctx, size)), filter);
    }
    Ok(())
}

#[test]
fn showing_more_employers_focuses_the_first_new_choice() -> Result<()> {
    for size in [NORMAL, MINIMUM, ZOOMED] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = open(dir.path(), size)?;
        for _ in 0..2 {
            tab_to(&mut app, &ctx, size, "Weitere Arbeitgeber anzeigen");
            let tree = nodes(&settled(&mut app, &ctx, size));
            let next = (0..sources::EMPLOYERS.len())
                .find(|&n| {
                    !tree
                        .values()
                        .any(|node| node.label() == Some(choice(n).as_str()))
                })
                .unwrap();
            assert!(next > 0);
            press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
            assert_eq!(
                focused(&ctx, &settled(&mut app, &ctx, size)).2,
                choice(next),
                "{size:?}"
            );
        }
        assert!(!app.busy() && app.w.profile.sources.is_empty());
    }
    Ok(())
}

#[test]
fn finishing_a_board_check_never_interrupts_typing_elsewhere() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let size = ZOOMED;
    let (mut app, ctx) = open(dir.path(), size)?;
    tab_to(&mut app, &ctx, size, &choice(0));
    // Keep the worker's actual reply until the user has left the button.
    let key = |pressed| Input::Key {
        key: Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    output(&mut app, &ctx, size, vec![key(true)]);
    let (send, wait) = std::sync::mpsc::channel();
    let pending = app.pending.replace(wait).unwrap();
    output(&mut app, &ctx, size, vec![key(false)]);
    press(&mut app, &ctx, size, Modifiers::SHIFT, Key::Tab);
    let filter = focused(&ctx, &settled(&mut app, &ctx, size));
    assert_eq!(filter.2, FILTER);
    output(&mut app, &ctx, size, vec![Input::Text("Bildung".into())]);
    send.send(pending.recv_timeout(Duration::from_secs(5))?)
        .unwrap();
    finish(&mut app)?;
    let out = settled(&mut app, &ctx, size);
    assert_eq!(focused(&ctx, &out), filter);
    assert_eq!(nodes(&out)[&filter.0].value(), Some("Bildung"));
    assert_eq!(app.db.load(app.id)?.profile.sources, [board(0)]);
    Ok(())
}

#[test]
fn clearing_the_employer_filter_returns_to_the_edit() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let size = ZOOMED;
    let (mut app, ctx) = open(dir.path(), size)?;
    output(
        &mut app,
        &ctx,
        size,
        vec![Input::Text("KeinMusterbetriebImVerzeichnis".into())],
    );
    tab_to(&mut app, &ctx, size, "Auswahl zurücksetzen");
    press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
    let out = settled(&mut app, &ctx, size);
    assert_eq!(focused(&ctx, &out).2, FILTER);
    assert_eq!(find(&out, FILTER).unwrap().value().unwrap_or_default(), "");
    assert!(!app.busy() && app.w.profile.sources.is_empty());
    Ok(())
}
