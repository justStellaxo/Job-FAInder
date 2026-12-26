//! Text as A4 pages in Helvetica, one of the fonts every PDF reader has to provide.

use crate::cv::{self, Style};
use anyhow::{Result, ensure};
use lopdf::{
    Document, Object, Stream,
    content::{Content, Operation},
    dictionary,
};

const PAGE: (f32, f32) = (595.28, 841.89);
const LEFT: f32 = 70.9;
const RIGHT: f32 = 56.7;
const TOP: f32 = 56.7;
const BOTTOM: f32 = 62.;
const BODY: f32 = 10.5;
const TAB: f32 = 36.;
const INDENT: f32 = 13.;

/// Advance widths of Helvetica and Helvetica-Bold for the WinAnsi codes 32 to 255.
#[rustfmt::skip]
const WIDTHS: [[u16; 224]; 2] = [
    [
        278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556,
        556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
        667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556,
        556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584, 0,
        556, 0, 222, 556, 333, 1000, 556, 556, 333, 1000, 667, 333, 1000, 0, 611, 0, 0, 222, 222, 333, 333, 350, 556, 1000,
        333, 1000, 500, 333, 944, 0, 500, 667, 278, 333, 556, 556, 556, 556, 260, 556, 333, 737, 370, 556, 584, 333, 737, 333,
        400, 584, 333, 333, 333, 556, 537, 278, 333, 333, 365, 556, 834, 834, 834, 611, 667, 667, 667, 667, 667, 667, 1000, 722,
        667, 667, 667, 667, 278, 278, 278, 278, 722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611,
        556, 556, 556, 556, 556, 556, 889, 500, 556, 556, 556, 556, 278, 278, 278, 278, 556, 556, 556, 556, 556, 556, 556, 584,
        611, 556, 556, 556, 556, 500, 556, 500,
    ],
    [
        278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556,
        556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778,
        667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611,
        611, 278, 278, 556, 278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584, 0,
        556, 0, 278, 556, 500, 1000, 556, 556, 333, 1000, 667, 333, 1000, 0, 611, 0, 0, 278, 278, 500, 500, 350, 556, 1000,
        333, 1000, 556, 333, 944, 0, 500, 667, 278, 333, 556, 556, 556, 556, 280, 556, 333, 737, 370, 556, 584, 333, 737, 333,
        400, 584, 333, 333, 333, 611, 556, 278, 333, 333, 365, 556, 834, 834, 834, 611, 722, 722, 722, 722, 722, 722, 1000, 722,
        667, 667, 667, 667, 278, 278, 278, 278, 722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611,
        556, 556, 556, 556, 556, 556, 889, 556, 556, 556, 556, 556, 278, 278, 278, 278, 611, 611, 611, 611, 611, 611, 611, 584,
        611, 611, 611, 611, 611, 556, 611, 556,
    ],
];

fn encode(c: char) -> Option<u8> {
    let c = match c {
        // The non-breaking hyphen looks the same.
        '\u{2010}' | '\u{2011}' => '-',
        c => c,
    };
    (0x20..=0xFF)
        .find(|b| cv::windows_1252(*b) == c)
        .filter(|b| WIDTHS[0][usize::from(b - 32)] > 0)
}

/// Characters the built-in font cannot show, each once.
pub fn unsupported(text: &str) -> Vec<char> {
    let mut out = Vec::new();
    // Bullets of any shape are drawn as "•" and are not part of the blocks.
    for block in cv::blocks(&cv::normalize(text)) {
        for c in block.text.chars() {
            if c != '\t' && encode(c).is_none() && !out.contains(&c) {
                out.push(c);
            }
        }
    }
    out
}

type Glyph = (u8, bool);
/// Position in the line, bold, encoded text.
type Segment = (f32, bool, Vec<u8>);

fn advance(x: f32, (code, bold): Glyph, size: f32) -> f32 {
    if code == b'\t' {
        ((x / TAB).floor() + 1.) * TAB
    } else {
        x + f32::from(WIDTHS[usize::from(bold)][usize::from(code - 32)]) * size / 1000.
    }
}

