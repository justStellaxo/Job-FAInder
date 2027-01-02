//! Text on A4 pages with an embedded font and searchable Unicode text.

mod font;

use crate::cv::{self, Style};
use anyhow::{Result, ensure};
use font::Fonts;
use lopdf::{
    Document, Object, Stream,
    content::{Content, Operation},
    dictionary,
};

use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;

const PAGE: (f32, f32) = (595.28, 841.89);
const LEFT: f32 = 70.9;
const RIGHT: f32 = 56.7;
const TOP: f32 = 56.7;
const BOTTOM: f32 = 62.;
const BODY: f32 = 10.5;
const TAB: f32 = 36.;
const INDENT: f32 = 13.;

fn paragraphs(text: &str) -> Vec<cv::Block> {
    cv::blocks(&cv::normalize(text).nfc().collect::<String>())
}

/// Characters the PDF font cannot show, each once.
pub fn unsupported(text: &str) -> Vec<char> {
    missing_characters(&paragraphs(text))
}

fn missing_characters(blocks: &[cv::Block]) -> Vec<char> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    // Bullets of any shape are drawn as "•" and are not part of the blocks.
    for block in blocks {
        let heading = matches!(block.style, Style::Heading(_));
        for (text, strong) in block.runs() {
            for c in text.chars() {
                if c != '\t' && !font::supports(c, heading || strong) && seen.insert(c) {
                    out.push(c);
                }
            }
        }
    }
    out
}

type Glyph = (char, bool);
/// Position in the line, bold, text.
type Segment = (f32, bool, String);

fn advance(x: f32, (c, bold): Glyph, size: f32) -> f32 {
    if c == '\t' {
        ((x / TAB).floor() + 1.) * TAB
    } else {
        x + font::width(c, bold) * size / 1000.
    }
}

fn segments(line: &[Glyph], size: f32) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::new();
    let mut x = 0.;
    let mut open = false;
    for &(code, bold) in line {
        if code == '\t' {
            open = false;
        } else if let Some((.., text)) = out.last_mut().filter(|s| open && s.1 == bold) {
            text.push(code);
        } else {
            out.push((x, bold, code.to_string()));
            open = true;
        }
        x = advance(x, (code, bold), size);
    }
    out
}

#[cfg(test)]
fn wrap(text: &str, size: f32, bold: bool, width: f32) -> Vec<Vec<Segment>> {
    wrap_runs(cv::runs(text), size, bold, width)
}

