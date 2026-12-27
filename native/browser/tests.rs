use super::*;

const ID: &str = "11111111-2222-3333-4444-555555555555";

#[test]
fn only_canonical_direct_postings() {
    for host in [
        "boards.greenhouse.io",
        "job-boards.greenhouse.io",
        "job-boards.eu.greenhouse.io",
    ] {
        let url = format!("https://{host}/test-company/jobs/123");
        assert_eq!(
            application_url(&format!("{url}/?gh_src=fake#apply")),
            Some(url)
        );
    }
    for (host, suffix) in [
        ("jobs.lever.co", "apply"),
        ("jobs.eu.lever.co", "apply"),
        ("jobs.ashbyhq.com", "application"),
    ] {
        let url = format!("https://{host}/test_Company/{ID}");
        let target = format!("{url}/{suffix}");
        assert_eq!(application_url(&url).as_ref(), Some(&target));
        assert_eq!(
            application_url(&format!("{target}/?ref=sample")),
            Some(target)
        );
    }
}

#[test]
fn rejects_confusable_authorities_and_paths() {
    for bad in [
        "http://boards.greenhouse.io/test/jobs/123",
        "https://boards.greenhouse.io.invalid/test/jobs/123",
        "https://boards.greenhouse.io@evil.invalid/test/jobs/123",
        "https://user@boards.greenhouse.io/test/jobs/123",
        "https://@boards.greenhouse.io/test/jobs/123",
        "https://boards.greenhouse.io:443/test/jobs/123",
        "https://boards.greenhouse.io:9999/test/jobs/123",
        "https://boards.greenhouse.io./test/jobs/123",
        "https://boards.greenhouse.io\\test/jobs/123",
        "https://boards.greenhouse.io/x/../test/jobs/123",
        "https://boards.greenhouse.io/%2e/test/jobs/123",
        "https://boards.greenhouse.io/test/jobs/123//",
        "https://boards.greenhouse.io/test/jobs/",
        "https://boards.greenhouse.io/test/jobs/not-a-number",
        "https://boards.greenhouse.io/test/jobs/123\n",
        "https://jobs.lever.co/test/------------------------------------",
        "https://jobs.lever.co/test/11111111-2222-3333-4444-555555555555/application",
        "https://jobs.ashbyhq.com/test/11111111-2222-3333-4444-555555555555/apply",
        "https://jobs.ashbyhq.com/test/11111111-2222-3333-4444-555555555555/settings",
    ] {
        assert!(Target::posting(bad).is_none(), "{bad}");
    }
}

#[test]
fn hosted_form_of_an_employer_page_is_never_submitted() {
    let target = Target::greenhouse("example", "123").unwrap();
    assert_eq!(
        target.form,
        "https://job-boards.greenhouse.io/embed/job_app?for=example&token=123"
    );
    assert!(!target.submits());
    // The lock is the same as for the posting itself.
    let direct = Target::posting(target.address()).unwrap();
    assert!(direct.submits());
    assert_eq!(direct.address(), target.address());
    for (board, id) in [
        ("example", "12a"),
        ("example", ""),
        ("", "1"),
        ("a/b", "1"),
        ("a&for=b", "1"),
        ("example", "1&token=2"),
        ("example", "1?x"),
        ("example", "1/"),
    ] {
        assert!(Target::greenhouse(board, id).is_none(), "{board} {id}");
    }
}

#[test]
fn documents_keep_their_name_and_match_their_type() {
    let pdf = |name: &str| Document::new(name, b"%PDF-synthetic".to_vec());
    assert_eq!(
        pdf("Lebenslauf Beispiel.PDF").unwrap().name,
        "Lebenslauf Beispiel.PDF"
    );
    assert_eq!(pdf("C:\\privat\\cv\n.pdf").unwrap().name, "cv.pdf");
    assert!(pdf("cv.docx").is_err() && pdf("cv").is_err());
    assert!(Document::new("cv.docx", b"PK\x03\x04synthetic".to_vec()).is_ok());
    assert!(Document::new("cv.pdf", b"not a document".to_vec()).is_err());
    let mut large = b"%PDF-".to_vec();
    large.resize(LIMIT + 1, 0);
    assert!(Document::new("cv.pdf", large).is_err());
}

#[test]
fn an_open_question_overrides_an_inconsistent_completion_flag() {
    let mut report = Report {
        complete: true,
        ..Report::default()
    };
    assert!(report.ready_to_submit());
    report.open.push("Arbeitserlaubnis".into());
    assert!(!report.ready_to_submit());
    assert!(!Report::default().ready_to_submit());
}

