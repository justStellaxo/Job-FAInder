use super::*;
use crate::model::Mode;
use std::io::Write;
use std::net::TcpListener;

fn parse(source: &str, board: &str, body: &str) -> Result<Vec<Job>> {
    let mut batch = Batch::default();
    listings::read(source, board, body, &mut batch)?;
    Ok(batch.jobs)
}

fn idle() -> AtomicBool {
    AtomicBool::new(false)
}

fn one(source: &str, body: &str) -> Job {
    let board = if BOARDS.contains(&source) {
        "acme"
    } else if FEEDS.contains(&source) {
        "latest"
    } else {
        ""
    };
    let mut jobs = parse(source, board, body).unwrap();
    assert_eq!(jobs.len(), 1, "{source}: {jobs:?}");
    let job = jobs.pop().unwrap();
    assert_eq!(job.source, source);
    assert!(job.url.starts_with("https://"));
    job
}

#[test]
fn board_probe_shows_the_employer_without_overwriting_company_data() {
    let source = Source::new("Lever", "netlight");
    let mut batch = Batch::from(vec![Job {
        title: "Beratung".into(),
        company: source.board.clone(),
        ..Default::default()
    }]);
    let summary_text = summary(&source, &batch).unwrap();
    assert!(summary_text.contains("1 Stelle gefunden"));
    assert!(summary_text.ends_with("bei Netlight"));
    batch.jobs[0].company = "Standort GmbH".into();
    assert!(
        summary(&source, &batch)
            .unwrap()
            .ends_with("bei Standort GmbH")
    );
    assert_eq!(employer_name(&Source::new("Pinpoint", "netlight")), None);
}

#[test]
fn unnamed_board_probe_marks_an_id_instead_of_claiming_a_company() {
    for name in NAMELESS.iter().copied().chain(["Greenhouse"]) {
        let source = Source::new(name, "unknown-board");
        let batch = Batch::from(vec![Job {
            title: "Test".into(),
            company: source.board.clone(),
            ..Default::default()
        }]);
        let text = summary(&source, &batch).unwrap();
        assert!(text.contains("Board-Kennung unknown-board"));
        assert!(!text.contains("bei unknown-board"));
    }
}

#[test]
fn board_and_feed_endpoints_are_fixed() {
    assert_eq!(BOARDS.len(), 11);
    assert_eq!(FEEDS.len(), 10);
    let urls: HashSet<_> = BOARDS
        .iter()
        .chain(FEEDS)
        .map(|s| endpoint(s, "company-1").unwrap())
        .collect();
    assert_eq!(urls.len(), BOARDS.len() + FEEDS.len());
    assert!(urls.iter().all(|url| url.scheme() == "https"));
    for source in BOARDS {
        for board in [
            "",
            "foo.bar",
            "../",
            "https://example.org",
            "a?x=y",
            "a@b",
            "_abc",
            "a%2Fb",
        ] {
            assert!(endpoint(source, board).is_err());
        }
    }
    for source in [
        "Personio",
        "Recruitee",
        "Teamtailor",
        "softgarden",
        "Pinpoint",
    ] {
        assert!(endpoint(source, "a_b").is_err());
    }
    for source in FEEDS {
        assert_eq!(
            endpoint(source, "").unwrap(),
            endpoint(source, "latest").unwrap()
        );
    }
    assert!(endpoint("Other", "acme").is_err());
}

#[test]
fn greenhouse_html_and_namespaced_ids() {
    let body = r#"{"jobs":[{"id":123,"title":"R&amp;D Engineer","location":{"name":"Berlin"},
        "absolute_url":"https://example.org/jobs/123",
        "content":"&lt;p&gt;Build APIs&lt;/p&gt;&lt;script&gt;discard()&lt;/script&gt;"}]}"#;
    let job = one("Greenhouse", body);
    assert_eq!(job.company, "acme");
    assert_eq!(job.location, "Berlin");
    assert_eq!(job.title, "R&D Engineer");
    assert_eq!(job.description, "Build APIs");
    assert!(!job.remote);
    assert_eq!(
        job.id,
        one("Greenhouse", &body.replace("Engineer", "Developer")).id
    );
    assert_ne!(job.id, parse("Greenhouse", "other", body).unwrap()[0].id);
    assert_ne!(job.id, one("Ashby", body).id);
}

#[test]
fn greenhouse_pay_ranges_keep_cents_currency_and_regional_notes() {
    let job = one(
        "Greenhouse",
        r#"{"jobs":[{"id":42,"title":"Test","absolute_url":"https://example.invalid/job",
            "pay_input_ranges":[
                {"min_cents":5000000,"max_cents":7500000,"currency_type":"USD","title":"New York","blurb":"&lt;p&gt;Grundgehalt pro Jahr&lt;/p&gt;"},
                {"min_cents":"2005","max_cents":2005,"currency_type":"EUR","title":"Berlin","blurb":"<p>pro Stunde</p><script>weg()</script>"},
                {"min_cents":425050,"currency_type":"CHF"},
                {"max_cents":5600000},
                {"min_cents":0,"max_cents":0},
                {"min_cents":2000,"max_cents":10}
            ]}]}"#,
    );
    assert_eq!(
        job.details.salary,
        "50000–75000 USD · New York · Grundgehalt pro Jahr\n20,05 EUR · Berlin · pro Stunde\nab 4250,50 CHF / Zeitraum offen\nbis 56000 Währung offen / Zeitraum offen"
    );
    assert!(job.details.summary().contains("Vergütung laut Quelle"));
    assert!(crate::model::salary::Salary::parse(&job.details.salary).is_none());
    let fallback = one(
        "Greenhouse",
        r#"{"jobs":[{"id":43,"title":"Test","absolute_url":"https://example.invalid/other",
            "pay_input_ranges":[{},{"min_cents":"unbekannt","max_cents":-1}],
            "salary":"55000 EUR pro Jahr"}]}"#,
    );
    assert_eq!(fallback.details.salary, "55000 EUR pro Jahr");
}

#[test]
fn lever_sections_and_fallback_url() {
    let job = one(
        "Lever",
        r#"[{"id":"abc","text":"Platform Engineer",
        "applyUrl":"https://jobs.lever.co/acme/abc/apply","categories":{"location":"Remote - Germany"},
        "openingPlain":"Welcome","descriptionPlain":"Kubernetes","lists":[{"content":"<li>Python</li>"}],
        "additionalPlain":"Apply"}]"#,
    );
    assert_eq!(job.title, "Platform Engineer");
    assert_eq!(job.description, "Welcome Kubernetes Python Apply");
    assert!(job.remote);
}

#[test]
fn employer_json_variants() {
    let ashby = one(
        "Ashby",
        r#"{"jobs":[{"id":"abc","title":"Developer","isRemote":true,
        "descriptionPlain":"Build software","jobUrl":"https://jobs.ashbyhq.com/acme/abc"}]}"#,
    );
    assert!(ashby.remote);
    let smart = one(
        "SmartRecruiters",
        r#"{"content":[{"id":11,"name":"Developer",
        "company":{"name":"Example"},"location":{"city":"Paris","remote":true,"hybrid":true}}]}"#,
    );
    assert_eq!(smart.company, "Example");
    assert_eq!(smart.url, "https://jobs.smartrecruiters.com/acme/11");
    assert_eq!(smart.location, "Paris");
    assert!(!smart.remote);
    let recruitee = one(
        "Recruitee",
        r#"{"offers":[{"id":42,"title":"QA",
        "locations":[{"city":"Berlin","country":"DE"},{"city":"Hidden","hidden":true}],
        "careers_url":"https://acme.recruitee.com/o/qa"}]}"#,
    );
    assert_eq!(recruitee.location, "Berlin, DE");
    let workable = one(
        "Workable",
        r#"{"name":"Example","jobs":[{"shortcode":"A1","title":"QA",
        "telecommuting":true,"shortlink":"https://apply.workable.com/j/A1/"}]}"#,
    );
    assert_eq!(workable.company, "Example");
    assert!(workable.remote);
}

#[test]
fn provider_dates_and_pay_keep_their_original_units() {
    let ashby = one(
        "Ashby",
        r#"{"jobs":[{"id":"a","title":"Test","jobUrl":"https://example.org/a","employmentType":"FullTime","publishedAt":"2026-12-11T09:30:00Z","compensation":{"compensationTierSummary":"€20 / hour"}}]}"#,
    );
    assert_eq!(ashby.details.published, "2026-12-11");
    assert_eq!(ashby.details.contract, "FullTime");
    assert_eq!(ashby.details.salary, "€20 / hour");
    assert!(ashby.details.expires.is_empty());
    let personio = one(
        "Personio",
        "<workzag-jobs><position><id>1</id><name>Test</name><createdAt>2026-12-01</createdAt><schedule>full-time</schedule><employmentType>permanent</employmentType></position></workzag-jobs>",
    );
    assert_eq!(personio.details.published, "2026-12-01");
    assert_eq!(personio.details.contract, "permanent, full-time");
}

#[test]
fn personio_xml() {
    let personio = one(
        "Personio",
        r#"<?xml version="1.0"?><workzag-jobs><position>
        <id>42</id><name>Entwicklung</name><subcompany>Example</subcompany><office>Berlin</office>
        <additionalOffices><office>Hamburg</office></additionalOffices><jobDescriptions>
        <jobDescription><value><![CDATA[<p>Rust</p>]]></value></jobDescription>
        <jobDescription><value>R&amp;D</value></jobDescription></jobDescriptions>
        </position></workzag-jobs>"#,
    );
    assert_eq!(personio.url, "https://acme.jobs.personio.de/job/42");
    assert_eq!(personio.company, "Example");
    assert_eq!(personio.location, "Berlin, Hamburg");
    assert_eq!(personio.description, "Rust R&D");
}

#[test]
fn personio_keeps_work_mode_evidence_in_separate_sections() {
    for (second, expected) in [
        ("Teilzeit nicht möglich", Mode::Remote),
        ("Homeoffice nicht möglich", Mode::Unknown),
    ] {
        let body = format!(
            "<workzag-jobs><position><id>1</id><name>Buchhaltung</name><jobDescriptions>
             <jobDescription><value>Homeoffice möglich</value></jobDescription>
             <jobDescription><value>{second}</value></jobDescription>
             </jobDescriptions></position></workzag-jobs>"
        );
        let mut job = one("Personio", &body);
        assert_eq!(job.mode(), expected, "{second}");
        job.settle_mode();
        assert_eq!(job.mode(), expected, "{second}");
        let mut workspace = crate::model::Workspace::default();
        workspace.profile.remote = true;
        assert!(workspace.add(job, None).is_some());
    }
}

#[test]
fn rss_variants_and_invalid_xml() {
    let rss = r#"<rss xmlns:tt="urn:tt"><channel><title>Example</title>
        <item><title>Foo: Developer</title><link>https://example.org/jobs/42</link>
        <tt:locations><tt:location><tt:city>Berlin</tt:city></tt:location></tt:locations>
        <tt:remoteStatus>fully_remote</tt:remoteStatus></item></channel></rss>"#;
    let team = one("Teamtailor", rss);
    assert_eq!(team.location, "Berlin");
    assert_eq!(team.company, "Example");
    assert!(team.remote);
    let wwr = one(
        "We Work Remotely",
        &rss.replace("<item>", "<item><region>Europe</region>"),
    );
    assert_eq!(wwr.company, "Foo");
    assert_eq!(wwr.title, "Developer");
    assert_eq!(wwr.location, "Europe");
    assert!(wwr.remote);
    for invalid in [
        &format!("<!DOCTYPE rss>{rss}"),
        "<rss/>",
        "<html/>",
        "<workzag-jobs/>",
    ] {
        assert!(parse("Teamtailor", "acme", invalid).is_err());
    }
}

#[test]
fn json_feed_variants() {
    let arbeitnow = one(
        "Arbeitnow",
        r#"{"data":[{"slug":"abc","title":"Engineer","remote":false,
        "company_name":"Example","url":"https://www.arbeitnow.com/jobs/abc"}]}"#,
    );
    assert_eq!(arbeitnow.company, "Example");
    assert!(!arbeitnow.remote);
    // "remote": false only means "not flagged": the text decides, unclear jobs stay.
    let mut w = crate::model::Workspace::default();
    w.profile.remote = true;
    for (title, mode) in [
        ("Engineer", Mode::Unknown),
        ("Engineer - Remote (Europe)", Mode::Remote),
    ] {
        let job = Job {
            id: title.into(),
            url: String::new(),
            title: title.into(),
            ..arbeitnow.clone()
        };
        let key = w.add(job, None).expect(title);
        assert_eq!(w.entries[&key].job.mode(), mode, "{title}");
    }
    let jobicy = one(
        "Jobicy",
        r#"{"jobs":[{"id":1,"jobTitle":"QA","jobGeo":"Europe",
        "companyName":"Example","jobDescription":"<p>Tests</p>","url":"https://jobicy.com/job/1"}]}"#,
    );
    assert_eq!(jobicy.location, "Europe");
    assert_eq!(jobicy.description, "Tests");
    let remote_ok = one(
        "Remote OK",
        r#"[{"legal":"Notice"},{"id":"1","position":"QA",
        "company":"Example","url":"https://remoteok.com/jobs/1"}]"#,
    );
    let remotive = one(
        "Remotive",
        r#"{"jobs":[{"id":1,"title":"QA","candidate_required_location":"USA",
        "url":"https://remotive.com/jobs/1"}]}"#,
    );
    assert_eq!(remotive.location, "USA");
    let himalayas = one(
        "Himalayas",
        r#"{"jobs":[{"guid":"abc","title":"QA",
        "locationRestrictions":["USA",{"name":"UK"}],"applicationLink":"https://example.org/jobs/1"}]}"#,
    );
    assert_eq!(himalayas.location, "USA, UK");
    assert!(
        [jobicy, remote_ok, remotive, himalayas]
            .iter()
            .all(|j| j.remote)
    );
}

