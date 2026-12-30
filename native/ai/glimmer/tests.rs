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
        session: Some(Session {
            id: INSTANCE.into(),
            profile: PROFILES[0],
            context: 32768,
            accept_until: Arc::new(Mutex::new(Instant::now() + Duration::from_secs(417))),
        }),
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

pub(crate) fn expire(local: &mut Glimmer) {
    local.session.as_ref().unwrap().shorten(Instant::now());
}

pub(crate) fn fixture(status: u16, inner: Value) -> (Glimmer, JoinHandle<Captured>) {
    let body = if status == 200 {
        response(inner)
    } else {
        inner
    };
    serve(status, profile_headers(32768), body.to_string(), true)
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
        let (mut local, server) = fixture(200, reply.clone());
        let result = local.probe(&AtomicBool::new(false));
        assert_eq!(result.is_ok(), reply == json!({"ok":true}));
        assert_eq!(local.session.is_some(), result.is_ok());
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
        assert_eq!(header(&sent.head, SESSION), INSTANCE);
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
        let (mut local, server) = serve(200, extra.into(), raw.to_string(), echo);
        assert!(
            local
                .probe(&AtomicBool::new(false))
                .unwrap_err()
                .to_string()
                .contains("eindeutig")
        );
        server.join().unwrap();
    }
    let (mut local, server) = serve(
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
        (429, "session_ending", "endet bald"),
        (502, "output_length_exceeded", "Längenlimit"),
        (502, "content_filtered", "Inhaltsfilter"),
        (502, "invalid_response", "Format"),
        (503, "insufficient_vram", "Grafikspeicher"),
        (503, "", "verfügbar"),
        (504, "", "abgelaufen"),
        (500, "", "bearbeiten"),
    ] {
        let (mut local, server) = serve(
            code,
            format!(
                "Location: http://{}/foreign\r\n",
                other.local_addr().unwrap()
            ),
            json!({"error":{"code":kind,"message":"Geheim","details":CV}}).to_string(),
            true,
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
    local.session = None;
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
        let mut local = client(&listener);
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let handle = thread::spawn(move || local.probe(&stop));
        let (mut conn, _) = listener.accept().unwrap();
        let data = read_request(&conn);
        if headers {
            let id = header(&data.head, REQUEST_ID);
            write!(
                conn,
                "HTTP/1.1 200 OK\r\nX-Request-ID: {id}\r\n{}Content-Length: 2048\r\n\r\n{{",
                profile_headers(32768)
            )
            .unwrap();
        }
        // The request must still be waiting, or the test cancels nothing.
        thread::sleep(Duration::from_millis(150));
        assert!(!handle.is_finished(), "waiting, headers: {headers}");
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
                session: None,
            };
            let mut provider = Provider::Glimmer(local);
            assert!(provider.probe(&cancel)?.contains("Glimmer"));
            let Provider::Glimmer(local) = provider else {
                unreachable!()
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
    } else {
        // The real service signalled shutdown during this last report.
        assert_eq!(client.request_window(), Some(Duration::ZERO));
        assert!(
            client
                .analyze(&ANALYSIS, JOB, Some(CV), &cancel)
                .unwrap_err()
                .is::<AccessRejected>()
        );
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

const PROFILE: &str = concat!(
    "meta-models/Muse-Glimmer-1.5-30B-NVFP4@10be8b0abc62ea899ac715f7d9ad29517b203604",
    ";assistant=29586efd3008f8df8f0c6fd573ec283e3cd85e43",
    ";vllm=0.36.0rc1.dev912+g96f243f7f;kv=nvfp4_swa_fp8;dflash=15;text-json=1"
);
const LLAMA_PROFILE: &str = concat!(
    "meta-models/Muse-Glimmer-1.5-30B-GGUF@916bf4e6737f6e99751310a7d4c569f21da516aa",
    ";file=Muse-Glimmer-1.5-30B-INT4-Q4_K.gguf",
    ";llama.cpp=b13743;kv=f16;dflash=optional;text-json=1"
);
const INSTANCE: &str = "45e7db7a-a220-429d-90b0-a6de47122c96";

fn profile_headers(limit: u32) -> String {
    format!(
        "X-Glimmer-Profile: {PROFILE}\r\nX-Glimmer-Context: {limit}\r\nX-Glimmer-Session: {INSTANCE}\r\nX-Glimmer-Remaining: 600\r\n"
    )
}

#[test]
fn glimmer_probe_requires_one_pinned_profile_context_and_project_session() {
    let ok = response(json!({"ok":true})).to_string();
    let headers = profile_headers(32768);
    for extra in [
        String::new(),
        headers.to_string() + &headers,
        headers.replace("Muse-Glimmer", "OTHER"),
        headers.replace("10be8b0a", "00000000"),
        headers.replace("29586efd", "00000000"),
        headers.replace("g96f243f7f", "g000000000"),
        headers.replace("nvfp4_swa_fp8", "auto"),
        headers.replace("dflash=15", "dflash=1"),
        headers.replace("text-json=1", "text-json=0"),
        headers.replace(INSTANCE, "malformed"),
        headers.replace(INSTANCE, "45e7db7a-a220-129d-90b0-a6de47122c96"),
        headers.replace("32768", "8192"),
    ] {
        let (mut local, server) = serve(200, extra, ok.clone(), true);
        let err = local.probe(&AtomicBool::new(false)).unwrap_err();
        assert!(err.to_string().contains("Profil"), "{err}");
        server.join().unwrap();
    }
    for limit in [32768, 524288] {
        let (mut local, server) = serve(200, profile_headers(limit), ok.clone(), true);
        let msg = local.probe(&AtomicBool::new(false)).unwrap();
        assert!(
            msg.contains(if limit == 32768 { "32.768" } else { "524.288" }),
            "{msg}"
        );
        let data = server.join().unwrap();
        assert!(!data.head.to_lowercase().contains("x-glimmer-session"));
        assert!(!data.head.contains(INSTANCE));
    }
}

#[test]
fn exactly_the_two_fixed_profiles_of_the_service_are_accepted() {
    assert_eq!(PROFILES, [PROFILE, LLAMA_PROFILE]);
    let ok = response(json!({"ok":true})).to_string();
    let headers = profile_headers(32768).replace(PROFILE, LLAMA_PROFILE);
    let (mut local, server) = serve(200, headers.clone(), ok.clone(), true);
    local.probe(&AtomicBool::new(false)).unwrap();
    assert_eq!(local.session.unwrap().profile, LLAMA_PROFILE);
    server.join().unwrap();
    for (good, bad) in [
        ("916bf4e6", "00000000"),
        ("INT4-Q4_K.gguf", "UD-Q4_K_XL.gguf"),
        ("b13743", "b13744"),
        ("kv=f16", "kv=q4_1"),
        ("dflash=optional", "dflash=15"),
        ("text-json=1", "text-json=1;x"),
        ("text-json=1", "text-json=0"),
    ] {
        let extra = headers.replace(good, bad);
        assert_ne!(extra, headers);
        let (mut local, server) = serve(200, extra, ok.clone(), true);
        let error = local.probe(&AtomicBool::new(false)).unwrap_err();
        assert!(error.to_string().contains("Profil"), "{error}");
        assert!(local.session.is_none());
        server.join().unwrap();
    }
}

#[test]
fn a_change_between_the_two_ways_counts_as_another_session() {
    let payload = response(
        json!({"hints":[{"category":"task","job_quote":"Rust","cv_quote":null,"statement":"Geheim"}]}),
    );
    // Even with the same session ID, a reply of the other way is not accepted.
    let extra = profile_headers(32768).replace(PROFILE, LLAMA_PROFILE);
    let (local, server) = serve(200, extra, payload.to_string(), true);
    let error = local
        .analyze(&ANALYSIS, JOB, None, &AtomicBool::new(false))
        .unwrap_err();
    assert!(matches!(
        error.downcast_ref::<AccessRejected>(),
        Some(AccessRejected::Restarted)
    ));
    server.join().unwrap();
    let first = local.session.unwrap();
    let mut second = first.clone();
    assert!(first == second);
    second.profile = PROFILES[1];
    assert!(first != second);
}

#[test]
fn glimmer_uses_a_matching_id_even_for_rejected_or_overloaded_requests() {
    for status in [401, 403, 429, 503] {
        for (extra, echo) in [
            ("", false),
            ("X-Request-ID: other\r\n", false),
            ("X-Request-ID: other\r\n", true),
        ] {
            let (mut local, server) = serve(status, extra.into(), "Geheim".into(), echo);
            let error = local.probe(&AtomicBool::new(false)).unwrap_err();
            let text = error.to_string();
            assert!(
                text.contains("eindeutig") && !text.contains("Geheim"),
                "{text}"
            );
            assert!(error.is::<AccessRejected>());
            server.join().unwrap();
        }
    }
}

#[test]
fn glimmer_text_rejects_another_session_or_context_and_requires_reverification() {
    let payload = response(
        json!({"hints":[{"category":"task","job_quote":"Rust","cv_quote":null,"statement":"Geheim"}]}),
    );
    for (status, extra) in [
        (200, profile_headers(524288)),
        (
            200,
            profile_headers(32768).replace(INSTANCE, "a4d5c1f3-9642-4c8b-9941-e2e1ad96b4e3"),
        ),
        (409, String::new()),
    ] {
        let (local, server) = serve(status, extra, payload.to_string(), true);
        let err = local
            .analyze(&ANALYSIS, JOB, None, &AtomicBool::new(false))
            .unwrap_err();
        assert!(err.is::<AccessRejected>() && !err.to_string().contains("Geheim"));
        let data = server.join().unwrap();
        assert_eq!(header(&data.head, "X-Glimmer-Session"), INSTANCE);
    }
}

#[test]
fn glimmer_explains_length_problems_without_asking_to_shorten_the_originals() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let local = client(&listener);
    let cancel = AtomicBool::new(false);
    let long = "ö".repeat(MAX_INPUT_CHARS + 1);
    let cv = local
        .analyze(&ANALYSIS, JOB, Some(&long), &cancel)
        .unwrap_err()
        .to_string();
    assert!(
        cv.contains("Lebenslauf") && cv.contains("ohne Lebenslauf"),
        "{cv}"
    );
    let job = local
        .analyze(&INTERVIEW, &long, None, &cancel)
        .unwrap_err()
        .to_string();
    assert!(
        job.contains("Stellenanzeige") && job.contains("ohne KI"),
        "{job}"
    );
    let draft = local.tailor(JOB, &long, &cancel).err().unwrap().to_string();
    assert!(
        draft.contains("Lebenslauf") && draft.contains("von Hand"),
        "{draft}"
    );
    assert!(listener.accept().is_err());
    let refused = local_error(StatusCode::PAYLOAD_TOO_LARGE, None);
    assert!(refused.contains("ohne Lebenslauf") && refused.contains("von Hand"));
    assert!(TOO_LONG.contains("von Hand") && !TOO_LONG.contains("kürzen"));
}

#[test]
fn glimmer_refuses_unreliable_or_expiring_probe_lifetimes() {
    let ok = response(json!({"ok":true})).to_string();
    for ttl in [
        "",
        "X-Glimmer-Remaining: 300\r\nX-Glimmer-Remaining: 300\r\n",
        "X-Glimmer-Remaining: -3\r\n",
        "X-Glimmer-Remaining: +380\r\n",
        "X-Glimmer-Remaining: 3601\r\n",
        "X-Glimmer-Remaining: 220\r\n",
        "X-Glimmer-Remaining: 0\r\n",
        "X-Glimmer-Remaining: 230.5\r\n",
    ] {
        let extra = profile_headers(32768).replace("X-Glimmer-Remaining: 600\r\n", "") + ttl;
        let (mut local, server) = serve(200, extra, ok.clone(), true);
        let result = local.probe(&AtomicBool::new(false));
        server.join().unwrap();
        assert!(result.is_err() && local.session.is_none(), "{ttl}");
    }
}

#[test]
fn connection_refusal_and_confirmed_model_loss_require_a_fresh_local_probe() {
    let (local, server) = fixture(
        503,
        json!({"error":{"code":"model_unavailable","message":CV}}),
    );
    let first = local
        .analyze(&ANALYSIS, JOB, Some(CV), &AtomicBool::new(false))
        .unwrap_err();
    server.join().unwrap();
    let mut offline = local;
    offline.test_port = Some(0);
    let next = offline
        .tailor(JOB, CV, &AtomicBool::new(false))
        .err()
        .unwrap();
    for err in [first, next] {
        assert!(
            err.is::<AccessRejected>() && !err.to_string().contains(CV),
            "{err}"
        );
    }
}

#[test]
fn no_private_request_is_started_when_the_local_text_window_closes() -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let mut local = client(&listener);
    expire(&mut local);
    let cancel = AtomicBool::new(false);
    for error in [
        local
            .analyze(&ANALYSIS, JOB, Some(CV), &cancel)
            .unwrap_err(),
        local
            .analyze(&INTERVIEW, JOB, Some(CV), &cancel)
            .unwrap_err(),
        local.tailor(JOB, CV, &cancel).err().unwrap(),
    ] {
        assert!(error.is::<AccessRejected>() && error.to_string().contains("endet bald"));
    }
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    Ok(())
}

