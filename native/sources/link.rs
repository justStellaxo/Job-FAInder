//! Recognizes employer boards by their address. Nothing is requested here.

use super::{endpoint, terms};
use crate::model::{Source, web_url};

/// Subdomains of the providers themselves.
const RESERVED: &[&str] = &[
    "api",
    "app",
    "apply",
    "blog",
    "career",
    "developer",
    "developers",
    "docs",
    "help",
    "jobs",
    "resources",
    "status",
    "support",
    "www",
];

/// Where the id of a board is found, shown next to the input.
pub fn hint(source: &str) -> &'static str {
    match source {
        "Greenhouse" => "job-boards.greenhouse.io/ID",
        "Lever" => "jobs.lever.co/ID",
        "Lever EU" => "jobs.eu.lever.co/ID",
        "Ashby" => "jobs.ashbyhq.com/ID",
        "SmartRecruiters" => "jobs.smartrecruiters.com/ID/…",
        "Personio" => "ID.jobs.personio.de oder .com",
        "Recruitee" => "ID.recruitee.com",
        "Workable" => "apply.workable.com/ID",
        "Teamtailor" => "ID.teamtailor.com",
        "softgarden" => "ID.career.softgarden.de",
        "Pinpoint" => "ID.pinpointhq.com",
        _ => "",
    }
}

/// The board an address belongs to: a careers page, a single posting or an API address.
/// `None` for plain ids, unknown hosts and addresses that do not name the employer.
pub fn detect(address: &str) -> Option<Source> {
    let address = terms(address).next()?;
    let url = web_url(&if address.contains("://") {
        address.to_owned()
    } else {
        format!("https://{address}")
    })?;
    let host = url.host_str()?;
    let path: Vec<&str> = url.path_segments()?.filter(|s| !s.is_empty()).collect();
    let first = path.first().copied();
    let after = |name: &str| {
        let at = path.iter().position(|s| *s == name)?;
        path.get(at + 1).copied()
    };
    let company = url
        .query_pairs()
        .find(|(key, _)| key == "for")
        .map(|(_, id)| id.into_owned());
    let (name, board) = match host {
        "boards.greenhouse.io"
        | "job-boards.greenhouse.io"
        | "boards.eu.greenhouse.io"
        | "job-boards.eu.greenhouse.io" => (
            "Greenhouse",
            if first == Some("embed") {
                company.as_deref()
            } else {
                first
            },
        ),
        "boards-api.greenhouse.io" => ("Greenhouse", after("boards")),
        "jobs.lever.co" => ("Lever", first),
        "api.lever.co" => ("Lever", after("postings")),
        "jobs.eu.lever.co" => ("Lever EU", first),
        "api.eu.lever.co" => ("Lever EU", after("postings")),
        "jobs.ashbyhq.com" => ("Ashby", first),
        "api.ashbyhq.com" => ("Ashby", after("job-board")),
        "jobs.smartrecruiters.com" | "careers.smartrecruiters.com" => (
            "SmartRecruiters",
            if first == Some("oneclick-ui") {
                after("company")
            } else {
                first
            },
        ),
        "api.smartrecruiters.com" => ("SmartRecruiters", after("companies")),
        // Short links to a posting do not name the employer.
        "apply.workable.com" => match first {
            Some("api") => ("Workable", after("accounts")),
            Some("j") => return None,
            _ => ("Workable", first),
        },
        _ => {
            let (name, id) = [
                ("Personio", ".jobs.personio.de"),
                ("Personio", ".jobs.personio.com"),
                ("Recruitee", ".recruitee.com"),
                ("Teamtailor", ".teamtailor.com"),
                ("Pinpoint", ".pinpointhq.com"),
                ("softgarden", ".career.softgarden.de"),
                ("softgarden", ".softgarden.io"),
                ("Workable", ".workable.com"),
            ]
            .into_iter()
            .find_map(|(name, domain)| Some((name, host.strip_suffix(domain)?)))?;
            // Teamtailor publishes its own positions on career.teamtailor.com.
            let employer = !RESERVED.contains(&id) || (name == "Teamtailor" && id == "career");
            (name, employer.then_some(id))
        }
    };
    let board = board?;
    endpoint(name, board).ok()?;
    Some(Source::new(name, board))
}