#[test]
fn only_the_remote_ok_terms_header_is_skipped() -> Result<()> {
    let lever = r#"[{"id":"a","text":"Koch","hostedUrl":"https://example.org/a","legal":null},
                    {"id":"b","text":"Service","hostedUrl":"https://example.org/b","legal":"Info"}]"#;
    let batch = pages("Lever", &idle(), |_| Ok(lever.into()))?;
    assert_eq!((batch.loaded, batch.jobs.len()), (2, 2));
    assert_eq!(
        batch.listing(&Source::new("Lever", "acme"), "Lever:acme:a"),
        Listing::Open
    );
    let job = r#"{"id":"1","position":"QA","url":"https://example.org/1","legal":"Info"}"#;
    for header in ["", r#"{"legal":"Notice"},"#] {
        let batch = pages("Remote OK", &idle(), |_| Ok(format!("[{header}{job}]")))?;
        assert_eq!((batch.loaded, batch.rejected, batch.jobs.len()), (1, 0, 1));
    }
    Ok(())
}

#[test]
fn skips_unpublished_expired_duplicate_or_unsafe_jobs() {
    let jobs = r#"{"jobs":[null,{},
        {"id":1,"title":"Open","url":"https://example.org","expiryDate":"2099-01-01T00:00:00Z"},
        {"id":1,"title":"Duplicate","url":"https://example.org/other"},
        {"id":2,"title":"Expired","url":"https://example.org","expiryDate":"2020-01-01"},
        {"id":3,"title":"Expired","url":"https://example.org","expiryDate":12345},
        {"id":4,"title":"Closed","url":"https://example.org","status":"CLOSED"},
        {"id":5,"title":"Hidden","url":"https://example.org","isListed":false},
        {"id":6,"title":"Unsafe","url":"javascript:alert(1)"},
        {"id":7,"title":"Unsafe","url":"https://user:pass@example.org"},
        {"id":8,"title":"<style>Hidden</style>","url":"https://example.org"}
    ]}"#;
    assert_eq!(one("Ashby", jobs).title, "Open");
    assert!(parse("Ashby", "acme", "{}").is_err());
    assert!(parse("Lever", "acme", "<html/>").is_err());
}

#[test]
fn searxng_parameters_results_and_redaction() {
    for base in [
        "http://localhost:8080",
        "http://127.0.0.1:8000/prefix/",
        "https://[::1]/prefix/search/",
    ] {
        let url = search_url(base, "C++ & Rust", "Köln").unwrap();
        assert!(matches!(url.path(), "/search" | "/prefix/search"));
        assert_eq!(
            url.query().unwrap(),
            "q=Stellenausschreibung+C%2B%2B+%26+Rust+K%C3%B6ln+%28%22jetzt+bewerben%22+OR+%22m%2Fw%2Fd%22%29+-site%3Aindeed.com+-site%3Aindeed.de&format=json&language=de"
        );
    }
    for base in [
        "https://name:secret@localhost",
        "https://localhost/?key=secret",
        "https://example.org/secret",
        "http://example.org/secret",
        "file:///secret",
    ] {
        let err = search_url(base, "secret", "").unwrap_err();
        assert!(!format!("{err:?}").contains("secret"));
    }
    let job = one(
        "SearXNG",
        r#"{"results":[{"title":"<b>Engineer</b>","url":"https://www.example.org/1",
        "content":"Remote <b>Rust</b>"},{"title":"Invalid","url":"file:///example"}]}"#,
    );
    assert_eq!(job.company, "example.org");
    assert_eq!(job.description, "Remote Rust");
    assert!(job.remote);
}

#[test]
fn portals_search_the_first_title_in_the_first_place() {
    let links = portals("C++ / R&D, Koch", "Köln, Hamburg");
    assert_eq!(links.len(), 116);
    assert_eq!(links.iter().filter(|link| link.filled).count(), 20);
    assert!(links.iter().all(|p| {
        Url::parse(&p.url).unwrap().scheme() == "https"
            && !p.url.contains("Koch")
            && !p.url.contains("Hamburg")
    }));
    let get = |name: &str| &links.iter().find(|p| p.name == name).unwrap().url;
    assert!(get("LinkedIn").ends_with("?keywords=C%2B%2B+%2F+R%26D&location=K%C3%B6ln"));
    assert!(get("Bundesagentur für Arbeit").ends_with("&wo=K%C3%B6ln"));
    assert!(get("Jobware").ends_with("--fuer-c%2B%2B-%2F-r%26d--in-k%C3%B6ln"));
    assert!(get("AMS").ends_with("jobs?query=C%2B%2B+%2F+R%26D&location=K%C3%B6ln"));
    assert!(get("Indeed").starts_with("https://de.indeed.com/jobs?q=C%2B%2B"));
    for portal in &links {
        let term = ["C%2B%2B", "c%2B%2B"]
            .iter()
            .any(|t| portal.url.contains(t));
        assert_eq!(portal.filled, term, "{}", portal.name);
    }
    let remote = portals("", "Remote");
    let get = |name: &str| &remote.iter().find(|p| p.name == name).unwrap().url;
    assert!(get("LinkedIn").ends_with("/search/?location=Remote&f_WT=2"));
    assert!(!get("jobs.ch").contains("Remote"));
}

#[test]
fn portal_links_match_checked_dach_examples() {
    let links = portals("Software Engineer", "Berlin");
    for (name, expected) in [
        (
            "StepStone",
            "https://www.stepstone.de/jobs/software-engineer/in-berlin",
        ),
        (
            "English Jobs",
            "https://www.englishjobs.de/search?q=Software+Engineer+in+Berlin",
        ),
        ("Startup Jobs", "https://startup.jobs/"),
        ("NoDesk", "https://nodesk.co/"),
        ("Glassdoor", "https://www.glassdoor.de/"),
        (
            "Jobware",
            "https://www.jobware.de/jobs--fuer-software-engineer--in-berlin",
        ),
        (
            "Randstad",
            "https://www.randstad.de/jobs/q-software-engineer/",
        ),
        ("meinestadt.de", "https://jobs.meinestadt.de/"),
        ("hokify", "https://hokify.at/"),
    ] {
        assert_eq!(links.iter().find(|p| p.name == name).unwrap().url, expected);
    }
}

#[test]
fn browser_directories_stay_grouped_and_never_receive_profile_fields() {
    let links = portals("Software Engineer", "Wien");
    let mut groups = HashSet::new();
    let mut urls = HashSet::new();
    let mut names = HashSet::new();
    for group in links.chunk_by(|a, b| a.group == b.group) {
        assert!(groups.insert(group[0].group));
    }
    assert_eq!(groups.len(), 7);
    for (link, blank) in links.iter().zip(portals("", "")) {
        assert!(
            urls.insert(&link.url) && names.insert(link.name),
            "{}",
            link.name
        );
        assert_eq!(link.name, blank.name);
        if !link.filled {
            assert_eq!(link.url, blank.url, "{}", link.name);
        }
    }
    let get = |name: &str| &links.iter().find(|p| p.name == name).unwrap().url;
    assert_eq!(
        get("StepStone AT"),
        "https://www.stepstone.at/jobs/software-engineer/in-wien"
    );
    assert_eq!(get("EURAXESS"), "https://euraxess.ec.europa.eu/jobs/search");
    assert_eq!(get("EU Remote Jobs"), "https://euremotejobs.com/");
    assert_eq!(get("Jobspresso"), "https://jobspresso.co/remote-work/");
    assert!(
        links
            .iter()
            .all(|link| link.url != "https://remote.com/jobs")
    );
    assert_eq!(
        get("Jobbörse Republik Österreich"),
        "https://www.jobboerse.gv.at/"
    );
    assert_eq!(
        get("Stellenportal Bund CH"),
        "https://jobs.admin.ch/?lang=de"
    );
}

#[test]
fn addresses_lead_to_their_board() {
    for (address, name, board) in [
        (
            "https://boards.greenhouse.io/acme/jobs/123?gh_src=x",
            "Greenhouse",
            "acme",
        ),
        ("job-boards.greenhouse.io/acme", "Greenhouse", "acme"),
        (
            "https://job-boards.eu.greenhouse.io/acme/jobs/1",
            "Greenhouse",
            "acme",
        ),
        (
            "https://boards.greenhouse.io/embed/job_board?for=acme&b=x",
            "Greenhouse",
            "acme",
        ),
        (
            "https://boards.eu.greenhouse.io/embed/job_board/js?for=acme",
            "Greenhouse",
            "acme",
        ),
        (
            "https://boards-api.greenhouse.io/v1/boards/acme/jobs",
            "Greenhouse",
            "acme",
        ),
        (
            " https://jobs.lever.co/acme/33538a2f/apply ",
            "Lever",
            "acme",
        ),
        ("https://jobs.eu.lever.co/acme", "Lever EU", "acme"),
        (
            "https://api.eu.lever.co/v0/postings/acme?mode=json",
            "Lever EU",
            "acme",
        ),
        (
            "https://jobs.ashbyhq.com/Acme/7458/application",
            "Ashby",
            "Acme",
        ),
        (
            "https://jobs.smartrecruiters.com/AcmeGroup/744-koch",
            "SmartRecruiters",
            "AcmeGroup",
        ),
        (
            "https://careers.smartrecruiters.com/AcmeGroup",
            "SmartRecruiters",
            "AcmeGroup",
        ),
        (
            "https://jobs.smartrecruiters.com/oneclick-ui/company/Acme/publication/1",
            "SmartRecruiters",
            "Acme",
        ),
        (
            "https://acme.jobs.personio.de/job/1?language=de",
            "Personio",
            "acme",
        ),
        ("ACME.jobs.personio.com", "Personio", "acme"),
        ("https://acme.recruitee.com/o/koch", "Recruitee", "acme"),
        (
            "https://apply.workable.com/acme/j/81B4/",
            "Workable",
            "acme",
        ),
        (
            "https://apply.workable.com/api/v1/widget/accounts/acme",
            "Workable",
            "acme",
        ),
        ("https://acme.workable.com/", "Workable", "acme"),
        ("https://career.teamtailor.com/jobs", "Teamtailor", "career"),
        (
            "https://acme.teamtailor.com/jobs/1-koch",
            "Teamtailor",
            "acme",
        ),
        (
            "https://acme.career.softgarden.de/jobs/1/Koch/",
            "softgarden",
            "acme",
        ),
        ("https://acme.softgarden.io/job/1", "softgarden", "acme"),
        (
            "https://acme.pinpointhq.com/de/postings/uuid",
            "Pinpoint",
            "acme",
        ),
        ("acme.pinpointhq.com/postings.json", "Pinpoint", "acme"),
    ] {
        assert_eq!(detect(address), Some(Source::new(name, board)), "{address}");
    }
    for address in [
        "",
        "acme",
        "https://example.org/acme",
        "https://jobs.lever.co/",
        "https://jobs.lever.co.example.org/acme",
        "https://evil-recruitee.com/acme",
        "https://www.teamtailor.com/de",
        "https://developers.pinpointhq.com/docs",
        "https://acme.pinpointhq.com.example.org/",
        "https://apply.workable.com/j/81B4",
        "https://boards.greenhouse.io/embed/job_app?token=1",
        "https://a.b.jobs.personio.de/",
        "https://jobs.ashbyhq.com/a%2Fb",
        "https://user@jobs.lever.co/acme",
    ] {
        assert_eq!(detect(address), None, "{address}");
    }
    assert!(BOARDS.iter().all(|name| hint(name).contains("ID")));
}