fn wrap_runs(runs: Vec<(&str, bool)>, size: f32, bold: bool, width: f32) -> Vec<Vec<Segment>> {
    let glyphs: Vec<Glyph> = runs
        .into_iter()
        .flat_map(|(part, strong)| part.chars().map(move |c| (c, strong || bold)))
        .collect();
    let blank = |i: usize| matches!(glyphs.get(i), Some((' ' | '\t', _)));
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

fn show(page: &mut Page, (x, y): (f32, f32), size: f32, bold: bool, text: Object) {
    let font = if bold { "F2" } else { "F1" };
    for (operator, operands) in [
        ("BT", vec![]),
        ("Tf", vec![font.into(), size.into()]),
        ("Td", vec![x.into(), y.into()]),
        ("Tj", vec![text]),
        ("ET", vec![]),
    ] {
        page.push(Operation::new(operator, operands));
    }
}

struct Paragraph {
    size: f32,
    before: f32,
    after: f32,
    indent: f32,
    heading: bool,
    lines: Vec<Vec<Segment>>,
}

impl Paragraph {
    fn new(block: &cv::Block) -> Self {
        let (size, before, after) = match block.style {
            Style::Heading(1) => (14., 12., 3.),
            Style::Heading(2) => (12.5, 9., 2.),
            Style::Heading(_) => (11., 6., 1.),
            _ => (BODY, if block.gap { 8. } else { 0. }, 1.5),
        };
        let heading = matches!(block.style, Style::Heading(_));
        let indent = if block.style == Style::Bullet {
            INDENT
        } else {
            0.
        };
        let lines = wrap_runs(block.runs(), size, heading, PAGE.0 - LEFT - RIGHT - indent);
        Self {
            size,
            before,
            after,
            indent,
            heading,
            lines,
        }
    }

    // Below 1.5 the text can be read back line by line.
    fn leading(&self) -> f32 {
        self.size * 1.35
    }

    fn height(&self) -> f32 {
        self.before + self.lines.len() as f32 * self.leading() + self.after
    }
}

/// A4 document from plain text with the headings, lists and `**bold**` parts of the Word export.
/// Fails instead of replacing characters the font does not have, see `unsupported`.
pub fn pdf(title: &str, text: &str) -> Result<Vec<u8>> {
    pdf_blocks(title, &paragraphs(text))
}

pub fn pdf_blocks(title: &str, blocks: &[cv::Block]) -> Result<Vec<u8>> {
    let missing = missing_characters(blocks);
    ensure!(
        missing.is_empty(),
        "{}",
        tr_format!(
            "PDF cannot display these characters: {}. Replace them or use Word.",
            "Diese Zeichen kann das PDF nicht darstellen: {}. Bitte ersetzen oder Word verwenden.",
            list(&missing)
        )
    );
    let mut fonts = Fonts::default();
    ensure!(
        !blocks.is_empty(),
        tr!("Text is empty.", "Der Text ist leer.")
    );
    let start = PAGE.1 - TOP;
    let mut done: Vec<Page> = Vec::new();
    let mut page = Page::new();
    let mut y = start;
    let mut group = Vec::new();
    for record in blocks.split_inclusive(|b| b.layout != cv::Layout::WithNextField) {
        group.extend(record.iter().map(Paragraph::new));
        // Reserve a complete record only if it could fit on a fresh page.
        // Overlong records use the ordinary line-by-line page breaks.
        let mut reserve = 0.;
        if group.len() > 1 {
            let height = group.iter().map(Paragraph::height).sum::<f32>()
                - group[0].before
                - group[group.len() - 1].after;
            if height <= start - BOTTOM {
                reserve = height;
            }
        }
        for p in group.drain(..) {
            let leading = p.leading();
            if y < start {
                y -= p.before;
            }
            // A heading is never the last line of a page.
            let mut needed = if reserve > 0. {
                std::mem::take(&mut reserve)
            } else if p.heading {
                p.lines.len() as f32 * leading + 3. * BODY * 1.35
            } else {
                leading
            };
            for (index, line) in p.lines.into_iter().enumerate() {
                if y - needed < BOTTOM && y < start {
                    done.push(std::mem::take(&mut page));
                    y = start;
                }
                needed = leading;
                y -= leading;
                if p.indent > 0. && index == 0 {
                    show(
                        &mut page,
                        (LEFT, y),
                        p.size,
                        false,
                        fonts.encode("•", false),
                    );
                }
                for (x, bold, text) in line {
                    show(
                        &mut page,
                        (LEFT + p.indent + x, y),
                        p.size,
                        bold,
                        fonts.encode(&text, bold),
                    );
                }
            }
            y -= p.after;
        }
    }
    done.push(page);
    save(title, done, fonts)
}

pub fn list(chars: &[char]) -> String {
    chars
        .iter()
        .map(|c| format!("„{c}“"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn save(title: &str, pages: Vec<Page>, mut fonts: Fonts) -> Result<Vec<u8>> {
    let count = pages.len();
    let mut doc = Document::with_version("1.7");
    let tree = doc.new_object_id();
    let resources = doc.new_object_id();
    let mut kids: Vec<Object> = Vec::new();
    for (index, mut page) in pages.into_iter().enumerate() {
        if count > 1 {
            let label = format!("Seite {} von {count}", index + 1);
            let width = label.chars().fold(0., |x, c| advance(x, (c, false), 8.5));
            let at = ((PAGE.0 - width) / 2., 32.);
            show(&mut page, at, 8.5, false, fonts.encode(&label, false));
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
    // The font subsets now include the page numbers as well.
    let dictionary = fonts.resources(&mut doc)?;
    doc.set_object(resources, dictionary);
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
        text.chars().fold(*x, |x, c| advance(x, (c, *bold), size))
    }

    #[test]
    fn lines_fit_and_keep_every_word() {
        let text = format!("Ein **fettes Wort** und {} Ende", "x".repeat(300));
        let lines = wrap(&text, BODY, false, 200.);
        assert!(lines.len() > 6);
        assert!(lines.iter().all(|l| width(l, BODY) <= 200.));
        let all: String = lines.iter().flatten().map(|s| s.2.as_str()).collect();
        let expected = text.replace("**", "");
        assert_eq!(all.replace(' ', ""), expected.replace(' ', ""));
        assert!(lines[0].iter().any(|s| s.1 && s.2 == "fettes Wort"));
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
    fn multilingual_lines_keep_their_text_and_font_subsets() -> Result<()> {
        let text = "Łukasz **Şahin**, Олена\n**Łódź → Київ**\nGarcía-Илья‐Žan‑Çağrı";
        let bytes = pdf("Bewerbung", text)?;
        let back = pdf_extract::extract_text_from_mem(&bytes)?;
        assert_eq!(back.trim(), text.replace("**", ""));

        let doc = Document::load_mem(&bytes)?;
        let fonts = doc.get_page_fonts(doc.page_iter().next().unwrap())?;
        assert_eq!(fonts.len(), 2);
        for font in fonts.values() {
            assert!(font.has(b"ToUnicode"));
            let descendant = font.get(b"DescendantFonts")?.as_array()?[0].as_reference()?;
            let cid = doc.get_dictionary(descendant)?;
            let descriptor = doc.get_dict_in_dict(cid, b"FontDescriptor")?;
            let file = doc.get_object(descriptor.get(b"FontFile2")?.as_reference()?)?;
            let subset = file.as_stream()?.get_plain_content()?;
            let face = ttf_parser::Face::parse(&subset, 0).unwrap();
            assert!((5..100).contains(&face.number_of_glyphs()));
            let gids = doc.get_object(cid.get(b"CIDToGIDMap")?.as_reference()?)?;
            let map = gids.as_stream()?.get_plain_content()?;
            for &gid in map.as_chunks::<2>().0.iter().skip(1) {
                let id = u16::from_be_bytes(gid);
                assert!(id > 0 && id < face.number_of_glyphs());
            }
        }
        Ok(())
    }

    #[test]
    fn wide_letters_and_long_character_maps_survive_line_breaks() -> Result<()> {
        let mut text: String = ('Ā'..='ſ').collect();
        text.push_str(&"ЖШЩ".repeat(80));
        let lines = wrap(&text, BODY, false, 200.);
        assert!(lines.len() > 10);
        assert!(lines.iter().all(|l| width(l, BODY) <= 200.));
        let back = pdf_extract::extract_text_from_mem(&pdf("Text", &text)?)?;
        assert_eq!(back.split_whitespace().collect::<String>(), text);
        Ok(())
    }

    #[test]
    fn unknown_characters_are_named() {
        assert!(unsupported("Größe\t€ „a“ – • Straße\u{2011}Weg\u{ad} a\u{308}\n").is_empty());
        assert!(unsupported("Łódź → Ł").is_empty());
        assert_eq!(unsupported("Łódź 花✓ ⌘ 花"), ['花', '✓', '⌘']);
        assert!(pdf("a", "⌘").unwrap_err().to_string().contains("„⌘“"));
        assert!(pdf("a", " \n").is_err());
    }
}
