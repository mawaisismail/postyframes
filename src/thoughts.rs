use crate::lang::close_script;
use crate::page::shown;
use scraper::{ElementRef, Html, Node};

pub const OPENING: f64 = 14.0;
pub const SCENE: f64 = 10.0;
pub const SOLE: f64 = 18.0;

const BLOCKS: [&str; 37] = [
    "address", "article", "aside", "blockquote", "body", "button", "center", "dd", "details", "div", "dl", "dt", "fieldset", "figcaption", "figure", "footer", "form", "h1", "h2", "h3", "h4", "h5", "h6", "header", "hr", "li", "main", "nav", "ol", "p",
    "pre", "section", "summary", "table", "td", "th", "ul",
];
const MONTHS: [&[&str]; 12] = [
    &["january", "jan", "januar", "jänner", "janvier", "janv", "enero", "ene", "gennaio", "gen", "janeiro", "januari"],
    &["february", "feb", "februar", "février", "févr", "febrero", "febbraio", "fevereiro", "fev", "februari"],
    &["march", "mar", "märz", "mars", "marzo", "março", "maart", "mrt"],
    &["april", "apr", "avril", "avr", "abril", "abr", "aprile"],
    &["may", "mai", "mayo", "maggio", "mag", "maio", "mei"],
    &["june", "jun", "juni", "juin", "junio", "giugno", "giu", "junho"],
    &["july", "jul", "juli", "juillet", "juil", "julio", "luglio", "lug", "julho"],
    &["august", "aug", "août", "agosto", "ago", "augustus"],
    &["september", "sept", "sep", "septembre", "septiembre", "settembre", "set", "setembro"],
    &["october", "oct", "oktober", "okt", "octobre", "octubre", "ottobre", "ott", "outubro", "out"],
    &["november", "nov", "novembre", "noviembre", "novembro"],
    &["december", "dec", "dezember", "dez", "décembre", "déc", "diciembre", "dic", "dicembre", "dezembro"],
];

#[derive(Clone, Debug)]
pub struct Said {
    pub text: String,
    pub level: u8,
    pub node: ego_tree::NodeId,
    pub date: String,
    pub at: usize,
    pub answers: bool,
}

pub struct Page {
    pub list: Vec<Said>,
    pub heads: Vec<(usize, u8, String)>,
    pub when: Option<String>,
    pub loose: Vec<String>,
    pub phrase: Option<String>,
    pub tied: Vec<Said>,
    pub facts: Vec<Said>,
    pub newest: Option<(usize, ego_tree::NodeId, String, String)>,
    pub rows: Vec<Row>,
    pub text: String,
    pub lines: Vec<String>,
    pub blocks: usize,
    pub words: usize,
    pub links: usize,
}

pub struct Row {
    pub at: usize,
    pub lead: String,
    pub items: Vec<String>,
    pub of: usize,
}

impl Row {
    pub fn says(&self) -> String {
        format!("{}: {}", self.lead, self.items.join(", "))
    }
}

struct Block<'a> {
    on: ElementRef<'a>,
    text: String,
    level: u8,
    linked: bool,
}

pub fn size(text: &str) -> f64 {
    let close = text.chars().filter(|c| close_script(*c) && c.is_alphanumeric()).count() as f64;
    let open: String = text.chars().map(|c| if close_script(c) { ' ' } else { c }).collect();
    let words = open.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count() as f64;
    let letters = open.chars().filter(|c| c.is_alphanumeric()).count() as f64;
    close * 0.6 + words.max(letters / 7.0)
}

fn ends(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '。' | '！' | '？' | '۔' | '؟' | '।')
}

pub fn sentences(text: &str) -> Vec<String> {
    let short = ["dr", "mr", "mrs", "ms", "st", "no", "nr", "vs", "inc", "ltd", "etc", "e.g", "i.e", "z.b", "d.h", "u.a", "bzw", "ca", "prof", "approx", "sr", "sra", "p.ej", "vol", "ed", "av", "ave", "str", "rd", "blvd", "tel", "bd", "jr"];
    let mut out: Vec<String> = vec![];
    let mut from = 0;
    for (i, c) in text.char_indices().filter(|x| ends(x.1)) {
        let end = i + c.len_utf8();
        let rest = &text[end..];
        if rest.starts_with(|c: char| ends(c) || matches!(c, '\'' | ')' | '’' | '」' | '』')) {
            continue;
        }
        if c.is_ascii() && !rest.is_empty() && !rest.starts_with(' ') {
            continue;
        }
        let before = text[from..i].rsplit([' ', '(']).next().unwrap_or("").to_lowercase();
        let next = rest.trim_start().chars().next();
        if c == '.' && !rest.is_empty() && (short.contains(&before.as_str()) || before.chars().count() == 1 && before.chars().all(char::is_alphabetic) || before.chars().all(|c| c.is_ascii_digit()) && !before.is_empty() && next.is_some_and(char::is_alphabetic) && size(&text[from..end]) < 2.0 || next.is_some_and(char::is_lowercase)) {
            continue;
        }
        if c == '!' && next.is_some_and(|n| n.is_lowercase() || n.is_ascii_digit()) {
            continue;
        }
        out.push(text[from..end].trim().to_string());
        from = end;
    }
    out.push(text[from..].trim().to_string());
    out.retain(|s| s.chars().any(char::is_alphanumeric));
    out
}

fn odd(s: &str) -> bool {
    s.chars().zip(s.chars().skip(1)).any(|(a, b)| matches!(a, 'Â' | 'Ã') && ('\u{80}'..='\u{bf}').contains(&b) || a == 'â' && b == '€')
}

pub fn mended(text: &str) -> String {
    let high = ['€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ'];
    let byte = |c: char| u8::try_from(c as u32).ok().or_else(|| high.iter().position(|h| *h == c).map(|i| i as u8 + 0x80));
    let bytes: Option<Vec<u8>> = text.chars().map(byte).collect();
    bytes.filter(|_| !text.is_ascii()).and_then(|b| String::from_utf8(b).ok()).filter(|t| !odd(t)).unwrap_or_else(|| text.to_string())
}

fn hanging(s: &str) -> bool {
    let low = s.to_lowercase();
    let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let Some(first) = words.first() else { return false };
    let opens = [
        "ob", "weil", "wenn", "obwohl", "damit", "falls", "nachdem", "bevor", "indem", "sodass", "if", "although", "unless", "whether", "while", "puisque", "quoique", "lorsque", "aunque", "porque", "sebbene", "poiché", "embora", "omdat", "hoewel", "terwijl",
    ];
    let acts = ["haben", "hat", "sind", "ist", "wollen", "will", "können", "kann", "werden", "wird", "müssen", "muss", "sollen", "soll", "möchten", "möchte"];
    let relative = ["der", "die", "das"].contains(first) && !s.contains(',') && words.len() > 2 && acts.contains(&words[words.len() - 1]) && !words[..words.len() - 1].iter().any(|w| acts.contains(w));
    *first == "dass" || opens.contains(first) && !s.contains(',') || relative
}

fn points_back(s: &str) -> bool {
    let low = s.to_lowercase();
    let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let points = [
        "this", "these", "such", "cet", "cette", "ces", "dies", "diese", "dieser", "dieses", "diesem", "diesen", "solche", "solcher", "solches", "questo", "questa", "questi", "queste", "estos", "estas", "deze",
    ];
    let known = [
        "as", "year", "years", "week", "weekend", "month", "season", "summer", "winter", "spring", "autumn", "fall", "christmas", "morning", "evening", "page", "site", "website", "world", "planet", "année", "semaine", "mois", "saison", "été", "hiver", "printemps", "automne", "jahr", "jahres", "jahrs", "woche", "wochenende", "monat", "sommer", "herbst", "frühling", "seite", "welt", "anno", "settimana", "mese",
        "stagione", "estate", "inverno", "pagina", "sito", "semanas", "días", "maand", "zomer",
    ];
    (0..words.len()).any(|i| points.contains(&words[i]) && words.get(i + 1).is_none_or(|n| !known.contains(n) && !words[..i].contains(n)))
}

fn keywords(s: &str) -> bool {
    let bits: Vec<&str> = s.split([',', '،']).map(str::trim).filter(|b| !b.is_empty()).collect();
    let joins = ["and", "or", "und", "oder", "et", "ou", "y", "e", "o", "en", "of", "&"];
    let count: usize = bits.iter().map(|b| b.split(' ').count()).sum();
    bits.len() > 4 && count <= bits.len() * 2 && !s.ends_with(ends) && !s.split(' ').any(|w| joins.contains(&w.to_lowercase().as_str()))
}

pub fn stance(s: &str) -> bool {
    let low = s.to_lowercase();
    let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let land = |w: &str| ["ukrain", "russ", "israel", "isra", "gaza", "palest", "palästin", "iran", "syri", "tibet", "taiwan", "hamas", "putin"].iter().any(|k| w.starts_with(k)) && w != "russet";
    let matter = |w: &str| ["war", "peace", "krieg", "frieden", "guerre", "paix", "guerra", "paz", "pace", "oorlog", "vrede"].contains(&w);
    let side = |w: &str| {
        ["stand", "stands", "support", "supports", "solidarity", "condemn", "condemns", "boycott", "stehen", "steht", "unterstützen", "solidarität", "verurteilen", "soutien", "soutenons", "solidarité", "solidaires", "apoyamos", "solidaridad", "sosteniamo", "solidarietà", "apoiamos", "solidariedade", "steunen"].contains(&w)
    };
    let set = words.iter().any(|w| side(w)) && words.iter().any(|w| land(w) || matter(w));
    set || words.windows(2).any(|w| matches!(w[0], "free" | "against" | "gegen" | "contre" | "contra" | "contro" | "stop") && land(w[1])) || ["stop the war", "no to war", "nein zum krieg", "non à la guerre", "no a la guerra", "no alla guerra"].iter().any(|k| low.contains(k))
}

fn split(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

pub fn model(s: &str) -> bool {
    let bits: Vec<&str> = s.split(' ').collect();
    (1..bits.len()).any(|i| {
        let number = bits[i].trim_end_matches(['+', ')', '.', '!']);
        let ends = i + 1 == bits.len() || bits[i].ends_with(')');
        let before = bits[i - 1].trim_start_matches('(');
        let year = number.len() == 4 && (number.starts_with("19") || number.starts_with("20"));
        ends && !year && !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) && before.starts_with(char::is_uppercase)
    })
}

pub fn bare(s: &str) -> bool {
    let words = split(s);
    words.len() == 2 && words[0] != "start" && ["here", "hier", "ici", "qui", "aquí", "aqui"].contains(&words[1].as_str())
}

pub fn contact(s: &str) -> bool {
    if ["開館", "休館", "閉館", "営業時間", "開場時間", "开放时间", "营业时间", "開放時間", "營業時間", "운영시간", "영업시간"].iter().any(|k| s.contains(k)) {
        return true;
    }
    let words = split(s);
    let has = |any: &[&str]| words.iter().any(|w| any.contains(&w.as_str()));
    let open = has(&["open", "opening", "closed", "hours", "geöffnet", "öffnungszeiten", "geschlossen", "ouvert", "ouverts", "fermé", "horaires", "aperto", "aperti", "chiuso", "orari", "abierto", "abiertos", "cerrado", "horario", "aberto", "fechado", "geopend", "gesloten"]);
    let days = [
        "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "mon", "tue", "wed", "thu", "fri", "sat", "sun", "montag", "dienstag", "mittwoch", "donnerstag", "freitag", "samstag", "sonntag", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche", "lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica", "lunes", "martes", "miércoles", "jueves",
        "viernes", "sábado", "domingo", "maandag", "dinsdag", "woensdag", "donderdag", "vrijdag", "zaterdag", "zondag", "appointment", "uhr", "am", "pm",
    ];
    let clock = s.split_whitespace().any(|w| w.trim_matches(|c: char| !c.is_ascii_digit()).split_once([':', 'h']).is_some_and(|(a, b)| a.len() < 3 && b.len() == 2 && (a.to_string() + b).chars().all(|c| c.is_ascii_digit())));
    let mut run = 0;
    let phone = s.chars().any(|c| {
        run = if c.is_ascii_digit() { run + 1 } else if matches!(c, ' ' | '-' | '(' | ')' | '/' | '.' | '+' | '\u{a0}') { run } else { 0 };
        run > 8
    });
    phone || open && (clock || has(&days))
}

pub fn calls(s: &str) -> bool {
    let words = split(s);
    let first = words.first().map(String::as_str).unwrap_or("");
    let two = words.iter().take(2).cloned().collect::<Vec<_>>().join(" ");
    let one = [
        "book", "call", "order", "download", "browse", "view", "explore", "enquire", "register", "subscribe", "donate", "reserve", "schedule", "buying", "choosing", "finding", "understanding", "réservez", "découvrez", "commandez", "appelez", "contactez", "prenota", "prenotate", "scopri", "scoprite", "chiama", "reserva", "descubre", "llama", "boek", "bestel", "ontdek", "buchen", "entdecken", "bestellen",
    ];
    let pairs = ["see some", "see our", "shop our", "shop the", "shop now", "visit our", "find out", "get in", "talk to", "speak to", "meet our", "meet the", "find us", "how to", "jetzt buchen", "jetzt bestellen", "rufen sie", "unsere öffnungszeiten"];
    words.len() <= 9 && (one.contains(&first) && words.len() <= 7 || pairs.contains(&two.as_str()) || words.join(" ").starts_with("find your way"))
}

pub fn greets(s: &str, name: &str) -> bool {
    let bare = |t: &str| split(t).into_iter().filter(|w| !["the", "der", "die", "das", "la", "le", "les", "el", "il", "our", "website", "site", "online", "shop", "store", "homepage"].contains(&w.as_str())).collect::<Vec<_>>();
    let words = split(s);
    let to = words.first().is_some_and(|w| ["welcome", "willkommen", "bienvenue", "benvenuti", "bienvenidos", "welkom", "bem"].contains(&w.as_str()));
    let own = bare(name);
    let more = bare(s).into_iter().skip(1).filter(|w| !own.contains(w) && !["to", "at", "in", "bei", "im", "à", "chez", "au", "a", "al", "vindo", "vindos", "bij"].contains(&w.as_str())).count();
    to && more < 2
}

pub fn this_year() -> i64 {
    1970 + std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) / 31_556_952
}

pub fn today() -> i64 {
    day_of(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) / 86_400)
}

fn day_of(since: i64) -> i64 {
    let days = since + 719_468;
    let of = days % 146_097;
    let year = (of - of / 1460 + of / 36_524 - of / 146_096) / 365;
    let day = of - (365 * year + year / 4 - year / 100);
    let m = (5 * day + 2) / 153;
    let (month, d) = (if m < 10 { m + 3 } else { m - 9 }, day - (153 * m + 2) / 5 + 1);
    (days / 146_097 * 400 + year + i64::from(month < 3)) * 372 + (month - 1) * 31 + d
}

pub fn logo_date(says: &str, title: &str, page: &str, today: i64) -> Option<String> {
    let (day, at) = date(says)?;
    let year = &says[at].split(|c: char| !c.is_ascii_digit()).find(|w| w.len() == 4)?.to_string();
    let confirmed = [title, page].iter().any(|t| t.split(|c: char| !c.is_alphanumeric()).any(|w| w == year));
    term(says).filter(|_| confirmed && day >= today)
}

fn unnumbered(s: &str) -> &str {
    let mark = |w: &str| w.strip_suffix(['.', ')', ':']).is_some_and(|n| !n.is_empty() && (n.len() < 3 && n.chars().all(|c| c.is_ascii_digit()) || n.len() < 6 && n.chars().all(|c| matches!(c, 'I' | 'V' | 'X'))));
    s.split_once(' ').filter(|(a, _)| mark(a)).map_or(s, |(_, b)| b.trim())
}

