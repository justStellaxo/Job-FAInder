use super::*;
use crate::ai::tests::{Captured, read_request};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::Ordering;
use std::thread::{self, JoinHandle};
use std::time::Instant;

const TOKEN: &str = "demo-jobfinder-local-access";
const JOB: &str = "Wir erwarten Erfahrung mit Rust.";
const CV: &str = "Ich habe mit Rust Tests automatisiert.";

fn client(listener: &TcpListener) -> Glimmer {
    Glimmer {
        verified: true,
        token: TOKEN.into(),
        test_port: Some(listener.local_addr().unwrap().port()),
    }
}

fn response(inner: Value) -> Value {
    json!({"model":MODEL,"choices":[{"index":0,"finish_reason":"stop",
        "message":{"role":"assistant","content":inner.to_string(),"tool_calls":[]}}]})
}

fn header<'a>(head: &'a str, key: &str) -> &'a str {
    head.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .unwrap()
        .1
        .trim()
}

fn serve(status: u16, extra: String, body: String, echo: bool) -> (Glimmer, JoinHandle<Captured>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let local = client(&listener);
    let server = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let data = read_request(&socket);
        let id = if echo {
            format!("X-Request-ID: {}\r\n", header(&data.head, REQUEST_ID))
        } else {
            String::new()
        };
        let _ = write!(
            socket,
            "HTTP/1.1 {status} Fixture\r\nConnection: close\r\nContent-Length: {}\r\n{id}{extra}\r\n{body}",
            body.len()
        );
        data
    });
    (local, server)
}

pub(crate) fn fixture(status: u16, inner: Value) -> (Glimmer, JoinHandle<Captured>) {
    let body = if status == 200 {
        response(inner)
    } else {
        inner
    };
    serve(status, String::new(), body.to_string(), true)
}

fn check_chat(sent: &Captured, name: &str) {
    assert!(sent.head.starts_with("POST /v1/chat/completions "));
    assert_eq!(
        header(&sent.head, "authorization"),
        format!("Bearer {TOKEN}")
    );
    assert_eq!(header(&sent.head, "x-project"), "jobfainder");
    let id = header(&sent.head, REQUEST_ID);
    assert_eq!(id.len(), 36);
    assert_eq!(&id[14..15], "4");
    assert!(matches!(&id[19..20], "8" | "9" | "a" | "b"));
    let body = &sent.body;
    assert!(!body.to_string().contains(TOKEN));
    assert_eq!(body["model"], MODEL);
    assert_eq!(body["n"], 1);
    assert_eq!(body["stream"], false);
    assert_eq!(body["messages"].as_array().unwrap().len(), 2);
    assert_eq!(body["messages"][0]["role"], "system");
    assert_eq!(body["messages"][1]["role"], "user");
    for key in [
        "input",
        "tools",
        "text",
        "store",
        "previous_response_id",
        "instructions",
        "max_output_tokens",
    ] {
        assert!(body.get(key).is_none());
    }
    let format = &body["response_format"];
    assert_eq!(format["type"], "json_schema");
    assert_eq!(format["json_schema"]["name"], name);
    assert_eq!(format["json_schema"]["strict"], true);
    assert_eq!(
        format["json_schema"]["schema"]["additionalProperties"],
        false
    );
}

#[test]
fn glimmer_probe_is_small_stateless_and_uses_a_fresh_local_id() -> Result<()> {
    assert_eq!(
        Glimmer::default().endpoint(),
        "http://127.0.0.1:8000/v1/chat/completions"
    );
    let mut previous = String::new();
    for reply in [
        json!({"ok":true}),
        json!({"ok":false}),
        json!({"ok":true,"other":1}),
    ] {
        let (local, server) = fixture(200, reply.clone());
        let result = local.probe(&AtomicBool::new(false));
        assert_eq!(result.is_ok(), reply == json!({"ok":true}));
        let sent = server.join().unwrap();
        check_chat(&sent, "probe");
        assert_eq!(sent.body["max_tokens"], 64);
        assert!(
            sent.body["messages"][1]["content"]
                .as_str()
                .unwrap()
                .starts_with("Verbindungstest")
        );
        let id = header(&sent.head, REQUEST_ID);
        assert_ne!(id, previous);
        previous = id.to_owned();
    }
    Ok(())
}

