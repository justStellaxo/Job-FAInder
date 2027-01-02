//! Recompute the named search, then apply a small, reversible local preference.
//! Never change the stored score or the rules that exclude a posting.
use crate::{cv, documents, model::*};
use anyhow::{Result, ensure};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pick {
    pub key: String,
    pub reasons: Vec<String>,
    pub score: u32,
}

fn features(job: &Job) -> BTreeSet<String> {
    let title = fold(&job.title);
    let mut features = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| {
            s.chars().count() >= 3
                && !matches!(
                    *s,
                    "und" | "oder" | "alle" | "divers" | "the" | "and" | "mit" | "fuer"
                )
        })
        .map(str::to_owned)
        .collect::<BTreeSet<_>>();
    if !job.company.trim().is_empty() {
        features.insert(format!("Firma {}", fold(job.company.trim())));
    }
    features
}

pub fn shortlist(w: &Workspace, p: &Profile, keys: &[String], learning: bool) -> Vec<Pick> {
    let mut weights = BTreeMap::<String, i64>::new();
    if learning {
        for (key, e) in &w.entries {
            let sign = match e.status.as_str() {
                "Merkliste" => 1,
                "Ignoriert" => -1,
                _ => continue,
            };
            if w.status_key(key) != *key {
                continue;
            }
            for term in features(&e.job) {
                *weights.entry(term).or_default() += sign;
            }
        }
    }
    let judge = p.judge_many();
    let mut keys = keys.to_vec();
    keys.sort();
    keys.dedup();
    let mut result = Vec::new();
    for key in w.represented(&keys) {
        let e = &w.entries[key];
        if w.entries[&w.status_key(key)].status != "Neu"
            || e.closed
            || !e.missing_since.is_empty()
            || e.job.details.expired()
            || !e.job.individual_posting()
        {
            continue;
        }
        let Ok((base, mut reasons)) = judge(&e.job) else {
            continue;
        };
        if base < p.schedule.min_score {
            continue;
        }
        let mut delta = 0;
        let mut terms = Vec::new();
        if learning {
            for term in features(&e.job) {
                if let Some(&v) = weights.get(&term)
                    && v != 0
                {
                    delta += v.clamp(-2, 2) * 3;
                    terms.push(term);
                }
            }
        }
        let score = (i64::from(base) + delta.clamp(-10, 10)).clamp(0, 100) as u32;
        if score < p.schedule.min_score {
            continue;
        }
        if reasons.is_empty() {
            reasons.push(tr_format!(
                "Search criteria met · {base}%",
                "Suchregeln erfüllt · {base} %"
            ));
        }
        if score != base {
            reasons.push(tr_format!(
                "Previous decisions for {} ({:+} points)",
                "Frühere Entscheidungen für {} ({:+} Punkte)",
                terms.join(", "),
                i64::from(score) - i64::from(base)
            ));
        }
        result.push(Pick {
            key: key.clone(),
            score,
            reasons,
        });
    }
    result.sort_by_key(|pick| std::cmp::Reverse(pick.score));
    result
}

