from __future__ import annotations

from io import BytesIO

import pytest
from docx import Document

from jobfinder_api.config import settings
from jobfinder_api.services.resume_documents import extract_resume_text


def _docx_bytes() -> bytes:
    buffer = BytesIO()
    document = Document()
    document.add_paragraph("Senior Backend Engineer")
    document.add_paragraph("Built Python APIs with FastAPI in Berlin.")
    table = document.add_table(rows=1, cols=2)
    table.cell(0, 0).text = "Skills"
    table.cell(0, 1).text = "PostgreSQL Docker"
    document.save(buffer)
    return buffer.getvalue()


def _pdf_bytes(text: str) -> bytes:
    stream = f"BT /F1 12 Tf 72 720 Td ({text}) Tj ET".encode()
    return (
        b"%PDF-1.4\n"
        b"1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n"
        b"2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n"
        b"3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
        b"/Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >> endobj\n"
        b"4 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj\n"
        + f"5 0 obj << /Length {len(stream)} >> stream\n".encode()
        + stream
        + b"\nendstream endobj\n"
        b"xref\n0 6\n0000000000 65535 f \n"
        b"trailer << /Root 1 0 R /Size 6 >>\nstartxref\n0\n%%EOF\n"
    )


def test_extract_plaintext_resume() -> None:
    result = extract_resume_text(
        b"Senior Backend Engineer\nPython FastAPI",
        content_type="text/plain",
        filename="resume.txt",
    )

    assert result.parser_name == "plain_text"
    assert "Python FastAPI" in result.raw_text


def test_extract_docx_resume_paragraphs_and_tables() -> None:
    result = extract_resume_text(
        _docx_bytes(),
        content_type="application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        filename="resume.docx",
    )

    assert result.parser_name == "python-docx"
    assert "Senior Backend Engineer" in result.raw_text
    assert "Skills | PostgreSQL Docker" in result.raw_text


def test_extract_text_pdf_resume() -> None:
    result = extract_resume_text(
        _pdf_bytes("Senior Backend Engineer Python FastAPI Berlin"),
        content_type="application/pdf",
        filename="resume.pdf",
    )

    assert result.parser_name == "pypdf"
    assert result.page_count == 1
    assert "Python FastAPI Berlin" in result.raw_text


def test_malformed_docx_returns_clear_error() -> None:
    with pytest.raises(ValueError, match="DOCX could not be parsed"):
        extract_resume_text(
            b"not a valid docx package",
            content_type="application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            filename="broken.docx",
        )


def test_malformed_pdf_returns_clear_error() -> None:
    with pytest.raises(ValueError, match="PDF could not be parsed"):
        extract_resume_text(
            b"%PDF-1.4\nnot a valid pdf",
            content_type="application/pdf",
            filename="broken.pdf",
        )


def test_empty_pdf_returns_clear_error() -> None:
    with pytest.raises(ValueError, match="no extractable text"):
        extract_resume_text(
            _pdf_bytes(""),
            content_type="application/pdf",
            filename="empty.pdf",
        )


def test_empty_pdf_can_attempt_configured_ocr(monkeypatch) -> None:
    monkeypatch.setattr(settings, "resume_ocr_enabled", True)
    monkeypatch.setattr("jobfinder_api.services.resume_documents.shutil.which", lambda _name: None)

    with pytest.raises(ValueError, match="OCR requires"):
        extract_resume_text(
            _pdf_bytes(""),
            content_type="application/pdf",
            filename="empty.pdf",
        )


def test_unsupported_resume_type_is_rejected() -> None:
    with pytest.raises(ValueError, match="Unsupported resume file type"):
        extract_resume_text(
            b"not a resume",
            content_type="application/rtf",
            filename="resume.rtf",
        )
