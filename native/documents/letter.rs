//! Frame of a cover letter and of the e-mail. States nothing about the applicant.

use crate::model::{Contact, Entry};
use chrono::NaiveDate;

fn full_name(contact: &Contact) -> String {
    format!("{} {}", contact.first.trim(), contact.last.trim())
        .trim()
        .into()
}

/// A saved draft wins even when the recipient was deliberately left blank.
/// With no address in the posting, offer only an unambiguous contact address.
pub fn recipient(entry: &Entry) -> &str {
    if let Some(mail) = &entry.mail_draft {
        return super::address(&mail.to).unwrap_or_default();
    }
    if let Some(to) = super::address(&entry.job.details.email) {
        return to;
    }
    let mut emails = entry.people.iter().filter_map(|p| super::address(&p.email));
    let Some(to) = emails.next() else { return "" };
    if emails.all(|a| a.eq_ignore_ascii_case(to)) {
        to
    } else {
        ""
    }
}

fn addressee(entry: &Entry) -> &str {
    let to = recipient(entry);
    if to.is_empty() {
        return match entry.people.as_slice() {
            [only]
                if only.email.trim().is_empty()
                    && entry
                        .mail_draft
                        .as_ref()
                        .is_none_or(|m| m.to.trim().is_empty()) =>
            {
                only.name.trim()
            }
            _ => "",
        };
    }
    let mut people = entry
        .people
        .iter()
        .filter(|p| p.email.trim().eq_ignore_ascii_case(to));
    match (people.next(), people.next()) {
        (Some(p), None) => p.name.trim(),
        _ => "",
    }
}

/// Never rewrite existing text. Flag a different known contact in either
/// template, including the recipient block of an attached cover letter.
pub fn conflicting_addressee(entry: &Entry) -> bool {
    let Some(mail) = &entry.mail_draft else {
        return false;
    };
    let chosen = addressee(entry);
    entry.people.iter().any(|p| {
        let name = p.name.trim();
        if name.is_empty() || name == chosen {
            return false;
        }
        let greeting = format!("Guten Tag {name},");
        let english = format!("Dear {name},");
        mail.body
            .lines()
            .chain(entry.letter.lines())
            .any(|line| line.trim() == greeting || line.trim() == english)
            || entry
                .letter
                .lines()
                .zip(entry.letter.lines().skip(1))
                .any(|(company, line)| {
                    line.trim() == name && Some(company.trim()) == entry.employer()
                })
    })
}

/// A name says nothing about the form of address, so it is used without one.
fn salutation(entry: &Entry) -> String {
    match addressee(entry) {
        "" => tr!("Dear Hiring Team,", "Sehr geehrte Damen und Herren,").into(),
        name => tr_format!("Dear {name},", "Guten Tag {name},"),
    }
}

fn initiative_title(title: &str) -> bool {
    title
        .split(|c: char| !c.is_alphabetic())
        .next()
        .is_some_and(|s| s.eq_ignore_ascii_case("Initiativbewerbung"))
}

pub fn subject(entry: &Entry) -> String {
    let title = entry.job.title.trim();
    if title.eq_ignore_ascii_case("Initiativbewerbung") {
        tr!("Speculative application", "Initiativbewerbung").into()
    } else if initiative_title(title) {
        title.into()
    } else if !entry.initiative {
        tr_format!("Application for {title}", "Bewerbung als {title}")
    } else if title.is_empty() {
        tr!("Speculative application", "Initiativbewerbung").into()
    } else {
        tr_format!(
            "Speculative application for {title}",
            "Initiativbewerbung als {title}"
        )
    }
}

/// Letter with sender, company, date, subject, salutation and closing. What only the applicant
/// can say stays open in square brackets.
pub fn letter(contact: &Contact, entry: &Entry, today: NaiveDate) -> String {
    prepared_letter(
        contact,
        entry,
        today,
        tr!(
            "[Why this role and company?]\n\n[Which experience from your resume is relevant?]\n\n[If requested, include your start date and salary expectations.]",
            "[Warum diese Stelle und dieses Unternehmen?]\n\n[Welche Erfahrungen aus dem Lebenslauf passen dazu?]\n\n[Falls gefragt: Eintrittstermin und Gehaltsvorstellung]"
        ),
    )
}