#[test]
fn glimmer_interview_and_analysis_send_only_approved_inputs_and_use_source_quotes() -> Result<()> {
    for (task, cv) in [(&ANALYSIS, None), (&INTERVIEW, Some(CV))] {
        let (local, server) = fixture(
            200,
            json!({"hints":[{"category":"requirement","statement":"Unbelegte Fantasie.","job_quote":"Rust","cv_quote":null}]}),
        );
        let report = local.analyze(task, JOB, cv, &AtomicBool::new(false))?;
        let sent = server.join().unwrap();
        check_chat(&sent, "job_hints");
        assert_eq!(sent.body["max_tokens"], OUTPUT_BUDGET);
        let data: Value =
            serde_json::from_str(sent.body["messages"][1]["content"].as_str().unwrap())?;
        assert_eq!(data, json!({"job":JOB,"cv":cv}));
        assert_eq!(sent.body["response_format"]["json_schema"]["schema"]["properties"]["hints"]["items"]["properties"]["category"]["enum"].as_array().unwrap().len(),if cv.is_some(){6}else{4});
        assert!(report.contains(JOB));
        assert!(!report.contains("Fantasie"));
        assert_eq!(report.contains('?'), task.interview);
    }
    Ok(())
}

#[test]
fn glimmer_tailoring_preserves_the_original_and_requires_evidence() -> Result<()> {
    let input = format!("  • {CV}\r\n");
    let (local, server) = fixture(
        200,
        json!({"edits":[{"cv_quote":CV,"job_quote":JOB,"rewrite":"Tests mit Rust automatisiert."}]}),
    );
    let proposal = local.tailor(JOB, &input, &AtomicBool::new(false))?;
    assert_eq!(
        proposal.selected(&input, &[true])?,
        "  • Tests mit Rust automatisiert.\r\n"
    );
    let sent = server.join().unwrap();
    check_chat(&sent, "tailored_cv");
    let content = sent.body["messages"][1]["content"].as_str().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(content)?,
        json!({"job":JOB,"cv":input.trim()})
    );
    for (cv, rewrite) in [
        (
            CV,
            "Als Teamleitung fünf Jahre mit Rust Tests automatisiert.",
        ),
        (
            "Ich möchte mit Rust Tests automatisieren.",
            "Tests mit Rust automatisiert.",
        ),
    ] {
        let (local, server) = fixture(
            200,
            json!({"edits":[{"cv_quote":cv,"job_quote":JOB,"rewrite":rewrite}]}),
        );
        assert!(local.tailor(JOB, cv, &AtomicBool::new(false)).is_err());
        server.join().unwrap();
    }
    Ok(())
}

#[test]
fn glimmer_rejects_mismatched_truncated_or_ambiguous_chat_replies() {
    let raw = response(json!({"ok":true}));
    for (path, bad) in [
        ("/model", json!("different")),
        ("/choices", json!([])),
        ("/choices", json!([raw["choices"][0], raw["choices"][0]])),
        ("/choices/0/index", json!(1)),
        ("/choices/0/finish_reason", json!("length")),
        ("/choices/0/finish_reason", json!("content_filter")),
        ("/choices/0/message/content", json!({"ok":true})),
        ("/choices/0/message/role", json!("tool")),
        ("/choices/0/message/tool_calls", json!([{}])),
        ("/choices/0/message/content", json!(" ")),
    ] {
        let mut reply = raw.clone();
        *reply.pointer_mut(path).unwrap() = bad;
        assert!(
            decode(&serde_json::to_vec(&reply).unwrap()).is_err(),
            "{path}"
        );
    }
    for key in ["refusal", "function_call"] {
        let mut reply = raw.clone();
        reply["choices"][0]["message"][key] = json!("Hidden");
        assert!(decode(&serde_json::to_vec(&reply).unwrap()).is_err());
    }
    for (extra, echo) in [
        ("", false),
        ("X-Request-ID: wrong\r\n", false),
        ("X-Request-ID: wrong\r\n", true),
    ] {
        let (local, server) = serve(200, extra.into(), raw.to_string(), echo);
        assert!(
            local
                .probe(&AtomicBool::new(false))
                .unwrap_err()
                .to_string()
                .contains("eindeutig")
        );
        server.join().unwrap();
    }
    let (local, server) = serve(
        200,
        String::new(),
        "x".repeat(MAX_RESPONSE_BYTES as usize + 1),
        true,
    );
    assert!(
        local
            .probe(&AtomicBool::new(false))
            .unwrap_err()
            .to_string()
            .contains("zu groß")
    );
    server.join().unwrap();
}

