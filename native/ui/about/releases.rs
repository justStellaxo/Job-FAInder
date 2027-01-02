//! Metadata only. All pages requested by one click share the same limits.
use super::{AtomicBool, Duration, REPOSITORY, VERSION, sources};
use anyhow::{Context, Result, anyhow, bail, ensure};
use reqwest::header::{HeaderMap, LINK};
use semver::Version;
use serde_json::Value;
use std::{io::Read, time::Instant};

#[cfg(test)]
mod tests;

const PER_PAGE: usize = 20;
const MAX_PAGES: usize = 3;
const MAX_BYTES: usize = 5_000_000;
const TIMEOUT: Duration = Duration::from_secs(20);
const INCOMPLETE: &str = "Die Versionsliste konnte nicht vollständig geprüft werden. Bitte „Veröffentlichungen“ ansehen.";

fn parse(tag: &str) -> Option<Version> {
    // Accept one conventional tag prefix, never an arbitrary numeric prefix.
    Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()
}

struct Release {
    version: Version,
    tag: String,
    preview: bool,
}

impl Release {
    fn published(row: &Value) -> Option<Self> {
        let tag = row["tag_name"].as_str()?;
        let version = parse(tag)?;
        let preview = match row.get("prerelease") {
            None => false,
            Some(flag) => flag.as_bool()?,
        } || !version.pre.is_empty();
        Some(Self {
            version,
            tag: tag.into(),
            preview,
        })
    }

    fn higher_than(&self, other: &Self) -> bool {
        self.version
            .cmp_precedence(&other.version)
            // A stable publication wins an equal-version tie. The final choice
            // only makes the displayed tag deterministic across build variants.
            .then_with(|| other.preview.cmp(&self.preview))
            .then_with(|| self.tag.cmp(&other.tag))
            .is_gt()
    }
}

#[derive(Default)]
struct Summary {
    latest: Option<Release>,
    stable: Option<Version>,
    incomplete: bool,
}

impl Summary {
    fn add(&mut self, rows: &[Value]) {
        for row in rows {
            if row["draft"] == true {
                continue;
            }
            if row.get("draft").is_some_and(|flag| !flag.is_boolean()) {
                self.incomplete = true;
                continue;
            }
            let Some(release) = Release::published(row) else {
                self.incomplete = true;
                continue;
            };
            if !release.preview
                && self
                    .stable
                    .as_ref()
                    .is_none_or(|v| release.version.cmp_precedence(v).is_gt())
            {
                self.stable = Some(release.version.clone());
            }
            if self
                .latest
                .as_ref()
                .is_none_or(|old| release.higher_than(old))
            {
                self.latest = Some(release);
            }
        }
    }

    fn message(&self, installed: &str) -> String {
        let Some(current) = parse(installed) else {
            return tr!("Cannot compare the installed version. See “Releases”.", "Die installierte Version lässt sich nicht vergleichen. Bitte „Veröffentlichungen“ ansehen.").into();
        };
        if let Some(release) = &self.latest
            && release.version.cmp_precedence(&current).is_gt()
        {
            let mut message = tr_format!(
                "Version {}{} is available.",
                "Neue Version {}{} ist erschienen.",
                release.version,
                if release.preview {
                    tr!(" (pre-release)", " (Vorabversion)")
                } else {
                    ""
                }
            );
            if release.preview
                && let Some(v) = &self.stable
                && v.cmp_precedence(&current).is_gt()
            {
                message.push_str(&tr_format!(
                    " Stable version {v} is also available.",
                    " Auch die reguläre Version {v} ist verfügbar."
                ));
            }
            if self.incomplete {
                message.push(' ');
                message.push_str(crate::language::label(INCOMPLETE));
            }
            message
        } else if self.incomplete {
            crate::language::label(INCOMPLETE).into()
        } else if self.latest.is_none() {
            tr!("No releases yet.", "Es gibt noch keine Veröffentlichung.").into()
        } else {
            tr_format!(
                "Version {current} is up to date.",
                "Version {current} ist aktuell."
            )
        }
    }
}

// The Link header only signals whether to fetch the next sequential page.
// Neither its URL nor any other server-provided URL is ever requested.
fn has_next(headers: &HeaderMap, page: usize, count: usize) -> Result<bool> {
    if !headers.contains_key(LINK) {
        return Ok(count == PER_PAGE);
    }
    let mut next = false;
    for link in headers.get_all(LINK) {
        for part in link
            .to_str()
            .context(crate::language::label(INCOMPLETE))?
            .split(',')
        {
            let (target, attrs) = part
                .trim()
                .split_once('>')
                .context(crate::language::label(INCOMPLETE))?;
            let rel = attrs
                .split(';')
                .map(str::trim)
                .find_map(|s| s.strip_prefix("rel="))
                .context(crate::language::label(INCOMPLETE))?
                .trim_matches('"');
            if rel == "next" {
                let url = url::Url::parse(
                    target
                        .strip_prefix('<')
                        .context(crate::language::label(INCOMPLETE))?,
                )
                .context(crate::language::label(INCOMPLETE))?;
                ensure!(
                    url.scheme() == "https"
                        && url.host_str() == Some("api.github.com")
                        && url
                            .query_pairs()
                            .any(|(key, value)| key == "page"
                                && value.parse::<usize>() == Ok(page + 1)),
                    crate::language::label(INCOMPLETE)
                );
                next = true;
            } else {
                ensure!(
                    matches!(rel, "prev" | "first" | "last"),
                    crate::language::label(INCOMPLETE)
                );
            }
        }
    }
    Ok(next)
}

