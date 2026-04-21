from __future__ import annotations

import re
from collections.abc import Iterable
from dataclasses import dataclass, field
from html import unescape
from html.parser import HTMLParser
from pathlib import Path

from jobfinder_core.models import JobPosting, RemoteType

FIXTURE_DIR = Path(__file__).resolve().parents[2] / "tests" / "fixtures" / "mock_sites"


@dataclass(slots=True)
class HtmlNode:
    tag: str
    attrs: dict[str, str]
    children: list[HtmlChild] = field(default_factory=list)


HtmlChild = str | HtmlNode


class _TreeBuilder(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=False)
        self.root = HtmlNode("__root__", {})
        self._stack: list[HtmlNode] = [self.root]

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        node = HtmlNode(tag.lower(), {name.lower(): value or "" for name, value in attrs})
        self._stack[-1].children.append(node)
        self._stack.append(node)

    def handle_endtag(self, tag: str) -> None:
        tag = tag.lower()
        for index in range(len(self._stack) - 1, 0, -1):
            if self._stack[index].tag == tag:
                self._stack = self._stack[: index]
                return

    def handle_startendtag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        node = HtmlNode(tag.lower(), {name.lower(): value or "" for name, value in attrs})
        self._stack[-1].children.append(node)

    def handle_data(self, data: str) -> None:
        if data:
            self._stack[-1].children.append(data)


def _parse_html(html: str) -> HtmlNode:
    parser = _TreeBuilder()
    parser.feed(html)
    parser.close()
    return parser.root


def _iter_nodes(node: HtmlNode) -> Iterable[HtmlNode]:
    for child in node.children:
        if isinstance(child, HtmlNode):
            yield child
            yield from _iter_nodes(child)


def _text_content(node: HtmlNode) -> str:
    parts: list[str] = []
    for child in node.children:
        if isinstance(child, str):
            parts.append(child)
        else:
            parts.append(_text_content(child))
    return _collapse_whitespace(unescape(" ".join(parts)))


def _node_text(node: HtmlNode | None) -> str:
    return _text_content(node) if node is not None else ""


def _collapse_whitespace(value: str) -> str:
    return re.sub(r"\s+", " ", value).strip()


def _class_tokens(node: HtmlNode) -> set[str]:
    return {token for token in node.attrs.get("class", "").lower().split() if token}


def _has_class(node: HtmlNode, *classes: str) -> bool:
    tokens = _class_tokens(node)
    return any(cls.lower() in tokens for cls in classes)


def _matches_any(
    node: HtmlNode,
    *,
    tags: set[str] | None = None,
    classes: tuple[str, ...] = (),
) -> bool:
    if tags is not None and node.tag not in tags:
        return False
    if classes and not _has_class(node, *classes):
        return False
    return True


def _find_descendant(
    node: HtmlNode,
    *,
    tags: set[str] | None = None,
    classes: tuple[str, ...] = (),
) -> HtmlNode | None:
    for child in _iter_nodes(node):
        if _matches_any(child, tags=tags, classes=classes):
            return child
    return None


def _find_descendants(
    node: HtmlNode,
    *,
    tags: set[str] | None = None,
    classes: tuple[str, ...] = (),
) -> list[HtmlNode]:
    return [child for child in _iter_nodes(node) if _matches_any(child, tags=tags, classes=classes)]


def _first_non_empty(*values: str | None) -> str:
    for value in values:
        if value:
            collapsed = _collapse_whitespace(value)
            if collapsed:
                return collapsed
    return ""


def _split_skill_text(text: str) -> list[str]:
    parts = [part.strip().lower() for part in re.split(r"[,/|;]", text) if part.strip()]
    if parts:
        return parts
    return [token.lower() for token in _collapse_whitespace(text).split() if token]


