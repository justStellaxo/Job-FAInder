//! Exercise the real report links, focus order and persisted corrections.
use super::*;

fn application(title: &str, status: &str, date: &str) -> Entry {
    Entry {
        job: Job {
            title: title.into(),
            company: "Beispiel GmbH".into(),
            source: "Manuell".into(),
            ..Default::default()
        },
        status: status.into(),
        applied_on: date.into(),
        ..Default::default()
    }
}

#[test]
fn monthly_exports_and_warning_precede_twenty_missing_entries() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    for n in 0..21 {
        let title = format!("Aufgabe {n:02}");
        app.w
            .entries
            .insert(title.clone(), application(&title, "Beworben", "2026-11-02"));
    }
    app.w.entries.insert(
        "Dezember".into(),
        application("Andere Stelle", "Beworben", "2026-12-02"),
    );
    app.w
        .entries
        .insert("Offen".into(), application("Ohne Datum", "Beworben", ""));
    app.open_page(Page::Report);
    press_at(&mut app, &ctx, MINIMUM, "Monat");
    press_at(&mut app, &ctx, MINIMUM, "11/2026");
    let out = settled(&mut app, &ctx, MINIMUM);
    let at = |caption: &str| {
        out.shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t)
                    if t.galley.text().starts_with(caption)
                        && s.clip_rect.contains_rect(t.visual_bounding_rect()) =>
                {
                    Some(t.pos.y)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{caption} nicht sichtbar"))
    };
    let count = at("21 Bewerbungen");
    let warning = at("Der Nachweis enthält unvollständige Angaben.");
    let undated = at("Bewerbungen ohne gültiges Datum");
    let gaps = at("Angaben fehlen bei 22");
    assert!(count < warning);
    for button in [
        "Als Tabelle (CSV) speichern",
        "Als PDF speichern",
        "Als Word-Datei speichern",
    ] {
        let y = at(button);
        assert!(warning < y && undated < y && y < gaps, "{button}");
    }
    assert!(find(&out, "Weitere Hinweise").is_some());
    Ok(())
}

#[test]
fn each_proof_hint_focuses_the_missing_field_for_immediate_typing() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
    let mut entry = application("Heutiger Titel", "Beworben", "");
    entry.applied_job = Some(Job {
        source: "Manuell".into(),
        ..Default::default()
    });
    app.w.entries.insert("test".into(), entry);
    app.save("test")?;
    for (size, hint, field, value) in [
        (
            MINIMUM,
            "Ohne Stellentitel · Keine Angabe: Bewerbungsdatum, Arbeitgeber, Stelle, Bewerbungsweg, Fundort",
            "Beworben am (JJJJ-MM-TT)",
            "2026-11-02",
        ),
        (
            ZOOMED,
            "Ohne Stellentitel · Keine Angabe: Arbeitgeber, Stelle, Bewerbungsweg, Fundort",
            "Arbeitgeber im Nachweis",
            "Testbetrieb",
        ),
        (
            MINIMUM,
            "Ohne Stellentitel · Testbetrieb: Stelle, Bewerbungsweg, Fundort",
            "Stellentitel im Nachweis",
            "Koch",
        ),
        (
            ZOOMED,
            "Koch · Testbetrieb: Bewerbungsweg, Fundort",
            "Bewerbungsweg, z. B. E-Mail oder Portal",
            "E-Mail",
        ),
        (
            MINIMUM,
            "Koch · Testbetrieb: Fundort",
            "Fundort, z. B. Portal, Aushang oder Empfehlung",
            "Aushang",
        ),
    ] {
        press(&mut app, &ctx, size, Modifiers::COMMAND, Key::Num4);
        settled(&mut app, &ctx, size);
        tab_to(&mut app, &ctx, size, hint);
        press(&mut app, &ctx, size, Modifiers::NONE, Key::Enter);
        // The new page scrolls to the label. Let egui store the updated
        // widget positions before comparing the focus ring and its target.
        output(&mut app, &ctx, size, vec![]);
        let out = settled(&mut app, &ctx, size);
        let (_, role, name) = focused(&ctx, &out);
        assert_eq!(role, Role::TextInput);
        assert_eq!(name, field);
        output(&mut app, &ctx, size, vec![Input::Text(value.into())]);
        assert_eq!(app.selected.as_deref(), Some("test"));
    }
    app.finish_typing();
    let saved = app.db.load(app.id)?;
    let entry = &saved.entries["test"];
    assert_eq!(entry.applied_on, "2026-11-02");
    assert_eq!(entry.proof_company, "Testbetrieb");
    assert_eq!(entry.proof_title, "Koch");
    assert_eq!(entry.channel, "E-Mail");
    assert_eq!(entry.origin, "Aushang");
    assert_eq!(entry.status, "Beworben");
    assert_eq!(entry.job.title, "Heutiger Titel");
    assert!(entry.applied_job.as_ref().unwrap().title.is_empty());
    assert!(!app.approved && !app.busy());
    Ok(())
}