#[test]
fn board_check_names_an_example_and_doubts_empty_answers() {
    let batch = |body: &str| {
        let mut batch = Batch::default();
        let page = listings::read("SmartRecruiters", "acme", body, &mut batch).unwrap();
        batch.total = page.total;
        batch
    };
    let smart = Source::new("SmartRecruiters", "acme");
    let full = batch(
        r#"{"totalFound":4001,"content":[{"id":1,"name":"Koch","company":{"name":"Acme GmbH"}}]}"#,
    );
    let text = summary(&smart, &full).unwrap();
    assert!(
        text.contains("4001 Stellen") && text.contains("„Koch“ bei Acme GmbH"),
        "{text}"
    );
    let empty = batch(r#"{"totalFound":0,"content":[]}"#);
    assert!(summary(&smart, &empty).is_err());
    let text = summary(&Source::new("Lever", "acme"), &empty).unwrap();
    assert!(text.contains("ohne offene Stellen"));
    let text = |source: &str, code| refusal(policy(source).unwrap(), code);
    assert!(text("Recruitee", 401).contains("Token des Arbeitgebers"));
    assert!(text("Lever", 404).contains("Lever EU"));
    assert!(text("Ashby", 404).contains("Board-ID"));
    assert!(text("Jobicy", 503).contains("Später") && text("Jobicy", 503).contains("503"));
    assert!(text("SearXNG", 403).contains("search.formats"));
}

#[test]
fn pinpoint_keeps_individual_postings_and_public_fields() {
    assert_eq!(
        endpoint("Pinpoint", "acme").unwrap().as_str(),
        "https://acme.pinpointhq.com/postings.json?utm_medium=job_board&utm_source=Job-FAInder"
    );
    let data = r#"{"data":[
        {"id":"11","job":{"id":"a"},"title":"Koch","location":{"name":"Köln"},
        "url":"https://acme.pinpointhq.com/de/postings/11?utm_source=Job-FAInder",
        "description":"<p>Hotel</p>","key_responsibilities_header":"Aufgaben","key_responsibilities":"<div>Kochen</div>",
        "skills_knowledge_expertise":"Ausbildung","benefits":"<ul><li>Zuschuss</li></ul>",
        "employment_type":"full_time","employment_type_text":"Vollzeit","workplace_type":"onsite",
        "deadline_at":"2099-11-30T12:00:00+01:00","compensation_visible":true,"compensation":"3.000 EUR / Monat"},
        {"id":"12","job":{"id":"a"},"title":"Koch","location":{"name":"Bonn"},
        "url":"https://acme.pinpointhq.com/de/postings/12","workplace_type":"hybrid",
        "compensation_visible":false,"compensation":"Vertraulich"},
        {"id":"13","title":"Alt","deadline_at":"2020-01-01","url":"https://acme.pinpointhq.com/de/postings/13"}
    ]}"#;
    let batch = pages("Pinpoint", &idle(), |_| Ok(data.into())).unwrap();
    assert_eq!((batch.pages, batch.inactive, batch.jobs.len()), (1, 1, 2));
    let a = &batch.jobs[0];
    assert_eq!(a.id, "Pinpoint:acme:11");
    assert_eq!(a.location, "Köln");
    assert!(a.url.ends_with("?utm_source=Job-FAInder"));
    assert_eq!(a.description, "Hotel Aufgaben Kochen Ausbildung Zuschuss");
    assert_eq!(a.work_mode, Some(Mode::Onsite));
    assert_eq!(a.details.contract, "Vollzeit");
    assert_eq!(a.details.expires, "2099-11-30");
    assert_eq!(a.details.salary, "3.000 EUR / Monat");
    let b = &batch.jobs[1];
    assert_eq!(b.work_mode, Some(Mode::Hybrid));
    assert!(b.details.salary.is_empty());
    assert!(
        parse("Pinpoint", "acme", r#"{"data":[]}"#)
            .unwrap()
            .is_empty()
    );
    assert!(parse("Pinpoint", "acme", r#"{"error":403}"#).is_err());
}

#[test]
fn softgarden_feed_uses_schema_org() {
    let feed = |item: &str| {
        format!(
            r#"{{"@type":"DataFeed","dataFeedElement":[{{"@type":"DataFeedItem","dateModified":"2026-09-06T04:38:21.000Z","item":{item}}},{{"item":null}}]}}"#
        )
    };
    let body = feed(
        r#"{"@type":"JobPosting","title":"Architect (m/w/d)","datePosted":"2026-09-05T11:55:12.145+02:00","validThrough":"2099-09-05T11:55:12+02:00",
        "identifier":{"name":"DEMO","value":32701543},"description":"<p>IT</p>","hiringOrganization":{"name":"Demo GmbH"},"jobLocationType":"TELECOMMUTE",
        "url":"https://demo.career.softgarden.de/jobs/32701543/Architect/","employmentType":["PART_TIME","OTHER"],
        "jobLocation":{"address":{"addressRegion":"Berlin","addressCountry":"DE","addressLocality":"Berlin"}},
        "baseSalary":{"value":{"maxValue":85000,"minValue":65000,"unitText":"YEAR"},"currency":"EUR"}}"#,
    );
    let mut batch = Batch::default();
    listings::read("softgarden", "demo", &body, &mut batch).unwrap();
    assert_eq!((batch.loaded, batch.rejected, batch.jobs.len()), (2, 1, 1));
    let job = &batch.jobs[0];
    assert_eq!(job.id, "softgarden:demo:32701543");
    assert_eq!(
        (job.company.as_str(), job.location.as_str()),
        ("Demo GmbH", "Berlin, DE")
    );
    assert!(job.remote);
    let d = &job.details;
    assert_eq!(d.updated, "2026-09-06");
    assert_eq!(
        [&d.published, &d.expires, &d.contract, &d.salary],
        [
            "2026-09-05",
            "2099-09-05",
            "Teilzeit",
            "65000–85000 EUR / YEAR"
        ]
    );
    assert!(
        parse("softgarden", "demo", r#"{"dataFeedElement":[]}"#)
            .unwrap()
            .is_empty()
    );
    assert!(parse("softgarden", "demo", "{}").is_err());
    let partial = pages("softgarden", &idle(), |_| {
        Ok(r#"{"numberOfItems":2,"dataFeedElement":[]}"#.into())
    })
    .unwrap();
    assert!(!partial.complete());
    assert!(summary(&Source::new("softgarden", "acme"), &partial).is_err());
}

#[test]
fn sources_fill_change_date_level_and_address() {
    let recruitee = one(
        "Recruitee",
        r#"{"offers":[{"id":1,"title":"A","careers_url":"https://example.org/a","updated_at":"2026-12-24 12:48:00 UTC","experience_code":"senior_manager","mailbox_email":"job.1@acme.recruitee.com"}]}"#,
    );
    let smart = one(
        "SmartRecruiters",
        r#"{"content":[{"id":1,"name":"A","experienceLevel":{"id":"associate","label":"Associate"}}]}"#,
    );
    let himalayas = one(
        "Himalayas",
        r#"{"jobs":[{"guid":"g","title":"A","applicationLink":"https://himalayas.app/a","seniority":["Senior","Manager"]}]}"#,
    );
    let jobicy = one(
        "Jobicy",
        r#"{"jobs":[{"id":1,"url":"https://jobicy.com/1","jobTitle":"A","jobLevel":"Any"}]}"#,
    );
    let personio = one(
        "Personio",
        "<workzag-jobs><position><id>1</id><name>A</name><seniority>entry-level</seniority></position></workzag-jobs>",
    );
    assert_eq!(recruitee.details.updated, "2026-12-24");
    assert_eq!(recruitee.details.email, "job.1@acme.recruitee.com");
    let levels = [recruitee, smart, himalayas, jobicy, personio].map(|j| j.details.level);
    assert_eq!(
        levels,
        [
            "senior manager",
            "Associate",
            "Senior, Manager",
            "",
            "entry-level"
        ]
    );
    for (text, email) in [
        ("Bewerbung bitte an jobs@firma.de.", "jobs@firma.de"),
        ("Bewirb dich: a@firma.de oder b@firma.de", ""),
        ("Datenschutz: privacy@firma.de", ""),
        ("Bewerbungen nur online. Datenschutz: privacy@firma.de", ""),
        (
            "Bewerbung ausschließlich online. Kontakt: personal@firma.de",
            "",
        ),
        ("Keine Bewerbungen an jobs@firma.de", ""),
        ("Bewerbungen an jobs@firma.de sind nicht möglich.", ""),
        ("Fragen zur Bewerbung an service@firma.de", ""),
        ("Datenschutz: bewerbung-datenschutz@firma.de", ""),
        ("Kontakt: bewerbung@firma.de", ""),
        ("Apply online. Privacy notice: privacy@example.org", ""),
        ("Do not send your CV to staff@example.org.", ""),
        ("Bewerbung an a@firma.de. Lebenslauf an b@firma.de.", ""),
        ("Bewerbung an a@firma.de oder b@firma.de.", ""),
        (
            "Bewerbung an a@firma.de. Datenschutz: b@firma.de.",
            "a@firma.de",
        ),
        (
            "Bitte senden Sie Ihre Unterlagen per E-Mail an: jobs@example.org.",
            "jobs@example.org",
        ),
        ("Send your CV to hiring@example.org.", "hiring@example.org"),
        ("Bewirb dich: karriere@firma.de", "karriere@firma.de"),
    ] {
        let body = serde_json::json!({"jobs": [{"id": 1, "title": "A", "absolute_url": "https://example.org/1", "content": text}]});
        assert_eq!(
            one("Greenhouse", &body.to_string()).details.email,
            email,
            "{text}"
        );
    }
}

#[test]
fn a_false_remote_flag_does_not_overrule_the_text() {
    for (text, mode) in [
        ("Homeoffice möglich", Mode::Remote),
        ("Homeofficemöglichkeit", Mode::Remote),
        ("Homeofficeregelung", Mode::Remote),
        ("Mobilarbeit möglich", Mode::Remote),
        ("Arbeiten von zu Hause", Mode::Remote),
        ("", Mode::Unknown),
        ("2 Tage Homeoffice", Mode::Hybrid),
        ("Vollzeit", Mode::Onsite),
        ("Kein Homeoffice", Mode::Onsite),
    ] {
        let body = format!(
            r#"{{"offers":[{{"id":1,"title":"A","careers_url":"https://example.org/a","remote":false,"description":"{text}"}}]}}"#
        );
        assert_eq!(one("Recruitee", &body).work_mode, Some(mode), "{text}");
    }
}

#[test]
fn office_titles_do_not_override_the_personio_description() {
    for title in [
        "Mitarbeiter/in Office Management",
        "Assistent:in Office Manager",
        "Mitarbeiter*in Office",
    ] {
        for (text, expected) in [("Homeoffice möglich", Mode::Remote), ("", Mode::Unknown)] {
            let body = format!(
                "<workzag-jobs><position><id>1</id><name>{title}</name><office>Berlin</office><jobDescriptions><jobDescription><value>{text}</value></jobDescription></jobDescriptions></position></workzag-jobs>"
            );
            let mut job = one("Personio", &body);
            assert_eq!(job.mode(), expected, "{title} {text}");
            job.settle_mode();
            assert_eq!(job.mode(), expected, "{title} {text}");
        }
    }
}

#[test]
fn adjacent_benefits_cannot_negate_home_office() {
    for content in [
        "<ul><li>Homeoffice möglich</li><li>Teilzeit nicht möglich</li></ul>",
        "&lt;li&gt;Homeoffice möglich&lt;/li&gt;&lt;li&gt;Schichtarbeit nicht vorgesehen&lt;/li&gt;",
        "<p>Homeoffice möglich</p><p>Teilzeit nicht möglich</p>",
        "Homeoffice möglich<br>Teilzeit nicht möglich",
        "Homeoffice möglich\nTeilzeit nicht möglich",
    ] {
        let body = serde_json::json!({"jobs": [{"id": 1, "title": "Buchhaltung", "absolute_url": "https://example.org/1", "content": content}]});
        let job = one("Greenhouse", &body.to_string());
        assert!(
            job.description.starts_with("Homeoffice möglich\n"),
            "{content}"
        );
        assert_eq!(job.mode(), Mode::Remote, "{content}");
    }
}

#[test]
fn separate_provider_fields_cannot_negate_offered_home_office() {
    for source in ["Lever", "Lever EU", "Pinpoint"] {
        for (offer, restriction, expected) in [
            ("Homeoffice möglich", "Teilzeit nicht möglich", Mode::Remote),
            (
                "Homeoffice möglich",
                "Schichtarbeit nicht vorgesehen",
                Mode::Remote,
            ),
            (
                "Working from home",
                "Job sharing not available",
                Mode::Remote,
            ),
            ("Homeoffice nicht möglich", "Vollzeit", Mode::Onsite),
            ("Homeoffice möglich", "Kein Homeoffice", Mode::Unknown),
        ] {
            let body = if source == "Pinpoint" {
                serde_json::json!({"data":[{"id":"1","title":"Koch","url":"https://example.org/1",
                    "description":offer,"benefits":restriction}]})
            } else {
                serde_json::json!([{"id":"1","text":"Koch","hostedUrl":"https://example.org/1",
                    "descriptionPlain":offer,"additionalPlain":restriction}])
            };
            let mut job = one(source, &body.to_string());
            assert!(job.description.contains(offer) && job.description.contains(restriction));
            assert_eq!(job.mode(), expected, "{source} {offer} / {restriction}");
            job.settle_mode();
            assert_eq!(job.mode(), expected, "{source} {offer} / {restriction}");
            let mut workspace = crate::model::Workspace::default();
            workspace.profile.remote = true;
            assert_eq!(workspace.add(job, None).is_some(), expected != Mode::Onsite);
        }
    }
}

#[test]
fn unflagged_jobs_without_a_work_arrangement_stay_visible() {
    let mut w = crate::model::Workspace::default();
    w.profile.remote = true;
    for job in [
        one(
            "SmartRecruiters",
            r#"{"content":[{"id":11,"name":"Developer","location":{"city":"Paris","remote":false}}]}"#,
        ),
        one(
            "Ashby",
            r#"{"jobs":[{"id":"a","title":"Test","jobUrl":"https://example.org/a","isRemote":false,"descriptionPlain":"Verstärkung gesucht."}]}"#,
        ),
    ] {
        assert_eq!(job.mode(), Mode::Unknown);
        let key = w
            .add(job, None)
            .expect("Jobs without evidence stay visible");
        assert_eq!(w.entries[&key].job.mode(), Mode::Unknown);
    }
}

#[test]
fn web_guides_are_counted_separately_and_leave_vacancies_intact() {
    let response = serde_json::json!({"results": [
        {"title":"Pflegefachfrau – Wikipedia","url":"https://de.m.wikipedia.org/wiki/Pflegefachfrau"},
        {"title":"Pflege – BERUFENET","url":"https://web.arbeitsagentur.de/berufenet/?dkz=1"},
        {"title":"Pflegefachkraft: Aufgaben, Ausbildung, Gehalt + Bewerbung","url":"https://example.org/beruf"},
        {"title":"Aufgaben einer Pflegefachkraft: Was macht man in der Pflege?","url":"https://example.org/ratgeber"},
        {"title":"Pflegefachkraft (m/w/d)","content":"Aufgaben, Gehalt und Ausbildung","url":"https://web.arbeitsagentur.de/jobsuche/jobdetail/1"},
        {"title":"Ausbildung zur Pflegefachfrau","url":"https://beispielwikipedia.org/angebot"},
        {"title":"Pflegefachkraft (m/w/d) – Berufsbild und Aufgaben","url":"https://example.org/3"},
        {"title":"Stellenangebote Pflegefachkraft Köln","url":"https://example.org/suche"},
        {"title":"Pflegefachkraft Köln","url":"https://example.org/job/4"},
        {"title":"Berufsbild: Pflege","url":"file:///invalid"}
    ]}).to_string();
    let mut batch = Batch::default();
    let first = listings::read("SearXNG", "", &response, &mut batch).unwrap();
    assert!(first.next.is_some() && !first.repeated);
    assert_eq!((batch.loaded, batch.guides, batch.rejected), (10, 4, 1));
    assert_eq!(batch.directories, 1);
    assert_eq!(batch.jobs[3].url, "https://example.org/job/4");
    assert_eq!(batch.jobs.len(), 4);
    assert_eq!(batch.jobs[0].title, "Pflegefachkraft (m/w/d)");
    assert!(
        batch
            .report(4, 0, Duration::ZERO)
            .contains("4 Infoseiten ausgelassen")
    );
    let jobs = parse(
        "Ashby",
        "demo",
        r#"{"jobs":[{"id":"1","title":"Berufsbild Pflege","url":"https://example.org/1"}]}"#,
    )
    .unwrap();
    assert_eq!(jobs.len(), 1);
}

#[test]
fn web_guides_across_pages_and_titles_do_not_trigger_false_errors() {
    let response =
        r#"{"results":[{"title":"Pflege","url":"https://berufenet.arbeitsagentur.de/a"}]}"#;
    let first = pages("SearXNG", &idle(), |_| Ok(response.into())).unwrap();
    assert_eq!(
        (first.pages, first.loaded, first.guides, first.repeated),
        (2, 2, 1, 1)
    );
    assert!(first.jobs.is_empty() && first.complete());
    assert!(
        first
            .report(0, 0, Duration::ZERO)
            .contains("1 Infoseite ausgelassen")
    );
    let bases =
        ["Pflege", "Sanitäter"].map(|role| search_url("http://localhost", role, "").unwrap());
    let sum = searches(
        policy("SearXNG").unwrap(),
        "",
        &bases,
        Duration::ZERO,
        &idle(),
        |_| Ok(response.into()),
    )
    .unwrap();
    assert_eq!((sum.loaded, sum.guides, sum.jobs.len()), (2, 2, 0));
    assert!(sum.error.is_none());
}

fn snippet_search(query: &str, get: impl FnMut(&Url) -> Result<String>) -> Result<Batch> {
    let cx = Context {
        query,
        location: "Bonn",
        searx_url: "http://localhost",
        feeds: None,
        adzuna: None,
        cancel: &idle(),
    };
    web_searches(policy("SearXNG").unwrap(), &cx, Duration::ZERO, get)
}

#[test]
fn repeated_web_results_keep_the_matching_snippet_in_either_order() -> Result<()> {
    let matching = "Wir entwickeln in Python";
    let unrelated = "Unser Team wächst";
    for snippets in [[unrelated, matching], [matching, unrelated]] {
        let mut asked = 0;
        let batch = snippet_search("Rust, Python", |_| {
            let content = snippets[asked];
            asked += 1;
            Ok(serde_json::json!({"results":[
                {"title":"Developer in Bonn", "url":"https://example.org/job/123", "content":content},
                {"title":"Python Developer in Bonn", "url":"https://de.indeed.com/job/123", "content":matching},
            ]}).to_string())
        })?;
        assert_eq!(
            (asked, batch.loaded, batch.repeated, batch.directories),
            (2, 4, 1, 2)
        );
        assert_eq!(batch.jobs.len(), 1);
        assert_eq!(batch.jobs[0].description, matching);
        assert_eq!(batch.jobs[0].location, "Bonn");
        assert_eq!(batch.jobs[0].url, "https://example.org/job/123");
    }
    Ok(())
}

#[test]
fn a_repeated_result_on_the_same_page_keeps_only_the_matching_posting() -> Result<()> {
    let mut asked = 0;
    let batch = snippet_search("Python", |_| {
        asked += 1;
        if asked > 1 {
            return Ok(serde_json::json!({"results":[]}).to_string());
        }
        Ok(serde_json::json!({"results":[
            {"title":"Developer in Bonn", "url":"https://example.org/job/123", "content":"Unser Team wächst"},
            {"title":"Developer in Bonn", "url":"https://example.org/job/123", "content":"Python Entwicklung"},
            {"title":"Developer in Bonn", "url":"https://example.org/job/123", "content":"Noch Fragen?"}
        ]}).to_string())
    })?;
    assert_eq!(
        (asked, batch.jobs.len(), batch.loaded, batch.repeated),
        (2, 1, 3, 2)
    );
    assert_eq!(batch.jobs[0].description, "Python Entwicklung");
    Ok(())
}

#[test]
fn cancelling_with_repeated_web_hints_preserves_the_page_already_read() -> Result<()> {
    let cancel = idle();
    let cx = Context {
        query: "Koch, Python",
        location: "Bonn",
        searx_url: "http://localhost",
        feeds: None,
        adzuna: None,
        cancel: &cancel,
    };
    let mut asked = 0;
    let batch = web_searches(policy("SearXNG").unwrap(), &cx, Duration::ZERO, |_| {
        asked += 1;
        cancel.store(true, Ordering::Relaxed);
        Ok(serde_json::json!({"results":[
            {"title":"Koch in Bonn", "url":"https://example.org/job/12", "content":"Unser Team wächst"},
            {"title":"Koch in Bonn", "url":"https://example.org/job/12", "content":"Heute bewerben"}
        ]}).to_string())
    })?;
    assert_eq!(
        (asked, batch.jobs.len(), batch.loaded, batch.repeated),
        (1, 1, 2, 1)
    );
    assert!(
        batch
            .error
            .as_deref()
            .is_some_and(|s| s.contains("Abgebrochen"))
    );
    assert_eq!(batch.jobs[0].title, "Koch in Bonn");
    Ok(())
}

#[test]
fn repeated_web_results_never_assemble_a_role_from_two_snippets() -> Result<()> {
    let mut snippets = ["Erfahrung mit Rust", "Gesucht wird ein Developer"].into_iter();
    let roles = crate::model::Profile {
        targeted: true,
        query: "Rust Developer, Python".into(),
        ..Default::default()
    };
    let batch = snippet_search(&roles.query, |_| {
        let content = snippets.next().unwrap();
        Ok(serde_json::json!({"results":[
            {"title":"IT-Fachkraft in Bonn", "url":"https://example.org/job/123", "content":content}
        ]})
        .to_string())
    })?;
    assert_eq!((batch.jobs.len(), batch.loaded, batch.repeated), (1, 2, 1));
    assert!(roles.judge(&batch.jobs[0]).is_err());
    Ok(())
}

#[test]
fn every_title_is_searched_once() {
    let rule = policy("SearXNG").unwrap();
    let bases: Vec<_> = ["Koch", "Bäcker", "Kellner"]
        .iter()
        .map(|title| search_url("http://localhost", title, "Bonn").unwrap())
        .collect();
    let mut asked = 0;
    let batch = searches(rule, "", &bases, Duration::ZERO, &idle(), |_| {
        asked += 1;
        ensure!(asked != 2, "HTTP 500");
        Ok(sample("SearXNG", asked, 2, true))
    })
    .unwrap();
    // Results 1, 2 and 3, 4: nothing repeated.
    assert_eq!((asked, batch.jobs.len()), (3, 4));
    assert_eq!(batch.error.as_deref(), Some("Titel 2: HTTP 500"));
    let batch = searches(rule, "", &bases, Duration::ZERO, &idle(), |_| {
        Ok(sample("SearXNG", 1, 2, true))
    })
    .unwrap();
    assert_eq!((batch.jobs.len(), batch.repeated, batch.loaded), (2, 4, 6));
    let mut asked = 0;
    let one = searches(rule, "", &bases[..1], Duration::ZERO, &idle(), |_| {
        asked += 1;
        Ok(sample("SearXNG", asked * 2, 2, true))
    });
    assert_eq!((asked, one.unwrap().jobs.len()), (3, 6));
    assert!(searches(rule, "", &bases, Duration::ZERO, &idle(), |_| bail!("aus")).is_err());
}

#[test]
fn missing_employers_stay_unknown_in_imported_and_fresh_postings() {
    let feed = one(
        "Arbeitnow",
        r#"{"data":[{"slug":"1","title":"Koch","url":"https://example.org/1"}]}"#,
    );
    let web = one(
        "SearXNG",
        r#"{"results":[{"title":"Koch","url":"https://www.example.org/2"}]}"#,
    );
    let ad = parse("Adzuna", "de", r#"{"count":1,"results":[{"id":"3","title":"Koch","redirect_url":"https://www.adzuna.de/land/ad/3"}]}"#).unwrap().remove(0);
    for mut job in [feed, web, ad] {
        let board = Source::new(
            &job.source,
            if job.source == "Arbeitnow" {
                "latest"
            } else {
                ""
            },
        );
        for source in [None, Some(board.clone())] {
            let e = crate::model::Entry {
                job: job.clone(),
                board: source,
                ..Default::default()
            };
            assert_eq!(e.employer(), None, "{}", job.source);
            assert_eq!(e.employer_label(), "Arbeitgeber nicht angegeben");
            assert!(e.job.with_employer(e.board.as_ref()).company.is_empty());
        }
        job.company = "Firma Nord AG".into();
        assert_eq!(job.employer_name(None), Some("Firma Nord AG"));
    }
}

#[test]
fn access_denials_stop_titles_and_preserve_earlier_jobs() -> Result<()> {
    let rule = policy("Adzuna").unwrap();
    let key = adzuna::Key::new("testid", "geheim34")?;
    let bases = ["A", "B", "C"].map(|role| adzuna::url("de", &key, role, "").unwrap());
    for code in [401, 403, 407, 429, 451] {
        let mut asked = 0;
        let batch = searches(rule, "de", &bases, Duration::ZERO, &idle(), |_| {
            asked += 1;
            if asked > 1 {
                check_status(rule, code, false)?;
            }
            Ok(r#"{"results":[{"id":"7","title":"Test","redirect_url":"https://example.invalid/7"}]}"#.into())
        })?;
        assert_eq!((asked, batch.jobs.len()), (2, 1));
        assert!(batch.stopped && !batch.complete());
        let report = batch.report(1, 0, Duration::ZERO);
        assert!(
            report.contains("Titel 2") && report.contains(&refusal(rule, code)),
            "{report}"
        );
        assert!(!report.contains("geheim34") && !report.contains("testid"));

        let mut asked = 0;
        let err = searches(rule, "de", &bases, Duration::ZERO, &idle(), |_| {
            asked += 1;
            check_status(rule, if asked == 1 { 500 } else { code }, false)?;
            unreachable!()
        })
        .unwrap_err();
        assert_eq!(asked, 2);
        assert!(err.is::<SourceStop>());
        assert!(err.to_string().contains(&refusal(rule, code)));
    }
    Ok(())
}

#[test]
fn local_limit_and_web_refusal_stop_followup_requests() -> Result<()> {
    let rule = policy("SearXNG").unwrap();
    let bases =
        ["Test", "Test2", "Test3"].map(|role| search_url("http://localhost", role, "").unwrap());
    let mut asked = 0;
    let err = searches(rule, "", &bases, Duration::ZERO, &idle(), |_| {
        asked += 1;
        check_status(rule, 403, false)?;
        unreachable!()
    })
    .unwrap_err();
    assert_eq!(asked, 1);
    assert!(err.to_string().contains("search.formats"));
    let mut asked = 0;
    let batch = searches(rule, "", &bases[..1], Duration::ZERO, &idle(), |_| {
        asked += 1;
        check_status(rule, if asked == 1 { 200 } else { 429 }, false)?;
        Ok(sample("SearXNG", 1, 1, true))
    })?;
    assert_eq!((asked, batch.jobs.len()), (2, 1));
    let report = batch.report(1, 0, Duration::ZERO);
    assert!(
        report.contains("Seite 2") && report.contains("HTTP 429"),
        "{report}"
    );

    let mut asked = 0;
    let err = searches(
        policy("Adzuna").unwrap(),
        "de",
        &bases,
        Duration::ZERO,
        &idle(),
        |_| {
            asked += 1;
            Err(anyhow!(SourceStop("Tagesgrenze erreicht.".into())))
        },
    )
    .unwrap_err();
    assert_eq!(asked, 1);
    assert!(err.to_string().contains("Tagesgrenze"));
    assert!(
        !check_status(rule, 503, false)
            .unwrap_err()
            .is::<SourceStop>()
    );
    assert!(
        check_status(rule, 503, true)
            .unwrap_err()
            .is::<SourceStop>()
    );
    Ok(())
}

#[test]
fn numeric_quota_errors_suspend_the_entire_query_without_disclosing_the_body() -> Result<()> {
    let rule = policy("Adzuna").unwrap();
    let bases = ["Test", "Test2"].map(|role| search_url("http://localhost", role, "").unwrap());
    for body in [
        r#"{"error_code":429, "message":"privat"}"#,
        r#"{"error":{"code":403,"message":"privat"},"results":[]}"#,
        r#"{"error":401,"message":"privat"}"#,
    ] {
        let mut asked = 0;
        let err = searches(rule, "de", &bases, Duration::ZERO, &idle(), |_| {
            asked += 1;
            Ok(body.into())
        })
        .unwrap_err();
        assert_eq!(asked, 1);
        assert!(err.is::<SourceStop>());
        assert!(!format!("{err:?}").contains("privat"));
    }
    Ok(())
}

#[test]
fn explicit_json_refusals_do_not_trigger_more_titles_or_pages() -> Result<()> {
    let rule = policy("SearXNG").unwrap();
    let bases = ["Test", "Test2"].map(|role| search_url("http://localhost", role, "").unwrap());
    for n in 1..=2 {
        let mut asked = 0;
        let batch = searches(rule, "", &bases[..n], Duration::ZERO, &idle(), |_| {
            asked += 1;
            Ok(r#"{"results":[{"title":"Test","url":"https://example.invalid/job"}],"unresponsive_engines":[["demo","too many requests"]]}"#.into())
        })?;
        assert_eq!((asked, batch.jobs.len()), (1, 1));
        assert!(batch.stopped && !batch.complete());
        assert!(
            batch
                .report(1, 0, Duration::ZERO)
                .contains("Zu viele Anfragen")
        );
    }

    for (field, code) in [("AUTHENTICATION_ERROR", 401), ("RATE_LIMIT_EXCEEDED", 429)] {
        let mut asked = 0;
        let err = searches(
            policy("Adzuna").unwrap(),
            "de",
            &bases,
            Duration::ZERO,
            &idle(),
            |_| {
                asked += 1;
                Ok(serde_json::json!({"error_code":field, "error":"geheim34"}).to_string())
            },
        )
        .unwrap_err();
        assert_eq!(asked, 1);
        assert!(err.is::<SourceStop>());
        assert!(!format!("{err:?}").contains("geheim34"));
        let reason = if code == 401 {
            "Zugangsdaten"
        } else {
            "Zu viele Anfragen"
        };
        assert!(err.to_string().contains(reason));
    }
    Ok(())
}

#[test]
fn adzuna_marks_estimates_and_never_shows_the_key() {
    let body = r#"{"count":120,"results":[
        {"id":"1","title":"<strong>Koch</strong>","description":"Ausschnitt …","created":"2026-12-20T18:07:39Z","redirect_url":"http://www.adzuna.de/land/ad/1?se=x","salary_min":31000.4,"salary_max":35000,"salary_is_predicted":"1","contract_time":"full_time","contract_type":"permanent","location":{"display_name":"Köln, Nordrhein-Westfalen"},"company":{"display_name":"Firma GmbH"}},
        {"id":2,"title":"Koch","redirect_url":"https://www.adzuna.de/land/ad/2","salary_min":40000,"salary_max":40000,"salary_is_predicted":0}]}"#;
    let jobs = parse("Adzuna", "de", body).unwrap();
    assert_eq!(
        (
            jobs[0].title.as_str(),
            jobs[0].company.as_str(),
            jobs[0].url.as_str()
        ),
        ("Koch", "Firma GmbH", "https://www.adzuna.de/land/ad/1?se=x")
    );
    let d = &jobs[0].details;
    assert_eq!(
        [&d.published, &d.contract, &d.salary],
        [
            "2026-12-20",
            "Vollzeit, Unbefristet",
            "geschätzt von Adzuna Jobsworth: 31000–35000 EUR / Jahr"
        ]
    );
    assert!(crate::model::salary::Salary::parse(&d.salary).is_some());
    assert_eq!(jobs[1].details.salary, "40000 EUR / Jahr");
    assert_eq!(jobs[1].company, "Siehe Anzeige");

    let key = adzuna::Key::new("ab12", "geheim34").unwrap();
    let url = adzuna::url("de", &key, "Koch", "Bonn").unwrap();
    let rule = policy("Adzuna").unwrap();
    assert!(rule.permits(&url));
    let missing = fetch("Adzuna", "de", &context(&idle())).unwrap_err();
    assert!(missing.to_string().contains("Zugangsdaten"));
    // The request fails before anything is sent.
    let cancel = AtomicBool::new(true);
    let cx = Context {
        query: "Koch",
        adzuna: Some(&key),
        ..context(&cancel)
    };
    let err = format!("{:?}", fetch("Adzuna", "de", &cx).unwrap_err());
    assert!(!err.contains("geheim34") && !refusal(rule, 401).contains("geheim34"));
}

/// Shortened copies of live or documented responses, checked on 24.12.2026.
#[test]
fn stored_examples_fill_metadata() {
    // source, body, published, expires, contract, language, salary, company
    let cases = [
        (
            "Greenhouse",
            r#"{"jobs":[{"id":1,"title":"A","absolute_url":"https://example.org/1","company_name":"Contentful","updated_at":"2026-12-14T06:10:22-05:00","first_published":"2026-10-27T12:08:27-04:00","language":"en","application_deadline":"2099-01-31T23:59:00-05:00"}],"meta":{"total":1}}"#,
            ["2026-10-27", "2099-01-31", "", "en", "", "Contentful"],
        ),
        (
            "Lever",
            r#"[{"id":"a","text":"A","hostedUrl":"https://jobs.lever.co/acme/a","createdAt":1788199939703,"categories":{"commitment":"Regular Full Time (Salary)"},"salaryRange":{"min":85000,"max":175000,"currency":"USD","interval":"per-year-salary"}}]"#,
            [
                "2026-08-31",
                "",
                "Regular Full Time (Salary)",
                "",
                "85000–175000 USD / per-year-salary",
                "acme",
            ],
        ),
        (
            "SmartRecruiters",
            r#"{"offset":0,"limit":100,"totalFound":1,"content":[{"id":"7440","name":"A","company":{"identifier":"BoschGroup","name":"Bosch Group"},"releasedDate":"2026-12-24T13:40:10.843Z","typeOfEmployment":{"id":"permanent","label":"Full-time"},"language":{"code":"de","label":"German"}}]}"#,
            ["2026-12-24", "", "Full-time", "de", "", "Bosch Group"],
        ),
        (
            "Recruitee",
            r#"{"offers":[{"id":1,"title":"A","careers_url":"https://jobs.example.org/o/a","company_name":"Channable","published_at":"2026-12-24 12:38:44 UTC","created_at":"2026-12-21 15:14:46 UTC","close_at":"2099-02-01 00:00:00 UTC","employment_type_code":"fulltime_permanent","salary":{"max":"120000","min":"100000","period":"year","currency":"EUR"},"requirements":"<p>Rust</p>"}]}"#,
            [
                "2026-12-24",
                "2099-02-01",
                "fulltime_permanent",
                "",
                "100000–120000 EUR / year",
                "Channable",
            ],
        ),
        (
            "Workable",
            r#"{"name":"Hugging Face","jobs":[{"shortcode":"81B","title":"A","shortlink":"https://apply.workable.com/j/81B","employment_type":"Full-time","published_on":"2026-05-29","created_at":"2026-05-20"}]}"#,
            ["2026-05-29", "", "Full-time", "", "", "Hugging Face"],
        ),
        (
            "Teamtailor",
            r#"<rss><channel><title>Teamtailor</title><item><title>A</title><pubDate>Fri, 18 Dec 2026 10:07:01 +0100</pubDate><link>https://career.teamtailor.com/jobs/1</link><guid>g</guid></item></channel></rss>"#,
            ["2026-12-18", "", "", "", "", "Teamtailor"],
        ),
        (
            "Arbeitnow",
            r#"{"data":[{"slug":"a","company_name":"Resonance","title":"A","url":"https://www.arbeitnow.com/jobs/a","job_types":["Full Time","berufserfahren"],"created_at":1798126814}],"links":{"next":null}}"#,
            [
                "2026-12-24",
                "",
                "Full Time, berufserfahren",
                "",
                "",
                "Resonance",
            ],
        ),
        (
            "Jobicy",
            r#"{"jobs":[{"id":1,"url":"https://jobicy.com/jobs/1","jobTitle":"A","companyName":"Golden Hippo","jobType":["Internship"],"pubDate":"2026-12-24T16:11:25+00:00","expiryDate":"2099-01-23T23:59:59+00:00","salaryMin":18,"salaryMax":20,"salaryCurrency":"USD","salaryPeriod":"hourly"}],"nextCursor":null}"#,
            [
                "2026-12-24",
                "2099-01-23",
                "Internship",
                "",
                "18–20 USD / hourly",
                "Golden Hippo",
            ],
        ),
        (
            "Remote OK",
            r#"[{"legal":"Notice"},{"id":"1","position":"A","company":"NielsenIQ","date":"2026-12-23T19:40:21+00:00","url":"https://remoteOK.com/remote-jobs/1","salary_min":58100,"salary_max":74100}]"#,
            [
                "2026-12-23",
                "",
                "",
                "",
                "58100–74100 Währung offen / Zeitraum offen",
                "NielsenIQ",
            ],
        ),
        (
            "Remotive",
            r#"{"total-job-count":1,"jobs":[{"id":1,"url":"https://remotive.com/remote-jobs/1","title":"A","company_name":"Lemon.io","job_type":"contract","publication_date":"2026-12-18T17:17:18","salary":"$14 - $20/hour"}]}"#,
            [
                "2026-12-18",
                "",
                "contract",
                "",
                "$14 - $20/hour",
                "Lemon.io",
            ],
        ),
        (
            "We Work Remotely",
            r#"<rss><channel><title>WWR</title><item><title>Lemon.io: A</title><type>Full-Time</type><pubDate>Tue, 22 Dec 2026 18:58:07 +0000</pubDate><expires_at>Wed, 21 Jan 2099 18:58:07 +0000</expires_at><guid>g</guid><link>https://weworkremotely.com/remote-jobs/a</link></item></channel></rss>"#,
            ["2026-12-22", "2099-01-21", "Full-Time", "", "", "Lemon.io"],
        ),
        (
            "Himalayas",
            r#"{"totalCount":1,"jobs":[{"guid":"g","title":"A","companyName":"Points North","employmentType":"Full Time","minSalary":922.5,"maxSalary":1230,"salaryPeriod":"monthly","currency":"PEN","pubDate":1798139131,"expiryDate":4000000000,"applicationLink":"https://himalayas.app/companies/a/jobs/a"}]}"#,
            [
                "2026-12-24",
                "2096-10-02",
                "Full Time",
                "",
                "922.5–1230 PEN / monthly",
                "Points North",
            ],
        ),
        (
            "SearXNG",
            r#"{"results":[{"title":"A","url":"https://example.org/1","publishedDate":"2026-12-01T00:00:00"}]}"#,
            ["2026-12-01", "", "", "", "", "example.org"],
        ),
    ];
    for (source, body, expected) in cases {
        let job = one(source, body);
        let d = job.details;
        assert_eq!(
            [
                &d.published,
                &d.expires,
                &d.contract,
                &d.language,
                &d.salary,
                &job.company
            ],
            expected.each_ref(),
            "{source}"
        );
    }
}

#[test]
fn empty_salary_markers_do_not_hide_provider_values_or_text_pay() {
    let remotive = |marker: &str, description: &str| {
        let body = serde_json::json!({"jobs": [{
            "id": 7, "title": "Koch", "company_name": "Beispiel GmbH",
            "url": "https://remotive.com/remote-jobs/7",
            "salary": marker, "description": description
        }]});
        one("Remotive", &body.to_string())
    };
    for marker in ["0", "0.00", "<p>0,00 €</p>", "0–0 EUR / yr", "N/A", "—"] {
        let empty = remotive(marker, "");
        assert!(empty.details.salary.is_empty(), "{marker}");
        assert!(!empty.overview().contains("Vergütung laut Quelle"));
        let job = remotive(marker, "Gehalt: 45.000 € pro Jahr.");
        assert!(
            job.overview()
                .contains("Aus Text erkannt: Vergütung: 45.000 € pro Jahr"),
            "{marker}"
        );
    }
    let job = one(
        "Lever",
        r#"[{"id":"a","text":"Koch","hostedUrl":"https://jobs.lever.co/acme/a",
            "salary":"0","salaryRangePlain":"-",
            "salaryRange":{"min":43000,"max":51000,"currency":"EUR","interval":"year"}}]"#,
    );
    assert_eq!(job.details.salary, "43000–51000 EUR / year");
    let job = one(
        "Ashby",
        r#"{"jobs":[{"id":"b","title":"Koch","jobUrl":"https://example.org/b",
            "compensation":{"compensationTierSummary":"0","scrapeableCompensationSalarySummary":"€20 / hour"}}]}"#,
    );
    assert_eq!(job.details.salary, "€20 / hour");
    for original in ["Nach Vereinbarung", "Unbezahlt", "0–20 EUR / hour"] {
        assert_eq!(remotive(original, "").details.salary, original);
    }
}

