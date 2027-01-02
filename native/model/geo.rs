//! Places, postal codes and distances in Germany, Austria, Switzerland and Liechtenstein.
//! Data: GeoNames (CC BY 4.0), condensed by `packaging/places.py`.

use super::matching::{Term, Text, fold};
use std::{
    cell::RefCell,
    collections::HashMap,
    io::{Cursor, Read},
    sync::{Arc, LazyLock, Mutex},
};

pub struct Place {
    country: &'static str,
    pub name: &'static str,
    state: &'static str,
    at: (f64, f64),
    codes: &'static str,
    /// Number of postal codes, the only hint at the size of a place.
    weight: usize,
}

/// A state, a country or, without a name, all covered countries.
#[derive(Clone, Copy, PartialEq)]
struct Area {
    country: &'static str,
    state: &'static str,
}

impl Area {
    fn holds(&self, p: &Place) -> bool {
        (self.country.is_empty() || self.country == p.country)
            && (self.state.is_empty() || self.state == p.state)
    }
    fn covers(&self, other: &Area) -> bool {
        (self.country.is_empty() || self.country == other.country)
            && (self.state.is_empty() || self.state == other.state)
    }
}

impl Place {
    fn km(&self, other: &Place) -> f64 {
        let [a, b] = [self.at, other.at].map(|(lat, lon)| (lat.to_radians(), lon.to_radians()));
        let half = |x: f64| (x / 2.).sin().powi(2);
        let h = half(a.0 - b.0) + a.0.cos() * b.0.cos() * half(a.1 - b.1);
        12_742. * h.sqrt().asin()
    }

    /// The shortest wording that leads back to this place only.
    pub fn label(&self) -> String {
        let same = |text: &str| matches!(targets(text)[..], [ref t] if matches!(t.places[..], [p] if std::ptr::eq(p, self)));
        let state = format!("{}, {}", self.name, self.state);
        if same(self.name) {
            self.name.into()
        } else if same(&state) {
            state
        } else {
            let code = self.codes.split(',').next().unwrap_or_default();
            format!("{code} {}", self.name)
        }
    }

    pub fn describe(&self) -> String {
        let code = self.codes.split(',').next().unwrap_or_default();
        format!("{} · {code}, {}", self.name, self.state)
    }
}

/// Other spellings with the name used in the data.
const EXONYMS: &[(&str, &str)] = &[
    ("cologne", "köln"),
    ("munich", "münchen"),
    ("nuremberg", "nürnberg"),
    ("hanover", "hannover"),
    ("brunswick", "braunschweig"),
    ("frankfort", "frankfurt"),
    ("mayence", "mainz"),
    ("treves", "trier"),
    ("ratisbon", "regensburg"),
    ("constance", "konstanz"),
    ("coblenz", "koblenz"),
    ("hamelin", "hameln"),
    ("vienna", "wien"),
    ("vienne", "wien"),
    ("geneva", "genève"),
    ("genf", "genève"),
    ("ginevra", "genève"),
    ("basle", "basel"),
    ("bale", "basel"),
    ("berne", "bern"),
    ("berna", "bern"),
    ("lucerne", "luzern"),
    ("lucerna", "luzern"),
    ("zurigo", "zürich"),
    ("neuenburg", "neuchâtel"),
    ("freiburg", "fribourg"),
    ("sitten", "sion"),
    ("delsberg", "delémont"),
    ("sankt gall", "st. gallen"),
    ("sankt gallo", "st. gallen"),
    ("wittenberg", "lutherstadt wittenberg"),
    ("eisleben", "lutherstadt eisleben"),
];
const COUNTRIES: &[(&str, &str)] = &[
    (
        "DE",
        "de|deutschland|germany|allemagne|germania|bundesweit|deutschlandweit",
    ),
    ("AT", "at|österreich|austria|autriche|österreichweit"),
    ("CH", "ch|schweiz|switzerland|suisse|svizzera|schweizweit"),
    ("LI", "li|liechtenstein"),
    ("", "dach"),
];
const STATES: &[(&str, &str)] = &[
    ("Baden-Württemberg", "bw|bawü|baden wuerttemberg"),
    ("Bayern", "bavaria|freistaat bayern"),
    ("Hessen", "hesse"),
    (
        "Mecklenburg-Vorpommern",
        "mv|meck pomm|mecklenburg western pomerania",
    ),
    ("Niedersachsen", "lower saxony"),
    (
        "Nordrhein-Westfalen",
        "nrw|north rhine westphalia|westfalen|westphalia",
    ),
    ("Rheinland-Pfalz", "rlp|rhineland palatinate|pfalz"),
    ("Sachsen", "saxony|freistaat sachsen"),
    ("Sachsen-Anhalt", "saxony anhalt"),
    ("Thüringen", "thuringia|freistaat thüringen"),
    ("Kärnten", "carinthia"),
    ("Niederösterreich", "nö|lower austria"),
    ("Oberösterreich", "oö|upper austria"),
    ("Steiermark", "styria"),
    ("Tirol", "tyrol"),
    ("Graubünden", "grisons|grigioni"),
    ("Tessin", "ticino"),
    ("Waadt", "vaud"),
    ("Wallis", "valais"),
];
/// Outside the data. A place directly before one of these is abroad: "Vienna, VA, USA".
// A semicolon starts another country. Names separated by a bar are
// equivalent in a copied address, e.g. "Paris, France" and "Paris, Frankreich".
const ABROAD: &str = "usa|us|united states|united states of america|vereinigte staaten;uk|united kingdom|england|scotland|\
great britain|grossbritannien;frankreich|france;spanien|spain;italien|italy|italia;niederlande|netherlands|nederland;belgien|belgium|belgique;\
polen|poland;tschechien|czechia|czech republic;slowakei|slovakia;slowenien|slovenia;ungarn|hungary;kroatien|croatia;\
serbien|serbia;rumänien|romania;bulgarien|bulgaria;griechenland|greece;türkei|turkey;portugal;schweden|sweden;\
norwegen|norway;dänemark|denmark;finnland|finland;irland|ireland;estland|estonia;lettland|latvia;litauen|lithuania;\
ukraine;zypern|cyprus;malta;israel;indien|india;china;japan;singapur|singapore;australien|australia;kanada|canada;\
brasilien|brazil;mexiko|mexico;argentinien|argentina;kolumbien|colombia;chile;südafrika|south africa;ägypten|egypt;\
united arab emirates|vereinigte arabische emirate;saudi arabia;philippines|philippinen;vietnam;thailand;malaysia;\
indonesia|indonesien;south korea|südkorea;taiwan;new zealand|neuseeland";
/// Large cities elsewhere, so that they are not reported as unknown.
const FAR_CITIES: &str = "london|paris|new york|san francisco|madrid|\
barcelona|milan|mailand|rom|warschau|warsaw|prag|prague|budapest|stockholm|kopenhagen|copenhagen|oslo|helsinki|\
dublin|lissabon|lisbon|den haag|amsterdam|rotterdam|utrecht|toronto|sydney|melbourne|tokyo|bangalore|bengaluru";
/// Dropped from names and texts: "Frankfurt a. M.", "Frankfurt am Main", "Frankfurt/Main".
const LINKING: &[&str] = &[
    "a", "am", "an", "auf", "b", "bei", "d", "der", "dem", "i", "im", "in", "o", "ob", "unter",
    "v", "vor",
];
/// Real place names that are ordinary words in a job location.
const WORDS: &[&str] = &[
    "alle", "dorf", "elbe", "gross", "haus", "lahn", "markt", "ort", "see", "stadt", "weg", "land",
    "main", "mitte", "nord", "ost", "sud", "west", "zentrum",
];
/// A place of this many postal codes is taken for the best known one of its name.
const KNOWN: usize = 4;