def _extract_skills(node: HtmlNode) -> list[str]:
    data_skills = node.attrs.get("data-skills", "")
    if data_skills:
        return _split_skill_text(data_skills)

    skill_nodes = _find_descendants(node, tags={"li"}, classes=("skill", "skills"))
    if not skill_nodes:
        for container in _find_descendants(node, classes=("skills",)):
            nested_items = _find_descendants(container, tags={"li"})
            skill_nodes.extend(nested_items or [container])
    if not skill_nodes:
        skill_nodes = _find_descendants(node, classes=("skill",))

    skills: list[str] = []
    for skill_node in skill_nodes:
        skill_text = _text_content(skill_node)
        if skill_text:
            skills.extend(_split_skill_text(skill_text))
    if skills:
        return skills

    skills_text = _first_non_empty(
        _node_text(_find_descendant(node, classes=("skills",))) or _text_content(node),
        node.attrs.get("data-required-skills"),
    )
    if not skills_text:
        return []
    return _split_skill_text(skills_text)


def _infer_remote_type(*values: str) -> RemoteType:
    text = " ".join(values).lower()
    if "hybrid" in text:
        return "hybrid"
    if "remote" in text:
        return "remote"
    if "onsite" in text or "on-site" in text or "in office" in text:
        return "onsite"
    return "unknown"


def _normalize_location(value: str) -> str:
    return _collapse_whitespace(value).lower()


def _load_fixture(name: str) -> str:
    return (FIXTURE_DIR / name).read_text(encoding="utf-8")


def _job_posting(
    *,
    source_name: str,
    external_job_id: str,
    canonical_url: str,
    company_name: str,
    title: str,
    location_raw: str,
    remote_type: RemoteType,
    description_text: str,
    required_skills: list[str],
) -> JobPosting:
    return JobPosting(
        source_name=source_name,
        external_job_id=external_job_id,
        canonical_url=canonical_url,
        company_name=company_name,
        title=title,
        location_raw=location_raw,
        location_normalized=_normalize_location(location_raw) if location_raw else None,
        remote_type=remote_type,
        description_text=description_text,
        required_skills=required_skills,
    )


def _extract_company_name(document: HtmlNode, fallback: str) -> str:
    header = _find_descendant(document, tags={"h1", "header"}, classes=("company", "brand"))
    if header is not None:
        text = _text_content(header)
        if text:
            return text.replace(" Careers", "").strip()
    meta = _find_descendant(document, tags={"meta"})
    if meta is not None:
        for key in ("content", "data-company", "data-brand"):
            if meta.attrs.get(key):
                return _collapse_whitespace(meta.attrs[key])
    return fallback


def _extract_link(node: HtmlNode) -> str:
    if node.attrs.get("href"):
        return node.attrs["href"]
    link = _find_descendant(node, tags={"a"})
    if link is not None:
        return link.attrs.get("href", "")
    return ""


def _greenhouse_jobs_from_document(document: HtmlNode) -> list[JobPosting]:
    company_name = _extract_company_name(document, "Signal Stack")
    jobs: list[JobPosting] = []
    for node in _iter_nodes(document):
        if "data-job-id" not in node.attrs:
            continue

        title = _first_non_empty(
            node.attrs.get("data-job-title"),
            node.attrs.get("aria-label"),
            node.attrs.get("title"),
            _node_text(_find_descendant(node, tags={"h1", "h2", "h3", "a"}, classes=("title",))),
            _node_text(_find_descendant(node, tags={"h1", "h2", "h3", "a"})) or _text_content(node),
        )
        location_raw = _first_non_empty(
            node.attrs.get("data-location"),
            _node_text(_find_descendant(node, classes=("location",))),
            _node_text(_find_descendant(node, tags={"span", "p"})) or _text_content(node),
        )
        description_text = _first_non_empty(
            node.attrs.get("data-description"),
            _node_text(_find_descendant(node, classes=("description", "summary", "details")))
            or _text_content(node),
        )
        canonical_url = _first_non_empty(node.attrs.get("data-url"), _extract_link(node))
        remote_type = _infer_remote_type(
            node.attrs.get("data-remote", ""),
            location_raw,
            description_text,
        )
        required_skills = _extract_skills(node)

        if not title or not canonical_url:
            continue

        jobs.append(
            _job_posting(
                source_name="greenhouse",
                external_job_id=node.attrs["data-job-id"],
                canonical_url=canonical_url,
                company_name=node.attrs.get("data-company", company_name),
                title=title,
                location_raw=location_raw or "Unknown",
                remote_type=remote_type,
                description_text=description_text,
                required_skills=required_skills,
            )
        )
    return jobs