pub fn prepared_letter(contact: &Contact, entry: &Entry, today: NaiveDate, body: &str) -> String {
    let name = full_name(contact);
    let reach = [&contact.phone, &contact.email, &contact.website]
        .map(|s| s.trim())
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let person = addressee(entry);
    let block = |lines: &[&str]| {
        lines
            .iter()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    };
    // "50667 Köln" stands in the address, only the place before the date.
    let place = contact
        .city
        .trim()
        .trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ');
    let date = today.format("%d.%m.%Y").to_string();
    let date = if place.is_empty() {
        date
    } else {
        format!("{place}, {date}")
    };
    [
        block(&[&name, &contact.street, &contact.city, &reach]),
        block(&[
            entry
                .employer()
                .unwrap_or(tr!("[Employer name]", "[Name des Arbeitgebers]")),
            person,
        ]),
        date,
        format!("**{}**", subject(entry)),
        salutation(entry),
        body.into(),
        tr!("Kind regards,", "Mit freundlichen Grüßen").into(),
        name,
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join("\n\n")
}

pub fn mail_text(contact: &Contact, entry: &Entry) -> String {
    let what = if entry.initiative || initiative_title(entry.job.title.trim()) {
        tr_format!("my {}", "meine {}", subject(entry))
    } else {
        tr_format!(
            "my application for the position of {}",
            "meine Bewerbungsunterlagen für die Stelle „{}“",
            entry.job.title.trim()
        )
    };
    [
        salutation(entry),
        tr_format!(
            "Please find {what} attached.",
            "anbei sende ich Ihnen {what}."
        ),
        tr!("Kind regards,", "Mit freundlichen Grüßen").into(),
        [full_name(contact), contact.phone.trim().into()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
    ]
    .join("\n\n")
    .trim_end()
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documents::placeholders;
    use crate::model::{Job, Person};

    #[test]
    fn initiative_uses_the_captured_title_only_once() {
        let mut entry = Entry {
            initiative: true,
            ..Default::default()
        };
        let date = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
        for (title, expected) in [
            ("", "Initiativbewerbung"),
            (" Initiativbewerbung ", "Initiativbewerbung"),
            ("Pflegefachkraft", "Initiativbewerbung als Pflegefachkraft"),
            (
                "Initiativbewerbung als Pflegefachkraft",
                "Initiativbewerbung als Pflegefachkraft",
            ),
        ] {
            entry.job.title = title.into();
            assert_eq!(subject(&entry), expected);
            let letter = letter(&Contact::default(), &entry, date);
            assert!(letter.contains(&format!("**{expected}**")));
            let mail = mail_text(&Contact::default(), &entry);
            assert!(mail.contains(&format!("meine {expected}.")));
            assert_eq!(mail.matches("Initiativbewerbung").count(), 1);
        }
        entry.initiative = false;
        entry.job.title = "Initiativbewerbung: Pflege".into();
        assert_eq!(subject(&entry), entry.job.title);
        assert!(
            mail_text(&Contact::default(), &entry).contains("meine Initiativbewerbung: Pflege.")
        );
    }

    #[test]
    fn recipient_determines_both_greeting_and_letter_address() {
        let mut e = Entry::default();
        let person = |name: &str, email: &str| Person {
            name: name.into(),
            email: email.into(),
            ..Default::default()
        };
        e.people = vec![
            person("Kim A", "a@example.invalid"),
            person("Kim B", "b@example.invalid"),
        ];
        let check = |e: &Entry, name: &str| {
            let letter = letter(
                &Contact::default(),
                e,
                NaiveDate::from_ymd_opt(2027, 1, 5).unwrap(),
            );
            let mail = mail_text(&Contact::default(), e);
            let greeting = if name.is_empty() {
                "Sehr geehrte Damen und Herren,".into()
            } else {
                format!("Guten Tag {name},")
            };
            assert!(mail.starts_with(&greeting), "{mail}");
            assert!(letter.contains(&greeting), "{letter}");
            for other in ["Kim A", "Kim B"].into_iter().filter(|n| *n != name) {
                assert!(!letter.contains(other), "{letter}");
            }
            if !name.is_empty() {
                assert!(letter.lines().any(|line| line == name));
            }
        };
        assert_eq!(recipient(&e), "");
        check(&e, "");
        e.job.details.email = " b@EXAMPLE.invalid ".into();
        check(&e, "Kim B");
        e.mail_draft = Some(crate::model::MailDraft::default());
        for (address, name) in [
            ("", ""),
            ("team@example.invalid", ""),
            ("a@example.invalid", "Kim A"),
        ] {
            e.mail_draft.as_mut().unwrap().to = address.into();
            check(&e, name);
        }
        e.people[1].email = "a@example.invalid".into();
        check(&e, "");
    }

    #[test]
    fn a_neutral_greeting_stays_valid_after_choosing_a_contact() {
        let mut entry = Entry {
            people: vec![
                Person {
                    name: "Kim A".into(),
                    email: "a@example.invalid".into(),
                    ..Default::default()
                },
                Person {
                    name: "Kim B".into(),
                    email: "b@example.invalid".into(),
                    ..Default::default()
                },
            ],
            letter: "Sehr geehrte Damen und Herren,".into(),
            mail_draft: Some(crate::model::MailDraft {
                to: "b@example.invalid".into(),
                subject: "Bewerbung".into(),
                body: "Sehr geehrte Damen und Herren,".into(),
            }),
            ..Default::default()
        };
        assert!(!conflicting_addressee(&entry));
        let today = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
        let evidence = crate::documents::evidence(&entry, &Default::default(), today);
        assert!(evidence.statements.is_empty());
        entry.letter = "Dear Kim A,".into();
        assert!(conflicting_addressee(&entry));
        entry.letter = "Guten Tag Kim A,".into();
        assert!(conflicting_addressee(&entry));
        entry.job.company = "Beispiel GmbH".into();
        entry.letter = "Beispiel GmbH\nKim A\n\nGuten Tag Kim B,".into();
        assert!(conflicting_addressee(&entry));
    }

    #[test]
    fn letters_never_address_a_board_id_as_the_employer() {
        use crate::model::Source;
        let mut entry = Entry {
            job: Job {
                title: "Test".into(),
                source: "Lever".into(),
                company: "unknown-board".into(),
                url: "https://jobs.lever.co/unknown-board/123".into(),
                ..Default::default()
            },
            board: Some(Source::new("Lever", "unknown-board")),
            ..Default::default()
        };
        let day = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
        let write = |e: &Entry| letter(&Contact::default(), e, day);
        assert_eq!(entry.employer_label(), "Board-Kennung unknown-board");
        let text = write(&entry);
        assert!(!text.contains("unknown-board"));
        assert!(
            placeholders(&text)
                .iter()
                .any(|p| p == "[Name des Arbeitgebers]")
        );
        entry.board = None;
        assert_eq!(write(&entry), text, "imported posting with only the URL");
        entry.job.url.clear();
        entry.job.id = "Lever:unknown-board:123".into();
        assert_eq!(write(&entry), text, "imported posting with only the id");
        entry.board = Some(Source::new("Lever", "netlight"));
        entry.job.company = "netlight".into();
        assert!(write(&entry).starts_with("Netlight\n"));
        entry.job.company = "Standort GmbH".into();
        assert!(write(&entry).starts_with("Standort GmbH\n"));
    }

    #[test]
    fn frame_uses_only_known_facts() {
        let mut entry = Entry {
            job: Job {
                title: "Rust Developer (m/w/d)".into(),
                company: "Beispiel GmbH".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        let day = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
        let bare = letter(&Contact::default(), &entry, day);
        assert!(bare.starts_with("Beispiel GmbH\n\n05.01.2027\n\n**Bewerbung als Rust"));
        assert!(bare.contains("Sehr geehrte Damen und Herren,"));
        assert!(bare.ends_with("Mit freundlichen Grüßen"));
        assert_eq!(placeholders(&bare).len(), 3);
        let contact = Contact {
            first: "Alex".into(),
            last: "Muster".into(),
            email: "alex@example.org".into(),
            phone: "0000 123".into(),
            street: "Beispielweg 1".into(),
            city: "50667 Köln".into(),
            ..Default::default()
        };
        entry.people.push(Person {
            name: "Kim Beispiel".into(),
            ..Default::default()
        });
        let text = letter(&contact, &entry, day);
        assert!(text.starts_with(
            "Alex Muster\nBeispielweg 1\n50667 Köln\n0000 123 · alex@example.org\n\nBeispiel GmbH\nKim Beispiel\n\nKöln, 05.01.2027\n\n"
        ));
        assert!(text.contains("\n\nGuten Tag Kim Beispiel,\n\n"));
        assert!(text.ends_with("Mit freundlichen Grüßen\n\nAlex Muster"));
        let mail = mail_text(&contact, &entry);
        assert!(mail.ends_with("Mit freundlichen Grüßen\n\nAlex Muster\n0000 123"));
        assert!(mail.contains("„Rust Developer (m/w/d)“"));
        entry.initiative = true;
        entry.job.title.clear();
        assert_eq!(subject(&entry), "Initiativbewerbung");
    }
}