// Only suffixes of actual Swiss place names. "AG" on its own or after
// an arbitrary company name must not select the canton Aargau.
const CANTON_CODES: &[&str] = &[
    "AG", "AI", "AR", "BE", "BL", "BS", "FR", "GE", "GL", "GR", "JU", "LU", "NE", "NW", "OW", "SG",
    "SH", "SO", "SZ", "TG", "TI", "UR", "VD", "VS", "ZG", "ZH",
];

struct Atlas {
    places: Vec<Place>,
    names: HashMap<String, Vec<usize>>,
    codes: HashMap<&'static str, Vec<usize>>,
    exonyms: HashMap<String, String>,
    areas: HashMap<String, Area>,
    abroad: HashMap<String, usize>,
    far_cities: Vec<String>,
}

struct Token {
    text: String,
    from: usize,
    to: usize,
    /// Separate locations, including lists joined by words or a spaced dash.
    part: usize,
    /// Keep a city and its comma-separated country together in a list of addresses.
    address: usize,
}

fn joins_places(word: &str) -> bool {
    matches!(word, "und" | "oder" | "and" | "or")
}

fn tokens(src: &str) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    let mut part = 0;
    let mut address = 0;
    let mut from = None;
    for (i, c) in src.char_indices().chain([(src.len(), ',')]) {
        // Combining marks and digits belong to the word.
        if c.is_alphanumeric() {
            from.get_or_insert(i);
            continue;
        }
        if let Some(from) = from.take() {
            let mut text = fold(&src[from..i]);
            if matches!(text.as_str(), "st" | "skt" | "saint") {
                text = "sankt".into();
            } else if let Some(street) = text.strip_suffix("strasse") {
                text = format!("{street}str");
            }
            if joins_places(&text) {
                // Keep the token for compound place names such as Frankfurt (Oder).
                part += 1;
                address += 1;
            }
            if !LINKING.contains(&text.as_str()) {
                out.push(Token {
                    text,
                    from,
                    to: i,
                    part,
                    address,
                });
            }
        }
        let dash = c == '-'
            && src[..i].ends_with(char::is_whitespace)
            && src[i + 1..].starts_with(char::is_whitespace);
        part += usize::from(dash || !matches!(c, ' ' | '-' | '.' | '\u{a0}'));
        address += usize::from(dash || matches!(c, ';' | '/' | '|' | '\n' | '–' | '—'));
    }
    out
}

fn key(tokens: &[Token]) -> String {
    let words: Vec<_> = tokens.iter().map(|t| t.text.as_str()).collect();
    words.join(" ")
}

fn key_of(name: &str) -> String {
    key(&tokens(name))
}

static ATLAS: LazyLock<Atlas> = LazyLock::new(|| {
    let mut text = String::new();
    zip::ZipArchive::new(Cursor::new(include_bytes!("../data/places.zip")))
        .expect("place archive")
        .by_index(0)
        .expect("place list")
        .read_to_string(&mut text)
        .expect("place text");
    let text: &'static str = text.leak();
    let mut atlas = Atlas {
        places: Vec::with_capacity(40_000),
        names: HashMap::with_capacity(60_000),
        codes: HashMap::with_capacity(20_000),
        exonyms: EXONYMS
            .iter()
            .map(|(other, name)| ((*other).into(), key_of(name)))
            .collect(),
        areas: HashMap::new(),
        abroad: ABROAD
            .split(';')
            .enumerate()
            .flat_map(|(id, names)| names.split('|').map(move |name| (key_of(name), id)))
            .collect(),
        far_cities: FAR_CITIES.split('|').map(key_of).collect(),
    };
    for line in text.lines() {
        let mut fields = line.split('|');
        let mut next = || fields.next().unwrap_or_default();
        let (country, name, state) = (next(), next(), next());
        let at = (next().parse().unwrap_or(0.), next().parse().unwrap_or(0.));
        let codes = next();
        let id = atlas.places.len();
        // "Frankfurt am Main", "Halle (Saale)", "Biel/Bienne"
        let cut = [
            "(", ",", "/", " am ", " an ", " a. ", " auf ", " b. ", " bei ", " i. ", " im ",
            " in ", " ob ", " unter ", " v. ", " vor ",
        ]
        .iter()
        .filter_map(|s| name.find(s))
        .min();
        let full = key_of(name);
        let mut keys = vec![full];
        if country == "CH"
            && let Some((short, suffix)) = name.rsplit_once(' ')
            && CANTON_CODES.contains(&suffix)
        {
            keys.push(key_of(short));
        }
        if let Some(cut) = cut {
            let short = key_of(&name[..cut]);
            let rest = key_of(&name[cut..]);
            if name[cut..].starts_with('/') && country != "DE" {
                keys.push(rest.clone());
            }
            // "Frankfurt a. M.", "Freiburg i. Br."
            let abbreviated = [1, 2].map(|n| rest.chars().take(n).collect::<String>());
            keys.extend(abbreviated.map(|s| format!("{short} {s}")));
            keys.push(short);
        }
        for key in keys.into_iter().filter(|k| !k.is_empty()) {
            let list = atlas.names.entry(key).or_default();
            if list.last() != Some(&id) {
                list.push(id);
            }
        }
        for code in codes.split(',') {
            atlas.codes.entry(code).or_default().push(id);
        }
        if !state.is_empty() {
            let area = Area { country, state };
            atlas.areas.entry(key_of(state)).or_insert(area);
        }
        atlas.places.push(Place {
            country,
            name,
            state,
            at,
            codes,
            weight: codes.split(',').count(),
        });
    }
    for (state, names) in STATES {
        if let Some(area) = atlas.areas.get(&key_of(state)).copied() {
            for name in names.split('|') {
                atlas.areas.insert(key_of(name), area);
            }
        }
    }
    for (country, names) in COUNTRIES {
        for name in names.split('|') {
            atlas
                .areas
                .insert(key_of(name), Area { country, state: "" });
        }
    }
    atlas
});

type Places = Vec<&'static Place>;

fn named(key: &str) -> Places {
    let other = ATLAS.exonyms.get(key).and_then(|k| ATLAS.names.get(k));
    let mut ids: Vec<usize> = ATLAS
        .names
        .get(key)
        .into_iter()
        .chain(other)
        .flatten()
        .copied()
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids.into_iter().map(|id| &ATLAS.places[id]).collect()
}

/// Drop nearby districts, but never let a shared postal code cross a border unnoticed.
/// For names, prefer a dominant city over small namesakes, not over another city.
fn settle(mut found: Places, postal: bool) -> Places {
    let cross_border = postal && found.windows(2).any(|p| p[0].country != p[1].country);
    found.sort_by(|a, b| {
        b.weight
            .cmp(&a.weight)
            // Graz's code 8010 also serves a neighbouring village of the same weight.
            .then_with(|| (postal && b.name.contains(',')).cmp(&(postal && a.name.contains(','))))
            .then(a.name.len().cmp(&b.name.len()))
    });
    let mut kept = Places::new();
    for p in found {
        if kept
            .iter()
            .all(|k| (postal && k.country != p.country) || k.km(p) > 20.)
        {
            kept.push(p);
        }
    }
    if let [first, second, ..] = kept[..]
        && !cross_border
        && (postal || second.weight < KNOWN)
        && first.weight >= KNOWN
        && first.weight >= 3 * second.weight
    {
        kept.truncate(1);
    }
    kept
}

enum Spot {
    /// `Some`: the name also stands for a state, such as "Zürich".
    Place(Places, Option<Area>),
    Code(Places),
    Area(Area),
    Abroad,
    FarCity,
    Used,
}

struct Item {
    spot: Spot,
    first: usize,
    last: usize,
}

fn capital(p: &Place, area: &Area, key: &str) -> bool {
    !area.state.is_empty()
        && area.holds(p)
        && (key_of(p.name) == key || ATLAS.exonyms.contains_key(key))
}

