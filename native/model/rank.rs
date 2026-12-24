use super::matching::{Term, Text, fold};
use super::{Job, Mode, Profile};

const FILLER: &[&str] = &[
    "und", "oder", "and", "or", "in", "im", "für", "for", "als", "mit", "the", "of", "m", "w", "d",
    "f", "x",
];

fn list(s: &str) -> impl Iterator<Item = &str> {
    s.split([',', ';', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn words(role: &str) -> Vec<&str> {
    let mut words: Vec<&str> = Vec::new();
    for word in role.split(|c: char| c.is_whitespace() || c == '/') {
        // "Entwickler*in" and "(Senior)"
        let word = word.split(['*', ':', '(', ')']).find(|s| !s.is_empty());
        let word = word.unwrap_or_default().trim_end_matches('.');
        let lower = word.to_lowercase();
        if word.chars().any(char::is_alphanumeric)
            && !FILLER.contains(&lower.as_str())
            && !words.iter().any(|w| w.to_lowercase() == lower)
        {
            words.push(word);
        }
    }
    words
}

/// Names the wording in the posting when it differs from the term.
fn shown(term: &str, found: &str) -> String {
    if fold(term) == fold(found) {
        term.into()
    } else {
        format!("{term} (als „{found}“)")
    }
}

impl Profile {
    /// Match with the profile in percent plus its explanation; `None` if a firm filter excludes the job.
    pub fn rank(&self, job: &Job) -> Option<(u32, Vec<String>)> {
        let mode = job.mode();
        let company = Text::heading(&job.company);
        if (self.remote && mode == Mode::Onsite)
            || list(&self.exclude).any(|s| company.find(&Term::new(s)).is_some())
        {
            return None;
        }
        let title = Text::heading(&job.title);
        let body = Text::body(&job.description);
        let anywhere = |term: &Term| {
            title
                .find(term)
                .or_else(|| company.find(term))
                .or_else(|| body.find(term))
        };
        let mut score = 0.;
        let mut maximum = 0.;
        let mut reasons = Vec::new();
        let mut absent: Vec<String> = Vec::new();

        // Comma-separated roles are alternatives; the best one counts.
        let mut best: Option<(f64, [Vec<String>; 3])> = None;
        for role in list(&self.query).map(words).filter(|w| !w.is_empty()) {
            let mut hits: [Vec<String>; 3] = Default::default();
            for word in &role {
                let term = Term::new(word);
                if let Some(found) = title.find(&term) {
                    hits[0].push(shown(word, found));
                } else if let Some(found) = anywhere(&term) {
                    hits[1].push(shown(word, found));
                } else {
                    hits[2].push((*word).into());
                }
            }
            if self.require_title && hits[0].len() < role.len() {
                continue;
            }
            let points = (50 * hits[0].len() + 10 * hits[1].len()) as f64 / role.len() as f64;
            if best.as_ref().is_none_or(|(p, _)| points > *p) {
                best = Some((points, hits));
            }
        }
        if let Some((points, [in_title, in_text, missing])) = best {
            score += points;
            maximum += 50.;
            if !in_title.is_empty() {
                reasons.push(format!("Im Titel: {}", in_title.join(", ")));
            }
            if !in_text.is_empty() {
                reasons.push(format!("Nur im Text: {}", in_text.join(", ")));
            }
            reasons.push(format!("Suchbegriffe {points:.0}/50"));
            absent.extend(missing);
        } else if self.require_title && list(&self.query).any(|r| !words(r).is_empty()) {
            return None;
        }

        if list(&self.region).next().is_some() {
            maximum += 20.;
            let place = Text::heading(&job.location);
            if let Some(region) =
                list(&self.region).find(|r| place.find(&Term::phrase(r)).is_some())
            {
                score += 20.;
                reasons.push(format!("Zielregion {region} 20/20"));
            } else if self.require_region {
                return None;
            } else if mode == Mode::Remote {
                score += 10.;
                reasons.push("Remote statt Zielregion 10/20".into());
            } else if job.location.trim().is_empty() {
                reasons.push("Ort nicht angegeben 0/20".into());
            } else {
                reasons.push("Zielregion nicht im Ort genannt 0/20".into());
            }
        }

        let mut skills: Vec<(String, &str)> = list(&self.skills)
            .chain(self.confirmed.iter().map(|s| s.trim()))
            .filter(|s| !s.is_empty())
            .map(|s| (fold(s), s))
            .collect();
        skills.sort();
        skills.dedup_by(|a, b| a.0 == b.0);
        if !skills.is_empty() {
            maximum += 30.;
            let total = skills.len();
            let mut found = Vec::new();
            for (_, skill) in skills {
                let name = skill.to_lowercase();
                match anywhere(&Term::new(skill)) {
                    Some(hit) => found.push(shown(&name, hit)),
                    None => absent.push(name),
                }
            }
            let points = 30. * found.len() as f64 / total as f64;
            score += points;
            if !found.is_empty() {
                reasons.push(format!("In der Anzeige: {}", found.join(", ")));
            }
            reasons.push(format!("Kenntnisse {points:.0}/30"));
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
        if self.remote && mode == Mode::Unknown {
            reasons.push("Homeoffice unklar · in der Anzeige prüfen".into());
        }
        let percent = if maximum > 0. {
            score * 100. / maximum
        } else {
            0.
        };
        Some((percent.round() as u32, reasons))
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
            assert!(!reasons.join(" ").contains("Nicht in"), "{reasons:?}");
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