pub fn prepare(p: &Profile, e: &Entry) -> Result<(String, String)> {
    ensure!(
        e.letter.is_empty() && e.draft.is_empty(),
        tr!(
            "Drafts kept. Open the job to edit them.",
            "Deine Entwürfe bleiben erhalten. Öffne die Stelle zum Bearbeiten."
        )
    );
    ensure!(
        !p.cv.trim().is_empty(),
        tr!(
            "Add a resume first.",
            "Bitte zuerst einen Lebenslauf hinterlegen."
        )
    );
    ensure!(
        e.status == "Neu" && !e.closed && !e.job.details.expired() && e.missing_since.is_empty(),
        tr!(
            "This job is no longer open.",
            "Die Stelle ist nicht mehr offen."
        )
    );
    ensure!(
        !e.job.excerpt() && e.job.has_description(),
        tr!(
            "Add the full listing first.",
            "Bitte zuerst die vollständige Anzeige übernehmen."
        )
    );
    let comparison = cv::comparison(&p.cv, &e.job.text());
    let title = e.job.title.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut body = tr_format!(
        "I am applying for the position of {title}.",
        "ich bewerbe mich auf die ausgeschriebene Position „{title}“."
    );
    let mut draft = tr_format!("**Resume · {title}**\n\n", "**Lebenslauf · {title}**\n\n");
    if !comparison.matched.is_empty() && !comparison.evidence.is_empty() {
        let skills = comparison.matched.join(", ");
        body.push_str(&tr_format!(
            " I would welcome the opportunity to use my skills in {skills} on your team.",
            " Gerne möchte ich meine Kenntnisse in den Bereichen {skills} bei Ihnen einsetzen."
        ));
        draft.push_str(&tr_format!(
            "**Relevant skills**\n{skills}\n\n",
            "**Passende Kenntnisse**\n{skills}\n\n"
        ));
    }
    body.push_str(tr!("\n\nI look forward to discussing my experience with you.", "\n\nIch freue mich darauf, Ihnen im Gespräch mehr über meine bisherigen Aufgaben zu erzählen."));
    draft.push_str(&p.cv);
    let letter =
        documents::prepared_letter(&p.contact, e, chrono::Local::now().date_naive(), &body);
    Ok((letter, draft))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn profile() -> Profile {
        Profile {
            query: "Developer".into(),
            skills: "SQL, Git, Excel, Python".into(),
            exclude: "Zeitarbeit".into(),
            cv: "Alex Beispiel\nKenntnisse: Rust, SQL und Git\nKeine Erfahrung mit Python".into(),
            ..Default::default()
        }
    }
    fn post(id: &str, title: &str) -> Job {
        Job {
            id: id.into(),
            title: title.into(),
            company: id.into(),
            source: "Demo".into(),
            description: "Rust und SQL".into(),
            ..Default::default()
        }
    }

    #[test]
    fn exact_cutoff_expiry_exclusions_and_repeated_keys() {
        let mut p = profile();
        let mut w = Workspace::default();
        let good = w.add(post("a", "Rust Developer"), None).unwrap();
        let mut expired = post("b", "Developer");
        expired.details.expires = "2001-01-01".into();
        let old = w.add(expired, None).unwrap();
        let no = w.add(post("Zeitarbeit", "Developer"), None).unwrap();
        let weak = w.add(post("d", "Verkauf"), None).unwrap();
        let keys = vec![good.clone(), old, no, weak, good.clone()];
        p.schedule.min_score = p.judge(&w.entries[&good].job).unwrap().0;
        assert!(p.schedule.min_score > 0);
        let got = shortlist(&w, &p, &keys, true);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].key, good);
        assert!(!got[0].reasons.is_empty());
    }
    #[test]
    fn feedback_is_bounded_reversible_and_confined_to_one_workspace() {
        let p = profile();
        let mut w = Workspace::default();
        let a = w.add(post("a", "Java Developer"), None).unwrap();
        let b = w.add(post("Nordlicht", "Rust Developer"), None).unwrap();
        let keys = [a.clone(), b.clone()];
        let base = shortlist(&w, &p, &keys, false);
        assert_eq!(base.len(), 2);
        for i in 0..5 {
            for (title, status) in [
                ("Rust Developer", "Merkliste"),
                ("Java Developer", "Ignoriert"),
            ] {
                let key = w.add(post(&format!("{i}{title}"), title), None).unwrap();
                w.entries.get_mut(&key).unwrap().status = status.into();
            }
        }
        let learned = shortlist(&w, &p, &keys, true);
        assert_eq!(learned[0].key, b);
        assert!(learned[0].score > learned[1].score);
        assert!(learned[1].score.abs_diff(base[1].score) <= 10);
        assert!(
            learned
                .iter()
                .any(|r| r.reasons.iter().any(|s| s.contains("Entscheidungen")))
        );
        let reset = shortlist(&w, &p, &keys, false);
        assert_eq!(base[0].score, reset[0].score);
        let mut other = Workspace::default();
        other.add(post("a", "Java Developer"), None);
        other.add(post("Nordlicht", "Rust Developer"), None);
        assert_eq!(shortlist(&other, &p, &keys, true)[0].score, base[0].score);
        let mut filtered = p.clone();
        filtered.exclude = "Nordlicht".into();
        assert_eq!(shortlist(&w, &filtered, &keys, true).len(), 1);
    }
    #[test]
    fn pair_uses_only_supported_skills_and_preserves_original_text() -> Result<()> {
        let p = profile();
        let mut e = Entry {
            job: post("a", "Developer"),
            status: "Neu".into(),
            ..Default::default()
        };
        e.job.description.push_str(", Python, Java");
        let (letter, draft) = prepare(&p, &e)?;
        assert!(draft.ends_with(&p.cv));
        assert!(letter.contains("Developer") && letter.contains("Rust"));
        assert!(!letter.contains("Python") && !letter.contains("Java"));
        assert!(prepare(&Profile::default(), &e).is_err());
        e.letter = "Eigener Text".into();
        assert!(prepare(&p, &e).is_err());
        Ok(())
    }
}
