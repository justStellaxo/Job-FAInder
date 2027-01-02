//! Joins the parts of an application to one PDF.

use crate::cv;
use anyhow::{Context, Result, bail, ensure};
use lopdf::{Dictionary, Document, Object, ObjectId, dictionary, text_string};
use std::collections::HashMap;

pub struct Bundle {
    pub bytes: Vec<u8>,
    pub pages: usize,
}

/// Joins PDFs in the given order. Every part is checked in its own process first, so a broken
/// file cannot end the app.
pub fn bundle(title: &str, parts: &[(String, Vec<u8>)]) -> Result<Bundle> {
    ensure!(
        !parts.is_empty(),
        tr!("No documents selected.", "Keine Unterlagen ausgewählt.")
    );
    for (name, bytes) in parts {
        cv::check_pdf(bytes.clone()).with_context(|| format!("„{name}“"))?;
    }
    cv::with_stack(|| join(title, parts.iter().map(|(_, bytes)| bytes.as_slice()))).context(tr!(
        "Could not merge PDFs.",
        "Die PDF-Dateien konnten nicht verbunden werden."
    ))?
}

/// Number of pages of a PDF, or why it cannot become part of a bundle.
pub fn pages(bytes: &[u8]) -> Result<usize> {
    Ok(join("", [bytes].into_iter())?.pages)
}

fn join<'a>(title: &str, parts: impl Iterator<Item = &'a [u8]>) -> Result<Bundle> {
    let mut out = Document::with_version("1.7");
    let tree = out.new_object_id();
    let mut kids = Vec::new();
    for bytes in parts {
        append(bytes, &mut out, tree, &mut kids)?;
    }
    let pages = kids.len();
    out.set_object(
        tree,
        dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => pages as i64 },
    );
    Ok(Bundle {
        bytes: finish(out, tree, title)?,
        pages,
    })
}

fn append(bytes: &[u8], out: &mut Document, tree: ObjectId, kids: &mut Vec<Object>) -> Result<()> {
    let mut from = Document::load_mem(bytes)
        .ok()
        .context(tr!("Damaged PDF.", "Das PDF ist beschädigt."))?;
    if from.was_encrypted() || from.trailer.has(b"Encrypt") {
        bail!(tr!(
            "PDF encrypted or protected against changes. Save an unprotected copy.",
            "Das PDF ist verschlüsselt oder gegen Änderungen geschützt. Bitte ohne Schutz speichern."
        ));
    }
    if let Ok(form) = from
        .catalog()
        .and_then(|c| from.get_dict_in_dict(c, b"AcroForm"))
        && (form.has(b"XFA") || matches!(form.get(b"NeedAppearances"), Ok(Object::Boolean(true))))
    {
        bail!(tr!(
            "This PDF contains a form rendered by the viewer. Print to a new PDF first.",
            "Das PDF enthält ein Formular, dessen Inhalt erst das Leseprogramm darstellt. Bitte über Drucken als neues PDF speichern."
        ));
    }
    let pages: Vec<ObjectId> = from.page_iter().collect();
    ensure!(
        !pages.is_empty(),
        tr!(
            "PDF damaged or empty.",
            "Das PDF ist beschädigt oder enthält keine Seiten."
        )
    );
    let mut ids: HashMap<ObjectId, ObjectId> = HashMap::new();
    let mut open = Vec::new();
    let first = kids.len();
    for &id in &pages {
        let mut page = from.get_dictionary(id)?.clone();
        for key in ["Resources", "MediaBox", "CropBox", "Rotate"] {
            if !page.has(key.as_bytes())
                && let Some(value) = inherited(&from, id, key.as_bytes())
            {
                page.set(key, value);
            }
        }
        if !page.has(b"MediaBox") {
            bail!(tr!(
                "Damaged PDF: missing page size.",
                "Das PDF ist beschädigt: Seitengröße fehlt."
            ));
        }
        page.remove(b"AA");
        page.remove(b"Parent");
        // The same page may stand in the tree twice, but every copy needs its own object.
        let new = out.new_object_id();
        ids.entry(id).or_insert(new);
        kids.push(new.into());
        open.push((new, Object::Dictionary(page)));
    }
    // Everything the pages need, without the old page tree, outlines and scripts.
    while let Some((new, mut object)) = open.pop() {
        relink(&mut object, &mut |id| {
            *ids.entry(id).or_insert_with(|| {
                let new = out.new_object_id();
                let object = from.objects.remove(&id).unwrap_or(Object::Null);
                open.push((new, object));
                new
            })
        });
        out.objects.insert(new, object);
    }
    for page in &kids[first..] {
        out.get_dictionary_mut(page.as_reference()?)?
            .set("Parent", tree);
    }
    Ok(())
}

fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut node = doc.get_dictionary(page).ok()?;
    for _ in 0..64 {
        node = doc.get_dict_in_dict(node, b"Parent").ok()?;
        if let Ok(value) = node.get(key) {
            return Some(value.clone());
        }
    }
    None
}

fn relink(object: &mut Object, new: &mut impl FnMut(ObjectId) -> ObjectId) {
    let dict = match object {
        Object::Reference(id) => {
            *id = new(*id);
            return;
        }
        Object::Array(list) => {
            list.iter_mut().for_each(|item| relink(item, new));
            return;
        }
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => &mut stream.dict,
        _ => return,
    };
    dict.iter_mut().for_each(|(_, value)| relink(value, new));
}

