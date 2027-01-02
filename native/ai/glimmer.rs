//! Stateless local text requests. No configurable host, redirects, proxy,
//! streaming, tools, shared dialogue, cloud credentials or second attempt.
use super::*;
use crate::sources::check;
use anyhow::ensure;
use std::{
    sync::{Arc, Mutex},
    time::Instant,
};

#[cfg(test)]
mod corpus;
#[cfg(test)]
pub(crate) mod tests;

const MODEL: &str = "glimmer-local";
const OUTPUT_BUDGET: u32 = 4096;
const REQUEST_ID: &str = "X-Request-ID";
const TOO_LONG: &str = "Glimmer hat das Längenlimit der Antwort erreicht. Die unvollständige Antwort wurde verworfen. Du kannst deine Unterlagen von Hand bearbeiten.";
const FILTERED: &str = "Ein Inhaltsfilter hat die lokale Antwort gestoppt. Du kannst die Unterlagen von Hand bearbeiten.";

// Bind each result to the tested release as well as the per-project service
// instance. These headers identify a configuration on a trusted local machine.
// They do not authenticate an arbitrary process that can listen on loopback.
const SESSION: &str = "X-Glimmer-Session";
const CLOSING: &str = "X-Glimmer-Closing";
const CLEANUP_SECONDS: u64 = 3;
const TEXT_WINDOW: u64 = ANALYZE_TIMEOUT.as_secs() + CLEANUP_SECONDS;
const PROBE_WINDOW: u64 = PROBE_TIMEOUT.as_secs() + TEXT_WINDOW;
/// The two ways to run the bundled service, vLLM and llama.cpp. Nothing else is accepted.
const PROFILES: [&str; 2] = [
    concat!(
        "meta-models/Muse-Glimmer-1.5-30B-NVFP4@10be8b0abc62ea899ac715f7d9ad29517b203604",
        ";assistant=29586efd3008f8df8f0c6fd573ec283e3cd85e43",
        ";vllm=0.36.0rc1.dev912+g96f243f7f;kv=nvfp4_swa_fp8;dflash=15;text-json=1"
    ),
    concat!(
        "meta-models/Muse-Glimmer-1.5-30B-GGUF@916bf4e6737f6e99751310a7d4c569f21da516aa",
        ";file=Muse-Glimmer-1.5-30B-INT4-Q4_K.gguf",
        ";llama.cpp=b13743;kv=f16;dflash=optional;text-json=1"
    ),
];

#[derive(Clone)]
pub(crate) struct Session {
    id: String,
    /// One of `PROFILES`. A reply from the other way never continues this session.
    profile: &'static str,
    context: u32,
    /// Last possible start of a new text request. Retain the binding for
    /// already admitted work, including a preview the applicant is editing.
    accept_until: Arc<Mutex<Instant>>,
}

// A worker, an open preview and the UI share the deadline of one probe.
// A new probe gets a separate deadline even if it contacts the same service.
impl PartialEq for Session {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.profile == other.profile
            && self.context == other.context
            && Arc::ptr_eq(&self.accept_until, &other.accept_until)
    }
}

impl Eq for Session {}

impl Session {
    fn deadline(&self) -> Instant {
        self.accept_until
            .lock()
            .map_or_else(|_| Instant::now(), |time| *time)
    }

    fn shorten(&self, limit: Instant) {
        if let Ok(mut time) = self.accept_until.lock() {
            *time = (*time).min(limit);
        }
    }
}

fn single_header<'a>(
    headers: &'a reqwest::header::HeaderMap,
    key: &'static str,
) -> Option<&'a str> {
    let mut values = headers.get_all(key).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

fn session(headers: &reqwest::header::HeaderMap, sent: Instant, probe: bool) -> Result<Session> {
    static UUID: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$")
            .unwrap()
    });
    let context = match single_header(headers, "X-Glimmer-Context") {
        Some("32768") => 32768,
        Some("524288") => 524288,
        _ => return Err(AccessRejected::Profile.into()),
    };
    let id = single_header(headers, SESSION)
        .filter(|s| UUID.is_match(s))
        .ok_or(AccessRejected::Profile)?;
    let profile = single_header(headers, "X-Glimmer-Profile")
        .and_then(|name| PROFILES.into_iter().find(|known| *known == name))
        .ok_or(AccessRejected::Profile)?;
    // The server reports whole seconds at admission. Count them from
    // before transmission to avoid extending the window by network latency.
    let remaining = single_header(headers, "X-Glimmer-Remaining")
        .filter(|s| s.len() <= 4 && s.bytes().all(|c| c.is_ascii_digit()))
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|seconds| *seconds <= 3600)
        .ok_or(AccessRejected::Profile)?;
    let accept_until = sent + Duration::from_secs(remaining.saturating_sub(TEXT_WINDOW));
    if remaining < TEXT_WINDOW
        || probe && (remaining < PROBE_WINDOW || accept_until <= Instant::now())
    {
        return Err(AccessRejected::Ending.into());
    }
    Ok(Session {
        id: id.into(),
        profile,
        context,
        accept_until: Arc::new(Mutex::new(accept_until)),
    })
}