#[test]
fn missing_metadata_stays_empty() {
    let ok = one(
        "Remote OK",
        r#"[{"id":"1","position":"A","company":"B","url":"https://remoteok.com/1","salary_min":0,"salary_max":0,"epoch":0,"date":""}]"#,
    );
    let himalayas = one(
        "Himalayas",
        r#"{"jobs":[{"guid":"g","title":"A","applicationLink":"https://himalayas.app/a","minSalary":null,"maxSalary":null,"salaryPeriod":"annual","currency":null,"pubDate":0,"expiryDate":null}]}"#,
    );
    let recruitee = one(
        "Recruitee",
        r#"{"offers":[{"id":1,"title":"A","careers_url":"https://example.org/a","close_at":null,"salary":{"max":null,"min":null,"period":null,"currency":null}}]}"#,
    );
    for job in [ok, himalayas, recruitee] {
        assert!(job.details.summary().is_empty(), "{:?}", job.details);
    }
    let half = one(
        "Jobicy",
        r#"{"jobs":[{"id":1,"url":"https://jobicy.com/1","jobTitle":"A","salaryMin":0,"salaryMax":50,"salaryCurrency":"EUR","salaryPeriod":"hourly"}]}"#,
    );
    assert_eq!(half.details.salary, "bis 50 EUR / hourly");
}

