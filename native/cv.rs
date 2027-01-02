//! Local CV import, skill evidence and export. Nothing in here uses the network.

use crate::{documents, model::negated};
use anyhow::{Context, Result, bail};
use quick_xml::{
    Reader, XmlVersion,
    escape::{escape, resolve_predefined_entity},
    events::{BytesStart, Event},
};
use regex::Regex;
use serde::de::DeserializeOwned;
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{Cursor, Read, Write},
    ops::Range,
    path::Path,
    process::{Command, Stdio},
    sync::{LazyLock, mpsc},
    thread,
    time::Duration,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

mod departments;
#[cfg(test)]
mod everyday;
pub mod profile_text;
mod recruiting;
pub(crate) use recruiting::own_work_after_recruiting;

const MAX_FILE: u64 = 20 * 1024 * 1024;
const MAX_XML: u64 = 20 * 1024 * 1024;
const MAX_TEXT: usize = 2 * 1024 * 1024;
const MAX_DEPTH: usize = 512;
const PDF_TIMEOUT: Duration = Duration::from_secs(30);
/// Command line flag of the child process that parses one PDF.
pub const PDF_WORKER: &str = "--read-pdf";
const PDF_DONE: &[u8] = b"\x01jobfinder-pdf:";
const TEXT: u8 = b't';
const CHECK: u8 = b'c';

// ---------------------------------------------------------------- Import

/// Text and optional original from a single read of the selected file.
pub struct Resume {
    pub text: String,
    pub original: Option<(String, Vec<u8>)>,
    pub too_large: bool,
}

#[cfg(test)]
pub fn read(path: &Path) -> Result<String> {
    Ok(import(path)?.text)
}

/// Supports TXT, Markdown, DOCX and text-based PDF.
pub fn import(path: &Path) -> Result<Resume> {
    if !matches!(
        extension(path).as_str(),
        "txt" | "text" | "md" | "markdown" | "docx" | "pdf"
    ) {
        bail!(tr!(
            "Unsupported format. Use TXT, MD, DOCX or PDF.",
            "Nicht unterstütztes Format. Möglich sind TXT, MD, DOCX und PDF."
        ));
    }
    let meta = fs::metadata(path).context(tr!(
        "Could not open file.",
        "Die Datei konnte nicht geöffnet werden."
    ))?;
    if !meta.is_file() {
        bail!(tr!("Path is not a file.", "Der Pfad ist keine Datei."));
    }
    let file = File::open(path).context(tr!(
        "Could not open file.",
        "Die Datei konnte nicht geöffnet werden."
    ))?;
    read_resume(path, file)
}

/// The path only supplies the name and format. The file may have been
/// replaced by the time the PDF worker finishes extracting the text.
fn read_resume(path: &Path, file: impl Read) -> Result<Resume> {
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .context(tr!(
            "Could not read file.",
            "Die Datei konnte nicht gelesen werden."
        ))?;
    if bytes.len() as u64 > MAX_FILE {
        bail!(tr!(
            "File exceeds 20 MB.",
            "Die Datei ist größer als 20 MB."
        ));
    }
    let kind = extension(path);
    let too_large = matches!(kind.as_str(), "pdf" | "docx") && bytes.len() > documents::MAX_FILE;
    let original = documents::original_bytes(path, &bytes);
    let text = match kind.as_str() {
        "docx" => normalize(&read_docx(&bytes)?),
        "pdf" => normalize(&read_pdf(bytes)?),
        _ => normalize(&decode_text(&bytes)?),
    };
    if text.len() > MAX_TEXT {
        bail!(tr!(
            "Resume text exceeds 2 MB.",
            "Der Text ist für einen Lebenslauf zu lang (höchstens 2 MB)."
        ));
    }
    if !text.chars().any(char::is_alphanumeric) {
        bail!(if kind == "pdf" {
            tr!(
                "No readable text in this PDF. Scanned PDFs requiring OCR are unsupported.",
                "Das PDF enthält keinen lesbaren Text. Gescannte PDFs (OCR) werden nicht unterstützt."
            )
        } else {
            tr!(
                "File contains no readable text.",
                "Die Datei enthält keinen lesbaren Text."
            )
        });
    }
    Ok(Resume {
        text,
        original,
        too_large,
    })
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase()
}

pub fn decode_text(bytes: &[u8]) -> Result<String> {
    let utf16 = |unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| unit(*pair))
            .collect();
        String::from_utf16(&units).context(tr!(
            "Corrupt UTF-16 file.",
            "Die UTF-16-Datei ist beschädigt."
        ))
    };
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return utf16(u16::from_le_bytes);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return utf16(u16::from_be_bytes);
    }
    if bytes.contains(&0) {
        bail!(tr!(
            "Expected a text file.",
            "Die Datei ist keine Textdatei."
        ));
    }
    Ok(match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|b| windows_1252(*b)).collect(),
    })
}

pub fn windows_1252(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9F => HIGH[usize::from(byte) - 0x80],
        _ => char::from(byte),
    }
}

/// Unifies line breaks, blanks and typical PDF glyphs but never changes wording.
pub fn normalize(text: &str) -> String {
    const COMPOSED: [(&str, &str); 12] = [
        ("a\u{308}", "ä"),
        ("o\u{308}", "ö"),
        ("u\u{308}", "ü"),
        ("A\u{308}", "Ä"),
        ("O\u{308}", "Ö"),
        ("U\u{308}", "Ü"),
        ("e\u{301}", "é"),
        ("ﬃ", "ffi"),
        ("ﬄ", "ffl"),
        ("ﬀ", "ff"),
        ("ﬁ", "fi"),
        ("ﬂ", "fl"),
    ];
    let mut clean = String::with_capacity(text.len());
    for c in text.replace("\r\n", "\n").chars() {
        match c {
            '\r' | '\u{b}' | '\u{c}' | '\u{2028}' | '\u{2029}' => clean.push('\n'),
            '\u{a0}' | '\u{202f}' | '\u{2007}' => clean.push(' '),
            '\u{f0b7}' | '\u{f0a7}' => clean.push('•'),
            '\u{feff}' | '\u{ad}' | '\u{200b}' => {}
            '\n' | '\t' => clean.push(c),
            c if c.is_control() => {}
            c => clean.push(c),
        }
    }
    for (from, to) in COMPOSED {
        if clean.contains(from) {
            clean = clean.replace(from, to);
        }
    }
    let mut out = String::with_capacity(clean.len());
    let mut blank = false;
    for line in clean.lines().map(str::trim_end) {
        if line.is_empty() {
            blank = !out.is_empty();
            continue;
        }
        if !out.is_empty() {
            out.push_str(if blank { "\n\n" } else { "\n" });
        }
        out.push_str(line);
        blank = false;
    }
    out
}

/// Number of pages of a PDF that can become part of an application.
pub fn check_pdf(bytes: Vec<u8>) -> Result<usize> {
    let pages: Result<usize, String> = pdf_process(CHECK, bytes)?;
    pages.map_err(anyhow::Error::msg)
}

fn read_pdf(bytes: Vec<u8>) -> Result<String> {
    let Some(pages): Option<Vec<String>> = pdf_process(TEXT, bytes)? else {
        bail!(tr!(
            "Cannot read PDF. It may be damaged or password-protected.",
            "Das PDF konnte nicht gelesen werden. Es ist beschädigt oder passwortgeschützt."
        ))
    };
    let mut out = String::new();
    for page in pages {
        let mut marker = false;
        for line in page.lines() {
            let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
            if marker && line.is_empty() {
                continue;
            }
            out.push_str(&line);
            // Bullets are often extracted as a line of their own.
            marker = matches!(line.as_str(), "•" | "▪" | "●" | "■" | "◦" | "\u{f0b7}");
            out.push(if marker { ' ' } else { '\n' });
        }
        out.push_str("\n\n");
    }
    Ok(out)
}

fn pdf_process<T: DeserializeOwned>(task: u8, bytes: Vec<u8>) -> Result<T> {
    if !bytes.windows(5).take(1024).any(|w| w == b"%PDF-") {
        bail!(tr!("Invalid PDF.", "Die Datei ist kein gültiges PDF."));
    }
    // The parser can panic, hang, exhaust memory or overflow the stack on broken
    // files. The last two would end the app, so it runs in its own process.
    let mut child = pdf_command()?
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context(tr!(
            "Could not start PDF import.",
            "Der PDF-Import konnte nicht gestartet werden."
        ))?;
    let (input, output) = (child.stdin.take(), child.stdout.take());
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        input.map(|mut pipe| {
            pipe.write_all(&[task])
                .and_then(|()| pipe.write_all(&bytes))
        })
    });
    thread::spawn(move || {
        let mut data = Vec::new();
        if let Some(pipe) = output {
            let _ = pipe.take(4 * MAX_TEXT as u64).read_to_end(&mut data);
        }
        let _ = tx.send(data);
    });
    let reply = rx.recv_timeout(PDF_TIMEOUT);
    let _ = child.kill();
    let _ = child.wait();
    let Ok(reply) = reply else {
        bail!(tr!(
            "Reading the PDF took too long.",
            "Das Lesen des PDFs dauerte zu lange."
        ));
    };
    let start = reply.windows(PDF_DONE.len()).position(|w| w == PDF_DONE);
    start
        .and_then(|at| serde_json::from_slice(&reply[at + PDF_DONE.len()..]).ok())
        .context(tr!(
            "Cannot process PDF. It may be damaged or too complex.",
            "Das PDF konnte nicht verarbeitet werden. Es ist beschädigt oder zu komplex."
        ))
}

fn pdf_command() -> Result<Command> {
    let mut command = Command::new(std::env::current_exe()?);
    #[cfg(not(test))]
    command.arg(PDF_WORKER);
    #[cfg(test)]
    command
        .args(["--exact", "cv::tests::pdf_process", "--nocapture"])
        .env("JOBFINDER_PDF_TEST", PDF_WORKER);
    Ok(command)
}

/// Child process: reads a task and one PDF from stdin and writes the result as JSON to stdout,
/// `null` for an unreadable file. Prints no details, they could quote the document.
pub fn pdf_worker() -> ! {
    let parse = || -> Option<()> {
        let mut bytes = Vec::new();
        std::io::stdin().read_to_end(&mut bytes).ok()?;
        let (task, pdf) = bytes.split_first()?;
        let reply = if *task == CHECK {
            serde_json::to_vec(&documents::pages(pdf).map_err(|e| e.to_string()))
        } else {
            serde_json::to_vec(&pdf_extract::extract_text_from_mem_by_pages(pdf).ok())
        };
        let mut out = std::io::stdout().lock();
        out.write_all(PDF_DONE).ok()?;
        out.write_all(&reply.ok()?).ok()?;
        out.flush().ok()
    };
    let done = with_stack(parse).flatten();
    std::process::exit(i32::from(done.is_none()))
}

/// Deeply nested but valid documents need more stack than other threads have. A panic is `None`.
pub fn with_stack<T: Send>(task: impl FnOnce() -> T + Send) -> Option<T> {
    thread::scope(|scope| {
        thread::Builder::new()
            .stack_size(32 * 1024 * 1024)
            .spawn_scoped(scope, task)
            .ok()?
            .join()
            .ok()
    })
}

fn read_docx(bytes: &[u8]) -> Result<String> {
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        bail!(tr!(
            "Word file is password-protected or in the old DOC format. Save as DOCX without a password.",
            "Die Word-Datei ist passwortgeschützt oder im alten DOC-Format. Bitte als DOCX ohne Passwort speichern."
        ));
    }
    let mut zip = ZipArchive::new(Cursor::new(bytes))
        .context(tr!("Invalid DOCX.", "Die Datei ist kein gültiges DOCX."))?;
    let mut budget = MAX_XML;
    let types = zip_text(&mut zip, "[Content_Types].xml", &mut budget)?;
    let mut main = None;
    let mut headers = Vec::new();
    let mut reader = Reader::from_str(&types);
    loop {
        match reader
            .read_event()
            .context(tr!("Damaged DOCX.", "Das DOCX ist beschädigt."))?
        {
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == b"Override" => {
                let kind = attribute(&e, b"ContentType").unwrap_or_default();
                let Some(part) = attribute(&e, b"PartName") else {
                    continue;
                };
                let part = part.trim_start_matches('/').to_owned();
                if kind.ends_with("wordprocessingml.document.main+xml") {
                    main = Some(part);
                } else if kind.ends_with("wordprocessingml.header+xml") {
                    headers.push(part);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let main = main.context(tr!(
        "Expected a Word document (DOCX).",
        "Die Datei ist kein Word-Dokument (DOCX)."
    ))?;
    headers.sort();
    headers.dedup();
    let mut blocks: Vec<String> = Vec::new();
    // Contact details are often kept in the page header; variants repeat them.
    for part in headers {
        let text = docx_text(&zip_text(&mut zip, &part, &mut budget)?)?
            .trim()
            .to_owned();
        if !text.is_empty() && !blocks.contains(&text) {
            blocks.push(text);
        }
    }
    blocks.push(docx_text(&zip_text(&mut zip, &main, &mut budget)?)?);
    Ok(blocks.join("\n\n"))
}

/// `budget` limits the unpacked size of all parts together.
fn zip_text(zip: &mut ZipArchive<Cursor<&[u8]>>, name: &str, budget: &mut u64) -> Result<String> {
    let mut bytes = Vec::new();
    zip.by_name(name)
        .with_context(|| format!("Im DOCX fehlt {name}."))?
        .take(*budget + 1)
        .read_to_end(&mut bytes)
        .context(tr!("Damaged DOCX.", "Das DOCX ist beschädigt."))?;
    *budget = budget.checked_sub(bytes.len() as u64).context(tr!(
        "DOCX contents too large.",
        "Der Inhalt des DOCX ist zu groß."
    ))?;
    String::from_utf8(bytes).context(tr!(
        "Unsupported DOCX encoding.",
        "Das DOCX verwendet eine nicht unterstützte Kodierung."
    ))
}

fn attribute(e: &BytesStart, name: &[u8]) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == name)
        .and_then(|a| a.normalized_value(XmlVersion::Implicit1_0).ok())
        .map(|v| v.into_owned())
}

#[derive(Default)]
struct Paragraph {
    text: String,
    bullet: bool,
}

fn docx_text(xml: &str) -> Result<String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().expand_empty_elements = true;
    let mut names: Vec<Vec<u8>> = Vec::new();
    let mut skip = 0usize;
    let mut hidden = false;
    // Text boxes nest paragraphs in paragraphs, tables nest rows in cells.
    let mut paragraphs: Vec<Paragraph> = Vec::new();
    let mut lines: Vec<Vec<String>> = vec![Vec::new()];
    let mut rows: Vec<Vec<Vec<String>>> = Vec::new();
    loop {
        match reader.read_event().context(tr!(
            "Damaged Word document.",
            "Das Word-Dokument ist beschädigt."
        ))? {
            Event::Start(e) => {
                let name = e.local_name().as_ref().to_vec();
                let parent = names.last().map_or(&b""[..], Vec::as_slice);
                let in_run = parent == b"r";
                if skip > 0
                    || matches!(name.as_slice(), b"del" | b"moveFrom")
                    || name == b"Fallback"
                {
                    skip += 1;
                } else {
                    match name.as_slice() {
                        b"p" => paragraphs.push(Paragraph::default()),
                        b"tr" => rows.push(Vec::new()),
                        b"tc" => lines.push(Vec::new()),
                        b"r" => hidden = false,
                        b"vanish" if parent == b"rPr" => {
                            hidden = !matches!(
                                attribute(&e, b"val").as_deref(),
                                Some("0" | "false" | "off")
                            );
                        }
                        b"numId" if parent == b"numPr" => {
                            if let Some(p) = paragraphs.last_mut() {
                                p.bullet = attribute(&e, b"val").as_deref() != Some("0");
                            }
                        }
                        b"pStyle" => {
                            let style = attribute(&e, b"val").unwrap_or_default();
                            if let Some(p) = paragraphs.last_mut() {
                                p.bullet |= ["ListBullet", "ListNumber", "Aufzhlungszeichen"]
                                    .iter()
                                    .any(|s| style.starts_with(s));
                            }
                        }
                        b"tab" | b"br" | b"cr" | b"noBreakHyphen" if in_run && !hidden => {
                            if let Some(p) = paragraphs.last_mut() {
                                p.text.push(match name.as_slice() {
                                    b"tab" => '\t',
                                    b"noBreakHyphen" => '-',
                                    _ => '\n',
                                });
                            }
                        }
                        _ => {}
                    }
                }
                names.push(name);
                if names.len() > MAX_DEPTH {
                    bail!(tr!(
                        "Word document nesting too deep.",
                        "Das Word-Dokument ist zu tief verschachtelt."
                    ));
                }
            }
            Event::End(_) => {
                let name = names.pop().unwrap_or_default();
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                match name.as_slice() {
                    b"p" => {
                        let p = paragraphs.pop().unwrap_or_default();
                        let text = p.text.trim();
                        let line = if p.bullet && !text.is_empty() && bullet(text).is_none() {
                            format!("- {text}")
                        } else {
                            text.to_owned()
                        };
                        if let Some(target) = lines.last_mut() {
                            target.push(line);
                        }
                    }
                    b"tc" if lines.len() > 1 => {
                        let mut cell = lines.pop().unwrap_or_default();
                        cell.retain(|l| !l.is_empty());
                        if let Some(row) = rows.last_mut() {
                            row.push(cell);
                        }
                    }
                    b"tr" => {
                        let mut row = rows.pop().unwrap_or_default();
                        row.retain(|cell| !cell.is_empty());
                        if let Some(target) = lines.last_mut() {
                            // Layout tables keep their lines, data rows become one line.
                            if row.iter().all(|c| c.len() == 1 && !c[0].contains('\n')) {
                                target.push(row.concat().join(" | "));
                            } else {
                                target.extend(row.into_iter().flatten());
                            }
                        }
                    }
                    _ => {}
                }
            }
            Event::Text(e) => push_text(&names, skip, hidden, &mut paragraphs, &e.decode()?),
            Event::CData(e) => push_text(&names, skip, hidden, &mut paragraphs, &e.decode()?),
            Event::GeneralRef(e) => {
                let text = match e.resolve_char_ref()? {
                    Some(c) => c.to_string(),
                    None => resolve_predefined_entity(&e.decode()?)
                        .context(tr!(
                            "Invalid XML entities in Word document.",
                            "Das Word-Dokument enthält unzulässige XML-Entitäten."
                        ))?
                        .to_owned(),
                };
                push_text(&names, skip, hidden, &mut paragraphs, &text);
            }
            Event::DocType(_) => bail!(tr!(
                "Invalid XML declarations in Word document.",
                "Das Word-Dokument enthält unzulässige XML-Deklarationen."
            )),
            Event::Eof => break,
            _ => {}
        }
    }
    if !names.is_empty() {
        bail!(tr!(
            "Incomplete Word document.",
            "Das Word-Dokument ist unvollständig."
        ));
    }
    Ok(lines.concat().join("\n"))
}

