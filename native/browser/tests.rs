use super::*;
use std::fs;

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
        assert!(!supported(bad), "{bad}");
    }
}

#[test]
fn resume_limits_generic_names_and_private_errors() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("private-name.PDF");
    let error = resume(&path).err().unwrap().to_string();
    assert!(!error.contains("private-name"));
    fs::write(&path, b"not a document")?;
    assert!(resume(&path).is_err());
    fs::write(&path, b"%PDF-synthetic")?;
    assert_eq!(resume(&path)?.name, "resume.pdf");
    File::options()
        .write(true)
        .open(&path)?
        .set_len(LIMIT + 1)?;
    assert!(resume(&path).is_err());
    let word = dir.path().join("private-name.docx");
    fs::write(&word, b"PK\x03\x04synthetic")?;
    assert_eq!(resume(&word)?.name, "resume.docx");
    assert!(assist("file:///invalid", &Contact::default(), &word, true).is_err());
    Ok(())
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
    && this.email.value === 'test@example.invalid' && cv.name === 'resume.pdf' && cv.size === 8;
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

#[test]
#[ignore = "requires installed Chrome/Chromium; local data: fixtures only"]
fn offline_chrome() -> Result<()> {
    let contact = Contact {
        expected_title: "Example vacancy".into(),
        first: "Demo".into(),
        last: "O'Example".into(),
        email: "test@example.invalid".into(),
        phone: String::new(),
    };
    let cv = Resume {
        bytes: b"%PDF-\x00\xff\n".to_vec(),
        name: "resume.pdf",
        mime: "application/pdf",
    };
    let mut page = cdp::Page::launch()?;
    let url = local_page(FORM);
    let another = local_page(&FORM.replace("Example vacancy", "Different vacancy"));
    assert_eq!(
        prepare(&mut page, &another, &contact, &cv)?,
        Preparation::Manual
    );
    assert_eq!(
        evaluate(&mut page, "document.querySelector('[type=email]').value")?,
        ""
    );
    assert_eq!(
        prepare(&mut page, &url, &contact, &cv)?,
        Preparation::Filled
    );
    assert_eq!(evaluate(&mut page, "count")?, 0);
    assert_eq!(page.step("submit", Value::Null)?, "clicked");
    assert_eq!(page.step("receipt", Value::Null)?, "confirmed");
    assert_eq!(evaluate(&mut page, "[count,correct]")?, json!([1, true]));
    assert_eq!(page.step("submit", Value::Null)?, "manual");
    assert_eq!(evaluate(&mut page, "count")?, 1);
    assert_eq!(drive(&mut page, &url, &contact, &cv, true), CONFIRMED);
    assert_eq!(evaluate(&mut page, "count")?, 1);

    let ashby = FORM
        .replace("name=name required", "id=_systemfield_name required")
        .replace("name=email type=email", "name=_systemfield_email")
        .replace("name=resume required", "id=_systemfield_resume required");
    assert_eq!(
        drive(&mut page, &local_page(&ashby), &contact, &cv, false),
        FILLED
    );
    assert_eq!(
        evaluate(
            &mut page,
            "[count,_systemfield_name.value,_systemfield_resume.files.length]"
        )?,
        json!([0, "Demo O'Example", 1])
    );

    let split = FORM.replace(
        "<input name=name required>",
        "<input id=first_name><input id=last_name>",
    );
    assert_eq!(
        drive(&mut page, &local_page(&split), &contact, &cv, false),
        FILLED
    );
    assert_eq!(
        evaluate(&mut page, "[count,first_name.value,last_name.value]")?,
        json!([0, "Demo", "O'Example"])
    );
    for extra in [
        "<input type=password>",
        "<input autocomplete=one-time-code>",
        "<input autocomplete=username>",
        "<div id=challenge-form></div>",
        "<div data-sitekey=fake></div>",
        "<input type=email>",
        "<input name=resume type=file>",
        "<button formaction='https://example.invalid'>Other</button>",
        "<h2>Application submitted!</h2>",
    ] {
        let html = FORM.replace("<form method=post>", &format!("<form method=post>{extra}"));
        assert_eq!(
            drive(&mut page, &local_page(&html), &contact, &cv, true),
            MANUAL,
            "{extra}"
        );
        assert_eq!(
            evaluate(
                &mut page,
                "[count,document.querySelector('[name=email]').value]"
            )?,
            json!([0, ""])
        );
    }
    for variation in [
        FORM.replace("<button>", "<input required><button>"),
        FORM.replace("<button>", "<input type=checkbox><button>"),
        FORM.replace("<button>", "<div contenteditable>Motivation?</div><button>"),
        FORM.replace("<button>", "<div role=textbox>Motivation?</div><button>"),
        FORM.replace("<button>", "<x-question>Motivation?</x-question><button>"),
        FORM.replace(
            "<button>",
            "<div><template shadowrootmode=open><input required></template></div><button>",
        ),
        FORM.replace("<button>", "<button>Submit application</button><button>"),
        FORM.replace("method=post", "method=get"),
        FORM.replace(
            "method=post",
            "method=post action='https://example.invalid'",
        ),
        FORM.replace("name=name required", "name=name value=Existing required"),
        FORM.replace("<button>", "<button disabled>"),
    ] {
        assert_eq!(
            drive(&mut page, &local_page(&variation), &contact, &cv, true),
            MANUAL,
            "{variation}"
        );
        assert_eq!(evaluate(&mut page, "count")?, 0);
    }
    for mutation in [
        "document.querySelector('form').action = 'https://example.invalid'",
        "document.querySelector('[name=email]').value = 'other@example.invalid'",
        "document.querySelector('button').setAttribute('formaction','https://example.invalid')",
        "document.querySelector('input[type=file]').value = ''",
        "document.body.dispatchEvent(new Event('pointerdown'))",
        "document.querySelector('h1').textContent = 'Another vacancy'",
    ] {
        assert_eq!(
            prepare(&mut page, &url, &contact, &cv)?,
            Preparation::Filled
        );
        evaluate(&mut page, mutation)?;
        assert_eq!(page.step("submit", Value::Null)?, "manual", "{mutation}");
        assert_eq!(evaluate(&mut page, "count")?, 0);
    }
    let manual_click = FORM.replace(
        "window.count = 0;",
        "window.count = 0; document.querySelector('[type=file]').onchange = () => document.querySelector('button').click();"
    );
    assert_eq!(
        drive(&mut page, &local_page(&manual_click), &contact, &cv, true),
        UNCLEAR
    );
    assert_eq!(evaluate(&mut page, "count")?, 1);
    let uncertain = FORM.replace("Application submitted!", "Please wait");
    assert_eq!(
        drive(&mut page, &local_page(&uncertain), &contact, &cv, true),
        UNCLEAR
    );
    assert_eq!(evaluate(&mut page, "count")?, 1);
    Ok(())
}
