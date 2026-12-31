use super::*;
use accesskit::{Node, NodeId, Role};
use egui::{FullOutput, Vec2};
use std::collections::HashMap;

const NORMAL: Vec2 = egui::vec2(1180., 800.);
const MINIMUM: Vec2 = egui::vec2(850., 590.);
/// The minimum window at 200 % text size.
pub(super) const ZOOMED: Vec2 = egui::vec2(425., 295.);
/// More steps than any page has controls.
const MAX_TABS: usize = 300;

pub(super) fn output(
    app: &mut App,
    ctx: &egui::Context,
    size: Vec2,
    events: Vec<Input>,
) -> FullOutput {
    ctx.enable_accesskit();
    let modifiers = events
        .iter()
        .find_map(|e| match e {
            Input::Key { modifiers, .. } => Some(*modifiers),
            _ => None,
        })
        .unwrap_or_default();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        modifiers,
        ..Default::default()
    };
    ctx.run(input, |ctx| app.render(ctx))
}

fn press(app: &mut App, ctx: &egui::Context, size: Vec2, modifiers: Modifiers, key: Key) {
    for pressed in [true, false] {
        let event = Input::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        output(app, ctx, size, vec![event]);
    }
}

fn nodes(out: &FullOutput) -> HashMap<NodeId, Node> {
    let update = out.platform_output.accesskit_update.as_ref().unwrap();
    update.nodes.iter().cloned().collect()
}

fn name(tree: &HashMap<NodeId, Node>, node: &Node) -> String {
    let linked = node
        .labelled_by()
        .iter()
        .filter_map(|id| tree.get(id)?.value())
        .collect::<Vec<_>>()
        .join(" ");
    if linked.is_empty() {
        node.label().unwrap_or_default().into()
    } else {
        linked
    }
}

pub(super) fn find(out: &FullOutput, text: &str) -> Option<Node> {
    let tree = nodes(out);
    let mut found: Vec<_> = tree
        .values()
        .filter(|n| n.role() != Role::Label && name(&tree, n).starts_with(text))
        .collect();
    found.sort_by_key(|n| name(&tree, n).len());
    found.first().map(|n| (*n).clone())
}

pub(super) fn screen(app: &mut App, ctx: &egui::Context) -> FullOutput {
    // The first frame may still measure, for example a panel that grows.
    output(app, ctx, NORMAL, vec![]);
    output(app, ctx, NORMAL, vec![])
}

fn press_named(app: &mut App, ctx: &egui::Context, text: &str) {
    press_at(app, ctx, NORMAL, text);
}

pub(super) fn press_at(app: &mut App, ctx: &egui::Context, size: Vec2, text: &str) {
    press_output(app, ctx, size, text);
}

/// Inspect the command produced by the click without touching the system clipboard.
pub(super) fn press_output(
    app: &mut App,
    ctx: &egui::Context,
    size: Vec2,
    text: &str,
) -> FullOutput {
    output(app, ctx, size, vec![]);
    let node =
        find(&output(app, ctx, size, vec![]), text).unwrap_or_else(|| panic!("{text} missing"));
    let b = node.bounds().unwrap();
    let pos = Pos2::new((b.x0 + b.x1) as f32 / 2., (b.y0 + b.y1) as f32 / 2.);
    let button = |pressed| Input::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    output(app, ctx, size, vec![Input::PointerMoved(pos), button(true)]);
    output(app, ctx, size, vec![button(false)])
}

pub(super) fn demo_app(dir: &std::path::Path) -> Result<(App, egui::Context)> {
    let mut app = App::new(Store::open(dir)?, false)?;
    app.new_name = "Test".into();
    app.create()?;
    app.w.profile.query = "Rust".into();
    app.w.profile.cv = "Beispiel\nRust und SQL".into();
    app.search(vec![Source::new("Demo", "")])?;
    finish(&mut app)?;
    let ctx = egui::Context::default();
    style(&ctx);
    Ok((app, ctx))
}

#[test]
fn arrows_in_controls_and_history_have_glyphs() {
    let ctx = egui::Context::default();
    style(&ctx);
    let _ = ctx.run(Default::default(), |ctx| {
        ctx.fonts(|fonts| assert!(fonts.has_glyphs(&egui::FontId::proportional(14.), "←→")));
    });
}

