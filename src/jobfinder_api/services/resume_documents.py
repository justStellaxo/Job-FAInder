from __future__ import annotations

import io
import shutil
import subprocess
import tempfile
from dataclasses import dataclass
from pathlib import Path

from docx import Document
from docx.table import Table
from docx.text.paragraph import Paragraph
from pypdf import PdfReader

from jobfinder_api.config import settings

TEXT_CONTENT_TYPES = {"text/plain", "text/markdown", "text/x-markdown"}
PDF_CONTENT_TYPES = {"application/pdf"}
DOCX_CONTENT_TYPES = {
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
}


@dataclass(frozen=True)
class ExtractedResumeText:
    raw_text: str
    parser_name: str
    page_count: int | None = None
    warning: str | None = None


def extract_resume_text(
    content: bytes,
    *,
    content_type: str,
    filename: str,
) -> ExtractedResumeText:
    suffix = Path(filename).suffix.lower()
    normalized_content_type = content_type.lower().split(";")[0].strip()

    if normalized_content_type in TEXT_CONTENT_TYPES or suffix in {".txt", ".md", ".text"}:
        return extract_text_from_plaintext(content)
    if normalized_content_type in PDF_CONTENT_TYPES or suffix == ".pdf":
        return extract_text_from_pdf(content)
    if normalized_content_type in DOCX_CONTENT_TYPES or suffix == ".docx":
        return extract_text_from_docx(content)

    msg = "Unsupported resume file type. Upload TXT, Markdown, DOCX, or text-based PDF."
    raise ValueError(msg)


def extract_text_from_plaintext(content: bytes) -> ExtractedResumeText:
    text = content.decode("utf-8", errors="replace")
    return _validated_text(text, parser_name="plain_text")


def extract_text_from_docx(content: bytes) -> ExtractedResumeText:
    blocks: list[str] = []
    try:
        document = Document(io.BytesIO(content))
        for item in document.iter_inner_content():
            if isinstance(item, Paragraph):
                text = item.text.strip()
                if text:
                    blocks.append(text)
            elif isinstance(item, Table):
                for row in item.rows:
                    cells = [" ".join(cell.text.split()) for cell in row.cells]
                    text = " | ".join(cell for cell in cells if cell)
                    if text:
                        blocks.append(text)
    except Exception as exc:
        msg = "DOCX could not be parsed. Upload a valid DOCX resume."
        raise ValueError(msg) from exc
    return _validated_text("\n".join(blocks), parser_name="python-docx")


def extract_text_from_pdf(content: bytes) -> ExtractedResumeText:
    try:
        reader = PdfReader(io.BytesIO(content), strict=False)
    except Exception as exc:
        msg = "PDF could not be parsed. Upload a valid text-based PDF."
        raise ValueError(msg) from exc

    if reader.is_encrypted:
        try:
            reader.decrypt("")
        except Exception as exc:
            msg = "Encrypted PDFs are not supported."
            raise ValueError(msg) from exc

    pages: list[str] = []
    try:
        for index, page in enumerate(reader.pages, start=1):
            text = page.extract_text(extraction_mode="layout") or page.extract_text() or ""
            text = text.strip()
            if text:
                pages.append(f"Page {index}\n{text}")
    except Exception as exc:
        msg = "PDF text could not be extracted. Upload a valid text-based PDF."
        raise ValueError(msg) from exc

    if not pages:
        if settings.resume_ocr_enabled:
            return extract_text_from_pdf_ocr(content, page_count=len(reader.pages))
        msg = (
            "PDF contains no extractable text. Enable JOBFINDER_RESUME_OCR_ENABLED=true "
            "and install pdftoppm plus tesseract to parse scanned PDFs."
        )
        raise ValueError(msg)

    return _validated_text(
        "\n\n".join(pages),
        parser_name="pypdf",
        page_count=len(reader.pages),
    )


def extract_text_from_pdf_ocr(content: bytes, *, page_count: int) -> ExtractedResumeText:
    if shutil.which("pdftoppm") is None or shutil.which("tesseract") is None:
        msg = "PDF OCR requires pdftoppm and tesseract on PATH."
        raise ValueError(msg)

    max_pages = max(1, settings.resume_ocr_max_pages)
    with tempfile.TemporaryDirectory(prefix="jobfinder-ocr-") as tmp:
        tmp_path = Path(tmp)
        pdf_path = tmp_path / "resume.pdf"
        image_prefix = tmp_path / "page"
        pdf_path.write_bytes(content)
        try:
            subprocess.run(
                [
                    "pdftoppm",
                    "-png",
                    "-r",
                    "200",
                    "-f",
                    "1",
                    "-l",
                    str(min(page_count, max_pages)),
                    str(pdf_path),
                    str(image_prefix),
                ],
                check=True,
                capture_output=True,
                text=True,
                timeout=60,
            )
        except (subprocess.SubprocessError, OSError) as exc:
            msg = "PDF OCR image conversion failed."
            raise ValueError(msg) from exc

        ocr_pages: list[str] = []
        for index, image_path in enumerate(sorted(tmp_path.glob("page-*.png")), start=1):
            try:
                completed = subprocess.run(
                    ["tesseract", str(image_path), "stdout", "--psm", "6"],
                    check=True,
                    capture_output=True,
                    text=True,
                    timeout=60,
                )
            except (subprocess.SubprocessError, OSError) as exc:
                msg = "PDF OCR text extraction failed."
                raise ValueError(msg) from exc
            text = completed.stdout.strip()
            if text:
                ocr_pages.append(f"Page {index}\n{text}")

    if not ocr_pages:
        msg = "PDF OCR extracted no readable text."
        raise ValueError(msg)

    return _validated_text(
        "\n\n".join(ocr_pages),
        parser_name="ocr:tesseract",
        page_count=page_count,
    )


def _validated_text(
    text: str,
    *,
    parser_name: str,
    page_count: int | None = None,
) -> ExtractedResumeText:
    normalized = _normalize_text(text)
    if not normalized:
        msg = "Resume parser extracted no readable text."
        raise ValueError(msg)
    warning = None
    if len(normalized) < 80:
        warning = "Extracted resume text is very short; parsing quality may be limited."
    return ExtractedResumeText(
        raw_text=normalized,
        parser_name=parser_name,
        page_count=page_count,
        warning=warning,
    )


def _normalize_text(text: str) -> str:
    normalized_newlines = text.replace("\r\n", "\n").replace("\r", "\n")
    lines = [" ".join(line.split()) for line in normalized_newlines.split("\n")]
    compact_lines: list[str] = []
    previous_blank = False
    for line in lines:
        is_blank = not line
        if is_blank and previous_blank:
            continue
        compact_lines.append(line)
        previous_blank = is_blank
    return "\n".join(compact_lines).strip()
