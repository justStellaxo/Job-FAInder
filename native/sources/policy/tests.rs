use super::*;
use url::Url;

#[test]
fn every_external_portal_has_a_dated_rule_and_stays_manual() {
    let mut count = 0;
    for p in POLICIES.iter().filter(|p| p.access == Access::External) {
        let rule = Url::parse(p.rule).unwrap_or_else(|error| panic!("{}: {error}", p.name));
        assert_eq!(rule.scheme(), "https", "{}", p.name);
        assert!(rule.host_str().is_some(), "{}", p.name);
        assert!(
            chrono::NaiveDate::parse_from_str(p.checked, "%d.%m.%Y").is_ok(),
            "{}",
            p.name
        );
        assert_eq!(p.pages, 0);
        assert!(!p.permits(&rule));
        for host in p.host.split_whitespace() {
            assert_eq!(portal(host).map(|p| p.name), Some(p.name), "{host}");
            assert!(!p.permits(&Url::parse(&format!("https://{host}/")).unwrap()));
        }
        count += 1;
    }
    assert_eq!(count, 116);
}

#[test]
fn portal_decisions_link_the_evidence_for_the_right_portal() {
    const REPORT: &str = include_str!("../../../docs/zugriffsregeln.md");
    const DECISION: &str = concat!(
        env!("CARGO_PKG_REPOSITORY"),
        "/blob/master/docs/zugriffsregeln.md#"
    );
    assert!(REPORT.contains(PORTAL_REVIEW));
    let mut count = 0;
    for p in POLICIES
        .iter()
        .filter(|p| p.access == Access::External && p.checked == PORTAL_REVIEW)
    {
        let prefix = if let Some(anchor) = p.rule.strip_prefix(DECISION) {
            assert!(p.limit.contains("Eigene Regel"));
            format!("| <a id=\"{anchor}\"></a>{} | Eigene Regel | ", p.name)
        } else {
            format!("| {} | Anbieter | ", p.name)
        };
        let row = REPORT
            .lines()
            .find(|line| line.starts_with(&prefix))
            .unwrap_or_else(|| panic!("Kein Nachweis für {}", p.name));
        let link = row
            .split_once("](")
            .unwrap()
            .1
            .split_once(") | ")
            .unwrap()
            .0;
        let url = Url::parse(link).unwrap();
        assert_eq!(url.scheme(), "https");
        assert!(url.host_str().is_some());
        if !p.rule.starts_with(DECISION) {
            assert_eq!(p.rule, link);
        }
        count += 1;
    }
    assert_eq!(count, 94);
}

#[test]
fn regional_portal_addresses_are_blocked_without_matching_other_companies() {
    for (host, name) in [
        ("stepstone.be", "StepStone"),
        ("www.stepstone.at", "StepStone AT"),
        ("glassdoor.at", "Glassdoor"),
        ("www.glassdoor.co.uk", "Glassdoor"),
        ("google.at", "Google Jobs"),
        ("WWW.GOOGLE.COM.AU.", "Google Jobs"),
        ("de.indeed.co.uk.", "Indeed"),
        ("www.linkedin.ch", "LinkedIn"),
        ("xing.de", "XING"),
        ("studentjob.ch", "StudentJob CH"),
        ("studentjob.at", "StudentJob AT"),
        ("devjobs.at", "DEVjobs.at"),
        ("www.stelle.admin.ch", "Stellenportal Bund CH"),
        ("jobs.zeit.de", "academics"),
    ] {
        let p = portal(host).unwrap_or_else(|| panic!("Unbekanntes Portal: {host}"));
        assert_eq!(p.name, name, "{host}");
        assert_eq!(p.access, Access::External);
    }
    for host in [
        "jobs.firma.de",
        "karriere.firma.at",
        "notstepstone.be",
        "google.at.example.org",
        "firma.google.com.example.de",
        "indeed.example.co.uk",
        "xing-beratung.de",
    ] {
        assert!(portal(host).is_none(), "{host}");
    }
}