fn segments(line: &[Glyph], size: f32) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::new();
    let mut x = 0.;
    let mut open = false;
    for &(code, bold) in line {
        if code == b'\t' {
            open = false;
        } else if let Some((.., text)) = out.last_mut().filter(|s| open && s.1 == bold) {
            text.push(code);
        } else {
            out.push((x, bold, vec![code]));
            open = true;
        }
        x = advance(x, (code, bold), size);
    }
    out
}

fn wrap(text: &str, size: f32, bold: bool, width: f32) -> Vec<Vec<Segment>> {
    let glyphs: Vec<Glyph> = cv::runs(text)
        .into_iter()
        .flat_map(|(part, strong)| {
            part.chars()
                .filter_map(|c| if c == '\t' { Some(b'\t') } else { encode(c) })
                .map(move |code| (code, strong || bold))
        })
        .collect();
    let blank = |i: usize| matches!(glyphs.get(i), Some((b' ' | b'\t', _)));
    let mut lines = Vec::new();
    let mut start = 0;
    while start < glyphs.len() {
        let (mut x, mut end, mut stop) = (0., start, None);
        while end < glyphs.len() {
            let next = advance(x, glyphs[end], size);
            if blank(end) {
                stop = Some(end);
            } else if next > width && end > start {
                break;
            }
            x = next;
            end += 1;
        }
        let cut = match stop {
            Some(stop) if end < glyphs.len() && stop > start => stop,
            _ => end,
        };
        lines.push(segments(&glyphs[start..cut], size));
        start = cut;
        while blank(start) {
            start += 1;
        }
    }
    lines
}

type Page = Vec<Operation>;

fn show(page: &mut Page, (x, y): (f32, f32), size: f32, bold: bool, text: Vec<u8>) {
    let font = if bold { "F2" } else { "F1" };
    for (operator, operands) in [
        ("BT", vec![]),
        ("Tf", vec![font.into(), size.into()]),
        ("Td", vec![x.into(), y.into()]),
        ("Tj", vec![Object::string_literal(text)]),
        ("ET", vec![]),
    ] {
        page.push(Operation::new(operator, operands));
    }
}

/// A4 document from plain text with the headings, lists and `**bold**` parts of the Word export.
/// Fails instead of replacing characters the font does not have, see `unsupported`.
pub fn pdf(title: &str, text: &str) -> Result<Vec<u8>> {
    let missing = unsupported(text);
    ensure!(
        missing.is_empty(),
        "Diese Zeichen kann das PDF nicht darstellen: {}. Bitte ersetzen oder Word verwenden.",
        list(&missing)
    );
    let blocks = cv::blocks(&cv::normalize(text));
    ensure!(!blocks.is_empty(), "Der Text ist leer.");
    let start = PAGE.1 - TOP;
    let mut done: Vec<Page> = Vec::new();
    let mut page = Page::new();
    let mut y = start;
    for block in &blocks {
        let (size, before, after) = match block.style {
            Style::Heading(1) => (14., 12., 3.),
            Style::Heading(2) => (12.5, 9., 2.),
            Style::Heading(_) => (11., 6., 1.),
            _ => (BODY, if block.gap { 8. } else { 0. }, 1.5),
        };
        let heading = matches!(block.style, Style::Heading(_));
        let bullet = block.style == Style::Bullet;
        let indent = if bullet { INDENT } else { 0. };
        let lines = wrap(&block.text, size, heading, PAGE.0 - LEFT - RIGHT - indent);
        // Below 1.5 the text can be read back line by line.
        let leading = size * 1.35;
        if y < start {
            y -= before;
        }
        // A heading is never the last line of a page.
        let mut needed = if heading {
            lines.len() as f32 * leading + 3. * BODY * 1.35
        } else {
            leading
        };
        for (index, line) in lines.into_iter().enumerate() {
            if y - needed < BOTTOM && y < start {
                done.push(std::mem::take(&mut page));
                y = start;
            }
            needed = leading;
            y -= leading;
            if bullet && index == 0 {
                show(&mut page, (LEFT, y), size, false, vec![0x95]);
            }
            for (x, bold, text) in line {
                show(&mut page, (LEFT + indent + x, y), size, bold, text);
            }
        }
        y -= after;
    }
    done.push(page);
    save(title, done)
}