type State = (String, Box<dyn Fn(&mut App)>);

/// Every state of the shell, the job details and the resume page.
fn states(app: &mut App) -> Vec<State> {
    let key = app
        .w
        .entries
        .iter()
        .find(|(_, e)| e.job.title == "Rust Developer")
        .unwrap()
        .0
        .clone();
    let e = app.w.entries.get_mut(&key).unwrap();
    e.job.url = "https://job-boards.greenhouse.io/example/jobs/123".into();
    e.job.id = "Greenhouse:example:123".into();
    e.job.source = "Greenhouse".into();
    e.board = Some(Source::new("Greenhouse", "example"));
    e.follow_up = "2020-01-02".into();
    e.draft = "Rust und SQL".into();
    e.activity.push(Activity {
        time: "2026-01-01 10:00".into(),
        text: "Neu → Merkliste".into(),
    });
    e.versions.push(Version {
        file: None,
        time: "2026-01-01 10:00".into(),
        label: "Word-Export".into(),
        text: "Rust".into(),
    });
    app.token = "test".into();
    let mut list: Vec<State> = vec![];
    for &stage in STAGES {
        let key = key.clone();
        list.push((
            stage.into(),
            Box::new(move |app: &mut App| {
                app.w.entries.get_mut(&key).unwrap().status = stage.into();
                app.select(Some(key.clone()));
                app.approved = true;
                app.correction =
                    (stage == "Beworben").then(|| details::Correction::new(&app.w, &key, "Neu"));
            }),
        ));
    }
    list.push((
        "Lebenslauf".into(),
        Box::new(|app: &mut App| {
            app.select(None);
            app.page = Page::Resume;
        }),
    ));
    list
}

pub(super) fn unnamed(out: &FullOutput) -> Vec<(Role, Option<String>)> {
    let tree = nodes(out);
    tree.values()
        .filter(|n| {
            matches!(
                n.role(),
                Role::TextInput
                    | Role::MultilineTextInput
                    | Role::PasswordInput
                    | Role::ComboBox
                    | Role::Button
                    | Role::CheckBox
                    | Role::Link
            )
        })
        .filter(|n| name(&tree, n).trim().is_empty())
        .map(|n| (n.role(), n.value().map(Into::into)))
        .collect()
}

#[test]
fn accesskit_tree_names_every_control() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    assert_eq!(unnamed(&screen(&mut app, &ctx)), vec![]);
    let first = screen(&mut app, &ctx);
    assert_eq!(find(&first, "Profilname").unwrap().role(), Role::TextInput);
    drop(app);

    let (mut app, ctx) = demo_app(dir.path())?;
    for (state, apply) in states(&mut app) {
        apply(&mut app);
        let out = screen(&mut app, &ctx);
        assert_eq!(unnamed(&out), vec![], "{state}");
        if state == "Lebenslauf" {
            continue;
        }
        assert_eq!(find(&out, "Originalanzeige").unwrap().role(), Role::Link);
        let combo = find(&out, "Status").unwrap();
        assert_eq!(combo.role(), Role::ComboBox);
        assert_eq!(combo.value(), Some(state.as_str()));
        #[cfg(target_os = "linux")]
        assert_eq!(combo.description(), Some(state.as_str()));
        for label in ["Notizen", "Wiedervorlage (JJJJ", "Eigener Entwurf"] {
            assert!(
                matches!(
                    find(&out, label).unwrap().role(),
                    Role::TextInput | Role::MultilineTextInput
                ),
                "{state}: {label}"
            );
        }
    }
    app.select(None);
    for &(page, label) in PAGES {
        app.page = page;
        let out = screen(&mut app, &ctx);
        let current = find(&out, label).unwrap();
        assert_eq!(current.toggled(), Some(accesskit::Toggled::True));
        assert_eq!(unnamed(&out), vec![], "{label}");
    }
    app.status = "Gespeichert".into();
    let tree = nodes(&screen(&mut app, &ctx));
    // The inline text run also contains "Gespeichert". Track the live
    // label itself so the check does not depend on map iteration order.
    let status_id = tree
        .iter()
        .find(|(_, n)| {
            n.value() == Some("Gespeichert") && n.live() == Some(accesskit::Live::Polite)
        })
        .expect("Status mit aktiver Sprachausgabe")
        .0;
    app.status.clear();
    let ready = nodes(&screen(&mut app, &ctx));
    assert_eq!(ready[status_id].value(), Some("Bereit"));
    assert_eq!(ready[status_id].live(), Some(accesskit::Live::Polite));
    app.error = "Test".into();
    let tree = nodes(&screen(&mut app, &ctx));
    assert!(
        tree.values()
            .any(|n| n.value() == Some("Fehler: Test")
                && n.live() == Some(accesskit::Live::Assertive))
    );
    Ok(())
}