#[test]
fn page_labels_are_bounded() {
    let list = labels(vec!["a\u{7}b".into(), "x".repeat(500)]);
    assert_eq!((list[0].as_str(), list[1].len()), ("ab", 160));
    assert_eq!(labels(vec![String::new(); 90]).len(), 30);
}

// No network page, real employer, credentials or applicant files. Even if the
// submit handler fails, CSP blocks native submission and all external resources.
const FORM: &str = r#"<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; form-action 'none'">
<h1>Example vacancy</h1><form method=post>
<input name=name required><input name=email type=email required>
<input type=file name=resume required><button>Submit application</button></form>
<script>
window.count = 0;
document.querySelector('form').onsubmit = function(event) {
  event.preventDefault();
  ++window.count;
  const cv = this.resume.files[0];
  window.correct = this.querySelector('[name=name]').value === "Demo O'Example"
    && this.email.value === 'test@example.invalid' && cv.name === 'Lebenslauf Demo.pdf' && cv.size === 8;
  this.outerHTML = '<h2>Application submitted!</h2>';
};
</script>"#;

fn local_page(html: &str) -> String {
    let escaped = url::form_urlencoded::byte_serialize(html.as_bytes()).collect::<String>();
    format!("data:text/html,{}", escaped.replace('+', "%20"))
}

fn evaluate(page: &mut cdp::Page, expression: &str) -> Result<Value> {
    let reply = page.call(
        "Runtime.evaluate",
        json!({"expression":expression,"returnByValue":true}),
    )?;
    Ok(reply["result"]["value"].clone())
}

fn entered(page: &mut cdp::Page, url: &str, args: Value) -> Result<Report> {
    ensure!(find_form(page, url)? == "ready");
    match fill(page, args)? {
        Entered::Known(report) => Ok(report),
        _ => Err(anyhow!("nicht ausgefüllt")),
    }
}

// Field types from a public Greenhouse questions response, see docs/formularpruefung.md.
// No provider markup, remote scripts or application target.
const GREENHOUSE: &str = r#"<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; form-action 'none'; base-uri 'none'">
<h1>Musterstelle</h1>
<form method="post">
  <input name="first_name" required><input name="last_name" required>
  <input name="email" type="text" required><input name="phone">
  <input name="resume" type="file"><textarea name="resume_text"></textarea>
  <input name="cover_letter" type="file"><textarea name="cover_letter_text"></textarea>
  <label for="permit">Arbeitserlaubnis</label><select id="permit" required><option></option><option>Ja</option></select>
  <label for="origin">Fundort</label><select id="origin" required><option></option><option>Andere</option></select>
  <input name="details"><input name="profile"><input name="website">
  <label>IBAN <input name="iban" placeholder="DE00TEST"></label>
  <label>Ausweisnummer <input name="ausweisnummer" placeholder="TEST123"></label>
  <input type="hidden" name="longitude"><input type="hidden" name="latitude">
  <label>Wohnort <input name="location" required></label>
  <button type="submit">Submit application</button>
</form>
<script>
const form = document.forms[0];
window.clicks = window.submissions = 0;
form.addEventListener('submit', event => { event.preventDefault(); ++window.submissions });
form.querySelector('button').addEventListener('click', () => ++window.clicks);
</script>"#;