pub fn list(chars: &[char]) -> String {
    chars
        .iter()
        .map(|c| format!("„{c}“"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn save(title: &str, pages: Vec<Page>) -> Result<Vec<u8>> {
    let count = pages.len();
    let mut doc = Document::with_version("1.7");
    let tree = doc.new_object_id();
    let font = |name: &str| {
        dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => name, "Encoding" => "WinAnsiEncoding",
        }
    };
    let resources = doc.add_object(dictionary! {
        "Font" => dictionary! { "F1" => font("Helvetica"), "F2" => font("Helvetica-Bold") },
    });
    let mut kids: Vec<Object> = Vec::new();
    for (index, mut page) in pages.into_iter().enumerate() {
        if count > 1 {
            let label = format!("Seite {} von {count}", index + 1);
            let glyphs: Vec<Glyph> = label.bytes().map(|b| (b, false)).collect();
            let width = glyphs.iter().fold(0., |x, g| advance(x, *g, 8.5));
            let at = ((PAGE.0 - width) / 2., 32.);
            show(&mut page, at, 8.5, false, label.into_bytes());
        }
        let content = Content { operations: page }.encode()?;
        let content = doc.add_object(Stream::new(dictionary! {}, content));
        kids.push(
            doc.add_object(dictionary! {
                "Type" => "Page", "Parent" => tree, "Contents" => content, "Resources" => resources,
                "MediaBox" => vec![0.into(), 0.into(), PAGE.0.into(), PAGE.1.into()],
            })
            .into(),
        );
    }
    doc.set_object(
        tree,
        dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count as i64 },
    );
    super::bundle::finish(doc, tree, title)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn width(line: &[Segment], size: f32) -> f32 {
        let (x, bold, text) = line.last().unwrap();
        text.iter().fold(*x, |x, c| advance(x, (*c, *bold), size))
    }

    #[test]
    fn lines_fit_and_keep_every_word() {
        let text = format!("Ein **fettes Wort** und {} Ende", "x".repeat(300));
        let lines = wrap(&text, BODY, false, 200.);
        assert!(lines.len() > 6);
        assert!(lines.iter().all(|l| width(l, BODY) <= 200.));
        let all: Vec<u8> = lines.iter().flatten().flat_map(|s| s.2.clone()).collect();
        let expected = text.replace("**", "");
        assert_eq!(
            String::from_utf8(all).unwrap().replace(' ', ""),
            expected.replace(' ', "")
        );
        assert!(lines[0].iter().any(|s| s.1 && s.2 == b"fettes Wort"));
        let columns = wrap("2020\tFirma", BODY, false, 200.);
        assert_eq!(columns[0][1].0, TAB);
        assert!(wrap("", BODY, false, 200.).is_empty());
    }

    #[test]
    fn long_texts_get_page_numbers() {
        let text = "Berufserfahrung\n- Ein Punkt der Liste\n\n".repeat(60);
        let bytes = pdf("Lebenslauf", &text).unwrap();
        let pages = pdf_extract::extract_text_from_mem_by_pages(&bytes).unwrap();
        assert!(pages.len() > 2);
        for (i, page) in pages.iter().enumerate() {
            assert!(page.contains(&format!("Seite {} von {}", i + 1, pages.len())));
            // A heading never stands alone at the end of a page.
            let lines: Vec<_> = page.lines().filter(|l| !l.trim().is_empty()).collect();
            assert!(lines[lines.len() - 2].contains("Liste"), "{page}");
        }
        let short = pdf("a", "Kurz").unwrap();
        let text = pdf_extract::extract_text_from_mem(&short).unwrap();
        assert_eq!(text.trim(), "Kurz");
    }

    #[test]
    fn unknown_characters_are_named() {
        assert!(unsupported("Größe\t€ „a“ – • Straße\u{2011}Weg\u{ad} a\u{308}\n").is_empty());
        assert_eq!(unsupported("Łódź → Ł"), ['Ł', 'ź', '→']);
        assert!(pdf("a", "→").unwrap_err().to_string().contains("„→“"));
        assert!(pdf("a", " \n").is_err());
    }
}