fn read_page(
    mut body: impl Read,
    remaining: &mut usize,
    cancel: &AtomicBool,
    deadline: Instant,
) -> Result<Vec<Value>> {
    let mut bytes = Vec::new();
    let mut block = [0; 16_384];
    loop {
        sources::check(cancel)?;
        ensure!(
            Instant::now() < deadline,
            crate::language::label(INCOMPLETE)
        );
        let limit = block.len().min(*remaining + 1);
        let n = body
            .read(&mut block[..limit])
            .context(crate::language::label(INCOMPLETE))?;
        if n == 0 {
            break;
        }
        ensure!(n <= *remaining, crate::language::label(INCOMPLETE));
        *remaining -= n;
        bytes.extend_from_slice(&block[..n]);
    }
    serde_json::from_slice(&bytes).context(crate::language::label(INCOMPLETE))
}

fn query<R: Read>(
    cancel: &AtomicBool,
    mut send: impl FnMut(&str, Duration) -> Result<(u16, HeaderMap, R)>,
) -> Result<String> {
    let path = REPOSITORY
        .strip_prefix("https://github.com/")
        .context(crate::language::label(INCOMPLETE))?;
    let mut summary = Summary::default();
    let mut remaining = MAX_BYTES;
    let deadline = Instant::now() + TIMEOUT;
    for page in 1..=MAX_PAGES {
        sources::check(cancel)?;
        let timeout = deadline.saturating_duration_since(Instant::now());
        ensure!(
            !timeout.is_zero() && remaining > 0,
            crate::language::label(INCOMPLETE)
        );
        let address =
            format!("https://api.github.com/repos/{path}/releases?per_page={PER_PAGE}&page={page}");
        let (code, headers, body) = send(&address, timeout)?;
        match code {
            200 => (),
            300..=399 => bail!(tr!(
                "Update checks do not follow redirects. See “Releases”.",
                "Die Versionssuche folgt keiner Weiterleitung. Bitte „Veröffentlichungen“ ansehen."
            )),
            403 | 429 => bail!(tr!(
                "GitHub is not accepting requests. Try again later.",
                "GitHub nimmt gerade keine Anfragen an. Später erneut suchen."
            )),
            _ => bail!(
                "{}",
                tr_format!(
                    "GitHub returned HTTP {code}. Check “Releases”.",
                    "GitHub meldet HTTP {code}. Seite „Veröffentlichungen“ prüfen."
                )
            ),
        }
        let rows = read_page(body, &mut remaining, cancel, deadline)?;
        ensure!(rows.len() <= PER_PAGE, crate::language::label(INCOMPLETE));
        summary.add(&rows);
        sources::check(cancel)?;
        ensure!(
            Instant::now() < deadline,
            crate::language::label(INCOMPLETE)
        );
        if !has_next(&headers, page, rows.len())? {
            return Ok(summary.message(VERSION));
        }
        ensure!(!rows.is_empty(), crate::language::label(INCOMPLETE));
    }
    summary.incomplete = true;
    Ok(summary.message(VERSION))
}

pub(super) fn check(cancel: &AtomicBool) -> Result<String> {
    sources::check(cancel)?;
    let client = reqwest::blocking::Client::builder()
        .user_agent(concat!("JobFINDER/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .build()
        .context(tr!(
            "Could not prepare the update check.",
            "Versionssuche konnte nicht vorbereitet werden."
        ))?;
    query(cancel, |address, timeout| {
        let reply = client
            .get(address)
            .timeout(timeout)
            .header("Accept", "application/vnd.github+json")
            .send()
            .map_err(|_| {
                anyhow!(tr!(
                    "Cannot reach GitHub. Try again later.",
                    "GitHub ist nicht erreichbar. Bitte später erneut versuchen."
                ))
            })?;
        Ok((reply.status().as_u16(), reply.headers().clone(), reply))
    })
}

#[cfg(test)]
pub(super) fn number(version: &str) -> Option<[u64; 3]> {
    parse(version).map(|v| [v.major, v.minor, v.patch])
}

#[cfg(test)]
pub(super) fn newest(rows: &Value) -> Option<(String, bool)> {
    let mut summary = Summary::default();
    summary.add(rows.as_array()?);
    summary.latest.map(|release| (release.tag, release.preview))
}

#[cfg(test)]
pub(super) fn verdict(rows: &Value) -> String {
    let mut summary = Summary::default();
    summary.add(rows.as_array().unwrap());
    summary.message(VERSION)
}