fn counted(s: &str) -> Vec<usize> {
    let names = ["six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    split(s).iter().filter_map(|w| names.iter().position(|n| n == w).map(|i| i + 6).or_else(|| w.parse().ok())).collect()
}

fn rows(found: &[Block]) -> Vec<Row> {
    let heads: Vec<usize> = (0..found.len()).filter(|i| found[*i].level > 0).collect();
    let mut out = vec![];
    for (k, pair) in heads.windows(2).enumerate() {
        let (top, level) = (&found[pair[0]], found[pair[1]].level);
        if top.level >= level { continue }
        let own: Vec<usize> = heads[k + 1..].iter().copied().take_while(|i| found[*i].level >= level).filter(|i| found[*i].level == level).collect();
        let private = |s: &str| ["cookie", "privacy", "datenschutz", "privacidad", "confidential"].iter().any(|k| s.to_lowercase().contains(k));
        let items: Vec<String> = own.iter().map(|i| unnumbered(&found[*i].text).to_string()).collect();
        let told = own.iter().all(|i| found.get(i + 1).is_some_and(|n| n.level != level && n.text.split(' ').count() > 3));
        let short = items.iter().enumerate().all(|(i, s)| s.split(' ').count() <= 3 && s.chars().filter(|c| c.is_alphabetic()).count() > 2 && !s.ends_with(ends) && !s.contains(['?', '@', ':']) && !private(s) && !desk(s) && !contact(s) && !items[..i].contains(s));
        let lead = top.text.trim_end_matches(':').trim();
        let fair = (2..=5).contains(&lead.split(' ').count()) && !lead.ends_with(ends) && !lead.contains(['?', '@', ':', '|', '…']) && !lead.ends_with("...") && !act(lead) && !calls(lead) && !invites(lead) && !contact(lead);
        let few = (3..=5).contains(&items.len()) && top.level > 1;
        let many = items.len() > 5 && counted(lead).contains(&items.len());
        if told && short && fair && (few || many) {
            let of = items.len();
            out.push(Row { at: own[0], lead: lead.to_string(), items: items.into_iter().take(if of > 5 { 4 } else { 5 }).collect(), of });
        }
    }
    out
}

pub fn recap(s: &str) -> bool {
    let low = s.to_lowercase();
    ["wrap-up", "wrap up", "recap", "looking back", "year in review", "rückblick", "nachlese", "rétrospective de l", "terugblik"].iter().any(|k| low.contains(k))
}

pub fn past(s: &str, now: i64) -> bool {
    let words = split(s);
    let founding = words.iter().any(|w| ["since", "founded", "established", "opened", "started", "began", "seit", "gegründet", "depuis", "fondée", "fondé", "dal", "fondata", "desde", "fundada", "sinds"].contains(&w.as_str()));
    let year = |w: &String| w.len() == 4 && w.parse::<i64>().is_ok_and(|y| (1950..now).contains(&y));
    !founding && (1..words.len()).any(|i| year(&words[i]) && words[i.saturating_sub(2)..i].iter().any(|w| MONTHS.iter().any(|m| m.contains(&w.as_str()))))
}

fn editions(s: &str) -> Vec<u32> {
    let order = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"];
    let words = split(s);
    (1..words.len())
        .filter(|i| matches!(words[*i].as_str(), "ed" | "edition"))
        .filter_map(|i| {
            let w = &words[i - 1];
            order.iter().position(|o| o == w).map(|n| n as u32 + 1).or_else(|| ["st", "nd", "rd", "th"].iter().find_map(|e| w.strip_suffix(e)).and_then(|n| n.parse().ok()))
        })
        .collect()
}

pub struct Known {
    edition: u32,
    coming: i64,
}

pub fn known(page: &str, now: i64) -> Known {
    let words = split(page);
    let month = |w: &String| MONTHS.iter().any(|m| m.contains(&w.as_str()));
    let coming = (1..words.len()).filter(|i| words[i.saturating_sub(2)..*i].iter().any(month)).filter_map(|i| words[i].parse::<i64>().ok()).filter(|y| (now + 1..now + 4).contains(y)).max().unwrap_or(0);
    Known { edition: editions(page).into_iter().max().unwrap_or(0), coming }
}

pub fn operates(s: &str) -> bool {
    let low = s.to_lowercase().replace('’', "'");
    let low = low.trim();
    let opens = [
        "you might also", "you may also", "you might like", "you may like", "recommended for you", "recently viewed", "customers also", "people also", "others also", "more like this", "read next", "up next", "see also", "related articles", "related products", "related posts", "related pages", "related content", "related stories", "related events", "related links",
        "sort by", "filter by", "filter results", "load more", "show more", "clear all", "clear filter", "reset filter", "apply filter", "no results", "skip to", "select a date", "choose a date", "pick a date", "scroll down", "das könnte ihnen auch", "das könnte dir auch", "das könnte sie auch", "das könnte dich auch", "auch interessant", "ähnliche produkte", "ähnliche artikel", "ähnliche beiträge", "zuletzt angesehen", "sortieren nach", "filtern nach", "mehr laden", "wählen sie ein datum",
        "vous aimerez", "vous pourriez aussi", "produits similaires", "articles similaires", "trier par", "filtrer par", "ti potrebbe", "potrebbe interessarti", "potrebbe piacerti", "potrebbero interessarti", "prodotti correlati", "articoli correlati", "ordina per", "también te puede", "también le puede", "te puede interesar", "productos relacionados", "artículos relacionados", "ordenar por", "misschien vind je", "あなたにおすすめ", "こちらもおすすめ", "おすすめの記事", "おすすめ商品", "関連商品", "関連記事", "最近チェックした", "最近見た", "gerelateerde", "sorteer op",
    ];
    let notes = ["have been highlighted", "are highlighted in", "check your inbox", "check your spam", "accept cookies", "use cookies", "uses cookies", "cookie settings", "enable javascript", "your browser does not", "your browser doesn't", "verwendet cookies", "verwenden cookies", "utilise des cookies", "utilizza cookie", "utiliza cookies", "gebruikt cookies"];
    let words = split(low);
    let has = |any: &[&str]| words.iter().any(|w| any.contains(&w.as_str()));
    let cart = has(&["bag", "cart", "basket", "warenkorb", "panier", "carrello", "carrito", "carrinho", "winkelwagen"]) && has(&["empty", "leer", "vide", "vuoto", "vacío", "vazio", "leeg"]);
    let mail = has(&["email", "mail"]) && (low.contains("you'll receive") || low.contains("you will receive") || low.contains("we'll send") || low.contains("we will send") || low.contains("we've sent")) && has(&["shortly", "soon", "code", "confirm", "confirmation", "link"]);
    opens.iter().any(|k| low.starts_with(k)) || notes.iter().any(|k| low.contains(k)) || cart || mail
}

pub fn named(s: &str) -> bool {
    let bare = split(s).join(" ");
    let part = ["", "home", "homepage", "home page", "start", "startseite", "start page", "accueil", "page d accueil", "inicio", "página de inicio", "início", "welcome", "index", "untitled", "main page", "hauptseite"];
    let count = s.split_whitespace().count();
    let runs_on = count > 4 && s.trim_end_matches(ends).contains(|c: char| matches!(c, '!' | '?' | '。')) || count > 4 && s.contains(". ");
    !part.contains(&bare.as_str()) && s.chars().count() <= 60 && count <= 9 && !runs_on
}

fn trails(s: &str) -> bool {
    let words = split(s);
    let acts = ["is", "are", "was", "were", "has", "have", "can", "will", "makes", "means", "gives", "takes", "helps", "brings", "keeps", "starts", "matters", "feels", "needs", "should", "does", "do"];
    words.first().is_some_and(|w| w.len() > 5 && w.ends_with("ing") && !["during", "morning", "evening", "everything", "something", "anything", "nothing", "building"].contains(&w.as_str())) && !words.iter().any(|w| acts.contains(&w.as_str()))
}

fn manual(s: &str) -> bool {
    s.split_whitespace().any(|w| { let w = w.trim_matches(|c: char| matches!(c, '(' | ')' | ',' | '.' | '\'')); w.strip_prefix("--").or(w.strip_prefix('-')).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_alphabetic())) })
}

fn denies(s: &str) -> bool {
    let words = split(s);
    let (Some(first), Some(second)) = (words.first(), words.get(1)) else { return false };
    let goes_on = ["just", "only", "a", "an", "the", "one", "your", "another", "every", "everyone", "everything", "everybody", "all", "many", "much", "sure", "even", "long", "nur", "alle", "alles", "jeder", "jede", "jedes", "ein", "eine", "einer", "irgendein", "irgendeine"];
    let lacks = ["disponible", "disponibles", "compris", "comprise", "inclus", "incluse", "disponibile", "disponibili", "incluso", "inclusa", "incluido", "incluida", "compatible", "compatibile"];
    match first.as_str() {
        "not" | "nicht" => !goes_on.contains(&second.as_str()),
        "non" | "no" => lacks.contains(&second.as_str()),
        _ => false,
    }
}

pub fn leftover(s: &str, name: &str, page: &Known, now: i64) -> Option<&'static str> {
    if denies(s) {
        return Some("it says what is not so, without saying of what");
    }
    if manual(s) {
        return Some("it explains an option of a command");
    }
    if operates(s) {
        return Some("it is about using the website");
    }
    let words = split(s);
    let low = s.to_lowercase();
    let has = |any: &[&str]| words.iter().any(|w| any.contains(&w.as_str()));
    let label = s.split_once([':', '：']).map(|(a, b)| (a.trim().to_lowercase(), !b.trim().is_empty())).filter(|x| x.1).map(|x| x.0).unwrap_or_default();
    if ["image", "images", "photo", "photos", "picture", "pictured", "photograph", "photography", "photo credit", "credit", "credits", "caption", "video", "bild", "foto", "fotos", "bildnachweis", "abbildung", "crédit photo", "crédits", "immagine", "imagen", "imagem", "写真", "画像"].contains(&label.as_str()) {
        return Some("a caption");
    }
    let credit = s.trim_end_matches('.').rsplit_once(", ").is_some_and(|(a, y)| y.len() == 4 && y.parse::<i64>().is_ok_and(|y| (1900..now + 2).contains(&y)) && !split(a).iter().rev().take(2).any(|w| MONTHS.iter().any(|m| m.contains(&w.as_str()))));
    if credit || ["photograph by ", "photo by ", "photos by ", "installation view", "foto von ", "photo de ", "foto di ", "foto de "].iter().any(|k| low.starts_with(k)) {
        return Some("a caption");
    }
    if ["sure", "yes", "no", "well", "ok", "okay", "so", "also", "answer", "a", "q", "note", "nb", "ps", "hint", "tip", "ja", "nein", "klar", "hinweis", "oui", "non", "sí", "sì", "nota"].contains(&label.as_str()) {
        return Some("an answer or a note to something else");
    }
    if greets(s, name) || has(&["website", "webseite", "homepage", "webshop"]) && has(&["welcome", "new", "redesigned", "neue", "neuen", "willkommen", "our", "unsere", "unserer", "this", "diese", "dieser", "nieuwe", "onze"]) || ["site web", "sito web", "sitio web", "nouveau site", "nuovo sito", "nuevo sitio", "novo site"].iter().any(|k| low.contains(k)) {
        return Some("it greets the visitor or speaks about the website");
    }
    if contact(s) {
        return Some("opening hours or a phone number");
    }
    if past(s, now) || recap(s) || ["sold out", "ausverkauft", "épuisé", "esaurito", "agotado", "esgotado", "uitverkocht"].iter().any(|k| low.contains(k)) {
        return Some("it is over or sold out");
    }
    let years: Vec<i64> = words.iter().filter(|w| w.len() == 4).filter_map(|w| w.parse().ok()).filter(|y| (now - 2..now + 4).contains(y)).collect();
    if years.iter().max().is_some_and(|y| *y < page.coming) {
        return Some("an earlier year than the one the page invites to");
    }
    if editions(s).into_iter().max().is_some_and(|n| n < page.edition) {
        return Some("the page names a newer edition");
    }
    let own = split(name);
    let part = ["news", "announcements", "announcement", "events", "updates", "blog", "press", "releases", "articles", "posts", "stories", "neuigkeiten", "nachrichten", "aktuelles", "termine", "veranstaltungen", "actualités", "événements", "notizie", "eventi", "noticias", "eventos", "notícias", "nieuws"];
    let link = ["and", "from", "about", "the", "all", "our", "latest", "recent", "more", "at", "of", "in", "und", "von", "aus", "über", "unsere", "et", "de", "du", "nos", "e", "di", "da", "y", "en"];
    if has(&part) && words.iter().all(|w| own.contains(w) || part.contains(&w.as_str()) || link.contains(&w.as_str())) {
        return Some("it only names a part of the page");
    }
    let form = ["charity", "company", "nonprofit", "profit", "foundation", "association", "organisation", "organization", "cooperative", "verein", "stiftung", "genossenschaft", "association", "fondation", "associazione", "fondazione", "fundación", "asociación", "stichting"];
    let plain = ["is", "are", "we", "a", "an", "the", "registered", "independent", "limited", "private", "public", "non", "educational", "ist", "ein", "eine", "eingetragener", "gemeinnütziger", "gemeinnützige", "est", "une", "un", "è", "una", "es", "een"];
    if has(&form) && words.iter().all(|w| own.contains(w) || form.contains(&w.as_str()) || plain.contains(&w.as_str())) {
        return Some("it says only the legal form");
    }
    let air = ["come", "join", "us", "in", "now", "today", "get", "involved", "together", "see", "you", "there", "soon", "be", "part", "of", "it", "with", "and", "the", "fun", "let", "s", "go", "mach", "macht", "mit", "komm", "kommt", "vorbei", "sei", "dabei", "rejoignez", "nous", "unisciti", "a", "noi"];
    (words.len() > 1 && words.iter().all(|w| air.contains(&w.as_str()))).then_some("a call that does not say what for")
}

pub fn desk(s: &str) -> bool {
    let low = s.to_lowercase();
    ["hotline", "phone", "telephone", "telefon", "téléphone", "telefono", "teléfono", "mailing list", "newsletter", "fax"].iter().any(|k| low.contains(k)) || matches!(low.trim(), "call us" | "call now" | "ring us" | "anrufen" | "appelez-nous" | "chiamaci" | "llámanos")
}

pub fn proper(name: &str, title: &[&str], page: &str) -> Option<String> {
    if name.contains(' ') || !name.chars().all(char::is_alphabetic) || name.chars().any(char::is_uppercase) || !name.chars().any(char::is_lowercase) {
        return None;
    }
    let first = |s: &str| s.split(' ').filter(|w| !["the", "of", "for", "and", "de", "der", "die", "das", "für", "und", "la", "le", "du", "des", "et", "di", "e", "y"].contains(&w.to_lowercase().as_str())).filter_map(|w| w.chars().next()).collect::<String>().to_lowercase();
    if name.chars().count() > 2 && let Some(full) = title.iter().map(|t| t.trim()).find(|t| t.split(' ').count() > 2 && first(t) == name) {
        return Some(full.to_string());
    }
    let mut forms: Vec<(String, usize)> = vec![];
    for w in page.split(|c: char| !c.is_alphanumeric()).filter(|w| w.to_lowercase() == name) {
        match forms.iter_mut().find(|f| f.0 == w) {
            Some(f) => f.1 += 1,
            None => forms.push((w.to_string(), 1)),
        }
    }
    forms.into_iter().max_by_key(|f| f.1).map(|f| f.0).filter(|f| f != name)
}

pub fn spelled(name: &str, text: &str) -> Option<String> {
    let folded = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>().replace('ä', "ae").replace('ö', "oe").replace('ü', "ue").replace('ß', "ss").replace(['é', 'è', 'ê'], "e").replace('à', "a").replace('ç', "c");
    let (own, bits) = (folded(name), text.split_whitespace().collect::<Vec<_>>());
    let runs = (0..bits.len()).flat_map(|i| (i + 1..=bits.len().min(i + 5)).map(move |j| (i, j)));
    runs.map(|(i, j)| bits[i..j].join(" ")).find(|b| !own.is_empty() && folded(b) == own).map(|b| b.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, ')' | '(')).to_string())
}

pub fn nameless(says: &str, name: &str) -> Option<String> {
    let key = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let own = key(name);
    if own.is_empty() || !key(says).contains(&own) {
        return Some(says.trim().to_string());
    }
    let marks = |c: char| matches!(c, '-' | '–' | '—' | '|' | '｜' | ':' | '·' | ',' | '.' | '。' | '、') || c.is_whitespace();
    let ends = says.char_indices().map(|(i, c)| i + c.len_utf8()).find(|i| key(&says[..*i]) == own);
    let rest = match ends {
        Some(i) => {
            let left = &says[i..];
            let verb = ["is a ", "is an ", "is the "].iter().find(|v| left.trim_start().starts_with(**v));
            match verb {
                Some(_) => left.trim_start().strip_prefix("is ")?,
                None if left.starts_with(marks) && !left.starts_with(' ') || left.trim_start().starts_with(['-', '–', '—', '|', '｜', ':', '·']) => left.trim_start_matches(marks),
                None => return None,
            }
        }
        None => {
            let at = says.char_indices().map(|(i, _)| i).rev().find(|i| key(&says[*i..]) == own)?;
            says[..at].trim_end_matches(marks)
        }
    };
    let mut all = rest.trim().chars();
    let first = all.next()?;
    let out = first.to_uppercase().chain(all).collect::<String>();
    (!key(&out).contains(&own) && size(&out) >= 2.0).then_some(out)
}

pub fn heads_a_list(s: &str) -> bool {
    let small = ["three", "four", "five", "drei", "vier", "fünf", "sechs", "sieben", "acht", "neun", "zehn", "zwölf"];
    let words = split(s);
    s.trim().ends_with([':', '：']) || size(s) <= 6.0 && !s.ends_with(ends) && (counted(s).iter().any(|n| (3..=100).contains(n)) || words.iter().any(|w| small.contains(&w.as_str()))) && words.last().is_some_and(|w| w.parse::<usize>().is_err())
}

pub fn passing(s: &str) -> bool {
    let low = s.to_lowercase();
    let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).collect();
    ["展", "公演", "催し", "イベント"].iter().any(|k| low.contains(k)) || date(s).is_some() || words.iter().any(|w| matches!(*w, "exhibition" | "ausstellung" | "sonderausstellung" | "exposition" | "exposición" | "mostra" | "tentoonstelling" | "workshop" | "concert" | "konzert" | "tickets" | "closed" | "geschlossen" | "moving" | "sale")) || matches!(words.first(), Some(&("new" | "neu" | "neue" | "nouveau" | "nuevo" | "nuovo")))
}