/// Invalidate the probe on a rejected credential or an ambiguous binding.
/// A busy service with a matching request ID can keep its existing session.
#[derive(Debug)]
pub(crate) enum AccessRejected {
    Credential,
    Request,
    Profile,
    Restarted,
    Offline,
    Disconnected,
    Timeout,
    Unavailable,
    Ending,
    Closing(&'static str),
}

impl std::fmt::Display for AccessRejected {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let reason = match self {
            Self::Credential => {
                "Glimmer hat den Zugang für JobFINDER abgelehnt. Prüfe deinen lokalen Zugang."
            }
            Self::Request => "Die lokale Antwort gehört nicht eindeutig zu dieser Anfrage.",
            Self::Profile => {
                "Das Glimmer-Profil ist unbekannt. Prüfe Modell, Laufzeit und Kontext."
            }
            Self::Offline => "Glimmer ist nicht erreichbar. Starte den lokalen Dienst.",
            Self::Disconnected => "Die Verbindung zu Glimmer wurde unterbrochen.",
            Self::Timeout => {
                "Die Zeit für die lokale Anfrage ist abgelaufen. Bitte Glimmer prüfen."
            }
            Self::Unavailable => "Das lokale Glimmer-Modell ist nicht verfügbar. Prüfe den Dienst.",
            Self::Closing(reason) => return write!(out, "{reason} {}", Self::Ending),
            Self::Ending => {
                "Die Glimmer-Sitzung endet bald oder ist schon beendet. Starte eine neue Sitzung."
            }
            Self::Restarted => "Die lokale Glimmer-Sitzung hat sich geändert.",
        };
        write!(
            out,
            "{reason} Wähle bei der Stelle oder in den Einstellungen „Glimmer testen“."
        )
    }
}

impl std::error::Error for AccessRejected {}

/// This project token belongs to the local service alone. It is never saved
/// with a profile. Settings invalidate the probe whenever the token changes.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Glimmer {
    pub token: String,
    pub(crate) session: Option<Session>,
    #[cfg(test)]
    pub(crate) test_port: Option<u16>,
}

impl Glimmer {
    fn endpoint(&self) -> String {
        let port = 8000;
        #[cfg(test)]
        let port = self.test_port.unwrap_or(port);
        format!("http://127.0.0.1:{port}/v1/chat/completions")
    }

    pub(super) fn probe(&mut self, cancel: &AtomicBool) -> Result<String> {
        self.session = None;
        let body = chat(&probe_body(MODEL), 64);
        let (text, session) = self.request(&body, PROBE_TIMEOUT, cancel)?;
        probe_result(MODEL, &text)?;
        let limit = if session.context == 32768 {
            "32.768"
        } else {
            "524.288"
        };
        self.session = Some(session);
        Ok(format!(
            "Glimmer lokal bereit. Bis zu {limit} Token mit Antwort."
        ))
    }

    pub(crate) fn request_window(&self) -> Option<Duration> {
        self.session
            .as_ref()
            .map(|session| session.deadline().saturating_duration_since(Instant::now()))
    }

    fn ready(&self) -> Result<()> {
        match self.request_window() {
            None => {
                bail!(tr!(
                    "Select “Test Glimmer” on the job page or in Settings first.",
                    "Wähle zuerst bei der Stelle oder in den Einstellungen „Glimmer testen“."
                ))
            }
            Some(left) if left.is_zero() => Err(AccessRejected::Ending.into()),
            Some(_) => Ok(()),
        }
    }

    pub(super) fn analyze(
        &self,
        task: &Task,
        job: &str,
        cv: Option<&str>,
        cancel: &AtomicBool,
    ) -> Result<String> {
        self.ready()?;
        check(cancel)?;
        let job = check_text(job, "Die Stellenanzeige").map_err(|e| {
            anyhow!("{e} Du kannst die Stelle ohne KI mit deinem Profil abgleichen.")
        })?;
        let cv = cv
            .map(|s| check_text(s, "Der Lebenslauf"))
            .transpose()
            .map_err(|e| anyhow!("{e} Du kannst die Anzeige auch ohne Lebenslauf auswerten."))?;
        let body = chat(&analysis_body(task, MODEL, job, cv), OUTPUT_BUDGET);
        let (text, _) = self.request(&body, ANALYZE_TIMEOUT, cancel)?;
        let result = checked_analysis(task, &text, job, cv)?;
        check(cancel)?;
        Ok(result)
    }

