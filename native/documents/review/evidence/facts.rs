//! Results that depend on the CV and the confirmed skills alone. Typing in a
//! draft or letter must not read a CV of many pages again for every letter.

use super::{address, cv, limited_skills, names, personal_statements, review_lines};
use std::{
    cell::{OnceCell, RefCell},
    collections::HashMap,
    ops::Range,
};

/// Everything the review derives from the CV and the confirmed skills alone.
/// For a long CV this is nearly all of the work, and it stays the same while
/// the applicant types in a draft, a letter or a message. Only [`Self::of`]
/// hands it out, after comparing the exact input.
pub struct CvFacts {
    cv: String,
    confirmed: Vec<String>,
    lines: OnceCell<Vec<Range<usize>>>,
    statements: OnceCell<Vec<Range<usize>>>,
    /// Dictionary skills of each statement.
    named: OnceCell<Vec<Vec<String>>>,
    own: OnceCell<Vec<String>>,
    passages: OnceCell<cv::SkillPassages>,
    /// Per skill the line from `limited_skills`, or `None` without a limit.
    limits: RefCell<HashMap<String, Option<String>>>,
}

impl CvFacts {
    pub(in super::super) fn of<'a>(
        kept: &'a mut Option<Self>,
        cv: &str,
        confirmed: &[String],
    ) -> &'a Self {
        if kept
            .as_ref()
            .is_some_and(|facts| facts.cv != cv || facts.confirmed != confirmed)
        {
            *kept = None;
        }
        kept.get_or_insert_with(|| Self {
            cv: cv.to_owned(),
            confirmed: confirmed.to_vec(),
            lines: OnceCell::new(),
            statements: OnceCell::new(),
            named: OnceCell::new(),
            own: OnceCell::new(),
            passages: OnceCell::new(),
            limits: RefCell::default(),
        })
    }

    /// Positions of passages borrowed from this exact CV.
    fn positions<'a>(&'a self, parts: impl Iterator<Item = &'a str>) -> Vec<Range<usize>> {
        parts
            .map(|part| {
                let start = address(part) - address(&self.cv);
                start..start + part.len()
            })
            .collect()
    }

    pub(super) fn lines(&self) -> impl Iterator<Item = &str> {
        self.lines
            .get_or_init(|| self.positions(review_lines(&self.cv)))
            .iter()
            .map(|at| &self.cv[at.clone()])
    }

    fn statements(&self) -> impl Iterator<Item = &str> {
        self.statements
            .get_or_init(|| self.positions(personal_statements(&self.cv, |_| {})))
            .iter()
            .map(|at| &self.cv[at.clone()])
    }

    /// Literal copies are checked against the full CV. Restrict only the
    /// separate evidence used to validate a new claim or interview example.
    pub(super) fn own_skills(&self) -> &[String] {
        self.own.get_or_init(|| {
            let experience: Vec<_> = self.statements().collect();
            cv::own_skills(&experience.join("\n"))
        })
    }

    /// All statements for which `names` can be true, and some more. Looking
    /// closely at every statement for every skill takes too long.
    fn naming(&self, skill: &str) -> Vec<&str> {
        let literal = cv::literal_pattern(skill);
        let named = self
            .named
            .get_or_init(|| self.statements().map(cv::skills).collect());
        self.statements()
            .zip(named)
            .filter(|(statement, skills)| {
                skills.iter().any(|s| s == skill)
                    || literal.as_ref().is_some_and(|p| p.is_match(statement))
            })
            .map(|(statement, _)| statement)
            .collect()
    }

    pub(in super::super) fn passages(&self) -> &cv::SkillPassages {
        self.passages
            .get_or_init(|| cv::skill_passages(&self.cv, &self.confirmed))
    }

    /// Skills named in this text that the CV only states with a limitation.
    pub(super) fn limited_skills(&self, used: &str) -> HashMap<String, String> {
        let known = &self.passages().known;
        let mut limits = self.limits.borrow_mut();
        let open: Vec<_> = known
            .iter()
            .map(|(skill, _)| skill)
            .filter(|skill| names(used, skill))
            .collect();
        let new: Vec<_> = open
            .iter()
            .copied()
            .filter(|skill| !limits.contains_key(*skill))
            .collect();
        if !new.is_empty() {
            let found = limited_skills(&self.cv, |skill| self.naming(skill), &new);
            for skill in new {
                limits.insert(skill.clone(), found.get(skill).cloned());
            }
        }
        open.into_iter()
            .filter_map(|skill| Some((skill.clone(), limits[skill].clone()?)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Entry, Evidence, Profile, evidence, evidence_for};
    use super::*;
    use crate::{documents::review, model::MailDraft};

    const CV: &str = "Alex Beispiel\n2019 – 2024\nFachkraft, Beispiel GmbH\n• Ich arbeite mit Rust.\n\
        • Grundkenntnisse in Docker\n• Schulung zu Excel besucht\n• Wareneingang in\n  SAP gebucht\n\n\
        Keine Erfahrung mit\n• Kafka\n\nMeine Kollegen nutzen Kubernetes.\nIch nutze SQL.\n\
        Ich nutze SQL nicht.\nStatt Java habe ich Python genutzt.\nSeit Mai übe ich Korbflechten aus.\n\
        Erste Erfahrung mit Korb-\nflechten. Master in Informatik.";

    fn all(e: &Evidence) -> String {
        let statements: Vec<_> = e
            .statements
            .iter()
            .map(|s| {
                (
                    s.document,
                    s.text.clone(),
                    s.notes.clone(),
                    s.confirmations.clone(),
                )
            })
            .collect();
        let lists = [&e.open, &e.missing, &e.posting, &e.skills].map(Clone::clone);
        format!("{lists:?} {statements:?}")
    }

    /// Nothing computed for an earlier text, CV or confirmation may remain.
    #[test]
    fn kept_results_always_equal_a_new_review_of_the_current_texts() {
        let today = chrono::Local::now().date_naive();
        let letters = [
            "",
            "Ich nutze Docker.",
            "Ich nutze Docker, Excel und Rust.",
            "Ich nutze Kafka, Kubernetes, SQL, Java und SAP.",
            "Ich kenne Korbflechten und spreche Japanisch.",
            "Seit 2019 leite ich 45 Personen bei Phantasia. Master in Informatik.",
        ];
        let shorter = CV.replace("• Ich arbeite mit Rust.\n", "");
        let plain = CV.replace("Grundkenntnisse in", "Ich arbeite mit");
        let cvs = [CV, &shorter, &plain, "", CV];
        let confirmed = [vec![], vec!["Korbflechten".to_owned(), "Rust".to_owned()]];
        let mut kept = None;
        let mut different = Vec::new();
        let mut cases = Vec::new();
        // Change one input at a time. Otherwise a new confirmation would hide
        // results that are left over from another CV or letter.
        for confirmed in &confirmed {
            for cv in cvs {
                let letters = letters.iter().chain(letters.iter().rev());
                cases.extend(letters.map(|letter| (cv, confirmed, *letter)));
            }
        }
        for (cv, confirmed, letter) in cases {
            let p = Profile {
                cv: cv.to_owned(),
                confirmed: confirmed.clone(),
                ..Default::default()
            };
            let mut e = Entry {
                draft: format!("{CV}\n{letter}"),
                letter: letter.into(),
                mail_draft: Some(MailDraft {
                    body: letter.into(),
                    ..Default::default()
                }),
                ..Default::default()
            };
            e.job.description = "Rust, Docker, Kafka und Korbflechten.".into();
            let mail = e.mail_draft.as_ref();
            let reused = evidence_for(&e, &p, today, &e.draft, mail, &mut kept);
            let reused = all(&reused);
            assert_eq!(reused, all(&evidence(&e, &p, today)), "{cv}: {letter}");
            assert_eq!(
                review::questions_for(&e.job, cv, confirmed, &mut kept),
                review::questions(&e.job, cv, confirmed),
                "{cv}"
            );
            if !different.contains(&reused) {
                different.push(reused);
            }
        }
        // The cases really tell the CVs, confirmations and letters apart.
        assert!(different.len() > 20, "{}", different.len());
    }

    #[test]
    fn the_quick_selection_never_drops_a_statement_about_a_skill() {
        let mut kept = None;
        let facts = CvFacts::of(&mut kept, CV, &[]);
        let mut found = 0;
        for skill in [
            "Rust",
            "Docker",
            "Excel",
            "SAP",
            "SQL",
            "Python",
            "Java",
            "Korbflechten",
            "beispiel  gmbh",
            "nicht",
            "(",
        ] {
            let selected = facts.naming(skill);
            for statement in facts.statements().filter(|s| names(s, skill)) {
                assert!(selected.contains(&statement), "{skill}: {statement}");
                found += 1;
            }
        }
        assert!(found > 5, "{found}");
    }
}