fn spoken(blocks: &[&str]) -> Vec<String> {
    let alone = |t: &str| t.chars().any(|c| c.is_ascii_digit()) && !t.chars().any(char::is_alphabetic) && t.split_whitespace().count() == 1;
    let joined = blocks.windows(2).filter(|w| alone(w[0]) && !alone(w[1]) && size(w[1]) <= SCENE).map(|w| w.join(" "));
    blocks.iter().flat_map(|t| sentences(t)).chain(joined).collect()
}

fn counts(s: &str) -> Vec<(f64, bool, String)> {
    let words: Vec<&str> = s.split_whitespace().collect();
    let small = ["of", "in", "a", "an", "the", "for", "from", "to", "at", "on", "and", "or", "with", "by", "per", "is", "are", "have", "has", "von", "in", "im", "für", "aus", "und", "mit", "pro", "de", "des", "du", "dans", "et", "en", "y", "di", "e", "del", "van", "voor"];
    let scale = |w: &str| match w.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric()) { "million" | "millionen" | "millions" | "mio" => 1e6, "billion" | "milliarden" | "milliards" => 1e9, "thousand" | "tausend" => 1e3, _ => 0.0 };
    let mut out = vec![];
    for (i, w) in words.iter().enumerate() {
        let bare = w.trim_matches(|c: char| matches!(c, '(' | ')' | ',' | '.' | ';' | ':' | '!' | '?' | '~'));
        let digits = bare.trim_end_matches(['+', '%', 'k', 'K', 'm', 'M']);
        let ended = |w: &str| w.ends_with([',', ';', ':', '.', '!', '?', ')']);
        if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '\'' | '\u{a0}')) || !digits.starts_with(|c: char| c.is_ascii_digit()) || ended(w) { continue }
        let bits: Vec<&str> = digits.split([',', '.', '\'', '\u{a0}']).collect();
        let grouped = bits.len() > 1 && bits[1..].iter().all(|b| b.len() == 3);
        if bits.len() > 2 && !grouped { continue }
        let Ok(mut value) = (if grouped { bits.concat() } else { bits.join(".") }).parse::<f64>() else { continue };
        if bits.len() == 1 && digits.len() == 4 && (1000.0..2100.0).contains(&value) { continue }
        let tail = &bare[digits.len()..];
        value *= match tail.trim_end_matches('+') { "k" | "K" => 1e3, "m" | "M" => 1e6, _ => 1.0 };
        let mut next = i + 1;
        if let Some(by) = words.get(next).map(|w| scale(w)).filter(|b| *b > 0.0) { value *= by; next += 1 }
        let mut label: Vec<String> = if tail.contains('%') { vec!["%".to_string()] } else { vec![] };
        for w in &words[next..] {
            let own = w.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric()).to_string();
            if own.is_empty() || small.contains(&own.as_str()) || own.starts_with(|c: char| c.is_ascii_digit()) || label.len() > 2 { break }
            label.push(own);
            if ended(w) { break }
        }
        let about = !tail.trim_end_matches('%').is_empty() || next > i + 1 || i > 0 && ["over", "about", "nearly", "almost", "around", "über", "rund", "fast", "plus", "environ", "más", "oltre", "ruim"].contains(&words[i - 1].to_lowercase().as_str());
        if label.iter().any(|l| l != "%" && !UNITS.contains(&l.as_str())) && month(&label[0]).is_none() { out.push((value, about, label.join(" "))) }
    }
    out
}

fn standing(s: &str, now: i64) -> Option<i64> {
    let words = split(s);
    let has = |k: &[&str]| words.iter().any(|w| k.contains(&w.as_str()));
    if has(&["today", "currently", "now", "heute", "aktuell", "derzeit", "aujourd", "actuellement", "actualmente", "hoy", "oggi", "vandaag"]) {
        return Some(now);
    }
    words.iter().filter(|w| w.len() == 4).filter_map(|w| w.parse::<i64>().ok()).filter(|y| (1900..=now).contains(y)).max()
}

pub fn doubtful(says: &str, page: &[String], now: i64) -> bool {
    let (own, mine) = (counts(says), standing(says, now));
    let same = |a: &str, b: &str| a == b || a.contains(' ') && b.strip_prefix(a).is_some_and(|r| r.starts_with(' ')) || b.contains(' ') && a.strip_prefix(b).is_some_and(|r| r.starts_with(' '));
    let newest = |s: &str| versions(s).into_iter().map(|v| v.1).max();
    own.iter().any(|(value, about, label)| {
        let marked = page.iter().filter(|p| p.contains(says)).filter_map(|p| standing(p, now)).max().max(mine);
        page.iter().filter(|p| p.as_str() != says && !p.contains(says)).any(|p| {
            let rival = counts(p).into_iter().any(|(v, near, l)| same(label, &l) && (v - value).abs() > if *about || near { value.max(v) * 0.1 } else { 0.0 });
            let theirs = standing(p, now);
            let ahead = match (marked, theirs) {
                (Some(m), Some(t)) if m != t => m > t,
                (Some(m), None) => m == now,
                (None, Some(t)) => t < now,
                _ => newest(says).zip(newest(p)).is_some_and(|(a, b)| a > b),
            };
            rival && !ahead
        })
    })
}

pub fn official(s: &str) -> bool {
    let low = s.to_lowercase();
    ["official website", "official site", "official web site", "official homepage", "offizielle website", "offizielle webseite", "offizielle seite", "site officiel", "site web officiel", "sito ufficiale", "sito web ufficiale", "sitio oficial", "sitio web oficial", "página oficial", "web oficial", "site oficial", "officiële website", "公式サイト", "公式ホームページ"].iter().any(|k| low.contains(k))
}

pub fn behind(s: &str) -> Option<String> {
    let low = s.to_lowercase();
    let from = ["the official website of ", "official website of ", "the official site of ", "official site of ", "offizielle website von ", "site officiel de ", "sito ufficiale di ", "sitio oficial de ", "site oficial de "].iter().find(|k| low.starts_with(**k) && low.len() == s.len())?.len();
    let rest = s[from..].trim_start_matches("the ");
    (rest.starts_with(char::is_uppercase) && size(rest) >= 5.0 && size(rest) <= OPENING && whole(rest)).then(|| rest.to_string())
}

pub fn sad(s: &str) -> bool {
    let sad = [
        "inquest", "suicide", "murder", "murdered", "killed", "abuse", "abused", "victim", "victims", "died", "death", "deaths", "dead", "rape", "funeral", "misdiagnosis", "inquests", "negligence", "assault", "selbstmord", "mord", "getötet", "opfer", "missbrauch", "tod", "suicidio", "omicidio", "meurtre", "tués", "victimes", "asesinato", "víctimas", "muertos", "ہلاک", "قتل", "جاں",
    ];
    let words = split(s);
    (0..words.len()).any(|i| sad.contains(&words[i].as_str()) && !(words[i] == "dead" && words.get(i + 1).is_some_and(|n| ["tree", "simple", "easy", "end", "ends", "line", "sea"].contains(&n.as_str()))))
}

pub fn grave(s: &str, name: &str) -> bool {
    let own = split(name);
    let bits: Vec<&str> = s.split(' ').collect();
    let person = (2..bits.len()).any(|i| {
        let Some(last) = bits[i].trim_end_matches([',', '.']).strip_suffix("'s").or_else(|| bits[i].trim_end_matches([',', '.']).strip_suffix("’s")) else { return false };
        let named = |w: &str| w.starts_with(char::is_uppercase) && w.chars().all(char::is_alphabetic) && w.chars().skip(1).all(char::is_lowercase);
        let told = bits.get(i + 1).is_some_and(|w| ["story", "case", "journey", "experience"].contains(&w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase().as_str()));
        named(last) && !own.contains(&last.to_lowercase()) && told || named(last) && named(bits[i - 1]) && !own.contains(&last.to_lowercase()) && !own.contains(&bits[i - 1].to_lowercase())
    });
    person || sad(s)
}

pub fn versions(s: &str) -> Vec<(String, Vec<u32>)> {
    let words: Vec<&str> = s.split_whitespace().collect();
    let number = |w: &str| {
        let bits: Vec<&str> = w.trim_matches(|c: char| !c.is_alphanumeric()).trim_start_matches('v').split('.').collect();
        (bits.len() > 1).then(|| bits.iter().map(|b| b.parse().ok()).collect::<Option<Vec<u32>>>()).flatten()
    };
    (1..words.len()).filter_map(|i| number(words[i]).map(|n| (words[i - 1].trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase(), n))).collect()
}

pub fn outrun(says: &str, page: &str, newest: Option<&str>, name: &str) -> bool {
    let own = |w: &str| w == name.to_lowercase() || ["version", "release"].contains(&w);
    let low = says.to_lowercase();
    if !["release", "version", "out now", "is out", "veröffentlicht", "erschienen"].iter().any(|k| low.contains(k)) {
        return false;
    }
    let known: Vec<(String, Vec<u32>)> = versions(page).into_iter().chain(newest.map(versions).unwrap_or_default()).collect();
    versions(says).iter().any(|(w, v)| known.iter().any(|(k, n)| (k == w || own(k) && own(w)) && n > v))
}

pub fn event(says: &str, name: &str) -> Option<String> {
    let days = term(says)?;
    let end = says.find(&days)? + days.len();
    let told = &says[..end];
    let words = split(told);
    let acts = ["is", "takes", "runs", "returns", "findet", "ist", "läuft", "aura", "est", "si", "è", "será", "es", "vindt"];
    let named = split(name).iter().filter(|w| w.chars().count() > 2 && !["the", "der", "die", "das", "les", "los"].contains(&w.as_str())).all(|w| words.contains(w));
    let next = says[end..].chars().next();
    (named && !name.is_empty() && acts.iter().any(|a| words.iter().any(|w| w == a)) && next.is_none_or(|c| !c.is_alphanumeric()) && size(told) <= OPENING && whole(told)).then(|| told.to_string())
}

const UNITS: [&str; 30] = ["year", "years", "day", "days", "hours", "minutes", "months", "weeks", "jahre", "jahren", "tage", "stunden", "ans", "jours", "heures", "anni", "giorni", "ore", "años", "días", "horas", "anos", "dias", "jaar", "dagen", "km", "miles", "metres", "percent", "prozent"];

pub fn kind(says: &str, date: &str, pictured: bool) -> serde_json::Value {
    use serde_json::json;
    if !date.is_empty() && self::date(date).is_some() && !date.ends_with('月') {
        return json!({"kind": "date"});
    }
    let bits = sentences(says);
    if (3..=5).contains(&bits.len()) && bits.iter().all(|b| size(b) <= 4.0 && b.ends_with(ends) && !b.ends_with('?')) {
        return json!({"kind": "list", "items": bits});
    }
    let (lead, rest) = says.split_once(": ").map_or(("", says), |(a, b)| (a, b));
    let and = [", and ", " and ", " und ", " et ", " y ", " e ", " en ", " & "].iter().find_map(|k| rest.rsplit_once(k)).filter(|(a, _)| a.contains(", "));
    let items: Vec<String> = and.map_or(vec![], |(a, b)| a.split(", ").chain([b]).map(|i| i.trim_end_matches(ends).trim().to_string()).collect());
    if (3..=5).contains(&items.len()) && items.iter().all(|i| !i.is_empty() && i.split(' ').count() <= 3) && items.iter().rev().skip(1).any(|i| i.split(' ').count() >= items[items.len() - 1].split(' ').count()) {
        return if lead.is_empty() { json!({"kind": "list", "items": items}) } else { json!({"kind": "list", "items": items, "lead": format!("{lead}:")}) };
    }
    let words: Vec<&str> = says.trim_end_matches(ends).split(' ').collect();
    let mark = |w: &str| {
        let n = w.trim_end_matches(['+', '%', 'k', 'K', 'm', 'M']);
        !n.is_empty() && n.starts_with(|c: char| c.is_ascii_digit()) && n.ends_with(|c: char| c.is_ascii_digit()) && n.chars().all(|c| c.is_ascii_digit() || c == ',') && w.len() - n.len() < 2
    };
    let at: Vec<usize> = (0..words.len()).filter(|i| words[*i].chars().any(|c| c.is_ascii_digit())).collect();
    if let &[i] = at.as_slice()
        && mark(words[i])
        && !(words[i].len() == 4 && words[i].parse::<u32>().is_ok_and(|y| (1000..2100).contains(&y)))
        && (i == 0 || i < 3 && (!words[i].ends_with(|c: char| c.is_ascii_digit()) || UNITS.contains(&words.get(i + 1).unwrap_or(&"").to_lowercase().as_str())))
        && i + 1 < words.len()
        && !(i > 0 && words[i - 1].starts_with(char::is_uppercase) && i > 1)
        && bits.len() == 1
    {
        let unit = UNITS.contains(&words[i + 1].to_lowercase().as_str()) && i + 2 < words.len();
        let label = words[i + 1 + usize::from(unit)..].join(" ");
        if size(&label) <= if unit || !words[i].ends_with(|c: char| c.is_ascii_digit()) { 7.0 } else { 4.0 } && !label.contains(", ") && label.chars().any(char::is_alphabetic) {
            let mut out = json!({"kind": "figure", "figure": words[i], "unit": if unit { words[i + 1] } else { "" }, "label": label});
            if i > 0 { out["before"] = json!(words[..i].join(" ")) }
            return out;
        }
    }
    json!({"kind": if pictured { "photo" } else { "claim" }})
}

pub fn proof(s: &str) -> bool {
    let low = s.to_lowercase();
    let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let sure = words.iter().any(|w| ["guarantee", "guaranteed", "warranty", "garantie", "garantía", "garanzia", "garantia"].contains(w)) && words.iter().any(|w| w.parse::<u32>().is_ok_and(|n| n > 0));
    let since = words.len() > 3 && words.windows(2).next_back().is_some_and(|w| ["since", "seit", "depuis", "desde", "dal", "sinds"].contains(&w[0]) && w[1].len() == 4 && w[1].parse::<u32>().is_ok_and(|y| (1000..2100).contains(&y)));
    (3..=8).contains(&words.len()) && (sure || since) && !s.contains(['?', ':', '|'])
}

pub fn term(text: &str) -> Option<String> {
    let (_, at) = date(text)?;
    let glued = text[..at.start].rfind(char::is_whitespace).map_or(0, |i| i + text[i..].chars().next().map_or(1, char::len_utf8));
    let start = if text[glued..at.start].starts_with(|c: char| c.is_ascii_digit()) { glued } else { at.start };
    let head = &text[..start];
    let bare = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let day = |w: &str| w.split(['-', '–']).all(|d| d.trim_end_matches(|c: char| c == '.' || c.is_ascii_lowercase()).parse::<u32>().is_ok_and(|n| (1..=31).contains(&n)));
    let link = |w: &str| matches!(w, "-" | "–" | "—" | "to" | "until" | "bis" | "au" | "al" | "&");
    let mut from = start;
    for (i, w) in head.match_indices(|c: char| !c.is_whitespace()).filter(|(i, _)| *i == 0 || head[..*i].ends_with(char::is_whitespace)).map(|(i, _)| (i, head[i..].split_whitespace().next().unwrap_or(""))).collect::<Vec<_>>().into_iter().rev() {
        if !(link(w) || day(w) || month(&bare(w)).is_some()) { break }
        from = i;
    }
    let told = text[from..at.end].trim_start_matches(|c: char| !c.is_alphanumeric());
    let bits: Vec<&str> = told.split_whitespace().collect();
    let numbers = told.split(|c: char| !c.is_ascii_digit()).filter(|d| !d.is_empty() && d.len() < 3).count();
    let ranged = bits.iter().any(|w| link(w)) || told.contains('–') || told.contains('-');
    (numbers > 1 && ranged && bits.iter().any(|w| month(&bare(w)).is_some()) && !link(bits[0])).then(|| told.to_string())
}

