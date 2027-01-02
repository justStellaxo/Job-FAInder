//! Unsent e-mail (`.eml`) that a mail program opens for editing. The app sends nothing.

use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};

pub struct Message<'a> {
    /// May stay empty, the mail program asks for it.
    pub to: &'a str,
    pub subject: &'a str,
    pub body: &'a str,
    /// Plain file names, see `file_name`, with their type and content.
    pub files: Vec<(String, &'static str, Vec<u8>)>,
}

/// One plain address. Lists, names and anything that could end a header line are refused.
pub fn address(text: &str) -> Option<&str> {
    let text = text.trim();
    let (user, host) = text.split_once('@')?;
    let plain = |s: &str, extra: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
    };
    (plain(user, "!#$%&'*+-/=?^_`{|}~.")
        && plain(host, "-.")
        && host.contains('.')
        && !host.split('.').any(str::is_empty)
        && text.len() <= 254)
        .then_some(text)
}

/// Header value: one line, RFC 2047 words of at most 75 characters for everything but short ASCII.
fn header(text: &str) -> String {
    let text = text
        .split(|c: char| c.is_control() || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if text.is_ascii() && text.len() <= 60 && !text.contains("=?") {
        return text;
    }
    let mut words = vec![String::new()];
    for c in text.chars() {
        if words.last().is_some_and(|w| w.len() + c.len_utf8() > 45) {
            words.push(String::new());
        }
        if let Some(word) = words.last_mut() {
            word.push(c);
        }
    }
    words
        .iter()
        .map(|w| format!("=?UTF-8?B?{}?=", STANDARD.encode(w)))
        .collect::<Vec<_>>()
        .join("\r\n ")
}

fn encoded(bytes: &[u8]) -> String {
    let text = STANDARD.encode(bytes);
    let mut out = String::with_capacity(text.len() + text.len() / 38 + 2);
    for (i, c) in text.chars().enumerate() {
        if i > 0 && i % 76 == 0 {
            out.push_str("\r\n");
        }
        out.push(c);
    }
    out.push_str("\r\n");
    out
}

impl Message<'_> {
    pub fn eml(&self) -> Result<Vec<u8>> {
        // Cannot occur in base64, so no part can end early.
        const BOUNDARY: &str = "=_jobfinder_part";
        let mut out = String::from("X-Unsent: 1\r\n");
        if !self.to.trim().is_empty() {
            let to = address(self.to);
            ensure!(
                to.is_some(),
                tr!(
                    "Enter exactly one recipient email address.",
                    "Bitte genau eine E-Mail-Adresse als Empfänger eintragen."
                )
            );
            out.push_str(&format!("To: {}\r\n", to.unwrap_or_default()));
        }
        out.push_str(&format!(
            "Subject: {}\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"{BOUNDARY}\"\r\n\r\n",
            header(self.subject)
        ));
        let body = self
            .body
            .trim_end()
            .replace("\r\n", "\n")
            .replace('\n', "\r\n");
        out.push_str(&format!(
            "--{BOUNDARY}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}",
            encoded(format!("{body}\r\n").as_bytes())
        ));
        for (name, kind, bytes) in &self.files {
            ensure!(
                name.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)),
                tr!(
                    "Invalid characters in attachment name.",
                    "Der Name der Anlage enthält unzulässige Zeichen."
                )
            );
            out.push_str(&format!(
                "--{BOUNDARY}\r\nContent-Type: {kind}; name=\"{name}\"\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment; filename=\"{name}\"\r\n\r\n{}",
                encoded(bytes)
            ));
        }
        out.push_str(&format!("--{BOUNDARY}--\r\n"));
        Ok(out.into_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decoded(header: &str) -> String {
        header
            .split("\r\n ")
            .map(|word| {
                assert!(word.len() <= 75, "{word}");
                let word = word.strip_prefix("=?UTF-8?B?").unwrap();
                String::from_utf8(STANDARD.decode(word.strip_suffix("?=").unwrap()).unwrap())
                    .unwrap()
            })
            .collect()
    }

    #[test]
    fn drafts_are_complete_and_unsent() {
        let subject =
            "Bewerbung als Pflegefachkraft für die Größe und Güte unserer Häuser – Müller";
        let message = Message {
            to: " jobs@example.org ",
            subject,
            body: "Guten Tag,\n\nGrüße",
            files: vec![(
                "Bewerbung_Muster.pdf".into(),
                "application/pdf",
                vec![7; 200],
            )],
        };
        let text = String::from_utf8(message.eml().unwrap()).unwrap();
        let (head, rest) = text.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("X-Unsent: 1\r\nTo: jobs@example.org\r\nSubject: =?UTF-8?B?"));
        let raw = head.split_once("Subject: ").unwrap().1;
        assert_eq!(decoded(raw.split_once("\r\nMIME").unwrap().0), subject);
        let parts: Vec<_> = rest.split("--=_jobfinder_part").collect();
        assert_eq!((parts.len(), parts[3]), (4, "--\r\n"));
        let content = |part: &str| {
            let data = part.split_once("\r\n\r\n").unwrap().1;
            assert!(data.lines().all(|l| l.len() <= 76));
            STANDARD.decode(data.replace("\r\n", "")).unwrap()
        };
        assert_eq!(content(parts[1]), "Guten Tag,\r\n\r\nGrüße\r\n".as_bytes());
        assert_eq!(content(parts[2]), vec![7; 200]);
        assert!(parts[2].contains("filename=\"Bewerbung_Muster.pdf\""));
        assert!(text.split("\r\n").all(|l| !l.contains(['\r', '\n'])));
    }

    #[test]
    fn headers_cannot_be_injected() {
        assert_eq!(
            header("Bewerbung\r\nBcc: a@example.org"),
            "Bewerbung Bcc: a@example.org"
        );
        assert_eq!(decoded(&header("=?UTF-8?B?QQ==?=")), "=?UTF-8?B?QQ==?=");
        for bad in [
            "a@example.org\r\nBcc: b@example.org",
            "a@example.org, b@example.org",
            "Name <a@example.org>",
            "a@example",
            "a@example..org",
            "a b@example.org",
        ] {
            assert_eq!(address(bad), None, "{bad}");
        }
        let mut message = Message {
            to: "a@example.org\nBcc: b@example.org",
            subject: "",
            body: "",
            files: vec![],
        };
        assert!(message.eml().is_err());
        message.to = "";
        let text = String::from_utf8(message.eml().unwrap()).unwrap();
        assert!(!text.contains("To:"));
        message
            .files
            .push(("a\"\r\nX: y".into(), "application/pdf", vec![]));
        assert!(message.eml().is_err());
    }
}
