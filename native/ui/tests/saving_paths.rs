//! Ways in which typed text could get lost or mixed up: random use compared
//! with a copy of all texts, searches, transfers, a crash and a discard.
use super::shell::{demo_app, find, press_at};
use super::*;
use egui::{FullOutput, ViewportId};
use std::collections::BTreeMap;

const TALL: egui::Vec2 = egui::vec2(1180., 5000.);

fn step(app: &mut App, ctx: &egui::Context, seconds: f64, events: Vec<Input>) -> FullOutput {
    ctx.enable_accesskit();
    let modifiers = events
        .iter()
        .find_map(|e| match e {
            Input::Key { modifiers, .. } => Some(*modifiers),
            _ => None,
        })
        .unwrap_or_default();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, TALL)),
        time: Some(ctx.input(|i| i.time) + seconds),
        events,
        modifiers,
        ..Default::default()
    };
    ctx.run(input, |ctx| app.render(ctx))
}

fn key(key: Key, modifiers: Modifiers) -> Input {
    Input::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n
    }
}

type Texts = BTreeMap<String, String>;

/// Everything a person typed. Not what the app computes.
fn texts(w: &Workspace) -> Texts {
    let mut all: Texts = w
        .entries
        .iter()
        .map(|(k, e)| {
            let text = serde_json::to_string(&(
                &e.notes,
                &e.draft,
                &e.letter,
                &e.next_task,
                &e.follow_up,
                &e.people,
                &e.mail_draft,
                &e.channel,
                &e.applied_on,
                &e.origin,
                &e.status,
                &e.analysis,
            ));
            (k.clone(), text.unwrap())
        })
        .collect();
    let p = &w.profile;
    all.insert(
        "profile".into(),
        serde_json::to_string(&(
            &p.query,
            &p.region,
            &p.skills,
            &p.exclude,
            &p.contact,
            &p.result_text,
        ))
        .unwrap(),
    );
    all
}

fn check(app: &App, shadow: &BTreeMap<i64, Texts>, what: &str) -> Result<()> {
    let live = texts(&app.w);
    let disk = texts(&app.db.load(app.id)?);
    for (k, text) in &live {
        if disk.get(k) != Some(text) {
            let known = if k == "profile" {
                app.typed.profile || app.profile_unsaved
            } else {
                app.typed.entries.contains(k) || app.unsaved.contains(k)
            };
            assert!(
                known,
                "{what}: {k} differs without a flag\n{text}\n{:?}",
                disk.get(k)
            );
        }
    }
    for (id, expected) in shadow {
        if *id != app.id {
            let disk = texts(&app.db.load(*id)?);
            assert_eq!(&disk, expected, "{what}: other profile {id} changed");
        }
    }
    Ok(())
}