fn spot(tokens: &[Token], starts: bool) -> Option<Spot> {
    let word = tokens.first()?.text.as_str();
    if tokens.len() == 1 && word.bytes().all(|b| b.is_ascii_digit()) {
        // "1000 Berlin" may also be a number, so a short code must open its part.
        let ids = ATLAS
            .codes
            .get(word)
            .filter(|_| starts || word.len() == 5)?;
        return Some(Spot::Code(ids.iter().map(|&i| &ATLAS.places[i]).collect()));
    }
    let key = key(tokens);
    if tokens.len() == 1 && WORDS.contains(&word) {
        return None;
    }
    if ATLAS.abroad.contains_key(&key) {
        return Some(Spot::Abroad);
    }
    if ATLAS.far_cities.contains(&key) {
        return Some(Spot::FarCity);
    }
    for prefix in ["kanton ", "canton ", "land ", "bundesland "] {
        if let Some(area) = key.strip_prefix(prefix).and_then(|k| ATLAS.areas.get(k)) {
            return Some(Spot::Area(*area));
        }
    }
    let places = named(&key);
    let area = ATLAS.areas.get(&key).copied();
    match area {
        // Berlin, Zürich, Salzburg: the city comes first. Hessen is also a village elsewhere,
        // Brandenburg only the short name of a town.
        Some(a) if !places.iter().any(|p| capital(p, &a, &key)) => Some(Spot::Area(a)),
        _ if places.is_empty() => None,
        _ => Some(Spot::Place(places, area)),
    }
}