fn flat<'a>(shape: &'a Shape, clip: Rect, out: &mut Vec<(&'a Shape, Rect)>) {
    match shape {
        Shape::Vec(list) => list.iter().for_each(|s| flat(s, clip, out)),
        Shape::Noop => (),
        s => out.push((s, clip)),
    }
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let light = |c: Color32| {
        let [r, g, b, _] = egui::Rgba::from(c).to_array();
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}

/// Lowest contrast between a text and the last filled rectangle painted below it.
fn lowest_contrast(out: &FullOutput) -> (f32, String) {
    let mut shapes = vec![];
    for s in &out.shapes {
        flat(&s.shape, s.clip_rect, &mut shapes);
    }
    let mut lowest = (f32::MAX, String::new());
    for (i, (shape, clip)) in shapes.iter().enumerate() {
        let Shape::Text(t) = shape else { continue };
        let rect = t.visual_bounding_rect();
        if !clip.contains(rect.center()) || t.galley.text().trim().is_empty() {
            continue;
        }
        let background = shapes[..i]
            .iter()
            .rev()
            .find_map(|(s, clip)| match s {
                Shape::Rect(r)
                    if r.fill.a() == 255
                        && r.rect.contains(rect.center())
                        && clip.contains(rect.center()) =>
                {
                    Some(r.fill)
                }
                _ => None,
            })
            .unwrap();
        for section in &t.galley.job.sections {
            let color = t.override_text_color.unwrap_or(section.format.color);
            let color = if color == Color32::PLACEHOLDER {
                t.fallback_color
            } else {
                color
            };
            let ratio = contrast(color, background);
            if ratio < lowest.0 {
                lowest = (
                    ratio,
                    format!("{} {color:?} {background:?}", t.galley.text()),
                );
            }
        }
    }
    lowest
}

pub(super) fn assert_nothing_cut(out: &FullOutput, state: &str) {
    let mut shapes = vec![];
    for s in &out.shapes {
        flat(&s.shape, s.clip_rect, &mut shapes);
    }
    for (shape, clip) in shapes {
        let Shape::Text(t) = shape else { continue };
        let rect = t.visual_bounding_rect();
        if rect.is_positive() {
            assert!(
                rect.left() >= clip.left() - 1. && rect.right() <= clip.right() + 1.,
                "{state}: {:?} {rect:?} {clip:?}",
                t.galley.text()
            );
        }
    }
}

#[test]
fn scroll_controls_announce_their_purpose() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.page = Page::Search;
    for _ in 0..4 {
        output(&mut app, &ctx, ZOOMED, vec![]);
    }
    let out = output(&mut app, &ctx, ZOOMED, vec![]);
    let tree = nodes(&out);
    for role in [Role::ScrollView, Role::ScrollBar] {
        assert!(
            tree.values()
                .any(|n| n.role() == role && n.label() == Some("Seiteninhalt"))
        );
    }
    Ok(())
}

