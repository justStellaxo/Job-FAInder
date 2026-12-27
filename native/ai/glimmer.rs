//! Stateless local text requests. No configurable host, redirects, proxy,
//! streaming, tools, shared dialogue, cloud credentials or second attempt.
use super::*;
use crate::sources::check;
use anyhow::ensure;

#[cfg(test)]
mod corpus;
#[cfg(test)]
pub(crate) mod tests;

const MODEL: &str = "glimmer-local";
const OUTPUT_BUDGET: u32 = 4096;
const REQUEST_ID: &str = "X-Request-ID";
const TOO_LONG: &str = "Glimmer hat das Längenlimit der Antwort erreicht. Bitte den Anzeigentext auf den relevanten Abschnitt kürzen und erneut prüfen.";
const FILTERED: &str = "Ein Inhaltsfilter hat die lokale Antwort gestoppt. Du kannst die Unterlagen von Hand bearbeiten.";

/// Only a rejected project credential invalidates a successful probe.
#[derive(Debug)]
pub(crate) struct AccessRejected;

impl std::fmt::Display for AccessRejected {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Glimmer hat den lokalen Zugang für JobFINDER abgelehnt. Bitte den Zugang in den Einstellungen prüfen und „Glimmer testen“ wählen.")
    }
}

impl std::error::Error for AccessRejected {}

/// This project token belongs to the local service alone. It is never saved
/// with a profile. Settings invalidate the probe whenever the token changes.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Glimmer {
    pub token: String,
    pub verified: bool,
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

    pub(super) fn probe(&self, cancel: &AtomicBool) -> Result<String> {
        let body = chat(&probe_body(MODEL), 64);
        let text = self.request(&body, PROBE_TIMEOUT, cancel)?;
        probe_result(MODEL, &text)?;
        Ok("Glimmer ist auf diesem Rechner erreichbar und liefert strukturierte Antworten.".into())
    }

    fn ready(&self) -> Result<()> {
        ensure!(
            self.verified,
            "Bitte zuerst in den Einstellungen die lokale Verbindung zu Glimmer testen."
        );
        Ok(())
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
        let job = check_text(job, "Die Stellenanzeige")?;
        let cv = cv.map(|s| check_text(s, "Der Lebenslauf")).transpose()?;
        let body = chat(&analysis_body(task, MODEL, job, cv), OUTPUT_BUDGET);
        let text = self.request(&body, ANALYZE_TIMEOUT, cancel)?;
        let result = checked_analysis(task, &text, job, cv)?;
        check(cancel)?;
        Ok(result)
    }

    pub(super) fn tailor(&self, job: &str, cv: &str, cancel: &AtomicBool) -> Result<Proposal> {
        self.ready()?;
        check(cancel)?;
        let body = chat(&tailor::body(MODEL, job, cv)?, OUTPUT_BUDGET);
        let text = self.request(&body, ANALYZE_TIMEOUT, cancel)?;
        tailor::checked(&text, job, cv, cancel)
    }

    fn request(&self, body: &Value, timeout: Duration, cancel: &AtomicBool) -> Result<String> {
        check(cancel)?;
        let token = self.token.as_str();
        ensure!(
            (24..=512).contains(&token.len())
                && !token.starts_with("sk-")
                && token.bytes().all(|b| b.is_ascii_graphic()),
            "Bitte den lokalen Zugang für JobFINDER mit 24 bis 512 druckbaren ASCII-Zeichen ohne Leerzeichen eingeben. Ein OpenAI-Schlüssel ist hier ungültig."
        );
        // The worker owns a short-lived runtime. Dropping this single future
        // closes the connection, even while waiting for headers or body data.
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| anyhow!("Die lokale Verbindung konnte nicht vorbereitet werden."))?;
        runtime.block_on(async {
            let mut active = std::pin::pin!(self.exchange(token, body, timeout));
            loop {
                check(cancel)?;
                if let Ok(result) =
                    tokio::time::timeout(Duration::from_millis(50), &mut active).await
                {
                    check(cancel)?;
                    return result;
                }
            }
        })
    }

    async fn exchange(&self, token: &str, body: &Value, timeout: Duration) -> Result<String> {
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
            .map_err(|_| anyhow!("Die lokale Verbindung konnte nicht vorbereitet werden."))?;
        let mut response = client
            .post(self.endpoint())
            .header("X-Project", "jobfainder")
            .header(REQUEST_ID, &id)
            .bearer_auth(token)
            .json(body)
            .send()
            .await
            .map_err(network_error)?;
        let status = response.status();
        if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
            return Err(AccessRejected.into());
        }
        ensure!(
            response.content_length().unwrap_or_default() <= MAX_RESPONSE_BYTES,
            "Die lokale Antwort ist zu groß."
        );
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(network_error)? {
            ensure!(
                chunk.len() <= MAX_RESPONSE_BYTES as usize - bytes.len(),
                "Die lokale Antwort ist zu groß."
            );
            bytes.extend_from_slice(&chunk);
        }
        if status != StatusCode::OK {
            bail!(local_error(status, &bytes));
        }
        let mut ids = response.headers().get_all(REQUEST_ID).iter();
        ensure!(
            ids.next()
                .is_some_and(|got| got.as_bytes() == id.as_bytes())
                && ids.next().is_none(),
            "Die lokale Antwort gehört nicht eindeutig zu dieser Anfrage."
        );
        decode(&bytes)
    }
}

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
            let categories = &schema["schema"]["properties"]["hints"]["items"]["properties"]["category"]["enum"];
            if categories.as_array().is_some_and(|list| list.iter().any(|name| name=="match")) {
                system.push_str(" Nutze match nur bei belegter eigener Erfahrung, gap nur bei fehlendem Nachweis. Wünsche und Lernabsichten sind keine Erfahrung.");
            }
            system.push_str(" Bei einer offenen Regelung frage konkret nach. Keine Kontaktdaten wiedergeben. Fasse dich kurz.");
        }
        Some("tailored_cv") => system.push_str(" Bevorzuge eine kurze Tätigkeitsbeschreibung. Beginnt die Zeile mit „Ich habe“, entferne nur diese beiden Wörter und schreibe den neuen Anfang groß. Behalte die übrigen Wörter und deren Zuordnung bei. Ergänze keine neuen Angaben. Keine doppelten Zeilen ändern."),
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
    let analysis: Analysis = serde_json::from_str(text)
        .map_err(|_| anyhow!("Glimmer hat die Hinweise nicht im vereinbarten Format geliefert."))?;
    grounded::render(task, analysis.hints, job, cv)
}

