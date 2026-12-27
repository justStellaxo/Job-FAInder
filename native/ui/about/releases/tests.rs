//! Synthetic metadata and in-memory response bodies only.
use super::*;
use serde_json::json;
use std::{io::Cursor, sync::atomic::Ordering};

fn message(installed: &str, rows: Value) -> String {
    let mut summary = Summary::default();
    summary.add(rows.as_array().unwrap());
    summary.message(installed)
}

#[test]
fn semantic_order_treats_a_final_release_as_newer_than_its_previews() {
    for pair in [
        "1.0.0-alpha",
        "1.0.0-alpha.1",
        "1.0.0-alpha.beta",
        "1.0.0-beta",
        "1.0.0-beta.2",
        "1.0.0-beta.11",
        "1.0.0-rc.1",
        "1.0.0",
        "1.0.1-alpha",
    ]
    .windows(2)
    {
        let [a, b] = [json!({"tag_name":pair[0]}), json!({"tag_name":pair[1]})];
        for rows in [json!([a, b]), json!([b, a])] {
            assert_eq!(newest(&rows).unwrap().0, pair[1]);
            assert!(message(pair[0], rows).starts_with("Neue Version"));
        }
    }
    assert!(message("2.0.0+build1", json!([{"tag_name":"v2.0.0+build2"}])).ends_with("aktuell."));
    assert!(message("2.0.0", json!([{"tag_name":"2.0.0-rc.42"}])).ends_with("aktuell."));
    assert!(
        message("2.0.0-rc.4", json!([{"tag_name":"v2.0.0"}])).starts_with("Neue Version 2.0.0 ist")
    );
}

#[test]
fn github_flags_and_semver_preview_tags_keep_the_stable_choice_visible() {
    for tag in [
        json!({"tag_name":"2.0.0","prerelease":true}),
        json!({"tag_name":"2.0.0-rc.1","prerelease":false}),
    ] {
        let rows = json!([tag, {"tag_name":"1.9.9"}, {"draft":true,"tag_name":"3.0.0"}]);
        let text = message("1.0.0", rows);
        assert!(text.contains("Vorabversion") && text.contains("reguläre Version 1.9.9"));
        assert!(!text.contains("3.0.0"));
    }
    let tagged = json!({"tag_name":"v2.0.0+preview","prerelease":true});
    let stable = json!({"tag_name":"2.0.0+release"});
    for rows in [json!([tagged, stable]), json!([stable, tagged])] {
        assert_eq!(newest(&rows), Some(("2.0.0+release".into(), false)));
    }
}

#[test]
fn unknown_tags_never_turn_into_a_claim_that_no_update_exists() {
    for tag in [
        "v", "vv1.0.0", "1.0", "1.0.0.4", "01.2.3", "1.0.0-", "1.2.3-00", "1.0.0+", "nightly",
    ] {
        assert!(number(tag).is_none());
        assert_eq!(
            message("1.2.3", json!([{"tag_name":tag}, {"tag_name":"1.0.0"}])),
            INCOMPLETE
        );
    }
    for row in [
        json!({}),
        json!({"tag_name":"8.0.0","draft":"true"}),
        json!({"tag_name":"8.0.0","prerelease":null}),
    ] {
        assert_eq!(message("1.0.0", json!([row])), INCOMPLETE);
    }
    let known = message("1.0.0", json!([{}, {"tag_name":"2.0.0"}]));
    assert!(known.contains("2.0.0") && known.contains(INCOMPLETE));
    assert!(message("1.0.0", json!([{"draft":true}])).contains("noch keine"));
}

fn next(page: usize) -> HeaderMap {
    let mut headers = HeaderMap::new();
    let link = format!(
        r#"<https://api.github.com/repositories/123/releases?page={page}&extra=ignored>; rel="next", <https://api.github.com/repositories/123/releases?page=8>; rel="last""#
    );
    headers.insert(LINK, link.parse().unwrap());
    headers
}