pub fn whole(s: &str) -> bool {
    let last = s.trim_end_matches(['.', '!', '。', '！', '۔', '।', '\'', '’', ')', ' ']);
    let word = last.rsplit(' ').next().unwrap_or("").to_lowercase();
    let first = s.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’').find(|w| !w.is_empty()).unwrap_or("").to_lowercase().replace('’', "'");
    let joins = [
        "and", "or", "with", "for", "of", "to", "the", "a", "an", "in", "by", "from", "your", "our", "und", "oder", "mit", "für", "von", "der", "die", "das", "ein", "eine", "et", "ou", "avec", "pour", "de", "du", "des", "le", "la", "les", "y", "con", "para", "por", "el", "los", "las", "e", "per", "di", "il", "com", "en", "voor", "met", "van", "het", "اور", "کے", "کی", "کا",
    ];
    let hangs = [
        "so", "and", "but", "it", "it's", "its", "this", "that", "these", "those", "they", "then", "also", "or", "because", "he", "she", "there", "here", "which", "however", "dies", "diese", "dieser", "dieses", "es", "sie", "er", "aber", "und", "auch", "hier", "mehr", "ce", "cette", "ces", "elle", "mais", "ici", "este", "esta", "esto", "pero", "aquí", "questo", "questa", "deze", "dit", "یہ", "وہ", "اس",
    ];
    let open = |a: char, b: char| s.matches(a).count() != s.matches(b).count();
    !last.is_empty()
        && !odd(s)
        && !hanging(s)
        && !points_back(s)
        && !keywords(s)
        && !s.ends_with([',', ':', ';', '-', '–', '—', '…', '、', '，', '：', '?', '？', '؟', '/', '&', '+', '|'])
        && !s.ends_with("...")
        && (s.trim_end_matches(['\'', '’', ')', ' ']).ends_with(ends) || !joins.contains(&word.as_str()))
        && !hangs.contains(&first.as_str())
        && !["il est ", "il a ", "il y ", "il faut ", "il s'", "il n'", "il peut "].iter().any(|k| s.to_lowercase().replace('’', "'").starts_with(k))
        && !["all this", "tout ça", "tout cela", "all das", "all dies", "todo esto", "tutto questo", "tudo isso"].iter().any(|k| s.to_lowercase().replace('’', "'").contains(k))
        && !open('(', ')')
        && !open('「', '」')
        && !s.contains(['{', '<', '=', '|', '©', '@', '\\'])
        && !s.contains("://")
        && s.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '\'' | '‘' | '「' | '『' | '【' | '¿' | '¡' | '#'))
}

fn hidden(e: &ElementRef) -> bool {
    let v = e.value();
    let style = v.attr("style").unwrap_or("").replace(' ', "").to_lowercase();
    matches!(v.name(), "script" | "style" | "noscript" | "template" | "svg" | "button" | "select" | "option" | "iframe" | "object" | "video" | "audio" | "canvas" | "math")
        || v.attr("hidden").is_some()
        || v.attr("aria-hidden") == Some("true")
        || style.contains("display:none")
        || style.contains("visibility:hidden")
        || v.classes().any(|c| matches!(c, "sr-only" | "screen-reader-text" | "hidden" | "headerlink" | "anchor") || c.to_lowercase().replace('-', "").contains("visuallyhidden") && !c.contains(':'))
}

fn holds(e: &ElementRef) -> bool {
    BLOCKS.contains(&e.value().name()) || e.descendants().skip(1).filter_map(ElementRef::wrap).any(|x| BLOCKS.contains(&x.value().name()) && x.value().name() != "button")
}

fn gather(e: ElementRef, link: bool, out: &mut String, linked: &mut usize) {
    if hidden(&e) {
        return;
    }
    let link = link || e.value().name() == "a";
    for c in e.children() {
        match c.value() {
            Node::Text(t) => {
                out.push_str(t);
                if link {
                    *linked += t.chars().filter(|c| c.is_alphanumeric()).count();
                }
            }
            Node::Element(x) if matches!(x.name(), "br" | "wbr") => out.push(' '),
            _ => {
                if let Some(x) = ElementRef::wrap(c) {
                    let block = BLOCKS.contains(&x.value().name());
                    if block { out.push(' ') }
                    gather(x, link, out, linked);
                    if block { out.push(' ') }
                }
            }
        }
    }
}

fn head(name: &str) -> u8 {
    name.strip_prefix('h').and_then(|n| n.parse().ok()).unwrap_or(0)
}

fn unglued(text: &str) -> String {
    let class = |c: char| if c.is_ascii_digit() { 0 } else if c.is_alphabetic() { 1 } else { 2 };
    let mut bits: Vec<(i32, String)> = vec![];
    for c in text.chars() {
        match bits.last_mut() {
            Some(b) if b.0 == class(c) => b.1.push(c),
            _ => bits.push((class(c), c.to_string())),
        }
    }
    let free = |i: usize| i == 0 || bits[i - 1].0 == 2;
    let day = |i: usize| bits[i].0 == 0 && bits[i].1.len() < 3 && free(i);
    let name = |i: usize| bits[i].0 == 1 && bits[i].1.chars().count() > 2 && month(&bits[i].1.to_lowercase()).is_some() && (free(i) || day(i - 1));
    let year = |i: usize| bits[i].0 == 0 && bits[i].1.len() == 4 && (bits[i].1.starts_with("19") || bits[i].1.starts_with("20"));
    let mut out = String::new();
    for i in 0..bits.len() {
        out += &bits[i].1;
        if i + 1 < bits.len() && (day(i) && name(i + 1) || name(i) && year(i + 1)) {
            out.push(' ');
        }
    }
    out
}

fn says_itself(text: &str) -> bool {
    let Some(first) = sentences(text).into_iter().next() else { return false };
    let words: Vec<&str> = first.split(' ').collect();
    let low = words.iter().filter(|w| w.starts_with(char::is_lowercase)).count();
    first.ends_with(ends) && whole(&first) && size(&first) >= 4.0 && first.starts_with(char::is_uppercase) && low * 2 >= words.len() && !first.contains(|c: char| c.is_ascii_digit())
}

fn spaced(text: &str) -> String {
    let all: Vec<char> = text.chars().collect();
    let mut out = String::new();
    for (i, c) in all.iter().enumerate() {
        out.push(*c);
        let next = |k: usize| all.get(i + k).copied().unwrap_or(' ');
        if matches!(c, '.' | '!' | '?') && i > 0 && all[i - 1].is_lowercase() && next(1).is_uppercase() && next(2).is_lowercase() {
            out.push(' ');
        }
    }
    out
}

pub fn praise(e: &ElementRef) -> bool {
    let v = e.value();
    v.attr("itemprop") == Some("review") || v.classes().flat_map(|c| c.split(['-', '_'])).any(|w| { let w = w.to_lowercase(); ["testimonial", "testimonials", "review", "reviews", "quote", "quotes"].contains(&w.as_str()) || w.ends_with("quote") })
}

fn aside(e: &ElementRef) -> bool {
    let v = e.value();
    if matches!(v.name(), "body" | "main" | "article") {
        return false;
    }
    let part = |w: &str| ["mega-menu", "megamenu", "mobile-menu", "tooltip", "cart-drawer", "mini-cart", "minicart", "cart-notification", "cart-sidebar", "recently-viewed"].iter().any(|k| w.starts_with(k)) || w.ends_with("__tooltip");
    let named = [v.attr("class"), v.attr("id")].into_iter().flatten().any(|n| n.to_lowercase().split_whitespace().any(part));
    named || part(v.name()) || matches!(v.attr("role"), Some("complementary" | "search" | "tooltip")) || v.attr("aria-modal") == Some("true")
}

fn signs_up(e: &ElementRef) -> bool {
    if matches!(e.value().name(), "body" | "main" | "article") {
        return false;
    }
    let inside: Vec<ElementRef> = e.descendants().filter_map(ElementRef::wrap).collect();
    let asks = inside.iter().any(|x| x.value().name() == "input" && x.value().attr("type").is_some_and(|t| t.eq_ignore_ascii_case("email")));
    asks && !inside.iter().any(|x| x.value().name() == "h1") && inside.iter().filter(|x| head(x.value().name()) > 0).count() < 2 && crate::page::words(e).split_whitespace().count() <= 60
}

fn walk<'a>(e: ElementRef<'a>, out: &mut Vec<(ElementRef<'a>, String, usize)>) {
    if praise(&e) || hidden(&e) || !shown(&e) || aside(&e) || signs_up(&e) || matches!(e.value().name(), "blockquote" | "aside" | "form" | "figure" | "del" | "footer" | "nav") {
        return;
    }
    let mut run = (String::new(), 0);
    if head(e.value().name()) > 0 {
        gather(e, false, &mut run.0, &mut run.1);
        out.push((e, run.0, run.1));
        return;
    }
    let mut joined = false;
    for c in e.children() {
        if let Some(t) = c.value().as_text() {
            run.0.push_str(t);
            joined = false;
            continue;
        }
        let Some(x) = ElementRef::wrap(c) else { continue };
        if x.value().name() == "br" {
            run.0.push(' ');
            joined = false;
            continue;
        }
        let kids: Vec<ElementRef> = x.children().filter_map(ElementRef::wrap).filter(|k| !hidden(k)).collect();
        let bare = x.children().all(|c| c.value().as_text().is_none_or(|t| t.trim().is_empty()));
        let block = holds(&x);
        let told: Vec<String> = kids.iter().filter(|_| !block && bare && x.value().name() == "a").map(|k| { let mut t = String::new(); gather(*k, false, &mut t, &mut 0); t }).filter(|t| !t.trim().is_empty()).collect();
        let tile = told.len() > 1 && told.iter().any(|t| t.trim().ends_with(ends) && size(t) >= 3.0);
        if block || tile {
            let (t, n) = std::mem::take(&mut run);
            out.push((e, t, n));
            joined = false;
            if tile { out.extend(told.into_iter().map(|t| (e, t, 0))) } else { walk(x, out) }
            continue;
        }
        let (mut t, mut n) = (String::new(), 0);
        gather(x, e.value().name() == "a", &mut t, &mut n);
        let span = matches!(x.value().name(), "span" | "a" | "strong" | "time" | "small");
        if span && joined && size(&t) >= 2.0 && size(&run.0) >= 2.0 && run.0.ends_with(|c: char| !c.is_whitespace() && !ends(c)) {
            let (t, n) = std::mem::take(&mut run);
            out.push((e, t, n));
        }
        if run.0.ends_with(char::is_alphanumeric) && date(t.trim_start()).is_some_and(|d| d.1.start == 0) {
            run.0.push(' ');
        }
        run.0.push_str(&t);
        run.1 += n;
        joined = span;
    }
    out.push((e, run.0, run.1));
}

fn blocks(all: &Html) -> Vec<Block<'_>> {
    let mut found = vec![];
    if let Some(body) = crate::page::every(all, "body").first() {
        walk(*body, &mut found);
    }
    let own_part = !crate::page::every(all, "main").is_empty();
    let mut out = vec![];
    for (e, text, linked) in found {
        let text = unglued(&spaced(&text.split_whitespace().collect::<Vec<_>>().join(" "))).replace('\u{ad}', "").replace("( )", "").replace("()", "").replace(" ,", ",").replace("  ", " ").replace(['"', '“', '”'], "'").trim_end_matches(['¶', '#', '→', '›', '»']).trim().to_string();
        let letters = text.chars().filter(|c| c.is_alphanumeric()).count();
        if letters < 2 {
            continue;
        }
        let up: Vec<&str> = std::iter::once(e.value().name()).chain(e.ancestors().filter_map(ElementRef::wrap).map(|x| x.value().name())).collect();
        let level = up.iter().map(|n| head(n)).find(|n| *n > 0).unwrap_or(0);
        if up.contains(&"header") && !up.contains(&"main") && !up.contains(&"article") && level == 0 && (own_part || !text.ends_with(ends)) {
            continue;
        }
        out.push(Block { on: e, text, level, linked: linked * 10 >= letters * 6 });
    }
    out
}

fn month(word: &str) -> Option<i64> {
    MONTHS.iter().position(|m| m.contains(&word)).map(|i| i as i64 + 1)
}

pub fn date(text: &str) -> Option<(i64, std::ops::Range<usize>)> {
    let mut bits: Vec<(usize, usize, String)> = vec![];
    for (i, c) in text.char_indices() {
        let digit = c.is_ascii_digit();
        let end = i + c.len_utf8();
        if !c.is_alphanumeric() {
            continue;
        }
        match bits.last_mut() {
            Some(b) if b.1 == i && b.2.ends_with(|x: char| x.is_ascii_digit()) == digit => (b.1, _) = (end, b.2.extend(c.to_lowercase())),
            _ => bits.push((i, end, c.to_lowercase().collect())),
        }
    }
    bits.retain(|b| !matches!(b.2.as_str(), "st" | "nd" | "rd" | "th" | "er" | "de" | "of" | "del" | "di"));
    let number = |b: &(usize, usize, String)| b.2.parse::<i64>().ok();
    let year = |b: &(usize, usize, String)| number(b).filter(|y| (1990..=2099).contains(y));
    let day = |b: &(usize, usize, String)| number(b).filter(|d| (1..=31).contains(d) && b.2.len() <= 2);
    let count = |y: i64, m: i64, d: i64| y * 372 + (m - 1) * 31 + d;
    for i in 0..bits.len() {
        let near = |k: usize| bits.get(i + k).filter(|b| b.0 - bits[i + k - 1].1 <= 6);
        if let (Some(a), Some(b)) = (near(1), near(2)) {
            let z = &bits[i];
            if let (Some(m), Some(_), Some(d), Some(y)) = (month(&z.2), day(a), day(b), near(3).and_then(year)) {
                return Some((count(y, m, d), z.0..bits[i + 3].1));
            }
            let found = if let (Some(d), Some(m), Some(y)) = (day(z), month(&a.2), year(b)) {
                Some((y, m, d))
            } else if let (Some(m), Some(d), Some(y)) = (month(&z.2), day(a), year(b)) {
                Some((y, m, d))
            } else if let (Some(y), Some(m), Some(d)) = (year(z), day(a).filter(|m| *m <= 12), day(b)) {
                Some((y, m, d))
            } else if let (Some(d), Some(m), Some(y)) = (day(z), day(a).filter(|m| *m <= 12), year(b)) {
                Some((y, m, d))
            } else {
                None
            };
            if let Some((y, m, d)) = found {
                return Some((count(y, m, d), z.0..b.1));
            }
            if text[a.0..a.1].starts_with('年') && let (Some(y), Some(m), Some(c)) = (year(z), day(b), near(3)) && c.2 == "月" {
                let (d, end) = near(4).and_then(|x| day(x).map(|d| (d, near(5).filter(|s| s.2 == "日").map_or(x.1, |s| s.1)))).unwrap_or((1, c.1));
                return Some((count(y, m, d), z.0..end));
            }
        }
    }
    None
}

fn dated(text: &str) -> (String, String, Option<i64>) {
    let Some((day, at)) = date(text) else { return (text.to_string(), String::new(), None) };
    let mut from = at.start;
    while let Some((i, w)) = text[..from].trim_end().rsplit_once([' ', '(']).map(|(a, w)| (a.len(), w)).or_else(|| (from > 0).then(|| (0, text[..from].trim())))
        && !w.is_empty()
        && w.split([',', '.', '&', '-', '–']).all(|d| { let n = d.trim_start_matches(|c: char| c.is_ascii_digit()); n.is_empty() || n != d && matches!(n, "st" | "nd" | "rd" | "th") }) | (month(&w.to_lowercase()).is_some() && text[from..at.start].contains(|c: char| c.is_ascii_digit()))
    {
        from = i;
    }
    let edge = |s: &str| s.trim_matches(|c: char| c.is_whitespace() || matches!(c, '»' | '|' | '-' | '–' | '—' | '•' | '·' | ',' | '(' | ')' | '[' | ']' | '/' | ':')).to_string();
    let (before, after) = (edge(&text[..from]), edge(&text[at.end..]));
    let told = edge(&text[from..at.end]);
    if before.is_empty() {
        let sign = text[at.end..].trim_start().starts_with(['»', '|', '-', '–', '—', '•', '·', ':', ')', ']']);
        let place = after.contains(", ") && size(&after) < 4.5 && !after.ends_with(ends);
        if after.is_empty() || sign && !place || after.starts_with(char::is_uppercase) && !after.contains(',') || says_itself(&after) {
            return (after, told, Some(day));
        }
    } else if after.is_empty() && text[..from].trim_end().ends_with(['|', '-', '–', '—', '•', '·', '(', '[']) {
        return (before, told, Some(day));
    }
    (text.to_string(), String::new(), Some(day))
}

fn akin(a: &ElementRef, b: &ElementRef) -> bool {
    let up = |e: &ElementRef| e.ancestors().filter_map(ElementRef::wrap).filter(|x| !matches!(x.value().name(), "body" | "main" | "html")).take(3).map(|x| x.id()).collect::<Vec<_>>();
    let (x, y) = (up(a), up(b));
    a.id() == b.id() || x.iter().any(|i| y.contains(i) || *i == b.id()) || y.contains(&a.id())
}

fn around(e: &ElementRef) -> Vec<ego_tree::NodeId> {
    std::iter::once(*e).chain(e.ancestors().filter_map(ElementRef::wrap)).filter(|x| !matches!(x.value().name(), "body" | "main" | "html")).map(|x| x.id()).collect()
}