fn request_id() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|_| anyhow!("Es konnte keine Auftragskennung erstellt werden."))?;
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
        anyhow!("Die Zeit für die lokale Anfrage ist abgelaufen. Bitte Glimmer prüfen.")
    } else if error.is_connect() {
        anyhow!(
            "Glimmer ist nicht erreichbar. Bitte den lokalen Dienst auf diesem Rechner starten."
        )
    } else {
        anyhow!("Die Verbindung zu Glimmer wurde unterbrochen.")
    }
}

fn local_error(status: StatusCode, bytes: &[u8]) -> &'static str {
    let reply: Value = serde_json::from_slice(bytes).unwrap_or_default();
    match (status.as_u16(), reply["error"]["code"].as_str()) {
        (413, _) | (_, Some("context_length_exceeded")) => {
            "Die Texte sind für den verfügbaren Kontext zu lang. Bitte selbst kürzen und erneut prüfen."
        }
        (422, _) | (_, Some("unsupported_schema" | "unsupported_capability")) => {
            "Glimmer unterstützt das benötigte Antwortformat nicht."
        }
        (502, Some("output_length_exceeded")) => TOO_LONG,
        (502, Some("content_filtered")) => FILTERED,
        (502, Some("invalid_response")) => {
            "Glimmer konnte die Antwort nicht im vereinbarten Format abschließen. Du kannst die Unterlagen von Hand bearbeiten."
        }
        (429, _) => "Glimmer ist gerade ausgelastet. Bitte später erneut versuchen.",
        (499, _) => "Der lokale Auftrag wurde abgebrochen.",
        (_, Some("insufficient_vram")) => "Für Glimmer ist zu wenig Grafikspeicher frei.",
        (503, _) => "Das lokale Glimmer-Modell ist nicht verfügbar.",
        (408 | 504, _) => "Die Zeit für die lokale Anfrage ist abgelaufen.",
        (300..=399, _) => "Eine Weiterleitung an ein anderes Ziel wurde verhindert.",
        _ => "Glimmer konnte die lokale Anfrage nicht bearbeiten.",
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
    let response: Reply = serde_json::from_slice(bytes)
        .map_err(|_| anyhow!("Glimmer hat keine eindeutige Textantwort geliefert."))?;
    let [choice] = response.choices;
    ensure!(
        response.model == MODEL && choice.index == 0,
        "Die lokale Modell- oder Antwortkennung stimmt nicht."
    );
    match choice.finish_reason.as_str() {
        "stop" => {}
        "length" => bail!(TOO_LONG),
        "content_filter" => bail!(FILTERED),
        _ => bail!("Glimmer hat die Antwort nicht vollständig abgeschlossen."),
    }
    let message = choice.message;
    ensure!(
        message.role == "assistant"
            && message.refusal.is_none()
            && message.function_call.is_none()
            && message.tool_calls.is_none_or(|calls| calls.is_empty())
            && !message.content.trim().is_empty(),
        "Die lokale Antwort ist leer, abgelehnt oder enthält einen Werkzeugaufruf."
    );
    Ok(message.content)
}