#[test]
fn the_probe_accounts_for_time_spent_waiting_and_does_not_extend_a_session() -> Result<()> {
    let headers = profile_headers(32768).replace("Remaining: 600", "Remaining: 240");
    let (mut local, service) = serve(200, headers, response(json!({"ok":true})).to_string(), true);
    let before = Instant::now();
    local.probe(&AtomicBool::new(false))?;
    let tested = local.session.as_ref().unwrap();
    let after = Instant::now();
    let window = Duration::from_secs(57);
    assert!((before + window..=after + window).contains(&tested.deadline()));
    service.join().unwrap();
    Ok(())
}

pub(crate) fn closing_fixture(inner: Value) -> (Glimmer, JoinHandle<Captured>) {
    serve(
        200,
        profile_headers(32768) + "X-Glimmer-Closing: 1\r\n",
        response(inner).to_string(),
        true,
    )
}

pub(crate) fn interrupted_fixture(partial_body: bool) -> (Glimmer, JoinHandle<Captured>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let local = client(&listener);
    let server = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let data = read_request(&socket);
        if partial_body {
            let _ = write!(
                socket,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 400\r\nX-Request-ID: {}\r\n{}\r\nGeheim",
                header(&data.head, REQUEST_ID),
                profile_headers(32768)
            );
        }
        data
    });
    (local, server)
}