#[test]
fn deadline_day_is_open_and_further_sites_count() {
    let today = chrono::Local::now().date_naive();
    let body = format!(
        r#"{{"jobs":[{{"id":1,"title":"Heute","jobUrl":"https://example.org/1","expiryDate":"{today}","location":"Remote","secondaryLocations":[{{"location":"Berlin"}},{{"location":"Remote"}}]}},
        {{"id":2,"title":"Gestern","jobUrl":"https://example.org/2","application_deadline":"{}"}},
        {{"id":3,"title":"Unklar","jobUrl":"https://example.org/3","expiryDate":"auf Anfrage"}}]}}"#,
        today.pred_opt().unwrap()
    );
    let jobs = parse("Ashby", "acme", &body).unwrap();
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[0].location, "Remote; Berlin");
    assert!(jobs[1].details.expires.is_empty());
}

#[test]
fn additional_sites_are_searchable_without_a_primary_location() {
    let lever = r#"[{"id":"a","text":"Koch","hostedUrl":"https://example.org/a",
        "categories":{"location":" ","allLocations":["Bonn"," Berlin ","Bonn",""]}}]"#;
    let ashby = r#"{"jobs":[{"id":"b","title":"Koch","jobUrl":"https://example.org/b",
        "secondaryLocations":[{"location":"Bonn"},{"location":"Berlin"},{"location":"Bonn"}]}]}"#;
    let region = crate::model::geo::Region::new("Berlin", 0).unwrap();
    for job in [
        one("Lever", lever),
        one("Lever EU", lever),
        one("Ashby", ashby),
    ] {
        assert_eq!(job.location, "Bonn; Berlin");
        assert_eq!(region.fit(&job.location).inside, Some(true));
    }
}