    pub(super) fn tailor(&self, job: &str, cv: &str, cancel: &AtomicBool) -> Result<Proposal> {
        self.ready()?;
        check(cancel)?;
        let inputs = tailor::body(MODEL, job, cv)
            .map_err(|e| anyhow!("{e} Du kannst deinen Stellenentwurf von Hand bearbeiten."))?;
        let body = chat(&inputs, OUTPUT_BUDGET);
        let (text, _) = self.request(&body, ANALYZE_TIMEOUT, cancel)?;
        tailor::checked(&text, job, cv, cancel)
    }

    fn request(
        &self,
        body: &Value,
        timeout: Duration,
        cancel: &AtomicBool,
    ) -> Result<(String, Session)> {
        check(cancel)?;
        let token = self.token.as_str();
        ensure!(
            (24..=512).contains(&token.len())
                && !token.starts_with("sk-")
                && token.bytes().all(|b| b.is_ascii_graphic()),
            tr!(
                "Enter local JobFINDER credentials using 24–512 printable ASCII characters without spaces. OpenAI keys are invalid here.",
                "Bitte den lokalen Zugang für JobFINDER mit 24 bis 512 druckbaren ASCII-Zeichen ohne Leerzeichen eingeben. Ein OpenAI-Schlüssel ist hier ungültig."
            )
        );
        until_cancelled(self.exchange(token, body, timeout), cancel).unwrap_or_else(|| {
            Err(anyhow!(tr!(
                "Could not prepare local connection.",
                "Die lokale Verbindung konnte nicht vorbereitet werden."
            )))
        })
    }

    async fn exchange(
        &self,
        token: &str,
        body: &Value,
        timeout: Duration,
    ) -> Result<(String, Session)> {
        let id = request_id()?;
        let client = reqwest::Client::builder()
            .no_proxy()
            .http1_only()
            .no_gzip()
            .redirect(Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(15))
            .timeout(timeout)
            .build()
            .map_err(|_| {
                anyhow!(tr!(
                    "Could not prepare local connection.",
                    "Die lokale Verbindung konnte nicht vorbereitet werden."
                ))
            })?;
        let mut request = client
            .post(self.endpoint())
            .header("X-Project", "jobfainder")
            .header(REQUEST_ID, &id)
            .bearer_auth(token);
        if let Some(active) = &self.session {
            request = request.header(SESSION, &active.id);
        }
        let request = request.json(body);
        let sent = Instant::now();
        if self
            .session
            .as_ref()
            .is_some_and(|active| active.deadline() <= Instant::now())
        {
            return Err(AccessRejected::Ending.into());
        }
        let mut response = request.send().await.map_err(network_error)?;
        if single_header(response.headers(), REQUEST_ID) != Some(&id) {
            return Err(AccessRejected::Request.into());
        }
        let status = response.status();
        let closing = response.headers().contains_key(CLOSING);
        if closing && let Some(active) = &self.session {
            // The body may be oversized, cancelled or lost. Share the
            // shutdown immediately with this probe's UI and other readers.
            active.shorten(sent);
        }
        if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
            return Err(AccessRejected::Credential.into());
        }
        if status == StatusCode::CONFLICT {
            return Err(AccessRejected::Restarted.into());
        }
        if closing {
            if single_header(response.headers(), CLOSING) != Some("1") {
                return Err(AccessRejected::Profile.into());
            }
            if self.session.is_none() {
                return Err(AccessRejected::Ending.into());
            }
        }
        ensure!(
            response.content_length().unwrap_or_default() <= MAX_RESPONSE_BYTES,
            tr!(
                "Local response too large.",
                "Die lokale Antwort ist zu groß."
            )
        );
        let received = if status == StatusCode::OK {
            let session = session(response.headers(), sent, self.session.is_none())?;
            if let Some(active) = &self.session {
                if active.id != session.id
                    || active.profile != session.profile
                    || active.context != session.context
                {
                    return Err(AccessRejected::Restarted.into());
                }
                // A reply cannot renew access, even if it is the last
                // valid one received before shutdown.
                active.shorten(session.deadline());
            }
            Some(session)
        } else {
            None
        };
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(network_error)? {
            ensure!(
                chunk.len() <= MAX_RESPONSE_BYTES as usize - bytes.len(),
                tr!(
                    "Local response too large.",
                    "Die lokale Antwort ist zu groß."
                )
            );
            bytes.extend_from_slice(&chunk);
        }
        let Some(received) = received else {
            let reply: Value = serde_json::from_slice(&bytes).unwrap_or_default();
            let code = reply["error"]["code"].as_str();
            if status == StatusCode::TOO_MANY_REQUESTS && code == Some("session_ending") {
                return Err(AccessRejected::Ending.into());
            }
            if status == StatusCode::SERVICE_UNAVAILABLE && code == Some("model_unavailable") {
                return Err(AccessRejected::Unavailable.into());
            }
            let reason = local_error(status, code);
            if closing {
                return Err(AccessRejected::Closing(reason).into());
            }
            bail!(reason);
        };
        Ok((decode(&bytes)?, received))
    }
}

