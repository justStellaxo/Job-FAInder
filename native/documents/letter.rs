//! Frame of a cover letter and of the e-mail. States nothing about the applicant.

use crate::model::{Contact, Entry};
use chrono::NaiveDate;

fn full_name(contact: &Contact) -> String {
    format!("{} {}", contact.first.trim(), contact.last.trim())
        .trim()
        .into()
}

/// A name says nothing about the form of address, so it is used without one.
fn salutation(entry: &Entry) -> String {
    match entry.people.iter().find(|p| !p.name.trim().is_empty()) {
        Some(person) => format!("Guten Tag {},", person.name.trim()),
        None => "Sehr geehrte Damen und Herren,".into(),
    }
}

pub fn subject(entry: &Entry) -> String {
    if entry.initiative && entry.job.title.trim().is_empty() {
        "Initiativbewerbung".into()
    } else {
        format!("Bewerbung als {}", entry.job.title.trim())
    }
}

/// Letter with sender, company, date, subject, salutation and closing. What only the applicant
/// can say stays open in square brackets.
pub fn letter(contact: &Contact, entry: &Entry, today: NaiveDate) -> String {
    let name = full_name(contact);
    let reach = [&contact.phone, &contact.email, &contact.website]
        .map(|s| s.trim())
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let person = entry.people.first().map_or("", |p| p.name.trim());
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
            entry.employer().unwrap_or("[Name des Arbeitgebers]"),
            person,
        ]),
        date,
        format!("**{}**", subject(entry)),
        salutation(entry),
        "[Warum diese Stelle und dieses Unternehmen?]".into(),
        "[Welche Erfahrungen aus dem Lebenslauf passen dazu?]".into(),
        "[Falls gefragt: Eintrittstermin und Gehaltsvorstellung]".into(),
        "Mit freundlichen Grüßen".into(),
        name,
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join("\n\n")
}

pub fn mail_text(contact: &Contact, entry: &Entry) -> String {
    let what = if entry.initiative {
        "meine Initiativbewerbung".to_owned()
    } else {
        format!(
            "meine Bewerbungsunterlagen für die Stelle „{}“",
            entry.job.title.trim()
        )
    };
    [
        salutation(entry),
        format!("anbei sende ich Ihnen {what}."),
        "Mit freundlichen Grüßen".into(),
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