fn push_text(
    names: &[Vec<u8>],
    skip: usize,
    hidden: bool,
    paragraphs: &mut [Paragraph],
    text: &str,
) {
    if skip == 0
        && !hidden
        && names.last().is_some_and(|n| n == b"t")
        && let Some(p) = paragraphs.last_mut()
    {
        p.text.push_str(text);
    }
}

// ---------------------------------------------------------------- Skills

/// Display name and its spellings, separated by `|`. A space also matches `-`.
/// `=` marks ordinary words (Excel, Spring) that need their usual capitalisation
/// or a list context. `!` marks very short names that always need context.
const SKILLS: &[(&str, &str)] = &[
    // Programming languages
    ("Rust", "=Rust|rustlang"),
    ("Python", "python"),
    ("Java", "java"),
    ("JavaScript", "javascript|java script|ecmascript|!JS"),
    ("TypeScript", "typescript|!TS"),
    ("C", "!C"),
    ("C++", "c++|cpp"),
    ("C#", "c#|csharp"),
    ("Go", "golang|!Go"),
    ("Kotlin", "kotlin"),
    ("Swift", "=Swift|swiftui"),
    ("PHP", "php"),
    ("Ruby", "=Ruby"),
    ("Ruby on Rails", "ruby on rails|=Rails"),
    ("Scala", "scala"),
    ("R", "!R|rstudio"),
    ("MATLAB", "matlab"),
    ("Perl", "=Perl"),
    ("Dart", "=Dart"),
    ("Haskell", "haskell"),
    ("Elixir", "=Elixir"),
    ("VBA", "vba"),
    ("ABAP", "abap"),
    ("COBOL", "cobol"),
    ("Bash", "=Bash|shell scripting|shell skripting"),
    ("PowerShell", "powershell"),
    ("SQL", "sql"),
    ("HTML", "html"),
    ("CSS", "css"),
    // Frameworks
    ("React", "=React|react.js|reactjs"),
    ("React Native", "react native"),
    ("Angular", "=Angular|angularjs"),
    ("Vue.js", "vue.js|vuejs|=Vue"),
    ("Svelte", "=Svelte|sveltekit"),
    ("Next.js", "next.js|nextjs"),
    ("Node.js", "node.js|nodejs|node js|=Node"),
    ("Express", "express.js|expressjs"),
    ("NestJS", "nestjs|nest.js"),
    ("Django", "django"),
    ("FastAPI", "fastapi"),
    ("Flask", "=Flask"),
    ("Spring", "=Spring|spring framework"),
    ("Spring Boot", "spring boot|springboot"),
    ("Hibernate", "=Hibernate"),
    (".NET", ".net|dotnet|.net core|.net framework"),
    ("ASP.NET", "asp.net|asp.net core"),
    ("Laravel", "laravel"),
    ("Symfony", "symfony"),
    ("jQuery", "jquery"),
    ("Tailwind CSS", "tailwind css|tailwindcss|tailwind"),
    ("Flutter", "=Flutter"),
    ("Qt", "=Qt"),
    ("Tauri", "tauri"),
    ("Tokio", "tokio"),
    ("Unity", "=Unity|unity3d"),
    ("Unreal Engine", "unreal engine"),
    // Data
    ("PostgreSQL", "postgresql|postgres"),
    ("MySQL", "mysql"),
    ("MariaDB", "mariadb"),
    ("SQLite", "sqlite"),
    ("SQL Server", "sql server|mssql|ms sql|t sql"),
    (
        "Oracle Database",
        "oracle database|oracle db|oracle datenbank|pl/sql",
    ),
    ("MongoDB", "mongodb"),
    ("Redis", "redis"),
    ("Elasticsearch", "elasticsearch|elastic search|opensearch"),
    ("NoSQL", "nosql"),
    ("Kafka", "kafka"),
    ("RabbitMQ", "rabbitmq"),
    ("Spark", "apache spark|pyspark|=Spark"),
    ("Airflow", "airflow"),
    ("dbt", "!dbt"),
    ("Snowflake", "=Snowflake"),
    ("Databricks", "databricks"),
    ("BigQuery", "bigquery"),
    ("Pandas", "=Pandas|pandas library"),
    ("NumPy", "numpy"),
    ("scikit-learn", "scikit learn|sklearn"),
    ("PyTorch", "pytorch"),
    ("TensorFlow", "tensorflow"),
    ("Power BI", "power bi|powerbi"),
    ("Tableau", "=Tableau"),
    ("ETL", "etl"),
    ("Data Engineering", "data engineering"),
    ("Data Science", "data science"),
    (
        "Datenanalyse",
        "datenanalyse|datenanalysen|data analysis|data analytics",
    ),
    (
        "Machine Learning",
        "machine learning|maschinelles lernen|maschinellem lernen",
    ),
    ("Deep Learning", "deep learning"),
    ("LLM", "llm|llms|large language models|large language model"),
    ("LLMOps", "llmops"),
    ("MLOps", "mlops"),
    ("NLP", "nlp|natural language processing"),
    ("Computer Vision", "computer vision"),
    ("Statistik", "statistik|statistics"),
    // Platform and operations
    ("Docker", "docker"),
    ("Kubernetes", "kubernetes|k8s"),
    ("Helm", "=Helm"),
    ("Terraform", "terraform"),
    ("Ansible", "ansible"),
    ("AWS", "aws|amazon web services"),
    ("Azure", "azure"),
    ("Google Cloud", "google cloud|google cloud platform|gcp"),
    ("Linux", "linux"),
    ("Windows Server", "windows server"),
    ("Active Directory", "active directory"),
    ("VMware", "vmware"),
    ("Git", "=Git"),
    ("GitHub Actions", "github actions"),
    ("GitLab", "gitlab"),
    ("Jenkins", "jenkins"),
    (
        "CI/CD",
        "ci/cd|ci cd|continuous integration|continuous delivery|continuous deployment",
    ),
    ("DevOps", "devops"),
    ("Prometheus", "prometheus"),
    ("Grafana", "grafana"),
    ("Observability", "observability"),
    ("Nginx", "nginx"),
    (
        "Netzwerktechnik",
        "netzwerktechnik|netzwerkadministration|network administration|tcp/ip",
    ),
    (
        "IT-Sicherheit",
        "it sicherheit|informationssicherheit|it security|cybersecurity|cyber security|information security",
    ),
    (
        "IT-Support",
        "it support|helpdesk|help desk|1st level support|first level support|2nd level support|second level support",
    ),
    // Software engineering
    ("REST", "=REST|rest api|rest apis|restful"),
    ("GraphQL", "graphql"),
    ("gRPC", "grpc"),
    (
        "Microservices",
        "microservices|microservice|microservice architektur",
    ),
    (
        "Verteilte Systeme",
        "verteilte systeme|verteilter systeme|verteilten systemen|distributed systems",
    ),
    (
        "Softwarearchitektur",
        "softwarearchitektur|software architektur|software architecture",
    ),
    (
        "Testautomatisierung",
        "testautomatisierung|test automation|automated testing|automatisierte tests",
    ),
    ("Selenium", "selenium"),
    ("Playwright", "=Playwright"),
    ("Cypress", "=Cypress"),
    ("TDD", "tdd|test driven development"),
    (
        "Embedded Systems",
        "embedded systems|embedded software|eingebettete systeme|embedded",
    ),
    ("SPS", "=SPS|sps programmierung|tia portal"),
    (
        "Agile Methoden",
        "agile methoden|agile methodologies|agile entwicklung|agile development|agiles arbeiten",
    ),
    ("Scrum", "scrum"),
    ("Kanban", "kanban"),
    ("Jira", "jira"),
    ("Confluence", "=Confluence"),
    // Design and media
    ("Figma", "figma"),
    ("Photoshop", "photoshop"),
    ("InDesign", "indesign"),
    ("Illustrator", "adobe illustrator|=Illustrator"),
    ("UX Design", "ux design|ux/ui|ui/ux|user experience"),
    (
        "Videobearbeitung",
        "videobearbeitung|videoschnitt|video editing|premiere pro",
    ),
    // Engineering and trades
    ("AutoCAD", "autocad"),
    ("SolidWorks", "solidworks"),
    ("CATIA", "catia"),
    ("CAD", "cad"),
    ("CNC", "cnc"),
    ("Schweißen", "schweißen|schweissen|welding"),
    ("Elektrotechnik", "elektrotechnik|electrical engineering"),
    (
        "Qualitätsmanagement",
        "qualitätsmanagement|quality management|iso 9001",
    ),
    ("Lean Management", "lean management|six sigma"),
    // Business
    ("Excel", "=Excel|ms excel|microsoft excel"),
    ("Word", "ms word|microsoft word"),
    ("PowerPoint", "powerpoint"),
    (
        "MS Office",
        "ms office|microsoft office|office 365|microsoft 365|m365",
    ),
    ("SharePoint", "sharepoint"),
    ("SAP", "=SAP|sap erp|sap r/3"),
    ("SAP S/4HANA", "sap s/4hana|s/4hana|s4hana"),
    ("DATEV", "datev"),
    ("Salesforce", "salesforce"),
    ("HubSpot", "hubspot"),
    ("CRM", "crm"),
    ("ERP", "erp"),
    (
        "Buchhaltung",
        "buchhaltung|finanzbuchhaltung|buchführung|accounting|bookkeeping",
    ),
    (
        "Lohnabrechnung",
        "lohnabrechnung|gehaltsabrechnung|entgeltabrechnung|payroll",
    ),
    ("Controlling", "=Controlling|financial controlling"),
    (
        "Projektmanagement",
        "projektmanagement|projektleitung|project management",
    ),
    ("Produktmanagement", "produktmanagement|product management"),
    (
        "Prozessoptimierung",
        "prozessoptimierung|process optimization|process improvement",
    ),
    (
        "Personalführung",
        "personalführung|mitarbeiterführung|personalverantwortung|people management|team leadership",
    ),
    (
        "Recruiting",
        "recruiting|personalbeschaffung|talent acquisition",
    ),
    (
        "Vertrieb",
        "=Vertrieb|vertriebserfahrung|b2b sales|sales experience",
    ),
    (
        "Kundenbetreuung",
        "kundenbetreuung|kundenservice|kundenberatung|customer service|customer support|customer success",
    ),
    (
        "Online-Marketing",
        "online marketing|digital marketing|digitales marketing|performance marketing",
    ),
    (
        "SEO",
        "seo|suchmaschinenoptimierung|search engine optimization",
    ),
    ("SEA", "=SEA|google ads"),
    ("Google Analytics", "google analytics"),
    ("Social Media", "social media"),
    ("Content-Marketing", "content marketing"),
    ("E-Commerce", "e commerce|ecommerce|onlinehandel"),
    (
        "Einkauf",
        "strategischer einkauf|strategischen einkauf|procurement",
    ),
    ("Logistik", "=Logistik|logistics"),
    ("Lagerverwaltung", "lagerverwaltung|warehouse management"),
    (
        "Supply Chain Management",
        "supply chain management|supply chain",
    ),
    ("Arbeitsrecht", "arbeitsrecht|labor law|employment law"),
    ("Datenschutz", "datenschutz|dsgvo|gdpr|data protection"),
    // Care and education
    (
        "Pflege",
        "krankenpflege|altenpflege|patientenpflege|nursing",
    ),
    ("Erste Hilfe", "erste hilfe|ersthelfer|first aid"),
    ("Pädagogik", "pädagogik|pedagogy"),
    // Languages
    (
        "Deutsch",
        "=Deutsch|deutschkenntnisse|!German|fluent german|german language|german skills|fluent in german",
    ),
    (
        "Englisch",
        "=Englisch|englischkenntnisse|!English|fluent english|english language|english skills|fluent in english",
    ),
    ("Französisch", "=Französisch|!French|fluent french"),
    ("Spanisch", "=Spanisch|!Spanish|fluent spanish"),
    ("Italienisch", "=Italienisch|!Italian|fluent italian"),
    ("Niederländisch", "=Niederländisch|!Dutch"),
    ("Polnisch", "=Polnisch|!Polish"),
    ("Türkisch", "=Türkisch|!Turkish"),
    ("Russisch", "=Russisch|!Russian"),
    ("Arabisch", "=Arabisch|!Arabic"),
];

#[derive(Clone, Copy, PartialEq)]
enum Rule {
    Plain,
    Cased,
    Strict,
}

struct Alias {
    skill: &'static str,
    spelling: &'static str,
    rule: Rule,
}

struct Lexicon {
    pattern: Regex,
    aliases: HashMap<String, Alias>,
}