/// Compared with two other wordings on fictional bullets. The examples are
/// not part of those cases, see `ai::glimmer::corpus::bullets`.
const TAILORING: &str = " Bevorzuge eine kurze Tätigkeitsbeschreibung. Beginnt die Zeile mit „Ich habe“, entferne nur \
diese beiden Wörter und schreibe den neuen Anfang groß. Behalte die übrigen Wörter und deren \
Zuordnung bei. Für andere Zeilen sind nur zwei Änderungen erlaubt. Erstens: Nennt die Zeile \
mehrere Tätigkeiten, stelle die zu job passende samt ihrem eigenen Verb an den Anfang. Sucht \
job jemanden zum Servieren, wird aus „Tische gedeckt und Getränke serviert“ „Getränke serviert \
und Tische gedeckt“. Zweitens: Hat die Station über der Zeile ein Enddatum, wird aus \
„Gestaltung von Plakaten“ „Plakate gestaltet“. Bei „seit“ oder ohne Zeitraum bleibt es bei \
„Gestaltung von Plakaten“. Lass kein Verb und keine Einschränkung weg. Jedes Hauptwort behält \
Einzahl oder Mehrzahl aus cv, auch wenn job eine andere Form nennt. Ergänze keine neuen \
Angaben. Keine doppelten Zeilen ändern. Bliebe eine Zeile gleich, nimm sie nicht in edits auf.";

/// Map only the shared task fields. The local service does not receive
/// Responses-specific switches or any external provider configuration.
fn chat(source: &Value, budget: u32) -> Value {
    let schema = &source["text"]["format"];
    let mut system = source["instructions"]
        .as_str()
        .unwrap()
        .replace("Höchstens 24 ", "Höchstens 8 ")
        .replace(
            "Angaben aus cv sind unbestätigte Textstellen.",
            "Zitiere die Angaben aus dem eigenen Lebenslauf unverändert.",
        );
    match schema["name"].as_str() {
        Some("job_hints") => {
            system.push_str(" Wähle die wichtigsten belegbaren Punkte aus. Zitiere jeweils den ganzen Satz einschließlich Einschränkungen. Ein Wunsch ist keine Pflicht. Verneinungen, Alternativen und Obergrenzen beibehalten.");
            let categories =
                &schema["schema"]["properties"]["hints"]["items"]["properties"]["category"]["enum"];
            if categories
                .as_array()
                .is_some_and(|list| list.iter().any(|name| name == "match"))
            {
                system.push_str(" Nutze match nur bei belegter eigener Erfahrung, gap nur bei fehlendem Nachweis. Wünsche und Lernabsichten sind keine Erfahrung.");
            }
            system.push_str(" Bei einer offenen Regelung frage konkret nach. Keine Kontaktdaten wiedergeben. Fasse dich kurz.");
        }
        Some("tailored_cv") => system.push_str(TAILORING),
        _ => {}
    }
    json!({
        "model": MODEL, "stream":false,"n":1, "temperature":0, "max_tokens":budget,
        "messages":[{"role":"system","content":system},{"role":"user","content":source["input"]}],
        "response_format":{"type":"json_schema","json_schema":{
            "name":schema["name"],"strict":true,"schema":schema["schema"]
        }}
    })
}

fn checked_analysis(task: &Task, text: &str, job: &str, cv: Option<&str>) -> Result<String> {
    let analysis: Analysis = serde_json::from_str(text).map_err(|_| {
        anyhow!(tr!(
            "Glimmer returned instructions in an unexpected format.",
            "Glimmer hat die Hinweise nicht im vereinbarten Format geliefert."
        ))
    })?;
    grounded::render(task, analysis.hints, job, cv)
}