#[test]
fn glimmer_errors_never_echo_bodies_or_follow_redirects() {
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    other.set_nonblocking(true).unwrap();
    for (code, kind, label) in [
        (307, "", "Weiterleitung"),
        (401, "", "Zugang"),
        (403, "", "Zugang"),
        (413, "", "kürzen"),
        (400, "context_length_exceeded", "kürzen"),
        (422, "", "Antwortformat"),
        (429, "", "ausgelastet"),
        (502, "output_length_exceeded", "Längenlimit"),
        (502, "content_filtered", "Inhaltsfilter"),
        (502, "invalid_response", "Format"),
        (503, "insufficient_vram", "Grafikspeicher"),
        (503, "", "verfügbar"),
        (504, "", "abgelaufen"),
        (500, "", "bearbeiten"),
    ] {
        let (local, server) = serve(
            code,
            format!(
                "Location: http://{}/foreign\r\n",
                other.local_addr().unwrap()
            ),
            json!({"error":{"code":kind,"message":"Geheim","details":CV}}).to_string(),
            false,
        );
        let err = local
            .probe(&AtomicBool::new(false))
            .unwrap_err()
            .to_string();
        assert!(err.contains(label), "{code} {err}");
        for hidden in ["Geheim", CV, TOKEN, "http:"] {
            assert!(!err.contains(hidden));
        }
        server.join().unwrap();
    }
    assert!(other.accept().is_err());
}

#[test]
fn glimmer_checks_consent_preconditions_and_size_before_connecting() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut local = client(&listener);
    let cancel = AtomicBool::new(false);
    let long = "ü".repeat(MAX_INPUT_CHARS + 1);
    for (job, cv) in [
        (" ", Some(CV)),
        (&long[..], None),
        (JOB, Some(long.as_str())),
        (JOB, Some("")),
    ] {
        assert!(local.analyze(&ANALYSIS, job, cv, &cancel).is_err());
    }
    assert!(local.tailor(JOB, &long, &cancel).is_err());
    assert!(local.probe(&AtomicBool::new(true)).is_err());
    local.verified = false;
    assert!(local.analyze(&ANALYSIS, JOB, None, &cancel).is_err());
    assert!(local.tailor(JOB, CV, &cancel).is_err());
    for bad in ["", "sk-demo", "demo\r\nX-Project: other"] {
        local.token = bad.into();
        assert!(local.probe(&cancel).is_err());
    }
    assert!(listener.accept().is_err());
    drop(listener);
    local.token = TOKEN.into();
    assert!(
        local
            .probe(&cancel)
            .unwrap_err()
            .to_string()
            .contains("nicht erreichbar")
    );
}

#[test]
fn cancelling_glimmer_closes_a_waiting_socket_before_the_timeout() {
    for headers in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let local = client(&listener);
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let handle = thread::spawn(move || local.probe(&stop));
        let (mut conn, _) = listener.accept().unwrap();
        read_request(&conn);
        if headers {
            write!(conn, "HTTP/1.1 200 OK\r\nContent-Length: 2048\r\n\r\n{{").unwrap();
        }
        let start = Instant::now();
        cancel.store(true, Ordering::Relaxed);
        conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let mut byte = [0];
        let closed = conn.read(&mut byte);
        assert!(
            matches!(closed, Ok(0))
                || closed.is_err_and(|e| e.kind() == std::io::ErrorKind::ConnectionReset)
        );
        assert!(
            handle
                .join()
                .unwrap()
                .unwrap_err()
                .to_string()
                .contains("Abgebrochen")
        );
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}