#[test]
fn schema_postal_codes_survive_with_and_without_a_city() {
    let region = crate::model::geo::Region::new("Köln", 25).unwrap();
    for (address, expected, nearby) in [
        (
            serde_json::json!({"postalCode":"50667","addressCountry":"DE"}),
            "50667, DE",
            true,
        ),
        (
            serde_json::json!({"postalCode":50667,"addressLocality":"Köln","addressCountry":{"name":"DE"}}),
            "50667 Köln, DE",
            true,
        ),
        (
            serde_json::json!({"postalCode":"50667","addressLocality":"50667 Köln"}),
            "50667 Köln",
            true,
        ),
        (
            serde_json::json!({"postalCode":"01067","addressLocality":"Dresden"}),
            "01067 Dresden",
            false,
        ),
    ] {
        let data = serde_json::json!({"@type":"JobPosting","title":"Koch",
            "url":"https://example.org/a","jobLocation":{"address":address}});
        let row = posting::rows(&data).pop().unwrap();
        let job = listings::posting("Manuell", "", "Firma", &row).unwrap();
        assert_eq!(job.location, expected);
        assert_eq!(region.fit(&job.location).inside, Some(nearby));
    }
}

#[test]
fn every_source_has_a_rule_and_external_portals_are_never_fetched() {
    let names: HashSet<_> = POLICIES.iter().map(|p| p.name).collect();
    assert_eq!(names.len(), POLICIES.len());
    assert_eq!(
        names.len(),
        2 + BOARDS.len() + FEEDS.len() + portals("", "").len()
    );
    for rule in POLICIES {
        assert!(
            rule.rule.starts_with("https://") && !rule.checked.is_empty(),
            "{}",
            rule.name
        );
    }
    for source in BOARDS.iter().chain(FEEDS) {
        let rule = policy(source).unwrap();
        assert!(rule.permits(&endpoint(source, "acme").unwrap()), "{source}");
        assert!(rule.rule.starts_with("https://") && !rule.checked.is_empty());
        assert_eq!(rule.pages > 1, !rule.param.is_empty());
        assert_eq!(rule.ttl() > Duration::ZERO, FEEDS.contains(source));
        for url in [
            "https://www.linkedin.com/jobs/1",
            "https://api.lever.co.example.org/",
            "https://evil-jobicy.com/",
            "http://jobicy.com/api/jobs",
            "https://jobicy.com:8443/api/jobs",
        ] {
            assert!(!rule.permits(&Url::parse(url).unwrap()), "{source} {url}");
        }
    }
    let cancel = idle();
    for portals::Portal { name, url, .. } in portals("Rust", "Berlin") {
        let rule = policy(name).unwrap();
        let host = Url::parse(&url).unwrap().host_str().unwrap().to_owned();
        assert_eq!(policy::portal(&host).unwrap().name, name);
        assert_eq!(policy::portal(&format!("{host}.")).unwrap().name, name);
        assert_eq!(rule.access, Access::External);
        assert_eq!(rule.rule.is_empty(), rule.checked.is_empty());
        assert!(
            rule.rule.starts_with("https://") && !rule.checked.is_empty(),
            "{name}"
        );
        assert!(!rule.permits(&Url::parse(&url).unwrap()));
        let err = fetch(name, "", &context(&cancel)).unwrap_err().to_string();
        assert!(err.contains("nur extern"), "{err}");
    }
    let greenhouse = policy("Greenhouse").unwrap();
    let hit = Url::parse("https://www.indeed.com/viewjob?jk=1").unwrap();
    assert!(download(greenhouse, &hit, &cancel).is_err());
}

fn context(cancel: &AtomicBool) -> Context<'_> {
    Context {
        query: "",
        location: "",
        searx_url: "",
        feeds: None,
        adzuna: None,
        cancel,
    }
}

/// One neutral search. Read credentials only from a pipe, never from the app's keyring.
#[test]
#[ignore = "one API request with explicit opt-in, see docs/lokale-abnahme.md"]
fn local_adzuna_acceptance() -> Result<()> {
    use std::io::{IsTerminal, Read};

    ensure!(
        std::env::var("JOBFINDER_TEST_ADZUNA").as_deref() == Ok("1"),
        "Adzuna-Test nicht freigegeben."
    );
    let input = std::io::stdin();
    ensure!(
        !input.is_terminal(),
        "Nur verdeckte Eingabe über eine Pipe."
    );
    let mut credentials = String::new();
    input
        .take(256)
        .read_to_string(&mut credentials)
        .map_err(|_| anyhow!("Eingabe nicht lesbar."))?;
    let mut lines = credentials.lines();
    let key = adzuna::Key::new(
        lines.next().unwrap_or_default(),
        lines.next().unwrap_or_default(),
    )?;
    ensure!(lines.next().is_none(), "Genau zwei Eingabezeilen erwartet.");
    drop(credentials);

    // Share the application's request budget across runs without opening the database.
    let dirs = directories::ProjectDirs::from("dev", "JobFAInder", "JobFAInder")
        .ok_or_else(|| anyhow!("Kein lokales Datenverzeichnis."))?;
    let dir = dirs.data_local_dir();
    crate::private_files::create_dir_all(dir)
        .map_err(|_| anyhow!("Datenverzeichnis nicht verfügbar."))?;
    let lock = crate::private_files::writable()
        .create(true)
        .truncate(false)
        .read(true)
        .open(dir.join("workspace.lock"))
        .map_err(|_| anyhow!("Arbeitsbereich nicht verfügbar."))?;
    fs2::FileExt::try_lock_exclusive(&lock)
        .map_err(|_| anyhow!("JobFINDER vor der Prüfung schließen."))?;
    let feeds = dir.join("feeds");
    let cancel = idle();
    let cx = Context {
        query: "Software",
        feeds: Some(&feeds),
        adzuna: Some(&key),
        ..context(&cancel)
    };
    let batch = fetch("Adzuna", "de", &cx).map_err(|_| {
        anyhow!("Adzuna-Abruf fehlgeschlagen. Zugang, Limit und Verbindung prüfen.")
    })?;
    ensure!(
        batch.pages == 1 && batch.error.is_none() && (1..=50).contains(&batch.jobs.len()),
        "Keine verwendbare vollständige Adzuna-Antwort."
    );
    ensure!(
        batch.jobs.iter().all(|job| {
            job.source == "Adzuna"
                && job.excerpt()
                && !job.title.is_empty()
                && !job.company.is_empty()
                && job.url.starts_with("https://")
                && crate::model::web_url(&job.url).is_some()
        }),
        "Ungültige Stellenangaben in der Adzuna-Antwort."
    );
    Ok(())
}

/// Response with `count` jobs starting at `first`; `more` announces a further page.
fn sample(source: &str, first: usize, count: usize, more: bool) -> String {
    let rows: Vec<_> = (first..first + count)
        .map(|n| {
            let url = format!("https://example.org/{n}");
            match source {
                "Nomado24" => serde_json::json!({"slug": n.to_string(), "title": "Test", "url": format!("https://nomado24.de/jobs/{n}")}),
                "Remote Backend Jobs" => serde_json::json!({"id": n.to_string(), "title": "Test"}),
                _ => serde_json::json!({"id": n, "guid": n.to_string(), "title": "Test", "name": "Test", "url": url, "applicationLink": url}),
            }
        })
        .collect();
    match source {
        "Nomado24" => serde_json::json!({"data": rows}),
        "Remote Backend Jobs" => serde_json::Value::Array(rows),
        "SmartRecruiters" => {
            let total = first + count + usize::from(more);
            serde_json::json!({"totalFound": total.to_string(), "content": rows})
        }
        "Arbeitnow" => {
            let next = more.then_some("https://www.linkedin.com/jobs");
            serde_json::json!({"data": rows, "links": {"next": next}})
        }
        "SearXNG" => serde_json::json!({"results": rows}),
        "Teamtailor" => {
            let items: String = (first..first + count)
                .map(|n| format!("<item><title>T</title><guid>{n}</guid><link>https://example.org/{n}</link></item>"))
                .collect();
            return format!("<rss><channel><title>T</title>{items}</channel></rss>");
        }
        _ => {
            let next = more.then(|| format!("c&{}", first + count));
            serde_json::json!({"jobs": rows, "nextCursor": next, "totalCount": 500})
        }
    }
    .to_string()
}

fn base(source: &str) -> Url {
    if source == "SearXNG" {
        search_url("http://localhost", "Rust", "").unwrap()
    } else {
        endpoint(source, "acme").unwrap()
    }
}

pub(crate) fn pages(
    source: &str,
    cancel: &AtomicBool,
    get: impl FnMut(&Url) -> Result<String>,
) -> Result<Batch> {
    let rule = policy(source).unwrap();
    collect(rule, "acme", &base(source), Duration::ZERO, cancel, get)
}

#[test]
fn absent_or_changing_totals_never_prove_a_smartrecruiters_job_is_gone() -> Result<()> {
    let source = Source::new("SmartRecruiters", "acme");
    for initial in [false, true] {
        for total in [
            "",
            r#""totalFound":null,"#,
            r#""totalFound":"?","#,
            r#""totalFound":-1,"#,
            r#""totalFound":0,"#,
            r#""totalFound":2,"#,
        ] {
            if !initial && total.contains(":2,") {
                continue;
            }
            let mut first = initial;
            let batch = pages("SmartRecruiters", &idle(), |_| {
                if std::mem::take(&mut first) {
                    return Ok(r#"{"totalFound":3,"content":[{"id":"a","name":"A"}]}"#.into());
                }
                Ok(format!(r#"{{{total}"content":[{{"id":"b","name":"B"}}]}}"#))
            })?;
            assert!(!batch.complete(), "{total}");
            assert!(batch.report(0, 0, Duration::ZERO).contains("unvollständig"));
            assert_eq!(
                batch.listing(&source, "SmartRecruiters:acme:b"),
                Listing::Open
            );
            assert_eq!(
                batch.listing(&source, "SmartRecruiters:acme:c"),
                Listing::Unknown
            );
            if initial {
                assert_eq!(batch.total, Some(3));
                assert_eq!(
                    batch.listing(&source, "SmartRecruiters:acme:a"),
                    Listing::Open
                );
            }
        }
    }
    Ok(())
}

#[test]
fn overlapping_teamtailor_pages_keep_missing_jobs_unconfirmed() -> Result<()> {
    let source = Source::new("Teamtailor", "acme");
    for overlap in [true, false] {
        let mut calls = 0;
        let mut batch = pages("Teamtailor", &idle(), |url| {
            calls += 1;
            match calls {
                1 => Ok(sample("Teamtailor", 0, 100, true)),
                2 => {
                    assert!(url.query_pairs().any(|(k, v)| k == "offset" && v == "100"));
                    Ok(sample(
                        "Teamtailor",
                        if overlap { 99 } else { 100 },
                        2,
                        false,
                    ))
                }
                _ => panic!("unexpected extra page"),
            }
        })?;
        assert_eq!((calls, batch.loaded), (2, 102));
        assert_eq!(batch.jobs.len(), 102 - usize::from(overlap));
        assert_eq!(batch.complete(), !overlap);
        let report = batch.report(batch.jobs.len(), 0, Duration::ZERO);
        assert_eq!(report.contains("unvollständig"), overlap, "{report}");
        batch.jobs.clear();
        for id in ["0", "99", "100"] {
            assert_eq!(
                batch.listing(&source, &format!("Teamtailor:acme:{id}")),
                Listing::Open
            );
        }
        assert_eq!(
            batch.listing(&source, "Teamtailor:acme:123"),
            if overlap {
                Listing::Unknown
            } else {
                Listing::Missing
            }
        );
    }
    Ok(())
}

#[test]
fn overlapping_smartrecruiters_pages_cannot_prove_a_posting_is_missing() -> Result<()> {
    let source = Source::new("SmartRecruiters", "acme");
    for overlap in [true, false] {
        let first = r#"{"totalFound":4,"content":[{"id":"a","name":"A"},{"id":"b","name":"B"}]}"#;
        let second = serde_json::json!({"totalFound":4,"content":[
            {"id": if overlap { "b" } else { "d" }, "name":"B"},
            {"id":"c","name":"C","status":"closed"}
        ]});
        let mut calls = 0;
        let mut batch = pages("SmartRecruiters", &idle(), |url| {
            calls += 1;
            match calls {
                1 => Ok(first.into()),
                2 => {
                    assert!(url.query_pairs().any(|(k, v)| k == "offset" && v == "2"));
                    Ok(second.to_string())
                }
                _ => panic!("unexpected extra page"),
            }
        })?;
        assert_eq!((calls, batch.loaded, batch.inactive), (2, 4, 1));
        assert_eq!(batch.jobs.len(), if overlap { 2 } else { 3 });
        assert_eq!(batch.complete(), !overlap);
        let report = batch.report(batch.jobs.len(), 0, Duration::ZERO);
        assert_eq!(report.contains("unvollständig"), overlap, "{report}");
        // The UI consumes the jobs before checking previously saved entries.
        batch.jobs.clear();
        let status = |key: &str| batch.listing(&source, &format!("SmartRecruiters:acme:{key}"));
        assert_eq!(status("a"), Listing::Open);
        assert_eq!(status("b"), Listing::Open);
        assert_eq!(
            status("c"),
            Listing::Closed {
                expires: String::new()
            }
        );
        assert_eq!(
            status("d"),
            if overlap {
                Listing::Unknown
            } else {
                Listing::Open
            }
        );
        assert_eq!(
            status("e"),
            if overlap {
                Listing::Unknown
            } else {
                Listing::Missing
            }
        );
    }
    Ok(())
}

#[test]
fn duplicate_ids_on_a_single_board_page_do_not_prove_a_removal() -> Result<()> {
    let source = Source::new("Greenhouse", "acme");
    let body = r#"{"meta":{"total":2},"jobs":[
        {"id":"a","title":"Koch","absolute_url":"https://example.org/a"},
        {"id":"a","title":"Koch","absolute_url":"https://example.org/a"}
    ]}"#;
    let batch = pages("Greenhouse", &idle(), |_| Ok(body.into()))?;
    assert_eq!((batch.loaded, batch.repeated, batch.jobs.len()), (2, 1, 1));
    assert!(!batch.complete());
    assert!(batch.error.is_some());
    assert_eq!(batch.listing(&source, "Greenhouse:acme:a"), Listing::Open);
    assert_eq!(
        batch.listing(&source, "Greenhouse:acme:b"),
        Listing::Unknown
    );
    Ok(())
}

#[test]
fn board_status_requires_positive_evidence_or_a_complete_board() -> Result<()> {
    let source = Source::new("Ashby", "acme");
    let body = r#"{"jobs":[
        {"id":"a","title":"Offen","jobUrl":"https://example.org/a"},
        {"id":"b","title":"Geschlossen","jobUrl":"https://example.org/b","isListed":false},
        {"id":"c","title":"Abgelaufen","jobUrl":"https://example.org/c","status":"expired","expiryDate":"2022-01-03"},
        {"id":"d","title":"Nicht mehr offen","jobUrl":"https://example.org/d","status":"expired"}
    ]}"#;
    let mut batch = pages("Ashby", &idle(), |_| Ok(body.into()))?;
    assert_eq!(batch.jobs.len(), 1);
    let id = |suffix: &str| format!("Ashby:acme:{suffix}");
    assert_eq!(batch.listing(&source, &id("a")), Listing::Open);
    assert_eq!(batch.listing(&source, &id("f")), Listing::Missing);
    assert_eq!(batch.listing(&source, ""), Listing::Unknown);
    assert_eq!(
        batch.listing(&Source::new("SearXNG", ""), &id("f")),
        Listing::Unknown
    );
    batch.error = Some("Fehler beim Laden der Folgeseite".into());
    assert_eq!(batch.listing(&source, &id("f")), Listing::Unknown);
    assert_eq!(batch.listing(&source, &id("a")), Listing::Open);
    for suffix in ["b", "d"] {
        assert_eq!(
            batch.listing(&source, &id(suffix)),
            Listing::Closed {
                expires: String::new()
            }
        );
    }
    assert_eq!(
        batch.listing(&source, &id("c")),
        Listing::Closed {
            expires: "2022-01-03".into()
        }
    );
    let empty = pages("Lever", &idle(), |_| Ok("[]".into()))?;
    assert!(empty.complete());
    assert_eq!(
        empty.listing(&Source::new("Lever", "acme"), "Lever:acme:a"),
        Listing::Missing
    );
    Ok(())
}