#[test]
fn checking_delivery_reopens_the_exact_entry_and_preserves_the_month_without_confirming()
-> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    let mut demo = application("Beispiel", "Versand prüfen", "");
    demo.applied_job = Some(Job {
        source: "Demo".into(),
        ..Default::default()
    });
    app.w.entries.insert("demo-test".into(), demo);
    app.w
        .entries
        .insert("offen".into(), application("Koch", "Versand prüfen", ""));
    app.save("offen")?;
    app.open_page(Page::Report);
    let out = settled(&mut app, &ctx, NORMAL);
    assert!(find(&out, "Als PDF speichern").is_none());
    press_named(&mut app, &ctx, "Versand prüfen · Koch");
    assert_eq!(app.selected.as_deref(), Some("offen"));
    press_named(&mut app, &ctx, "← Zum Nachweis · Alle Monate");
    assert_eq!(app.page, Page::Report);

    for (key, status, date) in [
        ("Küche", "Beworben", "2026-11-02"),
        ("Lager", "Beworben", "2026-12-01"),
        ("Verkauf", "Versand prüfen", ""),
    ] {
        app.w
            .entries
            .insert(key.into(), application(key, status, date));
        app.save(key)?;
    }
    press_named(&mut app, &ctx, "Monat");
    press_named(&mut app, &ctx, "11/2026");
    press_named(&mut app, &ctx, "Versand prüfen");
    let out = settled(&mut app, &ctx, NORMAL);
    assert!(find(&out, "Versand prüfen · Beispiel").is_none());
    press_named(&mut app, &ctx, "Versand prüfen · Verkauf");
    assert_eq!(app.selected.as_deref(), Some("Verkauf"));
    press_named(&mut app, &ctx, "← Zum Nachweis · 11/2026");
    let out = settled(&mut app, &ctx, NORMAL);
    assert!(find(&out, "02.11.2026 · Küche").is_some());
    assert!(find(&out, "01.12.2026 · Lager").is_none());
    let saved = app.db.load(app.id)?;
    for key in ["offen", "Verkauf"] {
        let entry = &saved.entries[key];
        assert_eq!(entry.status, "Versand prüfen");
        assert!(entry.applied_on.is_empty() && entry.activity.is_empty());
    }
    assert!(!app.approved && !app.busy());
    Ok(())
}

#[test]
fn resolving_an_uncertain_status_from_the_report_shows_and_corrects_the_proposed_date() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| {
        s.animation_time = 0.;
        s.scroll_animation = egui::style::ScrollAnimation::none();
    });
    let key = "Koch";
    app.w
        .entries
        .insert(key.into(), application(key, "Versand prüfen", ""));
    app.save(key)?;
    app.open_page(Page::Report);
    let today = chrono::Local::now().date_naive();
    let earlier = today - chrono::Days::new(32);
    press_named(&mut app, &ctx, "Versand prüfen · Koch");
    let out = settled(&mut app, &ctx, NORMAL);
    let hint = format!(
        "Bei „Beworben“ gilt der {} (heute).",
        today.format("%d.%m.%Y")
    );
    let visible = |out: &FullOutput, text: &str| {
        out.shapes.iter().any(|s| {
            matches!(&s.shape, Shape::Text(t)
        if t.galley.text() == text && s.clip_rect.contains_rect(t.visual_bounding_rect()))
        })
    };
    assert!(visible(&out, &hint));
    press_named(&mut app, &ctx, "Versanddatum bearbeiten");
    settled(&mut app, &ctx, NORMAL);
    let out = settled(&mut app, &ctx, NORMAL);
    assert_eq!(focused(&ctx, &out).2, "Beworben am (JJJJ-MM-TT)");
    output(
        &mut app,
        &ctx,
        NORMAL,
        vec![Input::Text(earlier.to_string())],
    );
    assert_eq!(app.db.load(app.id)?.entries[key].status, "Versand prüfen");
    let tall = egui::vec2(1180., 5200.);
    let out = settled(&mut app, &ctx, tall);
    assert!(visible(
        &out,
        &format!("Bei „Beworben“ gilt der {}.", earlier.format("%d.%m.%Y"))
    ));
    press_at(&mut app, &ctx, tall, "Status");
    press_at(&mut app, &ctx, tall, "Beworben");
    let saved = app.db.load(app.id)?;
    assert_eq!(saved.entries[key].status, "Beworben");
    assert_eq!(saved.entries[key].applied_on, earlier.to_string());
    press_at(&mut app, &ctx, tall, "← Zum Nachweis");
    assert_eq!(app.page, Page::Report);
    assert!(
        find(
            &settled(&mut app, &ctx, NORMAL),
            &format!("{} · Koch", earlier.format("%d.%m.%Y"))
        )
        .is_some()
    );
    Ok(())
}

#[test]
fn a_wrapped_proof_link_has_one_named_tab_stop_and_a_visible_export_warning() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut app, ctx) = demo_app(dir.path())?;
    ctx.style_mut(|s| s.animation_time = 0.);
    let title = "Produktentwicklung und Nutzungsforschung für barrierefreie Fahrkartenautomaten";
    let mut entry = application(title, "Beworben", "2026-12-03");
    entry.job.company = "Beispiel für einen besonders langen Arbeitgebernamen".into();
    entry.channel = "E-Mail".into();
    entry.origin = "Aushang".into();
    app.w.entries.insert("doc".into(), entry);
    app.w.entries.insert(
        "pending".into(),
        application("Zweite Stelle", "Versand prüfen", ""),
    );
    app.open_page(Page::Report);
    let size = egui::vec2(425., 2200.);
    let out = settled(&mut app, &ctx, size);
    let link = find(&out, "03.12.2026 · Produktentwicklung").unwrap();
    let bounds = link.bounds().unwrap();
    assert!(
        bounds.height() > 38.,
        "link only covers one line: {bounds:?}"
    );
    assert!(
        focusable(&out)
            .iter()
            .all(|(_, name)| !name.trim().is_empty())
    );
    let at = |s: &str| {
        out.shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(t) if t.galley.text().contains(s) => Some(t.pos.y),
                _ => None,
            })
            .unwrap()
    };
    assert!(at("mit ungeklärtem Versand") < at("Als PDF speichern"));
    press_at(&mut app, &ctx, size, "03.12.2026 · Produktentwicklung");
    assert_eq!(app.selected.as_deref(), Some("doc"));
    Ok(())
}
