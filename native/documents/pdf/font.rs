//! The unmodified Carlito fonts are from https://github.com/google/fonts/tree/main/ofl/carlito
//! (SIL Open Font License 1.1, see OFL.txt). The PDFs only contain the glyphs they use.

use anyhow::{Context, Result};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, StringFormat, dictionary};
use std::{
    collections::{HashMap, hash_map::DefaultHasher},
    fmt::Write,
    hash::{Hash, Hasher},
    sync::LazyLock,
};
use subsetter::GlyphRemapper;
use ttf_parser::{Face, GlyphId};

const FILES: [&[u8]; 2] = [
    include_bytes!("Carlito-Regular.ttf"),
    include_bytes!("Carlito-Bold.ttf"),
];
static FACES: LazyLock<[Face<'static>; 2]> =
    LazyLock::new(|| FILES.map(|bytes| Face::parse(bytes, 0).expect("Carlito")));

fn glyph(c: char, bold: bool) -> Option<GlyphId> {
    // All three hyphens use the same outline. Their text stays distinct in ToUnicode.
    FACES[usize::from(bold)].glyph_index(match c {
        '\u{2010}' | '\u{2011}' => '-',
        c => c,
    })
}

pub(super) fn supports(c: char, bold: bool) -> bool {
    glyph(c, bold).is_some()
}

/// Same unit and rounding in the PDF's width table and when wrapping the lines.
pub(super) fn width(c: char, bold: bool) -> f32 {
    let face = &FACES[usize::from(bold)];
    let advance = glyph(c, bold)
        .and_then(|id| face.glyph_hor_advance(id))
        .expect("validated Carlito glyph");
    (f32::from(advance) * 1000. / f32::from(face.units_per_em())).round()
}

/// A code per character, even when two characters share a glyph. Zero is reserved for .notdef.
#[derive(Default)]
pub(super) struct Fonts {
    codes: [HashMap<char, u16>; 2],
}

impl Fonts {
    pub(super) fn encode(&mut self, text: &str, bold: bool) -> Object {
        let codes = &mut self.codes[usize::from(bold)];
        let mut bytes = Vec::with_capacity(text.len() * 2);
        for c in text.chars() {
            // Each Carlito face has fewer than 3,000 characters.
            let next = codes.len() as u16 + 1;
            bytes.extend(codes.entry(c).or_insert(next).to_be_bytes());
        }
        Object::String(bytes, StringFormat::Hexadecimal)
    }

    pub(super) fn resources(self, doc: &mut Document) -> Result<Dictionary> {
        let mut fonts = Dictionary::new();
        for ((key, bold), codes) in [("F1", false), ("F2", true)].into_iter().zip(self.codes) {
            if !codes.is_empty() {
                let mut chars = vec!['\0'; codes.len()];
                for (c, cid) in codes {
                    chars[usize::from(cid) - 1] = c;
                }
                fonts.set(key, embed(doc, &chars, bold)?);
            }
        }
        Ok(dictionary! { "Font" => fonts })
    }
}

/// Distinguish different subsets even after several documents have been joined.
fn name(chars: &[char], bold: bool) -> String {
    let mut hash = DefaultHasher::new();
    (chars, bold).hash(&mut hash);
    let mut value = hash.finish();
    let mut name = String::new();
    for _ in 0..6 {
        name.push(char::from(b'A' + (value % 26) as u8));
        value /= 26;
    }
    name.push_str(if bold {
        "+Carlito-Bold"
    } else {
        "+Carlito-Regular"
    });
    name
}

fn embed(doc: &mut Document, chars: &[char], bold: bool) -> Result<ObjectId> {
    let face = &FACES[usize::from(bold)];
    let mut subset = GlyphRemapper::new();
    let mut mapping = vec![0, 0];
    let mut widths: Vec<Object> = Vec::new();
    for &c in chars {
        let id = glyph(c, bold).context(tr!(
            "Character missing from PDF font.",
            "Zeichen in der PDF-Schrift fehlt."
        ))?;
        mapping.extend(subset.remap(id.0).to_be_bytes());
        widths.push((width(c, bold) as i32).into());
    }
    let bytes = subsetter::subset(FILES[usize::from(bold)], 0, &subset).context(tr!(
        "Could not embed PDF font.",
        "Die PDF-Schrift konnte nicht eingebettet werden."
    ))?;
    let file = doc.add_object(Stream::new(
        dictionary! { "Length1" => bytes.len() as i64 },
        bytes,
    ));
    let name = name(chars, bold);
    let scale = |v: i16| (f32::from(v) * 1000. / f32::from(face.units_per_em())).round() as i32;
    let bounds = face.global_bounding_box();
    let bbox =
        [bounds.x_min, bounds.y_min, bounds.x_max, bounds.y_max].map(|v| Object::from(scale(v)));
    let descriptor = doc.add_object(dictionary! {
        "Type" => "FontDescriptor", "FontName" => name.as_str(), "Flags" => 4,
        "FontBBox" => bbox.to_vec(), "ItalicAngle" => 0, "StemV" => if bold { 120 } else { 80 },
        "Ascent" => scale(face.ascender()), "Descent" => scale(face.descender()),
        "CapHeight" => scale(face.capital_height().unwrap_or(face.ascender())), "FontFile2" => file,
    });
    let glyphs = doc.add_object(Stream::new(dictionary! {}, mapping));
    let cid = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => name.as_str(),
        "CIDSystemInfo" => dictionary! {
            "Registry" => Object::string_literal("Adobe"), "Ordering" => Object::string_literal("Identity"),
            "Supplement" => 0,
        },
        "FontDescriptor" => descriptor, "W" => vec![1.into(), Object::Array(widths)],
        "CIDToGIDMap" => glyphs,
    });
    let unicode = doc.add_object(Stream::new(dictionary! {}, to_unicode(chars)));
    Ok(doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type0", "BaseFont" => name, "Encoding" => "Identity-H",
        "DescendantFonts" => vec![Object::Reference(cid)], "ToUnicode" => unicode,
    }))
}

fn to_unicode(chars: &[char]) -> Vec<u8> {
    let mut map = String::from(
        "/CIDInit /ProcSet findresource begin
12 dict begin
begincmap
/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def
/CMapName /Adobe-Identity-UCS def
/CMapType 2 def
1 begincodespacerange
<0000> <FFFF>
endcodespacerange
",
    );
    let mut cid = 1;
    // PDF limits a bfchar block to 100 entries. Destinations are UTF-16BE.
    for block in chars.chunks(100) {
        writeln!(map, "{} beginbfchar", block.len()).unwrap();
        for c in block {
            write!(map, "<{cid:04X}> <").unwrap();
            for unit in c.encode_utf16(&mut [0; 2]) {
                write!(map, "{unit:04X}").unwrap();
            }
            map.push_str(">\n");
            cid += 1;
        }
        map.push_str("endbfchar\n");
    }
    map.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    map.into_bytes()
}