#[test]
#[ignore = "requires installed Chrome/Chromium; isolated data: form and fictional data only"]
fn offline_greenhouse_questions() -> Result<()> {
    let contact = Contact {
        first: "Jörg".into(),
        last: "Muster".into(),
        email: "test@example.invalid".into(),
        phone: "0000".into(),
        city: "Testort".into(),
        website: "https://example.invalid".into(),
        ..Default::default()
    };
    let bytes = b"PK\x03\x04\x00\xff";
    let cv = Document::new("lokal/Lebenslauf Ü.docx", bytes.to_vec())?;
    let args = arguments("Musterstelle", "Example GmbH", &contact, &cv);
    let mut page = cdp::Page::launch()?;
    let result = drive(&mut page, &local_page(GREENHOUSE), args.clone(), true);
    assert_eq!(result.stage, Stage::Filled);
    assert_eq!(
        result.filled,
        ["Vorname", "Nachname", "E-Mail", "Telefon", "Lebenslauf"]
    );
    assert_eq!(result.open, ["Arbeitserlaubnis", "Fundort", "Wohnort"]);
    // Count clicks as well as submit events: native validation could mask an attempted click.
    let untouched = r#"[clicks, submissions, form.cover_letter.files.length,
        form.resume_text.value, form.cover_letter_text.value, form.details.value,
        form.profile.value, form.website.value, form.longitude.value, form.latitude.value,
        form.location.value, ...Array.from(form.querySelectorAll('select'), el => el.selectedIndex)]"#;
    let empty = json!([0, 0, 0, "", "", "", "", "", "", "", "", 0, 0]);
    assert_eq!(evaluate(&mut page, untouched)?, empty);
    let sensitive = "[form.iban.value, form.ausweisnummer.value]";
    assert_eq!(evaluate(&mut page, sensitive)?, json!(["", ""]));
    let attachment = page.call(
        "Runtime.evaluate",
        json!({
            "expression": r#"(async () => {
                const file = form.resume.files[0];
                return [file.name, file.type, Array.from(new Uint8Array(await file.arrayBuffer()))];
            })()"#,
            "awaitPromise":true, "returnByValue":true
        }),
    )?;
    assert_eq!(
        attachment["result"]["value"],
        json!([
            "Lebenslauf Ü.docx",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            bytes
        ])
    );

    let removed = GREENHOUSE.replace(
        "</script>",
        "form.resume.onchange = () => { form.resume.value = ''; };</script>",
    );
    let result = drive(&mut page, &local_page(&removed), args.clone(), true);
    assert_eq!(result.stage, Stage::Filled);
    assert!(!result.filled.iter().any(|label| label == "Lebenslauf"));
    assert!(
        result
            .open
            .iter()
            .any(|label| label == "Lebenslauf selbst auswählen")
    );
    assert_eq!(
        evaluate(&mut page, "[clicks, submissions, form.resume.files.length]")?,
        json!([0, 0, 0])
    );

    // A previous choice by the user must survive the second pass.
    let previous = GREENHOUSE.replace(
        "</script>",
        r#"
        const transfer = new DataTransfer();
        transfer.items.add(new File(['vorher'], 'Vorhanden.pdf'));
        form.resume.files = transfer.files;
        form.phone.value = '1111';
        form.iban.value = 'DE00TEST';
        form.ausweisnummer.value = 'TEST123';
        </script>"#,
    );
    let result = drive(&mut page, &local_page(&previous), args, false);
    assert_eq!(result.stage, Stage::Filled);
    assert_eq!(result.filled, ["Vorname", "Nachname", "E-Mail"]);
    assert!(result.open.iter().any(|s| s == "Telefon prüfen"));
    assert!(
        result
            .open
            .iter()
            .any(|s| s == "Lebenslauf selbst auswählen")
    );
    assert_eq!(
        evaluate(&mut page, "[form.phone.value, form.resume.files[0].name]")?,
        json!(["1111", "Vorhanden.pdf"])
    );
    assert_eq!(evaluate(&mut page, untouched)?, empty);
    assert_eq!(
        evaluate(&mut page, sensitive)?,
        json!(["DE00TEST", "TEST123"])
    );
    Ok(())
}