#[test]
fn filters_fit_when_a_window_is_resized_or_the_desktop_theme_changes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        ctx.enable_accesskit();
        for width in [
            1024., 640., 720., 768., 850., 900., 960., 1080., 1140., 1280., 425.,
        ] {
            let size = egui::vec2(width, 1200.);
            for page in [
                Page::Results,
                Page::Applications,
                Page::Search,
                Page::Settings,
            ] {
                app.open_page(page);
                let input = RawInput {
                    system_theme: Some(theme),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                };
                let _ = ctx.run(input.clone(), |ctx| app.render(ctx));
                let out = ctx.run(input, |ctx| app.render(ctx));
                assert_nothing_cut(&out, &format!("{theme:?} {width} {page:?}"));
                let tree = nodes(&out);
                let window = tree
                    .values()
                    .find(|node| node.role() == Role::Window)
                    .unwrap();
                assert_eq!(window.label(), Some("JobFINDER"));
                assert_eq!(ctx.style().visuals.override_text_color, Some(NAVY));
                if matches!(page, Page::Results | Page::Applications) {
                    assert!(find(&out, "Statusfilter").is_some());
                    assert!(find(&out, "Mindestpassung").is_none());
                    press_at(&mut app, &ctx, size, "Weitere Filter");
                    let out = output(&mut app, &ctx, size, vec![]);
                    assert_nothing_cut(&out, &format!("{theme:?} {width} {page:?} expanded"));
                    for name in ["Statusfilter", "Mindestpassung"] {
                        let node = find(&out, name).unwrap_or_else(|| panic!("{name} missing"));
                        let bounds = node.bounds().unwrap();
                        assert!(
                            bounds.x0 >= 0. && bounds.x1 <= f64::from(width),
                            "{name} outside {width}: {bounds:?}"
                        );
                    }
                    press_at(&mut app, &ctx, size, "Weitere Filter");
                }
            }
        }
    }
    Ok(())
}

#[test]
fn contrast_and_layout_in_every_state() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let mut views = states(&mut app);
    for &(page, label) in PAGES {
        views.push((
            format!("Seite {label}"),
            Box::new(move |app: &mut App| {
                app.select(None);
                app.page = page;
            }),
        ));
    }
    let keep_alive = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let work = keep_alive.clone();
    views.push((
        "Laufende Arbeiten".into(),
        Box::new(move |app: &mut App| {
            app.page = Page::History;
            work.borrow_mut()
                .push(background::running(app, vec![Source::new("Lever", "acme")]));
            let (tx, rx) = mpsc::channel();
            work.borrow_mut().push(tx);
            app.pending = Some(rx);
            app.task.label = "Lange Aufgabe mit einer ausführlichen Beschriftung …".into();
        }),
    ));
    views.push((
        "Schließen".into(),
        Box::new(move |app: &mut App| {
            keep_alive
                .borrow_mut()
                .push(background::running(app, vec![Source::new("Lever", "acme")]));
            assert!(!app.may_close());
        }),
    ));
    views.push((
        "Danach".into(),
        Box::new(|app: &mut App| {
            (app.live, app.run, app.pending, app.closing) = (None, None, None, false);
        }),
    ));
    let p = &mut app.w.profile;
    p.sources.push(Source::new("Greenhouse", "example"));
    p.schedule.hours = 6;
    p.schedule.last = chrono::Utc::now().timestamp();
    app.w.runs[0].scheduled = true;
    app.w.runs[0].exclude("Ausgeschlossene Firma".into(), "Beispielstelle".into());
    let run = Run {
        scheduled: true,
        fresh: app.w.entries.keys().cloned().collect(),
        ..Default::default()
    };
    app.schedule.finished(&run, &app.w);
    app.schedule.finished(&run, &app.w);
    app.w.runs.insert(0, run);
    let mut lowest = (f32::MAX, String::new());
    for size in [NORMAL, MINIMUM, ZOOMED] {
        for (state, apply) in &views {
            apply(&mut app);
            output(&mut app, &ctx, size, vec![]);
            let out = output(&mut app, &ctx, size, vec![]);
            if state == "Laufende Arbeiten" {
                assert!(find(&out, "Aufgabe abbrechen").is_some());
                assert!(app.live.is_some());
            } else if state == "Schließen" {
                assert!(find(&out, "Geöffnet lassen").is_some() && app.closing);
                assert!(find(&out, "Beenden und schließen").is_some());
            }
            assert_nothing_cut(&out, &format!("{size:?} {state}"));
            let found = lowest_contrast(&out);
            if found.0 < lowest.0 {
                lowest = (found.0, format!("{state}: {}", found.1));
            }
        }
    }
    app.error = "Beispiel".into();
    let error = lowest_contrast(&screen(&mut app, &ctx));
    println!("Niedrigster Kontrast {lowest:?}, mit Fehlermeldung {error:?}");
    let panel = ctx.style().visuals.panel_fill;
    let outline = ctx.style().visuals.widgets.inactive.bg_stroke.color;
    println!(
        "Feldrahmen {:.2}, Fokusrahmen {:.2}, Akzent/Weiß {:.2}, Fehler {:.2}",
        contrast(outline, panel),
        contrast(NAVY, panel),
        contrast(ACCENT, Color32::WHITE),
        contrast(Color32::DARK_RED, panel)
    );
    assert!(lowest.0 >= 4.5 && error.0 >= 4.5, "{lowest:?} {error:?}");
    assert!(contrast(outline, panel) >= 3. && contrast(outline, Color32::WHITE) >= 3.);
    Ok(())
}