/// A final country may qualify several places. With multiple countries, assign
/// each place its own qualifier before a different country's codes are discarded.
fn local_countries(tokens: &[Token], items: &[Item]) -> Vec<Option<&'static str>> {
    let countries = items
        .iter()
        .filter_map(|item| match item.spot {
            Spot::Area(area) if !area.country.is_empty() => {
                Some((&tokens[item.first], area.country))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    if !countries.windows(2).any(|pair| pair[0].1 != pair[1].1) {
        return vec![];
    }
    // In a comma-only list, resolve ties by the order of the first address:
    // "1010, Schweiz, 4020, Österreich" or "Schweiz, 1010, Österreich, 4020".
    let prefix = matches!(items[0].spot, Spot::Area(_));
    items
        .iter()
        .map(|item| {
            let place = &tokens[item.first];
            countries
                .iter()
                .filter(|(country, _)| country.address == place.address)
                .min_by_key(|(country, _)| {
                    (
                        country.part.abs_diff(place.part),
                        (country.from < place.from) != prefix,
                        country.from.abs_diff(place.from),
                    )
                })
                .map(|&(_, name)| name)
        })
        .collect()
}

/// Everything recognised in a text, longest names first, with qualifiers applied:
/// "Köln, DE" is one place, "Halle, NRW" is not the one in Sachsen-Anhalt.
fn scan(src: &str, location: bool) -> (Vec<Token>, Vec<Item>, Vec<Area>) {
    let tokens = tokens(&src.replace("D-A-CH", "DACH  "));
    let mut items: Vec<Item> = Vec::new();
    let mut i = 0;
    'next: while i < tokens.len() {
        // A trailing postal code can disambiguate a name in the same
        // address. "Buchs AG 5033" is one place, not also Salzburg (AT).
        let token = &tokens[i];
        if token.text.starts_with(|c: char| c.is_ascii_digit())
            && let Some(Item {
                spot: Spot::Place(places, _),
                last,
                ..
            }) = items.last_mut()
            && *last + 1 == i
            && tokens[*last].part == token.part
        {
            let matches = |p: &&Place| p.codes.split(',').any(|code| code == token.text);
            if places.iter().any(matches) {
                places.retain(matches);
                *last = i;
                i += 1;
                continue;
            }
        }
        for n in (1..=5.min(tokens.len() - i)).rev() {
            // In "Frankfurt oder Köln", "oder" starts the next alternative.
            // Retain "Frankfurt (Oder)", "Frankfurt/Oder" and "Frankfurt an der Oder".
            if n == 2
                && i + n < tokens.len()
                && tokens[i + 1].text == "oder"
                && src[tokens[i].to..tokens[i + 1].from].trim().is_empty()
                && src[tokens[i + 1].to..tokens[i + n].from].trim().is_empty()
            {
                continue;
            }
            let starts = i == 0
                || tokens[i - 1].part != tokens[i].part
                || tokens[i - 1].text.len() <= 2
                || joins_places(&tokens[i - 1].text)
                || items
                    .last()
                    .is_some_and(|item| item.last + 1 == i && matches!(item.spot, Spot::Area(_)));
            let Some(mut spot) = spot(&tokens[i..i + n], starts) else {
                continue;
            };
            if let Spot::Place(places, _) = &mut spot
                && let Some(Item {
                    spot: before, last, ..
                }) = items.last_mut()
                && *last + 1 == i
                // An address like "50667 Köln" is one place. "50667; Berlin" is two.
                && tokens[*last].part == tokens[i].part
                && let Spot::Code(coded) = before
            {
                let both: Places = places
                    .iter()
                    .filter(|p| coded.iter().any(|c| std::ptr::eq(**p, *c)))
                    .copied()
                    .collect();
                if !both.is_empty() {
                    *places = both;
                }
                *before = Spot::Used;
            }
            items.push(Item {
                spot,
                first: i,
                last: i + n - 1,
            });
            i += n;
            continue 'next;
        }
        i += 1;
    }
    items.retain(|i| !matches!(i.spot, Spot::Used));

    // Exclude the complete foreign address before a state abbreviation
    // or ZIP can be interpreted as a second place in the local atlas.
    for index in 0..items.len() {
        let (before, tail) = items.split_at_mut(index);
        let country = &tail[0];
        if matches!(country.spot, Spot::Abroad)
            && let Some((range, _)) =
                foreign_address(src, tokens[country.first].from..tokens[country.last].to)
        {
            for other in before
                .iter_mut()
                .rev()
                .take_while(|i| tokens[i.first].from >= range.start)
            {
                other.spot = Spot::Used;
            }
        }
    }
    items.retain(|i| !matches!(i.spot, Spot::Used));

    // "Winterthur, Zürich, Schweiz": the canton, not a second place.
    let mut cantons = Vec::new();
    for n in 1..items.len().saturating_sub(1) {
        let [before, item, after] = &mut items[n - 1..=n + 1] else {
            continue;
        };
        if location
            && let (Spot::Place(places, _), Spot::Place(_, Some(area)), Spot::Area(country)) =
                (&before.spot, &item.spot, &after.spot)
            && country.state.is_empty()
            && places.iter().any(|p| area.holds(p))
        {
            cantons.push(*area);
            item.spot = Spot::Area(*area);
        }
    }
    let countries = local_countries(&tokens, &items);
    for n in 0..items.len() {
        let (before, rest) = items.split_at_mut(n);
        let (item, after) = rest.split_first_mut().expect("item");
        match item.spot {
            Spot::Area(area) => {
                let mut used = false;
                let part = tokens[item.last].part;
                let after = after
                    .iter_mut()
                    .enumerate()
                    .map(|(i, item)| (n + 1 + i, item))
                    .filter(|(_, i)| {
                        location || !countries.is_empty() || tokens[i.first].part == part
                    });
                for (i, other) in before.iter_mut().enumerate().chain(after) {
                    match &mut other.spot {
                        Spot::Place(places, _) | Spot::Code(places) => {
                            if !countries.is_empty()
                                && !area.country.is_empty()
                                && countries[i] != Some(area.country)
                            {
                                continue;
                            }
                            if places.iter().any(|p| area.holds(p)) {
                                places.retain(|p| area.holds(p));
                                used = true;
                            }
                        }
                        Spot::Area(a) => used |= *a != area && area.covers(a),
                        _ => (),
                    }
                }
                if used {
                    item.spot = Spot::Used;
                }
            }
            // "Vienna, VA, USA"
            Spot::Abroad => {
                if let Some(other) = before.last_mut()
                    && matches!(other.spot, Spot::Place(..))
                    && tokens[other.last].address == tokens[item.first].address
                    && tokens[other.last + 1..item.first]
                        .iter()
                        .all(|t| t.text.len() <= 2)
                {
                    other.spot = Spot::Used;
                }
            }
            _ => (),
        }
    }
    // Districts and ordinary words next to a city: "Köln Süd", "Raum Stuttgart Ort".
    let heaviest = |item: &Item| match &item.spot {
        Spot::Place(p, _) => p.iter().map(|p| p.weight).max().unwrap_or(0),
        _ => 0,
    };
    let weights: Vec<_> = items
        .iter()
        .map(|i| (tokens[i.first].part, heaviest(i)))
        .collect();
    for (item, &(part, weight)) in items.iter_mut().zip(&weights) {
        if matches!(item.spot, Spot::Place(..))
            && weights.iter().any(|&(p, w)| p == part && w >= 10 * weight)
        {
            item.spot = Spot::Used;
        }
    }
    items.retain(|i| !matches!(i.spot, Spot::Used));
    (tokens, items, cantons)
}

/// Outside the atlas only match the supplied address as text. Never
/// treat a country or an intervening state code as another search term.
struct Foreign {
    city: String,
    state: Option<String>,
    country: usize,
}

impl Foreign {
    fn accepts(&self, address: &Self) -> bool {
        self.city == address.city
            && self.country == address.country
            && (self.state.is_none() || self.state == address.state)
    }
}

/// Bind a US state and its optional ZIP to the preceding city. In particular
/// "Virginia" and "VA 22180" identify the same state for a text comparison.
fn us_state(field: &str) -> Option<String> {
    let name = field
        .split_once(|c: char| c.is_ascii_digit())
        .map_or(field, |(s, _)| s.trim_end());
    let name = fold(name);
    let code = match name.as_str() {
        "alabama" => "al",
        "alaska" => "ak",
        "arizona" => "az",
        "arkansas" => "ar",
        "california" => "ca",
        "colorado" => "co",
        "connecticut" => "ct",
        "delaware" => "de",
        "district of columbia" => "dc",
        "florida" => "fl",
        "georgia" => "ga",
        "hawaii" => "hi",
        "idaho" => "id",
        "illinois" => "il",
        "indiana" => "in",
        "iowa" => "ia",
        "kansas" => "ks",
        "kentucky" => "ky",
        "louisiana" => "la",
        "maine" => "me",
        "maryland" => "md",
        "massachusetts" => "ma",
        "michigan" => "mi",
        "minnesota" => "mn",
        "mississippi" => "ms",
        "missouri" => "mo",
        "montana" => "mt",
        "nebraska" => "ne",
        "nevada" => "nv",
        "new hampshire" => "nh",
        "new jersey" => "nj",
        "new mexico" => "nm",
        "new york" => "ny",
        "north carolina" => "nc",
        "north dakota" => "nd",
        "ohio" => "oh",
        "oklahoma" => "ok",
        "oregon" => "or",
        "pennsylvania" => "pa",
        "rhode island" => "ri",
        "south carolina" => "sc",
        "south dakota" => "sd",
        "tennessee" => "tn",
        "texas" => "tx",
        "utah" => "ut",
        "vermont" => "vt",
        "virginia" => "va",
        "washington" => "wa",
        "west virginia" => "wv",
        "wisconsin" => "wi",
        "wyoming" => "wy",
        _ if name.len() == 2 && name.bytes().all(|b| b.is_ascii_alphabetic()) => return Some(name),
        _ => return None,
    };
    Some(code.into())
}

/// Keep offsets into the original string for the search URL and the UI.
/// Only a comma binds a trailing country. "Berlin; USA" is still a list.
fn foreign_address(
    text: &str,
    country: std::ops::Range<usize>,
) -> Option<(std::ops::Range<usize>, Foreign)> {
    let code = *ATLAS.abroad.get(&key_of(&text[country.clone()]))?;
    let previous = |end: usize| {
        let head = text[..end].trim_end().strip_suffix(',')?.trim_end();
        let value = head
            .rsplit([',', ';', '\n', '|', '/', '–', '—'])
            .next()?
            .trim_start();
        (!value.is_empty()).then_some((head.len() - value.len(), value))
    };
    let (mut start, mut city) = previous(country.start)?;
    let mut state = None;
    if let Some((at, before)) = previous(start) {
        let candidate = if Some(&code) == ATLAS.abroad.get("usa") {
            us_state(city)
        } else {
            (city.len() == 2 && city.bytes().all(|b| b.is_ascii_alphabetic())).then(|| fold(city))
        };
        if candidate.is_some()
            && !matches!(
                spot(&tokens(before), true),
                Some(Spot::Area(_) | Spot::Abroad)
            )
        {
            state = candidate;
            (start, city) = (at, before);
        }
    }
    let words = tokens(city);
    // Keep an earlier alternative such as "Berlin oder Paris, France".
    let address = words.last()?.address;
    let first = words
        .iter()
        .position(|w| w.address == address && !joins_places(&w.text))?;
    let words = &words[first..];
    if matches!(spot(words, true), Some(Spot::Area(_) | Spot::Abroad)) {
        return None;
    }
    start += words[0].from;
    Some((
        start..country.end,
        Foreign {
            city: key(words),
            state,
            country: code,
        },
    ))
}

#[derive(Default)]
struct Located {
    places: Vec<Places>,
    areas: Vec<Area>,
    /// Named like their capital, but only meant as the state of another place.
    cantons: Vec<Area>,
    abroad: bool,
    foreign: Vec<Foreign>,
}

static LOCATED: LazyLock<Mutex<HashMap<String, Arc<Located>>>> = LazyLock::new(Mutex::default);

/// Job locations repeat a lot, so each text is read once.
fn locate(text: &str) -> Arc<Located> {
    let mut cache = LOCATED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(found) = cache.get(text) {
        return found.clone();
    }
    let (tokens, items, cantons) = scan(text, true);
    let mut found = Located {
        cantons,
        ..Default::default()
    };
    for item in items {
        match item.spot {
            Spot::Place(p, _) => found.places.push(settle(p, false)),
            Spot::Code(p) => found.places.push(settle(p, true)),
            Spot::Area(a) => found.areas.push(a),
            Spot::Abroad => {
                found.abroad = true;
                let range = tokens[item.first].from..tokens[item.last].to;
                if let Some((_, address)) = foreign_address(text, range) {
                    found.foreign.push(address);
                }
            }
            Spot::FarCity => found.abroad = true,
            Spot::Used => (),
        }
    }
    if cache.len() > 20_000 {
        cache.clear();
    }
    let found = Arc::new(found);
    cache.insert(text.into(), found.clone());
    found
}

/// An explicit location field can rule out a local namesake even where
/// the atlas cannot supply coordinates. Ignore incidental words in prose.
pub(crate) fn explicit_foreign(value: &str) -> bool {
    let words = key_of(value);
    ATLAS.abroad.contains_key(&words)
        || ATLAS.far_cities.contains(&words)
        || value.contains(',') && !locate(value).foreign.is_empty()
}

/// The same text for "Köln", "Cologne, Germany" and "50667 Koeln"; `None` without a clear place.
pub fn canonical(location: &str) -> Option<String> {
    let found = locate(location);
    let mut names: Vec<_> = found
        .places
        .iter()
        .map(|p| match p[..] {
            [p] => Some(format!("{} {} {}", p.country, p.state, p.name)),
            _ => None,
        })
        .collect::<Option<_>>()?;
    names.sort();
    names.dedup();
    (!names.is_empty()).then(|| names.join("; "))
}

/// Preselect a comparison region only when the detected locations agree.
pub fn german_state(location: &str) -> Option<&'static str> {
    let found = locate(location);
    if found.abroad || !found.cantons.is_empty() {
        return None;
    }
    let mut state = None;
    let places = found.places.iter().flatten().map(|p| Area {
        country: p.country,
        state: p.state,
    });
    for area in places.chain(found.areas.iter().copied()) {
        if area.country != "DE" {
            return None;
        }
        if !area.state.is_empty() {
            if state.is_some_and(|s| area.state != s) {
                return None;
            }
            state = Some(area.state);
        }
    }
    state
}

