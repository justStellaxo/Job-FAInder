from __future__ import annotations

from jobfinder_core.external_search import build_external_search_links


def test_build_external_search_links_uses_profile_query_and_location() -> None:
    links = build_external_search_links(
        target_titles=["Python Backend Developer"],
        preferred_locations=["Berlin, Germany"],
        remote_preferences=["remote", "hybrid"],
    )

    by_provider = {link.provider_id: link for link in links}
    assert {
        "linkedin",
        "indeed",
        "stepstone",
        "xing",
        "ba",
        "eures",
        "jobsch",
    } <= by_provider.keys()
    assert len(links) == len(by_provider) >= 28
    assert all(link.url.startswith("https://") for link in links)
    assert "was=Python+Backend+Developer&wo=Berlin" in by_provider["ba"].url
    assert "keywords=Python+Backend+Developer" in by_provider["linkedin"].url
    assert "location=Berlin%2C+Germany" in by_provider["linkedin"].url
    assert "f_WT=2" in by_provider["linkedin"].url
    assert "q=Python+Backend+Developer" in by_provider["indeed"].url
    assert "keywords=Python+Backend+Developer" in by_provider["stepstone"].url
    assert "keywords=Python+Backend+Developer" in by_provider["xing"].url


def test_build_external_search_links_falls_back_to_remote_location() -> None:
    links = build_external_search_links(
        target_titles=[],
        preferred_locations=[],
        remote_preferences=["remote"],
    )

    by_provider = {link.provider_id: link for link in links}
    assert "keywords=software+engineer" in by_provider["linkedin"].url
    assert "l=Remote" in by_provider["indeed"].url