#[test]
fn an_ambiguous_closing_signal_cannot_silently_leave_a_session_ready() {
    for signal in [
        "X-Glimmer-Closing: 1\r\n",
        "X-Glimmer-Closing: 0\r\n",
        "X-Glimmer-Closing: 1\r\nX-Glimmer-Closing: 1\r\n",
    ] {
        let (mut local, service) = serve(
            200,
            profile_headers(32768) + signal,
            response(json!({"ok":true})).to_string(),
            true,
        );
        let answer = local.probe(&AtomicBool::new(false));
        service.join().unwrap();
        assert!(answer.unwrap_err().is::<AccessRejected>());
        assert!(local.session.is_none());
    }
}

#[test]
fn each_text_can_reduce_the_window_for_the_same_probe_but_cannot_extend_it() -> Result<()> {
    for seconds in [200, 3200] {
        let headers =
            profile_headers(32768).replace("Remaining: 600", &format!("Remaining: {seconds}"));
        let (local, service) = serve(
            200, headers, response(json!({"hints":[{"category":"task","job_quote":"Sie zählen Pakete.","cv_quote":null,"statement":"Prüftext"}]})).to_string(), true
        );
        let worker = local.clone();
        let initial = local.request_window().unwrap();
        let result = worker.analyze(
            &ANALYSIS,
            "Sie zählen Pakete.",
            None,
            &AtomicBool::new(false),
        )?;
        service.join().unwrap();
        assert!(result.contains("Sie zählen Pakete."));
        let left = local.request_window().unwrap();
        assert!(left <= initial && !left.is_zero());
        if seconds == 200 {
            assert!(left <= Duration::from_secs(17));
        } else {
            assert!(left > Duration::from_secs(400));
        }
        assert!(local == worker);
    }
    Ok(())
}