/// One alternative of the wanted region.
pub struct Target {
    pub name: String,
    /// More than one: the name is ambiguous. None: an area or an unknown name.
    pub places: Places,
    area: Option<Area>,
    /// Bytes of the name in the region text.
    pub range: std::ops::Range<usize>,
    phrase: Term,
    foreign: Option<Foreign>,
}

impl Target {
    pub fn is_area(&self) -> bool {
        self.area.is_some()
    }

    /// Show the requested code even when a city has many different postal codes.
    pub fn describe(&self, p: &Place) -> String {
        if self.name.bytes().all(|b| b.is_ascii_digit()) {
            format!("{} · {}, {} ({})", p.name, self.name, p.state, p.country)
        } else {
            p.describe()
        }
    }

    pub fn choice(&self, p: &Place) -> String {
        if self.name.bytes().all(|b| b.is_ascii_digit())
            && self
                .places
                .iter()
                .filter(|q| q.country == p.country)
                .count()
                == 1
        {
            format!("{}-{}", p.country, self.name)
        } else {
            p.label()
        }
    }
}

/// Reads the region field. Comma-separated places are alternatives, countries and states
/// behind a place belong to it.
pub fn targets(region: &str) -> Vec<Target> {
    let (tokens, items, _) = scan(region, false);
    let target = |range: std::ops::Range<usize>, places, area| Target {
        name: region[range.clone()].into(),
        phrase: Term::phrase(&region[range.clone()]),
        foreign: None,
        places,
        area,
        range,
    };
    let mut out: Vec<Target> = Vec::new();
    for item in items {
        let range = tokens[item.first].from..tokens[item.last].to;
        match item.spot {
            Spot::Place(p, _) => out.push(target(range, settle(p, false), None)),
            Spot::Code(p) => out.push(target(range, settle(p, true), None)),
            Spot::Area(a) => out.push(target(range, vec![], Some(a))),
            Spot::Abroad => {
                if let Some((range, address)) = foreign_address(region, range) {
                    out.push(Target {
                        foreign: Some(address),
                        ..target(range, vec![], None)
                    });
                }
            }
            _ => (),
        }
    }
    // Names missing in the data are still compared as text.
    let known = |from: usize, to: usize| {
        let overlaps = |t: &Token| t.from < to && t.to > from;
        let words: Vec<_> = tokens.iter().filter(|t| overlaps(t)).collect();
        let area = |t: &&Token| ATLAS.areas.contains_key(&t.text);
        out.iter().any(|t| t.range.start < to && t.range.end > from)
            || (!words.is_empty() && words.iter().all(area))
            || ATLAS.areas.contains_key(&key_of(&region[from..to]))
    };
    let mut from = 0;
    let mut unknown = Vec::new();
    for part in region.split([',', ';', '\n']) {
        let start = from + (part.len() - part.trim_start().len());
        from += part.len() + 1;
        let end = start + part.trim().len();
        if end > start && !known(start, end) {
            unknown.push(target(start..end, vec![], None));
        }
    }
    out.extend(unknown);
    out.sort_by_key(|t| t.range.start);
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    /// `None`: the location is missing, unknown or too vague. Such jobs are never excluded.
    pub inside: Option<bool>,
    pub text: String,
}

/// The wanted region, prepared for many jobs.
pub struct Region {
    targets: Vec<Target>,
    km: u32,
    seen: RefCell<HashMap<String, Fit>>,
}

impl Region {
    /// `km` 0 compares names, states and countries only. `None` for an empty region.
    pub fn new(region: &str, km: u32) -> Option<Self> {
        let targets = targets(region);
        (!targets.is_empty()).then(|| Self {
            targets,
            km,
            seen: RefCell::default(),
        })
    }

    pub fn fit(&self, location: &str) -> Fit {
        if let Some(fit) = self.seen.borrow().get(location) {
            return fit.clone();
        }
        let fit = self.compare(location);
        self.seen.borrow_mut().insert(location.into(), fit.clone());
        fit
    }