fn labels(found: &[Block], parts: &[(String, String, Option<i64>)]) -> (Vec<Option<usize>>, Vec<bool>) {
    let day = |i: usize| parts[i].2.is_some() && (parts[i].0.is_empty() || parts[i].1.is_empty() && date(&found[i].text).is_some_and(|d| d.1.start == 0));
    let word = |i: usize| parts[i].2.is_none() && !parts[i].0.is_empty();
    let up: Vec<Vec<ego_tree::NodeId>> = found.iter().map(|b| around(&b.on)).collect();
    let tag = |i: usize| found[i].on.value().name();
    let (mut to, mut listed) = (vec![None; found.len()], vec![false; found.len()]);
    for i in (0..found.len()).filter(|i| day(*i)) {
        let near: Vec<(usize, usize)> = [i.checked_sub(1), Some(i + 1)].into_iter().flatten().filter(|k| *k < found.len() && word(*k)).filter_map(|k| up[i].iter().take(4).position(|x| up[k].contains(x)).map(|d| (d, k))).collect();
        let Some(close) = near.iter().map(|n| n.0).min() else { continue };
        let near: Vec<usize> = near.iter().filter(|n| n.0 == close).map(|n| n.1).collect();
        let mut group: Vec<usize> = (0..found.len()).filter(|k| up[*k].contains(&up[i][close]) && (day(*k) || word(*k))).collect();
        let days = group.iter().filter(|k| day(**k)).count();
        let first = group[0];
        if days > 1 && !day(first) && found[first].level > 0 && group[1..].iter().all(|k| day(*k) || found[*k].level == 0 || found[*k].level > found[first].level) {
            group.remove(0);
        }
        listed[i] = days > 1;
        let has = |k: usize| near.contains(&k) && group.contains(&k);
        let (before, after) = (i.checked_sub(1).filter(|k| has(*k)), Some(i + 1).filter(|k| has(*k)));
        let (first, last) = (group[0], group[group.len() - 1]);
        to[i] = match tag(i) {
            "dd" => before.filter(|k| tag(*k) == "dt"),
            "dt" => after.filter(|k| tag(*k) == "dd"),
            _ if days > 1 && group.windows(2).any(|w| day(w[0]) && day(w[1])) => None,
            _ if days > 1 => match (day(first), day(last)) {
                (false, true) => before,
                (true, false) => after,
                _ => None,
            },
            "td" | "th" if last == i => Some(first),
            _ => match (before, after) {
                (Some(a), Some(b)) => {
                    let title = |k: usize| found[k].level > 0 && size(&found[k].text) >= 2.2;
                    match (title(a), title(b)) {
                        (true, false) => Some(a),
                        (false, true) => Some(b),
                        (false, false) if found[a].level > 0 => Some(b),
                        _ => None,
                    }
                }
                (a, b) => a.or(b),
            },
        };
    }
    let once: Vec<Option<usize>> = to.iter().map(|k| k.filter(|k| to.iter().flatten().filter(|x| *x == k).count() == 1)).collect();
    (once, listed)
}

fn occasion(s: &str) -> bool {
    let names = [
        "conference", "concert", "meeting", "meetup", "workshop", "exhibition", "summit", "congress", "marathon", "race", "fair", "market", "party", "gala", "camp", "hackathon", "tour", "course", "auction", "messe", "konferenz", "konzert", "treffen", "ausstellung", "markt", "kongress", "tagung", "lauf", "kurs", "foire", "salon", "conférence",
        "exposition", "marché", "congrès", "fiera", "mostra", "festa", "concerto", "conferenza", "mercato", "feria", "congreso", "concierto", "conferencia", "exposición", "mercado", "conferência", "exposição", "beurs", "tentoonstelling",
    ];
    split(s).iter().any(|w| names.contains(&w.as_str()) || w.ends_with("fest") || w.contains("festival"))
}

pub fn page(all: &Html) -> Page {
    let found = blocks(all);
    let words = found.iter().map(|b| size(&b.text)).sum::<f64>() as usize;
    let links = found.iter().filter(|b| b.linked).count();
    let count = found.len();
    let parts: Vec<(String, String, Option<i64>)> = found.iter().map(|b| dated(&b.text)).collect();
    let newest = parts.iter().filter_map(|p| p.2).max();
    let mut days: Vec<(String, Option<i64>)> = parts.iter().map(|p| (p.1.clone(), p.2)).collect();
    let old = |day: Option<i64>| newest.zip(day).is_some_and(|(n, d)| n - d > 372);
    let mut when = None;
    let mut loose: Vec<String> = vec![];
    let opening = found.iter().position(|b| b.level > 1).unwrap_or(found.len());
    let mut held = |i: usize, bare: bool| {
        let ok = i < opening && (!bare || term(&found[i].text).is_some() || found[..opening.min(i + 2)].iter().any(|b| occasion(&b.text)));
        if !ok { loose.push(found[i].text.clone()) }
        ok
    };
    let (label, listed) = labels(&found, &parts);
    let single = parts.iter().filter(|p| p.0.is_empty() && p.2.is_some()).count() == 1;
    for (i, p) in parts.iter().enumerate().filter(|(_, p)| p.0.is_empty() && p.2.is_some()) {
        let near = label[i];
        if let Some(k) = near.filter(|k| found[*k].level > 1 || found[*k].level == 0 && (found[*k].linked || i >= 12 || found[*k].text.ends_with(ends))) {
            days[k] = (p.1.clone(), p.2);
        } else if when.is_none() && i < 12 && !old(p.2) && !listed[i] && (single || near.is_none_or(|k| found[k].level > 0)) && held(i, true) {
            when = Some(p.1.clone());
        }
    }
    let mut list: Vec<Said> = vec![];
    let mut tied: Vec<Said> = vec![];
    let mut asks: Option<u8> = None;
    for (i, b) in found.iter().enumerate() {
        if b.level > 0 {
            let open = b.text.trim_end().ends_with(['?', '？', '؟', '…', ':']) || b.text.trim_end().ends_with("...");
            asks = if open { Some(asks.map_or(b.level, |l| l.min(b.level))) } else { asks.filter(|l| *l < b.level) };
        }
        let (text, (told, day)) = (&parts[i].0, &days[i]);
        if text.is_empty() || old(*day) || listed[i] && date(&b.text).is_some_and(|d| d.1.start == 0) {
            continue;
        }
        let numbers = text.split(' ').filter(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).chars().all(|c| c.is_ascii_digit()) && w.chars().any(|c| c.is_ascii_digit())).count();
        let fact = numbers > 1 && day.is_none() && text.split(' ').next().is_some_and(|w| w.chars().all(|c| c.is_ascii_digit())) && size(text) >= 5.0;
        let news = !told.is_empty() && size(text) >= 3.5;
        if b.linked && b.level == 0 && !fact && !news {
            if b.on.value().name() == "p" {
                tied.extend(sentences(text).into_iter().filter(|s| whole(s) && s.ends_with(ends)).map(|text| Said { text, level: 0, node: b.on.id(), date: String::new(), at: i, answers: asks.is_some() }));
            }
            continue;
        }
        if b.level > 1 && size(text) < 5.0 && !text.ends_with(ends) && found.get(i + 1).is_some_and(|n| n.level > 0 && n.level < b.level) {
            continue;
        }
        let low = text.to_lowercase();
        let kept = ["updated", "posted", "published", "modified", "since", "aktualisiert", "veröffentlicht", "stand", "mis à jour", "publié", "actualizado", "publicado", "aggiornato", "atualizado", "bijgewerkt", "更新"].iter().any(|k| low.contains(k));
        let place = !kept && b.level != 1 && when.is_none() && day.is_some() && told.is_empty() && i < 12 && size(text) <= 9.0 && !text.ends_with(ends) && sentences(text).len() == 1;
        if place {
            if held(i, false) { when = Some(text.clone()) }
            continue;
        }
        let mut all = sentences(text);
        if all.len() > 1 {
            all.retain(|s| !["see ", "read ", "click ", "siehe ", "voir "].iter().any(|k| s.to_lowercase().starts_with(k)));
        }
        let text = &if all.len() == 1 || b.level == 0 && all.len() > 1 { all.join(" ") } else { text.clone() };
        let short = all.len() > 1 && size(text) <= SCENE && all.iter().any(|s| size(s) <= 3.0) && all.iter().all(|s| s.ends_with(ends));
        let after = i > 0 && found[i - 1].level == 1 && !b.linked && size(text) >= 5.0 && !text.contains([':', '|', '/']);
        let tail = b.level > 0 && all.len() > 1 && all.last().is_some_and(|s| !s.ends_with(ends) && size(s) < 2.5);
        let bits = if tail { vec![all[..all.len() - 1].join(" ")] } else if b.level > 0 && size(text) <= SOLE || short { vec![text.clone()] } else { all };
        let turns = ["however", "but", "yet", "unfortunately", "jedoch", "aber", "doch", "allerdings", "leider", "mais", "cependant", "toutefois", "pourtant", "pero", "ma", "però", "tuttavia", "mas", "porém", "maar", "echter"];
        let next: Vec<bool> = (0..bits.len()).map(|k| bits.get(k + 1).is_some_and(|n: &String| split(n).first().is_some_and(|w| turns.contains(&w.as_str())))).collect();
        for (k, (s, turned)) in bits.into_iter().zip(next).enumerate() {
            if turned || k > 0 && b.level == 0 && trails(&s) { continue }
            let own = b.level > 0 || short || fact || news || after || s.ends_with(ends);
            let year = s.trim_end_matches(['.', ')', '!']).rsplit([' ', '(']).next().and_then(|w| w.parse::<i64>().ok()).filter(|y| (2000..2100).contains(y));
            let past = year.zip(newest).is_some_and(|(y, n)| (n - 1) / 372 - y > 1);
            if own && !past && whole(&s) && size(&s) >= if b.level > 0 { 2.2 } else { 3.0 } && !list.iter().any(|l| l.text == s) {
                list.push(Said { text: s, level: b.level, node: b.on.id(), date: told.clone(), at: i, answers: asks.is_some() && b.level == 0 });
            }
        }
    }
    let heads = found.iter().enumerate().filter(|(_, b)| b.level > 0).map(|(i, b)| (i, b.level, b.text.clone())).collect();
    let phrase = found.iter().take(4).find(|b| b.level == 0 && !b.linked && b.on.value().name() == "p" && (4.0..=OPENING).contains(&size(&b.text)) && !b.text.ends_with(ends) && whole(&b.text) && date(&b.text).is_none() && !b.text.contains([':', '|']) && (b.text.starts_with(char::is_lowercase) || ["A ", "An ", "Ein ", "Eine ", "Un ", "Une ", "Una ", "Een "].iter().any(|a| b.text.starts_with(a)))).map(|b| b.text.clone());
    let mut fresh: Vec<(usize, ego_tree::NodeId, String, String)> = vec![];
    for (i, b) in found.iter().enumerate() {
        let next = found.get(i + 1).filter(|n| b.level > 0 && n.level == 0 && !(parts[i + 1].2.is_some() && parts[i + 1].0.is_empty() && label[i + 1] != Some(i)) && (akin(&b.on, &n.on) || b.on.parent().is_some_and(|p| p.id() == n.on.id()))).map(|n| format!("{} {}", b.text, n.text));
        if let Some((line, day)) = release(&b.text).or_else(|| next.and_then(|t| release(&t))) && !fresh.iter().any(|f| f.2 == line) {
            fresh.push((i, b.on.id(), line, day));
        }
    }
    let mut facts: Vec<Said> = vec![];
    for e in crate::page::every(all, "nav a, header a").into_iter() {
        if e.ancestors().filter_map(ElementRef::wrap).chain([e]).any(|x| matches!(x.value().name(), "footer" | "template" | "noscript" | "dialog" | "aside") || x.value().attr("hidden").is_some() || x.value().attr("aria-hidden") == Some("true")) {
            continue;
        }
        let text = crate::page::words(&e);
        if proof(&text) && whole(&text) && !facts.iter().any(|f| f.text == text) {
            facts.push(Said { text, level: 0, node: e.id(), date: String::new(), at: 0, answers: false });
        }
    }
    let newest = fresh.pop().filter(|_| fresh.is_empty());
    Page { rows: rows(&found), list, heads, when, loose, phrase, tied, facts, newest, text: found.iter().map(|b| b.text.as_str()).collect::<Vec<_>>().join(" "), lines: spoken(&found.iter().map(|b| b.text.as_str()).collect::<Vec<_>>()), blocks: count, words, links }
}

fn subject<'a>(says: &'a str, name: &str) -> Option<&'a str> {
    let first = name.split(' ').next().filter(|w| w.chars().count() > 2 && !matches!(w.to_lowercase().as_str(), "the" | "der" | "die" | "das" | "les" | "los" | "las")).unwrap_or(name);
    let from = ["", "the ", "der ", "die ", "das ", "la ", "le ", "el ", "il ", "l'", "l’"].into_iter().filter(|a| says.get(..a.len()).is_some_and(|s| s.to_lowercase() == *a));
    from.flat_map(|a| [name, first].into_iter().map(move |n| (a.len(), n))).filter(|(_, n)| !n.is_empty()).find_map(|(a, n)| {
        let end = a + n.len();
        let rest = says.get(end..).filter(|_| says[a..end].to_lowercase() == n.to_lowercase())?;
        (!rest.starts_with(|c: char| c.is_alphanumeric() && !close_script(c))).then_some(rest)
    })
}

pub fn told_by(says: &str, name: &str) -> bool {
    subject(says, name).is_some_and(|rest| size(rest) >= 2.5)
}

pub fn names(says: &str, name: &str) -> bool {
    subject(says, name).is_some_and(|rest| size(rest) >= 3.0 && says.ends_with(ends))
}

pub fn defines(says: &str, name: &str) -> bool {
    let Some(rest) = subject(says, name) else { return false };
    let low = rest.trim_start_matches([',', ' ']).to_lowercase().replace('’', "'");
    let verbs = [
        "is a ", "is an ", "is the ", "is like ", "are a ", "are the ", "makes ", "helps ", "lets ", "ist ein", "ist der ", "ist die ", "ist das ", "hilft ", "est un", "est la ", "est le ", "est l'", "c'est un", "aide ", "es un", "es el ", "es la ", "ayuda ", "é um", "é o ", "é a ", "ajuda ", "è un", "è il ", "è la ", "aiuta ", "is een ", "is de ", "is het ", "helpt ", "は",
    ];
    size(rest) >= 2.5 && (verbs.iter().any(|v| low.starts_with(v)) || low.contains("ایک") && low.trim_end_matches(ends).ends_with("ہے"))
}

pub fn shorter(says: &str, name: &str) -> Option<String> {
    let last = name.rsplit(' ').next().unwrap_or("").to_lowercase();
    let parts: Vec<&str> = says.split(", ").collect();
    if parts.len() > 2 && last.chars().count() > 2 && size(parts[0]) <= 4.0 && parts[0].starts_with(char::is_uppercase) && parts[0].to_lowercase().split(' ').any(|w| w == last) && parts[2].starts_with(char::is_lowercase) && size(parts[1]) >= 2.0 && ["a ", "an ", "the "].iter().any(|a| parts[1].starts_with(a)) | parts[1].starts_with(char::is_uppercase) {
        let who = format!("{}, {}", parts[0], parts[1]);
        return Some(who).filter(|w| size(w) <= OPENING && whole(w));
    }
    let rest = subject(says, name).filter(|_| defines(says, name) && whole(says) && says.ends_with(ends))?;
    let low = rest.trim_start_matches([',', ' ']).to_lowercase().replace('’', "'");
    if !["is a ", "is an ", "are a ", "ist ein", "est un", "c'est un", "es un", "é um", "è un", "is een "].iter().any(|v| low.starts_with(v)) {
        return None;
    }
    let opens = [
        "designed", "built", "made", "created", "developed", "used", "intended", "that", "which", "where", "for", "with", "qui", "que", "pour", "avec", "conçu", "conçue", "destiné", "destinée", "zum", "zur", "für", "mit", "para", "con", "diseñado", "diseñada", "che", "per", "progettato", "progettata", "com", "voor", "met", "ontworpen",
    ];
    let joined = ["un", "une", "a", "an", "die", "der", "das", "den", "dem", "which", "who", "whose", "où", "qui"];
    let begin = says.len() - rest.len();
    let bare = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let mut best = None;
    for (i, _) in says.match_indices(' ').filter(|x| x.0 > begin) {
        let (before, after) = (&says[..i], &says[i + 1..]);
        let (word, back) = (bare(after.split(' ').next().unwrap_or("")), before.rsplit(' ').next().unwrap_or(""));
        let comma = before.ends_with(',');
        let first = before[begin..].split(' ').filter(|w| ["a", "an", "un", "une", "ein", "eine", "una", "um", "uma", "een"].contains(w)).count() == 1;
        let mixed = before.split(' ').any(|w| ["between", "both", "mix", "blend", "cross", "combination", "half", "entre", "mélange", "zwischen", "mischung", "mezcla", "tra", "mix"].contains(&bare(w).as_str()));
        let next = ["and a ", "and an ", "et un ", "et une ", "und ein ", "und eine ", "y un ", "y una ", "e un ", "e una ", "e um ", "e uma ", "en een "].iter().any(|k| after.starts_with(k));
        if next && first && !mixed && size(before) <= OPENING && size(&before[begin..]) >= 5.0 && whole(before) {
            best = Some(before.to_string());
            continue;
        }
        if comma && !joined.contains(&word.as_str()) && !opens.contains(&word.as_str()) || !comma && !opens.contains(&word.as_str()) || opens.contains(&bare(back).as_str()) || ["people", "those", "anyone", "everyone", "someone", "personnes", "ceux", "menschen", "alle", "personas", "persone", "pessoas", "mensen"].contains(&bare(back).as_str()) {
            continue;
        }
        let cut = before.trim_end_matches(',');
        if size(cut) <= OPENING && size(&cut[begin..]) >= 5.0 && whole(cut) { best = Some(cut.to_string()) }
    }
    best
}