fn run(seed: u64, steps: usize) -> Result<[usize; 4]> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    // Thousands of small writes. Only their content matters here.
    app.db.skip_disk_waits()?;
    ctx.style_mut(|s| s.animation_time = 0.);
    let first = app.id;
    app.new_name = "Zweites".into();
    app.create()?;
    app.w.profile.query = "Rust".into();
    app.search(vec![Source::new("Demo", "")])?;
    finish(&mut app)?;
    let second = app.id;
    // Same posting keys in both profiles, one ready to be merged later.
    for id in [first, second] {
        app.switch(id)?;
        for e in app.w.entries.values_mut() {
            e.status = "Beworben".into();
            e.applied_on = "2026-12-01".into();
            e.people.push(Default::default());
            e.mail_draft = Some(crate::model::MailDraft {
                to: "jobs@example.org".into(),
                subject: "Bewerbung".into(),
                body: format!("Profil {id}"),
            });
        }
        app.unsaved
            .extend(app.w.entries.keys().cloned().collect::<Vec<_>>());
        app.save_all()?;
    }
    let side = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    let mut shadow: BTreeMap<i64, Texts> = BTreeMap::new();
    shadow.insert(first, texts(&app.db.load(first)?));
    shadow.insert(second, texts(&app.w));
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut failing = false;
    let mut count = [0; 4];
    for n in 0..steps {
        let before = texts(&app.w);
        let id = app.id;
        let op = rng.next(24);
        let mut may_edit = false;
        let mut name = format!("seed {seed} step {n} op {op}");
        match op {
            0..=8 => {
                // Typing, sometimes with a pause.
                may_edit = true;
                let dt = [0.01, 0.05, 0.1, 0.3, 0.49, 0.6][rng.next(6)];
                let letter = ((b'a' + rng.next(26) as u8) as char).to_string();
                step(&mut app, &ctx, dt, vec![Input::Text(letter)]);
                if !app.typed.is_empty() {
                    count[0] += 1;
                }
            }
            9 | 10 => {
                // Any text field of the page, without the usual waiting.
                may_edit = true;
                let all = [
                    "Notizen",
                    "Eigener Entwurf",
                    "Text des Anschreibens",
                    "Nächste Aufgabe",
                    "Bewerbungsweg",
                    "Vorname",
                    "Nachname",
                    "Ort oder Region",
                    "Filtern nach",
                    "Rolle oder",
                    "Kontakte und Termine",
                    "Funktion",
                    "E-Mail-Entwurf",
                    "Betreff",
                    "Text der E-Mail",
                    "Zum Kontakt",
                    "Suchoptionen",
                    "Gewünschte Kenntnisse",
                ];
                let out = step(&mut app, &ctx, 0.01, vec![]);
                let here: Vec<_> = all.iter().filter(|f| find(&out, f).is_some()).collect();
                if !here.is_empty() {
                    let field = here[rng.next(here.len())];
                    name.push_str(field);
                    // A search may have ended and opened another page meanwhile.
                    let out = step(&mut app, &ctx, 0.01, vec![]);
                    if let Some(b) = find(&out, field).and_then(|n| n.bounds()) {
                        let pos = Pos2::new((b.x0 + b.x1) as f32 / 2., (b.y0 + b.y1) as f32 / 2.);
                        for pressed in [true, false] {
                            let button = Input::PointerButton {
                                pos,
                                button: egui::PointerButton::Primary,
                                pressed,
                                modifiers: Default::default(),
                            };
                            step(&mut app, &ctx, 0.01, vec![Input::PointerMoved(pos), button]);
                        }
                    }
                }
            }
            11 => {
                may_edit = true;
                let k = [
                    Key::Tab,
                    Key::Enter,
                    Key::Escape,
                    Key::Backspace,
                    Key::ArrowUp,
                ][rng.next(5)];
                name.push_str(&format!("{k:?}"));
                step(&mut app, &ctx, 0.01, vec![key(k, Modifiers::NONE)]);
            }
            12 => {
                may_edit = true;
                let z = [Key::Z, Key::Y][rng.next(2)];
                if typing(&ctx) {
                    step(&mut app, &ctx, 0.01, vec![key(z, Modifiers::COMMAND)]);
                }
            }
            13 => {
                may_edit = true;
                step(&mut app, &ctx, 0.01, vec![Input::Paste("Absatz ".into())]);
            }
            14 | 15 => {
                let keys: Vec<_> = app.w.entries.keys().cloned().collect();
                app.open_page(Page::Applications);
                app.select(Some(keys[rng.next(keys.len())].clone()));
            }
            16 => {
                let pages = [
                    Page::Resume,
                    Page::Search,
                    Page::Results,
                    Page::Settings,
                    Page::Applications,
                ];
                app.open_page(pages[rng.next(5)]);
            }
            17 => {
                let to = if app.id == first { second } else { first };
                if app.switch(to).is_ok() {
                    count[1] += 1;
                } else {
                    assert_eq!(app.id, id);
                }
            }
            18 => {
                // Updates the saved postings while fields are being edited.
                if app.search(vec![Source::new("Demo", "")]).is_ok() {
                    count[2] += 1;
                }
            }
            19 => {
                if app.pending.is_none() {
                    app.launch("Test", || Event::Done(Box::new(|_| Ok(()))));
                }
            }
            20 => {
                failing = !failing;
                side.execute_batch(if failing {
                    "CREATE TRIGGER f1 BEFORE INSERT ON entries BEGIN SELECT RAISE(ABORT,'voll'); END;
                     CREATE TRIGGER f2 BEFORE UPDATE ON profiles BEGIN SELECT RAISE(ABORT,'voll'); END;"
                } else {
                    "DROP TRIGGER f1; DROP TRIGGER f2;"
                })?;
            }
            21 => {
                let file = dir.path().join(format!("s{n}.sqlite3"));
                if app.create_backup(&file).is_ok() {
                    let _ = finish(&mut app);
                    let db = rusqlite::Connection::open(&file)?;
                    let mut st = db.prepare("SELECT key,data FROM entries WHERE profile=?")?;
                    let rows = st.query_map([app.id], |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                    })?;
                    for row in rows {
                        let (k, data) = row?;
                        let e: Entry = serde_json::from_str(&data)?;
                        assert_eq!(e.notes, app.w.entries[&k].notes, "{name}: backup");
                        assert_eq!(e.draft, app.w.entries[&k].draft, "{name}: backup");
                    }
                    count[3] += 1;
                }
            }
            22 if !failing => {
                // End without any farewell except the drop.
                if app.unsaved.is_empty()
                    && !app.profile_unsaved
                    && app.live.is_none()
                    && app.pending.is_none()
                {
                    let expected = texts(&app.w);
                    drop(app);
                    app = App::new(Store::open(dir.path())?, false)?;
                    app.db.skip_disk_waits()?;
                    if app.id != id {
                        app.switch(id)?;
                    }
                    assert_eq!(texts(&app.w), expected, "{name}: restart");
                }
            }
            _ => {
                // Nothing happens for a while.
                step(&mut app, &ctx, 0.51, vec![]);
                if !failing {
                    step(&mut app, &ctx, 0.01, vec![]);
                    assert!(app.typed.is_empty(), "{name}: still waiting");
                }
            }
        }
        if !failing && app.live.is_some() && rng.next(3) == 0 {
            let _ = finish(&mut app);
        }
        let now = texts(&app.w);
        if app.id == id {
            if !may_edit {
                for (k, text) in &before {
                    assert_eq!(now.get(k), Some(text), "{name}: text of {k} changed");
                }
            } else {
                let changed = before
                    .iter()
                    .filter(|(k, t)| now.get(*k) != Some(t))
                    .count();
                assert!(changed <= 1, "{name}: {changed} texts changed at once");
            }
        } else {
            assert_eq!(shadow[&app.id], now, "{name}: loaded an older text");
            shadow.insert(id, before);
        }
        shadow.insert(app.id, now);
        check(&app, &shadow, &name)?;
        // The two seconds promised for a crash.
        if !app.typed.is_empty() {
            let time = ctx.input(|i| i.time);
            assert!(
                app.typed.left(time) > 0. && time - app.typed.since < 2.,
                "{name}"
            );
        }
    }
    Ok(count)
}