    fn compare(&self, location: &str) -> Fit {
        let fit = |inside, text: String| Fit { inside, text };
        if location.trim().is_empty() {
            return fit(None, "Ort nicht angegeben".into());
        }
        let found = locate(location);
        let text = Text::heading(location);
        let mut unclear = false;
        let mut inside: Option<(f64, String)> = None;
        let mut nearest: Option<(f64, String)> = None;
        let keep = |best: &mut Option<(f64, String)>, km: f64, text: String| {
            if best.as_ref().is_none_or(|(old, _)| km < *old) {
                *best = Some((km, text));
            }
        };
        for target in &self.targets {
            if let Some(wanted) = &target.foreign {
                if found.foreign.iter().any(|address| wanted.accepts(address)) {
                    keep(
                        &mut inside,
                        0.,
                        tr_format!("Target region {}", "Zielregion {}", target.name),
                    );
                }
                continue;
            }
            let canton = ATLAS.areas.get(&key_of(&target.name));
            // A foreign qualifier can rule out a known namesake. Do not
            // restore it via the spelling fallback for unlisted locations.
            let phrase = (!found.abroad || (target.places.is_empty() && target.area.is_none()))
                && text.find(&target.phrase).is_some()
                && !canton.is_some_and(|a| found.cantons.contains(a));
            let hit = tr_format!("Target region {}", "Zielregion {}", target.name);
            if found.places.is_empty() && found.areas.is_empty() {
                if phrase {
                    keep(&mut inside, 0., hit);
                }
                continue;
            }
            for area in &found.areas {
                match target.area {
                    Some(wanted) if wanted.covers(area) => keep(&mut inside, 0., hit.clone()),
                    Some(wanted) => unclear |= area.covers(&wanted),
                    None if phrase => keep(&mut inside, 0., hit.clone()),
                    None => {
                        unclear |= target.places.iter().any(|t| {
                            area.holds(t)
                                || self.km > 0
                                    && ATLAS
                                        .places
                                        .iter()
                                        .any(|p| area.holds(p) && p.km(t) <= f64::from(self.km))
                        })
                    }
                }
            }
            for places in &found.places {
                let mut hits = 0;
                let mut best = target.places.is_empty().then(|| (0.5, hit.clone()));
                for p in places {
                    let Some((km, center)) = target
                        .places
                        .iter()
                        .map(|t| (t.km(p), t.name))
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                    else {
                        hits += usize::from(target.area.map_or(phrase, |a| a.holds(p)));
                        continue;
                    };
                    let near = if self.km > 0 {
                        km <= f64::from(self.km)
                    } else {
                        // Districts have their own coordinates.
                        km < 0.1 || (phrase && km < 30.)
                    };
                    let distance = tr_format!(
                        "{} · {km:.0} km from {center}",
                        "{} · {km:.0} km von {center}",
                        p.name
                    );
                    if !near {
                        keep(&mut nearest, km, distance);
                    } else {
                        hits += 1;
                        let text = if self.km > 0 && km >= 1. {
                            distance
                        } else {
                            hit.clone()
                        };
                        keep(&mut best, km, text);
                    }
                }
                // Of several namesakes only some fit.
                match best {
                    Some((km, text)) if hits == places.len() => keep(&mut inside, km, text),
                    _ => unclear |= hits > 0,
                }
            }
        }
        match (inside, nearest) {
            (Some((_, text)), _) => fit(Some(true), text),
            _ if unclear => fit(None, "Ort nicht eindeutig zugeordnet".into()),
            (_, Some((_, text))) if self.km > 0 => fit(Some(false), text),
            _ if !found.places.is_empty() || !found.areas.is_empty() || found.abroad => {
                fit(Some(false), "Zielregion nicht im Ort genannt".into())
            }
            _ if self.km > 0 => fit(None, "Ort nicht zugeordnet".into()),
            _ => fit(Some(false), "Zielregion nicht im Ort genannt".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(region: &str, km: u32, location: &str) -> Option<bool> {
        Region::new(region, km).unwrap().fit(location).inside
    }

    fn names(region: &str) -> Vec<String> {
        targets(region)
            .iter()
            .map(|t| match t.places[..] {
                [p] => p.describe(),
                [] if t.is_area() => format!("Fläche {}", t.name),
                _ => format!("{} {}", t.name, t.places.len()),
            })
            .collect()
    }

    #[test]
    fn radius_around_a_city() {
        for (location, expected) in [
            ("Leverkusen", Some(true)),
            ("Hürth, NRW", Some(true)),
            ("50354 Huerth", Some(true)),
            ("Cologne, Germany", Some(true)),
            ("Köln-Ehrenfeld", Some(true)),
            ("Berlin oder Köln", Some(true)),
            ("Berlin", Some(false)),
            ("Hamburg, Deutschland", Some(false)),
            ("Bayern", Some(false)),
            ("Wien, Österreich", Some(false)),
            ("London, UK", Some(false)),
            ("Vienna, VA, USA", Some(false)),
            // Too vague or unknown is not "outside".
            ("NRW", None),
            ("Deutschland", None),
            ("Remote", None),
            ("Musterhausen", None),
            ("", None),
        ] {
            assert_eq!(inside("Köln", 25, location), expected, "{location}");
        }
        let region = Region::new("Köln", 25).unwrap();
        assert_eq!(region.fit("Leverkusen").text, "Leverkusen · 13 km von Köln");
        assert!(region.fit("Berlin").text.ends_with("km von Köln"));
        assert_eq!(inside("Köln", 10, "Leverkusen"), Some(false));
        assert_eq!(inside("50667", 25, "Leverkusen"), Some(true));
        assert_eq!(inside("Basel", 25, "Lörrach"), Some(true));
        assert_eq!(inside("Berlin, Köln", 25, "Leverkusen"), Some(true));
    }

    #[test]
    fn foreign_qualifiers_never_reintroduce_a_namesake_or_remove_another_site() {
        for km in [0, 25] {
            assert_eq!(inside("Berlin", km, "Berlin, USA"), Some(false));
            assert_eq!(inside("Vienna", km, "Vienna, VA, USA"), Some(false));
            assert_eq!(inside("Paris", km, "Paris, France"), Some(true));
        }
        for location in ["Berlin / USA", "Berlin; USA", "Berlin oder USA"] {
            assert_eq!(inside("Potsdam", 50, location), Some(true), "{location}");
        }
    }

    #[test]
    fn a_foreign_country_qualifies_its_city_instead_of_widening_the_search() {
        for (wanted, included, excluded) in [
            ("Paris, France", "Paris, Frankreich", "Lyon, France"),
            (
                "Amsterdam, Niederlande",
                "Amsterdam, Netherlands",
                "Rotterdam, Niederlande",
            ),
            (
                "Berlin, USA",
                "Berlin, NH, United States",
                "Berlin, Deutschland",
            ),
            (
                "Vienna, VA, USA",
                "Vienna, VA, Vereinigte Staaten",
                "Vienna, WV, USA",
            ),
            ("Vienna, VA, USA", "Vienna, VA, US", "Vienna, Austria"),
            ("London, Kanada", "London, Canada", "London, UK"),
        ] {
            let places = targets(wanted);
            assert_eq!(places.len(), 1, "{wanted}");
            assert_eq!(&wanted[places[0].range.clone()], wanted);
            for km in [0, 25] {
                assert_eq!(
                    inside(wanted, km, included),
                    Some(true),
                    "{wanted}: {included}"
                );
                assert_eq!(
                    inside(wanted, km, excluded),
                    Some(false),
                    "{wanted}: {excluded}"
                );
            }
        }
        // The country must qualify the same address, not just another site.
        assert_eq!(
            inside("Berlin, USA", 0, "Berlin, DE; Boston, USA"),
            Some(false)
        );
        assert_eq!(inside("Berlin, USA", 0, "Berlin"), Some(false));
        assert_eq!(
            inside("Paris, France", 0, "Paris, USA; Lyon, France"),
            Some(false)
        );
    }

    #[test]
    fn empty_city_tokens_before_state_and_country_are_harmless() {
        for malformed in ["..., VA, USA", "-, NY, US", "🗺, NH, USA"] {
            assert_ne!(inside("Wien", 0, malformed), Some(true));
            let _ = targets(malformed);
        }
    }

    #[test]
    fn full_foreign_state_names_and_postcodes_do_not_resurrect_domestic_cities() {
        for (domestic, foreign, abbreviation) in [
            ("Wien", "Vienna, Virginia, USA", "Vienna, VA, US"),
            (
                "Berlin",
                "Berlin, New Hampshire, United States",
                "Berlin, NH, USA",
            ),
            ("Hamburg", "Hamburg, New York, USA", "Hamburg, NY, USA"),
            ("Wien", "Vienna, VA 22180, USA", "Vienna, VA, USA"),
            ("Berlin", "Berlin, NJ, USA", "Berlin, New Jersey, US"),
        ] {
            assert_ne!(inside(domestic, 0, foreign), Some(true), "{foreign}");
            assert!(canonical(foreign).is_none(), "{foreign}");
            assert_eq!(inside(foreign, 0, abbreviation), Some(true), "{foreign}");
            assert_eq!(targets(foreign).len(), 1);
            let mixed = format!("Köln, Deutschland; {foreign}");
            assert_eq!(inside("Köln", 0, &mixed), Some(true), "{mixed}");
            assert_eq!(inside(abbreviation, 0, &mixed), Some(true), "{mixed}");
        }
    }

    #[test]
    fn foreign_addresses_keep_their_own_boundaries_in_a_list() {
        let region = "Köln, NRW; Paris, Frankreich, Vienna, VA, USA; Basel, Schweiz";
        let places = targets(region);
        let names = places
            .iter()
            .map(|t| &region[t.range.clone()])
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            ["Köln", "Paris, Frankreich", "Vienna, VA, USA", "Basel"]
        );
        for name in ["Köln", "Paris, France", "Vienna, VA, USA", "Basel, CH"] {
            assert_eq!(inside(region, 0, name), Some(true), "{name}");
        }
        for name in ["Bonn", "Lyon, Frankreich", "Wien", "Boston, USA", "Zürich"] {
            assert_eq!(inside(region, 0, name), Some(false), "{name}");
        }
        assert_eq!(inside("Berlin; USA", 0, "Berlin"), Some(true));
        assert_eq!(inside("Köln, Berlin", 0, "Berlin"), Some(true));
        assert_eq!(inside("Paris", 0, "Paris, France"), Some(true));
    }

    #[test]
    fn separate_locations_keep_small_towns() {
        for separator in [
            " oder ", " und ", " AND ", " or ", " - ", " – ", ", ", "; ", " / ", " | ",
        ] {
            for location in [
                format!("Berlin{separator}Leverkusen"),
                format!("Leverkusen{separator}Berlin"),
            ] {
                assert_eq!(inside("Köln", 25, &location), Some(true), "{location}");
                assert_eq!(inside("Berlin", 10, &location), Some(true), "{location}");
                assert_eq!(inside("Hamburg", 25, &location), Some(false), "{location}");
            }
        }
        // Both smaller names also have namesakes. The location must remain available.
        assert_eq!(inside("Rosenheim", 1, "München und Rosenheim"), Some(true));
        assert_eq!(inside("Hürth", 1, "Köln und Hürth"), Some(true));
        assert_eq!(inside("Potsdam", 5, "Berlin - Potsdam"), Some(true));
        assert_eq!(inside("Frankfurt am Main", 25, "Frankfurt oder Köln"), None);
        assert_eq!(
            inside("Frankfurt (Oder)", 25, "Frankfurt (Oder) und Köln"),
            Some(true)
        );
        assert_eq!(canonical("Köln-Ehrenfeld"), canonical("Köln"));
    }

    #[test]
    fn separate_postal_codes_and_cities_are_both_searchable() {
        for separator in [", ", "; ", " / ", " | ", " - ", " – ", " und ", " oder "] {
            let places = format!("50667{separator}Berlin");
            for km in [0, 25] {
                assert_eq!(inside("Köln", km, &places), Some(true), "{places}");
                assert_eq!(inside("Berlin", km, &places), Some(true), "{places}");
                assert_eq!(inside("Hamburg", km, &places), Some(false), "{places}");
                assert_eq!(inside(&places, km, "Köln"), Some(true), "{places}");
                assert_eq!(inside(&places, km, "Berlin"), Some(true), "{places}");
            }
            assert_eq!(canonical(&places), canonical("Köln; Berlin"), "{places}");
        }
        // Keep the country qualification of the postal code in a list.
        let places = "AT-1010; Berlin";
        assert_eq!(inside("Wien", 25, places), Some(true));
        assert_eq!(inside("Lausanne", 25, places), Some(false));
        // A postal code within the same address still resolves a namesake.
        assert_eq!(
            inside("Frankfurt (Oder)", 25, "15230 Frankfurt"),
            Some(true)
        );
        assert_eq!(
            inside("Frankfurt am Main", 25, "15230 Frankfurt"),
            Some(false)
        );
    }

    #[test]
    fn swiss_postcodes_and_canton_suffixes_resolve_namesakes() {
        for (code, full, other) in [
            ("5610", "Wohlen AG", "Wohlen b. Bern"),
            ("5734", "Reinach AG", "Reinach BL"),
            ("5033", "Buchs AG", "Buchs SG"),
            ("5113", "Holderbank AG", "Holderbank SO"),
        ] {
            let short = full.strip_suffix(" AG").unwrap();
            let expected = Some(format!("CH Aargau {full}"));
            for value in [
                full.to_owned(),
                format!("CH-{code}"),
                format!("{code} {short}"),
                format!("{short} {code}"),
                format!("{code} {full}"),
                format!("{full} {code}"),
                format!("{short}, Aargau"),
            ] {
                assert_eq!(canonical(&value), expected, "{value}");
                assert_eq!(inside(full, 0, &value), Some(true), "{value}");
                assert_eq!(inside(other, 0, &value), Some(false), "{value}");
            }
        }
        let mut choices: Vec<_> = targets("Buchs")[0].places.iter().map(|p| p.name).collect();
        choices.sort();
        assert_eq!(choices, ["Buchs AG", "Buchs LU", "Buchs SG", "Buchs ZH"]);
        assert_eq!(canonical("Buchs"), None);
        assert_eq!(inside("Buchs AG", 1, "Buchs"), None);
        assert_eq!(inside("Buchs AG", 1, "Buchs ZH"), Some(false));
        assert_eq!(inside("Buchs AG", 1, "Buchs, AG"), Some(true));
        assert_eq!(inside("Salzburg", 10, "Buchs AG 5033"), Some(false));
        assert_eq!(inside("Salzburg", 10, "Buchs AG; AT-5033"), Some(true));
        assert_eq!(inside("Buchs AG", 10, "AT-5033"), Some(false));
    }

    #[test]
    fn geographic_names_keep_administrative_endings_but_not_corporate_postcodes() {
        for (country, name, code) in [
            ("DE", "Freiamt", "79348"),
            ("DE", "Freigericht", "63579"),
            ("DE", "Linsengericht", "63589"),
            ("DE", "Hohenkammer", "85411"),
            ("DE", "Maikammer", "67487"),
            ("AT", "Kammer", "4861"),
            ("AT", "Hofamt Priel", "3681"),
            ("AT", "Gerichtsberg", "3170"),
            ("CH", "Hindelbank", "3324"),
        ] {
            let address = format!("{country}-{code} {name}");
            let target = targets(&address);
            assert_eq!(target.len(), 1, "{address}");
            let [place] = target[0].places.as_slice() else {
                panic!("{address}")
            };
            assert_eq!((place.country, place.name), (country, name), "{address}");
            assert!(place.codes.split(',').any(|c| c == code), "{address}");
        }
        for name in [
            "Zofingen Ringier AG",
            "BARMER",
            "Amazon",
            "BMW",
            "Bosch",
            "Siemens",
            "Auswärtiges Amt",
            "Finanzamt",
            "Amtsgericht",
        ] {
            assert!(named(&key_of(name)).is_empty(), "{name}");
        }
        for code in ["90290", "04350", "77813", "76181"] {
            assert!(!ATLAS.codes.contains_key(code), "{code}");
        }
        assert_eq!(canonical("Beispielfirma AG"), None);
    }

    #[test]
    fn local_postal_codes_and_distances_use_the_embedded_atlas() {
        // Cross-check the offline lookup against the records shipped in the executable.
        let mut data = String::new();
        zip::ZipArchive::new(Cursor::new(include_bytes!("../data/places.zip")))
            .unwrap()
            .by_index(0)
            .unwrap()
            .read_to_string(&mut data)
            .unwrap();
        for (region, code, country, city) in [
            ("50667", "50667", "DE", "Köln"),
            ("AT-1010", "1010", "AT", "Wien"),
            ("CH-8001", "8001", "CH", "Zürich"),
        ] {
            let places = targets(region);
            let [p] = places[0].places.as_slice() else {
                panic!("{region}")
            };
            assert_eq!(p.country, country);
            assert!(p.name.starts_with(city));
            let record = format!(
                "{country}|{}|{}|{:.3}|{:.3}|",
                p.name, p.state, p.at.0, p.at.1
            );
            assert!(
                data.lines().any(|line| line
                    .strip_prefix(&record)
                    .is_some_and(|codes| codes.split(',').any(|c| c == code))),
                "{record}"
            );
            assert_eq!(inside(region, 25, city), Some(true));
            assert_eq!(inside(region, 25, "Berlin"), Some(false));
        }
        let region = Region::new("50667", 25).unwrap();
        assert_eq!(region.fit("Leverkusen").text, "Leverkusen · 13 km von Köln");
    }

    #[test]
    fn shared_postal_codes_keep_every_country_until_chosen() {
        for (&code, ids) in &ATLAS.codes {
            let countries: std::collections::BTreeSet<_> =
                ids.iter().map(|&i| ATLAS.places[i].country).collect();
            if countries.len() > 1 {
                let found = targets(code);
                assert_eq!(found.len(), 1, "{code}");
                let shown = found[0]
                    .places
                    .iter()
                    .map(|p| p.country)
                    .collect::<std::collections::BTreeSet<_>>();
                assert_eq!(shown, countries, "{code}");
            }
        }
        for (code, austria, switzerland) in [
            ("1010", "Wien", "Lausanne"),
            ("1200", "Wien", "Genève"),
            ("4020", "Linz", "Basel"),
            ("8010", "Graz", "Zürich"),
        ] {
            let t = &targets(code)[0];
            assert_eq!(t.places.len(), 2);
            for (country, name, other) in
                [("AT", austria, switzerland), ("CH", switzerland, austria)]
            {
                let p = t.places.iter().find(|p| p.country == country).unwrap();
                assert!(p.name.starts_with(name), "{code} {}", p.name);
                let choice = t.choice(p);
                assert_eq!(choice, format!("{country}-{code}"));
                assert_eq!(inside(&choice, 25, name), Some(true), "{choice} {name}");
                assert_eq!(inside(&choice, 25, other), Some(false), "{choice} {other}");
                assert_eq!(inside(&choice, 25, code), None, "{choice}");
            }
        }
        assert_eq!(inside("1010 Wien", 25, "Lausanne"), Some(false));
        assert_eq!(inside("1010, Österreich", 25, "Wien"), Some(true));
        assert_eq!(inside("1010, Schweiz", 25, "Lausanne"), Some(true));
    }

    #[test]
    fn country_qualifiers_belong_to_their_own_address_in_cross_border_lists() {
        for places in [
            "CH-1010; AT-4020",
            "AT-4020; CH-1010",
            "CH-1010, AT-4020",
            "Schweiz 1010 / Österreich 4020",
            "1010, Schweiz; 4020, Österreich",
            "4020, Österreich oder 1010, Schweiz",
            "1010, Schweiz, 4020, Österreich",
            "Österreich, 4020, Schweiz, 1010",
        ] {
            assert_eq!(targets(places).len(), 2, "{places}");
            assert_eq!(
                canonical(places),
                canonical("Lausanne; AT-4020"),
                "{places}"
            );
            for (city, matched) in [
                ("Lausanne", true),
                ("Linz", true),
                ("Basel", false),
                ("Wien", false),
            ] {
                for km in [0, 25] {
                    assert_eq!(inside(city, km, places), Some(matched), "{city}: {places}");
                    assert_eq!(inside(places, km, city), Some(matched), "{places}: {city}");
                }
            }
        }
        // A single trailing country qualifies both locations as before.
        for places in ["1010, 4020, Österreich", "1010 / 4020, Österreich"] {
            for city in ["Wien", "Linz"] {
                assert_eq!(inside(city, 25, places), Some(true), "{city}: {places}");
                assert_eq!(inside(places, 25, city), Some(true), "{places}: {city}");
            }
            assert_eq!(inside("Basel", 25, places), Some(false));
            assert_eq!(inside("Lausanne", 25, places), Some(false));
        }
        // No country was chosen for the address in the middle.
        assert_eq!(inside("Basel", 25, "CH-1010; 4020; AT-8010"), None);
    }

    #[test]
    fn countries_and_states_qualify_or_stand_alone() {
        // The country belongs to Köln and is no second alternative.
        for region in ["Köln, DE", "Köln, NRW, Deutschland", "DE-Köln"] {
            assert_eq!(inside(region, 0, "Berlin, Deutschland"), Some(false));
            assert_eq!(inside(region, 0, "50667 Koeln, Germany"), Some(true));
        }
        for (region, location, expected) in [
            ("NRW", "Bonn", true),
            ("Nordrhein-Westfalen", "Bonn, Deutschland", true),
            ("NRW", "Mainz", false),
            ("Sachsen", "Halle, Sachsen-Anhalt", false),
            ("Sachsen", "Sachsen-Anhalt", false),
            ("Bayern, Berlin", "Berlin", true),
            ("Bayern, Berlin", "Nürnberg", true),
            ("Deutschland", "Berlin", true),
            ("Deutschland", "Bern", false),
            ("Schweiz", "Winterthur, ZH", true),
            ("DACH", "Graz", true),
            ("D-A-CH", "Berlin", true),
            ("Kanton Zürich", "Winterthur", true),
            ("Zürich", "Winterthur, Zürich, Schweiz", false),
            ("Brandenburg", "Potsdam", true),
            ("Essen", "Hessen", false),
            ("Halle, NRW", "Halle (Saale), Sachsen-Anhalt", false),
            ("Paris", "Paris, France", true),
            ("Paris", "Berlin", false),
        ] {
            assert_eq!(
                inside(region, 0, location),
                Some(expected),
                "{region} {location}"
            );
        }
        assert_eq!(inside("Köln", 0, "Deutschland"), None);
    }

    #[test]
    fn both_languages_name_the_same_place() {
        for (a, b) in [
            ("Köln", "Cologne"),
            ("München", "Munich, Germany"),
            ("Wien", "Vienna"),
            ("Zürich", "Zurich, Switzerland"),
            ("Genf", "Geneva"),
            ("Genève", "Genf"),
            ("Nürnberg", "Nuremberg"),
            ("Hannover", "Hanover"),
            ("Braunschweig", "Brunswick"),
            ("St. Gallen", "Sankt Gallen"),
            ("Biel", "Bienne"),
            ("Frankfurt am Main", "Frankfurt a.M."),
            ("Frankfurt am Main", "Frankfurt/Main"),
            ("Freiburg i. Br.", "Freiburg im Breisgau"),
        ] {
            assert_eq!(inside(a, 0, b), Some(true), "{a} {b}");
            assert_eq!(inside(b, 0, a), Some(true), "{b} {a}");
            assert_eq!(canonical(a), canonical(b), "{a} {b}");
        }
        assert_eq!(
            inside("Frankfurt am Main", 0, "Frankfurt (Oder)"),
            Some(false)
        );
        assert_eq!(inside("Frankfurt am Main", 0, "Frankfurt"), None);
        assert_eq!(canonical("Frankfurt"), None);
        assert_eq!(canonical("Remote"), None);
    }

    #[test]
    fn comparison_needs_one_german_state() {
        for place in [
            "Köln, DE",
            "50667 Köln",
            "Cologne, Germany",
            "Bonn / Düsseldorf",
            "NRW",
        ] {
            assert_eq!(german_state(place), Some("Nordrhein-Westfalen"), "{place}");
        }
        assert_eq!(german_state("Berlin"), Some("Berlin"));
        assert_eq!(german_state("München"), Some("Bayern"));
        for place in [
            "",
            "Remote",
            "Deutschland",
            "Bern",
            "Vienna",
            "Berlin, USA",
            "Köln / Hamburg",
            "Zürich / München",
        ] {
            assert_eq!(german_state(place), None, "{place}");
        }
    }

    #[test]
    fn short_names_prefer_the_city_and_ask_when_unclear() {
        for (region, expected) in [
            ("Frankfurt am Main", "Frankfurt am Main · 60306, Hessen"),
            ("Frankfurt (Oder)", "Frankfurt (Oder) · 15230, Brandenburg"),
            (
                "Freiburg",
                "Freiburg im Breisgau · 79098, Baden-Württemberg",
            ),
            ("Freiburg, Schweiz", "Fribourg · 1700, Freiburg"),
            ("Halle (Westf.), NRW", "Halle · 33790, Nordrhein-Westfalen"),
            ("Halle", "Halle · 06108, Sachsen-Anhalt"),
            ("Bayern", "Fläche Bayern"),
        ] {
            assert_eq!(names(region), [expected], "{region}");
        }
        let frankfurt = targets("Frankfurt");
        assert_eq!(frankfurt.len(), 1);
        let choices: Vec<_> = frankfurt[0].places.iter().map(|p| p.label()).collect();
        assert_eq!(choices, ["Frankfurt am Main", "Frankfurt (Oder)"]);
        assert_eq!(
            names("Frankfurt, Hessen"),
            ["Frankfurt am Main · 60306, Hessen"]
        );
        assert_eq!(
            names("15230 Frankfurt"),
            ["Frankfurt (Oder) · 15230, Brandenburg"]
        );
        assert_eq!(names("Köln, Bonn").len(), 2);
        let unclear = targets("Köln, Neustadt");
        assert!(unclear[1].places.len() > 3);
        assert_eq!(&"Köln, Neustadt"[unclear[1].range.clone()], "Neustadt");
        // Every offered candidate leads back to itself.
        for p in &unclear[1].places {
            let found = targets(&p.label());
            assert!(
                matches!(found[0].places[..], [q] if std::ptr::eq(*p, q)),
                "{}",
                p.label()
            );
        }
        // A job in an ambiguous place is neither in nor out.
        assert_eq!(inside("Linz am Rhein", 50, "Neustadt"), None);
    }
}