#[test]
fn tab_reaches_every_control_and_keeps_it_in_view() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    let (_, apply) = states(&mut app).remove(0);
    for size in [MINIMUM, ZOOMED] {
        apply(&mut app);
        let expected = focusable(&output(&mut app, &ctx, size, vec![]));
        let mut seen = std::collections::HashSet::new();
        for _ in 0..MAX_TABS {
            if expected.iter().all(|(id, _)| seen.contains(id)) {
                break;
            }
            press(&mut app, &ctx, size, Modifiers::NONE, Key::Tab);
            let id = ctx.memory(|m| m.focused()).expect("Fokus verloren");
            for _ in 0..4 {
                output(&mut app, &ctx, size, vec![]);
            }
            let r = ctx.read_response(id).unwrap();
            assert!(r.interact_rect.is_positive(), "{size:?} {:?}", r.rect);
            seen.insert(NodeId(id.value()));
        }
        let missing: Vec<_> = expected
            .iter()
            .filter(|(id, _)| !seen.contains(id))
            .collect();
        assert!(missing.is_empty(), "{size:?} {missing:?}");
    }
    // The status menu is longer than its popup.
    apply(&mut app);
    let key = app.selected.clone().unwrap();
    let tabbed = |app: &mut App, text: &str| {
        for _ in 0..MAX_TABS {
            press(app, &ctx, ZOOMED, Modifiers::NONE, Key::Tab);
            let mut out = output(app, &ctx, ZOOMED, vec![]);
            for _ in 0..4 {
                out = output(app, &ctx, ZOOMED, vec![]);
            }
            let id = ctx.memory(|m| m.focused()).unwrap();
            let tree = nodes(&out);
            if name(&tree, &tree[&NodeId(id.value())]) == text {
                let r = ctx.read_response(id).unwrap();
                assert!(r.interact_rect.contains(r.rect.center()), "{text}");
                return;
            }
        }
        panic!("{text} nicht erreicht");
    };
    tabbed(&mut app, "Status");
    press(&mut app, &ctx, ZOOMED, Modifiers::NONE, Key::Enter);
    tabbed(&mut app, "Keine Antwort");
    press(&mut app, &ctx, ZOOMED, Modifiers::NONE, Key::Enter);
    assert_eq!(app.w.entries[&key].status, "Keine Antwort");
    // Ctrl and a number open the pages.
    for (&key, &(page, _)) in PAGE_KEYS.iter().zip(PAGES) {
        press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, key);
        assert_eq!((app.page, app.selected.as_ref()), (page, None));
    }
    // Ctrl and + enlarge everything, Ctrl and 0 reset.
    press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, Key::Plus);
    output(&mut app, &ctx, NORMAL, vec![]);
    assert!(ctx.zoom_factor() > 1.);
    press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, Key::Num0);
    output(&mut app, &ctx, NORMAL, vec![]);
    assert_eq!(ctx.zoom_factor(), 1.);
    Ok(())
}

fn focusable(out: &FullOutput) -> Vec<(NodeId, String)> {
    let tree = nodes(out);
    tree.iter()
        .filter(|(_, n)| n.supports_action(accesskit::Action::Focus) && !n.is_disabled())
        .map(|(id, n)| (*id, name(&tree, n)))
        .collect()
}

