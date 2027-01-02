//! Files for an application: PDF pages, one combined PDF and an e-mail draft. Nothing is sent.

mod bundle;
mod letter;
mod message;
mod pdf;
mod review;

pub use bundle::{bundle, pages};
pub use letter::{conflicting_addressee, letter, mail_text, prepared_letter, recipient, subject};
pub use message::{Message, address};
pub use pdf::{list, pdf, pdf_blocks, unsupported};
pub use review::{CvFacts, Evidence, evidence_for, placeholders, questions_for, requirements};
pub(crate) use review::{PersonalPositions, personal_positions};
#[cfg(test)]
pub use review::{evidence, questions};

use anyhow::{Context, Result, bail, ensure};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
};
use unicode_normalization::UnicodeNormalization;

/// Limit for one stored file.
pub const MAX_FILE: usize = 10 * 1024 * 1024;
/// Many portals and mailboxes refuse larger files.
pub const LARGE: usize = 5_000_000;

/// Only the exact path selected in the save dialog may replace a file.
/// Keep this distinction until publication, even for asynchronous exports.
pub struct Output {
    path: PathBuf,
    new_only: bool,
}

impl Output {
    pub fn for_format(path: &Path, extension: &str) -> Result<Self> {
        ensure!(
            path.file_name().is_some(),
            tr!("Missing filename.", "Der Dateiname fehlt.")
        );
        let mut path = std::path::absolute(path).context(tr!(
            "Choose another destination folder.",
            "Bitte einen anderen Zielordner wählen."
        ))?;
        ensure!(
            !path.is_dir(),
            tr!(
                "Enter a filename. The name belongs to a folder.",
                "Bitte einen Dateinamen wählen. Der gewählte Name gehört zu einem Ordner."
            )
        );
        let appended = path.extension().is_none();
        if appended {
            path.set_extension(extension);
        } else {
            let actual = kind(&path);
            ensure!(
                actual == extension
                    || matches!(
                        (extension, actual.as_str()),
                        ("md", "markdown") | ("txt", "text")
                    ),
                "{}",
                tr_format!(
                    "Wrong extension for this format. Save with the .{extension} extension.",
                    "Die Dateiendung passt nicht zum gewählten Format. Speichere die Datei mit der Endung .{extension}."
                )
            );
        }
        // A file that appears while an export is running was never
        // selected for replacement in the dialog.
        let new_only = !path.try_exists().context(tr!(
            "Could not check destination folder. Choose another.",
            "Der Zielordner konnte nicht geprüft werden. Bitte einen anderen Ordner wählen."
        ))?;
        ensure!(
            !appended || new_only,
            "{}",
            tr_format!(
                "A file with the .{extension} extension already exists. Choose a new name or explicitly select the existing file.",
                "Der Name mit der Endung .{extension} ist bereits vergeben. Wähle einen anderen Namen oder wähle die vorhandene Datei ausdrücklich aus."
            )
        );
        Ok(Self { path, new_only })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn write(&self, bytes: &[u8]) -> Result<()> {
        self.write_when(bytes, || Ok(()))
    }

    pub fn write_when(&self, bytes: &[u8], publish: impl FnOnce() -> Result<()>) -> Result<()> {
        write_atomic(&self.path, bytes, self.new_only, publish)
    }
}

/// Writes a file. An existing one is replaced only after the new one was written completely.
pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    write_when(path, bytes, || Ok(()))
}

/// The last cancellable moment is after the temporary file has reached disk
/// but before the replacement becomes visible.
pub fn write_when(path: &Path, bytes: &[u8], publish: impl FnOnce() -> Result<()>) -> Result<()> {
    write_atomic(path, bytes, false, publish)
}