#[test]
#[ignore = "requires installed Chrome/Chromium; local data: fixtures only"]
fn offline_chrome() -> Result<()> {
    let contact = Contact {
        first: "Demo".into(),
        last: "O'Example".into(),
        email: "test@example.invalid".into(),
        ..Default::default()
    };
    let cv = Document::new("Lebenslauf Demo.pdf", b"%PDF-\x00\xff\n".to_vec())?;
    let args = arguments("Example vacancy", "Example", &contact, &cv);
    let mut page = cdp::Page::launch()?;
    let url = local_page(FORM);

    let report = entered(&mut page, &url, args.clone())?;
    assert!(report.complete && report.open.is_empty(), "{report:?}");
    assert_eq!(report.filled, ["Name", "E-Mail", "Lebenslauf"]);
    assert_eq!(evaluate(&mut page, "count")?, 0);
    assert_eq!(page.step("receipt", Value::Null)?, "unclear");
    assert_eq!(page.step("submit", Value::Null)?, "clicked");
    assert_eq!(page.step("receipt", Value::Null)?, "confirmed");
    assert_eq!(evaluate(&mut page, "[count,correct]")?, json!([1, true]));
    assert_eq!(page.step("submit", Value::Null)?, "manual");
    assert_eq!(evaluate(&mut page, "count")?, 1);
    // The form can change even after the initial report, before the final click.
    for extra in [
        "<div role=radiogroup aria-required=true aria-label=Arbeitserlaubnis></div>",
        "<p>Mit dem Absenden willige ich in die Aufnahme in den Talentpool ein.</p>",
        "<p>By submitting, I agree to receive marketing communications.</p>",
    ] {
        let html = FORM.replace("<button>", &format!("{extra}<button>"));
        let outcome = drive(&mut page, &local_page(&html), args.clone(), true);
        assert_eq!(evaluate(&mut page, "count")?, 0, "{extra}");
        assert_eq!(outcome.stage, Stage::Filled);
        assert!(!outcome.open.is_empty(), "{extra}");

        assert!(entered(&mut page, &url, args.clone())?.complete);
        evaluate(
            &mut page,
            &format!("document.forms[0].insertAdjacentHTML('beforeend', '{extra}')"),
        )?;
        assert_eq!(page.step("submit", Value::Null)?, "manual", "{extra}");
        assert_eq!(evaluate(&mut page, "count")?, 0, "{extra}");
    }
    // With send=false the user still has an editable tab after the driver returns.
    let manual = drive(&mut page, &url, args.clone(), false);
    assert_eq!(manual.stage, Stage::Filled);
    assert!(manual.text.contains("nichts abgesendet"));
    evaluate(&mut page, "document.querySelector('[name=name]').select()")?;
    page.call("Input.insertText", json!({"text":"Manuelle Änderung"}))?;
    assert_eq!(
        evaluate(
            &mut page,
            "[count,document.querySelector('[name=name]').value]"
        )?,
        json!([0, "Manuelle Änderung"])
    );

    for (company, text) in [
        ("Example", "Thank you for applying to Example"),
        (
            "Example GmbH",
            "Vielen Dank für deine Bewerbung bei Example GmbH!",
        ),
    ] {
        let html = FORM.replace("Application submitted!", text);
        let mut named = args.clone();
        named["company"] = json!(company);
        let outcome = drive(&mut page, &local_page(&html), named, true);
        assert_eq!(outcome.stage, Stage::Confirmed, "{text}");
        assert_eq!(evaluate(&mut page, "[count,correct]")?, json!([1, true]));
    }

    let mut run = |html: &str, send: bool, values: &str| -> Result<(Outcome, Value)> {
        let outcome = drive(&mut page, &local_page(html), args.clone(), send);
        Ok((outcome, evaluate(&mut page, values)?))
    };
    let (outcome, count) = run(FORM, true, "count")?;
    assert_eq!((outcome.stage, count), (Stage::Confirmed, json!(1)));

    let ashby = FORM
        .replace("name=name required", "id=_systemfield_name required")
        .replace("name=email type=email", "name=_systemfield_email")
        .replace("name=resume required", "id=_systemfield_resume required");
    let (outcome, values) = run(
        &ashby,
        false,
        "[count,_systemfield_name.value,_systemfield_resume.files.length]",
    )?;
    assert_eq!(outcome.stage, Stage::Filled);
    assert_eq!(values, json!([0, "Demo O'Example", 1]));

    let split = FORM.replace(
        "<input name=name required>",
        "<input id=first_name><input id=last_name>",
    );
    let (outcome, values) = run(&split, false, "[count,first_name.value,last_name.value]")?;
    assert_eq!(outcome.stage, Stage::Filled);
    assert_eq!(values, json!([0, "Demo", "O'Example"]));

    // A different request on the same page must not receive the approved information.
    let newsletter = "<form id=news><input name=name><input name=email type=email></form>";
    let other = FORM.replace("</form>", &format!("</form>{newsletter}"));
    for html in [
        other.replace(
            "method=post",
            "method=post action='https://example.invalid'",
        ),
        other.replace("type=file", "type=file disabled"),
        other.replace(
            "name=email type=email required",
            "name=email type=email required form=news",
        ),
        FORM.replace(
            "name=email type=email",
            "name=referral_email type=email aria-label='E-Mail der Referenzperson'",
        ),
        FORM.replace(
            "name=email type=email",
            "name=email type=email aria-label='Reference email'",
        ),
    ] {
        let (outcome, values) = run(
            &html,
            true,
            "[count,...Array.from(document.querySelectorAll('input'),e=>e.value).filter(Boolean)]",
        )?;
        assert_eq!(
            (outcome.stage, values),
            (Stage::Nothing, json!([0])),
            "{html}"
        );
    }
    for change in [
        "document.querySelector('[type=file]').onchange = e => { window.seen = e.target.files.length; e.target.form.remove(); }",
        "document.querySelector('[name=name]').oninput = e => { window.seen = Number(!!e.target.value); e.target.form.remove(); }",
        "document.querySelector('[type=file]').onchange = e => { window.seen = e.target.files.length; setTimeout(()=>e.target.form.remove(), 15); }",
    ] {
        let html = other.replace("</script>", &format!("{change};</script>"));
        let (outcome, values) = run(
            &html,
            false,
            "[count,window.seen,news.querySelector('[name=name]').value,news.querySelector('[name=email]').value]",
        )?;
        assert_eq!(values, json!([0, 1, "", ""]), "{change}");
        assert_eq!(outcome.stage, Stage::Unclear, "{change}");
    }

    // An account, another recipient or a finished application: nothing is entered.
    let email = "[count,document.querySelector('[name=email]').value]";
    for extra in [
        "<input type=password>",
        "<input autocomplete=one-time-code>",
        "<input autocomplete=username>",
        "<button formaction='https://example.invalid'>Other</button>",
        "<h2>Application submitted!</h2>",
        "<h2>Thank you for applying to Example</h2>",
    ] {
        let html = FORM.replace("<form method=post>", &format!("<form method=post>{extra}"));
        let (outcome, values) = run(&html, true, email)?;
        assert_eq!(
            (outcome.stage, values),
            (Stage::Nothing, json!([0, ""])),
            "{extra}"
        );
    }
    let html = FORM.replace(
        "method=post",
        "method=post action='https://example.invalid'",
    );
    let (outcome, values) = run(&html, true, email)?;
    assert_eq!((outcome.stage, values), (Stage::Nothing, json!([0, ""])));

    // Known fields are filled in, the rest is reported and nothing is submitted.
    let title = FORM.replace("Example vacancy", "Different vacancy");
    let (outcome, values) = run(&title, true, email)?;
    assert_eq!(outcome.stage, Stage::Filled);
    assert_eq!(outcome.open, ["Stellentitel prüfen: „Different vacancy“"]);
    assert_eq!(values, json!([0, "test@example.invalid"]));
    let captcha = "Sicherheitsabfrage (CAPTCHA), falls sie erscheint";
    // Field mix seen on a public Lever page. There is a second upload for a
    // different document and a security prompt. Never use live forms in this test.
    let lever = FORM
        .replace("name=resume", "id=resume-upload-input name=resume")
        .replace(
            "<button>",
            r#"<input name=phone><input name=location>
            <label>Land<select required><option></option></select></label>
            <div class="application-question">
                <div class="application-label"><div class="text">Wunschtermin <span>✱</span></div></div>
                <div class="application-field"><input required name="cards[1]" placeholder="Eingabe"></div>
            </div>
            <input id=other type=file><input type=hidden id=hcaptchaResponseInput>
            <button id=hcaptchaSubmitBtn>"#,
        );
    let (outcome, values) = run(
        &lever,
        true,
        "[count,document.querySelector('[name=resume]').files.length,other.files.length,hcaptchaResponseInput.value]",
    )?;
    assert_eq!(outcome.stage, Stage::Filled);
    assert!(outcome.open.iter().any(|s| s == captcha));
    assert!(outcome.open.iter().any(|s| s == "Land"));
    assert!(outcome.open.iter().any(|s| s == "Wunschtermin"));
    assert_eq!(values, json!([0, 1, 0, ""]));
    for (extra, open) in [
        ("<div id=challenge-form></div>", captcha),
        ("<div data-sitekey=fake></div>", captcha),
        (
            "<div class=g-recaptcha><input name=x required></div>",
            captcha,
        ),
        (
            "<input name=resume type=file>",
            "Lebenslauf selbst auswählen",
        ),
        ("<input required>", "Pflichtfeld ohne Beschriftung"),
        ("<label>Gehalt * <input></label>", "Gehalt"),
        (
            "<label>Land<select required><option></select></label>",
            "Land",
        ),
        (
            "<fieldset><legend>Erlaubnis?</legend><input type=radio name=r required><input type=radio name=r required></fieldset>",
            "Erlaubnis?",
        ),
        (
            "<div contenteditable aria-required=true aria-label=Motivation></div>",
            "Motivation",
        ),
    ] {
        let html = FORM.replace("<button>", &format!("{extra}<button>"));
        let (outcome, values) = run(&html, true, email)?;
        assert_eq!(outcome.stage, Stage::Filled, "{extra}");
        assert_eq!(outcome.open, [open], "{extra}");
        assert_eq!(values, json!([0, "test@example.invalid"]), "{extra}");
    }
    let (outcome, _) = run(
        &FORM.replace("name=name required", "name=name value=Existing required"),
        true,
        email,
    )?;
    assert_eq!(outcome.open, ["Name prüfen"]);
    assert_eq!(outcome.filled, ["E-Mail", "Lebenslauf"]);
    for variation in [
        FORM.replace("<form method=post>", "<form method=post><input type=email>"),
        FORM.replace("<button>", "<input type=checkbox><button>"),
        FORM.replace("<button>", "<div role=textbox>Motivation?</div><button>"),
        FORM.replace("<button>", "<x-question>Motivation?</x-question><button>"),
        FORM.replace(
            "<button>",
            "<div><template shadowrootmode=open><input required></template></div><button>",
        ),
        FORM.replace("<button>", "<button>Submit application</button><button>"),
        FORM.replace("method=post", "method=get"),
        FORM.replace("<button>", "<button disabled>"),
    ] {
        let (outcome, count) = run(&variation, true, "count")?;
        assert_eq!(
            (outcome.stage, count),
            (Stage::Filled, json!(0)),
            "{variation}"
        );
    }
    let manual_click = FORM.replace(
        "window.count = 0;",
        "window.count = 0; document.querySelector('[type=file]').onchange = () => document.querySelector('button').click();"
    );
    let uncertain = FORM.replace("Application submitted!", "Please wait");
    for html in [manual_click, uncertain] {
        let (outcome, count) = run(&html, true, "count")?;
        assert_eq!((outcome.stage, count), (Stage::Unclear, json!(1)));
    }

    for replacement in [
        "Thank you for applying to Example GmbH",
        "Thank you for applying to Example if you completed all steps",
        "Thank you for applying to Example!</h2><p>Please verify your email.</p><h2>",
        "Thank you for applying to Example!</h2><h2>Application submitted!",
    ] {
        let html = FORM.replace("Application submitted!", replacement);
        let (outcome, count) = run(&html, true, "count")?;
        assert_eq!(
            (outcome.stage, count),
            (Stage::Unclear, json!(1)),
            "{replacement}"
        );
    }
    // Chrome can refuse fragment navigation of a data URL. Use the history API to
    // reproduce a change of address deterministically and verify the actual URL.
    for change in [
        "history.replaceState(null, '', '#next');",
        "setTimeout(() => history.replaceState(null, '', '#next'), 100);",
    ] {
        let moved = FORM.replace("++window.count;", &format!("++window.count; {change}"));
        let (outcome, values) = run(&moved, true, "[count,location.hash]")?;
        assert_eq!(values, json!([1, "#next"]));
        assert_eq!(outcome.stage, Stage::Unclear);
    }
    // A click handler can remove the form and show a success message without submitting.
    let swallowed = FORM.replace("</script>", r#"
        document.querySelector('button').onclick = event => {
            event.preventDefault();
            document.querySelector('form').outerHTML = '<h2>Thank you for applying to Example!</h2>';
        };
        </script>"#);
    let (outcome, count) = run(&swallowed, true, "count")?;
    assert_eq!((outcome.stage, count), (Stage::Unclear, json!(0)));

    let synthetic = FORM.replace(
        "</script>",
        r#"
        document.querySelector('button').onclick = function(event) {
            event.preventDefault();
            this.form.dispatchEvent(new SubmitEvent('submit', {bubbles:true, submitter:this}));
        };
        </script>"#,
    );
    let (outcome, count) = run(&synthetic, true, "count")?;
    assert_eq!((outcome.stage, count), (Stage::Unclear, json!(1)));

    for mutation in [
        "document.querySelector('form').action = 'https://example.invalid'",
        "document.querySelector('[name=email]').value = 'other@example.invalid'",
        "document.querySelector('button').setAttribute('formaction','https://example.invalid')",
        "document.querySelector('input[type=file]').value = ''",
        "document.body.dispatchEvent(new Event('pointerdown'))",
        "document.querySelector('h1').textContent = 'Another vacancy'",
    ] {
        assert!(entered(&mut page, &url, args.clone())?.complete);
        evaluate(&mut page, mutation)?;
        assert_eq!(page.step("submit", Value::Null)?, "manual", "{mutation}");
        assert_eq!(evaluate(&mut page, "count")?, 0);
    }
    Ok(())
}

/// Manual acceptance against a local, blank copy of a Lever application.
#[test]
#[ignore = "requires a saved public form and Chrome, see docs/formularpruefung.md"]
fn local_lever_form() -> Result<()> {
    let path = std::env::var_os("JOBFINDER_TEST_LEVER_HTML").ok_or_else(|| anyhow!("HTML"))?;
    let meta = std::fs::metadata(&path)?;
    ensure!(meta.is_file() && meta.len() < 2_000_000);
    let doc = scraper::Html::parse_document(&std::fs::read_to_string(path)?);
    let selector = scraper::Selector::parse("form#application-form").unwrap();
    let mut forms = doc.select(&selector);
    let form = forms.next().ok_or_else(|| anyhow!("Formular fehlt"))?;
    ensure!(forms.next().is_none() && form.attr("action").is_none());
    let other = scraper::Selector::parse("meta,base,iframe,object,embed,[formaction]").unwrap();
    ensure!(form.select(&other).next().is_none());
    // The form markup is not distributed. No site scripts, resources or
    // outbound actions are allowed. The test only uses the fill operation.
    let html = format!(
        r#"<meta charset="utf-8"><meta http-equiv="Content-Security-Policy"
        content="default-src 'none'; script-src 'none'; base-uri 'none'; form-action 'none'">
        <h1>Musterstelle</h1>{}"#,
        form.html()
    );
    let mut page = cdp::Page::launch()?;
    ensure!(find_form(&mut page, &local_page(&html))? == "ready");
    let baseline = r#"(() => {
        const f = document.forms[0];
        window.attempts = 0;
        for (const event of ['click', 'submit']) {
            f.addEventListener(event, e => { e.preventDefault(); ++window.attempts }, true);
        }
        window.rest = () => JSON.stringify(Array.from(f.elements)
            .filter(e => !['name', 'email', 'phone', 'resume'].includes(e.name))
            .map(e => [e.value, e.checked, e.selectedIndex, e.files?.length]));
        window.initial = window.rest();
        return ['name','email','phone','resume'].every(name => f.elements[name]?.value === '');
    })()"#;
    ensure!(evaluate(&mut page, baseline)? == true);
    let contact = Contact {
        first: "Demo".into(),
        last: "Muster".into(),
        email: "test@example.invalid".into(),
        phone: "0000".into(),
        ..Default::default()
    };
    let cv = Document::new("Test.pdf", b"%PDF-1.7".to_vec())?;
    let Entered::Known(report) = fill(
        &mut page,
        arguments("Musterstelle", "Example GmbH", &contact, &cv),
    )?
    else {
        return Err(anyhow!("Testformular nicht ausgefüllt"));
    };
    assert_eq!(report.filled, ["Name", "E-Mail", "Telefon", "Lebenslauf"]);
    ensure!(!report.complete && report.open.len() >= 4);
    ensure!(report.open.iter().any(|label| label.contains("CAPTCHA")));
    ensure!(
        !report
            .open
            .iter()
            .any(|label| label.starts_with("cards[") || label == "Type your response")
    );
    let checks = r#"(() => {
        const fields = document.forms[0].elements;
        return [window.attempts, window.initial === window.rest(),
            fields.name.value === 'Demo Muster', fields.email.value === 'test@example.invalid',
            fields.phone.value === '0000', fields.resume.files[0]?.name === 'Test.pdf'];
    })()"#;
    assert_eq!(
        evaluate(&mut page, checks)?,
        json!([0, true, true, true, true, true])
    );
    println!(
        "{} ausgefüllt, {} offen, keine Übermittlung",
        report.filled.len(),
        report.open.len()
    );
    Ok(())
}

