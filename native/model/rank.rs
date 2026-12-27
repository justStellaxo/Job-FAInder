use super::geo::Region;
use super::matching::{Term, Text, fold};
use super::professions::{Profession, plain, words};
use super::{Job, Mode, Profile, Workspace, excluded};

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
        format!("{term} (als „{found}“)")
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

/// A profile with all search terms prepared, for rating many jobs.
pub(super) struct Rating<'a> {
    profile: &'a Profile,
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
            roles: list(&profile.query).filter_map(Role::new).collect(),
            exclude: list(&profile.exclude).map(|s| (s, Term::new(s))).collect(),
            region: Region::new(&profile.region, profile.radius),
            skills: skills
                .into_iter()
                .map(|(_, s)| (s.to_lowercase(), Term::new(s)))
                .collect(),
        }
    }

    /// One result per word of the role, plus notes on professions known by another name.
    fn role(role: &Role, title: &Text, body: &Text) -> (Vec<Hit>, Vec<String>) {
        let mut notes = Vec::new();
        let mut hits: Vec<Hit> = role
            .words
            .iter()
            .enumerate()
            .map(|(i, (word, term))| {
                let profession = role.professions.iter().find(|p| p.words.contains(&i));
                if let Some(found) = title.find(term)
                    && profession.is_none_or(|p| p.allows(title))
                {
                    Hit::Title(shown(word, found))
                } else if let Some(found) = body.find(term)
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
            let found = if let Some(found) = p.find(title) {
                own.fill(Hit::Joined(true));
                own[0] = Hit::Title(p.name.clone());
                found
            } else if let Some(first) = own.iter().position(|h| *h == Hit::Missing)
                && let Some(found) = p.find(body)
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
                notes.push(format!("„{found}“ als {} erkannt", p.name));
            }
        }
        (hits, notes)
    }

    /// Match in percent with its explanation, or the reason why a firm filter excludes the job.
    pub fn judge(&self, job: &Job) -> Result<(u32, Vec<String>), String> {
        let p = self.profile;
        let mode = job.mode();
        if p.remote && mode == Mode::Onsite {
            return Err("Reine Präsenzstelle".into());
        }
        if !self.exclude.is_empty() {
            let company = Text::heading(&job.company);
            if let Some((name, _)) = self.exclude.iter().find(|(_, t)| company.find(t).is_some()) {
                return Err(format!("Firma ausgeschlossen: {name}"));
            }
        }
        let heading = plain(&job.title);
        let title = Text::heading(&heading);
        let body = Text::body(&job.description);
        let mut score = 0.;
        let mut maximum = 0.;
        let mut reasons = Vec::new();
        let mut absent: Vec<String> = Vec::new();

        // Comma-separated roles are alternatives; the best one counts.
        let mut best: Option<(f64, &Role, Vec<Hit>, Vec<String>)> = None;
        for role in &self.roles {
            let (hits, notes) = Self::role(role, &title, &body);
            let count = |f: fn(&Hit) -> bool| hits.iter().filter(|h| f(h)).count();
            let in_title = count(|h| matches!(h, Hit::Title(_) | Hit::Joined(true)));
            let in_text = count(|h| matches!(h, Hit::Text(_) | Hit::Joined(false)));
            if p.require_title && in_title < hits.len() {
                continue;
            }
            let points = (50 * in_title + 10 * in_text) as f64 / hits.len() as f64;
            if best.as_ref().is_none_or(|(old, ..)| points > *old) {
                best = Some((points, role, hits, notes));
            }
        }
        if let Some((points, role, hits, notes)) = best {
            score += points;
            maximum += 50.;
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
                reasons.push(format!("Im Titel: {}", in_title.join(", ")));
            }
            if !in_text.is_empty() {
                reasons.push(format!("Nur im Text: {}", in_text.join(", ")));
            }
            reasons.extend(notes);
            reasons.push(format!("Suchbegriffe {points:.0}/50"));
        } else if !self.roles.is_empty() {
            return Err("Suchwörter nicht vollständig im Titel".into());
        }

        if let Some(region) = &self.region {
            maximum += 20.;
            let fit = region.fit(&job.location);
            let points = match fit.inside {
                Some(true) => 20,
                Some(false) if p.require_region => {
                    return Err(format!("Außerhalb der Zielregion: {}", fit.text));
                }
                _ if mode == Mode::Remote => 10,
                Some(false) => 0,
                None => 10,
            };
            score += f64::from(points);
            let text = if fit.inside != Some(true) && mode == Mode::Remote {
                "Remote statt Zielregion".into()
            } else {
                fit.text
            };
            reasons.push(format!("{text} {points}/20"));
        }

        if !self.skills.is_empty() {
            maximum += 30.;
            let employer = Term::phrase(&job.company);
            let mut found = Vec::new();
            let mut missing = Vec::new();
            for (name, term) in &self.skills {
                match title.find(term).or_else(|| body.stated(term, &employer)) {
                    Some(hit) => found.push(shown(name, hit)),
                    None => missing.push(name.clone()),
                }
            }
            let enough = self.skills.len().min(ENOUGH);
            let points = 30. * found.len().min(enough) as f64 / enough as f64;
            if !found.is_empty() {
                reasons.push(format!("In der Anzeige: {}", found.join(", ")));
            }
            // A missing text is no evidence against the job and none for it.
            let gap = if !job.has_description() {
                Some("Stellentext fehlt")
            } else if job.excerpt() {
                Some("Nur Suchausschnitt")
            } else {
                None
            };
            if let Some(gap) = gap.filter(|_| points < 15.) {
                score += 15.;
                reasons.push(format!("{gap} · Kenntnisse offen 15/30"));
            } else {
                score += points;
                absent.extend(missing);
                let rule = if found.len() < enough {
                    format!(" · {} gefunden, volle Punkte ab {enough}", found.len())
                } else {
                    String::new()
                };
                reasons.push(format!("Kenntnisse {points:.0}/30{rule}"));
            }
        }
        if !absent.is_empty() {
            let mut seen = std::collections::HashSet::new();
            absent.retain(|s| seen.insert(fold(s)));
            let more = absent.len().saturating_sub(6);
            absent.truncate(6);
            if more > 0 {
                absent.push(format!("{more} weitere"));
            }
            reasons.push(format!(
                "Nicht in der Anzeige gefunden: {}",
                absent.join(", ")
            ));
        }
        if p.remote && mode == Mode::Unknown {
            reasons.push("Homeoffice unklar · in der Anzeige prüfen".into());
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
    /// Match with the profile in percent plus its explanation, or the reason for excluding the job.
    pub fn judge(&self, job: &Job) -> Result<(u32, Vec<String>), String> {
        Rating::new(self).judge(job)
    }

    #[cfg(test)]
    pub fn rank(&self, job: &Job) -> Option<(u32, Vec<String>)> {
        self.judge(job).ok()
    }
}

impl Workspace {
    /// Rates all jobs again after a change of the profile. Returns the changed keys, which still
    /// have to be saved. Jobs that no longer fit stay, with 0 % and the reason.
    pub fn rerank(&mut self) -> Vec<String> {
        let rating = Rating::new(&self.profile);
        let mut changed = Vec::new();
        for (key, e) in &mut self.entries {
            let (score, reasons) = rating.judge(&e.job).unwrap_or_else(excluded);
            if (score, &reasons) != (e.score, &e.reasons) {
                (e.score, e.reasons) = (score, reasons);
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