#[test]
fn closing_cannot_discard_a_required_task_or_decide_in_the_background() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    let (tx, rx) = mpsc::channel::<()>();
    app.launch_firm("Browser läuft", move || {
        let _ = rx.recv();
        Event::Message(Ok("Versand prüfen".into()))
    });

    let db = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    db.execute_batch(
        "CREATE TRIGGER full BEFORE INSERT ON entries BEGIN SELECT RAISE(ABORT,'voll'); END;",
    )?;
    app.w.entries.get_mut(&key).unwrap().notes = "Änderung".into();
    assert!(app.save(&key).is_err());
    assert!(!app.may_close());
    let out = screen(&mut app, &ctx);
    assert!(find(&out, "Geöffnet lassen").is_some());
    assert!(find(&out, "Beenden und schließen").is_none());
    for key in [Key::I, Key::M] {
        press(&mut app, &ctx, NORMAL, Modifiers::ALT, key);
    }
    assert_eq!(app.w.entries[&key].status, "Neu");
    assert!(app.pending.is_some() && app.closing);
    press(&mut app, &ctx, NORMAL, Modifiers::NONE, Key::Escape);
    assert!(!app.closing && app.pending.is_some());
    tx.send(())?;
    finish(&mut app)?;
    assert_eq!(app.answer, "Versand prüfen");
    assert!(!app.may_close());
    db.execute_batch("DROP TRIGGER full;")?;
    app.save_all()?;
    assert_eq!(app.db.load(app.id)?.entries[&key].notes, "Änderung");
    Ok(())
}

#[test]
fn keyboard_review_and_undo() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    press_named(&mut app, &ctx, "Notizen");
    output(&mut app, &ctx, NORMAL, vec![Input::Text("Anrufen".into())]);
    assert_eq!(app.w.entries[&key].notes, "Anrufen");
    // A click moves no focus, keyboard use does.
    for _ in 0..40 {
        output(&mut app, &ctx, NORMAL, vec![]);
    }
    // The text field keeps the keyboard.
    press(&mut app, &ctx, NORMAL, Modifiers::ALT, Key::M);
    assert_eq!(app.w.entries[&key].status, "Neu");
    ctx.memory_mut(|m| m.stop_text_input());
    let held = |pressed| Input::Key {
        key: Key::I,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::ALT,
    };
    output(&mut app, &ctx, NORMAL, vec![held(true)]);
    for _ in 0..3 {
        output(&mut app, &ctx, NORMAL, vec![held(true)]);
    }
    output(&mut app, &ctx, NORMAL, vec![held(false)]);
    let ignored = |app: &App| {
        let entries = app.w.entries.values();
        entries.filter(|e| e.status == "Ignoriert").count()
    };
    assert_eq!(ignored(&app), 1, "gehaltene Taste");
    assert_ne!(app.selected.as_ref(), Some(&key));
    assert!(ctx.memory(|m| m.focused()).is_some());

    // Reviewing goes on while a search or an analysis runs.
    let (sender, receiver) = mpsc::channel();
    app.pending = Some(receiver);
    press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, Key::Z);
    assert_eq!((ignored(&app), app.selected.as_ref()), (0, Some(&key)));
    press(&mut app, &ctx, NORMAL, Modifiers::ALT, Key::I);
    assert_eq!(ignored(&app), 1);
    app.pending = None;
    drop(sender);

    // A note typed after the decision is replaced, but stays in the history.
    app.w.entries.get_mut(&key).unwrap().notes = "Später".into();
    app.page = Page::Settings;
    app.select(None);
    press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, Key::Z);
    assert_eq!(app.selected.as_ref(), Some(&key));
    let e = &app.db.load(app.id)?.entries[&key];
    assert_eq!((e.status.as_str(), e.notes.as_str()), ("Neu", "Anrufen"));
    let history: Vec<_> = e.activity.iter().map(|a| a.text.as_str()).collect();
    assert_eq!(
        history,
        [
            "Neu → Ignoriert",
            "Rückgängig: Ignoriert → Neu",
            "Neu → Ignoriert",
            "Rückgängig: Ignoriert → Neu",
            "Notiz vor dem Zurücknehmen: Später"
        ]
    );
    press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, Key::Z);
    assert!(app.status.starts_with("Keine Entscheidung"));

    // The same by button, then restore an ignored job from the list.
    press_named(&mut app, &ctx, "← Ignorieren");
    press_named(&mut app, &ctx, "Rückgängig: Rust Developer → Neu");
    assert_eq!(app.w.entries[&key].status, "Neu");
    press_named(&mut app, &ctx, "← Ignorieren");
    app.select(None);
    app.filter.stage = "Ignoriert".into();
    click(&mut app, &ctx, "Rust Developer");
    press_named(&mut app, &ctx, "Wiederherstellen");
    assert_eq!(app.db.load(app.id)?.entries[&key].status, "Neu");
    Ok(())
}