#[test]
#[ignore = "requires installed Chrome/Chromium; local data: fixtures only"]
fn reviewed_form_checks_the_visible_posting_before_and_during_each_transfer() -> Result<()> {
    let title = "Example vacancy";
    let cv = Document::new("Test.pdf", b"%PDF-1.7".to_vec())?;
    let contact = Contact {
        first: "Demo".into(),
        last: "Muster".into(),
        email: "test@example.invalid".into(),
        ..Default::default()
    };
    let args = arguments(title, "Example", &contact, &cv);
    // Also cover the exact entry point used after the user's final approval.
    let target = Target {
        posting: "Example".into(),
        form: local_page(&FORM.replace("Example vacancy", "Another role")),
        submits: true,
    };
    let outcome = assist(&target, title, "Example", &contact, &cv, false)?;
    assert_eq!(outcome.stage, Stage::Nothing);
    assert!(outcome.text.contains("Stellentitel"));
    let mut page = cdp::Page::for_posting(title)?;
    let fields = "[count,document.querySelector('[name=name]').value,document.querySelector('[name=email]').value,document.querySelector('[name=resume]').files.length]";
    let empty = json!([0, "", "", 0]);
    for heading in [
        "<h1>Another role</h1>",
        "<h1>Example vacancy</h1><h1>Example vacancy</h1>",
        "<h1 hidden>Example vacancy</h1>",
        "<h1>Example vacancy</h1><div role=heading aria-level=1>Another role</div>",
        "<h2>Example vacancy</h2>",
        "",
    ] {
        let html = FORM.replace("<h1>Example vacancy</h1>", heading);
        for send in [false, true] {
            let outcome = drive(&mut page, &local_page(&html), args.clone(), send);
            assert_eq!(evaluate(&mut page, fields)?, empty, "{heading}");
            assert_eq!(outcome.stage, Stage::Nothing, "{heading}");
            assert!(
                outcome.text.contains("Stellentitel") && !outcome.text.contains("Another role")
            );
        }
    }
    // Later arguments are not proof that the approved role changed.
    let mut changed = args.clone();
    changed["title"] = json!("Another role");
    assert_eq!(
        drive(&mut page, &local_page(FORM), changed, true).stage,
        Stage::Nothing
    );
    assert_eq!(evaluate(&mut page, fields)?, empty);
    // A correct initial heading does not authorize edits after it changes.
    assert_eq!(find_form(&mut page, &local_page(FORM))?, "ready");
    evaluate(
        &mut page,
        "document.querySelector('h1').innerText='Changed'",
    )?;
    assert!(matches!(fill(&mut page, args.clone())?, Entered::Nothing));
    assert_eq!(evaluate(&mut page, fields)?, empty);
    for heading in [
        "<h1>Example vacancy</h1>",
        "<div class=posting-headline><h2>Example vacancy</h2></div>",
    ] {
        let html = FORM
            .replace("<h1>Example vacancy</h1>", heading)
            .replace("</script>", "document.querySelector('[name=name]').oninput=()=>document.querySelector('h1,h2').innerText='Changed';</script>");
        let outcome = drive(&mut page, &local_page(&html), args.clone(), true);
        assert_eq!(
            evaluate(&mut page, fields)?,
            json!([0, "Demo Muster", "", 0])
        );
        assert_eq!(outcome.stage, Stage::Unclear);
        assert!(outcome.text.contains("Stellentitel") && outcome.text.contains("nicht absenden"));
    }
    // A changed posting after a clean report cancels the last click and
    // must not recommend finishing an application for the wrong role.
    assert!(entered(&mut page, &local_page(FORM), args.clone())?.complete);
    evaluate(
        &mut page,
        "document.querySelector('h1').innerText='Changed after report'",
    )?;
    let mut result = Outcome::new(Stage::Filled, UNSENT);
    let response = page.step("submit", Value::Null)?;
    assert!(!result.check_submit_reply(Some(&response)));
    assert_eq!(evaluate(&mut page, "count")?, 0);
    assert_eq!(result.stage, Stage::Unclear);
    assert!(result.text.contains("Stellentitel") && result.text.contains("nicht absenden"));
    assert!(!result.text.contains("selbst absenden"));
    // Lever-style role headings can allow filling, never an extra click.
    let html = FORM.replace(
        "<h1>Example vacancy</h1>",
        "<div class=posting-headline><h2> Example   vacancy </h2></div>",
    );
    let outcome = drive(&mut page, &local_page(&html), args.clone(), true);
    assert_eq!(outcome.stage, Stage::Filled);
    assert_eq!(
        evaluate(&mut page, fields)?,
        json!([0, "Demo Muster", "test@example.invalid", 1])
    );
    let outcome = drive(&mut page, &local_page(FORM), args.clone(), false);
    assert_eq!(outcome.stage, Stage::Filled);
    assert_eq!(
        evaluate(&mut page, fields)?,
        json!([0, "Demo Muster", "test@example.invalid", 1])
    );
    let outcome = drive(&mut page, &local_page(FORM), args, true);
    assert_eq!(outcome.stage, Stage::Confirmed);
    assert_eq!(evaluate(&mut page, "count")?, 1);
    Ok(())
}