/// A second mode exercises the real adapter with its fake engine in
/// tools/glimmer/check_client.py. Both modes use only fictional test data.
#[test]
fn glimmer_client_accepts_only_validated_local_replies() -> Result<()> {
    let hints = json!({"hints":[{"category":"match","job_quote":"Rust","cv_quote":"Rust","statement":"Ungeprüfte Behauptung."}]});
    let cancel = AtomicBool::new(false);
    let (client, fixture_thread) =
        if let Some(port) = std::env::var_os("JOBFINDER_FAKE_SERVICE_PORT") {
            let local = Glimmer {
                token: "fictional-local-jobfinder-fixture".into(),
                test_port: Some(port.to_str().unwrap().parse()?),
                verified: false,
            };
            let provider = Provider::Glimmer(local.clone());
            assert!(provider.probe(&cancel)?.contains("Glimmer"));
            let local = Glimmer {
                verified: true,
                ..local
            };
            let proposal = local.tailor("Sie automatisieren Tests mit Rust.", CV, &cancel)?;
            assert_eq!(proposal.draft, "Tests mit Rust automatisiert.");
            (local, None)
        } else {
            let (local, handle) = fixture(200, hints);
            (local, Some(handle))
        };
    let report = client.analyze(&ANALYSIS, JOB, Some(CV), &cancel)?;
    assert!(report.contains(CV) && report.contains(JOB) && !report.contains("Behauptung"));
    if let Some(server) = fixture_thread {
        server.join().unwrap();
    }
    Ok(())
}

#[test]
fn local_prompts_only_request_personal_comparisons_with_cv_consent() {
    for task in [&ANALYSIS, &INTERVIEW] {
        for cv in [None, Some(CV)] {
            let body = chat(&analysis_body(task, MODEL, JOB, cv), OUTPUT_BUDGET);
            let prompt = body["messages"][0]["content"].as_str().unwrap();
            let choices = &body["response_format"]["json_schema"]["schema"]["properties"]["hints"]
                ["items"]["properties"]["category"]["enum"];
            for category in ["match", "gap"] {
                assert_eq!(
                    choices.as_array().unwrap().iter().any(|v| v == category),
                    cv.is_some(),
                );
                assert_eq!(
                    prompt
                        .split(|c: char| !c.is_alphabetic())
                        .any(|s| s == category),
                    cv.is_some()
                );
            }
        }
    }
}

#[test]
fn local_incomplete_response_tells_the_user_what_went_wrong_without_echoing_content() {
    for (reason, word) in [
        ("length", "Längenlimit"),
        ("content_filter", "Inhaltsfilter"),
    ] {
        let mut reply = response(json!({"text":"MARKER-ZEDER"}));
        reply["choices"][0]["finish_reason"] = json!(reason);
        let message = decode(&serde_json::to_vec(&reply).unwrap())
            .unwrap_err()
            .to_string();
        assert!(message.contains(word), "{message}");
        assert!(!message.contains("MARKER-ZEDER"));
    }
}

#[test]
fn local_access_must_meet_the_services_requirements_before_sending() {
    let mut local = Glimmer {
        test_port: Some(0),
        ..Glimmer::default()
    };
    for bad in [
        "x".repeat(23),
        "x".repeat(513),
        format!("sk-{}", "x".repeat(24)),
        format!("{} ", "x".repeat(25)),
    ] {
        local.token = bad;
        let error = local
            .probe(&AtomicBool::new(false))
            .unwrap_err()
            .to_string();
        assert!(error.contains("24") && !error.contains(&local.token));
    }
}