static LEXICON: LazyLock<Lexicon> = LazyLock::new(|| {
    let mut aliases = HashMap::new();
    for (skill, spellings) in SKILLS {
        for spelling in spellings.split('|') {
            let (rule, spelling) = match spelling.as_bytes()[0] {
                b'=' => (Rule::Cased, &spelling[1..]),
                b'!' => (Rule::Strict, &spelling[1..]),
                _ => (Rule::Plain, spelling),
            };
            aliases.insert(
                spelling.to_lowercase(),
                Alias {
                    skill,
                    spelling,
                    rule,
                },
            );
        }
    }
    let mut keys: Vec<&String> = aliases.keys().collect();
    keys.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
    let any = keys
        .iter()
        .map(|k| regex::escape(k).replace(' ', r"(?:\s+|[-‐‑]\s*)"))
        .collect::<Vec<_>>()
        .join("|");
    let pattern = Regex::new(&format!(
        r"(?i)(?:^|[^\p{{Alphabetic}}\d])({any})(?:\d{{0,2}}|-?(?:er)?(?:kenntnisse\p{{Alphabetic}}*|erfahrung(?:en)?|entwickler(?:in)?|entwicklung|programmierung))(?:$|[^\p{{Alphabetic}}\d+#])"
    ))
    .expect("skill pattern");
    Lexicon { pattern, aliases }
});

static LINKS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:https?://|www\.)[^\s)]+|[^\s@]+@[^\s@]+\.[a-z]+|\b(?:[\w-]+\.)+(?:com|de|org|ch|at)\b(?:/[^\s)]*)?|\b(?:[\w-]+\.)+(?:io|dev|net|eu|me)/[^\s)]*",
    )
    .expect("link pattern")
});

static LIST_GAP: LazyLock<Regex> = LazyLock::new(|| {
    // A new line without a conjunction is often the next item in a CV.
    Regex::new(r"(?i)^(?:\s*[,/]\s*|[ \t]+|\s*[,/]?\s+(?:und|oder|and|or|nor|noch)\s+)$")
        .expect("list pattern")
});

/// A label on a line of its own sets the meaning of the following bullets.
/// Do not extend an in-line denial ("no SQL") to unrelated new entries.
pub(crate) fn denial_heading(line: &str) -> bool {
    static HEADER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\b(?:kein(?:e[nrms]?)?|ohne|no|without)\s+",
            r"(?:(?:praktische[nr]?|berufliche[nr]?|fundierte[nr]?|relevante[nr]?|prior|practical|professional|hands-on)\s+)?",
            r"(?:erfahrung(?:en)?|kenntnisse[n]?|praxis|experience|knowledge|skills)",
            r"(?:\s+(?:mit|in|im umgang mit|im bereich|with|of))?\s*[:：]?\s*$"
        ))
        .expect("negative list heading")
    });
    HEADER.is_match(line.trim_end_matches(['*', ' ']))
}

// Treat punctuation as a sentence boundary only at the end of a word.
// A period in ".NET", "Node.js", "z. B." or "e.g." must not cut off a denial.
pub(crate) fn sentence_end(text: &str, at: usize) -> bool {
    if !text[at + 1..].starts_with(char::is_whitespace) {
        return false;
    }
    if text.as_bytes()[at] != b'.' {
        return true;
    }
    let word = text[..at]
        .rsplit(char::is_whitespace)
        .next()
        .unwrap_or_default()
        .trim_start_matches(|c: char| !c.is_alphanumeric());
    let next = text[at + 1..].trim_start();
    // "ca. 20 Std. pro Woche" and "am 15. März" continue. German prose
    // starts a new sentence with a capital letter.
    let ordinal = word.len() <= 2 && word.bytes().all(|b| b.is_ascii_digit());
    word.chars().count() > 1
        && !word.contains('.')
        && !next.starts_with(char::is_lowercase)
        && !(ordinal && (next.starts_with(|c: char| c.is_ascii_digit()) || MONTH.is_match(next)))
        && !matches!(
            word.to_lowercase().as_str(),
            "ggf"
                | "bzw"
                | "ca"
                | "inkl"
                | "exkl"
                | "insb"
                | "evtl"
                | "etc"
                | "usw"
                | "vs"
                | "mind"
                | "max"
                | "mio"
                | "mrd"
                | "nr"
                | "dr"
                | "prof"
                | "kl"
                | "bspw"
                | "zzgl"
                | "tägl"
                | "sog"
                | "vgl"
                | "gem"
        )
}

static MONTH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:Januar|Jänner|Februar|Feber|März|April|Mai|Juni|Juli|August|September|Oktober|November|Dezember)\b")
        .expect("month name")
});

/// An application for a role describes the role, not work done in it.
/// Keep ordinary work with incoming applications and advertising distinct.
pub(crate) fn application_intent(text: &str) -> bool {
    static APPLICATION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\b(?:bewerben?|bewarb(?:en)?|bewirbt|interessier\w*)\s+",
            r"(?:(?:ich|wir)\s+)?(?:mich|uns|sich)\b|",
            r"\b(?:mich|uns|sich)\b[^!?]*\b(?:beworben|bewerben)\b|",
            r"\bbewerbung\s+(?:als|um|für|auf)\b|\b(?:applied|applying)\s+for\b"
        ))
        .expect("application for a position")
    });
    APPLICATION.is_match(text)
}

/// Other people in full. "Kundendaten" or "Partnerprogramm" is no person.
const PEOPLE: &str = concat!(
    r"(?:dienstleister(?:s|n|in|innen)?|auftragnehmer(?:s|n|in|innen)?|subunternehmer(?:s|n|in|innen)?|",
    r"lieferant(?:en|in|innen)?|kolleg(?:e|en|in|innen)|arbeitgeber(?:s|n|in)?|vorgesetzter?n?|",
    r"kund(?:e|en|in|innen)|partner(?:s|n|in|innen)?|mitarbeiter(?:s|n|in|innen)?|steuerberater(?:s|n|in|innen)?)"
);
const FAMILY: &str = r"meine?\s+(?:bruder|schwester|mann|frau|vater|mutter|sohn|tochter|freund(?:e|in)?|chef(?:in)?)";

/// "Machine Learning" names a field, not an intention to learn something.
pub(crate) const LEARNING_FIELD: &str = concat!(
    r"\b(?:machine|deep|reinforcement|supervised|unsupervised|transfer|federated|",
    r"e|blended|mobile|online)[-‐‑\s]+learning\b"
);

/// A mention in a goal or another person's account is not proof of
/// personal experience. The original, unchanged text remains the user's.
pub(crate) fn non_personal_skill(text: &str) -> bool {
    static FIELD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(&format!("(?i){LEARNING_FIELD}")).expect("field of study"));
    // Name the actual intention. A bare word stem would also reject
    // "Interessenten", "Lernende", "Planer" and "Ziele übertroffen".
    static GOAL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\b(?:möchte\w*|würde\w*|wünsch\w*|will|wollen|beabsichtig\w*|",
            r"hätte(?:n)?\s+(?:sehr\s+)?(?:gerne?|lieber)|erhoff\w*|",
            r"lernen?|lernziel\w*|(?:berufs|karriere)(?:ziel|wunsch)\w*|interessen?|interessiert|",
            r"künftig\w*|zukünftig\w*|vorgesehen|angestrebt\w*|(?:an)?streben?|",
            r"plane|wir\s+planen|planen\s+wir|",
            r"intend\w*|want\w*|wish\w*|learn(?:s|ing)?|would|aspire\w*)\b|",
            r"\b(?:mein\w*|berufliche\w*|persönliche\w*|(?:lang|kurz|mittel)fristige\w*|nächste\w*)\s+ziele?\b|",
            r"^\W*ziele?\s*(?::|ist\b|sind\b|$)|\bziel\s*(?::|ist\b)|",
            r"\bwunsch\s*(?::|ist\b)|\bmein\w*\s+wunsch\b|\bwäre\w*\s+(?:ich\s+)?(?:sehr\s+)?gerne?\b|\b(?:ich|wir)\s+hoffen?\b|",
            r"\bkönnte\s+(?:ich\s+)?mir\b|\bmich\s+reiz\w*|\breizt\s+mich\b|\boffen\s+für\b|\bdemnächst\b|",
            r"\bmein\w*\s+vorhaben\b|\bvorhaben\s*:|\bhabe\s+(?:ich\s+)?vor\s*,|",
            r"\b(?:my|career|personal|professional|next|future|long-term)\s+goals?\b|",
            r"^\W*goals?\b|\bgoals?\s*(?::|is\b|to\b)|",
            // A position the applicant is looking for.
            r"\b(?:wunsch|ziel)(?:position|stelle|beruf|job|tätigkeit|funktion|bereich|branche)\w*|",
            r"\b(?:gewünschte|gesuchte)\w*\s+(?:position|stelle|tätigkeit|anstellung|funktion|branche|einsatz\w*|arbeits\w*)\b|",
            r"\bsuche\s+(?:(?:ich|nach|derzeit|aktuell)\s+)*(?:eine\w*|neue\w*)\s[^.;!?]*\b(?:stelle|position|\w*anstellung|herausforderung|job|tätigkeit|einstieg|perspektive|ausbildungsplatz)\b|",
            r"\bsuche\b[^.;!?\n]*\b(?:stelle|position|\w*anstellung|herausforderung|job|tätigkeit|einstieg)\b|",
            r"\b(?:einstieg|stelle|position|\w*anstellung|herausforderung|job)\b[^.;!?\n]*\bgesucht\b|",
            r"\b(?:looking\s+for|seeking|searching\s+for)\b[^.;!?]*\b(?:role|position|job|opportunity|challenge|internship)\b|",
            // Willingness or a course that has not taken place yet.
            r"\bmich\b[^.;!?]*\bein(?:zu)?arbeiten\b|\barbeite\s+mich\b[^.;!?]*\bein\b|",
            r"\bbereitschaft\s+zu[mr]?\b[^,.;!?]*\b(?:weiterbildung|fortbildung|umschulung|einarbeitung|schulung|erlernen)\b|",
            r"\b(?:weiterbildung|fortbildung|umschulung|kurs|lehrgang|zertifizierung)\b[^,;.!?\n]*\bgeplant\s*(?:[;.!)\n]|$)|",
            r"\b(?:kein\w*|nicht|ohne|weder)\b[^.!?]*\b(?:z\.\s*B\.|bspw\.|u\.\s*a\.)"
        ))
        .expect("planned skills")
    });
    // Close the nouns as well. "Die Kundendatenbank entwickelt" is the
    // author's work, "Die Kunden entwickeln" is not.
    static OTHERS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            concat!(
                r"(?i)\b(?:(?:unser\w*|mein\w*|der|die|das|ein\w*)\s+(?:{people}|abteilung(?:en)?|team|unternehmen|betrieb|firma)|",
                r"{family})\s+",
                r"(?:arbeit\w*|nutz\w*|verwend\w*|sucht|suchten|setzt|setzen|entwick\w*|programmiert|",
                r"beherrsch\w*|hat|haben|spricht|sprechen|übernahm(?:en)?|übernimmt|übernehmen|erledigten?|machten?|erstellten?)\b|",
                // Only the nominative shows that this person did the work.
                r"\b(?:übernahm|übernimmt|erledigte?|machte?|erstellte?|nutzte?)\s+(?:der|ein|mein|unser)\s+(?:externer\s+)?{people}\b"
            ),
            people = PEOPLE,
            family = FAMILY
        ))
        .expect("third-party skills")
    });
    GOAL.is_match(&FIELD.replace_all(text, " "))
        || OTHERS.is_match(text)
        || application_intent(text)
}

fn foreign_heading(text: &str) -> bool {
    static FOREIGN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)^(?:leistungen|aufgaben|tätigkeiten|arbeiten|zuständigkeiten|verantwortung|kenntnisse|kompetenzen)",
            r"\s+(?:der|des|eines|einer|von|unser\w*|mein\w*)\s+(?:extern\w*\s+)?",
            r"(?:dienstleister\w*|auftragnehmer\w*|lieferant\w*|partner\w*|kolleg\w*|",
            r"vorgesetzt\w*|mitarbeit\w*|kund\w*|fremdfirm\w*|subunternehmer\w*)\s*[:：]?$"
        )).unwrap()
    });
    FOREIGN.is_match(text)
}

/// An explicit third-party subject is neither a positive example nor a
/// denial by the applicant. Keep ambiguous or mixed subjects for review.
pub(crate) fn third_party_only(text: &str) -> bool {
    static SUBJECT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            concat!(
                r"(?i)^(?:(?:unser\w*|mein\w*|der|die|ein\w*)\s+(?:extern\w*\s+)?{people}|{family})\s+",
                r"(?:arbeit\w*|nutz\w*|verwend\w*|beherrsch\w*|hat|haben|hatten?)\b"
            ),
            people = PEOPLE,
            family = FAMILY
        ))
        .unwrap()
    });
    static OWN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:ich|wir|mir|mich|uns|selbst|eigene\w*|mein\w*\s+(?:erfahrung\w*|kenntnis\w*))\b").unwrap()
    });
    let text = bullet(text.trim()).unwrap_or(text).trim();
    let first = text.lines().next().unwrap_or_default().trim();
    let title = heading(first).map_or(first, |(_, title)| title);
    (foreign_heading(title) || SUBJECT.is_match(text)) && !OWN.is_match(text)
}

/// A list of plans, recruiting criteria or work done by someone else
/// cannot establish the author's own experience. Keep the heading in
/// literal quotations, even when it has no trailing colon.
pub(crate) fn non_personal_heading(line: &str) -> bool {
    let text = heading(line).map_or_else(|| line.trim(), |(_, title)| title);
    // One bullet says nothing about the next unless it announces a list.
    if bullet(text).is_some() && !text.ends_with(':') {
        return false;
    }
    !text.ends_with(['.', '!', '?'])
        && (non_personal_skill(text)
            || foreign_heading(text)
            || text.ends_with(':') && personal_skill_context(text) != text)
}

/// The words close to a hit. An endless line has many hits.
fn nearby<'a>(text: &'a str, hit: &Range<usize>, reach: usize) -> (&'a str, &'a str) {
    let mut from = hit.start.saturating_sub(reach);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    let mut to = text.len().min(hit.end + reach);
    while !text.is_char_boundary(to) {
        to -= 1;
    }
    (&text[from..hit.start], &text[hit.end..to])
}

/// "Statt SAP, DATEV und Salesforce nutze ich Excel" replaces all three. The
/// verb or the end of the statement shows where the list stops. "Excel statt
/// SAP, Lohnabrechnung mit DATEV" goes on with the next duty.
fn replaced_list(before: &str, after: &str, field: bool) -> bool {
    const WORDS: &str = r"(?:(?:mit|in|im|von|über|with|using|the|old|(?-i:\p{Ll}+e[mnrs]?))\s+)*";
    const NAME: &str = r"(?-i:[\p{Lu}\d.])[\w+#./-]*";
    const JOIN: &str = r"(?:\s*[,/]\s*(?:(?:und|oder|and|or)\s+)?|\s+(?:und|oder|sowie|and|or)\s+)";
    static START: LazyLock<Regex> = LazyLock::new(|| {
        // "MS Access" and "SAP S/4HANA" consist of two words.
        let item = format!(r"{WORDS}{NAME}(?:\s+(?-i:[\p{{Lu}}\d])[\w+#./-]*)*");
        Regex::new(&format!(
            r"(?i)\b(?:(?:an)?statt|an\s?stelle(?:\s+von)?|instead\s+of|rather\s+than)\s+(?:{item}{JOIN})+{WORDS}$"
        ))
        .expect("list of replaced tools")
    });
    static REST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r"(?i)^[\w+#./-]*(?P<more>(?:{JOIN}{WORDS}{NAME})*)(?P<end>[^\n]*)"
        ))
        .expect("rest of the replaced tools")
    });
    static VERB: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            concat!(
                r"(?i)^[\w+#./-]*(?:{JOIN}{WORDS}{NAME})*?(?:,?\s+(?-i:I|we)\b|\s+(?:\p{{L}}+(?:e|te|en|ten)\s+(?:ich|wir)|",
                r"haben?|hatten?|wird|werden|wurden?|kommt|kam(?:en)?)\b)"
            ),
            JOIN = JOIN,
            WORDS = WORDS,
            NAME = NAME
        ))
        .expect("verb after the replaced tools")
    });
    static DONE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\s*(?:$|[.;!?)]|(?:[\p{Lu}][\w+#./-]*\s+)?\p{Ll}+(?:t|en)\b)")
            .expect("closed list")
    });
    if !START.is_match(before) {
        return false;
    }
    let Some(rest) = REST.captures(after) else {
        return false;
    };
    let closing = |text: &str| {
        let words = text.to_lowercase();
        ["und", "oder", "sowie", "and", "or"]
            .iter()
            .any(|word| words.split_whitespace().any(|w| w == *word))
    };
    // In "SQL statt Excel, Python statt VBA" Python is the new tool.
    if rest["end"]
        .trim_start()
        .to_lowercase()
        .starts_with("statt ")
    {
        return false;
    }
    VERB.is_match(after)
        // "Excel statt SAP, Buchhaltung und Controlling" lists fields of work.
        || !field
            && DONE.is_match(&rest["end"])
            && (closing(&rest["more"]) || closing(before.rsplit(',').next().unwrap_or_default()))
}