#[test]
fn random_use_never_loses_or_mixes_up_text() -> Result<()> {
    let mut sum = [0; 4];
    for seed in 1..=4 {
        for (a, b) in sum.iter_mut().zip(run(seed, 250)?) {
            *a += b;
        }
    }
    // Waiting letters, switches, searches and backups.
    assert!(sum.iter().all(|n| *n > 0), "{sum:?}");
    Ok(())
}

/// A posting that arrives while its double is being edited.
#[test]
fn a_batch_that_groups_the_open_posting_keeps_waiting_letters() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    app.open_page(Page::Applications);
    let open = app
        .w
        .entries
        .iter()
        .find(|(_, e)| e.job.title == "Rust Developer")
        .unwrap()
        .0
        .clone();
    app.select(Some(open.clone()));
    step(&mut app, &ctx, 1., vec![]);
    press_at(&mut app, &ctx, TALL, "Notizen");
    step(&mut app, &ctx, 0.1, vec![Input::Text("eins".into())]);
    assert!(app.typed.entries.contains(&open));
    let (tx, events) = mpsc::channel();
    let source = Source::new("Greenhouse", "example");
    let mut job = app.w.entries[&open].job.clone();
    job.source = "Greenhouse".into();
    job.id = "Greenhouse:example:1".into();
    job.url = "https://job-boards.greenhouse.io/example/jobs/1".into();
    app.live = Some(Search {
        events,
        cancel: Arc::new(Cancellation::new(std::slice::from_ref(&source))),
        batch: None,
        profile: app.w.profile.clone(),
        open: vec![source.clone()],
        label: String::new(),
        from: None,
    });
    app.run = Some(Run::default());
    let mut batch = sources::Batch::default();
    batch.jobs = vec![job];
    tx.send(Event::Batch(source, Ok(Box::new(batch)), Duration::ZERO))
        .unwrap();
    // The letter and the group arrive in the same frame.
    step(&mut app, &ctx, 0.1, vec![Input::Text(" zwei".into())]);
    step(&mut app, &ctx, 0.1, vec![Input::Text(" drei".into())]);
    tx.send(Event::Finished(false)).unwrap();
    step(&mut app, &ctx, 0.1, vec![]);
    step(&mut app, &ctx, 0.6, vec![]);
    assert!(
        app.typed.is_empty() && app.error.is_empty(),
        "{}",
        app.error
    );
    let disk = app.db.load(app.id)?;
    assert_eq!(disk.entries.len(), 4);
    let notes: Vec<_> = disk
        .entries
        .values()
        .map(|e| e.notes.as_str())
        .filter(|n| !n.is_empty())
        .collect();
    assert_eq!(notes, ["eins zwei drei"]);
    assert_eq!(texts(&disk), texts(&app.w));
    Ok(())
}