pub(super) fn finish(mut doc: Document, tree: ObjectId, title: &str) -> Result<Vec<u8>> {
    let catalog = doc.add_object(dictionary! {
        "Type" => "Catalog", "Pages" => tree, "Lang" => Object::string_literal("de-DE"),
    });
    doc.trailer.set("Root", catalog);
    if !title.is_empty() {
        let mut info = Dictionary::new();
        info.set("Title", text_string(title));
        let info = doc.add_object(info);
        doc.trailer.set("Info", info);
    }
    doc.compress();
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documents::pdf;

    fn texts(bytes: &[u8]) -> Vec<String> {
        pdf_extract::extract_text_from_mem_by_pages(bytes)
            .unwrap()
            .into_iter()
            .map(|page| page.trim().to_owned())
            .collect()
    }

    #[test]
    fn parts_keep_their_order_and_pages() {
        let part = |name: &str, text: &str| (name.to_owned(), pdf(name, text).unwrap());
        let parts = [
            part("Anschreiben", "Sehr geehrte Damen und Herren"),
            part("Lebenslauf", &"Rust und Köln\n\n".repeat(60)),
            part("Zeugnis", "Zeugnis"),
        ];
        let all = bundle("Bewerbung Müller", &parts).unwrap();
        let texts = texts(&all.bytes);
        assert_eq!(texts.len(), all.pages);
        assert!(all.pages >= 4);
        assert!(texts[0].contains("geehrte") && texts[1].contains("Köln"));
        assert_eq!(texts.last().unwrap(), "Zeugnis");
        let doc = Document::load_mem(&all.bytes).unwrap();
        let info = doc.trailer.get(b"Info").unwrap().as_reference().unwrap();
        let title = doc.get_dictionary(info).unwrap().get(b"Title").unwrap();
        assert_eq!(
            lopdf::decode_text_string(title).unwrap(),
            "Bewerbung Müller"
        );
        assert_eq!(pages(&all.bytes).unwrap(), all.pages);
        assert!(bundle("", &[]).is_err());
    }

    /// Page size, resources and rotation may stand in the page tree only.
    #[test]
    fn inherited_values_and_links_survive() {
        let mut doc = Document::load_mem(&pdf("a", "Quer").unwrap()).unwrap();
        let page = doc.page_iter().next().unwrap();
        let tree = doc
            .catalog()
            .unwrap()
            .get(b"Pages")
            .unwrap()
            .as_reference()
            .unwrap();
        for key in ["MediaBox", "Resources"] {
            let value = doc
                .get_dictionary_mut(page)
                .unwrap()
                .remove(key.as_bytes())
                .unwrap();
            doc.get_dictionary_mut(tree).unwrap().set(key, value);
        }
        doc.get_dictionary_mut(tree).unwrap().set("Rotate", 90);
        let link = dictionary! { "Subtype" => "Link", "P" => page, "Dest" => vec![page.into(), "Fit".into()] };
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("Annots", vec![link.into()]);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        let parts = [
            ("a".to_owned(), pdf("b", "Hoch").unwrap()),
            ("b".to_owned(), bytes),
        ];
        let all = bundle("", &parts).unwrap();
        assert_eq!(texts(&all.bytes), ["Hoch", "Quer"]);
        let doc = Document::load_mem(&all.bytes).unwrap();
        let ids: Vec<_> = doc.page_iter().collect();
        let page = doc.get_dictionary(ids[1]).unwrap();
        assert_eq!(page.get(b"Rotate").unwrap().as_i64().unwrap(), 90);
        let link = page.get(b"Annots").unwrap().as_array().unwrap()[0]
            .as_dict()
            .unwrap();
        assert_eq!(link.get(b"P").unwrap().as_reference().unwrap(), ids[1]);
        assert!(!doc.get_dictionary(ids[0]).unwrap().has(b"Rotate"));
    }

    #[test]
    fn unusable_parts_are_named() {
        let good = pdf("a", "Text").unwrap();
        let mut secret = Document::load_mem(&good).unwrap();
        secret.trailer.set(
            "ID",
            vec![Object::string_literal("a"), Object::string_literal("b")],
        );
        let state = lopdf::EncryptionState::try_from(lopdf::EncryptionVersion::V2 {
            document: &secret,
            owner_password: "Besitzer",
            user_password: "",
            key_length: 128,
            permissions: lopdf::Permissions::all(),
        })
        .unwrap();
        secret.encrypt(&state).unwrap();
        let mut locked = Vec::new();
        secret.save_to(&mut locked).unwrap();
        let mut form = Document::load_mem(&good).unwrap();
        form.catalog_mut()
            .unwrap()
            .set("AcroForm", dictionary! { "NeedAppearances" => true });
        let mut dynamic = Vec::new();
        form.save_to(&mut dynamic).unwrap();
        let nested = [&good[..20], "[".repeat(1_000_000).as_bytes()].concat();
        for (bytes, reason) in [
            (locked, "verschlüsselt"),
            (dynamic, "Formular"),
            (good[..good.len() / 2].to_vec(), "beschädigt"),
            (nested, "beschädigt"),
            (b"Kein PDF".to_vec(), "kein gültiges PDF"),
        ] {
            let parts = [
                ("Lebenslauf".to_owned(), good.clone()),
                ("Zeugnis".to_owned(), bytes),
            ];
            let Err(error) = bundle("", &parts) else {
                panic!("{reason}");
            };
            let error = format!("{error:#}");
            assert!(
                error.contains(reason) && error.contains("„Zeugnis“"),
                "{error}"
            );
        }
    }
}