/// "Excel statt SAP" and "Zusammenarbeit mit SAP-Beratern" name a skill the
/// author did not use there. That is no denial either: another line can
/// still document it. "SAP-Berater" as the author's own job stays evidence.
fn aside(text: &str, hit: &Range<usize>) -> bool {
    static REPLACED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\b(?:(?:an)?statt|an\s?stelle(?:\s+von)?|instead\s+of|rather\s+than)\s+",
            // An adjective belongs to the replaced tool: "statt im alten SAP".
            r"(?:(?:mit|in|im|von|über|with|using|the|old|das|bisher|früher|(?-i:\p{Ll}+e[mnrs]?))\s+){0,5}",
            r"(?:[\w+#./-]+(?:\s*/\s*|\s+(?:und|oder|and|or)\s+)){0,3}$"
        ))
        .expect("replaced tool")
    });
    // "Die Schulung fand statt" is a verb.
    static TOOK_PLACE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:fand|fanden|findet|finden)\b[^,;.!?]*\bstatt\s[^,;.!?]*$")
            .expect("event that took place")
    });
    // Two independent CV lines do not form one name. Close the nouns too:
    // "Mit Excel Teampläne abgestimmt" is work with Excel.
    static COLLEAGUES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)^(?:(?:[-‐‑–](?:\s*[,/]\s*|\s+(?:und|oder|sowie|and|or)\s+)|/)[\w+#.]+){0,3}",
            // "SAP-FI-Berater", "SAP MM-Berater", "SAP-Key-User"
            r"(?:[-‐‑–][\p{L}\d/]+|[^\S\r\n]+(?-i:\p{Lu}{2,4}(?:/\p{Lu}{2,4})?)){0,2}(?:[-‐‑–]\s*|[^\S\r\n]+)",
            r"(?:berater|entwickler|programmierer|expert|spezialist|administrator|administration|admin|techniker|",
            r"ingenieur|architekt|dienstleister|partner|kolleg|anbieter|fachkr[aä]ft|fachleute|verantwortliche|",
            r"team|abteilung|anwender|nutzer|user|betreuer|trainer|support|",
            r"consultant|developer|specialist|engineer|department)",
            r"(?:e?[ns]|e|er|in|innen)?(?:(?:team|abteilung|gruppe|leit|mitglied|kolleg|firm|unternehmen)\p{L}*)?\b"
        ))
        .expect("colleagues named after a skill")
    });
    // Only words in lower case or a shared stem ("Java- und") may stand
    // between the cooperation and the colleagues.
    const BETWEEN: &str = r"(?:(?:(?-i:\p{Ll}+)|\d+|[\w+#.]+[-‐‑–],?)\s+|[\w+#.]+/){0,4}$";
    static COOPERATION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            concat!(
                r"(?i)\b(?:zusammenarbeit|kooperation|abstimmung|absprachen?|rücksprache|austausch|kommunikation|",
                r"koordination|schnittstelle|gemeinsam|zusammen|cooperation|collaboration|liaison|together)\s+",
                r"(?:mit|zu[rm]?|with|between|zwischen(?:\s+[\p{{L}}-]+){{1,3}}\s+und)\s+",
                // "mit Einkauf, Küche und dem SAP-Team"
                r"(?P<others>(?:[\p{{L}}-]+,?\s+){{1,6}}(?:und|sowie|oder|and|or)\s+)?{between}"
            ),
            between = BETWEEN
        ))
        .expect("cooperation with colleagues")
    });
    static WITH: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(r"(?i)\b(?:mit|with)\s+{BETWEEN}")).expect("with colleagues")
    });
    static TOGETHER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            // A new bullet is a statement of its own.
            r"(?i)^(?:[^,;.!?\n]|\n[ \t]*\p{L})*\b(?:zusammen|zusammengearbeitet|zusammenarbeiten|gearbeitet|",
            r"abgestimmt|abgesprochen|ausgetauscht|kooperiert)\b"
        ))
        .expect("working together")
    });
    // "Worked as Java developer with SAP consultants"
    static WORKED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            concat!(
                r"(?i)\b(?:work(?:ed|ing|s)?|liais(?:e[sd]?|ing)|collaborat(?:e[sd]?|ing)|coordinat(?:e[sd]?|ing)|",
                r"partner(?:ed|ing)|arbeite(?:te[nt]?|n)?)\b[^,;.!?\n]{{0,80}}\b(?P<with>(?:with|mit)\s+(?P<others>[^,;.!?\n]{{1,60}}\s(?:und|and)\s+)?{between})"
            ),
            between = BETWEEN
        ))
        .expect("work with colleagues")
    });
    static SUPPLIER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)(?:dienstleister|anbieter|berater|partner|entwickler|programmierer|techniker|spezialist|expert|firm|unternehmen|consultant|developer|specialist)\p{L}*$",
        )
        .expect("external specialists")
    });
    static HIRING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            concat!(
                r"(?i)\b(?:beauftragung|beauftragen|auswahl|steuerung|vergabe|vermittlung|koordination|koordinierung|",
                r"hiring|hired|commission(?:ed|ing)|selection|selecting|selected|coordination|coordinating|coordinated|managing|managed)\s+{between}|",
                r"\b(?:beauftragung|vergabe|verhandlung(?:en)?)\b[^,;.!?\n]{{0,60}}\s(?:an|mit|und|sowie)\s+{between}"
            ),
            between = BETWEEN
        ))
        .expect("hiring of specialists")
    });
    static HIRED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)^\s+(?:(?-i:\p{Ll}+)\s+){0,3}(?:beauftragt|gesteuert|ausgewählt|koordiniert|engagiert|hinzugezogen|vermittelt)\b",
        )
        .expect("specialists who were hired")
    });
    static ROLE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:als|as)\s+(?:\p{L}+\s+){0,3}$").expect("own role before the skill")
    });
    static REPLACES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^\s+(?:(?:an)?statt|instead\s+of|rather\s+than)\s").expect("new tool")
    });
    static AS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\b(?:als|as)\s+[^,;.!?]*$").expect("own role"));
    let (before, after) = nearby(text, hit, 300);
    if REPLACED.is_match(before) {
        // In "SQL statt Excel und Python statt VBA" Python replaces VBA.
        return !TOOK_PLACE.is_match(before) && !REPLACES.is_match(after);
    }
    if replaced_list(before, after, departments::department(&text[hit.clone()]))
        || departments::cooperation(text, hit)
    {
        return true;
    }
    let Some(role) = COLLEAGUES.find(after) else {
        return false;
    };
    // "Mit Excel Team-Dienstpläne abgestimmt"
    if role.as_str().starts_with(char::is_whitespace) && after[role.end()..].starts_with('-') {
        return false;
    }
    if let Some(together) = COOPERATION.captures(before) {
        // "Kommunikation mit Kunden und SAP-Administration" lists two duties.
        let duty = together.name("others").is_some()
            && role.as_str().to_lowercase().ends_with("administration");
        return !duty && !AS.is_match(&together[0]);
    }
    // Hiring or choosing a supplier says nothing about using the product.
    // "Leitung des SAP-Teams" and "Schulung von SAP-Anwendern" do.
    if SUPPLIER.is_match(role.as_str())
        && (HIRING.is_match(before)
            || HIRED.is_match(&after[role.end()..]) && !ROLE.is_match(before))
    {
        return true;
    }
    // "Arbeite mit SAP-Administration" is a duty. So can be the second half
    // of "Arbeite mit Excel und SAP-Support".
    if let Some(worked) = WORKED.captures(before)
        && !AS.is_match(&worked["with"])
        && !role.as_str().to_lowercase().ends_with("administration")
        && (worked.name("others").is_none() || SUPPLIER.is_match(role.as_str()))
    {
        return true;
    }
    WITH.find(before)
        .is_some_and(|with| !AS.is_match(with.as_str()))
        && TOGETHER.is_match(&after[role.end()..])
}

/// Recognised skills without those that are only named beside the work.
pub(crate) fn own_skills(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    mentions(text)
        .into_iter()
        .filter(|(skill, hit)| !aside(text, hit) && seen.insert(*skill))
        .map(|(skill, _)| skill.to_owned())
        .collect()
}

/// The same decision for one passage, with the text around it. A passage can
/// start in the middle of "Zusammenarbeit mit Vertrieb und\nControlling".
pub(crate) fn own_skill_in(text: &str, passage: Range<usize>, skill: &str) -> bool {
    mentions(&text[passage.clone()])
        .into_iter()
        .any(|(name, hit)| {
            name == skill && !aside(text, &(hit.start + passage.start..hit.end + passage.start))
        })
}

/// Only an independent activity can support a new personal skill claim.
/// The complete original CV remains available for literal quotation.
pub(crate) fn personal_skill_context(text: &str) -> &str {
    if non_personal_skill(text) {
        return "";
    }
    // "Ich" and "Erfahrung" can refer to the recruiter and the candidate
    // respectively. A future acquisition is also not a current qualification.
    static NOT_OWN_EXPERIENCE: LazyLock<Regex> = LazyLock::new(|| {
        const ROLE: &str = concat!(
            r"\b(?:[\p{L}#+.]+[-‐‑–])?(?:\w*entwickler\w*|programmierer\w*|",
            r"mitarbeite[rn]\w*|bewerber\w*|kandidat\w*|fachkr[aä]ft\w*|personal|auszubildende\w*|dolmetscher\w*|übersetzer\w*)\b"
        );
        const HIRING: &str = concat!(
            r"\b(?:eingestellt|einstellen|interview(?:e|t|te|ten|en)|",
            r"rekrutier(?:e|t|te|ten|en)|angeworben|anwerben|suchte?|suche|suchten|gesucht)\b"
        );
        let other = concat!(
            r"(?i)\b(?:mitarbeite[rn]\w*|bewerber\w*|bewerbung\w*|kandidat\w*|personal|fachkr[aä]ft\w*) ",
            r"mit (?:[\p{L}-]+ ){0,2}(?:[\p{L}+#.]+[-‐‑–])?(?:erfahrung\w*|kenntnis\w*)\b|",
            r",\s*(?:wie|dass|ob|wer|was|wo)\b|",
            r"(?:^|[,;]|\bund\b)[^,;!?]*\b(?:zugesehen|zusehen|beobachtet|beobachten|beigewohnt)\b|",
            r"\b(?:lese|las|gelesen|gehört|recherchiert)\b[^,;!?]*\b(?:über|zum|zur|von|vom)\b|",
            r"\b(?:über|zum|zur|von|vom)\b[^,;!?]*\b(?:gelesen|gehört|recherchiert|informiert)\b|",
            r"\b(?:muss|müsste|soll|werde)\b[^,;.!?]+\b(?:aneignen|erwerben|erlernen)\b"
        );
        // Start at the role or the recruiting verb, not at a preceding
        // independent activity in the same sentence.
        let records = r"\b(?:interviews?|lebensläufe\w*|bewerbung\w*) (?:mit|von|der|des) ";
        let files = r"\bunterlagen (?:mit|von|der|des) [^,;!?]*\b(?:bewerber|kandidat)\w*";
        let skills = r"\b(?:[\p{L}#+.]+[-‐‑–])?(?:erfahrung\w*|kenntnis\w*) (?:der|des|von) ";
        let hiring_list = r"\b(?:suche|suchte|suchen|gesucht|auswahl|besetzung|vermittlung)\b[^!?;]*\b(?:stellen|positionen|bewerber\w*|kandidaten|fachkräfte)\s*:$";
        let vacancies = r"\b(?:stellen?(?:anzeigen?|angebote?|beschreibungen?|ausschreibungen?)?|jobanzeigen?|ausschreibungen?)\s+(?:für|mit|von)\s+";
        let placements = r"\b(?:dolmetscher\w*|übersetzer\w*)\s+(?:für|mit)\s+[^,;!?]*\b(?:vermittelt|gebucht|beauftragt|gesucht|angefragt)\b";
        Regex::new(&format!(
            r"{other}|{hiring_list}|{vacancies}|{placements}|{files}|{ROLE}[^,;!?]*{HIRING}|(?:{HIRING}|{records}|{skills})[^,;!?]*{ROLE}"
        ))
        .unwrap()
    });
    let mut from = 0;
    let mut checked = 0;
    let mark = loop {
        let Some(mark) = NOT_OWN_EXPERIENCE.find_at(text, from) else {
            return text;
        };
        // Bound the work on an endless line. Then prefer the shorter context.
        checked += 1;
        if checked > 50 || !ordinary_duty(text, &mark) {
            break mark;
        }
        from = mark.start()
            + text[mark.start()..]
                .chars()
                .next()
                .map_or(1, char::len_utf8);
    };
    // Never use a cut-off noun phrase as positive evidence. An earlier
    // independent clause may still document the applicant's own work.
    static JOIN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)[,;]|\b(?:und|aber|sowie)\b").unwrap());
    let prefix = &text[..mark.start()];
    let boundary = if JOIN
        .find_at(text, mark.start())
        .is_some_and(|j| j.start() == mark.start())
    {
        mark.start()
    } else {
        JOIN.find_iter(prefix).last().map_or(0, |j| j.start())
    };
    let candidate = text[..boundary].trim_end_matches([',', ';', ' ']);
    // In "Rust- und Java-Entwickler", even the first word belongs
    // to the role. Do not retain a shared stem as an activity.
    if candidate.ends_with(['-', '‐', '‑', '–']) {
        ""
    } else {
        candidate
    }
}

/// The same words can introduce examples, describe a duty or concern a
/// machine: "Programme, wie Excel", "Dazu gehört ...", "Anlagen eingestellt".
fn ordinary_duty(text: &str, mark: &regex::Match<'_>) -> bool {
    static EXAMPLES: LazyLock<Regex> = LazyLock::new(|| {
        const NAME: &str = r"(?-i:[\p{Lu}\d.])[\w+#./-]*(?: (?-i:[\p{Lu}\d])[\w+#./-]*)*";
        Regex::new(&format!(
            concat!(
                r"(?i)^,\s*wie\s+(?:(?:z\.\s?B\.|zum Beispiel|beispielsweise|etwa|u\.\s?a\.)\s|",
                r"{name}(?:(?:\s*[,/&]\s*|\s+(?:und|oder|sowie)\s+){name})*\s*(?:$|[\r\n.;)(]))"
            ),
            name = NAME
        ))
        .expect("examples after a comma")
    });
    static HEARD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\b(?:habe|hatte|haben|hatten)\b").unwrap());
    static MYSELF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:mich|uns)\b").unwrap());
    static RESEARCH: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\b(?:lese|las|gelesen|recherchiert)\b").unwrap());
    static MACHINES: LazyLock<Regex> = LazyLock::new(|| {
        const DEVICE: &str = r"[\p{L}-]*(?:maschinen?|anlagen?|geräte?n?|werkzeuge?n?|parametern?|regler|ventile?|motoren|pressen?|roboter)";
        Regex::new(&format!(
            r"(?i)\b{DEVICE}\s+(?:\w+\s+){{0,2}}ein(?:gestellt|stellen)\b|\beinstellen\s+(?:von|der|des)\s+(?:\w+\s+)?{DEVICE}\b"
        ))
        .expect("machine settings")
    });
    if EXAMPLES.is_match(&text[mark.start()..]) {
        return true;
    }
    let part = mark.as_str().to_lowercase();
    if part.contains("eingestellt") || part.contains("einstellen") {
        return MACHINES.is_match(text);
    }
    if RESEARCH.is_match(&part) {
        return false;
    }
    part.contains("gehört") && !HEARD.is_match(text)
        || part.contains("informiert") && !MYSELF.is_match(text)
}