/// The wake-up must be requested in every single frame, and not at once.
#[test]
fn repaints_while_waiting() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| {
        s.animation_time = 0.;
        s.visuals.text_cursor.blink = false;
    });
    let open = app.w.entries.keys().next().unwrap().clone();
    app.open_page(Page::Applications);
    app.select(Some(open));
    step(&mut app, &ctx, 1., vec![]);
    press_at(&mut app, &ctx, TALL, "Notizen");
    step(&mut app, &ctx, 0.1, vec![Input::Text("x".into())]);
    let mut frames = 0;
    // Do what the event loop does: sleep exactly as long as requested.
    let mut delay = Duration::ZERO;
    while !app.typed.is_empty() {
        let out = step(&mut app, &ctx, delay.as_secs_f64().max(0.001), vec![]);
        delay = out.viewport_output[&ViewportId::ROOT].repaint_delay;
        frames += 1;
        assert!(delay < Duration::from_secs(1) && frames < 100);
    }
    let mut idle = 0;
    while delay < Duration::from_secs(1) {
        let out = step(&mut app, &ctx, delay.as_secs_f64().max(0.001), vec![]);
        delay = out.viewport_output[&ViewportId::ROOT].repaint_delay;
        idle += 1;
        assert!(idle < 20);
    }
    Ok(())
}

/// Name of the focused control.
fn focused(out: &FullOutput) -> String {
    let update = out.platform_output.accesskit_update.as_ref().unwrap();
    let node = update.nodes.iter().find(|(id, _)| *id == update.focus);
    node.and_then(|(_, n)| n.label()).unwrap_or_default().into()
}

/// Removing a role with the keyboard is a button, not typing.
#[test]
fn removing_a_role_by_keyboard_is_written_at_once() -> Result<()> {
    for k in [Key::Delete, Key::Enter] {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = demo_app(dir.path())?;
        app.w.profile.query = "Rust, Java".into();
        app.persist_profile()?;
        app.open_page(Page::Search);
        step(&mut app, &ctx, 1., vec![]);
        press_at(&mut app, &ctx, TALL, "Ort oder Region");
        let mut reached = false;
        for _ in 0..60 {
            step(&mut app, &ctx, 0.01, vec![key(Key::Tab, Modifiers::NONE)]);
            if focused(&step(&mut app, &ctx, 0.01, vec![])) == "Java entfernen" {
                reached = true;
                break;
            }
        }
        assert!(reached);
        step(&mut app, &ctx, 0.01, vec![key(k, Modifiers::NONE)]);
        assert_eq!(app.w.profile.query, "Rust");
        assert_eq!(app.db.load(app.id)?.profile.query, "Rust", "{k:?}");
    }
    Ok(())
}

