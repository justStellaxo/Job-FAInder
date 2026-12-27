"""Offline fixtures and independent checks for documents::tests::external_documents."""

import sys
from email import policy
from email.message import EmailMessage
from email.parser import BytesParser
from pathlib import Path

import pymupdf as pdf


def prepare(folder: Path) -> None:
    with pdf.open() as certificate, pdf.open() as source:
        page = certificate.new_page()
        page.draw_rect((42, 42, 553, 800), color=(0.1, 0.3, 0.5), width=2)
        page.insert_text((75, 120), "Musterzeugnis", fontsize=24, fontname="hebo")
        page.insert_text((75, 185), "Lea Müller hat die Prüfung in Messtechnik bestanden.", fontsize=14)

        # A scan-like image page in landscape orientation.
        sample = source.new_page(width=842, height=595)
        sample.draw_circle((110, 125), 41, color=(0.2, 0.3, 0.7), width=3)
        sample.insert_text((91, 131), "TEST", fontsize=14)
        sample.insert_text((180, 130), "Praktische Prüfung: bestanden", fontsize=21)
        page = certificate.new_page(width=842, height=595)
        page.insert_image(page.rect, pixmap=sample.get_pixmap())
        certificate.save(folder / "Zeugnis.pdf", deflate=True, use_objstms=1)

    alert = EmailMessage(policy=policy.SMTP)
    alert["From"] = "Stellenbörse <info@jobs.example.org>"
    alert["To"] = "lea@example.org"
    alert["Date"] = "Sat, 26 Dec 2026 10:30:00 +0100"
    alert.set_content("Stellenangebote im HTML-Teil")
    alert.add_alternative(
        '<a href="https://example.org/#/job/101">Prüftechnik in Köln</a>'
        '<a href="https://example.org/#/job/102">Qualitätssicherung</a>'
        '<a href="https://example.org/stop">Jobalarm abbestellen</a>',
        subtype="html",
        cte="quoted-printable",
    )
    alert.add_attachment(
        '<a href="https://example.org/angebot">Werbung</a>',
        subtype="html",
        filename="Werbung.html",
    )
    (folder / "Jobalarm.eml").write_bytes(alert.as_bytes())


def verify(folder: Path) -> None:
    name = "Bewerbung_Mueller.pdf"
    with pdf.open(folder / name) as bundle:
        assert len(bundle) == 4 and not bundle.is_repaired
        position = 0
        for part in ["Anschreiben.pdf", "Lebenslauf.pdf", "Zeugnis.pdf"]:
            with pdf.open(folder / part) as original:
                for page in original:
                    expected = page.get_pixmap(dpi=96)
                    actual = bundle[position].get_pixmap(dpi=96)
                    assert actual.irect == expected.irect, (part, position)
                    assert actual.samples == expected.samples, (part, position)
                    actual.save(folder / f"Seite-{position + 1}.png")
                    position += 1
        assert position == len(bundle)
        assert "Łukasz Şahin, Олена" in bundle[1].get_text().splitlines()
        assert all(glyph != 0 for span in bundle[1].get_texttrace() for _, glyph, *_ in span["chars"])
        assert "Prüfung" in bundle[2].get_text()
        assert bundle[3].get_images()

    draft = BytesParser(policy=policy.default).parsebytes((folder / "Bewerbung.eml").read_bytes())
    assert draft["X-Unsent"] == "1"
    assert draft["To"] == "team@example.org"
    assert draft["Subject"] == "Bewerbung für die Prüftechnik in Köln und Düsseldorf – Lea Müller"
    body = draft.get_body().get_content().splitlines()
    assert body == ["Guten Tag,", "", "anbei meine Unterlagen.", "", "Viele Grüße", "Lea Müller"]
    attachment, = draft.iter_attachments()
    assert attachment.get_filename() == name
    assert attachment.get_content_type() == "application/pdf"
    assert attachment.get_payload(decode=True) == (folder / name).read_bytes()
    assert all(not part.defects for part in draft.walk())


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run without -O so assertions are enabled")
    {"prepare": prepare, "verify": verify}[sys.argv[1]](Path(sys.argv[2]))
