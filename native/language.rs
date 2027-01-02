//! One interface language for the whole application, including background jobs.
//! Store the choice separately so switching profiles or restoring a backup
//! never overrides the user's preference on this device.
use anyhow::{Context, Result};
use std::{io::Write, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Preference {
    #[default]
    System,
    English,
    German,
}

const FILE: &str = "language.txt";

#[cfg(not(test))]
static GERMAN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// Independent egui test windows run concurrently. Existing German interaction
// and accessibility fixtures can run on build machines with any locale.
#[cfg(test)]
thread_local! {
    static GERMAN: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

pub(crate) fn german() -> bool {
    #[cfg(not(test))]
    return GERMAN.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    GERMAN.get()
}

macro_rules! tr {
    ($en:literal, $de:literal $(,)?) => {
        if $crate::language::german() { $de } else { $en }
    };
}

macro_rules! tr_format {
    ($en:literal, $de:literal $($args:tt)*) => {
        if $crate::language::german() {
            format!($de $($args)*)
        } else {
            format!($en $($args)*)
        }
    };
}

impl Preference {
    pub fn load(dir: &Path) -> Self {
        match std::fs::read_to_string(dir.join(FILE))
            .as_deref()
            .map(str::trim)
        {
            Ok("en") => Self::English,
            Ok("de") => Self::German,
            _ => Self::System,
        }
    }

    fn use_german(self, locale: Option<&str>) -> bool {
        match self {
            Self::German => true,
            Self::English => false,
            Self::System => locale.is_some_and(|tag| {
                tag.split(['-', '_', '.', '@'])
                    .next()
                    .is_some_and(|s| s.eq_ignore_ascii_case("de"))
            }),
        }
    }

    pub fn activate(self) {
        let de = self.use_german(sys_locale::get_locale().as_deref());
        #[cfg(not(test))]
        GERMAN.store(de, std::sync::atomic::Ordering::Relaxed);
        #[cfg(test)]
        GERMAN.set(de);
    }

    pub fn save(self, dir: &Path) -> Result<()> {
        let code = match self {
            Self::System => "system",
            Self::English => "en",
            Self::German => "de",
        };
        let save = || -> std::io::Result<()> {
            let mut file = tempfile::NamedTempFile::new_in(dir)?;
            writeln!(file, "{code}")?;
            file.persist(dir.join(FILE))?;
            Ok(())
        };
        save().context(tr!(
            "Could not save your language preference.",
            "Die Spracheinstellung konnte nicht gespeichert werden."
        ))
    }
}

/// Translate stable option IDs and shared labels only at presentation.
/// Never run arbitrary profile text, job titles or search terms through this.
pub(crate) fn label(key: &str) -> &str {
    if german() { key } else { english(key) }
}

pub(crate) fn english(key: &str) -> &str {
    match key {
        "Absage" => "Rejected",
        "Alle" => "All",
        "Alle 12 Stunden" => "Every 12 hours",
        "Alle 24 Stunden" => "Every 24 hours",
        "Alle 6 Stunden" => "Every 6 hours",
        "Angebot" => "Offer",
        "Anrede oder Anschrift passt nicht zum Empfänger. Bitte den Kontakt in Anschreiben und E-Mail prüfen und den Namen anpassen oder neutral formulieren." => {
            "Greeting or address does not match the recipient. Check the cover letter and email. Correct the name or use a neutral greeting."
        }
        "Arbeitgeber" => "Employer",
        "Arbeitgeber nach Name oder Branche filtern" => "Filter employers by name or industry",
        "Arbeitsmodell unklar" => "Work model unknown",
        "Aus" => "Off",
        "Ausbildung" => "Apprenticeship",
        "Ausweiskopie, Ausweisfoto oder Bankdaten" => "ID copy, photo ID or bank details",
        "Befristet" => "Fixed-term",
        "Beliebiges Datum" => "Any date",
        "Berufseinstieg" => "Entry level",
        "Berufserfahrung" => "Experienced",
        "Bewerbungen" => "Applications",
        "Bewerbungsweg" => "Application method",
        "Beworben" => "Applied",
        "Browserassistenz" => "Browser assistant",
        "Datum" => "Date",
        "Der Entwurf gehört nicht zu den aktuell bestätigten Unterlagen. Bitte die E-Mail erneut prüfen und speichern." => {
            "The draft does not match your confirmed documents. Review and save the email again."
        }
        "Deutsch" => "German",
        "Die Angaben haben sich geändert. Bitte die Stelle erneut prüfen." => {
            "Details changed. Review the job again."
        }
        "Die Versionsliste konnte nicht vollständig geprüft werden. Bitte „Veröffentlichungen“ ansehen." => {
            "Could not check the full release list. See “Releases”."
        }
        "Die gespeicherte E-Mail fehlt oder wurde verändert. Bitte den Entwurf erneut als .eml speichern." => {
            "Saved email missing or changed. Save the draft again as .eml."
        }
        "Die neue Antwort konnte nicht gespeichert werden. Sie steht bei der Stelle bereit, die bisherige Fassung bleibt erhalten. Bitte freien Speicher und Schreibrechte prüfen und erneut speichern." => {
            "Could not save the new response. It is available on the job page. The previous version is unchanged. Check free space and write permissions, then save again."
        }
        "Diese Stelle ist bereits unter „Treffer“ gespeichert. Die Eingaben bleiben hier stehen." => {
            "This job is already saved under “Results”. Your input stays here."
        }
        "Eigene Übersicht aus den Einträgen dieses Profils. Welche Form eine Behörde verlangt, bitte dort erfragen." => {
            "A personal record based on this profile. Ask the relevant authority which format it requires."
        }
        "Einladung" => "Invitation",
        "Einstellungen" => "Settings",
        "Englisch" => "English",
        "Entwurf" => "Draft",
        "Ergebnis" => "Outcome",
        "Französisch" => "French",
        "Freie Mitarbeit" => "Freelance",
        "Fundort" => "Listing",
        "Für OpenAI fehlt das Modell. Trage es in den Einstellungen ein." => {
            "Enter an OpenAI model in Settings."
        }
        "Für diesen Link sind mehrere Stellen gespeichert. Bitte Titel, Arbeitgeber und Ort prüfen oder einen eindeutigen Link verwenden. Die Eingaben bleiben hier stehen." => {
            "Multiple jobs share this link. Check title, employer and location or use a unique link. Your input stays here."
        }
        "Gespräch" => "Interview",
        "Hilfskraft" => "Support worker",
        "Identitätsprüfung per Video oder Post, Ident-Verfahren oder Testkonto" => {
            "Identity check by video or mail, verification service or test account"
        }
        "Ignoriert" => "Ignored",
        "In Arbeit" => "In progress",
        "Italienisch" => "Italian",
        "Jede Passung" => "Any score",
        "Jobalarm" => "Job alert",
        "Keine Antwort" => "No reply",
        "Kontakt über einen Messenger" => "Contact via messaging app",
        "Kostenlose E-Mail-Adresse bei einer Firma. Bei kleinen Betrieben üblich, bei größeren ungewöhnlich" => {
            "Company using a free email address. Common for small businesses, unusual for larger ones."
        }
        "Lebenslauf" => "Resume",
        "Lebenslauf, Bestätigungen, alle Entwürfe und Anschreiben entfernen" => {
            "Remove resume, confirmations, all drafts and cover letters"
        }
        "Leitung" => "Management",
        "Letzte 14 Tage" => "Last 14 days",
        "Letzte 30 Tage" => "Last 30 days",
        "Letzte 7 Tage" => "Last 7 days",
        "Letzte 90 Tage" => "Last 90 days",
        "Manuell" => "Manual",
        "Merkliste" => "Saved",
        "Nachweis" => "Report",
        "Neu" => "New",
        "Niederländisch" => "Dutch",
        "Originallink" => "Original link",
        "Ort" => "Location",
        "Passung ab 25 %" => "At least 25%",
        "Passung ab 50 %" => "At least 50%",
        "Passung ab 70 %" => "At least 70%",
        "Passung ab 85 %" => "At least 85%",
        "Polnisch" => "Polish",
        "Portale nach Name oder Gruppe filtern" => "Filter boards by name or group",
        "Portugiesisch" => "Portuguese",
        "Praktikum" => "Internship",
        "Praktikum oder Werkstudium" => "Internship or student job",
        "Quelle" => "Source",
        "Quellenhinweis" => "Source credit",
        "Remote möglich" => "Remote option",
        "Seit gestern" => "Since yesterday",
        "Spanisch" => "Spanish",
        "Stelle" => "Job",
        "Strg+Z" => "Ctrl+Z",
        "Suche" => "Search",
        "Suche abgebrochen" => "Search canceled",
        "Teilzeit" => "Part-time",
        "Treffer" => "Results",
        "Unbefristet" => "Permanent",
        "Verlauf" => "History",
        "Versand prüfen" => "Check submission",
        "Vollzeit" => "Full-time",
        "Vor Ort" => "On-site",
        "Vorkasse, Kaution oder Gebühr" => "Advance payment, deposit or fee",
        "Websuche" => "Web search",
        "Werkstudium" => "Student job",
        "Zuerst unter „Suche“ ein Profil anlegen." => "Create a profile under “Search” first.",
        "Zurückgezogen" => "Withdrawn",
        "Jahr" => "year",
        "Monat" => "month",
        "Woche" => "week",
        "Tag" => "day",
        "Stunde" => "hour",
        "Vollzeit (Gehalt)" => "Full-time (salaried)",
        "Teilzeit (Gehalt)" => "Part-time (salaried)",
        "Vollzeit (Stundenlohn)" => "Full-time (hourly)",
        "Teilzeit (Stundenlohn)" => "Part-time (hourly)",
        "Vollzeit, unbefristet" => "Full-time, permanent",
        "Teilzeit, unbefristet" => "Part-time, permanent",
        "Vollzeit, befristet" => "Full-time, fixed-term",
        "Teilzeit, befristet" => "Part-time, fixed-term",
        "Vertragsarbeit" => "Contract work",
        "Titel" => "Title",
        "Arbeitsmodell" => "Work model",
        "Passung zum Profil in %" => "Profile match (%)",
        "Beworben am" => "Applied on",
        "Wiedervorlage" => "Follow-up",
        "Notizen" => "Notes",
        "Veröffentlicht" => "Posted",
        "Frist" => "Deadline",
        "Vertrag" => "Contract",
        "Sprache" => "Language",
        "Vergütung laut Quelle" => "Pay according to source",
        "Erfasst am" => "Added on",
        "Zuletzt geladen" => "Last loaded",
        "Aktualisiert laut Quelle" => "Updated by source",
        "Textänderung erkannt am" => "Text change detected on",
        "Ort, Vergütung oder Frist geändert am" => "Location, pay or deadline changed on",
        "Nächste Aufgabe" => "Next task",
        "ab 18, keine Kopien per Robot oder Crawler ohne Zustimmung (§§ 1–2)" => {
            "18+, no copying by robot or crawler without consent (§§ 1–2)"
        }
        "alle öffentlichen Ausschreibungen eines Boards in einer Antwort, mit Herkunftsangabe Job-FAInder" => {
            "All public listings in one response, with Job-FAInder attribution"
        }
        "bis 1.000 Remote- und Hybridstellen (10 Seiten), stündlich, nur Eckdaten" => {
            "Up to 1,000 remote and hybrid jobs (10 pages), hourly, basic details only"
        }
        "bis 1.000 Stellen (10 Seiten)" => "Up to 1,000 jobs (10 pages)",
        "bis 1.000 Stellen (10 Seiten), ohne Stellentext" => {
            "Up to 1,000 jobs (10 pages), no descriptions"
        }
        "bis 250 Stellen für Europa oder weltweit (5 Seiten), stündlich, nur Auszüge" => {
            "Up to 250 jobs for Europe or worldwide (5 pages), hourly, excerpts only"
        }
        "eigene Stellensuche von Hand" => "Manual personal job searches",
        "eigener Schlüssel nötig; je Titel 50 Treffer (höchstens 3 Titel), lokal auf 25 Anfragen pro Minute und 250 pro 24 h begrenzt; Text nur als Ausschnitt" => {
            "Own key required. 50 results per title (up to 3 titles). Local limit of 25 requests per minute and 250 per 24 hours. Excerpts only"
        }
        "einfache Suche ohne Konto möglich" => "Basic search available without an account",
        "einige Angebote nur mit kostenpflichtigem Abonnement" => {
            "Some listings require a paid subscription"
        }
        "erste Seite für den öffentlichen Dienst in NRW, nur Eckdaten, höchstens stündlich, dl-de/by-2-0" => {
            "First page of public-sector jobs in NRW, basic details only, at most hourly, dl-de/by-2-0"
        }
        "ganzes Board in einer Antwort" => "Entire job board in one response",
        "ganzes Board in einer Antwort; ab 10.02.2027 nur noch mit Token des Arbeitgebers" => {
            "Entire job board in one response. Employer token required from 10 Feb 2027"
        }
        "höchstens 3 Anfragen: je Titel eine oder bis 3 Seiten für einen Titel; Treffer sind Suchhinweise" => {
            "Up to 3 requests, one per title or up to 3 pages for one title. Results are job leads"
        }
        "höchstens alle 6 Stunden; Stellen erscheinen 24 Stunden verzögert" => {
            "At most every 6 hours. Jobs appear after a 24-hour delay"
        }
        "individuelle Suche, kein Auslesen zur Weiterveröffentlichung" => {
            "Individual search only, no extraction for republication"
        }
        "kein Scraping (geprüft: Fassung 2022); der Link führt zur aktuellen Fassung" => {
            "No scraping (2022 version checked). Link opens current terms"
        }
        "kein automatisches Auslesen (§§ 1, 7)" => "No automated extraction (§§ 1, 7)",
        "kein automatisierter Abruf" => "No automated requests",
        "kein automatisierter Zugriff" => "No automated access",
        "keine Automatisierung der Bewerbung (Stand 29.06.2026)" => {
            "No automated applications (29 Jun 2026)"
        }
        "keine Bots oder Crawler" => "No bots or crawlers",
        "keine Crawler, Scraper oder Bots (§ 7, Stand Dezember 2025)" => {
            "No crawlers, scrapers or bots (§ 7, Dec 2025)"
        }
        "keine Crawler, Scraper oder Datenextraktion (§ 7)" => {
            "No crawlers, scrapers or data extraction (§ 7)"
        }
        "keine Robots oder Webspider" => "No robots or web spiders",
        "keine automatisierten Abrufe oder Bewerbungstools" => {
            "No automated requests or application tools"
        }
        "keine direkten Unterseiten ohne Zustimmung" => "No deep links without consent",
        "neueste 100 Stellen, 24 Stunden verzögert, nur Auszüge, höchstens stündlich" => {
            "Latest 100 jobs with a 24-hour delay, excerpts only, at most hourly"
        }
        "neueste 200 Stellen (10 Seiten), höchstens stündlich" => {
            "Latest 200 jobs (10 pages), at most hourly"
        }
        "neueste 300 Stellen (3 Seiten), höchstens stündlich" => {
            "Latest 300 jobs (3 pages), at most hourly"
        }
        "neueste 900 Stellen (3 Seiten), höchstens stündlich" => {
            "Latest 900 jobs (3 pages), at most hourly"
        }
        "neueste Stellen laut Feed, höchstens stündlich" => {
            "Latest jobs from the feed, at most hourly"
        }
        "nur die Startseite verlinken (§ 11)" => "Link to homepage only (§ 11)",
        "nur verlinken, Anzeigen nicht auslesen" => "Links only. No listing extraction",
        "nur zur vorübergehenden privaten, nicht gewerblichen Ansicht" => {
            "Temporary private, non-commercial viewing only"
        }
        "robots.txt schließt Stellenangebote von automatischen Abrufen aus" => {
            "robots.txt excludes automated requests for listings"
        }
        "robots.txt schließt die Stellensuche von automatischen Abrufen aus" => {
            "robots.txt excludes automated job searches"
        }
        "Deutschland" => "Germany",
        "Einstieg & Ausbildung" => "Entry level & apprenticeships",
        "Fachportale" => "Specialist job boards",
        "Österreich" => "Austria",
        "Schweiz & Liechtenstein" => "Switzerland & Liechtenstein",
        "Die lokale Datenbank ist nicht lesbar. JobFINDER schließen und den gesamten Datenordner einschließlich der Sicherungen an einen sicheren Ort kopieren. Die Datei workspace.sqlite3 weder löschen noch ersetzen. Für die Wiederherstellung fachkundige Hilfe holen. Den Speicherort nennt die Anleitung unter „Daten und Wechsel“." => {
            "Cannot read the local database. Close JobFINDER and copy the entire data folder including backups to a safe place. Do not delete or replace workspace.sqlite3. Seek expert help to recover your data. See the data and migration section in the manual for the folder location."
        }
        "Der Datenordner ist nicht zugänglich. Bitte Schreibrechte und freien Speicher prüfen." => {
            "Cannot access the data folder. Check write permissions and free space."
        }
        "Stelle nicht gespeichert. Bitte freien Speicher und Schreibrechte prüfen und erneut speichern." => {
            "Job not saved. Check free space and write permissions, then save again."
        }
        "Lebenslauf nicht gespeichert. Bitte freien Speicher und Schreibrechte prüfen und erneut versuchen." => {
            "Resume not saved. Check free space and write permissions, then try again."
        }
        "Anlage nicht gespeichert. Bitte freien Speicher und Schreibrechte prüfen und erneut versuchen." => {
            "Attachment not saved. Check free space and write permissions, then try again."
        }
        "Anlage nicht gelöscht. Bitte freien Speicher und Schreibrechte prüfen und erneut versuchen." => {
            "Attachment not deleted. Check free space and write permissions, then try again."
        }
        "Stellen nicht übernommen. Bitte freien Speicher und Schreibrechte prüfen und die Übernahme wiederholen." => {
            "Jobs not imported. Check free space and write permissions, then retry."
        }
        "Die Versandsperre konnte keinem Profil sicher zugeordnet werden. Bitte die Profile und Sicherungen prüfen." => {
            "Cannot match the submission block to a profile. Check profiles and backups."
        }
        "Adzuna-Anfragezähler nicht lesbar. Dateizugriff prüfen. Kein Abruf." => {
            "Cannot read Adzuna counter. Check file access. No request sent."
        }
        "Anschreiben" => "Cover letter",
        "Zeugnisse" => "Certificates",
        "Gehaltsvorstellung" => "Salary expectations",
        "Eintrittstermin" => "Start date",
        "Führerschein" => "Driving license",
        "Arbeitsproben" => "Work samples",
        "Führungszeugnis" => "Criminal record check",
        "E-Mail-Betreff" => "Email subject",
        "E-Mail-Text" => "Email body",
        "Firma (nur laut Anzeige)" => "Company (from listing only)",
        "Aufgaben" => "Responsibilities",
        "Anforderungen" => "Requirements",
        "Im Lebenslauf erwähnt · unbestätigt" => "Mentioned in resume · Unverified",
        "Im Lebenslauf nicht gefunden" => "Missing from resume",
        "Offene Fragen" => "Open questions",
        "Wahrscheinliche Fragen" => "Likely questions",
        "Fragen zu den Aufgaben" => "Questions about the role",
        "Mögliche Beispiele aus dem Lebenslauf · unbestätigt" => {
            "Possible resume examples · Unverified"
        }
        "Ehrliche Antwort vorbereiten" => "Prepare an honest answer",
        "Eigene Rückfragen" => "Questions to ask",
        "Zur Firma (nur laut Anzeige)" => "About the company (from listing only)",
        "Mögliche Beispiele aus deinem Lebenslauf" => "Possible examples from your resume",
        "Belege aus deinem Lebenslauf" => "Evidence from your resume",
        "Anzeige" => "Listing",
        "Wunsch" => "Preferred",
        "Pflicht" => "Required",
        "Keine Pflicht" => "Optional",
        "Obergrenze" => "Upper limit",
        "Untergrenze" => "Lower limit",
        "Voraussetzungen" => "Requirements",
        "Widersprüchliche Überschrift" => "Conflicting heading",
        "Die Stellenanzeige" => "Job description",
        "Der Lebenslauf" => "Resume",
        "Der vorgeschlagene Lebenslauf" => "Suggested resume",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_german_primary_locale_selects_german() {
        for tag in [
            "de",
            "de-DE",
            "DE_at",
            "de_CH.UTF-8",
            "de-Latn-LU",
            "de@euro",
        ] {
            assert!(Preference::System.use_german(Some(tag)));
            assert!(!Preference::English.use_german(Some(tag)));
        }
        for tag in [
            None,
            Some(""),
            Some("C"),
            Some("en-DE"),
            Some("fr"),
            Some("den"),
        ] {
            assert!(!Preference::System.use_german(tag));
            assert!(Preference::German.use_german(tag));
        }
    }

    #[test]
    fn preference_survives_restart_and_can_return_to_system() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        assert_eq!(Preference::load(dir), Preference::System);
        for choice in [Preference::German, Preference::English, Preference::System] {
            choice.save(dir)?;
            assert_eq!(Preference::load(dir), choice);
        }
        std::fs::write(dir.join(FILE), "not-a-language")?;
        assert_eq!(Preference::load(dir), Preference::System);
        std::fs::write(dir.join("workspace.lock"), "")?;
        assert!(crate::private_files::check_output(&dir.join(FILE)).is_err());
        Ok(())
    }
}