/// A panic loses only what was still waiting and never writes half a state.
#[test]
fn a_panic_keeps_the_previous_state() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let open = app.w.entries.keys().next().unwrap().clone();
    let id = app.id;
    app.open_page(Page::Applications);
    app.select(Some(open.clone()));
    step(&mut app, &ctx, 1., vec![]);
    press_at(&mut app, &ctx, TALL, "Notizen");
    step(&mut app, &ctx, 0.1, vec![Input::Text("alt".into())]);
    step(&mut app, &ctx, 0.6, vec![]);
    step(&mut app, &ctx, 0.1, vec![Input::Text(" neu".into())]);
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let _app = app;
        panic!("Absturz");
    }));
    assert!(panicked.is_err());
    let app = App::new(Store::open(dir.path())?, false)?;
    assert_eq!(app.db.load(id)?.entries[&open].notes, "alt");
    Ok(())
}

/// The app must not write anything while a worker owns the workspace.
#[test]
fn ending_during_a_transfer_never_writes_the_empty_placeholder() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let open = app.w.entries.keys().next().unwrap().clone();
    let id = app.id;
    app.open_page(Page::Applications);
    app.select(Some(open.clone()));
    step(&mut app, &ctx, 1., vec![]);
    press_at(&mut app, &ctx, TALL, "Notizen");
    step(&mut app, &ctx, 0.1, vec![Input::Text("x".into())]);
    app.create_backup(&dir.path().join("s.sqlite3"))?;
    assert!(app.w.entries.is_empty() && app.data.transfer.is_some());
    step(&mut app, &ctx, 0.1, vec![Input::Text("y".into())]);
    eframe::App::on_exit(&mut app, None);
    drop(app);
    // The worker keeps the lock until it is done.
    let store = loop {
        match Store::open(dir.path()) {
            Ok(store) => break store,
            Err(_) => std::thread::sleep(Duration::from_millis(5)),
        }
    };
    let w = store.load(id)?;
    assert_eq!((w.profile.name.as_str(), w.entries.len()), ("Test", 3));
    assert_eq!(w.entries[&open].notes, "x");
    Ok(())
}

/// Closing twice after a failed save discards. Nothing may be written later.
#[test]
fn a_confirmed_discard_stays_discarded() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    let open = app.w.entries.keys().next().unwrap().clone();
    app.open_page(Page::Applications);
    app.select(Some(open.clone()));
    step(&mut app, &ctx, 1., vec![]);
    press_at(&mut app, &ctx, TALL, "Notizen");
    let side = rusqlite::Connection::open(dir.path().join("workspace.sqlite3"))?;
    side.execute_batch(
        "CREATE TRIGGER f1 BEFORE INSERT ON entries BEGIN SELECT RAISE(ABORT,'voll'); END;",
    )?;
    step(&mut app, &ctx, 0.1, vec![Input::Text("a".into())]);
    assert!(!app.may_close() && app.error.contains("Erneutes Schließen verwirft"));
    // One more letter after the warning needs a new warning.
    step(&mut app, &ctx, 0.1, vec![Input::Text("b".into())]);
    assert!(!app.may_close());
    assert!(app.may_close());
    side.execute_batch("DROP TRIGGER f1;")?;
    let (id, before) = (app.id, app.db.workspace_revision().0);
    eframe::App::on_exit(&mut app, None);
    assert_eq!(app.db.workspace_revision().0, before);
    drop(app);
    assert_eq!(Store::open(dir.path())?.load(id)?.entries[&open].notes, "");
    Ok(())
}