#[test]
fn closing_also_expires_a_busy_service_but_an_ordinary_busy_response_does_not() {
    for closing in [false, true] {
        let mut headers = profile_headers(32768);
        if closing {
            headers.push_str("X-Glimmer-Closing: 1\r\n");
        }
        let (local, service) = serve(
            429,
            headers,
            json!({"error":{"code":"busy"}}).to_string(),
            true,
        );
        let err = local
            .analyze(&ANALYSIS, JOB, None, &AtomicBool::new(false))
            .unwrap_err();
        service.join().unwrap();
        assert_eq!(err.is::<AccessRejected>(), closing);
    }
}

#[test]
fn closing_expires_at_the_headers_even_when_the_body_is_cancelled() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let local = client(&listener);
    let worker = local.clone();
    let cancel = std::sync::Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    let handle = thread::spawn(move || worker.analyze(&ANALYSIS, JOB, None, &stop));
    let (mut conn, _) = listener.accept().unwrap();
    let data = read_request(&conn);
    let id = header(&data.head, REQUEST_ID);
    write!(conn, "HTTP/1.1 200 OK\r\nX-Request-ID: {id}\r\n{}X-Glimmer-Closing: 1\r\nContent-Length: 2048\r\n\r\n{{", profile_headers(32768)).unwrap();
    let start = Instant::now();
    while local.request_window().is_some_and(|left| !left.is_zero())
        && start.elapsed() < Duration::from_secs(3)
    {
        thread::sleep(Duration::from_millis(5));
    }
    cancel.store(true, Ordering::Relaxed);
    let error = handle.join().unwrap().unwrap_err();
    assert!(error.to_string().contains("Abgebrochen"));
    assert_eq!(local.request_window(), Some(Duration::ZERO));
    let error = local
        .analyze(&ANALYSIS, JOB, None, &AtomicBool::new(false))
        .unwrap_err();
    assert!(matches!(
        error.downcast_ref::<AccessRejected>(),
        Some(AccessRejected::Ending)
    ));
}