#[test]
fn nrw_keeps_deadlines_and_marks_a_partial_list() {
    let source = "Karriere.NRW";
    let body = r#"{"count":24,"pages":3,"items":[
        {"uuid":"d9a41ae2-6af9-47ea-be1c-a8feaf330001","title":"Fachinformatik",
         "contracting_authority":"Stadtmuseum","authority":"Stadt","location":"Bonn",
         "published":"2026-01-03","deadline":"2099-01-30","jobtype":"apprenticeship",
         "url":"https://example.org/ignore","description":"nicht im Feed"},
        {"uuid":"d9a41ae2-6af9-47ea-be1c-a8feaf330002","title":"Büro",
         "authority":"Kreis","deadline":"2001-01-01"},
        {"uuid":"../test","title":"Ungültig","authority":"Stadt"}
    ]}"#;
    let batch = pages(source, &idle(), |url| {
        assert_eq!(url.as_str(), "https://api.karriere.nrw/v1.0/opennrw/suche");
        Ok(body.into())
    })
    .unwrap();
    assert_eq!(
        (batch.pages, batch.loaded, batch.inactive, batch.rejected),
        (1, 3, 1, 1)
    );
    assert!(
        batch
            .report(1, 0, Duration::ZERO)
            .contains("gekürzt (3 von 24)")
    );
    assert!(!batch.complete());
    assert_eq!(batch.jobs.len(), 1);
    let job = &batch.jobs[0];
    assert_eq!(job.source, source);
    assert_eq!(
        job.url,
        "https://karriere.nrw/stellenausschreibung/d9a41ae2-6af9-47ea-be1c-a8feaf330001"
    );
    assert_eq!(job.company, "Stadtmuseum");
    assert_eq!(job.location, "Bonn");
    assert_eq!(job.details.published, "2026-01-03");
    assert_eq!(job.details.expires, "2099-01-30");
    assert_eq!(job.details.contract, "Ausbildung / Studium");
    assert!(!job.has_description());
    assert!(parse(source, "latest", r#"{"items":[]}"#).is_err());
}

#[test]
fn paging_stops_at_the_end_or_at_the_visible_cap() {
    let paged: Vec<_> = POLICIES.iter().filter(|p| p.pages > 1).collect();
    assert_eq!(paged.len(), 8);
    for rule in paged {
        let source = rule.name;
        let size = match source {
            "Teamtailor" | "Nomado24" => 100,
            "Remote Backend Jobs" => 50,
            _ => 2,
        };
        let mut urls = Vec::new();
        let batch = pages(source, &idle(), |url| {
            urls.push(url.clone());
            Ok(sample(source, (urls.len() - 1) * size, size, true))
        })
        .unwrap();
        assert_eq!((urls.len(), batch.pages), (rule.pages, rule.pages));
        assert_eq!(batch.jobs.len(), rule.pages * size, "{source}");
        let log = batch.report(batch.jobs.len(), 0, Duration::from_millis(1240));
        assert!(log.contains("gekürzt") && batch.error.is_none(), "{log}");
        assert!(!batch.complete());
        assert!(log.contains(" · 1,2 s"), "{log}");
        let expected = match source {
            "SmartRecruiters" => "2",
            "Teamtailor" => "100",
            "Arbeitnow" | "SearXNG" | "Nomado24" => "2",
            "Remote Backend Jobs" => "50",
            _ => "c&2",
        };
        let query: Vec<_> = urls[1].query_pairs().collect();
        assert_eq!(query.last().unwrap(), &(rule.param.into(), expected.into()));
        // The follow-up address never comes from the response.
        assert_eq!(urls[1].host(), urls[0].host());

        let mut calls = 0;
        let batch = pages(source, &idle(), |_| {
            calls += 1;
            let (count, more) = if calls == 1 { (size, true) } else { (0, false) };
            Ok(sample(source, 0, count, more))
        })
        .unwrap();
        assert_eq!((calls, batch.jobs.len()), (2, size), "{source}");
    }
}

#[test]
fn later_failure_and_cancel_keep_earlier_pages() {
    let mut calls = 0;
    let batch = pages("SmartRecruiters", &idle(), |_| {
        calls += 1;
        ensure!(calls < 3, "HTTP 500");
        Ok(sample("SmartRecruiters", (calls - 1) * 2, 2, true))
    })
    .unwrap();
    assert_eq!(batch.jobs.len(), 4);
    let log = batch.report(1, 3, Duration::ZERO);
    assert!(log.contains("4 ohne Stellentext"));
    assert!(log.starts_with("4 geladen · 1 übernommen · 3 gefiltert · 0 verworfen · 2 Seiten"));
    assert!(log.ends_with("unvollständig: Seite 3: HTTP 500"), "{log}");

    let cancel = idle();
    let batch = pages("Himalayas", &cancel, |_| {
        check(&cancel)?;
        cancel.store(true, Ordering::Relaxed);
        Ok(sample("Himalayas", 0, 2, true))
    })
    .unwrap();
    assert_eq!(batch.jobs.len(), 2);
    assert_eq!(batch.error.as_deref(), Some("Seite 2: Abgebrochen."));
    assert!(pages("Lever", &idle(), |_| Ok("<html/>".into())).is_err());
}

#[test]
fn counts_add_up_and_repeated_pages_end_the_loop() {
    let body = r#"{"content":[{"id":1,"name":"A"},{"id":1,"name":"A"},{"name":"ohne ID"},null,
        {"id":2,"name":"B","status":"closed"},{"id":3,"name":"C"}],"totalFound":9}"#;
    let mut calls = 0;
    let batch = pages("SmartRecruiters", &idle(), |_| {
        calls += 1;
        Ok(body.into())
    })
    .unwrap();
    assert_eq!(calls, 2);
    let first = pages("Teamtailor", &idle(), |_| {
        Ok(sample("Teamtailor", 0, 100, true))
    })
    .unwrap();
    assert_eq!(
        (first.pages, first.jobs.len(), first.repeated),
        (2, 100, 100)
    );
    assert!(first.report(100, 0, Duration::ZERO).contains("gekürzt"));
    assert_eq!(batch.jobs.len(), 2);
    assert_eq!(
        batch.loaded,
        batch.jobs.len()
            + batch.inactive
            + batch.repeated
            + batch.guides
            + batch.directories
            + batch.rejected
    );
    let log = batch.report(2, 0, Duration::ZERO);
    assert!(log.contains("4 verworfen") && log.contains("1 abgelaufen oder geschlossen"));
}

#[test]
fn an_empty_or_missing_result_link_does_not_hide_the_next_web_result() {
    let job = one(
        "SearXNG",
        r#"{"results":[{"title":"ohne URL"},{"title":"leer","url":""},
            {"title":"kein Link","url":[]},{"title":"Gültig","url":"https://example.invalid/job"}]}"#,
    );
    assert_eq!(job.title, "Gültig");
    assert_eq!(job.url, "https://example.invalid/job");
}

#[test]
fn searxng_reports_failed_engines_and_keeps_results() {
    let mut calls = 0;
    let batch = pages("SearXNG", &idle(), |_| {
        calls += 1;
        Ok(if calls == 1 {
            r#"{"results":[{"title":"A","url":"https://example.org/1"}],"unresponsive_engines":[["brave","timeout"]]}"#
        } else {
            r#"{"results":[],"unresponsive_engines":[["brave","timeout"],["bing","CAPTCHA"]]}"#
        }
        .into())
    })
    .unwrap();
    assert_eq!(batch.jobs.len(), 1);
    assert!(batch.error.is_none());
    let log = batch.report(1, 0, Duration::ZERO);
    assert!(log.contains("ausgefallene Suchmaschinen: bing (CAPTCHA), brave (timeout)"));
    let empty = pages("SearXNG", &idle(), |_| {
        Ok(r#"{"results":[],"unresponsive_engines":[["brave","timeout"]]}"#.into())
    })
    .unwrap();
    assert!(empty.error.is_some());
}

fn feed(dir: &Path, source: &str, get: impl FnMut(&Url) -> Result<String>) -> Result<Batch> {
    let rule = policy(source).unwrap();
    cached_feed(rule, &base(source), dir, Duration::ZERO, &idle(), get)
}

#[test]
fn feed_replay_reports_the_original_download_time() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let first = feed(dir.path(), "Arbeitnow", |_| {
        Ok(sample("Arbeitnow", 1, 1, false))
    })?;
    let now = chrono::Utc::now().timestamp();
    let mut saved = cache::load(
        dir.path(),
        "Arbeitnow",
        policy("Arbeitnow").unwrap().ttl(),
        now,
    )
    .unwrap();
    assert_eq!(first.fetched.unwrap().timestamp(), saved.fetched);
    saved.fetched = now - 1200;
    cache::save(dir.path(), "Arbeitnow", &saved)?;
    let replay = feed(dir.path(), "Arbeitnow", |_| panic!("unexpected request"))?;
    assert_eq!(replay.fetched.unwrap().timestamp(), saved.fetched);
    assert_eq!(replay.jobs, first.jobs);
    Ok(())
}

#[test]
fn feed_interval_survives_restart_and_damaged_files() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("feeds");
    let never = |_: &Url| -> Result<String> { panic!("unexpected request") };
    let mut calls = 0;
    let first = feed(&dir, "Jobicy", |_| {
        calls += 1;
        Ok(sample("Jobicy", calls * 2, 2, true))
    })?;
    let again = feed(&dir, "Jobicy", never)?;
    assert_eq!((again.jobs.len(), again.pages), (first.jobs.len(), 3));
    let log = again.report(6, 0, Duration::ZERO);
    assert!(log.contains("gekürzt (6 von 500)"), "{log}");
    assert!(log.contains("Zwischenspeicher vom") && log.contains("nächster Abruf ab"));
    assert_eq!(std::fs::read_dir(&dir)?.count(), 1);

    let file = dir.join("jobicy.json");
    let stored = std::fs::read(&file)?;
    let mut entry: serde_json::Value = serde_json::from_slice(&stored)?;
    let now = chrono::Utc::now().timestamp();
    let stale = [now - 3601, now + 3600].map(|stamp| {
        entry["fetched"] = stamp.into();
        entry.to_string().into_bytes()
    });
    let html = br#"{"fetched":9,"pages":["<html/>"],"error":null}"#.to_vec();
    for damaged in [stored[..99].to_vec(), Vec::new(), html]
        .into_iter()
        .chain(stale)
    {
        std::fs::write(&file, damaged)?;
        let mut calls = 0;
        feed(&dir, "Jobicy", |_| {
            calls += 1;
            Ok(sample("Jobicy", 0, 1, false))
        })?;
        assert_eq!(calls, 1);
    }
    // A format change must not bypass a known request interval.
    std::fs::write(
        &file,
        format!(r#"{{"fetched":{now},"pages":["<html/>"],"error":null}}"#),
    )?;
    assert!(feed(&dir, "Jobicy", never).is_err());
    std::fs::File::create(&file)?.set_len(70_000_000)?;
    feed(&dir, "Jobicy", |_| Ok(sample("Jobicy", 0, 1, false)))?;
    Ok(())
}

