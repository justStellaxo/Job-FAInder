use super::*;

#[test]
#[ignore = "one live GET to the public Greenhouse board; no applicant data"]
fn live_greenhouse_board() -> anyhow::Result<()> {
    let jobs = fetch("Greenhouse", "contentful", "", "", "")?;
    assert!(!jobs.is_empty(), "Das öffentliche Board ist leer.");
    assert!(
        jobs.iter()
            .all(|job| job.url.starts_with("https://") && !job.title.is_empty())
    );
    println!("{} Live-Stellen von Greenhouse", jobs.len());
    Ok(())
}
use listings::parse;
use std::collections::HashSet;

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
fn board_and_feed_endpoints_are_fixed() {
    assert_eq!((BOARDS.len(), FEEDS.len()), (8, 6));
    let urls: HashSet<_> = BOARDS
        .iter()
        .chain(FEEDS)
        .map(|s| endpoint(s, "company-1").unwrap())
        .collect();
    assert_eq!(urls.len(), 14);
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
    for source in ["Personio", "Recruitee", "Teamtailor"] {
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
fn feeds_cache_only_valid_payloads() {
    let slot = Mutex::new(None);
    assert!(cached_feed("Remotive", &slot, || Ok("{}".into())).is_err());
    cached_feed("Remotive", &slot, || Ok(r#"{"jobs":[]}"#.into())).unwrap();
    cached_feed("Remotive", &slot, || panic!("unexpected request")).unwrap();
    assert!(
        slot.lock().unwrap().as_ref().unwrap().0 > Instant::now() + Duration::from_secs(21_500)
    );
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
            "q=C%2B%2B+%26+Rust+K%C3%B6ln+jobs&format=json"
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
fn all_portals_encode_terms_without_opening_links() {
    let links = portals("C++ / R&D", "Köln, DE");
    assert_eq!(links.len(), 28);
    assert_eq!(links.iter().map(|p| &p.0).collect::<HashSet<_>>().len(), 28);
    assert!(
        links
            .iter()
            .all(|p| Url::parse(&p.1).unwrap().scheme() == "https")
    );
    let get = |name: &str| &links.iter().find(|p| p.0 == name).unwrap().1;
    assert!(get("LinkedIn").ends_with("?keywords=C%2B%2B+%2F+R%26D&location=K%C3%B6ln%2C+DE"));
    assert!(get("Bundesagentur für Arbeit").ends_with("&wo=K%C3%B6ln"));
    assert!(get("Jobware").ends_with("/c%2B%2B-%2F-r%26d/k%C3%B6ln"));
    assert!(
        portals("", "Remote")[0]
            .1
            .ends_with("keywords=&location=Remote&f_WT=2")
    );
}
