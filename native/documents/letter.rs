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
        block(&[&entry.job.company, person]),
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