/// Precompute ranges once per text, including a first wrapped item without
/// its bullet and bullets copied on a line of their own. Keep the original
/// bytes so exact quotes still include the denial and retain their offsets.
pub(crate) fn denied_items(text: &str) -> impl Fn(usize) -> bool {
    qualified_items(text, denial_heading)
}

/// Wrapped lines belong to the same bullet. Plain-text imports may
/// remove the indentation before a continuation such as "am Wochenende".
pub(crate) fn continues_item(previous: &str, line: &str) -> bool {
    let next = line.trim();
    !next.is_empty()
        && !next.ends_with(':')
        && !next.starts_with("Ich ")
        && bullet(next).is_none()
        && heading(next).is_none()
        && (wraps(previous, line, true)
            || !previous.trim_end().ends_with(['.', '!', '?', ':'])
                && next.starts_with(char::is_lowercase))
}

/// Retain headings and their list items as a single unit for review.
pub(crate) fn qualified_items(
    text: &str,
    qualifier: impl Fn(&str) -> bool,
) -> impl Fn(usize) -> bool {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    if text.contains('\n') {
        let mut start = None;
        let mut wrapped = false;
        let mut previous_item = None;
        let mut end = 0;
        for raw in text.split_inclusive('\n') {
            let at = end;
            end += raw.len();
            let line = raw.trim();
            let item = bullet(line);
            let continuation = previous_item.is_some_and(|prev| continues_item(prev, raw));
            previous_item = (item.is_some() || continuation).then_some(raw);
            if let Some(first) = start {
                // Markdown and PDF imports can insert blank lines before or
                // between bullets. Do not absorb a new free-standing sentence.
                if line.is_empty() {
                    wrapped = false;
                    continue;
                }
                if item.is_some() || continuation {
                    wrapped = item == Some("");
                    continue;
                }
                if wrapped && heading(line).is_none() {
                    wrapped = false;
                    continue;
                }
                ranges.push(first..at);
                start = None;
            }
            if qualifier(line) {
                start = Some(end);
                wrapped = true;
            }
        }
        if let Some(first) = start {
            ranges.push(first..end);
        }
    }
    move |at| {
        ranges
            .get(ranges.partition_point(|r| r.end <= at))
            .is_some_and(|r| r.contains(&at))
    }
}

/// Apply the same exclusions to dictionary matches and manually named skills.
/// Only a denial attached to this skill counts, not one in the next clause.
pub(crate) fn denied(text: &str, start: usize, end: usize) -> bool {
    static NEITHER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:weder|neither)\s+(?:[\p{L}\d+#./-]+(?:\s+[\p{L}\d+#./-]+)*,?\s+(?:noch|nor)\s+)*$")
            .expect("neither X nor Y")
    });
    // Keep the link to the skill narrow. "Nie Probleme mit Docker" says
    // something quite different from "noch nie mit Docker gearbeitet".
    static NEVER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\b(?:nie(?:mals)?|never)\s+(?:(?:zuvor|before)\s+)?",
            r"(?:(?:mit|in|an|auf|einen?|used|using|worked\s+with|with|had\s+experience\s+with)\s+)?",
            r"(?:[\w+#./-]+(?:\s*,\s*|\s+(?:und|oder|and|or)\s+)){0,6}$"
        ))
        .expect("never used a skill")
    });
    static AFTER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)^(?:\s+(?:und|oder)\s+[\p{L}\d+#.-]+)?[ \t]*(?:[:(–-]\s*)?",
            r"(?:\s*(?:(?:beherrsche|kenne|kann|nutze|verwende|spreche|verstehe|habe|hatte|bin|war|besitze|lerne|brauche)\s+ich(?:\s+mich)?|",
            r"(?:beherrschen|kennen|können|nutzen|verwenden|sprechen|verstehen|haben|lernen|brauchen)\s+wir|",
            r"(?:ist|sind|war|waren)\s+(?:mir|uns))\s+)?",
            r"(?:(?:noch|bisher|bislang|leider|aktuell|derzeit|gar|überhaupt|völlig)\s+)*",
            r"(?:\s*(?:nicht|nie|niemals)(?:\s+(?:beherrscht|gelernt|genutzt|benutzt|gearbeitet|verwendet|eingesetzt|angewendet|bekannt|vertraut|aus|umgehen))?",
            r"|\s*(?:nein|unbekannt|fremd|nichts\s+zu\s+tun|fehl(?:t|en)(?:\s+mir)?(?:\s+(?:noch|bisher|leider))*)",
            r"|kein(?:en?|erlei)?(?:\s+(?:[\p{L}-]*(?:Erfahrung(?:en)?|Kenntnisse)|Praxis|Ahnung|Kontakt|Berührung(?:spunkte)?|Routine|Übung))?)",
            r"[ \t]*(?:$|[\n\r,;.!?)]|\b(?:aber|und)\b)"
        ))
        .expect("skill followed by an explicit denial")
    });
    // "Mir fehlt die Praxis mit X" and "keinen Kontakt mit X" name the
    // missing experience first, sometimes followed by a short list.
    static LACKING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\b(?:fehl(?:t|en|te|ten)\s+(?:[\p{L}-]+\s+){0,4}?|kein(?:e[nrms]?|erlei)?\s+(?:[\p{L}-]+\s+)?)",
            r"(?:[\p{L}-]*(?:erfahrung(?:en)?|kenntnisse?)|praxis|routine|wissen|ahnung|kontakt|berührung(?:spunkte)?)\s+",
            r"(?:mit|in|im|von|zu|bei|über)\s+(?:(?:der|dem|den|das|die)\s+)?",
            r"(?:[\w+#./-]+(?:\s*[,/]\s*|\s+(?:und|oder)\s+)){0,6}$"
        ))
        .expect("missing experience with a skill")
    });
    if negated(text, start, end) || AFTER.is_match(&text[end..]) {
        return true;
    }
    let before = &text[..start];
    let mut from = before.len().saturating_sub(200);
    while !before.is_char_boundary(from) {
        from += 1;
    }
    [&*NEITHER, &*NEVER, &*LACKING]
        .iter()
        .any(|p| p.is_match(&before[from..]))
}

/// Recognised skills by display name, in order of first mention.
/// Explicitly negated mentions ("keine Erfahrung mit Docker") do not count.
pub fn skills(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    mentions(text)
        .into_iter()
        .map(|(skill, _)| skill)
        .filter(|skill| seen.insert(*skill))
        .map(str::to_owned)
        .collect()
}

/// Skills the job mentions but the CV does not.
pub fn gaps(cv: &str, job: &str) -> Vec<String> {
    let present: HashSet<_> = mentions(cv).into_iter().map(|(s, _)| s).collect();
    skills(job)
        .into_iter()
        .filter(|skill| !present.contains(skill.as_str()))
        .collect()
}

/// Keep the positions of positive matches from the complete text. Analysing
/// each passage again in isolation can lose a negation on the preceding line.
fn sourced_mentions(
    cv: &str,
    hits: impl Iterator<Item = (&'static str, Range<usize>)>,
) -> impl Iterator<Item = (&'static str, &str)> {
    let mut parts = passages(cv).into_iter().peekable();
    hits.filter_map(move |(skill, hit)| {
        while parts.peek().is_some_and(|p| p.end <= hit.start) {
            parts.next();
        }
        let start = parts.peek()?.start;
        while parts.peek().is_some_and(|p| p.end < hit.end) {
            parts.next();
        }
        Some((skill, &cv[start..parts.peek()?.end]))
    })
}

/// Every recognised skill with its first positive passage.
pub fn sources(cv: &str) -> Vec<(String, String)> {
    let mut seen = HashSet::new();
    sourced_mentions(cv, mentions(cv).into_iter())
        .filter(|(skill, _)| seen.insert(*skill))
        .map(|(skill, line)| (skill.to_owned(), line.to_owned()))
        .collect()
}

/// Keep explicit denials for the entire CV. A skill can have a genuine
/// personal example as well as a conflicting statement on a different line.
pub(crate) struct SkillPassages {
    pub known: Vec<(String, String)>,
    pub conflicting: Vec<String>,
    pub mentioned: Vec<String>,
    /// Every recognised skill with a personal source, even a disputed one.
    pub own: Vec<String>,
    denied: HashSet<&'static str>,
    personal: documents::PersonalPositions,
}

enum LiteralSource {
    Personal(String),
    Conflicting,
    Mentioned,
}

impl SkillPassages {
    /// An additional word entered by hand may be outside the dictionary.
    /// Apply the same position checks and account for a denied alias.
    pub(crate) fn additional(&self, cv: &str, skill: &str) -> Option<String> {
        match literal_source(cv, skill, Some(self))? {
            LiteralSource::Personal(passage) => Some(passage),
            _ => None,
        }
    }
}

pub(crate) fn skill_passages(cv: &str, confirmed: &[String]) -> SkillPassages {
    let source = PersonalSkills::new(cv);
    let mut seen = HashSet::new();
    let mut known = Vec::new();
    let mut conflicting = Vec::new();
    for (name, line) in source.entries {
        if seen.insert(name) {
            if source.denied.contains(name) {
                conflicting.push(name.to_owned());
            } else {
                known.push((name.to_owned(), line.to_owned()));
            }
        }
    }
    let mut result = SkillPassages {
        known,
        conflicting,
        mentioned: source
            .named
            .into_iter()
            .filter(|name| !seen.contains(name))
            .map(str::to_owned)
            .collect(),
        own: seen.iter().map(|name| (*name).to_owned()).collect(),
        denied: source.denied,
        personal: source.personal,
    };
    for name in confirmed {
        if seen.contains(name.as_str()) || result.mentioned.contains(name) {
            continue;
        }
        match literal_source(cv, name, Some(&result)) {
            Some(LiteralSource::Personal(line)) => result.known.push((name.clone(), line)),
            Some(LiteralSource::Conflicting) => result.conflicting.push(name.clone()),
            Some(LiteralSource::Mentioned) => result.mentioned.push(name.clone()),
            None => (),
        }
    }
    result
}

/// One literal skill supplied by the applicant, with enough context to check it.
/// Search the whole text so a line break cannot hide a preceding negation.
pub fn skill_source(cv: &str, skill: &str) -> Option<String> {
    match literal_source(cv, skill, None)? {
        LiteralSource::Personal(passage) => Some(passage),
        _ => None,
    }
}

/// The spelling of a skill named by hand, across line breaks.
pub(crate) fn literal_pattern(skill: &str) -> Option<Regex> {
    let words = skill.split_whitespace().map(regex::escape);
    let phrase = words.collect::<Vec<_>>().join(r"\s+");
    Regex::new(&format!("(?i){phrase}")).ok()
}

fn literal_source(cv: &str, skill: &str, profile: Option<&SkillPassages>) -> Option<LiteralSource> {
    let skill = skill.trim();
    if skill.contains([',', ';', '\n', '\r'])
        || !skill.chars().any(char::is_alphabetic)
        || skill.chars().count() > 100
    {
        return None;
    }
    static DENIAL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)\b(?:kein(?:e[nrms]?)?|ohne|nicht|weder|noch nicht|nie(?:mals)?|no|not|never|without|neither)\b",
        )
        .expect("negative phrase")
    });
    if DENIAL.is_match(skill) {
        return None;
    }
    let pattern = literal_pattern(skill)?;
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '#' | '+');
    let mut links = LINKS.find_iter(cv).peekable();
    let in_denial = denied_items(cv);
    // A literal "Java" can be the first part of the longer name
    // "Java Script", including at a PDF line break. Use the same spans
    // as the dictionary, and still allow a separate Java mention.
    let java = skill.eq_ignore_ascii_case("Java").then(|| {
        mentions(cv)
            .into_iter()
            .filter_map(|(name, range)| (name == "Java").then_some(range.start))
            .collect::<HashSet<_>>()
    });
    let mut first = None;
    let mut mentioned = false;
    let mut negative = profile.is_some_and(|p| {
        !p.denied.is_empty() && skills(skill).iter().any(|s| p.denied.contains(s.as_str()))
    });
    for hit in pattern.find_iter(cv) {
        if java
            .as_ref()
            .is_some_and(|positions| !positions.contains(&hit.start()))
        {
            continue;
        }
        let before = &cv[..hit.start()];
        let after = &cv[hit.end()..];
        if before.ends_with(word) || after.starts_with(word) {
            continue;
        }
        while links.peek().is_some_and(|link| link.end() <= hit.start()) {
            links.next();
        }
        if links.peek().is_some_and(|link| link.start() < hit.end()) {
            continue;
        }
        if in_denial(hit.start()) || denied(cv, hit.start(), hit.end()) {
            if !profile.is_some_and(|p| p.personal.belongs_to_others(&hit.range())) {
                negative = true;
            }
            continue;
        }
        if profile.is_some_and(|p| !p.personal.contains(&hit.range()) || aside(cv, &hit.range())) {
            mentioned = true;
            continue;
        }
        if first.is_some() {
            continue;
        }
        // Keep the hit in view on long lines. Do not mix in other sentences.
        let stop = ['\n', '.', ';', '!', '?'];
        let start = before
            .char_indices()
            .rev()
            .take(60)
            .take_while(|(_, c)| !stop.contains(c))
            .last()
            .map_or(hit.start(), |(i, _)| i);
        let end = hit.end()
            + after
                .char_indices()
                .take(60)
                .take_while(|(_, c)| !stop.contains(c))
                .last()
                .map_or(0, |(i, c)| i + c.len_utf8());
        first = Some(LiteralSource::Personal(cv[start..end].trim().to_owned()));
        // A general text search only needs the first positive occurrence.
        // For a new claim, scan the remainder for an explicit denial too.
        if profile.is_none() {
            return first;
        }
    }
    if first.is_some() && negative {
        return Some(LiteralSource::Conflicting);
    }
    first.or_else(|| mentioned.then_some(LiteralSource::Mentioned))
}

#[derive(Default)]
pub(crate) struct Comparison {
    pub matched: Vec<String>,
    pub mentioned: Vec<String>,
    pub conflicting: Vec<String>,
    pub missing: Vec<String>,
    pub evidence: Vec<String>,
}

/// Track eligible positions separately from the names in the document.
/// A later personal example never qualifies an earlier supplier list.
struct PersonalSkills<'a> {
    named: Vec<&'static str>,
    personal: documents::PersonalPositions,
    denied: HashSet<&'static str>,
    entries: Vec<(&'static str, &'a str)>,
}

impl<'a> PersonalSkills<'a> {
    fn new(cv: &'a str) -> Self {
        let mut denied = HashSet::new();
        let personal = documents::personal_positions(cv);
        let mut named = Vec::new();
        let mut seen = HashSet::new();
        let hits = collect_mentions(cv, |name, hit, negative| {
            if negative && !personal.belongs_to_others(&hit) {
                denied.insert(name);
            } else if seen.insert(name) {
                named.push(name);
            }
        });
        let entries = sourced_mentions(
            cv,
            hits.into_iter()
                .filter(|(_, hit)| personal.contains(hit) && !aside(cv, hit)),
        )
        .collect();
        Self {
            named,
            personal,
            denied,
            entries,
        }
    }