def parse_greenhouse_jobs(html: str) -> list[JobPosting]:
    return _greenhouse_jobs_from_document(_parse_html(html))


def load_greenhouse_jobs() -> list[JobPosting]:
    return parse_greenhouse_jobs(_load_fixture("greenhouse.html"))


def _lever_jobs_from_document(document: HtmlNode) -> list[JobPosting]:
    company_name = _extract_company_name(document, "Signal Stack")
    jobs: list[JobPosting] = []
    for node in _iter_nodes(document):
        job_id = node.attrs.get("data-posting-id") or node.attrs.get("data-job-id")
        if not job_id:
            continue

        title = _first_non_empty(
            node.attrs.get("data-title"),
            node.attrs.get("aria-label"),
            _node_text(_find_descendant(node, tags={"h1", "h2", "h3", "a"}, classes=("title",))),
            _node_text(_find_descendant(node, tags={"a"})) or _text_content(node),
        )
        location_raw = _first_non_empty(
            node.attrs.get("data-location"),
            _node_text(_find_descendant(node, classes=("location",))),
        )
        description_text = _first_non_empty(
            node.attrs.get("data-description"),
            _node_text(_find_descendant(node, classes=("description", "summary", "snippet")))
            or _text_content(node),
        )
        canonical_url = _first_non_empty(node.attrs.get("data-url"), _extract_link(node))
        remote_type = _infer_remote_type(
            node.attrs.get("data-remote", ""),
            location_raw,
            description_text,
        )
        required_skills = _extract_skills(node)

        if not title or not canonical_url:
            continue

        jobs.append(
            _job_posting(
                source_name="lever",
                external_job_id=job_id,
                canonical_url=canonical_url,
                company_name=node.attrs.get("data-company", company_name),
                title=title,
                location_raw=location_raw or "Unknown",
                remote_type=remote_type,
                description_text=description_text,
                required_skills=required_skills,
            )
        )
    return jobs


def parse_lever_jobs(html: str) -> list[JobPosting]:
    return _lever_jobs_from_document(_parse_html(html))


def load_lever_jobs() -> list[JobPosting]:
    return parse_lever_jobs(_load_fixture("lever.html"))


def _company_careers_jobs_from_document(document: HtmlNode) -> list[JobPosting]:
    jobs: list[JobPosting] = []
    for node in _iter_nodes(document):
        job_id = node.attrs.get("data-job-id") or node.attrs.get("data-posting-id")
        if not job_id:
            continue

        title = _first_non_empty(
            node.attrs.get("data-title"),
            _node_text(_find_descendant(node, tags={"h1", "h2", "h3", "a"})),
        )
        canonical_url = _first_non_empty(node.attrs.get("data-url"), _extract_link(node))
        description_text = _first_non_empty(
            node.attrs.get("data-description"),
            _node_text(_find_descendant(node, classes=("description", "summary")))
            or _text_content(node),
        )
        location_raw = _first_non_empty(
            node.attrs.get("data-location"),
            _node_text(_find_descendant(node, classes=("location",))),
        )
        if not title or not canonical_url:
            continue

        jobs.append(
            _job_posting(
                source_name="company-careers",
                external_job_id=job_id,
                canonical_url=canonical_url,
                company_name=node.attrs.get("data-company", "Signal Stack"),
                title=title,
                location_raw=location_raw or "Unknown",
                remote_type=_infer_remote_type(
                    node.attrs.get("data-remote", ""),
                    location_raw,
                    description_text,
                ),
                description_text=description_text,
                required_skills=_extract_skills(node),
            )
        )
    return jobs


def parse_company_careers_jobs(html: str) -> list[JobPosting]:
    return _company_careers_jobs_from_document(_parse_html(html))


def load_company_careers_jobs() -> list[JobPosting]:
    return parse_company_careers_jobs(_load_fixture("company_careers.html"))


def load_mock_site_jobs(source_name: str) -> list[JobPosting]:
    loaders = {
        "greenhouse": load_greenhouse_jobs,
        "lever": load_lever_jobs,
        "company-careers": load_company_careers_jobs,
    }
    try:
        return loaders[source_name]()
    except KeyError as exc:
        msg = f"Unsupported mock site '{source_name}'."
        raise ValueError(msg) from exc