pub fn release(text: &str) -> Option<(String, String)> {
    let label = ["the", "latest", "current", "newest", "stable", "source", "public", "official", "release", "version"];
    let bare = |w: &str| w.trim_end_matches(':').to_lowercase();
    let words: Vec<&str> = text.split(' ').collect();
    let k = words.iter().position(|w| !label.contains(&bare(w).as_str()))?;
    let has = |any: &[&str]| words[..k].iter().any(|w| any.contains(&bare(w).as_str()));
    let number = words[k].trim_end_matches(['.', ',', ':']);
    let bits: Vec<&str> = number.strip_prefix('v').unwrap_or(number).split('.').collect();
    if !has(&["latest", "current", "newest"]) || !has(&["release", "version"]) || bits.len() < 2 || bits.iter().any(|b| b.is_empty() || !b.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let line = format!("{} {number}", words[..k].join(" "));
    let rest = text.get(line.len()..)?;
    let (_, at) = date(rest)?;
    let between = rest[..at.start].trim().trim_start_matches([',', '.']).trim().to_lowercase();
    let held = between.strip_suffix('(').map(str::trim);
    let near = matches!(between.as_str(), "" | "-" | "–" | "released" | "released on" | "from") || held.is_some_and(|b| b.split_whitespace().count() <= 2 && b.chars().all(|c| c.is_alphabetic() || c == ' '));
    near.then(|| (line, rest[at].to_string()))
}

pub fn half(says: &str) -> Option<String> {
    let bare = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase().replace('’', "'");
    let doubt = [
        "not", "no", "never", "none", "neither", "nor", "cannot", "without", "only", "just", "if", "unless", "until", "till", "but", "except", "provided", "when", "whenever", "while", "where", "once", "although", "though", "because", "since", "however", "yet", "whether", "either", "both", "between", "or", "than", "as", "more", "less", "fewer", "better", "worse", "most", "least", "rather", "compared", "like",
        "unlike", "similar", "same", "equal", "different", "instead", "almost", "nearly", "hardly", "barely", "too", "so", "that", "which", "who", "whose", "may", "might", "could", "would", "should", "must", "was", "were", "had", "did",
    ];
    let all: Vec<String> = says.split(' ').map(bare).collect();
    if !says.ends_with('.') || sentences(says).len() != 1 || all.iter().any(|w| doubt.contains(&w.as_str()) || w.ends_with("n't")) {
        return None;
    }
    let (left, right) = says.split_once(" and ")?;
    let left = left.strip_suffix(',').unwrap_or(left);
    let one = ["is", "has"];
    let many = ["are", "have"];
    let words: Vec<String> = left.split(' ').map(bare).collect();
    let verbs: Vec<usize> = (0..words.len()).filter(|i| one.contains(&words[*i].as_str()) || many.contains(&words[*i].as_str())).collect();
    let &[at] = verbs.as_slice() else { return None };
    let single = one.contains(&words[at].as_str());
    let mut next = right.split(' ').map(bare);
    let first = next.next()?;
    let verb = if first == if single { "it" } else { "they" } { next.next()? } else { first };
    let agrees = if single { one.contains(&verb.as_str()) } else { many.contains(&verb.as_str()) };
    let plain = !left.contains([',', ';', ':', '(', ')', '–', '—', '\'', '?', '!']);
    (agrees && plain && (1..=5).contains(&at) && words.len() > at + 1 && whole(left) && (3.5..=SCENE).contains(&size(left))).then(|| left.to_string())
}

pub fn invites(s: &str) -> bool {
    let low = s.to_lowercase().replace('’', "'");
    [
        "newsletter", "subscribe", "sign up for our", "sign up to", "mailing list", "stay informed", "stay up to date", "stay in the loop", "keep up to date", "follow us", "iscriviti", "iscrivetevi", "restare informat", "seguici", "abonnez", "inscrivez-vous", "suivez-nous", "restez informé", "suscríb", "suscrib", "síguenos", "abonnier", "melde dich", "melden sie sich", "folge uns", "folgen sie uns", "inscreva-se", "siga-nos", "schrijf je in", "meld je aan", "volg ons", "メルマガ", "ニュースレター", "نیوز لیٹر", "النشرة البريدية",
    ].iter().any(|k| low.contains(k))
}

pub fn title(text: &str) -> String {
    let sign = |c: char| matches!(c, '•' | '»' | '›' | '«' | '‹') || ('\u{2190}'..'\u{3000}').contains(&c) || c >= '\u{1f000}' && c < '\u{20000}' || c == '\u{fe0f}';
    let even: String = text.chars().map(|c| if sign(c) { " | ".to_string() } else { c.to_string() }).collect();
    let menu = |b: &str| matches!(b.to_lowercase().as_str(), "home" | "homepage" | "home page" | "start" | "startseite" | "start page" | "accueil" | "page d'accueil" | "inicio" | "início" | "página inicial" | "página de inicio" | "ホーム" | "トップページ" | "トップ" | "home pagina" | "صفحۂ اول" | "سرورق" | "الرئيسية" | "الصفحة الرئيسية");
    let mut bits = vec![];
    let mut rest = even.as_str();
    loop {
        let next = [" | ", "｜", " – ", " — ", " -- ", " - ", " · "].iter().filter_map(|s| rest.find(s).map(|i| (i, *s))).min_by_key(|x| x.0);
        bits.push((next.map_or(rest, |(i, _)| &rest[..i]).trim(), next.map_or("", |x| x.1)));
        let Some((i, s)) = next else { break };
        rest = &rest[i + s.len()..];
    }
    let clean = |b: &str| {
        let low = b.to_lowercase();
        let head = ["homepage ", "home page "].iter().find(|h| low.starts_with(**h) && low.len() == b.len()).map_or(b, |h| &b[h.len()..]);
        let low = head.to_lowercase();
        let tail = [" homepage", " home page"].iter().find(|h| low.ends_with(**h) && low.len() == head.len()).map(|h| &head[..head.len() - h.len()]);
        tail.map_or(head, |t| t.trim_end_matches("'s").trim_end_matches("’s")).trim().to_string()
    };
    let kept: Vec<(String, &str)> = bits.iter().filter(|b| !b.0.is_empty() && !menu(b.0)).map(|b| (clean(b.0), b.1)).collect();
    if kept.is_empty() {
        return text.to_string();
    }
    let n = kept.len();
    kept.into_iter().enumerate().map(|(i, (b, s))| if i + 1 < n { format!("{b}{s}") } else { b }).collect()
}

pub fn secs(text: &str) -> f64 {
    let close = text.chars().filter(|c| close_script(*c) && c.is_alphanumeric()).count() as f64;
    let open: String = text.chars().map(|c| if close_script(c) { ' ' } else { c }).collect();
    let letters = open.chars().filter(|c| c.is_alphanumeric()).count() as f64;
    f64::max(2.3, 1.2 + close * 0.13 + (open.split_whitespace().count() as f64 * 0.25).max(letters * 0.045))
}

pub fn act(w: &str) -> bool {
    let low = w.to_lowercase().replace("don't", "never").replace("don’t", "never");
    let bits: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|b| !b.is_empty()).collect();
    let lose = ["never", "click", "contact", "prior", "previous", "older", "sponsor", "sponsors", "sponsoring", "learn", "newsletter", "notes", "touch", "involved", "help", "directions", "kontakt", "contacto", "contatto", "contato"];
    let first = ["get", "buy", "book", "order", "submit", "register", "download", "start", "try", "shop", "join", "donate", "install", "reserve", "apply", "give"];
    let any = [
        "kaufen", "buchen", "bestellen", "anmelden", "herunterladen", "spenden", "spende", "reservieren", "don", "donner", "soutenir", "doar", "donar", "dona", "acheter", "réserver", "commander", "télécharger", "inscrire", "comprar", "reservar", "descargar", "inscribirse", "baixar", "tickets", "billets", "billetterie", "biglietti", "entradas", "bilhetes", "acquista", "prenota", "scarica", "iscriviti", "kopen", "boeken", "downloaden", "aanmelden", "reserveren",
    ];
    let inside = ["購入", "予約", "申し込", "ダウンロード", "注文", "خرید", "ڈاؤن لوڈ", "رجسٹر", "اشتر", "احجز", "تحميل", "سجل", "تبرع"];
    let from = usize::from(bits.len() > 1 && matches!(bits[0], "now" | "please" | "free"));
    !bits.iter().any(|b| lose.contains(b)) && (bits.get(from).is_some_and(|b| first.contains(b)) || bits.iter().any(|b| any.contains(b)) || inside.iter().any(|k| low.contains(k)))
}

pub fn tight(text: &str) -> String {
    let bits: Vec<&str> = text.split(' ').collect();
    let digit = |w: &str| w.chars().any(|c| c.is_ascii_digit());
    let bare = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let unit = |w: &str| month(&bare(w)).is_some() || matches!(w.trim_end_matches(['.', ',', '!']), "€" | "$" | "£" | "¥" | "%" | "EUR" | "USD" | "GBP" | "CHF" | "AED" | "PKR" | "km" | "kg" | "am" | "pm" | "Uhr" | "&" | "–" | "-");
    let mut out = String::new();
    for (i, w) in bits.iter().enumerate() {
        out += w;
        let Some(next) = bits.get(i + 1) else { break };
        let name = w.starts_with(char::is_uppercase) && w.chars().all(|c| c.is_alphanumeric()) && digit(next) && next.starts_with(|c: char| c.is_ascii_digit());
        let version = next.split_once('.').is_some_and(|(a, b)| !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.starts_with(|c: char| c.is_ascii_digit()));
        let glue = version || digit(w) && unit(next) || unit(w) && digit(next) || name;
        out.push(if glue { '\u{a0}' } else { ' ' });
    }
    out
}