fn write_atomic(
    path: &Path,
    bytes: &[u8],
    new_only: bool,
    publish: impl FnOnce() -> Result<()>,
) -> Result<()> {
    crate::private_files::check_output(path)?;
    let mut name = path
        .file_name()
        .context(tr!("Missing filename.", "Der Dateiname fehlt."))?
        .to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary = path.with_file_name(name);
    let mut file = crate::private_files::writable()
        .create_new(true)
        .open(&temporary)
        .context(tr!("Cannot write to the destination folder. Choose a writable folder.", "Im Zielordner kann nicht geschrieben werden. Bitte einen anderen Ordner mit Schreibzugriff wählen."))?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if written.is_ok()
        && let Err(error) = publish()
    {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    if new_only && written.is_ok() {
        return tempfile::TempPath::try_from_path(temporary)?
            .persist_noclobber(path)
            .map_err(std::io::Error::from)
            .context(tr!("Could not create file. Choose another name or folder.", "Die Datei konnte nicht neu angelegt werden. Bitte einen anderen Namen oder Ordner wählen."));
    }
    if let Err(error) = written.and_then(|()| fs::rename(&temporary, path)) {
        let _ = fs::remove_file(&temporary);
        return Err(error).context(
            tr!("Could not save file. Close it in other programs or choose another folder.", "Die Datei konnte nicht gespeichert werden. Bitte die Datei in anderen Programmen schließen oder einen anderen Ordner wählen."),
        );
    }
    Ok(())
}

fn load(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .context(tr!(
            "Could not open file.",
            "Die Datei konnte nicht geöffnet werden."
        ))?
        .take(MAX_FILE as u64 + 1)
        .read_to_end(&mut bytes)
        .context(tr!(
            "Could not read file.",
            "Die Datei konnte nicht gelesen werden."
        ))?;
    Ok(bytes)
}

fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn kind(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}

/// Only store the exact bytes used for text extraction.
pub fn original_bytes(path: &Path, bytes: &[u8]) -> Option<(String, Vec<u8>)> {
    (bytes.len() <= MAX_FILE && matches!(kind(path).as_str(), "pdf" | "docx"))
        .then(|| (name(path), bytes.to_vec()))
}

#[cfg(test)]
fn original(path: &Path) -> Result<Option<(String, Vec<u8>)>> {
    Ok(original_bytes(path, &load(path)?))
}

/// Reads a certificate and checks that it can become part of a combined PDF.
pub fn attachment(path: &Path) -> Result<(String, Vec<u8>)> {
    let name = name(path);
    match kind(path).as_str() {
        "pdf" => {}
        "jpg" | "jpeg" | "png" => bail!(
            "{}",
            tr_format!(
                "“{name}” is an image. Save it as a PDF first. On Windows, print with Microsoft Print to PDF.",
                "„{name}“ ist ein Bild. Bitte zuerst als PDF speichern, in Windows über Drucken und „Microsoft Print to PDF“."
            )
        ),
        _ => bail!(
            "{}",
            tr_format!(
                "“{name}” is not a PDF. Save attachments as PDF.",
                "„{name}“ ist kein PDF. Anlagen bitte als PDF speichern."
            )
        ),
    }
    let bytes = load(path).with_context(|| format!("„{name}“ konnte nicht gelesen werden. Bitte die Datei und die Leserechte prüfen und erneut hinzufügen."))?;
    ensure!(
        bytes.len() <= MAX_FILE,
        "{}",
        tr_format!(
            "“{name}” exceeds 10 MB. Save a smaller copy.",
            "„{name}“ ist größer als 10 MB. Bitte verkleinert speichern."
        )
    );
    crate::cv::check_pdf(bytes.clone()).map_err(|error| {
        anyhow::anyhow!(
            "{}",
            tr_format!(
                "“{name}” – {error} Add a readable PDF.",
                "„{name}“ – {error} Bitte ein lesbares PDF hinzufügen."
            )
        )
    })?;
    Ok((name, bytes))
}

/// "Bewerbung_Muster_Beispiel-GmbH.pdf": plain characters that every portal accepts.
pub fn file_name(parts: &[&str], extension: &str) -> String {
    let clean = |part: &&str| {
        let mut out = String::new();
        for c in part.nfc() {
            let letters = match c {
                'ä' => "ae",
                'ö' => "oe",
                'ü' => "ue",
                'Ä' => "Ae",
                'Ö' => "Oe",
                'Ü' => "Ue",
                'ß' => "ss",
                'ẞ' => "SS",
                // The Cyrillic hard and soft signs would otherwise add hyphens inside names.
                'Ь' | 'ь' | 'Ъ' | 'ъ' => "",
                c if c.is_alphanumeric() => any_ascii::any_ascii_char(c),
                _ => "-",
            };
            // Transliterations may themselves contain punctuation or spaces.
            for ch in letters.chars() {
                if ch.is_ascii_alphanumeric() {
                    out.push(ch);
                } else if !out.is_empty() && !out.ends_with('-') {
                    out.push('-');
                }
            }
            if out.len() >= 40 {
                break;
            }
        }
        out.truncate(40);
        out.trim_end_matches('-').to_owned()
    };
    let parts: Vec<_> = parts.iter().map(clean).filter(|p| !p.is_empty()).collect();
    let mut name = parts.join("_");
    if name.is_empty() {
        name.push_str("Dokument");
    }
    // A standalone transliterated name can coincide with a Windows device.
    let upper = name.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || matches!(
            upper.as_bytes(),
            [b'C', b'O', b'M', b'1'..=b'9'] | [b'L', b'P', b'T', b'1'..=b'9']
        )
    {
        name.insert(0, '_');
    }
    format!("{name}.{extension}")
}

pub fn size(bytes: usize) -> String {
    if bytes < 100_000 {
        format!("{} KB", bytes.div_ceil(1000))
    } else {
        format!("{:.1} MB", bytes as f64 / 1e6).replace('.', ",")
    }
}

/// Opens a saved file with the program the system chose for it.
pub fn open(path: &Path) -> Result<()> {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("rundll32.exe");
        command.arg("url.dll,FileProtocolHandler");
        command
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    };
    ensure!(
        path.is_file(),
        tr!(
            "File no longer available.",
            "Die Datei ist nicht mehr vorhanden."
        )
    );
    command.arg(path).spawn().context(tr!(
        "Could not open file.",
        "Die Datei konnte nicht geöffnet werden."
    ))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn export_is_private_before_and_after_publication() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("Bewerbung.eml");
        fs::write(&path, b"old")?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644))?;
        write_when(&path, b"new", || {
            let temporary = dir
                .path()
                .join(format!("Bewerbung.eml.{}.tmp", std::process::id()));
            assert_eq!(temporary.metadata()?.permissions().mode() & 0o777, 0o600);
            assert_eq!(fs::read(&path)?, b"old");
            Ok(())
        })?;
        assert_eq!(path.metadata()?.permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::read(path)?, b"new");
        Ok(())
    }

    /// End-to-end check with an independent PDF renderer and MIME implementation.
    #[test]
    #[ignore = "requires Python with PyMuPDF, see docs/dokumentenpruefung.md"]
    fn external_documents() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path();
        let check = |step: &str| -> Result<()> {
            let python = if cfg!(windows) { "python" } else { "python3" };
            let status = Command::new(python)
                .args(["packaging/check_documents.py", step])
                .arg(path)
                .status()?;
            ensure!(status.success(), "check_documents.py {step}: {status}");
            Ok(())
        };
        check("prepare")?;
        let leads = crate::mail::read(&path.join("Jobalarm.eml"))?;
        assert_eq!(leads.len(), 2);
        assert_eq!(leads[0].title, "Prüftechnik in Köln");
        assert_eq!(leads[0].sender, "jobs.example.org");
        assert_eq!(leads[0].date, "2026-12-26");
        assert_eq!(leads[1].url, "https://example.org/#/job/102");

        let mut parts = Vec::new();
        for (name, text) in [
            (
                "Anschreiben",
                "Guten Tag,\n\nich bewerbe mich für die Prüftechnik.\n\nLea Müller",
            ),
            (
                "Lebenslauf",
                "Lea Müller\nŁukasz **Şahin**, Олена\n\n**Kenntnisse**\n- Messtechnik\n- Qualitätssicherung",
            ),
        ] {
            let filename = file_name(&[name], "pdf");
            let bytes = pdf(name, text)?;
            write(&path.join(&filename), &bytes)?;
            parts.push((filename, bytes));
        }
        parts.push(attachment(&path.join("Zeugnis.pdf"))?);
        let mappe = bundle("Bewerbung Müller", &parts)?;
        assert_eq!(mappe.pages, 4);
        let name = file_name(&["Bewerbung", "Müller"], "pdf");
        write(&path.join(&name), &mappe.bytes)?;
        let draft = Message {
            to: "team@example.org",
            subject: "Bewerbung für die Prüftechnik in Köln und Düsseldorf – Lea Müller",
            body: "Guten Tag,\n\nanbei meine Unterlagen.\n\nViele Grüße\nLea Müller",
            files: vec![(name, "application/pdf", mappe.bytes)],
        };
        write(&path.join("Bewerbung.eml"), &draft.eml()?)?;
        check("verify")?;
        if std::env::var_os("JOBFINDER_KEEP_DOCUMENTS").is_some() {
            println!("Testdateien in {}", dir.keep().display());
        }
        Ok(())
    }

    #[test]
    fn multilingual_file_names_are_safe() {
        assert_eq!(file_name(&["Łukasz"], "pdf"), "Lukasz.pdf");
        assert_eq!(file_name(&["Ольга"], "pdf"), "Olga.pdf");
        assert_eq!(
            file_name(&["Bewerbung", "Şahin-García", "Олена"], "pdf"),
            "Bewerbung_Sahin-Garcia_Olena.pdf"
        );
        assert_eq!(
            file_name(&["S\u{327}ahin", "Mu\u{308}ller"], "pdf"),
            "Sahin_Mueller.pdf"
        );
        assert_eq!(file_name(&["../Олена\r\n\\Łódź"], "pdf"), "Olena-Lodz.pdf");
        assert_eq!(file_name(&[".."], "pdf"), "Dokument.pdf");
        assert_eq!(file_name(&["CÓN"], "pdf"), "_CON.pdf");
    }

    #[test]
    fn mail_attachment_preserves_names_and_order() -> Result<()> {
        use base64::{Engine, engine::general_purpose::STANDARD};

        let letter = "Łukasz Şahin, Олена";
        let cv = "Олена García in Łódź";
        let parts = [
            ("Anschreiben".into(), pdf("Brief", letter)?),
            ("Lebenslauf".into(), pdf("CV", &format!("**{cv}**"))?),
        ];
        let bundle = bundle("Bewerbung", &parts)?;
        let name = file_name(&["Bewerbung", "Şahin", "Олена"], "pdf");
        let draft = Message {
            to: "team@example.org",
            subject: letter,
            body: "Guten Tag",
            files: vec![(name, "application/pdf", bundle.bytes)],
        };
        let mail = String::from_utf8(draft.eml()?)?;
        let (_, payload) = mail
            .split_once("filename=\"Bewerbung_Sahin_Olena.pdf\"\r\n\r\n")
            .unwrap();
        let data = payload.split_once("\r\n--").unwrap().0;
        let bytes = STANDARD.decode(data.replace("\r\n", ""))?;
        let pages = pdf_extract::extract_text_from_mem_by_pages(&bytes)?;
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].trim(), letter);
        assert_eq!(pages[1].trim(), cv);

        // Reading the two pages as a CV must not add page markers.
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("Bewerbung.pdf");
        write(&path, &bytes)?;
        assert_eq!(crate::cv::read(&path)?, format!("{letter}\n\n{cv}"));
        Ok(())
    }

    #[test]
    fn names_and_sizes() {
        assert_eq!(
            file_name(
                &["Bewerbung", "Müller-Groß", "Beispiel & Söhne GmbH / Köln "],
                "pdf"
            ),
            "Bewerbung_Mueller-Gross_Beispiel-Soehne-GmbH-Koeln.pdf"
        );
        assert_eq!(
            file_name(&["Bewerbung", "", "../\\:*?"], "pdf"),
            "Bewerbung.pdf"
        );
        assert!(file_name(&["A", &"b".repeat(200)], "pdf").len() < 60);
        assert_eq!((size(1), size(1_250_000)), ("1 KB".into(), "1,2 MB".into()));
    }

    #[test]
    fn stores_only_usable_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let path = dir.path().join(name);
            fs::write(&path, bytes).unwrap();
            path
        };
        let good = pdf("Zeugnis", "Zeugnis").unwrap();
        let (name, bytes) = attachment(&file("Zeugnis.PDF", &good)).unwrap();
        assert_eq!((name.as_str(), &bytes), ("Zeugnis.PDF", &good));
        for (name, bytes, reason) in [
            ("foto.jpg", &b"\xff\xd8"[..], "ist ein Bild"),
            ("brief.docx", b"PK", "kein PDF"),
            ("leer.pdf", b"%PDF-1.4\n", "beschädigt"),
            ("text.pdf", b"Text", "kein gültiges PDF"),
        ] {
            let error = format!("{:#}", attachment(&file(name, bytes)).unwrap_err());
            assert!(error.contains(reason) && error.contains(name), "{error}");
        }
        let big = dir.path().join("gross.pdf");
        let handle = fs::File::create(&big).unwrap();
        handle.set_len(MAX_FILE as u64 + 1).unwrap();
        assert!(attachment(&big).unwrap_err().to_string().contains("10 MB"));
        assert!(original(&big).unwrap().is_none());
        assert!(original(&file("a.txt", b"Text")).unwrap().is_none());
        let word = original(&file("CV.docx", b"PK")).unwrap().unwrap();
        assert_eq!(word, ("CV.docx".into(), b"PK".to_vec()));
    }
}