    /// Keep the entire source passage, including all qualifications.
    /// The shorter personal clause is only used to locate the hit.
    fn passages(&self, wanted: &[String]) -> impl Iterator<Item = &'a str> {
        let wanted: HashSet<_> = wanted.iter().map(String::as_str).collect();
        let mut seen = HashSet::new();
        self.entries.iter().filter_map(move |&(name, passage)| {
            (wanted.contains(name) && seen.insert(passage)).then_some(passage)
        })
    }

    fn disputed_passages(&self) -> HashSet<&'a str> {
        self.entries
            .iter()
            .filter_map(|&(name, line)| self.denied.contains(name).then_some(line))
            .collect()
    }
}

/// Skills with an explicit denial by the applicant, wherever it stands.
pub(crate) fn denied_skills(cv: &str) -> HashSet<&'static str> {
    PersonalSkills::new(cv).denied
}

/// Skills with a personal source anywhere in the CV.
pub(crate) fn personal_skills(cv: &str) -> HashSet<&'static str> {
    let entries = PersonalSkills::new(cv).entries;
    entries.into_iter().map(|(name, _)| name).collect()
}

pub(crate) fn comparison(cv: &str, job: &str) -> Comparison {
    let mut result = Comparison::default();
    let wanted = skills(job);
    if wanted.is_empty() {
        return result;
    }
    let cv = PersonalSkills::new(cv);
    let own: HashSet<_> = cv.entries.iter().map(|(name, _)| *name).collect();
    for name in wanted {
        let term = name.as_str();
        if own.contains(term) && cv.denied.contains(term) {
            result.conflicting.push(name);
        } else if own.contains(term) {
            result.matched.push(name);
        } else if cv.named.contains(&term) || cv.denied.contains(term) {
            result.mentioned.push(name);
        } else {
            result.missing.push(name);
        }
    }
    // A disputed claim can occur in the same sentence as a valid match,
    // even if the disputed skill isn't mentioned by the employer.
    let disputed = cv.disputed_passages();
    result.evidence = cv
        .passages(&result.matched)
        .filter(|line| !disputed.contains(line))
        .map(str::to_owned)
        .collect();
    result
}

fn mentions(text: &str) -> Vec<(&'static str, Range<usize>)> {
    collect_mentions(text, |_, _, _| {})
}

fn collect_mentions(
    text: &str,
    mut on_mention: impl FnMut(&'static str, Range<usize>, bool),
) -> Vec<(&'static str, Range<usize>)> {
    let links: Vec<_> = LINKS.find_iter(text).map(|m| m.range()).collect();
    let mut found = Vec::new();
    let in_denial = denied_items(text);
    let mut negated_end = None;
    let mut at = 0;
    while let Some(hit) = LEXICON
        .pattern
        .captures_at(text, at)
        .and_then(|captures| captures.get(1))
    {
        at = hit.end();
        if links
            .iter()
            .any(|l| l.start < hit.end() && hit.start() < l.end)
        {
            continue;
        }
        let key = hit
            .as_str()
            .to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let lexicon = &*LEXICON;
        let Some(alias) = lexicon.aliases.get(&key).or_else(|| {
            let plain = key.replace(['-', '‐', '‑'], " ");
            let spelling = plain.split_whitespace().collect::<Vec<_>>().join(" ");
            lexicon.aliases.get(&spelling)
        }) else {
            continue;
        };
        if !accepted(text, hit.start(), hit.end(), alias) {
            continue;
        }
        let negated = in_denial(hit.start())
            || denied(text, hit.start(), hit.end())
            || negated_end.is_some_and(|end: usize| LIST_GAP.is_match(&text[end..hit.start()]));
        on_mention(alias.skill, hit.range(), negated);
        if negated {
            negated_end = Some(hit.end());
        } else {
            found.push((alias.skill, hit.range()));
        }
    }
    found
}

fn accepted(text: &str, start: usize, end: usize, alias: &Alias) -> bool {
    let hit = &text[start..end];
    let usual = hit == alias.spelling || (hit.len() > 3 && hit == alias.spelling.to_uppercase());
    match alias.rule {
        Rule::Plain => true,
        Rule::Cased => usual || listed(text, start, end, false),
        Rule::Strict => (usual || hit.len() > 1) && listed(text, start, end, usual),
    }
}

/// Whether a word stands in an enumeration or, with `words`, next to a connecting word.
fn listed(text: &str, start: usize, end: usize, words: bool) -> bool {
    const DELIMITERS: &[char] = &[',', ';', '/', '|', '•', '·', '(', ')', ':', '\n'];
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let line = text[line_start..].lines().next().unwrap_or_default();
    let lower = line.to_lowercase();
    if [
        "führerschein",
        "fahrerlaubnis",
        "driving licen",
        "driver's licen",
    ]
    .iter()
    .any(|w| lower.contains(w))
    {
        return false;
    }
    let before = text[line_start..start].trim_end();
    let after = text[end..].split('\n').next().unwrap_or_default().trim();
    let bare = bullet(&format!("{} x", before.trim())).is_some_and(|rest| rest == "x");
    let word_before = before
        .rsplit(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or_default()
        .to_lowercase();
    let word_after = after
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or_default()
        .to_lowercase();
    let linked_before = words
        && matches!(
            word_before.as_str(),
            "in" | "mit" | "with" | "und" | "and" | "or" | "oder" | "von" | "of" | "using"
        );
    let linked_after = words
        && matches!(
            word_after.as_str(),
            "und" | "and" | "or" | "oder" | "developer" | "engineer" | "entwickler"
        );
    let starts = before.is_empty() || bare || before.ends_with(DELIMITERS) || linked_before;
    let ends = after.is_empty()
        || after.starts_with(DELIMITERS)
        || linked_after
        || (linked_before && after.starts_with('.') && (end - start > 1 || after == "."))
        // "in Go mit ..." is clear for Go, C and R, "in German companies" is not.
        || (linked_before
            && end - start <= 2
            && after.starts_with(char::is_alphabetic)
            && !matches!(word_after.as_str(), "to" | "live" | "nach" | "bis"))
        || (words && after.starts_with('-') && linked_after_hyphen(after));
    starts && ends
}

fn linked_after_hyphen(after: &str) -> bool {
    let rest = after[1..].to_lowercase();
    ["entwickl", "kenntnis", "erfahrung", "programm"]
        .iter()
        .any(|w| rest.starts_with(w))
}

// ---------------------------------------------------------------- Structure

pub fn bullet(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let first = line.chars().next()?;
    let rest = &line[first.len_utf8()..];
    match first {
        '•' | '▪' | '●' | '■' | '◦' | '‣' | '○' | '➤' | '✓' => {
            Some(rest.trim_start())
        }
        '-' | '*' | '+' | '–' | '·' if rest.starts_with([' ', '\t']) => Some(rest.trim_start()),
        _ => None,
    }
}

pub(crate) fn heading(line: &str) -> Option<(usize, &str)> {
    let line = line.trim();
    let level = line.bytes().take_while(|b| *b == b'#').count();
    if (1..=6).contains(&level) && line[level..].starts_with([' ', '\t']) {
        return Some((level.min(3), line[level..].trim()));
    }
    let title = line.trim_end_matches(':').trim_end().to_lowercase();
    let known = matches!(
        title.as_str(),
        "profil"
            | "kurzprofil"
            | "über mich"
            | "persönliche daten"
            | "kontakt"
            | "berufserfahrung"
            | "beruflicher werdegang"
            | "praktische erfahrung"
            | "praktika"
            | "projekte"
            | "ausbildung"
            | "bildungsweg"
            | "studium"
            | "schulbildung"
            | "weiterbildung"
            | "weiterbildungen"
            | "zertifikate"
            | "kenntnisse"
            | "fähigkeiten"
            | "kompetenzen"
            | "it-kenntnisse"
            | "sprachen"
            | "sprachkenntnisse"
            | "ehrenamt"
            | "interessen"
            | "hobbys"
            | "relevante erfahrung"
            | "profile"
            | "summary"
            | "about me"
            | "contact"
            | "experience"
            | "work experience"
            | "professional experience"
            | "projects"
            | "education"
            | "certifications"
            | "certificates"
            | "skills"
            | "technical skills"
            | "languages"
            | "volunteering"
            | "interests"
    );
    known.then_some((1, line.trim_end_matches(':')))
}

/// Whether `next` is the wrapped rest of `previous` instead of a new entry.
fn wraps(previous: &str, next: &str, in_bullet: bool) -> bool {
    if next.trim().is_empty()
        || bullet(next).is_some()
        || heading(next).is_some()
        || heading(previous).is_some()
        || previous.contains(" | ")
        || next.contains(" | ")
    {
        return false;
    }
    if in_bullet && next.starts_with([' ', '\t']) {
        return true;
    }
    let previous = previous.trim();
    let length = previous.chars().count();
    if previous.ends_with(['.', ';', ':', '!', '?']) {
        return false;
    }
    previous.ends_with([',', '-', '&', '/'])
        || length >= 60
        || (length >= 30 && next.trim_start().starts_with(char::is_lowercase))
}

/// Byte ranges of unchanged CV entries.
fn passages(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut current: Option<(usize, usize, &str)> = None;
    let mut offset = 0;
    for raw in text.split_inclusive('\n') {
        let line = raw.trim_end();
        let start = offset + (line.len() - line.trim_start().len());
        let end = offset + line.len();
        offset += raw.len();
        if let Some((from, to, previous)) = current {
            if wraps(previous, line, bullet(&text[from..]).is_some()) {
                current = Some((from, end, line));
                continue;
            }
            out.push(from..to);
        }
        current = (!line.is_empty()).then_some((start, end, line));
    }
    if let Some((from, to, _)) = current {
        out.push(from..to);
    }
    out
}

// ---------------------------------------------------------------- Export

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Body,
    Heading(usize),
    Bullet,
}

/// Drafts allow inline markup. The report writer supplies literal fields
/// and identifies the end of each record without interpreting their text.
#[derive(Clone, Copy, PartialEq)]
pub enum Layout {
    Draft,
    Field,
    WithNextField,
}

/// One paragraph of an exported document. `gap` stands for a blank line before it.
pub struct Block {
    pub style: Style,
    pub gap: bool,
    pub text: String,
    pub layout: Layout,
}

impl Block {
    pub fn runs(&self) -> Vec<(&str, bool)> {
        if self.layout != Layout::Draft {
            vec![(&self.text, false)]
        } else {
            runs(&self.text)
        }
    }
}

/// The paragraphs of a draft, the same for Word and PDF.
pub fn blocks(text: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut gap = false;
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        index += 1;
        let content = line.trim();
        if content.is_empty() || is_rule(content) {
            gap = !out.is_empty();
            continue;
        }
        let (style, text) = if let Some((level, title)) = heading(content) {
            (Style::Heading(level), title.to_owned())
        } else if let Some(item) = bullet(content) {
            let mut joined = item.to_owned();
            let mut previous = line;
            while index < lines.len() && wraps(previous, lines[index], true) {
                previous = lines[index];
                joined.push(' ');
                joined.push_str(previous.trim());
                index += 1;
            }
            (Style::Bullet, joined)
        } else {
            (Style::Body, content.to_owned())
        };
        out.push(Block {
            style,
            gap,
            text,
            layout: Layout::Draft,
        });
        gap = false;
    }
    out
}

/// Splits `**bold**` parts from the rest.
pub fn runs(text: &str) -> Vec<(&str, bool)> {
    static BOLD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\*\*([^\s*](?:[^*]*[^\s*])?)\*\*").expect("bold pattern"));
    let mut out = Vec::new();
    let mut at = 0;
    for captures in BOLD.captures_iter(text) {
        let (Some(all), Some(inner)) = (captures.get(0), captures.get(1)) else {
            continue;
        };
        out.push((&text[at..all.start()], false));
        out.push((inner.as_str(), true));
        at = all.end();
    }
    out.push((&text[at..], false));
    out.retain(|(part, _)| !part.is_empty());
    out
}

pub enum Content<'a> {
    Draft(&'a str),
    Report(Vec<Block>),
}

impl<'a> From<&'a str> for Content<'a> {
    fn from(text: &'a str) -> Self {
        Self::Draft(text)
    }
}

/// The selected format determines the required suffix before rendering.
pub fn export_as<'a>(path: &Path, format: &str, content: impl Into<Content<'a>>) -> Result<()> {
    let output = documents::Output::for_format(path, format)?;
    output.write(&render_content(output.path(), content.into())?)
}

#[cfg(test)]
pub fn export(path: &Path, text: &str) -> Result<()> {
    export_as(path, &extension(path), text)
}

/// Build the file once so that an archive and its export are identical.
pub fn render(path: &Path, text: &str) -> Result<Vec<u8>> {
    render_content(path, Content::Draft(text))
}

fn render_content(path: &Path, content: Content<'_>) -> Result<Vec<u8>> {
    use Content::{Draft, Report};
    if matches!(content, Draft(text) if text.trim().is_empty())
        || matches!(&content, Report(fields) if fields.is_empty())
    {
        bail!(tr!("Text is empty.", "Der Text ist leer."));
    }
    match (extension(path).as_str(), content) {
        ("docx", Draft(text)) => docx_bytes(&blocks(text)),
        ("docx", Report(fields)) => docx_bytes(&fields),
        ("pdf", data) => {
            let title = path.file_stem().unwrap_or_default().to_string_lossy();
            match data {
                Draft(text) => documents::pdf(&title, text),
                Report(fields) => documents::pdf_blocks(&title, &fields),
            }
        }
        ("md" | "markdown" | "txt" | "text", Draft(text)) => {
            Ok(format!("{}\n", text.trim_end()).into_bytes())
        }
        (_, Report(_)) => bail!(tr!(
            "Choose PDF or DOCX for the report.",
            "Für den Nachweis bitte PDF oder DOCX wählen."
        )),
        _ => bail!(tr!(
            "Unsupported export format. Use PDF, DOCX, MD or TXT.",
            "Nicht unterstütztes Exportformat. Möglich sind PDF, DOCX, MD und TXT."
        )),
    }
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/></Types>"#;

const PACKAGE_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

const DOCUMENT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/></Relationships>"#;

const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="Calibri" w:cs="Calibri"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="40" w:line="259" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="280" w:after="80"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:color w:val="1F3864"/><w:sz w:val="28"/><w:szCs w:val="28"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="200" w:after="60"/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:b/><w:sz w:val="25"/><w:szCs w:val="25"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="140" w:after="40"/><w:outlineLvl w:val="2"/></w:pPr><w:rPr><w:b/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="ListBullet"><w:name w:val="List Bullet"/><w:basedOn w:val="Normal"/><w:qFormat/><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr></w:style></w:styles>"#;

const NUMBERING: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:abstractNum w:abstractNumId="0"><w:multiLevelType w:val="hybridMultilevel"/><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:pStyle w:val="ListBullet"/><w:lvlText w:val="•"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="360" w:hanging="260"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#;

fn docx_bytes(fields: &[Block]) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let document = paragraphs_xml(fields);
    for (name, content) in [
        ("[Content_Types].xml", CONTENT_TYPES),
        ("_rels/.rels", PACKAGE_RELS),
        ("word/document.xml", document.as_str()),
        ("word/_rels/document.xml.rels", DOCUMENT_RELS),
        ("word/styles.xml", STYLES),
        ("word/numbering.xml", NUMBERING),
    ] {
        zip.start_file(name, SimpleFileOptions::default())?;
        zip.write_all(content.as_bytes())?;
    }
    Ok(zip.finish()?.into_inner())
}

#[cfg(test)]
fn document_xml(text: &str) -> String {
    paragraphs_xml(&blocks(text))
}