#[test]
fn failed_attempts_always_reserve_the_full_feed_interval() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let never = |_: &Url| -> Result<String> { panic!("unexpected request") };
    for (name, failure, seconds) in [
        ("Remotive", "HTTP 429.", 21_600),
        ("Euro Remote Talent", "Keine Verbindung.", 3_600),
    ] {
        let ttl = policy(name).unwrap().ttl();
        assert!(
            feed(dir, name, |_| {
                let now = chrono::Utc::now().timestamp();
                let pending = cache::load(dir, name, ttl, now).unwrap();
                assert!(pending.pages.is_empty() && pending.error.is_some());
                bail!("{failure}")
            })
            .is_err()
        );
        let err = feed(dir, name, never).unwrap_err().to_string();
        assert!(
            err.starts_with(&format!("{failure} Nächster Abruf ab")),
            "{err}"
        );
        let now = chrono::Utc::now().timestamp();
        let last = cache::load(dir, name, ttl, now).unwrap().fetched;
        assert!(cache::load(dir, name, ttl, last + seconds - 1).is_some());
        assert!(cache::load(dir, name, ttl, last + seconds).is_none());
        assert!(fetch(name, "latest", &context(&idle())).is_err());
        assert!(probe(&Source::new(name, "latest"), &idle()).is_err());
    }

    let mut calls = 0;
    feed(dir, "Himalayas", |_| {
        calls += 1;
        ensure!(calls < 2, "HTTP 500.");
        Ok(sample("Himalayas", 0, 2, true))
    })?;
    let batch = feed(dir, "Himalayas", never)?;
    assert_eq!(batch.jobs.len(), 2);
    assert_eq!(batch.error.as_deref(), Some("Seite 2: HTTP 500."));
    assert!(!batch.complete());
    Ok(())
}

#[test]
fn interrupted_feed_replays_only_completed_pages() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let name = "Himalayas";
    let rule = policy(name).unwrap();
    let cancel = AtomicBool::new(true);
    let run = |get: fn(&Url) -> Result<String>| {
        cached_feed(rule, &base(name), tmp.path(), Duration::ZERO, &cancel, get)
    };
    let never = |_: &Url| -> Result<String> { panic!("unexpected request") };
    assert!(run(never).is_err());
    assert_eq!(std::fs::read_dir(tmp.path())?.count(), 0);
    cancel.store(false, Ordering::Relaxed);
    let batch = cached_feed(
        rule,
        &base(name),
        tmp.path(),
        Duration::ZERO,
        &cancel,
        |_| {
            cancel.store(true, Ordering::Relaxed);
            Ok(sample(name, 0, 2, true))
        },
    )?;
    cancel.store(false, Ordering::Relaxed);
    for result in [batch, run(never)?] {
        assert_eq!(result.jobs.len(), 2);
        assert!(!result.complete());
        assert_eq!(result.error.as_deref(), Some("Seite 2: Abgebrochen."));
    }
    Ok(())
}

#[test]
fn unwritable_cache_prevents_an_untracked_request() -> Result<()> {
    let tmp = tempfile::NamedTempFile::new()?;
    let error = feed(tmp.path(), "Remotive", |_| panic!("unexpected request")).unwrap_err();
    assert!(error.to_string().contains("nicht beschreibbar"));
    Ok(())
}

#[test]
fn redirects_are_blocked_and_cancel_stops_a_slow_body() -> Result<()> {
    let server = TcpListener::bind("127.0.0.1:0")?;
    let url = Url::parse(&format!("http://{}/search", server.local_addr()?))?;
    let cancel = std::sync::Arc::new(idle());
    let flag = cancel.clone();
    let thread = std::thread::spawn(move || -> std::io::Result<()> {
        let mut buf = [0; 2048];
        let (mut stream, _) = server.accept()?;
        let _ = stream.read(&mut buf)?;
        stream.write_all(b"HTTP/1.1 302 Found\r\nLocation: https://www.linkedin.com/jobs\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
        drop(stream);
        let (mut stream, _) = server.accept()?;
        let _ = stream.read(&mut buf)?;
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000000\r\n\r\n")?;
        for _ in 0..200 {
            if stream.write_all(b" ").is_err() {
                break;
            }
            flag.store(true, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(25));
        }
        Ok(())
    });
    let search = policy("SearXNG").unwrap();
    let err = download(search, &url, &cancel).unwrap_err().to_string();
    assert!(
        err.starts_with("Weiterleitung blockiert") && err.ends_with("(HTTP 302)."),
        "{err}"
    );
    let begin = Instant::now();
    let err = download(search, &url, &cancel).unwrap_err();
    assert_eq!(err.to_string(), "Abgebrochen.");
    assert!(begin.elapsed() < Duration::from_secs(4));
    thread.join().unwrap()?;
    Ok(())
}

#[test]
#[ignore = "one live GET to the public Greenhouse board; no applicant data"]
fn live_greenhouse_board() -> Result<()> {
    let batch = fetch("Greenhouse", "contentful", &context(&idle()))?;
    assert!(!batch.jobs.is_empty(), "Das öffentliche Board ist leer.");
    println!("{} Live-Stellen von Greenhouse", batch.jobs.len());
    Ok(())
}

#[test]
#[ignore = "one live GET to the public Pinpoint board; no applicant data"]
fn live_pinpoint_board() -> Result<()> {
    let source = detect("https://careersforyou.pinpointhq.com/").unwrap();
    let batch = fetch(&source.name, &source.board, &context(&idle()))?;
    assert!(batch.complete() && !batch.jobs.is_empty());
    println!("{}", summary(&source, &batch)?);
    for job in &batch.jobs {
        assert!(job.url.contains("utm_source=Job-FAInder"));
        assert_eq!(detect(&job.url), Some(source.clone()));
    }
    Ok(())
}

#[test]
#[ignore = "Karriere.NRW only, one public GET unless cached for an hour"]
fn live_karriere_nrw() -> Result<()> {
    let cancel = idle();
    let cx = Context {
        feeds: Some(Path::new("build/acceptance-feeds")),
        ..context(&cancel)
    };
    let begin = Instant::now();
    let batch = fetch("Karriere.NRW", "latest", &cx)?;
    println!("{}", batch.report(batch.jobs.len(), 0, begin.elapsed()));
    assert_eq!(batch.pages, 1);
    assert!(!batch.jobs.is_empty() && batch.rejected == 0);
    assert!(batch.jobs.iter().all(|job| {
        job.url
            .starts_with("https://karriere.nrw/stellenausschreibung/")
            && !job.details.published.is_empty()
            && !job.has_description()
    }));
    Ok(())
}

#[test]
#[ignore = "one or two public GETs per provider; no search terms or applicant data"]
fn live_sources() {
    let boards = [
        ("Greenhouse", "contentful"),
        ("Lever", "netlight"),
        ("Ashby", "ashby"),
        ("SmartRecruiters", "BoschGroup"),
        ("Personio", "personio"),
        ("Recruitee", "channable"),
        ("Workable", "huggingface"),
        ("Teamtailor", "career"),
        ("Lever EU", "unzer"),
        ("softgarden", "softgarden"),
        ("Pinpoint", "careersforyou"),
    ];
    let mut failed = Vec::new();
    for (source, board) in boards
        .into_iter()
        .chain(FEEDS.iter().map(|&f| (f, "latest")))
    {
        let rule = policy(source).unwrap();
        let rule = &Policy {
            pages: rule.pages.min(2),
            ..*rule
        };
        let begin = Instant::now();
        let cancel = idle();
        let result = collect(
            rule,
            board,
            &endpoint(source, board).unwrap(),
            PAUSE,
            &cancel,
            |url| download(rule, url, &cancel),
        );
        match result {
            Ok(batch) => {
                if batch.error.is_some() || batch.jobs.is_empty() {
                    failed.push(format!(
                        "{source}: {}",
                        batch.report(batch.jobs.len(), 0, begin.elapsed())
                    ));
                }
                if rule.access == Access::Api {
                    let employer = Source::new(source, board);
                    assert_eq!(
                        detect(endpoint(source, board).unwrap().as_str()),
                        Some(employer.clone())
                    );
                    if let Err(err) = summary(&employer, &batch) {
                        failed.push(format!("{source}: {err}"));
                    }
                }
                let filled = |get: fn(&crate::model::Metadata) -> &String| {
                    batch
                        .jobs
                        .iter()
                        .filter(|j| !get(&j.details).is_empty())
                        .count()
                };
                println!(
                    "{source}: {}\n    Datum {} · Frist {} · Vertrag {} · Sprache {} · Gehalt {} · geändert {} · Stufe {} · E-Mail {} · Ort {} · Text {} · Firma {}",
                    batch.report(batch.jobs.len(), 0, begin.elapsed()),
                    filled(|d| &d.published),
                    filled(|d| &d.expires),
                    filled(|d| &d.contract),
                    filled(|d| &d.language),
                    filled(|d| &d.salary),
                    filled(|d| &d.updated),
                    filled(|d| &d.level),
                    filled(|d| &d.email),
                    batch.jobs.iter().filter(|j| !j.location.is_empty()).count(),
                    batch
                        .jobs
                        .iter()
                        .filter(|j| j.description != j.title)
                        .count(),
                    batch.jobs.first().map_or("–", |j| j.company.as_str()),
                );
            }
            Err(error) => failed.push(format!("{source}: {error}")),
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
#[ignore = "public employer board, robots.txt, one posting and one availability check"]
fn live_job_page() -> Result<()> {
    check_job_page("https://softgarden.career.softgarden.de/")
}

#[test]
#[ignore = "public EU board, robots.txt, one posting and one availability check"]
fn live_lever_eu_page() -> Result<()> {
    check_job_page("https://jobs.eu.lever.co/unzer/")
}

fn check_job_page(address: &str) -> Result<()> {
    let source = detect(address).unwrap();
    let cancel = idle();
    let cx = context(&cancel);
    let jobs = fetch(&source.name, &source.board, &cx)?;
    println!("{}", summary(&source, &jobs)?);
    let first = jobs.jobs.first().ok_or_else(|| anyhow!("Board leer."))?;
    assert_eq!(detect(&first.url), Some(source.clone()));
    let preview = read_page(&first.url, &cancel)?;
    assert!(preview.iter().any(|job| {
        job.title == first.title
            && job.company.eq_ignore_ascii_case(&first.company)
            && job.description != job.title
    }));
    println!(
        "Vorschau: {} Stelle(n), Titel, Firma und Text vorhanden.",
        preview.len()
    );
    let current = fetch(&source.name, &source.board, &cx)?;
    assert!(current.complete());
    assert!(current.jobs.iter().any(|job| job.id == first.id));
    println!("Anzeige beim zweiten Abruf im vollständigen Board gefunden.");
    Ok(())
}

#[test]
fn a_provider_default_is_not_an_office_requirement_in_the_remote_search() {
    let mut w = crate::model::Workspace::default();
    w.profile.remote = true;
    let mut job = one(
        "Recruitee",
        r#"{"offers":[{"id":1,"title":"A","careers_url":"https://example.org/a","remote":false,"description":"Vollzeit"}]}"#,
    );
    assert_eq!(job.work_mode, Some(Mode::Onsite));
    assert!(job.details.inferred_office);
    assert_eq!(job.mode(), Mode::Unknown);
    job.settle_mode();
    let key = w.add(job, None).expect("keine Pflicht zur Präsenz");
    assert_eq!(w.entries[&key].job.mode(), Mode::Unknown);
    let onsite = one(
        "Recruitee",
        r#"{"offers":[{"id":2,"title":"A","careers_url":"https://example.org/b","remote":false,"workplaceType":"onsite","description":"Vollzeit"}]}"#,
    );
    assert_eq!(onsite.mode(), Mode::Onsite);
    assert!(w.add(onsite, None).is_none());
}

mod reused;

#[test]
fn web_search_picks_direct_jobs_over_indeed_search_pages_and_unrelated_locations() {
    let response = serde_json::json!({"results": [
        {"title":"Koch (m/w/d) in Bonn","url":"https://de.indeed.com/viewjob?jk=1"},
        {"title":"Koch (m/w/d)","url":"https://www.indeed.co.uk/jobs?q=koch"},
        {"title":"Koch Jobs in Bonn","url":"https://example.org/karriere/jobs"},
        {"title":"Koch in Bonn","url":"https://example.org/stellen/kochen"},
        {"title":"Koch in Berlin","url":"https://example.org/stellen/berlin","location":"Leverkusen"},
        {"title":"Koch","url":"https://example.org/stellen/hilfe","content":"Kunden in Bonn."},
        {"title":"Koch","url":"https://example.org/stellen/kantine","content":"Arbeitsort: Köln. Jetzt bewerben!"},
        {"title":"Koch","url":"https://example.org/stellen/kantine","content":"Arbeitsort: Köln."}
    ]}).to_string();
    let mut batch = Batch::default();
    listings::read("SearXNG", "", &response, &mut batch).unwrap();
    assert_eq!(batch.jobs.len(), 4);
    let places: Vec<_> = batch.jobs.iter().map(|j| j.location.as_str()).collect();
    assert_eq!(places, ["Bonn", "Leverkusen", "", "Köln"]);
    assert_eq!((batch.loaded, batch.repeated, batch.rejected), (8, 1, 0));
    assert!(batch.complete());
    assert!(
        batch
            .report(4, 0, Duration::ZERO)
            .contains("3 Webtreffer ohne passende Einzelanzeige")
    );
    let query = search_url("http://127.0.0.1:8080", "Koch", "Bonn, Köln").unwrap();
    let terms = query.query_pairs().find(|(k, _)| k == "q").unwrap().1;
    assert!(terms.contains("Koch (Bonn OR Köln)") && terms.contains("-site:indeed.com"));
}

#[test]
fn portal_search_keeps_the_qualifier_of_the_first_location() {
    let items = portals("Pflege", "Halle, NRW; Hamburg");
    let linked = items.iter().find(|p| p.name == "LinkedIn").unwrap();
    assert!(
        linked.url.ends_with("location=Halle%2C+NRW"),
        "{}",
        linked.url
    );
}

#[test]
fn web_requests_use_each_visible_role_once_before_applying_the_limit() -> Result<()> {
    for (old, expected) in [
        ("Rust, rust ; Python\nSQL, Java", ["Rust", "Python", "SQL"]),
        ("C, c, C#, C++, SQL", ["C", "C#", "C++"]),
    ] {
        let mut asked = vec![];
        let batch = snippet_search(old, |url| {
            let query = url.query_pairs().find(|(k, _)| k == "q").unwrap().1;
            asked.push(query.into_owned());
            Ok(serde_json::json!({"results":[]}).to_string())
        })?;
        assert!(batch.jobs.is_empty());
        assert_eq!(asked, expected.map(|role| web_jobs::query(role, "Bonn")));
    }
    Ok(())
}