fn request_id() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| {
        anyhow!(tr!(
            "Could not create request ID.",
            "Es konnte keine Auftragskennung erstellt werden."
        ))
    })?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let s = format!("{:032x}", u128::from_be_bytes(bytes));
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &s[..8],
        &s[8..12],
        &s[12..16],
        &s[16..20],
        &s[20..]
    ))
}

fn network_error(error: reqwest::Error) -> anyhow::Error {
    if error.is_timeout() {
        AccessRejected::Timeout.into()
    } else if error.is_connect() {
        AccessRejected::Offline.into()
    } else {
        AccessRejected::Disconnected.into()
    }
}

fn local_error(status: StatusCode, code: Option<&str>) -> &'static str {
    match (status.as_u16(), code) {
        (413, _) | (_, Some("context_length_exceeded")) => {
            tr!(
                "Text too long for Glimmer. Keep your originals. Analyze the listing without a resume or edit your documents manually.",
                "Die Texte sind für Glimmer zu lang. Du musst die Originale nicht kürzen. Du kannst die Anzeige ohne Lebenslauf auswerten oder deine Unterlagen von Hand bearbeiten."
            )
        }
        (422, _) | (_, Some("unsupported_schema" | "unsupported_capability")) => {
            tr!(
                "Glimmer does not support the required response format.",
                "Glimmer unterstützt das benötigte Antwortformat nicht."
            )
        }
        (502, Some("output_length_exceeded")) => TOO_LONG,
        (502, Some("content_filtered")) => FILTERED,
        (502, Some("invalid_response")) => {
            tr!(
                "Glimmer could not finish in the required format. You can edit documents manually.",
                "Glimmer konnte die Antwort nicht im vereinbarten Format abschließen. Du kannst die Unterlagen von Hand bearbeiten."
            )
        }
        (429, _) => tr!(
            "Glimmer is busy. Try again later.",
            "Glimmer ist gerade ausgelastet. Bitte später erneut versuchen."
        ),
        (499, _) => tr!(
            "Local task canceled.",
            "Der lokale Auftrag wurde abgebrochen."
        ),
        (_, Some("insufficient_vram")) => tr!(
            "Insufficient graphics memory for Glimmer.",
            "Für Glimmer ist zu wenig Grafikspeicher frei."
        ),
        (503, _) => tr!(
            "Local Glimmer model unavailable.",
            "Das lokale Glimmer-Modell ist nicht verfügbar."
        ),
        (408 | 504, _) => tr!(
            "Local request timed out.",
            "Die Zeit für die lokale Anfrage ist abgelaufen."
        ),
        (300..=399, _) => tr!(
            "Prevented a redirect to another destination.",
            "Eine Weiterleitung an ein anderes Ziel wurde verhindert."
        ),
        _ => tr!(
            "Glimmer could not process the local request.",
            "Glimmer konnte die lokale Anfrage nicht bearbeiten."
        ),
    }
}

// Decode typed fields before parsing the inner object. A duplicate content,
// model or choice index must not silently win. Ignore usage/timing metadata.
#[derive(Deserialize)]
struct Reply {
    model: String,
    choices: [Choice; 1],
}
#[derive(Deserialize)]
struct Choice {
    index: u32,
    finish_reason: String,
    message: Message,
}
#[derive(Deserialize)]
struct Message {
    role: String,
    content: String,
    refusal: Option<Value>,
    tool_calls: Option<Vec<Value>>,
    function_call: Option<Value>,
}

fn decode(bytes: &[u8]) -> Result<String> {
    let response: Reply = serde_json::from_slice(bytes).map_err(|_| {
        anyhow!(tr!(
            "Glimmer did not return a single text response.",
            "Glimmer hat keine eindeutige Textantwort geliefert."
        ))
    })?;
    let [choice] = response.choices;
    ensure!(
        response.model == MODEL && choice.index == 0,
        tr!(
            "Invalid local model or response ID.",
            "Die lokale Modell- oder Antwortkennung stimmt nicht."
        )
    );
    match choice.finish_reason.as_str() {
        "stop" => {}
        "length" => bail!(TOO_LONG),
        "content_filter" => bail!(FILTERED),
        _ => bail!(tr!(
            "Glimmer returned an incomplete response.",
            "Glimmer hat die Antwort nicht vollständig abgeschlossen."
        )),
    }
    let message = choice.message;
    ensure!(
        message.role == "assistant"
            && message.refusal.is_none()
            && message.function_call.is_none()
            && message.tool_calls.is_none_or(|calls| calls.is_empty())
            && !message.content.trim().is_empty(),
        tr!(
            "Local response empty, refused or contains a tool call.",
            "Die lokale Antwort ist leer, abgelehnt oder enthält einen Werkzeugaufruf."
        )
    );
    Ok(message.content)
}
