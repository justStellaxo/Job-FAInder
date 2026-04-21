from __future__ import annotations

from difflib import SequenceMatcher

from jobfinder_core.models import DedupeResult, DuplicateGroup, JobPosting


def _normalize(value: str) -> str:
    return " ".join(value.lower().split())


def _location_key(posting: JobPosting) -> str:
    return _normalize(posting.location_normalized or posting.location_raw)


def _similarity(left: str, right: str) -> float:
    return SequenceMatcher(a=_normalize(left), b=_normalize(right)).ratio()


def deduplicate_postings(postings: list[JobPosting]) -> DedupeResult:
    unique_postings: list[JobPosting] = []
    duplicate_groups: list[DuplicateGroup] = []

    exact_index: dict[tuple[str, str], JobPosting] = {}
    fuzzy_index: dict[tuple[str, str, str], JobPosting] = {}

    for posting in postings:
        exact_key = (_normalize(posting.source_name), _normalize(posting.external_job_id))
        existing_exact = exact_index.get(exact_key)
        if existing_exact is not None:
            duplicate_groups.append(
                DuplicateGroup(
                    canonical_job_id=existing_exact.external_job_id,
                    duplicate_job_ids=[posting.external_job_id],
                )
            )
            continue

        fuzzy_key = (
            _normalize(posting.company_name),
            _normalize(posting.title),
            _location_key(posting),
        )
        existing_fuzzy = fuzzy_index.get(fuzzy_key)
        if existing_fuzzy is not None:
            similarity = _similarity(existing_fuzzy.description_text, posting.description_text)
            if similarity >= 0.80:
                duplicate_groups.append(
                    DuplicateGroup(
                        canonical_job_id=existing_fuzzy.external_job_id,
                        duplicate_job_ids=[posting.external_job_id],
                    )
                )
                continue

        exact_index[exact_key] = posting
        fuzzy_index[fuzzy_key] = posting
        unique_postings.append(posting)

    return DedupeResult(unique_postings=unique_postings, duplicate_groups=duplicate_groups)