#[test]
fn closing_survives_an_oversized_body_or_a_known_model_error() {
    for (status, body, expected) in [
        (
            502,
            json!({"error":{"code":"output_length_exceeded","detail":"Geheim"}}).to_string(),
            TOO_LONG,
        ),
        (200, "x".repeat(MAX_RESPONSE_BYTES as usize + 1), "zu groß"),
    ] {
        let (local, service) = serve(
            status,
            profile_headers(32768) + "X-Glimmer-Closing: 1\r\n",
            body,
            true,
        );
        let error = local
            .analyze(&ANALYSIS, JOB, None, &AtomicBool::new(false))
            .unwrap_err();
        service.join().unwrap();
        assert!(error.to_string().contains(expected), "{error}");
        assert!(!error.to_string().contains("Geheim"));
        if status == 502 {
            assert!(error.is::<AccessRejected>());
        }
        assert_eq!(local.request_window(), Some(Duration::ZERO));
    }
}

#[test]
fn replies_without_a_length_are_complete_and_bounded_or_rejected() {
    let ok = response(json!({"ok":true})).to_string();
    let chunk = |text: &str| format!("{:x}\r\n{text}\r\n", text.len());
    let (start, rest) = ok.split_at(20);
    let whole = chunk(start) + &chunk(rest);
    let large = chunk(&"x".repeat(64 * 1024)).repeat(33);
    let chunked = "Transfer-Encoding: chunked\r\n";
    for (framing, body, expected) in [
        (chunked, whole.clone() + "0\r\n\r\n", None),
        // The connection ends without the final chunk or inside one.
        (chunked, whole, Some("unterbrochen")),
        (chunked, chunk(start) + "ff\r\n{", Some("unterbrochen")),
        // No announced size: stop at the limit, not at the end of the body.
        (chunked, large, Some("zu groß")),
        ("", ok.clone(), None),
        ("", start.to_owned(), Some("eindeutige Textantwort")),
        (
            "",
            "x".repeat(MAX_RESPONSE_BYTES as usize + 1),
            Some("zu groß"),
        ),
        (
            "",
            ok.replacen("\"model\"", "\"model\":\"other\",\"model\"", 1),
            Some("eindeutige Textantwort"),
        ),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut local = client(&listener);
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let id = header(&read_request(&socket).head, REQUEST_ID).to_owned();
            let _ = write!(
                socket,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nX-Request-ID: {id}\r\n{}{framing}\r\n{body}",
                profile_headers(32768)
            );
        });
        let result = local.probe(&AtomicBool::new(false));
        server.join().unwrap();
        assert_eq!(local.session.is_some(), expected.is_none());
        match (result, expected) {
            (Ok(_), None) => {}
            (Err(error), Some(text)) => assert!(error.to_string().contains(text), "{error}"),
            (result, _) => panic!("{result:?} {expected:?}"),
        }
    }
}