#[test]
fn sent_application_is_never_undone_by_accident() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    click(&mut app, &ctx, "Rust Developer");
    let key = app.selected.clone().unwrap();
    app.decide(&key, "Merkliste")?;
    assert!(app.undo.is_some());
    // The reservation changes the status without a click on it.
    app.w.entries.get_mut(&key).unwrap().status = "Versand prüfen".into();
    assert!(app.undo().is_err());
    assert_eq!(app.w.entries[&key].status, "Versand prüfen");
    app.decide(&key, "Beworben")?;
    let today = chrono::Local::now().date_naive().to_string();
    assert_eq!(app.w.entries[&key].applied_on, today);
    app.decide(&key, "Keine Antwort")?;
    app.undo()?;
    assert_eq!(app.w.entries[&key].status, "Beworben");
    press(&mut app, &ctx, NORMAL, Modifiers::COMMAND, Key::Z);
    assert_eq!(app.w.entries[&key].status, "Beworben");

    let old = "2019-11-30";
    app.w.entries.get_mut(&key).unwrap().applied_on = old.into();
    press_named(&mut app, &ctx, "Status");
    press_named(&mut app, &ctx, "Merkliste");
    assert_eq!(app.w.entries[&key].status, "Beworben");
    press_named(&mut app, &ctx, "Status beibehalten");
    assert_eq!(app.w.entries[&key].status, "Beworben");
    assert_eq!(app.w.entries[&key].applied_on, old);
    press_named(&mut app, &ctx, "Status");
    press_named(&mut app, &ctx, "Merkliste");
    press_named(&mut app, &ctx, "Status korrigieren");
    let e = &app.db.load(app.id)?.entries[&key];
    assert_eq!(e.status, "Merkliste");
    assert_eq!(e.activity.last().unwrap().text, "Beworben → Merkliste");
    assert!(e.applied_on.is_empty());
    assert!(e.activity.iter().any(|a| a.text.contains(old)));
    assert!(app.undo.is_none());
    app.decide(&key, "Beworben")?;
    assert_eq!(app.db.load(app.id)?.entries[&key].applied_on, today);
    assert!(app.undo.is_none());
    Ok(())
}

#[test]
fn due_jobs_at_start_and_typed_text_survives() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let first = app.id;
    let key = app.w.entries.keys().next().unwrap().clone();
    app.w.entries.get_mut(&key).unwrap().follow_up = "2020-01-02".into();
    app.save(&key)?;
    app.manual.title = "Halb erfasst".into();
    app.new_name = "Zweites".into();
    app.create()?;
    assert_eq!(app.parked[&first].manual.title, "Halb erfasst");
    assert!(app.manual.title.is_empty());
    assert!(find(&screen(&mut app, &ctx), "2020-01-02").is_none());
    app.switch(first)?;
    assert_eq!(app.manual.title, "Halb erfasst");
    drop(app);

    let mut app = App::new(Store::open(dir.path())?, false)?;
    press_named(&mut app, &ctx, "2020-01-02");
    assert_eq!(app.selected.as_ref(), Some(&key));

    // A failed save must not lose the note, whatever happens next.
    let other = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    other.execute_batch(
        "CREATE TRIGGER full BEFORE INSERT ON entries BEGIN SELECT RAISE(ABORT,'voll'); END;",
    )?;
    app.w.entries.get_mut(&key).unwrap().notes = "Wichtig".into();
    assert!(app.save(&key).is_err());
    let second = app.profiles[1].0;
    assert!(app.save_all().is_err());
    app.new_name = "Drittes".into();
    assert!(app.create().is_err());
    assert!(app.switch(second).is_err());
    assert_eq!(app.id, first);
    assert!(find(&screen(&mut app, &ctx), "Erneut speichern").is_some());
    other.execute_batch("DROP TRIGGER full;")?;
    press_named(&mut app, &ctx, "Erneut speichern");
    assert!(app.unsaved.is_empty());
    assert_eq!(app.db.load(first)?.entries[&key].notes, "Wichtig");
    Ok(())
}

mod keyboard;

mod editors;
