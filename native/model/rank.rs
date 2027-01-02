use super::geo::Region;
use super::matching::{Term, Text, fold};
use super::professions::{Profession, plain, words};
use super::{Entry, Job, Mode, Profile, Workspace, excluded};
use serde::{Deserialize, Serialize};
use std::hash::{DefaultHasher, Hash, Hasher};

/// Skills in one posting that already give full points, so a long list costs nothing.
const ENOUGH: usize = 5;

fn list(s: &str) -> impl Iterator<Item = &str> {
    s.split([',', ';', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// Names the wording in the posting when it differs from the term.
fn shown(term: &str, found: &str) -> String {
    if fold(term) == fold(found) {
        term.into()
    } else {
        tr_format!("{term} (as “{found}”)", "{term} (als „{found}“)")
    }
}

struct Role {
    words: Vec<(String, Term)>,
    professions: Vec<Profession>,
}

impl Role {
    fn new(query: &str) -> Option<Self> {
        let heading = plain(query);
        let words = words(&heading);
        if words.is_empty() {
            return None;
        }
        let mut professions = Profession::all(&words);
        if let [profession] = professions.as_mut_slice()
            && profession.words.len() == words.len()
        {
            // Keep the user's spelling and connecting words in the explanation.
            query.clone_into(&mut profession.name);
        }
        let words = words
            .into_iter()
            .enumerate()
            .map(|(i, word)| {
                // Keep partial scores for multi-word names. Only the profession table
                // decides which compounds count (Koch vs. Jungkoch or Kochhilfe).
                let term = if professions.iter().any(|p| p.words.contains(&i)) {
                    Term::phrase(word)
                } else {
                    Term::new(word)
                };
                (word.to_owned(), term)
            })
            .collect();
        // "Business Developer" explicitly asks for the title excluded from
        // generic Developer searches. Keep its literal words, skip the aliases.
        let requested = Text::heading(&heading);
        professions.retain(|p| p.allows(&requested));
        Some(Self { professions, words })
    }
}

#[derive(Clone, PartialEq)]
enum Hit {
    Title(String),
    Text(String),
    /// Covered by the profession named at an earlier word.
    Joined(bool),
    Missing,
}

/// Only the text-dependent part is expensive. A change of region can even
/// reverse an exclusion, so keep the reasons from before the regional check.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Basis {
    stamp: u64,
    text: Result<TextScore, String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TextScore {
    role: Option<f64>,
    skills: Option<f64>,
    reasons: Vec<String>,
    region_at: usize,
}

type Match = Result<(u32, Vec<String>), String>;

fn stamp(input: impl Hash) -> u64 {
    let mut hash = DefaultHasher::new();
    input.hash(&mut hash);
    hash.finish()
}

fn text_rules(p: &Profile) -> u64 {
    stamp((
        env!("CARGO_PKG_VERSION"),
        9_u8,                      // Rule revision within a release series.
        crate::language::german(), // Cached explanations follow the interface.
        [&p.query, &p.skills, &p.exclude],
        &p.confirmed,
        p.targeted,
        p.require_title,
        p.remote,
    ))
}

pub fn rules(p: &Profile) -> u64 {
    stamp((text_rules(p), &p.region, p.radius, p.require_region))
}

/// A profile with all search terms prepared, for rating many jobs.
pub(super) struct Rating<'a> {
    profile: &'a Profile,
    text_rules: u64,
    roles: Vec<Role>,
    exclude: Vec<(&'a str, Term)>,
    region: Option<Region>,
    skills: Vec<(String, Term)>,
}

impl<'a> Rating<'a> {
    pub fn new(profile: &'a Profile) -> Self {
        let mut skills: Vec<(String, &str)> = list(&profile.skills)
            .chain(profile.confirmed.iter().map(|s| s.trim()))
            .filter(|s| !s.is_empty())
            .map(|s| (fold(s), s))
            .collect();
        skills.sort();
        skills.dedup_by(|a, b| a.0 == b.0);
        Self {
            profile,
            text_rules: text_rules(profile),
            roles: list(&profile.query).filter_map(Role::new).collect(),
            exclude: list(&profile.exclude)
                .map(|s| (s, Term::phrase(s)))
                .collect(),
            region: Region::new(&profile.region, profile.radius),
            skills: skills
                .into_iter()
                .map(|(_, s)| (s.to_lowercase(), Term::new(s)))
                .collect(),
        }
    }

    /// One result per word of the role, plus notes on professions known by another name.
    fn role(
        role: &Role,
        title: &Text,
        body: &Text,
        employer: Option<&Term>,
    ) -> (Vec<Hit>, Vec<String>) {
        let mut notes = Vec::new();
        let mut hits: Vec<Hit> = role
            .words
            .iter()
            .enumerate()
            .map(|(i, (word, term))| {
                let profession = role.professions.iter().find(|p| p.words.contains(&i));
                if let Some(found) = title.role_word(term, employer)
                    && profession.is_none_or(|p| p.allows(title))
                {
                    Hit::Title(shown(word, found))
                } else if let Some(found) = body.role_word(term, employer)
                    && profession.is_none_or(|p| p.allows(body))
                {
                    Hit::Text(shown(word, found))
                } else {
                    Hit::Missing
                }
            })
            .collect();
        for p in &role.professions {
            let own = &mut hits[p.words.clone()];
            if own.iter().all(|h| matches!(h, Hit::Title(_))) {
                continue;
            }
            let found = if let Some(found) = p.find(title, employer) {
                own.fill(Hit::Joined(true));
                own[0] = Hit::Title(p.name.clone());
                found
            } else if let Some(first) = own.iter().position(|h| *h == Hit::Missing)
                && let Some(found) = p.find(body, employer)
            {
                for hit in own.iter_mut().filter(|h| **h == Hit::Missing) {
                    *hit = Hit::Joined(false);
                }
                own[first] = Hit::Text(p.name.clone());
                found
            } else {
                continue;
            };
            if fold(found) != fold(&p.name) {
                notes.push(tr_format!(
                    "Recognized “{found}” as {}",
                    "„{found}“ als {} erkannt",
                    p.name
                ));
            }
        }
        (hits, notes)
    }

    fn inputs(&self, job: &Job) -> u64 {
        stamp((
            self.text_rules,
            &job.title,
            &job.description,
            &job.company,
            &job.source,
            job.mode().label(),
        ))
    }

    pub(super) fn basis(&self, job: &Job) -> Basis {
        Basis {
            stamp: self.inputs(job),
            text: self.text(job),
        }
    }

    fn text(&self, job: &Job) -> Result<TextScore, String> {
        let p = self.profile;
        let mode = job.mode();
        if p.remote && mode == Mode::Onsite {
            return Err(tr!("On-site only", "Reine Präsenzstelle").into());
        }
        if !self.exclude.is_empty() {
            let company = Text::heading(&job.company);
            if let Some((name, _)) = self.exclude.iter().find(|(_, t)| company.names_company(t)) {
                return Err(tr_format!(
                    "Excluded company: {name}",
                    "Firma ausgeschlossen: {name}"
                ));
            }
        }
        let heading = plain(&job.title);
        let title = Text::heading(&heading);
        let body = Text::body(&job.description);
        let mut role_points = None;
        let mut skill_points = None;
        let mut reasons = Vec::new();
        let mut absent: Vec<String> = Vec::new();

        let employer = Term::phrase(&job.company);
        // Comma-separated roles are alternatives; the best one counts.
        let mut best: Option<(f64, &Role, Vec<Hit>, Vec<String>)> = None;
        for role in &self.roles {
            let (hits, notes) = Self::role(role, &title, &body, p.targeted.then_some(&employer));
            let count = |f: fn(&Hit) -> bool| hits.iter().filter(|h| f(h)).count();
            let in_title = count(|h| matches!(h, Hit::Title(_) | Hit::Joined(true)));
            let in_text = count(|h| matches!(h, Hit::Text(_) | Hit::Joined(false)));
            if p.require_title && in_title < hits.len()
                || p.targeted && in_title + in_text < hits.len()
            {
                continue;
            }
            let points = (50 * in_title + 10 * in_text) as f64 / hits.len() as f64;
            if best.as_ref().is_none_or(|(old, ..)| points > *old) {
                best = Some((points, role, hits, notes));
            }
        }
        if let Some((points, role, hits, notes)) = best {
            role_points = Some(points);
            let mut in_title = Vec::new();
            let mut in_text = Vec::new();
            for (hit, (word, _)) in hits.into_iter().zip(&role.words) {
                match hit {
                    Hit::Title(s) => in_title.push(s),
                    Hit::Text(s) => in_text.push(s),
                    Hit::Joined(_) => (),
                    Hit::Missing => absent.push(word.clone()),
                }
            }
            if !in_title.is_empty() {
                reasons.push(tr_format!(
                    "In title: {}",
                    "Im Titel: {}",
                    in_title.join(", ")
                ));
            }
            if !in_text.is_empty() {
                reasons.push(tr_format!(
                    "Only in description: {}",
                    "Nur im Text: {}",
                    in_text.join(", ")
                ));
            }
            reasons.extend(notes);
            reasons.push(tr_format!(
                "Keywords {points:.0}/50",
                "Suchbegriffe {points:.0}/50"
            ));
        } else if !self.roles.is_empty() {
            return Err(if p.require_title {
                tr!(
                    "Title does not contain all keywords",
                    "Suchwörter nicht vollständig im Titel"
                )
            } else {
                tr!(
                    "No full role match in title or text",
                    "Keine gesuchte Rolle vollständig im Titel oder Text"
                )
            }
            .into());
        }

        let region_at = reasons.len();
        if !self.skills.is_empty() {
            let mut found = Vec::new();
            let mut missing = Vec::new();
            for (name, term) in &self.skills {
                match title
                    .stated(term, &employer)
                    .or_else(|| body.stated(term, &employer))
                {
                    Some(hit) => found.push(shown(name, hit)),
                    None => missing.push(name.clone()),
                }
            }
            let enough = self.skills.len().min(ENOUGH);
            let points = 30. * found.len().min(enough) as f64 / enough as f64;
            if !found.is_empty() {
                reasons.push(tr_format!(
                    "In listing: {}",
                    "In der Anzeige: {}",
                    found.join(", ")
                ));
            }
            // A missing text is no evidence against the job and none for it.
            let gap = if !job.has_description() {
                Some(tr!("Missing description", "Stellentext fehlt"))
            } else if job.excerpt() {
                Some(tr!("Search excerpt only", "Nur Suchausschnitt"))
            } else {
                None
            };
            if let Some(gap) = gap.filter(|_| points < 15.) {
                skill_points = Some(15.);
                reasons.push(tr_format!(
                    "{gap} · Skills unknown 15/30",
                    "{gap} · Kenntnisse offen 15/30"
                ));
            } else {
                skill_points = Some(points);
                absent.extend(missing);
                let rule = if found.len() < enough {
                    tr_format!(
                        " · {} found, full score from {enough}",
                        " · {} gefunden, volle Punkte ab {enough}",
                        found.len()
                    )
                } else {
                    String::new()
                };
                reasons.push(tr_format!(
                    "Skills {points:.0}/30{rule}",
                    "Kenntnisse {points:.0}/30{rule}"
                ));
            }
        }
        if !absent.is_empty() {
            let mut seen = std::collections::HashSet::new();
            absent.retain(|s| seen.insert(fold(s)));
            let more = absent.len().saturating_sub(6);
            absent.truncate(6);
            if more > 0 {
                absent.push(tr_format!("{more} more", "{more} weitere"));
            }
            reasons.push(tr_format!(
                "Missing from listing: {}",
                "Nicht in der Anzeige gefunden: {}",
                absent.join(", ")
            ));
        }
        if p.remote && mode == Mode::Unknown {
            reasons.push(
                tr!(
                    "Remote policy unclear · Check listing",
                    "Homeoffice unklar · in der Anzeige prüfen"
                )
                .into(),
            );
        }
        Ok(TextScore {
            role: role_points,
            skills: skill_points,
            reasons,
            region_at,
        })
    }

    pub(super) fn finish(&self, job: &Job, basis: &Basis) -> Match {
        let base = basis.text.as_ref().map_err(Clone::clone)?;
        let mut reasons = base.reasons.clone();
        let mut score = base.role.unwrap_or_default();
        let mut maximum = if base.role.is_some() { 50. } else { 0. };
        if let Some(region) = &self.region {
            let mode = job.mode();
            maximum += 20.;
            let fit = region.fit(&job.effective_location());
            let points = match fit.inside {
                Some(true) => 20,
                Some(false) if self.profile.require_region => {
                    return Err(tr_format!(
                        "Outside target region: {}",
                        "Außerhalb der Zielregion: {}",
                        fit.text
                    ));
                }
                None if self.profile.targeted && self.profile.require_region => {
                    return Err(tr_format!(
                        "Work location unclear: {}",
                        "Arbeitsort ungeklärt: {}",
                        fit.text
                    ));
                }
                _ if mode == Mode::Remote => 10,
                Some(false) => 0,
                None => 10,
            };
            score += f64::from(points);
            let text = if fit.inside != Some(true) && mode == Mode::Remote {
                tr!("Remote outside target region", "Remote statt Zielregion").into()
            } else {
                fit.text
            };
            reasons.insert(
                base.region_at.min(reasons.len()),
                format!("{text} {points}/20"),
            );
        }

        if let Some(points) = base.skills {
            score += points;
            maximum += 30.;
        }
        let percent = if maximum > 0. {
            score * 100. / maximum
        } else {
            0.
        };
        Ok((percent.round() as u32, reasons))
    }
}

impl Profile {
    pub fn has_query(&self) -> bool {
        list(&self.query).any(|s| !words(&plain(s)).is_empty())
    }

    pub fn focus_search(&mut self, place_changed: bool) {
        if place_changed || !self.targeted {
            self.require_region = !self.region.trim().is_empty();
        }
        self.targeted = true;
    }

    /// Match with the profile in percent plus its explanation, or the reason for excluding the job.
    pub fn judge(&self, job: &Job) -> Result<(u32, Vec<String>), String> {
        self.judge_many()(job)
    }

    /// Prepare a single matcher for a batch without changing any saved scores.
    pub(crate) fn judge_many(&self) -> impl Fn(&Job) -> Result<(u32, Vec<String>), String> + '_ {
        let rating = Rating::new(self);
        move |job| rating.finish(job, &rating.basis(job))
    }

    #[cfg(test)]
    pub fn rank(&self, job: &Job) -> Option<(u32, Vec<String>)> {
        self.judge(job).ok()
    }
}

impl Entry {
    /// This cached check excludes mismatches even if a good skill or place
    /// score would otherwise suffice. Place has its own pausable list filter.
    pub fn matches_search_text(&self) -> bool {
        self.matching
            .as_ref()
            .is_some_and(|basis| basis.text.is_ok())
            && self.job.individual_posting()
    }

    pub fn rate(&mut self, profile: &Profile) {
        self.rate_with(&Rating::new(profile));
    }

    /// True if the saved text evaluation needs replacing. A location change
    /// alone can be restored from the saved profile and this same basis.
    fn rate_with(&mut self, rating: &Rating<'_>) -> bool {
        let stamp = rating.inputs(&self.job);
        self.matching.take_if(|b| b.stamp != stamp);
        let mut replace = false;
        let basis = self.matching.get_or_insert_with(|| {
            replace = true;
            Basis {
                stamp,
                text: rating.text(&self.job),
            }
        });
        (self.score, self.reasons) = rating.finish(&self.job, basis).unwrap_or_else(excluded);
        replace
    }
}

impl Workspace {
    /// Scores always reflect the active location, even after reopening a profile.
    /// Write changed bases and any newly touched postings, never the whole list
    /// just to persist a different radius. Excluded jobs stay with their reason.
    pub fn rerank(&mut self) -> Vec<String> {
        let rating = Rating::new(&self.profile);
        let mut changed = Vec::new();
        for (key, e) in &mut self.entries {
            let previous = (e.score, std::mem::take(&mut e.reasons));
            if e.rate_with(&rating)
                || (self.changes.touched.contains(key)
                    && (e.score, &e.reasons) != (previous.0, &previous.1))
            {
                changed.push(key.clone());
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(title: &str, description: &str) -> Job {
        Job {
            title: title.into(),
            description: description.into(),
            location: "Hessen".into(),
            ..Default::default()
        }
    }

    fn profile(query: &str, skills: &str) -> Profile {
        Profile {
            query: query.into(),
            skills: skills.into(),
            ..Default::default()
        }
    }

    #[test]
    fn professions_match_with_an_explanation() {
        for (query, skills, title, text) in [
            (
                "Pflege",
                "Wundversorgung",
                "Pflegefachkraft (m/w/d)",
                "Wundversorgung",
            ),
            (
                "Elektriker",
                "Prüfung",
                "Betriebselektriker*in",
                "Pruefungen nach DGUV",
            ),
            (
                "Verwaltung",
                "Büro",
                "Verwaltungsfachangestellte",
                "Bueroorganisation",
            ),
            (
                "Verkauf",
                "Kasse",
                "Verkäufer (m/w/d)",
                "Du arbeitest an der Kasse",
            ),
            (
                "Entwickler",
                "C++, Node.js",
                "Softwareentwickler",
                "C++ und NodeJS",
            ),
        ] {
            let (score, reasons) = profile(query, skills).rank(&job(title, text)).unwrap();
            assert_eq!(score, 100, "{title}: {reasons:?}");
            assert!(reasons[0].starts_with("Im Titel:"), "{reasons:?}");
            assert!(
                reasons.iter().any(|r| r.starts_with("In der Anzeige:")),
                "{reasons:?}"
            );
            assert_eq!(reasons.last().unwrap(), "Kenntnisse 30/30", "{title}");
        }
        let (_, reasons) = profile("Pflege", "")
            .rank(&job("Pflegefachkraft", ""))
            .unwrap();
        assert_eq!(
            reasons,
            [
                "Im Titel: Pflege (als „Pflegefachkraft“)",
                "Suchbegriffe 50/50"
            ]
        );
    }

    #[test]
    fn title_filter_observes_profession_boundaries() {
        for (query, title, other) in [
            ("Koch", "Köchinnen", "Kochhilfe"),
            ("Kochhilfe", "Küchenhilfe", "Koch"),
            ("Köchin", "Jungkoch", "Chefkoch"),
            ("Lehrer", "Lehrkraft", "Fahrlehrer"),
            ("Entwickler", "Webentwicklerin", "Personalentwicklerin"),
            ("Developer", "Software Engineer", "Business Developer"),
            ("Mechatroniker", "Mechatronikerin", "Kfz-Mechatroniker"),
            (
                "Mechatronikerin",
                "Mechatronics Technician",
                "Automobil-Mechatronikerin",
            ),
            (
                "Verwaltungsfachangestellte/r",
                "Verwaltungsangestellter",
                "Verwaltungsleitung",
            ),
            (
                "Kfz-Techniker:in",
                "Automobil-Mechatronikerin",
                "Mechatroniker",
            ),
            (
                "KraftfahrzeugtechnikerIn",
                "Kfz-Mechaniker",
                "Fahrradmechaniker",
            ),
            ("Krankenpfleger", "DGKP (m/w/d)", "Krankenpflegehelferin"),
            (
                "DGKP",
                "Diplomierte Gesundheits- und Krankenpflegeperson",
                "Pflegefachassistent",
            ),
            ("Fliesenlegerin", "Plattenleger/in EFZ", "Plattenlegerchef"),
            (
                "Platten- und Fliesenlegerin",
                "Plattenleger EFZ",
                "Bodenleger",
            ),
            ("Friseurin", "Coiffeuse EFZ", "Friseursalon"),
            ("Coiffeur/-euse", "Friseur:in", "Kosmetikerin"),
            (
                "Restaurantfachfrau",
                "Fachmann/-frau für Restaurants und Veranstaltungsgastronomie",
                "Restaurantleitung",
            ),
            (
                "Fachleute für Restaurants und Veranstaltungsgastronomie",
                "Restaurantfachfrau EFZ",
                "Hotelfachmann",
            ),
        ] {
            let mut p = profile(query, "");
            let (score, reasons) = p.judge(&job(other, "")).unwrap();
            assert_eq!(score, 0, "{query} / {other}: {reasons:?}");
            p.require_title = true;
            assert!(p.judge(&job(other, title)).is_err(), "{query} / {other}");
            let (score, reasons) = p.judge(&job(title, "")).unwrap();
            assert_eq!(score, 100, "{query} / {title}: {reasons:?}");
            assert_eq!(reasons[0], format!("Im Titel: {query}"));
            assert!(
                reasons[1].ends_with(&format!("als {query} erkannt")),
                "{reasons:?}"
            );
        }
        let p = Profile {
            require_title: true,
            ..profile("Python/R", "")
        };
        assert!(p.judge(&job("Python", "")).is_err());
        assert!(p.judge(&job("Python und R", "")).is_ok());
    }

    #[test]
    fn lookalikes_are_reported_as_not_found_in_the_posting() {
        let p = profile("Java Entwickler", "R, Go, C");
        let (score, reasons) = p
            .rank(&job(
                "JavaScript Entwickler",
                "Go-to-Market, C++ und R&D für Hessen",
            ))
            .unwrap();
        // Half of the 50 role points out of 80 possible.
        assert_eq!(score, 31);
        assert_eq!(
            reasons.last().unwrap(),
            "Nicht in der Anzeige gefunden: Java, c, go, r"
        );
        assert!(!reasons.join(" ").contains("fehl"));
    }

    #[test]
    fn explicitly_requested_titles_override_only_the_generic_profession_exclusion() {
        for (requested, generic) in [
            ("Business Developer", "Developer"),
            ("Cloud Architect", "Architekt"),
        ] {
            let posting = job(&format!("Senior {requested} (m/w/d)"), "");
            let mut p = profile(requested, "");
            assert_eq!(p.judge(&posting).unwrap().0, 100, "{requested}");
            p.require_title = true;
            assert!(p.judge(&posting).is_ok(), "{requested}");
            p.query = generic.into();
            assert!(p.judge(&posting).is_err(), "{generic}");
        }
    }

    #[test]
    fn company_exclusions_do_not_match_unrelated_compounds() {
        let p = Profile {
            exclude: "Meta".into(),
            ..Default::default()
        };
        let mut j = job("Koch", "");
        for company in ["Metallbau Nord GmbH", "Metallwerk AG", "Meta24 GmbH"] {
            j.company = company.into();
            assert!(p.judge(&j).is_ok(), "{company}");
        }
        j.company = "META GmbH".into();
        assert_eq!(p.judge(&j).unwrap_err(), "Firma ausgeschlossen: Meta");
    }

    #[test]
    fn negated_titles_lists_and_employer_mentions_do_not_award_skill_points() {
        let mut j = job("Quereinsteiger ohne SAP-Kenntnisse", "Wir schulen dich.");
        let p = profile("", "SAP");
        assert_eq!(p.judge(&j).unwrap().0, 0);
        j = job("Koch", "Wir bei SAP suchen Köche.");
        j.company = "SAP".into();
        assert_eq!(p.judge(&j).unwrap().0, 0);
        j.description.push_str(" Du arbeitest mit SAP.");
        assert_eq!(p.judge(&j).unwrap().0, 100);
        j = job("Koch bei SAP", "SAP sucht Köche.");
        j.company = "SAP".into();
        assert_eq!(p.judge(&j).unwrap().0, 0);
        for text in [
            "Python und SQL sind nicht erforderlich.",
            "Python, SQL und Java sind nicht nötig.",
            "Python and SQL are not required.",
        ] {
            let p = profile("", "Python, SQL, Java");
            assert_eq!(p.judge(&job("Koch", text)).unwrap().0, 0, "{text}");
        }
        let p = profile("", "Python");
        for text in [
            "Python erforderlich. SQL ist nicht nötig.",
            "Python und SQL sind nicht nötig. Wir nutzen Python.",
        ] {
            assert_eq!(p.judge(&job("Koch", text)).unwrap().0, 100, "{text}");
        }
    }

    #[test]
    fn waived_presence_is_not_a_reason_to_reject_a_remote_job() {
        let p = Profile {
            remote: true,
            ..Default::default()
        };
        for text in [
            "Keine Präsenzpflicht.",
            "Ohne Büropflicht.",
            "Präsenz ist nicht erforderlich.",
            "Keine Präsenz vor Ort.",
        ] {
            assert_eq!(Mode::detect(text), Mode::Unknown, "{text}");
            let j = job("Koch", text);
            assert_eq!(j.mode(), Mode::Unknown, "{text}");
            assert!(p.judge(&j).is_ok());
            let remote = format!("{text} 100 % remote.");
            assert_eq!(job("Koch", &remote).mode(), Mode::Remote, "{text}");
        }
        assert!(p.judge(&job("Koch", "Es gilt Präsenzpflicht.")).is_err());
    }

    #[test]
    fn regions_and_companies_match_whole_names() {
        let mut p = profile("Koch", "");
        p.region = "Essen".into();
        let (_, reasons) = p.rank(&job("Koch", "")).unwrap();
        assert!(reasons.iter().any(|r| r.contains("0/20")), "{reasons:?}");
        p.require_region = true;
        assert!(p.rank(&job("Koch", "")).is_none());
        p.region = "Köln".into();
        let mut j = job("Koch", "");
        j.location = "50667 Koeln, Deutschland".into();
        assert_eq!(p.rank(&j).unwrap().0, 100);
        p.exclude = "Aldi".into();
        j.company = "Baldini GmbH".into();
        assert!(p.rank(&j).is_some());
        j.company = "ALDI SÜD".into();
        assert!(p.rank(&j).is_none());
    }

    #[test]
    fn professions_are_recognised_under_other_names() {
        let mut p = profile("Software Developer", "");
        p.require_title = true;
        let (score, reasons) = p.judge(&job("Softwareentwicklerin (m/w/d)", "")).unwrap();
        assert_eq!(score, 100);
        assert_eq!(
            reasons,
            [
                "Im Titel: Software Developer",
                "„Softwareentwicklerin“ als Software Developer erkannt",
                "Suchbegriffe 50/50"
            ]
        );
        assert!(p.judge(&job("Software Manager", "")).is_err());
        // The rest of the role still counts on its own.
        let (score, _) = profile("Rust Developer", "")
            .rank(&job("Softwareentwickler", ""))
            .unwrap();
        assert_eq!(score, 50);
        // Several words of one name appear once.
        let (_, reasons) = profile("Senior Software Developer", "")
            .rank(&job("Koch", "Zusammenarbeit mit Programmierern"))
            .unwrap();
        assert_eq!(reasons[0], "Nur im Text: Software Developer");
        assert_eq!(
            reasons.last().unwrap(),
            "Nicht in der Anzeige gefunden: Senior"
        );
    }

    #[test]
    fn skills_count_only_when_the_posting_asks_for_them() {
        let rate = |skills: &str, job: &Job| profile("", skills).judge(job).unwrap();
        let mut j = job(
            "Koch",
            "Keine Erfahrung mit SAP nötig. Python nicht erforderlich.",
        );
        assert_eq!(rate("SAP, Python", &j).0, 0);
        j.company = "Rust Consulting".into();
        j.description = "Die Rust Consulting sucht Köche.".into();
        assert_eq!(rate("Rust", &j).0, 0);
        // More entries than one posting ever names do not lower the match.
        j.description = "Python, SQL, Git, Docker, Linux".into();
        let many = "Python, SQL, Git, Docker, Linux, Java, Excel, SAP, Figma, Helm";
        assert_eq!(rate(many, &j).0, 100);
        j.description = "Python, SQL".into();
        let (score, reasons) = rate(many, &j);
        assert_eq!(score, 40);
        assert!(
            reasons.contains(&"Kenntnisse 12/30 · 2 gefunden, volle Punkte ab 5".to_owned()),
            "{reasons:?}"
        );
        // Without a text nothing is known about the skills.
        j.description.clear();
        let (score, reasons) = rate(many, &j);
        assert_eq!((score, reasons.len()), (50, 1));
        assert_eq!(reasons[0], "Stellentext fehlt · Kenntnisse offen 15/30");
        j.description.clone_from(&j.title);
        assert_eq!(rate(many, &j), (score, reasons));
        j.description.clear();
        j.title = "Python SQL Git Docker Linux".into();
        assert_eq!(rate(many, &j).0, 100);
    }

    #[test]
    fn targeted_search_rejects_negated_skills_and_keeps_a_whole_alternative() {
        let mut p = profile("Rust Developer, Python", "");
        let posting = job("Rust Berater", "Arbeit mit Python");
        assert!(p.judge(&posting).is_ok());
        let previous = rules(&p);
        p.focus_search(false);
        assert_ne!(rules(&p), previous);
        let (points, why) = p.judge(&posting).unwrap();
        assert_eq!(points, 20);
        assert!(why.join(" ").contains("Nur im Text: Python"));
        assert!(
            p.judge(&job("Rust Berater", "Python ist nicht erforderlich"))
                .is_err()
        );
        assert!(p.judge(&job("Entwickler", "Erfahrung mit Rust")).is_ok());
        p.require_title = true;
        assert!(p.judge(&posting).is_err());
        assert!(p.judge(&job("Python", "")).is_ok());
    }

    #[test]
    fn qualified_logistics_jobs_do_not_match_general_warehouse_helpers() {
        for (role, good, other) in [
            (
                "Fachkraft für Lagerlogistik",
                "Warehouse Logistics Specialist",
                "Lagerhelfer",
            ),
            ("Fachlagerist", "Fachlageristin", "Kommissionierer"),
            (
                "Kommissionierer",
                "Order Picker",
                "Fachkraft für Lagerlogistik",
            ),
            ("Lagerhelfer", "Warehouse Assistant", "Fachlagerist"),
            ("Lagerhelfer", "Lagerhelferin", "Kommissionierer"),
            ("Lager", "Lagerhelfer", "Fahrer"),
        ] {
            let mut p = profile(role, "");
            p.focus_search(false);
            for strict in [true, false] {
                p.require_title = strict;
                assert!(p.judge(&job(other, "")).is_err(), "{role} / {other}");
                assert!(p.judge(&job(good, "")).is_ok(), "{role} / {good}");
            }
        }
    }

    #[test]
    fn english_pronouns_do_not_turn_customer_support_into_it_support() {
        let mut p = profile("IT Support", "");
        p.focus_search(false);
        for sentence in [
            "It is a full-time position.",
            "It’s a team effort.",
            "It will be your job.",
            "It starts in June.",
            "We love it.",
        ] {
            assert!(
                p.judge(&job("Customer Support", sentence)).is_err(),
                "{sentence}"
            );
        }
        for (title, text) in [
            ("IT Support", ""),
            ("it-support", ""),
            ("Support", "Wir betreuen die IT."),
            ("Support", "IT is a prerequisite."),
            ("Support", "It-Sicherheit ist unser Schwerpunkt."),
        ] {
            assert!(p.judge(&job(title, text)).is_ok(), "{title} · {text}");
        }
    }

    #[test]
    fn targeted_titles_and_profession_aliases_must_be_affirmative() {
        for (role, title, body) in [
            ("Koch", "Küchenhilfe", "Sie müssen kein Koch sein."),
            ("Koch", "Service", "No cook required."),
            ("Koch", "Kein Koch erforderlich", ""),
            ("Koch", "No Cook required", ""),
            ("Python", "Data Analyst – Python nicht erforderlich", ""),
            ("Entwickler", "Support", "Kein Programmierer nötig."),
        ] {
            let mut p = profile(role, "");
            p.focus_search(false);
            assert!(
                p.judge(&job(title, body)).is_err(),
                "{role} · {title} · {body}"
            );
        }
        let mut p = profile("Koch", "");
        p.focus_search(false);
        assert!(
            p.judge(&job(
                "Küche",
                "Kein Koch? Wir bieten eine Ausbildung zum Koch."
            ))
            .is_ok()
        );
        assert!(p.judge(&job("Cook", "Keine Erfahrung notwendig.")).is_ok());
        assert!(p.judge(&job("Jungkoch", "")).is_ok());
    }

    #[test]
    fn exclusions_name_their_reason() {
        let p = Profile {
            remote: true,
            require_title: true,
            require_region: true,
            radius: 25,
            region: "Köln".into(),
            exclude: "Aldi".into(),
            ..profile("Koch", "")
        };
        let mut j = job("Koch", "");
        j.location = "Leverkusen".into();
        assert!(p.judge(&j).is_ok());
        let why = |change: fn(&mut Job)| {
            let mut j = j.clone();
            change(&mut j);
            p.judge(&j).unwrap_err()
        };
        assert_eq!(
            why(|j| j.company = "ALDI Süd".into()),
            "Firma ausgeschlossen: Aldi"
        );
        assert_eq!(
            why(|j| j.work_mode = Some(Mode::Onsite)),
            "Reine Präsenzstelle"
        );
        assert!(why(|j| j.title = "Kellner".into()).starts_with("Suchwörter"));
        assert!(why(|j| j.location = "Berlin".into()).contains("km von Köln"));
        // An unknown place is no reason to drop a job.
        j.location = "Musterhausen".into();
        let (_, reasons) = p.judge(&j).unwrap();
        assert!(reasons.contains(&"Ort nicht zugeordnet 10/20".to_owned()));
    }

    #[test]
    fn a_changed_profile_rates_again_without_losing_jobs() {
        let mut w = Workspace {
            profile: profile("Koch", ""),
            ..Default::default()
        };
        let mut add = |title: &str| {
            let mut j = job(title, "");
            j.id = title.into();
            w.add(j, None).unwrap()
        };
        let (cook, baker) = (add("Koch"), add("Bäcker"));
        w.entries.get_mut(&cook).unwrap().notes = "Anrufen".into();
        assert!(w.rerank().is_empty());
        w.profile.query = "Bäcker".into();
        w.profile.require_title = true;
        assert_eq!(w.rerank().len(), 2);
        let e = &w.entries[&cook];
        assert_eq!((e.score, e.notes.as_str()), (0, "Anrufen"));
        assert!(e.reasons[0].starts_with("Vom Profil ausgeschlossen"));
        assert_eq!(w.entries[&baker].score, 100);
    }

    #[test]
    fn only_a_region_change_reuses_the_text_rating() {
        let mut w = Workspace {
            profile: profile("Koch", "Salz"),
            ..Default::default()
        };
        let mut j = job("Koch", "Salz");
        j.location = "Hürth, NRW".into();
        let k = w.add(j, None).unwrap();
        w.changes = Default::default();
        w.profile.region = "Köln".into();
        w.profile.require_region = true;

        // A firm exclusion must be reversible without losing the text evidence.
        for (radius, score) in [(25, 100), (1, 0), (25, 100)] {
            w.profile.radius = radius;
            assert!(w.rerank().is_empty());
            let e = &w.entries[&k];
            assert_eq!(e.score, score);
            let fresh = w.profile.judge(&e.job).unwrap_or_else(excluded);
            assert_eq!((e.score, &e.reasons), (fresh.0, &fresh.1));
            if score == 100 {
                assert!(e.reasons[2].contains("20/20"));
                assert!(e.reasons[3].contains("salz"));
            } else {
                assert!(e.reasons[0].contains("Außerhalb"));
            }
        }

        // Even a same-length edit, the provider of an excerpt, or a confirmed
        // skill changes the text evaluation, independently of place.
        w.entries.get_mut(&k).unwrap().job.description = "Mehl".into();
        assert_eq!(w.rerank().as_slice(), std::slice::from_ref(&k));
        assert_eq!(w.entries[&k].score, 70);
        w.entries.get_mut(&k).unwrap().job.source = "Websuche".into();
        assert_eq!(w.rerank().as_slice(), std::slice::from_ref(&k));
        assert_eq!(w.entries[&k].score, 85);
        w.profile.confirmed.push("Mehl".into());
        w.profile.skills.clear();
        assert_eq!(w.rerank().as_slice(), std::slice::from_ref(&k));
        assert_eq!(w.entries[&k].score, 100);
        w.profile.exclude = "Kantine".into();
        w.entries.get_mut(&k).unwrap().job.company = "Kantine".into();
        assert_eq!(w.rerank().as_slice(), std::slice::from_ref(&k));
        assert!(w.entries[&k].reasons[0].contains("Firma ausgeschlossen"));
    }

    #[test]
    fn alternatives_and_empty_criteria() {
        let mut p = profile("Rust Developer, Data Engineer (m/w/d)", "");
        assert_eq!(p.rank(&job("Data Engineer", "")).unwrap().0, 100);
        p.require_title = true;
        assert!(p.rank(&job("Data Developer", "")).is_none());
        assert_eq!(profile("", "sql").rank(&job("X", "SQL")).unwrap().0, 100);
        assert_eq!(profile("", "").rank(&job("X", "")).unwrap().0, 0);
    }

    #[test]
    fn remote_filter_keeps_unclear_jobs_marked() {
        let p = Profile {
            remote: true,
            ..profile("Koch", "")
        };
        let (_, reasons) = p.rank(&job("Koch", "Küche und Service")).unwrap();
        assert!(reasons.last().unwrap().starts_with("Homeoffice unklar"));
        assert!(p.rank(&job("Koch", "Kein Homeoffice")).is_none());
        // Structured data wins over the wording in both directions.
        let mut j = job("Koch", "Kein Homeoffice");
        j.work_mode = Some(Mode::Remote);
        assert!(p.rank(&j).is_some());
        j = job("Koch", "100% remote");
        j.work_mode = Some(Mode::Onsite);
        assert!(p.rank(&j).is_none());
    }
}