pub fn cut(text: &str) -> String {
    let at = crate::lang::starts(text);
    let mut out = String::new();
    for (k, i) in at.iter().enumerate() {
        let bit = &text[*i..at.get(k + 1).copied().unwrap_or(text.len())];
        out += bit;
        if k + 1 < at.len() && !bit.ends_with(char::is_whitespace) {
            out.push('\u{200b}');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_spelled_as_written_and_a_line_loses_it() {
        assert_eq!(spelled("lumo-museum", "Welcome to the Lumo Museum!").as_deref(), Some("Lumo Museum"));
        assert_eq!(spelled("lumo-museum", "Old lamps of Lumo"), None);
        assert_eq!(nameless("Lumo is a free lamp for all", "Lumo").as_deref(), Some("A free lamp for all"));
        assert_eq!(nameless("Lumo shop｜light for every house", "Lumo shop").as_deref(), Some("Light for every house"));
        assert_eq!(nameless("Lumo makes lamps", "Lumo"), None);
        assert_eq!(nameless("Draw freely.", "Lumo").as_deref(), Some("Draw freely."));
        let page = |all: &[&str]| all.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let two = page(&["14,000 lamps burning", "We look after 12,000 lamps burning"]);
        assert!(doubtful(&two[0], &two, 2098) && doubtful(&two[1], &two, 2098));
        for (says, other, doubt) in [
            ("Today 14,000 lamps", "12,000 lamps", false),
            ("12,000 lamps", "Today 14,000 lamps", true),
            ("14,000 lamps", "In 2091 we had 12,000 lamps", false),
            ("In 2091 we had 12,000 lamps", "14,000 lamps", true),
            ("In 2097 we had 13,000 lamps", "In 2091 we had 12,000 lamps", false),
            ("14,000 lamps", "14.000 lamps in the city", false),
            ("14k lamps", "14,200 lamps", false),
            ("2.1 million lamps", "3 million lamps", true),
            ("5 days of light", "5 years of light", false),
            ("Lit in 5 days", "Mended in 3 days", false),
            ("20% more light", "30% more light", true),
            ("The 12 parts", "The 12 parts of a lamp", false),
            ("Lumo 3.2 burns 14,000 lamps", "Lumo 3.1 burns 12,000 lamps", false),
            ("Founded in 1998 with love", "Moved in 2004 with love", false),
        ] {
            assert_eq!(doubtful(says, &page(&[says, other]), 2098), doubt, "{says} / {other}");
        }
        assert_eq!(spoken(&["14,000", "lamps burning"]).last().unwrap(), "14,000 lamps burning");
        assert!(heads_a_list("The Twelve Parts") && heads_a_list("Fünf Gründe für Licht") && !heads_a_list("Light for every house") && !heads_a_list("Open since 1998"));
        assert!(passing("Exhibition of old lamps") && !passing("Old lamps and new light") && passing("New lamps in the shop"));
    }

    fn read(body: &str) -> Page {
        page(&Html::parse_document(&format!("<html><body>{body}</body></html>")))
    }

    fn all(body: &str) -> Vec<String> {
        read(body).list.into_iter().map(|s| s.text).collect()
    }

    #[test]
    fn a_line_is_a_whole_thought_or_is_not_there() {
        assert_eq!(all("<p>SQLite is small, fast, self-contained, high-reliability, full-featured and</p>"), Vec::<String>::new());
        assert_eq!(all("<div>Small. Fast. Reliable.<br>Choose any three.</div>"), ["Small. Fast. Reliable. Choose any three."]);
        assert_eq!(all("<div>SQLite is <a href=\"/m\">the most used</a> database engine <b>in the world</b>.</div>"), ["SQLite is the most used database engine in the world."]);
        assert_eq!(all("<h6>Descubra como Python está presente em seu dia-a-dia.</h6>"), ["Descubra como Python está presente em seu dia-a-dia."]);
    }

    #[test]
    fn a_date_goes_only_with_its_own_label() {
        let rows = [("Last day to hand in a lamp", "March 3, 2098"), ("Cheap tickets end", "March 9, 2098"), ("Last day to sign up", "May 2, 2098")];
        let all = |f: &dyn Fn(&str, &str) -> String| rows.iter().map(|r| f(r.0, r.1)).collect::<String>();
        let talk: String = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"].iter().map(|n| format!("<p>We build number {n} of the small lamps together.</p>")).collect();
        let cases: Vec<(&str, String, bool)> = vec![
            ("spans, label first", format!("<div>{}</div>", all(&|l, v| format!("<div><strong>{l}</strong><span>{v}</span></div>"))), true),
            ("spans, date first", format!("<div>{}</div>", all(&|l, v| format!("<div><span>{v}</span><strong>{l}</strong></div>"))), true),
            ("divs, label first", format!("<div>{}</div>", all(&|l, v| format!("<div><div>{l}</div><div>{v}</div></div>"))), true),
            ("divs, date first", format!("<div>{}</div>", all(&|l, v| format!("<div><div>{v}</div><div>{l}</div></div>"))), true),
            ("flat, label first", format!("<div>{}</div>", all(&|l, v| format!("<p>{l}</p><p>{v}</p>"))), true),
            ("flat, date first", format!("<div>{}</div>", all(&|l, v| format!("<p>{v}</p><p>{l}</p>"))), true),
            ("dl, label first", format!("<dl>{}</dl>", all(&|l, v| format!("<dt>{l}</dt><dd>{v}</dd>"))), true),
            ("dl, date first", format!("<dl>{}</dl>", all(&|l, v| format!("<dt>{v}</dt><dd>{l}</dd>"))), true),
            ("table, label first", format!("<table>{}</table>", all(&|l, v| format!("<tr><td>{l}</td><td>{v}</td></tr>"))), true),
            ("table, date first", format!("<table>{}</table>", all(&|l, v| format!("<tr><td>{v}</td><td>{l}</td></tr>"))), true),
            ("table, date last of three", format!("<table>{}</table>", all(&|l, v| format!("<tr><td>{l}</td><td>Hall of lamps</td><td>{v}</td></tr>"))), true),
            ("headings, date below", format!("<section>{}</section>", all(&|l, v| format!("<h3>{l}</h3><p>{v}</p>"))), true),
            ("headings, date above", format!("<section>{}</section>", all(&|l, v| format!("<p>{v}</p><h3>{l}</h3>"))), true),
            ("no gap between label and date", format!("<div>{}</div>", all(&|l, v| format!("<div><b>{l}</b>{v}</div>"))), false),
            ("labels in the row above", format!("<table><tr>{}</tr><tr>{}</tr></table>", all(&|l, _| format!("<th>{l}</th>")), all(&|_, v| format!("<td>{v}</td>"))), false),
            ("a date too many", format!("<div><p>January 2, 2098</p>{}</div>", all(&|l, v| format!("<p>{l}</p><p>{v}</p>"))), false),
        ];
        for (name, part, sure) in cases {
            for before in [talk.as_str(), ""] {
                let page = read(&format!("<h1>Lumen workshop</h1>{before}<h2>Important dates</h2>{part}"));
                let got: Vec<(&str, &str)> = page.list.iter().filter(|s| !s.date.is_empty()).map(|s| (s.text.as_str(), s.date.as_str())).collect();
                assert!(got.iter().all(|g| rows.contains(g)), "{name}: {got:?}");
                assert!(before.is_empty() || got.is_empty() != sure, "{name}: {got:?}");
                assert_eq!(page.when, None, "{name}");
            }
        }
        let one = read(&format!("<h1>Lumen workshop</h1>{talk}<dl><dt>Last day to hand in a lamp</dt><dd>March 3, 2098</dd><dt>Cheap tickets end</dt><dd>Harbour hall</dd></dl>"));
        assert!(one.list.iter().filter(|s| !s.date.is_empty()).all(|s| s.text == "Last day to hand in a lamp"));
    }

    #[test]
    fn a_line_with_its_own_date_and_title_leaves_other_dates_alone() {
        let (one, two) = ("07 Feb 2098 » Why we joined the lamp team", "Why we left the old harbour | 9 March 2098");
        let news = [("The big lamp is out now", "1 June 2098"), ("The small lamp is out now", "3 July 2098")];
        let below = |k: usize| format!("<h3>{}</h3><p>{}</p>", news[k].0, news[k].1);
        let above = |k: usize| format!("<p>{}</p><h3>{}</h3>", news[k].1, news[k].0);
        let cases = [
            ("lines, then news with the date below", format!("<div><p>{one}</p><p>{two}</p>{}{}</div>", below(0), below(1))),
            ("lines, then news with the date above", format!("<div><p>{one}</p><p>{two}</p>{}{}</div>", above(0), above(1))),
            ("lines after the news", format!("<div>{}{}<p>{one}</p><p>{two}</p></div>", below(0), below(1))),
            ("line, news, line, news, date below", format!("<div><p>{one}</p>{}<p>{two}</p>{}</div>", below(0), below(1))),
            ("line, news, line, news, date above", format!("<div><p>{one}</p>{}<p>{two}</p>{}</div>", above(0), above(1))),
            ("every news in its own box", format!("<div><p>{one}</p><div>{}</div><p>{two}</p><div>{}</div></div>", below(0), below(1))),
            ("a list, then news", format!("<ul><li>{one}</li><li>{two}</li></ul><div>{}{}</div>", below(0), below(1))),
        ];
        for (name, part) in cases {
            let page = read(&format!("<h1>Lumen workshop</h1><h2>News</h2>{part}"));
            let mut got: Vec<(&str, &str)> = page.list.iter().filter(|s| !s.date.is_empty()).map(|s| (s.text.as_str(), s.date.as_str())).collect();
            let mut want = vec![("Why we joined the lamp team", "07 Feb 2098"), ("Why we left the old harbour", "9 March 2098"), news[0], news[1]];
            got.sort();
            want.sort();
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn a_date_in_three_pieces_gets_its_spaces() {
        for (text, told) in [("31August2098", "31 August 2098"), ("7Sept2098", "7 Sept 2098"), ("August2098", "August 2098"), ("Out on 31August2098", "Out on 31 August 2098"), ("31 August 2098", "31 August 2098"), ("B31August2098", "B31August2098"), ("Lamp31", "Lamp31"), ("12th May 2098", "12th May 2098"), ("Mars500", "Mars500")] {
            assert_eq!(unglued(text), told);
        }
        let page = read("<div><div><time><span>31</span><span>August</span><span>2098</span></time><div><a>The old lamp shop closes its doors</a></div></div></div>");
        assert!(page.list.iter().any(|s| s.text == "The old lamp shop closes its doors" && s.date == "31 August 2098"));
    }

    #[test]
    fn a_whole_sentence_after_a_bare_date_keeps_it() {
        let page = read("<h1>Lumen workshop</h1><h2>Notes</h2><ul><li><time>2098-11-30</time> The less you light, the more you see at night. (Mira)</li><li><time>2098-10-02</time> Harbour hall, Lamp Street, London.</li></ul><p>2098-09-01</p>");
        let got: Vec<(&str, &str)> = page.list.iter().map(|s| (s.text.as_str(), s.date.as_str())).collect();
        assert!(got.contains(&("The less you light, the more you see at night.", "2098-11-30")), "{got:?}");
        assert!(got.iter().all(|g| !g.0.starts_with("Harbour hall")), "{got:?}");
    }

    #[test]
    fn a_name_is_short_and_says_whose_page_it_is() {
        for s in ["Lumen Workshop", "The National Museum of Lamps and Lanterns", "St. Mary Lamps", "中川ランプ店", "Lamps!"] {
            assert!(named(s), "{s}");
        }
        for s in ["Home", "Startseite", "", "The Lamp House Home The Lamp House is the only free lamp house in the hills. The lamps are a joy to all", "We build small lamps for every home, garden and harbour in town"] {
            assert!(!named(s), "{s}");
        }
    }

    #[test]
    fn lines_about_using_the_website_are_no_message() {
        for s in ["You might also like", "Lamp days have been highlighted.", "You'll receive an email shortly with your unique code.", "Your bag is currently empty.", "Das könnte Ihnen auch gefallen", "あなたにおすすめの読み物", "Sort by price", "We use cookies to light your way."] {
            assert!(operates(s), "{s}");
        }
        for s in ["Receive an email when your lamp goes out.", "A bag for every lamp.", "Filter lamps and photos in seconds.", "Every purchase supports our work.", "You will like this light."] {
            assert!(!operates(s), "{s}");
        }
        let side = read("<h1>Lumen workshop</h1><div role=\"complementary\"><p>We mark the busy days in the calendar.</p></div><div><h3>A letter from the lamp house</h3><p>We write to you once in every month.</p><form><input type=\"email\"></form></div><section><h2>Every lamp is made by hand here.</h2></section>");
        let got: Vec<&str> = side.list.iter().map(|s| s.text.as_str()).collect();
        assert!(got.contains(&"Every lamp is made by hand here."), "{got:?}");
        assert!(!got.iter().any(|t| t.contains("busy days") || t.contains("letter") || t.contains("once in every month")), "{got:?}");
        let land = read("<div><h1>Lamps that light your way home</h1><p>Our small lamps burn for a whole winter.</p><form><input type=\"email\"></form></div>");
        assert!(land.list.iter().any(|s| s.text == "Our small lamps burn for a whole winter."));
    }

    #[test]
    fn the_rest_of_a_sentence_and_the_words_of_a_manual_are_left_out() {
        let page = read("<h1>Lumen workshop</h1><p>Your gift could pay for a small lamp. Enabling a child to read at night in comfort. Reading by lamp light is a joy for all.</p><h2>Bringing light to every home.</h2><div role=\"alert\"><h3>Still thinking about a lamp? There's time!</h3></div><div class=\"mega-menu__footer\"><h3>Join the club of lamp friends</h3></div>");
        let got: Vec<&str> = page.list.iter().map(|s| s.text.as_str()).collect();
        assert!(!got.iter().any(|t| t.contains("Enabling") || t.contains("lamp friends")), "{got:?}");
        assert!(got.iter().any(|t| t.contains("Bringing light")) && got.iter().any(|t| t.contains("Reading by lamp")) && got.iter().any(|t| t.contains("Still thinking")), "{got:?}");
        assert!(manual("Multiple -f options may be given.") && manual("Now with --no-light."));
        assert!(!manual("Hand-made lamps - small and warm") && !manual("From 5 - 9 lamps"));
    }

    #[test]
    fn a_denial_without_a_subject_does_not_stand_alone() {
        for s in ["Not supported by all lamps or sockets.", "Not available in every shop.", "Nicht für Kinder geeignet.", "Non compris dans le prix."] {
            assert!(denies(s), "{s}");
        }
        for s in ["Not just a lamp.", "Not every lamp is the same.", "Nicht nur eine Lampe.", "No ads, no tracking.", "Never miss a lamp again!", "Our lamps do not break."] {
            assert!(!denies(s), "{s}");
        }
    }

    #[test]
    fn a_range_of_days_stays_whole() {
        for text in ["Lamps by the sea: 12th-15th May 2027", "Lamps by the sea: 12th – 15th May 2027", "Lamps by the sea: 12-15 May 2027"] {
            let (says, told, day) = dated(text);
            assert!(says == text && told.is_empty() && day.is_some(), "{says} | {told}");
        }
        assert_eq!(dated("Lamps by the sea | 12th-15th May 2027").1, "12th-15th May 2027");
        assert_eq!(dated("12th - 15th May 2027 | Lamps by the sea"), ("Lamps by the sea".into(), "12th - 15th May 2027".into(), dated("15 May 2027").2));
    }

    #[test]
    fn short_headings_under_one_heading_become_a_list() {
        let part = |h: &str| format!("<h3>{h}</h3><p>Four or more words tell it.</p>");
        let list = |top: &str, items: &[&str]| read(&format!("<h1>Lumen</h1>{top}{}", items.iter().map(|i| part(i)).collect::<String>())).rows;
        let found = list("<h2>What we repair</h2>", &["1. Lamps", "2. Old radios", "3. Clocks"]);
        assert_eq!(found[0].says(), "What we repair: Lamps, Old radios, Clocks");
        let seven = ["Lamps", "Radios", "Clocks", "Toys", "Bikes", "Chairs", "Tools"];
        let part = &list("<h2>Seven repairs</h2>", &seven)[0];
        assert_eq!((part.items.len(), part.of), (4, 7));
        for (top, items) in [
            ("<h2>All repairs</h2>", &seven[..]), ("<h2>Eight repairs</h2>", &seven[..]), ("<h2>Get started</h2>", &seven[..3]), ("<h2>Who are we?</h2>", &seven[..3]),
            ("<h2>What we repair</h2>", &["Lamps", "Radios", "Cookie settings"][..]), ("<h2>What we repair</h2>", &["Who?", "What?", "Where?"][..]), ("<h2>What we repair</h2>", &seven[..2]), ("", &seven[..3]),
        ] {
            assert!(list(top, items).is_empty(), "{top} {items:?}");
        }
        assert!(read("<h1>Lumen</h1><h2>What we repair</h2><h3>Lamps</h3><h3>Radios</h3><h3>Clocks</h3>").rows.is_empty());
    }

    #[test]
    fn a_date_on_the_logo_needs_its_year_on_the_page_and_a_day_to_come() {
        for (since, y, m, d) in [(20812, 2026, 12, 25), (21243, 2028, 2, 29), (20819, 2027, 1, 1), (20878, 2027, 3, 1)] {
            assert_eq!(day_of(since), y * 372 + (m - 1) * 31 + d);
        }
        let on = |y: i64, m: i64, d: i64| y * 372 + (m - 1) * 31 + d;
        let says = "Lumen Fair 19th – 22nd August 2027";
        let when = |title: &str, page: &str, today: i64| logo_date(says, title, page, today);
        assert_eq!(when("Lumen Fair 2027", "", on(2026, 12, 25)).as_deref(), Some("19th – 22nd August 2027"));
        assert!(when("Lumen Fair", "Tickets for 2027 are here.", on(2027, 8, 22)).is_some());
        assert!(when("Lumen Fair", "Tickets are here.", on(2026, 12, 25)).is_none());
        assert!(when("Lumen Fair 2027", "", on(2027, 8, 23)).is_none());
    }

    #[test]
    fn a_menu_is_no_message() {
        let page = read("<ul><li><a href=\"/a\">Prior releases of the engine.</a></li><li><a href=\"/b\">About the people who work here.</a></li></ul><nav><p>Everything for your garden is here.</p></nav>");
        assert!(page.list.is_empty() && page.links == 2 && page.tied.is_empty());
        let page = read("<p>Git is <a href=\"/a\">lightning fast</a> and has a huge ecosystem of <a href=\"/b\">GUIs</a>, <a href=\"/c\">hosting services</a>, and <a href=\"/d\">command-line tools</a>.</p>");
        assert!(page.list.is_empty() && page.tied.len() == 1);
    }

    #[test]
    fn other_languages_are_read_the_same_way() {
        assert_eq!(all("<p>奈良で創業し、麻織物を中心にものづくりをしております。</p>"), ["奈良で創業し、麻織物を中心にものづくりをしております。"]);
        assert_eq!(all("<p>ہم ہر روز تازہ روٹی بناتے ہیں۔ یہ سب کے لیے ہے۔</p>"), ["ہم ہر روز تازہ روٹی بناتے ہیں۔"]);
        assert_eq!(all("<p>Wir backen z. B. Brot und Kuchen.</p>"), ["Wir backen z. B. Brot und Kuchen."]);
        assert!(size("日本の工芸を元気にする！") < SCENE);
    }

    #[test]
    fn a_date_belongs_to_its_news_and_old_news_goes() {
        let page = read("<div><p>07 Feb 2026 » Why I joined the team</p><h3>jq 1.8 is out now</h3><span>1 June 2025</span></div><div><h3>jq 1.5 is out now</h3><p>27 July 2015</p></div>");
        let got: Vec<(&str, &str)> = page.list.iter().map(|s| (s.text.as_str(), s.date.as_str())).collect();
        assert_eq!(got, [("Why I joined the team", "07 Feb 2026"), ("jq 1.8 is out now", "1 June 2025")]);
        for (text, told) in [("30 & 31 January 2027", "30 & 31 January 2027"), ("2026年10月15日", "2026年10月15日"), ("15.10.2025", "15.10.2025"), ("October 15, 2025", "October 15, 2025")] {
            assert_eq!(dated(text).1, told);
        }
        assert_eq!(tight("Out on 30 January 2027 with Python 3.14"), "Out on 30\u{a0}January\u{a0}2027 with Python\u{a0}3.14");
    }

    #[test]
    fn a_tile_that_is_one_link_keeps_its_sentence() {
        assert_eq!(all("<ul><li><a href=\"/a\"><strong>Logo sting</strong> <span>Your flat logo becomes solid metal.</span></a></li></ul>"), ["Your flat logo becomes solid metal."]);
    }

    #[test]
    fn the_button_is_the_main_act() {
        assert!(["Get tickets", "Buy now", "Submit a talk", "Jetzt kaufen", "今すぐ購入", "Free download"].iter().all(|w| act(w)));
        assert!(!["Contact us", "Prior releases", "Become a sponsor", "Read the book", "Get in touch"].iter().any(|w| act(w)));
    }

    #[test]
    fn a_long_definition_ends_at_its_last_whole_phrase() {
        let cut = |s: &str, n: &str| shorter(s, n).unwrap_or_default();
        assert_eq!(cut("Git is a free and open source distributed version control system designed to handle everything from small to very large projects with speed and efficiency.", "Git"), "Git is a free and open source distributed version control system");
        assert_eq!(cut("Donald E. Knuth, Professor Emeritus of The Art of Computer Programming at Stanford University, welcomes you to his home page.", "Don Knuth"), "Donald E. Knuth, Professor Emeritus of The Art of Computer Programming at Stanford University");
        assert_eq!(cut("Lumo is the only lamp that follows the day and never needs a switch in any room of the house at all.", "Lumo"), "");
        assert_eq!(cut("Lumo is a tool that makes the light follow you through the day and never needs a switch in any room.", "Lumo"), "");
        assert_eq!(cut("Lumo is a lamp for people who read at night and never want to get up again to switch off the light in the room.", "Lumo"), "");
        assert_eq!(cut("Lumo is a small and quiet reading lamp for people who read at night and", "Lumo"), "");
        assert_eq!(cut("Bread, butter and jam, all made here by hand.", "Lumo"), "");
    }

    #[test]
    fn a_title_loses_its_menu_words() {
        for (a, b) in [("Home ⚡ Zig Programming Language", "Zig Programming Language"), ("Don Knuth's Home Page", "Don Knuth"), ("Homepage Sito Ufficiale | Gallerie degli Uffizi", "Sito Ufficiale | Gallerie degli Uffizi"), ("Startseite - Lumo", "Lumo"), ("Home", "Home"), ("The Home Depot", "The Home Depot"), ("Lumo: lamps | Shop", "Lumo: lamps | Shop")] {
            assert_eq!(title(a), b);
        }
        assert!(invites("Iscriviti per restare informato!") && !invites("Sign up for a class.") && !act("(don't click here)") && act("Tickets") && act("Start Here") && act("Faire un don"));
        assert!(whole("Il sito ufficiale delle Gallerie degli Uffizi.") && !whole("Il est très grand."));
        assert_eq!(read("<p>May 12–18, 2027</p><p>We meet at the sea.</p>").when.as_deref(), Some("May 12–18, 2027"));
        assert_eq!(read("<p>May 12 - May 18, 2027</p><p>We meet at the sea.</p>").when.as_deref(), Some("May 12 - May 18, 2027"));
        assert_eq!(read("<p>September 7-10, 2027 | Vancouver, Canada + Online</p><p>We meet at the sea.</p>").when.as_deref(), Some("September 7-10, 2027 | Vancouver, Canada + Online"));
        assert_eq!(read("<p>22 Nov 2025 » Intel is listening, don't waste your shot.</p>").list[0].date, "22 Nov 2025");
        assert_eq!(read("<p><b>command line tool and library</b> for transferring data with URLs</p>").phrase.as_deref(), Some("command line tool and library for transferring data with URLs"));
    }

    #[test]
    fn a_note_that_ends_in_an_old_year_is_old_news() {
        assert_eq!(all("<p>5 May 2026</p><p>A post on moving from Solaris to Linux 2017.</p><p>We have made lamps since 1950.</p><p>« We must be neutral » : no !</p>"), ["We have made lamps since 1950."]);
    }

    #[test]
    fn an_event_has_its_date_and_a_page_has_no_updated_date_in_the_opening() {
        assert_eq!(read("<h1>A meeting for free software</h1><p>Brussels / 30 &amp; 31 January 2027</p>").when.as_deref(), Some("Brussels / 30 & 31 January 2027"));
        let loose = read("<h1>Boat care without the guesswork</h1><p>Lumo keeps small boats in good repair.</p><h2>News</h2><article><p>12 November 2026</p><h3>The winter checklist is out now</h3></article><p>5 December 2026</p><h2>Prices stay the same next year</h2><p>Every plan keeps its price.</p>");
        assert_eq!((loose.when, loose.loose), (None, vec!["5 December 2026".to_string()]));
        assert_eq!(read("<h1>How we mend a boat</h1><p>5 December 2026</p><p>We start with the hull.</p>").when, None);
        assert_eq!(read("<h1>A concert by the sea</h1><p>5 December 2027</p><p>We start at the pier.</p>").when.as_deref(), Some("5 December 2027"));
        assert_eq!(read("<h1>A meeting for free software</h1><p>Last updated 3 March 2026</p>").when, None);
    }

    #[test]
    fn an_answer_needs_its_question_and_the_bar_of_a_site_is_no_message() {
        let page = read("<header><p>We can do much thanks to you.</p></header><main><h3>For whom?</h3><p>People who want to free their work.</p><h4>In schools</h4><p>Teachers who want to share their lessons.</p><h3>Our work</h3><p>All this is free.</p><p>We host free tools for schools.</p></main>");
        assert_eq!(page.list.iter().map(|s| (s.text.as_str(), s.answers)).collect::<Vec<_>>(), [("People who want to free their work.", true), ("Teachers who want to share their lessons.", true), ("We host free tools for schools.", false)]);
    }

    #[test]
    fn half_a_sentence_is_said_only_when_it_stands_alone() {
        let first = |s: &str| half(s).unwrap_or_default();
        assert_eq!(first("Git is lightning fast and has a huge ecosystem of GUIs, hosting services, and command-line tools."), "Git is lightning fast");
        assert_eq!(first("SQLite source code is in the public-domain and is free to everyone to use for any purpose."), "SQLite source code is in the public-domain");
        assert_eq!(first("jq is written in portable C, and it has zero runtime dependencies."), "jq is written in portable C");
        for s in [
            "Lumo lamps are not cheap and are made to last for a very long time.",
            "Lumo lamps are free and are yours only if you pay for the post of the parcel.",
            "Our lamp is free until May and has a switch on the side of its foot.",
            "Our lamp is as bright and is as warm as the sun over the sea in summer.",
            "Our lamp is brighter and has more light than any other lamp in the town.",
            "The lamp is good for reading and writing in bed when all the others sleep.",
            "Our lamp is built by and is sold by two people in a small town by the sea.",
            "Bread and butter are on the table and have been there for a long time today.",
            "Our lamp is small and people have loved it for many years in every town here.",
            "Our lamp isn't small and is made for the large rooms of old houses.",
            "Our lamp, a small one, is bright and has a switch on the side of its foot.",
            "The lamp that is on the table is old and has a switch on the side of its foot.",
            "Our lamps are small and has a switch on the side of the foot of the lamp.",
        ] {
            assert_eq!(first(s), "", "{s}");
        }
    }

    #[test]
    fn a_version_is_the_newest_only_when_the_page_says_so() {
        let fresh = |s: &str| read(s).newest.map(|n| (n.2, n.3)).unwrap_or_default();
        let is = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(fresh("<div><h4>Latest source release</h4> <span>2.98.0</span> <a href=\"/n\">Release Notes</a> <time>(2026-12-21)</time></div>"), is("Latest source release 2.98.0", "2026-12-21"));
        assert_eq!(fresh("<div><h3>Latest Release</h3> <a href=\"/n\">Version 3.55.0</a> (2026-12-07). <a href=\"/d\">Download</a></div>"), is("Latest Release Version 3.55.0", "2026-12-07"));
        assert_eq!(fresh("<p>Lamps for all.<h3>Latest Release</h3><a href=\"/n\">Version 3.55.0</a> (2026-12-07)."), is("Latest Release Version 3.55.0", "2026-12-07"));
        assert_eq!(fresh("<p>Current version: 4.1, released on 3 March 2026.</p>"), is("Current version: 4.1", "3 March 2026"));
        for s in [
            "<div><h4>Release</h4><p>2.98.0 (2026-12-21)</p></div>",
            "<div><h4>Latest release</h4><p>2.98.0</p></div>",
            "<div><h4>Latest release</h4><p>2.98.0-rc1 (2026-12-21)</p></div>",
            "<div><h4>Latest news</h4><p>2.98.0 (2026-12-21)</p></div>",
            "<div><h4>Latest release</h4><p>2.98.0 mends a fault that we found on 2025-01-02.</p></div>",
            "<p>Latest version: 4.1 (2026-03-03)</p><p>Latest stable version: 3.9 (2026-02-03)</p>",
        ] {
            assert_eq!(fresh(s), is("", ""), "{s}");
        }
    }

    #[test]
    fn text_read_twice_is_mended_only_when_all_of_it_fits() {
        assert_eq!(mended("vestir, confecÃ§Ã£o, mÃ£os"), "vestir, confecção, mãos");
        assert_eq!(mended("Itâ€™s warm â€“ and open"), "It’s warm – and open");
        for s in ["Uma decoração em São Paulo", "SÃO PAULO", "confecÃ§Ã£o e coração", "20 °C", "Plain words", "日本の工芸"] {
            assert_eq!(mended(s), s);
        }
        assert!(!whole("A confecÃ§Ã£o e o coração."));
        assert!(!whole("vestir, confecção, antigas, pele, exemplos, dedos") && whole("Bread, cakes, rolls, pies, buns and tea"));
    }

    #[test]
    fn a_line_that_leans_on_another_is_left_out() {
        for s in ["Dass auf der Bühne die Puppen die Hauptdarsteller sind!", "Weil wir Brot lieben.", "Die auf der Bühne stehen wollen.", "If you love old bread.", "L’École Boulle présentera les métiers lors de cet évènement.", "Come to this event with friends.", "We made these for you.", "Wir laden zu dieser Feier ein.", "We never sell such lamps."] {
            assert!(!whole(s), "{s}");
        }
        for s in ["Weil wir Brot lieben, backen wir jeden Tag.", "Das ist unser Brot.", "Die neue Karte ist da.", "If you love bread, come in.", "Open every day this summer.", "Tools such as hammers and saws.", "Alle Termine in diesem Jahr.", "Buy lamps and mend these lamps for life."] {
            assert!(whole(s), "{s}");
        }
    }

    #[test]
    fn a_side_in_a_war_is_no_reason_for_a_product() {
        assert!(["The Syncthing Foundation stands for peace and with Ukraine!", "We stand with Israel.", "Solidarity with Palestine", "Wir stehen an der Seite der Ukraine.", "We support Russia.", "Stop the war now."].iter().all(|s| stance(s)));
        assert!(!["A stand for your phone", "War and Peace in a new translation", "We support 40 languages.", "Peace of mind for ten years", "Free delivery in Germany"].iter().any(|s| stance(s)));
    }

    #[test]
    fn proof_from_the_menu_and_the_days_of_an_event() {
        assert!(proof("10 Year Frostproof Guarantee") && proof("A Family Business Since 1976") && !proof("About us") && !proof("Our Guarantee") && !proof("Since 1976") && !proof("Events since 2024 and before"));
        assert_eq!(term("The 73rd Sidmouth Folk Festival is 30 July - 6 August 2027, bringing music.").as_deref(), Some("30 July - 6 August 2027"));
        assert_eq!(term("Open from 12–18 May 2027.").as_deref(), Some("12–18 May 2027"));
        assert_eq!(term("Founded on 6 August 1990 by us."), None);
        let page = read("<nav><ul><li><a href=\"/a\">About us</a></li><li><a href=\"/g\">10 Year Frostproof Guarantee</a></li></ul></nav><h2>Peter Tschaikowski</h2><h1>Der Nussknacker in Salzburg</h1>");
        assert_eq!(page.facts.iter().map(|f| f.text.as_str()).collect::<Vec<_>>(), ["10 Year Frostproof Guarantee"]);
        assert_eq!(page.list.iter().map(|f| f.text.as_str()).collect::<Vec<_>>(), ["Der Nussknacker in Salzburg"]);
        assert_eq!(shorter("L'École Boulle est une école supérieure des arts appliqués et un lycée des métiers d'art, de l'architecture intérieure et du design.", "École Boulle").as_deref(), Some("L'École Boulle est une école supérieure des arts appliqués"));
        assert_eq!(shorter("Lumo is a mix of warm evening light and a small quiet clock that wakes you up in the morning with the sun.", "Lumo").as_deref(), Some("Lumo is a mix of warm evening light and a small quiet clock"));
        assert_eq!(shorter("Lumo is a mix of evening light and a small quiet clock, warm red wood, old brass, fine white paper and soft grey wool.", "Lumo"), None);
    }

    #[test]
    fn hours_calls_and_greetings_are_no_message() {
        assert!(["We're open by appointment only.", "Open Monday to Friday", "Geöffnet von 9:00 bis 18:00 Uhr", "Call 020 7123 4567", "Ouvert le dimanche"].iter().all(|s| contact(s)));
        assert!(!["Open source for everyone.", "Our doors are open to all.", "Since 1976 we bake bread.", "250+ routes. 430+ boulders."].iter().any(|s| contact(s)));
        assert!(calls("Book a consultation today!") && calls("See some of our transformations") && calls("Buying your first shoes") && !calls("Bread for the whole street") && !calls("Grab one of the downloads and start syncing!"));
        assert!(greets("Welcome to Lumo!", "Lumo") && greets("Willkommen bei Lumo", "Lumo") && !greets("Welcome to the 2027 edition of the Lumo Festival!", "Lumo Festival"));
        assert_eq!(behind("Official website of the Japanese lamp and paper brand Lumo in the north.").as_deref(), Some("Japanese lamp and paper brand Lumo in the north."));
        assert_eq!(behind("Official website of Lumo."), None);
        assert!(sad("Anna died in 2020") && !sad("Dead tree versions are available") && !sad("Help us to beat cancer"));
        assert!(grave("A family's battle against the giants - Anna Example's inquest", "Lumo Law") && grave("Two were killed at sea", "Lumo") && grave("A long way home - Anna's story", "Lumo") && grave("How we won Anna Example's case", "Lumo Law"));
        assert!(!grave("See the lamps of Lumo Light's makers", "Lumo Light") && !grave("Bread for children's birthdays", "Lumo"));
        let of = |s: &str| leftover(s, "Lumo", &known("The fifth edition is here. The 2nd ed. is gone. Come from 3 to 5 May 2027.", 2026), 2026);
        for s in [
            "Sure: I have been a lamp maker and a writer.", "Image: Lamp Show 2026.", "Anna Example, MA Lamp Design, 2026.", "Photograph by Anna Example", "Welcome to our new website", "We've redesigned our website for you", "Lumo is a registered charity", "Come join us!", "News and Announcements about Lumo", "The lamp sold out in May, 2021.", "Lumo Fair 2026: Wrap-up",
            "Launching Lumo by Lumo, second edition", "The Lumo 2026 report is here", "Doors open Monday to Friday",
        ] {
            assert!(of(s).is_some(), "{s}");
        }
        for s in ["Lamps: made to last", "A family firm since May 1976", "Lumo is a charity that lights every street", "Join the cause to save the lamp", "Good news for all who read in bed", "The fifth edition is here", "Come and sing with us by the sea", "The fair is 3 May 2027", "We meet on 3 May, 2027", "Baked by hand, since 1976"] {
            assert_eq!(of(s), None, "{s}");
        }
        assert!(desk("Order hotline") && desk("Join our mailing list") && !desk("Book tickets"));
        assert_eq!(proper("lsa", &["Home", "The Lumo School of Art"], "").as_deref(), Some("The Lumo School of Art"));
        assert_eq!(proper("lumo", &["Lamps"], "Lumo makes lamps. At Lumo we sing. lumo").as_deref(), Some("Lumo"));
        assert_eq!(proper("lumo", &["Lamps"], "lumo makes lamps. lumo sings. Lumo"), None);
        assert!(contact("本日の開館情報") && !contact("本日のパン") && bare("Buy here") && !bare("Buy bread") && !bare("Start here"));
        assert!(model("The Lumo (Gen. 6+) with a clock") && model("Meet the Lumo 2") && !model("10 Year Lamp Guarantee") && !model("A family firm Since 1932") && !model("Celebrating 50 years"));
        assert!(official("Official website of Lumo.") && official("Il sito ufficiale di Lumo.") && !official("An official partner of the city."));
    }

    #[test]
    fn half_an_argument_and_praise_by_a_guest_are_left_out() {
        assert_eq!(all("<p>Cats are loved members of many families. However, they can harm small birds.</p><p>We help the birds of our town.</p>"), ["We help the birds of our town."]);
        assert_eq!(all("<div class=\"client-testimonial\"><p>The staff are warm and kind to all.</p></div><p>We bake by hand each morning.</p>"), ["We bake by hand each morning."]);
    }

    #[test]
    fn an_old_release_goes_and_an_event_says_its_days() {
        assert!(outrun("Lumo 1.4 is released", "Lumo 1.4 is released Lumo 1.10 is released", None, "Lumo") && outrun("Lumo 1.4 is released", "", Some("Latest release 2.0.1"), "Lumo"));
        assert!(!outrun("Lumo 1.10 is released", "Lumo 1.4 is released", None, "Lumo") && !outrun("Made with Python 3.1", "Python 3.2", None, "Lumo"));
        assert_eq!(event("The tenth Lumo Festival is 30 July - 6 August 2027, bringing light to the town.", "The Lumo Festival").as_deref(), Some("The tenth Lumo Festival is 30 July - 6 August 2027"));
        assert_eq!(event("Join us from 30 July - 6 August 2027 by the sea.", "The Lumo Festival"), None);
    }

    #[test]
    fn a_scene_knows_its_kind() {
        let of = |s: &str, d: &str, p: bool| kind(s, d, p);
        let k = |v: &serde_json::Value| v["kind"].as_str().unwrap().to_string();
        assert_eq!(of("10 Year Frostproof Guarantee", "", false), serde_json::json!({"kind": "figure", "figure": "10", "unit": "Year", "label": "Frostproof Guarantee"}));
        assert_eq!(of("Celebrating 50 Years of Flowerpot Making", "", true)["before"], "Celebrating");
        assert_eq!(of("Small. Fast. Reliable. Choose any three.", "", false)["items"].as_array().unwrap().len(), 4);
        assert_eq!(k(&of("Your sound. Made better.", "", false)), "claim");
        assert_eq!(k(&of("Our journal 33 is here", "", false)), "claim");
        assert_eq!(k(&of("PCI, HIPAA, and NIST compliant", "", false)), "claim");
        assert_eq!(of("Bread, cakes, rolls and tea", "", false)["items"][3], "tea");
        assert_eq!(k(&of("jq 1.8.2 released.", "20 June 2026", false)), "date");
        for s in ["A Family Business Since 1976", "Made with Python 3.14", "Doors open at 8:30", "We bake bread, and we love it"] {
            assert_eq!(k(&of(s, "", false)), "claim", "{s}");
        }
        assert_eq!(k(&of("We bake by hand.", "", true)), "photo");
    }

    #[test]
    fn a_heading_in_pieces_and_glued_words_are_joined() {
        assert_eq!(all("<h1><div><div>The</div> Ultimate Server</div><div>makes your sites <b>secure</b>.</div></h1>"), ["The Ultimate Server makes your sites secure."]);
        assert_eq!(all("<p><span>Carry smart.</span><span>Move free.</span><span>Go far.</span></p>"), ["Carry smart. Move free. Go far."]);
        assert_eq!(all("<h2>Das klingt nach einer guten Gelegenheit. <a>Sonderangebote</a></h2>"), ["Das klingt nach einer guten Gelegenheit."]);
        assert_eq!(all("<p>→ via pdflatex, latexmk or prince.</p>"), Vec::<String>::new());
    }

    #[test]
    fn the_sentence_with_the_name_says_what_it_is() {
        assert!(defines("Caddy is a server that serves your sites over HTTPS.", "Caddy Web Server") && defines("Der Chaos Computer Club ist eine Gemeinschaft von Lebewesen.", "Chaos Computer Club") && defines("کڈی ایک تیز سرور ہے۔", "کڈی") && defines("Rubyは、書きやすい言語です。", "Ruby"));
        assert!(!defines("jq is written in portable C.", "jq") && names("jq is written in portable C.", "jq"));
        assert!(!names("Caddyshack is a very good film.", "Caddy") && !names("Join the Caddy community.", "Caddy"));
    }
}
