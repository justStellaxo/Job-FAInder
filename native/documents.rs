//! Files for an application: PDF pages, one combined PDF and an e-mail draft. Nothing is sent.

mod bundle;
mod letter;
mod message;
mod pdf;
mod review;

pub use bundle::{bundle, pages};
pub use letter::{letter, mail_text, subject};
pub use message::{Message, address};
pub use pdf::{list, pdf, unsupported};
pub use review::{claims, missing_skills, placeholders, questions, requirements};

use anyhow::{Context, Result, bail, ensure};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::Path,
    process::Command,
};

/// Limit for one stored file.
pub const MAX_FILE: usize = 10 * 1024 * 1024;
/// Many portals and mailboxes refuse larger files.
pub const LARGE: usize = 5_000_000;

/// Writes a file. An existing one is replaced only after the new one was written completely.
pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut name = path
        .file_name()
        .context("Der Dateiname fehlt.")?
        .to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary = path.with_file_name(name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .context("Im Zielordner kann nicht geschrieben werden.")?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = written.and_then(|()| fs::rename(&temporary, path)) {
        let _ = fs::remove_file(&temporary);
        return Err(error).context(
            "Die Datei konnte nicht gespeichert werden. Ist sie noch in einem anderen Programm geöffnet?",
        );
    }
    Ok(())
}

fn load(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .context("Die Datei konnte nicht geöffnet werden.")?
        .take(MAX_FILE as u64 + 1)
        .read_to_end(&mut bytes)
        .context("Die Datei konnte nicht gelesen werden.")?;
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

/// The unchanged CV file for storing. `None` for plain text and for files over the limit.
pub fn original(path: &Path) -> Result<Option<(String, Vec<u8>)>> {
    if !matches!(kind(path).as_str(), "pdf" | "docx") {
        return Ok(None);
    }
    let bytes = load(path)?;
    Ok((bytes.len() <= MAX_FILE).then(|| (name(path), bytes)))
}

/// Reads a certificate and checks that it can become part of a combined PDF.
pub fn attachment(path: &Path) -> Result<(String, Vec<u8>)> {
    let name = name(path);
    match kind(path).as_str() {
        "pdf" => {}
        "jpg" | "jpeg" | "png" => bail!(
            "„{name}“ ist ein Bild. Bitte zuerst als PDF speichern, in Windows über Drucken und „Microsoft Print to PDF“."
        ),
        _ => bail!("„{name}“ ist kein PDF. Anlagen bitte als PDF speichern."),
    }
    let bytes = load(path)?;
    ensure!(
        bytes.len() <= MAX_FILE,
        "„{name}“ ist größer als 10 MB. Bitte verkleinert speichern."
    );
    crate::cv::check_pdf(bytes.clone()).with_context(|| format!("„{name}“"))?;
    Ok((name, bytes))
}

/// "Bewerbung_Muster_Beispiel-GmbH.pdf": plain characters that every portal accepts.
pub fn file_name(parts: &[&str], extension: &str) -> String {
    let clean = |part: &&str| {
        let mut out = String::new();
        for c in part.chars() {
            match c {
                'ä' => out.push_str("ae"),
                'ö' => out.push_str("oe"),
                'ü' => out.push_str("ue"),
                'Ä' => out.push_str("Ae"),
                'Ö' => out.push_str("Oe"),
                'Ü' => out.push_str("Ue"),
                'ß' => out.push_str("ss"),
                'à' | 'á' | 'â' => out.push('a'),
                'è' | 'é' | 'ê' => out.push('e'),
                'ç' => out.push('c'),
                c if c.is_ascii_alphanumeric() => out.push(c),
                _ if !out.is_empty() && !out.ends_with('-') => out.push('-'),
                _ => {}
            }
        }
        out.truncate(40);
        out.trim_end_matches('-').to_owned()
    };
    let parts: Vec<_> = parts.iter().map(clean).filter(|p| !p.is_empty()).collect();
    format!("{}.{extension}", parts.join("_"))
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
    ensure!(path.is_file(), "Die Datei ist nicht mehr vorhanden.");
    command
        .arg(path)
        .spawn()
        .context("Die Datei konnte nicht geöffnet werden.")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
                "Lea Müller\n\n**Kenntnisse**\n- Messtechnik\n- Qualitätssicherung",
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