fn paragraphs_xml(fields: &[Block]) -> String {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#,
    );
    for block in fields {
        xml.push_str("<w:p><w:pPr>");
        match block.style {
            Style::Heading(level) => {
                xml.push_str(&format!(r#"<w:pStyle w:val="Heading{level}"/>"#));
            }
            Style::Bullet => xml.push_str(r#"<w:pStyle w:val="ListBullet"/>"#),
            Style::Body => {}
        }
        if block.layout != Layout::Draft {
            if block.layout == Layout::WithNextField {
                xml.push_str("<w:keepNext/>");
            }
            xml.push_str("<w:keepLines/>");
        }
        if block.gap && !matches!(block.style, Style::Heading(_)) {
            xml.push_str(r#"<w:spacing w:before="160"/>"#);
        }
        xml.push_str("</w:pPr>");
        for (part, bold) in block.runs() {
            push_run(&mut xml, part, bold);
        }
        xml.push_str("</w:p>");
    }
    xml.push_str(r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1134" w:header="709" w:footer="709" w:gutter="0"/></w:sectPr></w:body></w:document>"#);
    xml
}

/// Decorative separators such as `---` or `=====`.
fn is_rule(line: &str) -> bool {
    line.len() >= 3
        && ["-", "=", "_", "*"].iter().any(|c| {
            line.trim_matches(c.chars().next().unwrap_or('-'))
                .is_empty()
        })
}

fn push_run(xml: &mut String, text: &str, bold: bool) {
    let clean: String = text
        .chars()
        .filter(|c| *c == '\t' || !(c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}')))
        .collect();
    xml.push_str("<w:r>");
    if bold {
        xml.push_str("<w:rPr><w:b/></w:rPr>");
    }
    for (index, part) in clean.split('\t').enumerate() {
        if index > 0 {
            xml.push_str("<w:tab/>");
        }
        if !part.is_empty() {
            xml.push_str(&format!(
                r#"<w:t xml:space="preserve">{}</w:t>"#,
                escape(part)
            ));
        }
    }
    xml.push_str("</w:r>");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicU32, Ordering},
    };

    // Inspect individual positive occurrences, even if a separate denial
    // will keep the skill out of the user's suggested draft passages.
    fn evidence(cv: &str, job: &str) -> Vec<String> {
        PersonalSkills::new(cv)
            .passages(&skills(job))
            .map(str::to_owned)
            .collect()
    }

    struct Dir(PathBuf);

    impl Dir {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("cv-test-{}-{id}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            fs::write(&path, bytes).unwrap();
            path
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn docx(parts: &[(&str, &str)]) -> Vec<u8> {
        let mut types = String::from("<Types>");
        for (name, _) in parts {
            let kind = if name.contains("header") {
                "header"
            } else {
                "document.main"
            };
            types.push_str(&format!(
                r#"<Override PartName="/{name}" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml"/>"#
            ));
        }
        types.push_str("</Types>");
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in [("[Content_Types].xml", types.as_str())]
            .iter()
            .chain(parts)
        {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn body(content: &str) -> String {
        format!(r#"<w:document xmlns:w="w" xmlns:mc="mc"><w:body>{content}</w:body></w:document>"#)
    }

    fn pdf(stream: &str) -> Vec<u8> {
        let objects = [
            "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
            "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_owned(),
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>".to_owned(),
            format!("<</Length {}>>stream\n{stream}\nendstream", stream.len()),
            "<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>".to_owned(),
        ];
        let mut out = String::from("%PDF-1.4\n");
        let mut offsets = Vec::new();
        for (i, object) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.push_str(&format!("{} 0 obj\n{object}\nendobj\n", i + 1));
        }
        let xref = out.len();
        out.push_str("xref\n0 6\n0000000000 65535 f \n");
        for offset in offsets {
            out.push_str(&format!("{offset:010} 00000 n \n"));
        }
        out.push_str(&format!(
            "trailer<</Size 6/Root 1 0 R>>\nstartxref\n{xref}\n%%EOF"
        ));
        out.into_bytes()
    }

    #[test]
    fn resume_text_and_original_follow_the_opened_file_after_replacement() -> Result<()> {
        let dir = tempfile::tempdir()?;
        for ext in ["pdf", "docx"] {
            let name = format!("CV.{ext}");
            let path = dir.path().join(&name);
            let first = render(&path, "Erste Fassung")?;
            fs::write(&path, &first)?;
            let input = File::open(&path)?;
            fs::rename(&path, dir.path().join(format!("Alt.{ext}")))?;
            fs::write(&path, render(&path, "Neue Fassung")?)?;

            let saved = read_resume(&path, input)?;
            assert_eq!(saved.text, "Erste Fassung");
            assert_eq!(saved.original, Some((name, first)));
            assert!(!saved.too_large);
            assert_eq!(read(&path)?, "Neue Fassung");
        }
        Ok(())
    }

    #[test]
    fn reads_text_encodings() {
        let dir = Dir::new();
        let utf8 = dir.file(
            "a.TXT",
            "\u{feff}Jörg\r\n\r\n\r\nRust\u{a0}1  \r\n".as_bytes(),
        );
        assert_eq!(read(&utf8).unwrap(), "Jörg\n\nRust 1");
        let ansi = dir.file("b.md", b"J\xF6rg \x80 \x96");
        assert_eq!(read(&ansi).unwrap(), "Jörg € –");
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend("Jörg".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(read(&dir.file("c.txt", &bytes)).unwrap(), "Jörg");
    }

    #[test]
    fn rejects_unusable_files() {
        let dir = Dir::new();
        for (name, bytes) in [
            ("a.exe", &b"Text"[..]),
            ("a.txt", b"a\0b"),
            ("b.txt", b" \n "),
            ("a.docx", b"no zip"),
            ("b.docx", b"\xD0\xCF\x11\xE0rest"),
            ("a.pdf", b"no pdf"),
            ("b.pdf", b"%PDF-1.4 broken"),
        ] {
            assert!(read(&dir.file(name, bytes)).is_err(), "{name}");
        }
        assert!(read(&dir.0).is_err());
        assert!(read(&dir.0.join("missing.txt")).is_err());
        let big = dir.0.join("big.txt");
        File::create(&big).unwrap().set_len(MAX_FILE + 1).unwrap();
        assert!(read(&big).unwrap_err().to_string().contains("20 MB"));
        let long = dir.file("long.txt", "Rust ".repeat(MAX_TEXT / 4).as_bytes());
        assert!(read(&long).unwrap_err().to_string().contains("zu lang"));
    }

    #[test]
    fn reads_docx_structure() {
        let xml = body(
            r#"<w:p><w:pPr><w:tabs><w:tab w:val="left"/></w:tabs></w:pPr><w:r><w:t>R&amp;D &#8211; </w:t></w:r><w:r><w:tab/><w:t>Rust</w:t></w:r></w:p>
            <w:p><w:pPr><w:numPr><w:numId w:val="3"/></w:numPr></w:pPr><w:r><w:t>Punkt</w:t></w:r></w:p>
            <w:p><w:del><w:r><w:t>alt</w:t></w:r></w:del><w:ins><w:r><w:t>neu</w:t></w:r></w:ins><w:r><w:rPr><w:vanish/></w:rPr><w:t>geheim</w:t></w:r></w:p>
            <w:p><w:r><mc:AlternateContent><mc:Choice><w:txbxContent><w:p><w:r><w:t>Box</w:t></w:r></w:p></w:txbxContent></mc:Choice><mc:Fallback><w:p><w:r><w:t>Box</w:t></w:r></w:p></mc:Fallback></mc:AlternateContent></w:r></w:p>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>2020</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Foo</w:t></w:r></w:p></w:tc></w:tr>
            <w:tr><w:tc><w:p><w:r><w:t>2021</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Bar</w:t></w:r></w:p><w:p><w:r><w:t>Baz</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
        );
        let header = r#"<w:hdr xmlns:w="w"><w:p><w:r><w:t>Jo</w:t></w:r></w:p></w:hdr>"#;
        let bytes = docx(&[
            ("word/document2.xml", &xml),
            ("word/header1.xml", header),
            ("word/header2.xml", header),
        ]);
        let dir = Dir::new();
        assert_eq!(
            read(&dir.file("a.docx", &bytes)).unwrap(),
            "Jo\n\nR&D – \tRust\n- Punkt\nneu\nBox\n\n2020 | Foo\n2021\nBar\nBaz"
        );
    }

    #[test]
    fn rejects_hostile_docx() {
        let entity = format!(
            r#"<!DOCTYPE x [<!ENTITY a "b">]>{}"#,
            body("<w:p><w:r><w:t>&a;</w:t></w:r></w:p>")
        );
        assert!(read_docx(&docx(&[("word/document.xml", &entity)])).is_err());
        let bomb = " ".repeat(MAX_XML as usize + 1);
        let bytes = docx(&[("word/document.xml", &bomb)]);
        assert!(bytes.len() < 1024 * 1024);
        assert!(read_docx(&bytes).unwrap_err().to_string().contains("groß"));
        assert!(read_docx(&docx(&[("word/document.xml", "<w:document><w:p>")])).is_err());
        // Every part is within the limit, all of them together are not.
        let main = body("<w:p><w:r><w:t>Rust</w:t></w:r></w:p>");
        let header = format!("<w:hdr>{}</w:hdr>", " ".repeat(MAX_XML as usize / 2));
        let bytes = docx(&[
            ("word/document.xml", &main),
            ("word/header1.xml", &header),
            ("word/header2.xml", &header),
        ]);
        assert!(read_docx(&bytes).unwrap_err().to_string().contains("groß"));
        let nested = body(&format!(
            "{}{}",
            "<w:tbl><w:tr><w:tc>".repeat(MAX_DEPTH),
            "</w:tc></w:tr></w:tbl>".repeat(MAX_DEPTH)
        ));
        let bytes = docx(&[("word/document.xml", &nested)]);
        assert!(read_docx(&bytes).unwrap_err().to_string().contains("tief"));
    }

    #[test]
    fn reads_pdf_text() {
        let dir = Dir::new();
        let path = dir.file(
            "a.pdf",
            &pdf("BT /F1 12 Tf 50 700 Td (Max Muster) Tj 0 -20 Td (Rust und Docker) Tj ET"),
        );
        let text = read(&path).unwrap();
        assert!(text.contains("Max Muster"), "{text}");
        assert!(skills(&text).contains(&"Rust".to_owned()), "{text}");
        let scan = read(&dir.file("scan.pdf", &pdf(""))).unwrap_err();
        assert!(scan.to_string().contains("OCR"), "{scan:#}");
    }

    /// Child process entry for the tests, whose binary does not run the app's `main`.
    #[test]
    fn pdf_process() {
        if std::env::var("JOBFINDER_PDF_TEST").is_ok_and(|v| v == PDF_WORKER) {
            pdf_worker();
        }
    }

    #[test]
    fn broken_pdfs_do_not_end_the_app() {
        let dir = Dir::new();
        // Each of these overflows the stack of the parser.
        let good = String::from_utf8(pdf("/I Do")).unwrap();
        let resources = "/Resources<</XObject<</I 4 0 R>>>>";
        for (name, text) in [
            (
                "form.pdf",
                good.replace("/Resources<</Font<</F1 5 0 R>>>>", resources)
                    .replace("<</Length", &format!("<<{resources}/Length")),
            ),
            (
                "parent.pdf",
                good.replace("/Parent 2 0 R/MediaBox[0 0 595 842]", "/Parent 3 0 R"),
            ),
            (
                "nested.pdf",
                good.replace("<</Type/Font/Subtype", &"[".repeat(1_000_000)),
            ),
        ] {
            let error = read(&dir.file(name, text.as_bytes())).unwrap_err();
            assert!(!error.to_string().contains("lange"), "{name}: {error}");
        }
    }

    #[test]
    fn lexicon_is_consistent() {
        let count: usize = SKILLS.iter().map(|(_, s)| s.split('|').count()).sum();
        assert_eq!(count, LEXICON.aliases.len(), "duplicate spelling");
        for (skill, spellings) in SKILLS {
            for spelling in spellings.split('|') {
                let spelling = spelling.trim_start_matches(['=', '!']);
                assert_eq!(skills(spelling), [*skill], "{spelling}");
            }
        }
    }

    #[test]
    fn javascript_spelling_and_line_breaks_do_not_create_manual_java_evidence() {
        for lang in [
            "Java-Script",
            "Java Script",
            "JavaScript",
            "Java‑Script",
            "Java-\nScript",
        ] {
            let text = format!("Ich nutze {lang}.");
            assert_eq!(skills(&text), ["JavaScript"], "{text}");
            assert!(skill_source(&text, "Java").is_none(), "{text}");
            assert!(evidence(&text, "Erfahrung mit Java.").is_empty(), "{text}");
            let both = format!("{text} Ich nutze auch Java.");
            assert_eq!(skills(&both), ["JavaScript", "Java"]);
            assert_eq!(
                skill_source(&both, "Java").as_deref(),
                Some("Ich nutze auch Java")
            );
        }
        for plain in ["Ich nutze Java.", "Java-Entwicklung", "Java und C++"] {
            assert!(skills(plain).iter().any(|term| term == "Java"));
            assert!(skill_source(plain, "Java").is_some());
        }
    }

    #[test]
    fn recognises_skills() {
        for (text, expected) in [
            (
                "Postgres, k8s und Node.js.",
                &["PostgreSQL", "Kubernetes", "Node.js"][..],
            ),
            ("JavaScript", &["JavaScript"]),
            ("C/C++, C#, Go, R", &["C", "C++", "C#", "Go", "R"]),
            ("Python3, C++17, HTML5", &["Python", "C++", "HTML"]),
            ("Pythonkenntnisse, Docker-Container", &["Python", "Docker"]),
            (
                "Machine-Learning mit spring boot",
                &["Machine Learning", "Spring Boot"],
            ),
            ("python, react, go", &["Python", "React", "Go"]),
            (
                "Backend in Go. ASP.NET und .NET",
                &["Go", "ASP.NET", ".NET"],
            ),
            ("Python und Python", &["Python"]),
            (
                "Services in Rust und Go mit Redis",
                &["Rust", "Go", "Redis"],
            ),
        ] {
            assert_eq!(skills(text), expected, "{text}");
        }
    }

    #[test]
    fn ignores_lookalikes() {
        for text in [
            "Go to market, let's go",
            "We react to the rest and excel at work in spring",
            "Führerschein: B, C",
            "C. Müller, R&D, Niveau C1",
            "Projekt mit C. Müller und German companies",
            "Umzug von C nach D",
            "https://example.org/python max@rust.com github.com/max/docker",
            "Deutsche Bank",
        ] {
            assert!(skills(text).is_empty(), "{text}: {:?}", skills(text));
        }
    }

    #[test]
    fn negated_skills_are_no_evidence() {
        for (text, expected) in [
            (
                "Keine Erfahrung mit Docker, Kubernetes oder Terraform",
                &[][..],
            ),
            ("No experience with Docker. Python expert", &["Python"]),
            ("Docker nicht erforderlich", &[]),
            ("Kubernetes: keine", &[]),
            ("Nicht nur Python, sondern auch Java", &["Python", "Java"]),
            ("Deployment ohne Ausfall mit Docker", &["Docker"]),
        ] {
            assert_eq!(skills(text), expected, "{text}");
        }
        assert!(evidence("Keine Erfahrung mit Docker", "Docker").is_empty());
        assert_eq!(gaps("Keine Erfahrung mit Docker", "Docker"), ["Docker"]);
    }

    const CV: &str = "# Max Muster\n\nmax@python.org\n\n## Berufserfahrung\nEntwickler, Foo GmbH\n- Aufbau einer Plattform mit Rust und\n  PostgreSQL für 200 Kunden.\n- Betreuung der Website\n\nKenntnisse\nPython, Docker\nPython, Docker";

    #[test]
    fn denied_skills_never_appear_as_positive_passages_or_manual_matches() {
        for (text, denied) in [
            ("Rust beherrsche ich nicht.", &["Rust"][..]),
            ("Docker kenne ich noch nicht", &["Docker"]),
            ("Mit Docker habe ich keine Erfahrung.", &["Docker"]),
            (
                "Rust und Docker kann ich bislang nicht.",
                &["Rust", "Docker"],
            ),
            ("Weder Rust noch Docker", &["Rust", "Docker"]),
            ("Weder Rust\nnoch Korbflechten", &["Rust", "Korbflechten"]),
            ("Neither Rust nor Python", &["Rust", "Python"]),
            ("Keine Erfahrung mit\nRust", &["Rust"]),
        ] {
            assert!(skills(text).is_empty(), "{text}");
            assert!(sources(text).is_empty(), "{text}");
            assert!(evidence(text, &denied.join(", ")).is_empty(), "{text}");
            for skill in denied {
                assert!(skill_source(text, skill).is_none(), "{text} · {skill}");
            }
        }
        for text in [
            "Python, aber nicht Rust",
            "Python aber nicht Docker",
            "Python beherrsche ich nicht nur beruflich.",
            "Weder Rust noch Docker, aber Python",
            "Keine Erfahrung mit Rust\nPython",
            "Python\nKeine Kenntnisse in Rust",
        ] {
            assert_eq!(skills(text), ["Python"], "{text}");
            assert!(skill_source(text, "Python").is_some(), "{text}");
            assert_eq!(
                gaps(text, "Rust, Python, Docker"),
                ["Rust", "Docker"],
                "{text}"
            );
        }
    }

    #[test]
    fn never_refers_to_the_named_skill_not_unrelated_problems() {
        for cv in [
            "Ich habe noch nie mit Docker gearbeitet.",
            "Ich habe niemals Docker verwendet.",
            "Ich habe noch nie mit\nDocker gearbeitet.",
            "Ich habe noch nie mit Rust oder\nDocker gearbeitet.",
            "Mit Docker habe ich noch nie gearbeitet.",
            "Docker\nbeherrsche ich nicht.",
            "I have never worked with Docker.",
            "I never used Docker.",
        ] {
            assert!(skills(cv).is_empty(), "{cv}");
            assert!(sources(cv).is_empty(), "{cv}");
            assert!(evidence(cv, "Docker").is_empty(), "{cv}");
            assert!(skill_source(cv, "Docker").is_none(), "{cv}");
        }
        for cv in [
            "Ich hatte nie Probleme mit Docker.",
            "Ich habe nie mit Rust gearbeitet, aber mit Docker.",
            "Docker\nKeine Erfahrung mit Rust",
            "Docker\nKeine Erfahrung\nmit Rust",
            "I never had problems with Docker.",
        ] {
            assert_eq!(skills(cv), ["Docker"], "{cv}");
            assert!(skill_source(cv, "Docker").is_some(), "{cv}");
        }
    }

    #[test]
    fn earlier_negated_line_is_never_the_source_for_a_later_positive_hit() {
        let cv = "Keine Erfahrung mit\nRust\nPython\nSeit Mai nutze ich Rust.";
        assert_eq!(skills(cv), ["Python", "Rust"]);
        assert_eq!(sources(cv)[1].1, "Seit Mai nutze ich Rust.");
        assert_eq!(evidence(cv, "Rust"), ["Seit Mai nutze ich Rust."]);
        assert_eq!(
            skill_source(cv, "Rust").as_deref(),
            Some("Seit Mai nutze ich Rust")
        );
    }

    #[test]
    fn only_a_personal_mention_can_suggest_an_original_passage() {
        for text in [
            "Ich möchte Python lernen.",
            "Ich lese über Python.",
            "Ich habe mich als Python-Entwickler beworben.",
            "Lernziele\n• Python",
            "Leistungen des externen Dienstleisters:\n• Python",
            "## Aufgaben meiner Kollegen\n\n- Python",
        ] {
            assert!(
                comparison(text, "Kenntnisse in Python.")
                    .evidence
                    .is_empty(),
                "{text}"
            );
        }
        let text = "Lernziele\n• Python\n\nIch nutze Python im Vertrieb.";
        assert_eq!(
            comparison(text, "Python").evidence,
            ["Ich nutze Python im Vertrieb."]
        );
    }

    #[test]
    fn a_recruiting_clause_keeps_its_context_but_never_proves_the_recruited_skill() {
        let text = "Ich habe mit Rust gearbeitet und Entwickler mit SQL-Erfahrung eingestellt.";
        assert!(comparison(text, "SQL").evidence.is_empty());
        assert_eq!(comparison(text, "Rust").evidence, [text]);
        let text = "Ich nutze Rust. Ich möchte Python lernen.";
        assert_eq!(comparison(text, "Rust").evidence, [text]);
        assert!(comparison(text, "Python").evidence.is_empty());
    }

    #[test]
    fn the_same_word_in_a_supplier_list_does_not_inherit_the_later_personal_match() {
        let text = "Leistungen des externen Dienstleisters:\n• Betrieb von Kubernetes\n\nIch nutze Kubernetes täglich.";
        assert_eq!(
            comparison(text, "K8s").evidence,
            ["Ich nutze Kubernetes täglich."]
        );
        let text = "Ich schreibe Java-\r\nScript.";
        assert_eq!(comparison(text, "JavaScript").evidence, [text]);
        assert!(comparison(text, "Java").evidence.is_empty());
    }

    #[test]
    fn another_partys_denial_does_not_cancel_my_own_source() {
        let own = "Ich arbeite mit Rust.";
        for other in [
            "Unsere Lieferanten haben keine Erfahrung mit Rust.",
            "Mein Kollege hat keine Kenntnisse in Rust.",
            "Aufgaben meiner Kollegen:\n• Keine Erfahrung mit Rust",
            "Unser Dienstleister hat keine Erfahrung mit\n• Rust\n• SQL",
        ] {
            for cv in [format!("{other}\n\n{own}"), format!("{own}\n\n{other}")] {
                let comparison = comparison(&cv, "Rust");
                assert!(comparison.conflicting.is_empty(), "{cv}");
                assert_eq!(comparison.matched, ["Rust"], "{cv}");
                assert_eq!(comparison.evidence, [own], "{cv}");
                let facts = skill_passages(&cv, &[]);
                assert_eq!(facts.known, [("Rust".into(), own.into())], "{cv}");
            }
        }
    }

    #[test]
    fn denial_by_another_person_is_a_mention_and_never_personal_experience() {
        for cv in [
            "Unsere Lieferanten haben keine Erfahrung mit Rust.",
            "Mein Kollege hat keine Kenntnisse in Rust.",
            "Aufgaben meiner Kollegen:\n• Keine Erfahrung mit Rust",
        ] {
            let c = comparison(cv, "Rust");
            assert_eq!(c.mentioned, ["Rust"], "{cv}");
            assert!(
                c.missing.is_empty() && c.matched.is_empty() && c.evidence.is_empty(),
                "{cv}"
            );
            assert!(skill_passages(cv, &[]).known.is_empty(), "{cv}");
        }
    }

    #[test]
    fn a_personal_denial_is_not_overruled_by_a_goal_or_earlier_positive_entry() {
        for denial in [
            "Keine Erfahrung mit Rust.",
            "Ohne Erfahrung mit Rust möchte ich Rust vertiefen.",
            "Keine Erfahrung mit\n• SQL\n• Rust",
            "Rust nutze ich nicht.",
            "Mein Kollege arbeitet mit Python, aber ich habe keine Erfahrung mit Rust.",
        ] {
            let cv = format!("Ich arbeite mit Rust.\n\n{denial}");
            let comparison = comparison(&cv, "Rust");
            assert_eq!(comparison.conflicting, ["Rust"], "{denial}");
            assert!(comparison.evidence.is_empty(), "{denial}");
        }
    }

    #[test]
    fn conflicting_practice_claims_need_review_before_suggesting_a_single_passage() {
        let text = "Keine Erfahrung mit Rust.\nIch programmiere mit Rust.";
        let checked = comparison(text, "Rust");
        assert!(checked.evidence.is_empty());
        assert_eq!(checked.conflicting, ["Rust"]);
        let text = "Keine Erfahrung mit\n• SQL\n• K8s\n\nIch nutze Kubernetes täglich.";
        let checked = comparison(text, "Kubernetes");
        assert!(checked.evidence.is_empty());
        assert_eq!(checked.conflicting, ["Kubernetes"]);
    }

    #[test]
    fn the_comparison_never_copies_a_disputed_skill_as_part_of_another_match() {
        let cv = "Ich habe mit SQL und Rust gearbeitet.\nKeine Erfahrung mit Rust.\nIch nutze SQL im Lager.";
        let checked = comparison(cv, "SQL und Rust");
        assert_eq!(checked.conflicting, ["Rust"]);
        assert_eq!(checked.matched, ["SQL"]);
        assert_eq!(checked.evidence, ["Ich nutze SQL im Lager."]);
        assert_eq!(comparison(cv, "SQL").evidence, ["Ich nutze SQL im Lager."]);
    }

    #[test]
    fn the_manual_comparison_separates_mentions_denials_and_missing_terms_in_posting_order() {
        let cv = "Ich möchte Rust lernen.\nKeine Erfahrung mit\n• K8s\n• Python\n\nIch nutze SQL.\nIch arbeite mit JavaScript.";
        let checked = comparison(cv, "Java, Python, Kubernetes, Rust, SQL und SQL.");
        assert_eq!(checked.matched, ["SQL"]);
        assert_eq!(checked.missing, ["Java"]);
        assert_eq!(checked.mentioned, ["Python", "Kubernetes", "Rust"]);
        assert!(checked.conflicting.is_empty());
        assert_eq!(checked.evidence, ["Ich nutze SQL."]);
    }

    #[test]
    fn a_wrapped_goal_cannot_turn_into_a_positive_on_the_next_line() {
        for text in [
            "Ich möchte Kenntnisse in\nPython erwerben.",
            "Ich möchte eines Tages\nmit Python arbeiten.",
            "Ich möchte später mit\n  Python arbeiten.",
            "Ich habe über\nPython gelesen.",
            "Ich habe Entwickler mit\r\nPython-Erfahrung eingestellt.",
        ] {
            let comparison = comparison(text, "Kenntnisse in Python.");
            assert_eq!(comparison.mentioned, ["Python"], "{text}");
            assert!(comparison.evidence.is_empty(), "{text}");
        }
    }

    #[test]
    fn a_wrapped_duration_and_a_new_sentence_are_not_reading_about_a_skill() {
        for text in [
            "Ich habe über\nfünf Jahre Python verwendet.",
            "Ich habe über Rust gelesen.\nIch schreibe Python.",
            "Qualifikationen\nIch schreibe Python.",
        ] {
            let comparison = comparison(text, "Kenntnisse in Python.");
            assert_eq!(comparison.matched, ["Python"], "{text}");
            assert_eq!(comparison.evidence.len(), 1, "{text}");
        }
    }

    #[test]
    fn evidence_is_verbatim_and_complete() {
        let found = evidence(CV, "Wir suchen Rust, Postgres, Docker und Kafka.");
        assert_eq!(
            found,
            [
                "- Aufbau einer Plattform mit Rust und\n  PostgreSQL für 200 Kunden.",
                "Python, Docker"
            ]
        );
        assert!(found.iter().all(|p| CV.contains(p.as_str())));
        assert!(evidence(CV, "Koch gesucht").is_empty());
        assert_eq!(gaps(CV, "Rust, Kafka, Kubernetes"), ["Kafka", "Kubernetes"]);
    }

    #[test]
    fn exports_docx_that_can_be_read_again() {
        let dir = Dir::new();
        let path = dir.0.join("Lebenslauf.docx");
        export(&path, &format!("{CV}\n---\n**A & B** <x>\ty\u{1}")).unwrap();
        assert_eq!(
            read(&path).unwrap(),
            "Max Muster\nmax@python.org\nBerufserfahrung\nEntwickler, Foo GmbH\n- Aufbau einer Plattform mit Rust und PostgreSQL für 200 Kunden.\n- Betreuung der Website\nKenntnisse\nPython, Docker\nPython, Docker\nA & B <x>\ty"
        );
        let xml = document_xml(CV);
        assert!(xml.contains(r#"<w:pStyle w:val="Heading2"/>"#));
        assert!(xml.contains(r#"<w:pStyle w:val="ListBullet"/>"#));
    }

    #[test]
    fn exports_pdf_that_can_be_read_again() {
        let dir = Dir::new();
        let path = dir.0.join("Lebenslauf.pdf");
        let text = format!(
            "{CV}\n\nŁukasz Şahin, Олена\nÄÖÜ äöü ß € „Größe“ – é\n2019 – 2021\tMuster & Söhne (Zürich) \\"
        );
        export(&path, &text).unwrap();
        let back = read(&path).unwrap();
        for line in [
            "Max Muster",
            "• Aufbau einer Plattform mit Rust und PostgreSQL für 200 Kunden.",
            "Łukasz Şahin, Олена",
            "ÄÖÜ äöü ß € „Größe“ – é",
            "2019 – 2021 Muster & Söhne (Zürich) \\",
        ] {
            assert!(back.lines().any(|l| l == line), "{line} fehlt in\n{back}");
        }
        assert_eq!(skills(&back), skills(CV));
        assert_eq!(check_pdf(fs::read(&path).unwrap()).unwrap(), 1);
        let error = export(&path, "Jan Łuczak ✓").unwrap_err().to_string();
        assert!(!error.contains('Ł') && error.contains('✓'), "{error}");
        let error = export(&path, "Jan 花uczak ✓").unwrap_err().to_string();
        assert!(error.contains('花') && error.contains('✓'), "{error}");
        assert!(read(&path).unwrap().contains("Max Muster"));
    }

    #[test]
    fn skills_name_their_source() {
        let found = sources(CV);
        assert!(found.contains(&("Docker".into(), "Python, Docker".into())));
        assert_eq!(found.len(), skills(CV).len());
        assert!(
            found
                .iter()
                .all(|(_, passage)| CV.contains(passage.as_str()))
        );
    }

    #[test]
    fn exports_text_and_replaces_files() {
        let dir = Dir::new();
        for name in ["a.md", "a.txt"] {
            let path = dir.file(name, b"old and much longer content".repeat(50).as_slice());
            export(&path, CV).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), format!("{CV}\n"));
        }
        assert!(export(&dir.0.join("a.odt"), CV).is_err());
        assert!(export(&dir.0.join("b.txt"), " \n").is_err());
        assert!(export(&dir.0.join("missing").join("b.txt"), CV).is_err());
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
    }

    #[test]
    fn a_denial_with_a_colon_belongs_to_its_own_items_only() {
        for line in [
            "Keine Erfahrung mit: Docker, SQL",
            "Keine Kenntnisse: Docker und SQL",
            "Keine Erfahrung mit:\n• Docker\n• SQL",
            "No experience with: Docker or SQL",
        ] {
            let text = format!("Rust\n{line}\nKenntnisse\nGit");
            assert_eq!(skills(&text), ["Rust", "Git"], "{text}");
            assert!(skill_source(&text, "Docker").is_none(), "{text}");
            assert!(skill_source(&text, "SQL").is_none(), "{text}");
            assert_eq!(skill_source(&text, "Rust").as_deref(), Some("Rust"));
        }
        assert!(skills("Rust: keine Kenntnisse").is_empty());
    }

    #[test]
    fn a_negative_bullet_list_has_no_positive_evidence_and_stops_before_new_claims() {
        for heading in [
            "Keine Erfahrung mit:",
            "Keine Erfahrung mit",
            "Keine Kenntnisse:",
            "No experience with:",
        ] {
            let text =
                format!("{heading}\r\n• Docker\r\n• SQL\r\n• Korbflechten\r\nKenntnisse\r\n• Rust");
            assert_eq!(skills(&text), ["Rust"], "{text}");
            for skill in ["Docker", "SQL", "Korbflechten"] {
                assert!(skill_source(&text, skill).is_none(), "{text}: {skill}");
            }
            assert!(evidence(&text, "Docker, SQL").is_empty());
            assert_eq!(gaps(&text, "Docker, SQL, Rust"), ["Docker", "SQL"]);
            let later = format!("{text}\nIch nutze SQL.");
            assert_eq!(skills(&later), ["Rust", "SQL"]);
            assert!(skill_source(&later, "SQL").unwrap().contains("Ich nutze"));
        }
        assert_eq!(
            skills("Keine Probleme mit:\n• Docker\n• SQL"),
            ["Docker", "SQL"]
        );
    }
}