#[test]
fn one_click_finds_later_releases_only_at_the_fixed_project_endpoint() -> Result<()> {
    let mut calls = 0;
    let text = query(&AtomicBool::new(false), |address, timeout| {
        calls += 1;
        assert_eq!(
            address,
            format!(
                "https://api.github.com/repos/justStellaxo/Job-FAInder/releases?per_page=20&page={calls}"
            )
        );
        assert!(timeout <= TIMEOUT);
        let (headers, rows) = match calls {
            1 => (next(2), json!([{"tag_name":"99.0.0-rc.1"}])),
            2 => (HeaderMap::new(), json!([{"tag_name":"99.0.0"}])),
            _ => panic!("Unexpected page"),
        };
        Ok((200, headers, Cursor::new(serde_json::to_vec(&rows)?)))
    })?;
    assert_eq!(calls, 2);
    assert_eq!(text, "Neue Version 99.0.0 ist erschienen.");
    Ok(())
}

#[test]
fn page_cap_and_missing_pagination_cannot_hide_a_later_release() -> Result<()> {
    let mut calls = 0;
    let text = query(&AtomicBool::new(false), |_, _| {
        calls += 1;
        Ok((200, next(calls + 1), &br#"[{"tag_name":"0.0.1"}]"#[..]))
    })?;
    assert_eq!(calls, MAX_PAGES);
    assert_eq!(text, INCOMPLETE);
    let mut calls = 0;
    let text = query(&AtomicBool::new(false), |_, _| {
        calls += 1;
        let rows = if calls == 1 {
            vec![json!({"tag_name":"0.0.1"}); PER_PAGE]
        } else {
            vec![json!({"tag_name":"99.0.0"})]
        };
        Ok((
            200,
            HeaderMap::new(),
            Cursor::new(serde_json::to_vec(&rows)?),
        ))
    })?;
    assert_eq!(calls, 2);
    assert!(text.contains("99.0.0"));
    Ok(())
}

#[test]
fn redirects_invalid_links_and_http_errors_stop_at_the_first_request() {
    for code in [200, 301, 302, 307, 403, 429, 500] {
        let mut calls = 0;
        let error = query(&AtomicBool::new(false), |_, _| {
            calls += 1;
            let mut headers = HeaderMap::new();
            headers.insert(
                LINK,
                r#"<https://external.invalid/releases?page=2>; rel="next""#
                    .parse()
                    .unwrap(),
            );
            headers.insert("location", "https://external.invalid/".parse().unwrap());
            Ok((code, headers, &br#"[{"tag_name":"0.0.1"}]"#[..]))
        })
        .unwrap_err()
        .to_string();
        assert_eq!(calls, 1);
        assert!(!error.contains("external.invalid") && !error.contains("aktuell"));
    }
}

#[test]
fn page_reader_detects_truncation_and_shares_its_budget() -> Result<()> {
    let cancel = AtomicBool::new(false);
    let mut remaining = 4;
    let deadline = Instant::now() + TIMEOUT;
    assert!(read_page(&b"[]"[..], &mut remaining, &cancel, deadline)?.is_empty());
    assert_eq!(remaining, 2);
    // The prefix alone is valid JSON. The extra byte must still cause a failure.
    assert!(read_page(&b"[] "[..], &mut remaining, &cancel, deadline).is_err());
    assert!(read_page(&b"[]"[..], &mut remaining, &cancel, Instant::now()).is_err());
    for invalid in ["{}", "[", "[] []"] {
        let error = query(&cancel, |_, _| {
            Ok((200, HeaderMap::new(), invalid.as_bytes()))
        })
        .unwrap_err();
        assert_eq!(error.to_string(), INCOMPLETE);
    }
    Ok(())
}

#[test]
fn cancellation_stops_before_a_request_and_between_body_reads() {
    let cancel = AtomicBool::new(true);
    let mut calls = 0;
    let send = |_: &str, _: Duration| {
        calls += 1;
        Ok((200, next(2), &b"[]"[..]))
    };
    assert_eq!(
        query(&cancel, send).unwrap_err().to_string(),
        "Abgebrochen."
    );
    assert_eq!(calls, 0);
    struct CancelOnRead<'a>(&'a AtomicBool);
    impl Read for CancelOnRead<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            assert!(!self.0.swap(true, Ordering::Relaxed));
            buf[0] = b'[';
            Ok(1)
        }
    }
    cancel.store(false, Ordering::Relaxed);
    let error = query(&cancel, |_, _| Ok((200, next(2), CancelOnRead(&cancel)))).unwrap_err();
    assert_eq!(error.to_string(), "Abgebrochen.");
}
