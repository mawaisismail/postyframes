mod english;

pub const ENGLISH: &str = "english";

const LEAD: &[char] = &['(', '[', '{', '«', '»', '"', '“', '”', '„', '‘', '¿', '¡', '‚'];
const TAIL: &[char] = &['.', ',', ';', ':', '!', '?', '…', ')', ']', '}', '»', '«', '"', '“', '”', '’'];
const MONEY: [&str; 9] = ["R$", "US$", "€", "$", "£", "EUR", "USD", "GBP", "BRL"];
const ENDINGS: [&str; 22] = ["com", "org", "net", "io", "ai", "app", "dev", "eu", "co", "fr", "de", "at", "ch", "es", "it", "pt", "br", "nl", "be", "ae", "shop", "store"];

struct Tongue {
    months: [&'static str; 12],
    digits: [&'static str; 10],
    comma: &'static str,
    dot: &'static str,
    percent: &'static str,
    times: &'static str,
    to: &'static str,
    per: &'static str,
    and: &'static str,
    plus: &'static str,
    always: &'static str,
    money: [(&'static str, &'static str, &'static str, &'static str); 4],
    ordinals: [&'static str; 12],
    short: &'static [(&'static str, &'static str)],
    units: &'static [(&'static str, &'static str, &'static str)],
}

const FR: Tongue = Tongue {
    months: ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
    digits: ["zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf"],
    comma: "virgule",
    dot: "point",
    percent: "pour cent",
    times: "fois",
    to: "à",
    per: "par",
    and: "et",
    plus: "plus",
    always: "vingt-quatre heures sur vingt-quatre et sept jours sur sept",
    money: [("euro", "euros", "", "centimes"), ("dollar", "dollars", "", "cents"), ("livre", "livres", "", "pence"), ("réal", "réaux", "", "centimes")],
    ordinals: ["premier", "deuxième", "troisième", "quatrième", "cinquième", "sixième", "septième", "huitième", "neuvième", "dixième", "onzième", "douzième"],
    short: &[("p. ex.", "par exemple"), ("M.", "monsieur"), ("Mme", "madame"), ("Mlle", "mademoiselle"), ("Dr", "docteur"), ("Dr.", "docteur"), ("n°", "numéro"), ("nº", "numéro"), ("etc.", "et cetera"), ("env.", "environ"), ("min.", "minutes"), ("24h/24", "vingt-quatre heures sur vingt-quatre"), ("7j/7", "sept jours sur sept")],
    units: &[("km/h", "kilomètre-heure", "kilomètres-heure"), ("km", "kilomètre", "kilomètres"), ("m²", "mètre carré", "mètres carrés"), ("m", "mètre", "mètres"), ("cm", "centimètre", "centimètres"), ("mm", "millimètre", "millimètres"), ("kg", "kilo", "kilos"), ("g", "gramme", "grammes"), ("l", "litre", "litres"), ("L", "litre", "litres"), ("ml", "millilitre", "millilitres"), ("Go", "gigaoctet", "gigaoctets"), ("Mo", "mégaoctet", "mégaoctets"), ("To", "téraoctet", "téraoctets"), ("kWh", "kilowattheure", "kilowattheures"), ("°C", "degré", "degrés"), ("°", "degré", "degrés"), ("min", "minute", "minutes"), ("s", "seconde", "secondes")],
};

const DE: Tongue = Tongue {
    months: ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
    digits: ["null", "eins", "zwei", "drei", "vier", "fünf", "sechs", "sieben", "acht", "neun"],
    comma: "Komma",
    dot: "Punkt",
    percent: "Prozent",
    times: "mal",
    to: "bis",
    per: "pro",
    and: "und",
    plus: "plus",
    always: "rund um die Uhr",
    money: [("Euro", "Euro", "", "Cent"), ("Dollar", "Dollar", "", "Cent"), ("Pfund", "Pfund", "", "Pence"), ("Real", "Real", "", "Centavos")],
    ordinals: ["erste", "zweite", "dritte", "vierte", "fünfte", "sechste", "siebte", "achte", "neunte", "zehnte", "elfte", "zwölfte"],
    short: &[("z. B.", "zum Beispiel"), ("z.B.", "zum Beispiel"), ("d. h.", "das heißt"), ("d.h.", "das heißt"), ("u. a.", "unter anderem"), ("u.a.", "unter anderem"), ("Dr.", "Doktor"), ("Prof.", "Professor"), ("Hr.", "Herr"), ("Fr.", "Frau"), ("Nr.", "Nummer"), ("usw.", "und so weiter"), ("bzw.", "beziehungsweise"), ("ca.", "circa"), ("inkl.", "inklusive"), ("zzgl.", "zuzüglich"), ("Std.", "Stunden"), ("Min.", "Minuten"), ("Mio.", "Millionen"), ("Mrd.", "Milliarden"), ("Tel.", "Telefon"), ("Str.", "Straße")],
    units: &[("km/h", "Kilometer pro Stunde", "Kilometer pro Stunde"), ("km", "Kilometer", "Kilometer"), ("m²", "Quadratmeter", "Quadratmeter"), ("qm", "Quadratmeter", "Quadratmeter"), ("m", "Meter", "Meter"), ("cm", "Zentimeter", "Zentimeter"), ("mm", "Millimeter", "Millimeter"), ("kg", "Kilo", "Kilo"), ("g", "Gramm", "Gramm"), ("l", "Liter", "Liter"), ("L", "Liter", "Liter"), ("ml", "Milliliter", "Milliliter"), ("GB", "Gigabyte", "Gigabyte"), ("MB", "Megabyte", "Megabyte"), ("TB", "Terabyte", "Terabyte"), ("kWh", "Kilowattstunde", "Kilowattstunden"), ("°C", "Grad", "Grad"), ("°", "Grad", "Grad"), ("min", "Minute", "Minuten"), ("h", "Stunde", "Stunden"), ("s", "Sekunde", "Sekunden")],
};

const ES: Tongue = Tongue {
    months: ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"],
    digits: ["cero", "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve"],
    comma: "coma",
    dot: "punto",
    percent: "por ciento",
    times: "veces",
    to: "a",
    per: "por",
    and: "y",
    plus: "más",
    always: "las veinticuatro horas, los siete días",
    money: [("euro", "euros", "con", "céntimos"), ("dólar", "dólares", "con", "centavos"), ("libra", "libras", "con", "peniques"), ("real", "reales", "con", "centavos")],
    ordinals: ["primero", "segundo", "tercero", "cuarto", "quinto", "sexto", "séptimo", "octavo", "noveno", "décimo", "undécimo", "duodécimo"],
    short: &[("p. ej.", "por ejemplo"), ("Sr.", "señor"), ("Sra.", "señora"), ("Dr.", "doctor"), ("Dra.", "doctora"), ("n.º", "número"), ("nº", "número"), ("n°", "número"), ("etc.", "etcétera"), ("aprox.", "aproximadamente"), ("tel.", "teléfono"), ("Ud.", "usted"), ("Uds.", "ustedes"), ("EE. UU.", "Estados Unidos"), ("min.", "minutos")],
    units: &[("km/h", "kilómetro por hora", "kilómetros por hora"), ("km", "kilómetro", "kilómetros"), ("m²", "metro cuadrado", "metros cuadrados"), ("m", "metro", "metros"), ("cm", "centímetro", "centímetros"), ("mm", "milímetro", "milímetros"), ("kg", "kilo", "kilos"), ("g", "gramo", "gramos"), ("l", "litro", "litros"), ("L", "litro", "litros"), ("ml", "mililitro", "mililitros"), ("GB", "gigabyte", "gigabytes"), ("MB", "megabyte", "megabytes"), ("TB", "terabyte", "terabytes"), ("kWh", "kilovatio hora", "kilovatios hora"), ("°C", "grado", "grados"), ("°", "grado", "grados"), ("min", "minuto", "minutos"), ("h", "hora", "horas"), ("s", "segundo", "segundos")],
};

const IT: Tongue = Tongue {
    months: ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"],
    digits: ["zero", "uno", "due", "tre", "quattro", "cinque", "sei", "sette", "otto", "nove"],
    comma: "virgola",
    dot: "punto",
    percent: "per cento",
    times: "volte",
    to: "a",
    per: "al",
    and: "e",
    plus: "più",
    always: "ventiquattro ore su ventiquattro, sette giorni su sette",
    money: [("euro", "euro", "e", "centesimi"), ("dollaro", "dollari", "e", "centesimi"), ("sterlina", "sterline", "e", "penny"), ("real", "real", "e", "centesimi")],
    ordinals: ["primo", "secondo", "terzo", "quarto", "quinto", "sesto", "settimo", "ottavo", "nono", "decimo", "undicesimo", "dodicesimo"],
    short: &[("p. es.", "per esempio"), ("Sig.", "signor"), ("Sig.ra", "signora"), ("Dott.", "dottor"), ("Dott.ssa", "dottoressa"), ("Dr.", "dottor"), ("n.", "numero"), ("n°", "numero"), ("nº", "numero"), ("ecc.", "eccetera"), ("ca.", "circa"), ("tel.", "telefono"), ("min.", "minuti")],
    units: &[("km/h", "chilometro orario", "chilometri orari"), ("km", "chilometro", "chilometri"), ("m²", "metro quadrato", "metri quadrati"), ("mq", "metro quadrato", "metri quadrati"), ("m", "metro", "metri"), ("cm", "centimetro", "centimetri"), ("mm", "millimetro", "millimetri"), ("kg", "chilo", "chili"), ("g", "grammo", "grammi"), ("l", "litro", "litri"), ("L", "litro", "litri"), ("ml", "millilitro", "millilitri"), ("GB", "gigabyte", "gigabyte"), ("MB", "megabyte", "megabyte"), ("TB", "terabyte", "terabyte"), ("kWh", "chilowattora", "chilowattora"), ("°C", "grado", "gradi"), ("°", "grado", "gradi"), ("min", "minuto", "minuti"), ("h", "ora", "ore"), ("s", "secondo", "secondi")],
};

const PT: Tongue = Tongue {
    months: ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"],
    digits: ["zero", "um", "dois", "três", "quatro", "cinco", "seis", "sete", "oito", "nove"],
    comma: "vírgula",
    dot: "ponto",
    percent: "por cento",
    times: "vezes",
    to: "a",
    per: "por",
    and: "e",
    plus: "mais",
    always: "vinte e quatro horas por dia, sete dias por semana",
    money: [("euro", "euros", "e", "centavos"), ("dólar", "dólares", "e", "centavos"), ("libra", "libras", "e", "centavos"), ("real", "reais", "e", "centavos")],
    ordinals: ["primeiro", "segundo", "terceiro", "quarto", "quinto", "sexto", "sétimo", "oitavo", "nono", "décimo", "décimo primeiro", "décimo segundo"],
    short: &[("p. ex.", "por exemplo"), ("Sr.", "senhor"), ("Sra.", "senhora"), ("Dr.", "doutor"), ("Dra.", "doutora"), ("nº", "número"), ("n°", "número"), ("n.º", "número"), ("etc.", "etcétera"), ("aprox.", "aproximadamente"), ("tel.", "telefone"), ("min.", "minutos")],
    units: &[("km/h", "quilômetro por hora", "quilômetros por hora"), ("km", "quilômetro", "quilômetros"), ("m²", "metro quadrado", "metros quadrados"), ("m", "metro", "metros"), ("cm", "centímetro", "centímetros"), ("mm", "milímetro", "milímetros"), ("kg", "quilo", "quilos"), ("g", "grama", "gramas"), ("l", "litro", "litros"), ("L", "litro", "litros"), ("ml", "mililitro", "mililitros"), ("GB", "gigabyte", "gigabytes"), ("MB", "megabyte", "megabytes"), ("TB", "terabyte", "terabytes"), ("kWh", "quilowatt-hora", "quilowatts-hora"), ("°C", "grau", "graus"), ("°", "grau", "graus"), ("min", "minuto", "minutos"), ("s", "segundo", "segundos")],
};

const NL: Tongue = Tongue {
    months: ["januari", "februari", "maart", "april", "mei", "juni", "juli", "augustus", "september", "oktober", "november", "december"],
    digits: ["nul", "één", "twee", "drie", "vier", "vijf", "zes", "zeven", "acht", "negen"],
    comma: "komma",
    dot: "punt",
    percent: "procent",
    times: "keer",
    to: "tot",
    per: "per",
    and: "en",
    plus: "plus",
    always: "vierentwintig uur per dag, zeven dagen per week",
    money: [("euro", "euro", "", "cent"), ("dollar", "dollar", "", "cent"), ("pond", "pond", "", "pence"), ("real", "real", "", "centavo")],
    ordinals: ["eerste", "tweede", "derde", "vierde", "vijfde", "zesde", "zevende", "achtste", "negende", "tiende", "elfde", "twaalfde"],
    short: &[("bijv.", "bijvoorbeeld"), ("bv.", "bijvoorbeeld"), ("d.w.z.", "dat wil zeggen"), ("dhr.", "de heer"), ("mevr.", "mevrouw"), ("dr.", "dokter"), ("Dr.", "dokter"), ("nr.", "nummer"), ("enz.", "enzovoort"), ("ca.", "circa"), ("incl.", "inclusief"), ("excl.", "exclusief"), ("a.u.b.", "alstublieft"), ("m.b.t.", "met betrekking tot"), ("tel.", "telefoon"), ("min.", "minuten"), ("'s", "'s")],
    units: &[("km/u", "kilometer per uur", "kilometer per uur"), ("km/h", "kilometer per uur", "kilometer per uur"), ("km", "kilometer", "kilometer"), ("m²", "vierkante meter", "vierkante meter"), ("m2", "vierkante meter", "vierkante meter"), ("m", "meter", "meter"), ("cm", "centimeter", "centimeter"), ("mm", "millimeter", "millimeter"), ("kg", "kilo", "kilo"), ("g", "gram", "gram"), ("l", "liter", "liter"), ("L", "liter", "liter"), ("ml", "milliliter", "milliliter"), ("GB", "gigabyte", "gigabyte"), ("MB", "megabyte", "megabyte"), ("TB", "terabyte", "terabyte"), ("kWh", "kilowattuur", "kilowattuur"), ("°C", "graden", "graden"), ("°", "graden", "graden"), ("min", "minuut", "minuten"), ("s", "seconde", "seconden")],
};

fn tongue(lang: &str) -> Option<&'static Tongue> {
    Some(match lang {
        "fr" => &FR,
        "de" => &DE,
        "es" => &ES,
        "it" => &IT,
        "pt" => &PT,
        "nl" => &NL,
        _ => return None,
    })
}

fn below_hundred(n: u64, lang: &str) -> String {
    const S: [(&str, [&str; 20]); 6] = [
        ("fr", ["zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "treize", "quatorze", "quinze", "seize", "dix-sept", "dix-huit", "dix-neuf"]),
        ("de", ["null", "ein", "zwei", "drei", "vier", "fünf", "sechs", "sieben", "acht", "neun", "zehn", "elf", "zwölf", "dreizehn", "vierzehn", "fünfzehn", "sechzehn", "siebzehn", "achtzehn", "neunzehn"]),
        ("es", ["cero", "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve", "diez", "once", "doce", "trece", "catorce", "quince", "dieciséis", "diecisiete", "dieciocho", "diecinueve"]),
        ("it", ["zero", "uno", "due", "tre", "quattro", "cinque", "sei", "sette", "otto", "nove", "dieci", "undici", "dodici", "tredici", "quattordici", "quindici", "sedici", "diciassette", "diciotto", "diciannove"]),
        ("pt", ["zero", "um", "dois", "três", "quatro", "cinco", "seis", "sete", "oito", "nove", "dez", "onze", "doze", "treze", "catorze", "quinze", "dezesseis", "dezessete", "dezoito", "dezenove"]),
        ("nl", ["nul", "een", "twee", "drie", "vier", "vijf", "zes", "zeven", "acht", "negen", "tien", "elf", "twaalf", "dertien", "veertien", "vijftien", "zestien", "zeventien", "achttien", "negentien"]),
    ];
    const TENS: [(&str, [&str; 8]); 6] = [
        ("fr", ["vingt", "trente", "quarante", "cinquante", "soixante", "soixante", "quatre-vingt", "quatre-vingt"]),
        ("de", ["zwanzig", "dreißig", "vierzig", "fünfzig", "sechzig", "siebzig", "achtzig", "neunzig"]),
        ("es", ["veinte", "treinta", "cuarenta", "cincuenta", "sesenta", "setenta", "ochenta", "noventa"]),
        ("it", ["venti", "trenta", "quaranta", "cinquanta", "sessanta", "settanta", "ottanta", "novanta"]),
        ("pt", ["vinte", "trinta", "quarenta", "cinquenta", "sessenta", "setenta", "oitenta", "noventa"]),
        ("nl", ["twintig", "dertig", "veertig", "vijftig", "zestig", "zeventig", "tachtig", "negentig"]),
    ];
    let row = S.iter().position(|s| s.0 == lang).unwrap_or(0);
    let small = &S[row].1;
    if n < 20 {
        return small[n as usize].into();
    }
    let (ten, one) = (TENS[row].1[(n / 10 - 2) as usize], n % 10);
    match lang {
        "fr" => match (n / 10, one) {
            (8, 0) => "quatre-vingts".into(),
            (7, 1) => "soixante et onze".into(),
            (7 | 9, _) => format!("{ten}-{}", small[(10 + one) as usize]),
            (_, 0) => ten.into(),
            (2..=6, 1) => format!("{ten} et un"),
            _ => format!("{ten}-{}", small[one as usize]),
        },
        _ if one == 0 => ten.into(),
        "de" => format!("{}und{ten}", small[one as usize]),
        "nl" => format!("{}{}{ten}", small[one as usize], if one == 2 || one == 3 { "ën" } else { "en" }),
        "es" if n < 30 => ["veintiuno", "veintidós", "veintitrés", "veinticuatro", "veinticinco", "veintiséis", "veintisiete", "veintiocho", "veintinueve"][(one - 1) as usize].into(),
        "es" => format!("{ten} y {}", small[one as usize]),
        "it" => format!("{}{}", if one == 1 || one == 8 { &ten[..ten.len() - 1] } else { ten }, if one == 3 { "tré" } else { small[one as usize] }),
        _ => format!("{ten} e {}", small[one as usize]),
    }
}

fn below_thousand(n: u64, lang: &str) -> String {
    let (h, r) = (n / 100, n % 100);
    if h == 0 {
        return below_hundred(r, lang);
    }
    let rest = if r == 0 { String::new() } else { below_hundred(r, lang) };
    let many = |w: &str| if h == 1 { w.to_string() } else { format!("{}{w}", below_hundred(h, lang)) };
    match lang {
        "fr" => format!("{}{} {rest}", if h == 1 { String::new() } else { below_hundred(h, lang) + " " }, if h > 1 && r == 0 { "cents" } else { "cent" }).trim().into(),
        "de" => format!("{}hundert{rest}", below_hundred(h, lang)),
        "nl" => many("honderd") + &rest,
        "it" => many("cento") + &rest,
        "es" => {
            let w = ["ciento", "doscientos", "trescientos", "cuatrocientos", "quinientos", "seiscientos", "setecientos", "ochocientos", "novecientos"][(h - 1) as usize];
            if n == 100 { "cien".into() } else { format!("{w} {rest}").trim().into() }
        }
        _ => {
            let w = ["cento", "duzentos", "trezentos", "quatrocentos", "quinhentos", "seiscentos", "setecentos", "oitocentos", "novecentos"][(h - 1) as usize];
            if n == 100 { "cem".into() } else if r == 0 { w.into() } else { format!("{w} e {rest}") }
        }
    }
}

fn count(n: u64, lang: &str) -> String {
    let whole = |s: String| match (lang, s.ends_with("ein"), s.as_str()) {
        ("de", true, _) => s + "s",
        ("nl", _, "een") => "één".into(),
        _ => s,
    };
    if n < 1000 {
        return whole(below_thousand(n, lang));
    }
    let short = |s: String| match lang {
        "es" if s.ends_with("veintiuno") => s.trim_end_matches("uno").trim_end_matches("ti").to_string() + "tiún",
        "es" if s.ends_with("uno") => s[..s.len() - 1].to_string(),
        "fr" => s.replace("quatre-vingts", "quatre-vingt").replace("cents", "cent"),
        _ => s,
    };
    if n < 1_000_000 {
        let (t, r) = (n / 1000, n % 1000);
        let rest = if r == 0 { String::new() } else { below_thousand(r, lang) };
        return match lang {
            "fr" | "es" => format!("{} mil{} {rest}", if t == 1 { String::new() } else { short(below_thousand(t, lang)) }, if lang == "fr" { "le" } else { "" }).trim().into(),
            "de" => whole(format!("{}tausend{rest}", if t == 1 { String::new() } else { below_thousand(t, lang) })),
            "nl" => format!("{}duizend {rest}", if t == 1 { String::new() } else { below_thousand(t, lang) }).trim().into(),
            "it" => format!("{}{rest}", if t == 1 { "mille".to_string() } else { below_thousand(t, lang) + "mila" }),
            _ => format!("{} mil{}{rest}", if t == 1 { String::new() } else { below_thousand(t, lang) }, if r == 0 { "" } else if r < 100 || r % 100 == 0 { " e " } else { " " }).trim().into(),
        };
    }
    let (size, names) = if n < 1_000_000_000 || matches!(lang, "es") {
        (1_000_000, match lang {
            "fr" => ("un million", "millions"),
            "de" => ("eine Million", "Millionen"),
            "es" => ("un millón", "millones"),
            "it" => ("un milione", "milioni"),
            "pt" => ("um milhão", "milhões"),
            _ => ("één miljoen", "miljoen"),
        })
    } else {
        (1_000_000_000, match lang {
            "fr" => ("un milliard", "milliards"),
            "de" => ("eine Milliarde", "Milliarden"),
            "it" => ("un miliardo", "miliardi"),
            "pt" => ("um bilhão", "bilhões"),
            _ => ("één miljard", "miljard"),
        })
    };
    let (top, rest) = (n / size, n % size);
    let head = if top == 1 { names.0.to_string() } else { format!("{} {}", count(top, lang), names.1) };
    if rest == 0 { head } else { format!("{head} {}", count(rest, lang)) }
}

fn feminine(noun: &str, lang: &str) -> bool {
    let w = noun.trim_matches(|c: char| !c.is_alphabetic()).to_lowercase();
    match lang {
        "fr" => ["heure", "minute", "seconde", "fois", "personne", "année", "semaine", "journée", "page", "étoile", "option", "équipe", "ville", "place", "idée", "photo", "vidéo", "application", "commande", "entreprise", "marque", "langue", "voix"].iter().any(|x| w == *x || w == format!("{x}s")),
        "de" => ["stunde", "minute", "sekunde", "woche", "person", "seite", "app", "idee", "million", "milliarde", "stadt", "marke", "sprache", "stimme"].contains(&w.as_str()) || ["ung", "heit", "keit"].iter().any(|e| w.ends_with(e)),
        "es" | "pt" => !["día", "dia", "problema", "programa", "sistema", "tema", "idioma", "mapa", "clima", "planeta", "cinema"].iter().any(|x| w == *x || w == format!("{x}s")) && ["a", "as", "ción", "ciones", "dad", "dades", "ção", "ções", "dade", "vez", "veces", "vezes", "gem", "gens"].iter().any(|e| w.ends_with(e)),
        "it" => w.ends_with('a') || w.ends_with("zione") || w.ends_with("tà"),
        _ => false,
    }
}

fn with_noun(n: u64, noun: &str, lang: &str) -> String {
    let said = count(n, lang);
    if noun.is_empty() {
        return said;
    }
    if n >= 1_000_000 && n.is_multiple_of(1_000_000) && noun.chars().next().is_some_and(char::is_lowercase) && !["de", "di", "d'"].contains(&noun) && !["et", "y", "e", "o", "ou"].contains(&noun) {
        return match lang {
            "fr" | "es" | "pt" => said + " de",
            "it" => said + " di",
            _ => said,
        };
    }
    let woman = feminine(noun, lang);
    let end = |from: &str, to: &str| said.strip_suffix(from).map(|s| format!("{s}{to}"));
    let changed = match lang {
        "fr" if woman && n % 10 == 1 && n % 100 != 11 && n % 100 != 71 && n % 100 != 91 => end("un", "une"),
        "de" if n % 100 == 1 => end("eins", if woman { "eine" } else { "ein" }),
        "es" if woman => Some(said.replace("cientos", "cientas").replace("quinientos", "quinientas")).map(|s| s.strip_suffix("uno").map(|x| format!("{x}una")).unwrap_or(s)),
        "es" if n % 100 == 21 => end("uno", "ún"),
        "es" => end("uno", "un"),
        "it" if n == 1 => Some(if woman { "una" } else { "un" }.into()),
        "pt" if woman => Some(said.replace("entos", "entas")).map(|s| s.strip_suffix("um").map(|x| format!("{x}uma")).or(s.strip_suffix("dois").map(|x| format!("{x}duas"))).unwrap_or(s)),
        _ => None,
    };
    changed.unwrap_or(said)
}

fn year(n: u64, lang: &str) -> String {
    if (1100..2000).contains(&n) && matches!(lang, "de" | "nl") {
        let (h, r) = (below_hundred(n / 100, lang), n % 100);
        let rest = if r == 0 { String::new() } else { below_hundred(r, lang) };
        return format!("{h}{}{rest}{}", if lang == "de" { "hundert" } else { "honderd" }, if lang == "de" && r == 1 { "s" } else { "" });
    }
    count(n, lang)
}

fn ordinal(n: u64, lang: &str, end: &str) -> String {
    let t = tongue(lang).unwrap_or(&FR);
    let woman = end.contains('ª') || (lang == "fr" && end == "re");
    if (1..=12).contains(&n) {
        let w = t.ordinals[(n - 1) as usize];
        return match lang {
            "de" => format!("{w}{end}"),
            "fr" if woman && n == 1 => "première".into(),
            "es" | "it" | "pt" if woman => w.split(' ').map(|x| format!("{}a", x.trim_end_matches('o'))).collect::<Vec<_>>().join(" "),
            _ => w.into(),
        };
    }
    let said = count(n, lang);
    match lang {
        "de" => format!("{}{}{end}", said, if n % 100 < 20 { "te" } else { "ste" }),
        "nl" => format!("{said}{}", if n % 100 < 20 && ![1, 8].contains(&(n % 10)) { "de" } else { "ste" }),
        "fr" => format!("{}ième", said.strip_suffix("e").or(said.strip_suffix("s")).unwrap_or(&said)).replace("cinqième", "cinquième").replace("neufième", "neuvième"),
        _ => said,
    }
}

fn one_by_one(s: &str, t: &Tongue) -> String {
    s.chars().filter_map(|c| c.to_digit(10)).map(|d| t.digits[d as usize]).collect::<Vec<_>>().join(" ")
}

struct Number {
    whole: u64,
    part: String,
    plain: bool,
    raw: String,
    size: usize,
}

fn number(s: &str) -> Option<Number> {
    let c: Vec<char> = s.chars().collect();
    let run = |from: usize| c[from.min(c.len())..].iter().take_while(|x| x.is_ascii_digit()).count();
    let first = run(0);
    if first == 0 {
        return None;
    }
    let mut raw: String = c[..first].iter().collect();
    let (mut i, mut plain) = (first, true);
    while raw.len() - raw.len() % 3 < 15 && first < 4 && i < c.len() && matches!(c[i], '.' | '\'' | '’') && run(i + 1) == 3 && raw != "0" {
        raw.extend(&c[i + 1..i + 4]);
        (i, plain) = (i + 4, false);
    }
    let mut part = String::new();
    if i < c.len() && matches!(c[i], ',' | '.') && run(i + 1) > 0 {
        let n = run(i + 1);
        part = c[i + 1..i + 1 + n].iter().collect();
        i += 1 + n;
    }
    Some(Number { whole: raw.parse().ok()?, part, plain, raw, size: c[..i].iter().map(|x| x.len_utf8()).sum() })
}

fn decimal(n: &Number, noun: &str, lang: &str, t: &Tongue) -> String {
    if n.part.is_empty() {
        if n.plain && (n.raw.len() > 1 && n.raw.starts_with('0') || n.raw.len() > 9) {
            return one_by_one(&n.raw, t);
        }
        return if n.plain && n.raw.len() == 4 { year(n.whole, lang) } else { with_noun(n.whole, noun, lang) };
    }
    let part = if lang == "de" || n.part.starts_with('0') || n.part.len() > 2 { one_by_one(&n.part, t) } else { n.part.parse().map_or(String::new(), |p| count(p, lang)) };
    format!("{} {} {part}", count(n.whole, lang), t.comma)
}

fn price(n: &Number, sign: &str, lang: &str, t: &Tongue) -> String {
    let row = match sign {
        "$" | "US$" | "USD" => 1,
        "£" | "GBP" => 2,
        "R$" | "BRL" => 3,
        _ => 0,
    };
    let (one, many, link, small) = t.money[row];
    let cents = match n.part.len() {
        0 => 0,
        1 => n.part.parse::<u64>().unwrap_or(0) * 10,
        2 => n.part.parse().unwrap_or(0),
        _ => return format!("{} {many}", decimal(n, "", lang, t)),
    };
    if n.whole == 0 && cents > 0 {
        return format!("{} {small}", with_noun(cents, small, lang));
    }
    let name = if n.whole == 1 || (n.whole == 0 && lang == "fr") { one } else { many };
    let head = format!("{} {name}", with_noun(n.whole, if row == 2 && matches!(lang, "es" | "pt" | "it") { "cosa" } else if row == 2 && lang == "fr" { "heure" } else { "mot" }, lang));
    if cents == 0 {
        return head;
    }
    let tail = if lang == "pt" { format!("{} {small}", count(cents, lang)) } else { count(cents, lang) };
    [head.as_str(), link, tail.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" ")
}

fn clock(h: u64, m: u64, lang: &str) -> String {
    let hour = with_noun(h, match lang {
        "fr" => "heures",
        "es" | "pt" => "horas",
        "de" => "Uhr",
        _ => "",
    }, lang);
    let min = if m == 0 { String::new() } else if m < 10 && !matches!(lang, "de" | "fr") { format!("{} {}", tongue(lang).map_or("", |t| t.digits[0]), count(m, lang)) } else { count(m, lang) };
    match lang {
        "fr" => format!("{hour} heure{} {min}", if h > 1 { "s" } else { "" }).trim().into(),
        "de" => format!("{hour} Uhr {min}").trim().into(),
        "nl" => format!("{hour} uur {min}").trim().into(),
        "es" if m == 0 => format!("{hour} en punto"),
        "es" => format!("{hour} y {}", match m { 15 => "cuarto".into(), 30 => "media".into(), _ => min }),
        "it" => if m == 0 { hour } else { format!("{hour} e {min}") },
        _ if m == 0 => format!("{hour} hora{}", if h > 1 { "s" } else { "" }),
        _ => format!("{hour} e {}", if m == 30 { "meia".into() } else { min }),
    }
}

fn date(d: u64, m: u64, y: Option<u64>, before: &str, lang: &str, t: &Tongue) -> String {
    let month = t.months[(m - 1) as usize];
    let day = match lang {
        "de" => ordinal(d, lang, if ["am", "vom", "zum", "ab", "bis", "den", "dem", "seit", "im"].contains(&before) { "n" } else { "r" }),
        "fr" | "it" if d == 1 => t.ordinals[0].into(),
        _ => count(d, lang),
    };
    let link = if matches!(lang, "es" | "pt") { " de " } else { " " };
    y.map_or(format!("{day}{link}{month}"), |y| format!("{day}{link}{month}{link}{}", year(y, lang)))
}

fn split_date(s: &str) -> Option<(u64, u64, Option<u64>)> {
    let sign = s.chars().find(|c| !c.is_ascii_digit()).filter(|c| "./-".contains(*c))?;
    let p: Vec<&str> = s.trim_end_matches('.').split(sign).collect();
    if !(2..=3).contains(&p.len()) || p.iter().any(|x| x.is_empty() || x.len() > 4 || !x.bytes().all(|b| b.is_ascii_digit())) || p[0].len() > 2 || p[1].len() > 2 {
        return None;
    }
    let (d, m) = (p[0].parse().ok()?, p[1].parse().ok()?);
    let y = match p.get(2) {
        Some(y) if y.len() == 4 => Some(y.parse().ok()?),
        Some(y) if y.len() == 2 => Some(2000 + y.parse::<u64>().ok()?),
        Some(_) => return None,
        None if (sign == '.' && s.ends_with('.')) || (sign == '/' && p[1].len() == 2) => None,
        None => return None,
    };
    ((1..=31).contains(&d) && (1..=12).contains(&m)).then_some((d, m, y))
}

fn pick<'a, T>(list: &'a [T], word: &str, key: impl Fn(&T) -> &str) -> Option<&'a T> {
    list.iter().find(|x| key(x) == word)
}

struct Found {
    used: usize,
    said: String,
    tail: String,
}

fn cut(token: &str) -> (&str, &str) {
    let body = token.trim_start_matches(LEAD).trim_end_matches(TAIL);
    let from = token.find(body).unwrap_or(0) + body.len();
    (body, &token[from..])
}

fn number_at(tokens: &[&str], i: usize, lang: &str, t: &Tongue) -> Option<Found> {
    let (body, mut tail) = cut(tokens[i]);
    let next = |k: usize| tokens.get(i + k).map_or(("", ""), |w| cut(w));
    let before = if i > 0 { cut(tokens[i - 1]).0.to_lowercase() } else { String::new() };
    let found = |used: usize, said: String, tail: &str| Some(Found { used, said, tail: tail.to_string() });
    let sign = MONEY.iter().find(|m| body.starts_with(**m) && body[m.len()..].chars().next().is_none_or(|c| c.is_ascii_digit()));
    if let Some(sign) = sign {
        let own = &body[sign.len()..];
        let (used, amount, tail) = if own.is_empty() { (2, next(1).0, next(1).1) } else { (1, own, tail) };
        let n = number(amount)?;
        let rest = &amount[n.size..];
        if let Some(what) = rest.strip_prefix('/').filter(|w| !w.is_empty()) {
            return found(used, format!("{} {} {what}", price(&n, sign, lang, t), t.per), tail);
        }
        return if rest.is_empty() || rest == ",-" || rest == "-" { found(used, price(&n, sign, lang, t), tail) } else { None };
    }
    if !body.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    if body == "24/7" || body == "7/24" {
        return found(1, t.always.into(), tail);
    }
    if let Some((d, m, y)) = split_date(&format!("{body}{}", if tail.starts_with('.') && body.matches('.').count() == 1 && number(body).is_none_or(|n| n.size == body.len()) && lang == "de" { "." } else { "" })) {
        return found(1, date(d, m, y, &before, lang, t), if y.is_none() && lang == "de" { tail.trim_start_matches('.') } else { tail });
    }
    let hours = |x: &str| x.parse::<u64>().ok().filter(|h| *h < 25);
    let word_after = next(1).0;
    let names = |w: &str| matches!((lang, w), ("de", "Uhr") | ("nl", "uur" | "u") | ("fr" | "es" | "pt" | "it", "h"));
    for mark in [':', 'h', '.', 'H'] {
        if let Some((h, m)) = body.split_once(mark)
            && let Some(h) = hours(h)
            && (mark != '.' || names(word_after) && matches!(lang, "de" | "nl"))
            && (m.len() == 2 || (m.is_empty() && mark != ':' && mark != '.'))
            && m.bytes().all(|b| b.is_ascii_digit())
            && (mark == ':' || mark == '.' || matches!(lang, "fr" | "pt" | "es" | "it"))
            && m.parse::<u64>().unwrap_or(0) < 60
        {
            let used = if names(word_after) { 2 } else { 1 };
            return found(used, clock(h, m.parse().unwrap_or(0), lang), if used == 2 { next(1).1 } else { tail });
        }
    }
    if lang == "fr" && word_after == "h" && tail.is_empty() {
        let h = hours(body)?;
        let m = next(2).0.parse::<u64>().ok().filter(|m| next(2).0.len() == 2 && *m < 60);
        return found(if m.is_some() { 3 } else { 2 }, clock(h, m.unwrap_or(0), lang), if m.is_some() { next(2).1 } else { next(1).1 });
    }
    let front: String = body.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let n = number(&body[front.len()..])?;
    let mut rest = &body[front.len() + n.size..];
    let minus = matches!(front.as_str(), "-" | "−");
    if !front.is_empty() && !minus && front != "+" {
        let head = front.trim_end_matches(['-', '–', '.', '#']);
        let digits = if n.part.is_empty() { with_noun(n.whole, "", lang) } else { format!("{} {} {}", count(n.whole, lang), t.dot, one_by_one(&n.part, t)) };
        return found(1, format!("{head} {digits} {rest}").trim().split_whitespace().collect::<Vec<_>>().join(" "), tail);
    }
    let (mut n, mut used) = (n, 1);
    while rest.is_empty() && tail.is_empty() && n.plain | (used > 1) && n.part.is_empty() && n.raw.len() - (used - 1) * 3 <= 3 && !n.raw.starts_with('0') {
        let (b, e) = next(used);
        match number(b).filter(|x| x.plain && x.raw.len() == 3) {
            Some(x) => {
                n = Number { whole: n.whole * 1000 + x.whole, part: x.part, plain: false, raw: n.raw + &x.raw, size: x.size };
                (rest, tail, used) = (&b[n.size..], e, used + 1);
            }
            None => break,
        }
    }
    let lone = rest.is_empty() && tail.is_empty();
    let (after, after_tail) = next(used);
    let signed = |s: String| if minus { format!("minus {s}") } else if front == "+" { format!("{} {s}", t.plus) } else { s };
    let (mark, used_mark, end) = if lone { (after, used + 1, after_tail) } else { (rest, used, tail) };
    if mark == "%" {
        return found(used_mark, signed(format!("{} {}", decimal(&n, "mot", lang, t), t.percent)).replace("eine Prozent", "ein Prozent"), end);
    }
    let (coin, what) = mark.split_once('/').unwrap_or((mark, ""));
    if MONEY.contains(&coin) || (rest == ",-" && MONEY.contains(&after)) {
        let (coin, used_mark, end) = if rest == ",-" { (after, used + 1, after_tail) } else { (coin, used_mark, end) };
        let more = if what.is_empty() { String::new() } else { format!(" {} {what}", t.per) };
        return found(used_mark, signed(price(&n, coin, lang, t)) + &more, end);
    }
    if matches!(rest, "x" | "×" | "X") {
        return found(used, if lang == "de" { with_noun(n.whole, "Mal", lang) + "mal" } else { format!("{} {}", with_noun(n.whole, t.times, lang), if n.whole == 1 && lang == "es" { "vez" } else if n.whole == 1 && lang == "it" { "volta" } else if n.whole == 1 && lang == "pt" { "vez" } else { t.times }) }, tail);
    }
    if let Some(u) = pick(t.units, mark, |u| u.0).filter(|_| lang != "it" || mark != "°" || !after.starts_with(char::is_alphabetic)) {
        return found(used_mark, signed(format!("{} {}", decimal(&n, u.2, lang, t), if n.whole == 1 && n.part.is_empty() { u.1 } else { u.2 })), end);
    }
    let rank = match lang {
        "fr" => ["er", "re", "e", "ème", "è", "ère"].contains(&rest),
        "nl" => ["e", "de", "ste"].contains(&rest),
        _ => ["º", "ª", ".º", ".ª", "°", "o", "a"].contains(&rest),
    };
    if rank && !rest.is_empty() {
        return found(used, ordinal(n.whole, lang, if rest == "ère" { "re" } else { rest }), tail);
    }
    if lang == "de" && rest.is_empty() && tail == "." && n.raw.len() < 3 && n.plain && tokens.len() > i + 1 {
        let month = t.months.contains(&after);
        let oblique = ["am", "vom", "zum", "ab", "bis", "den", "dem", "seit", "im", "beim", "zur", "der"].contains(&before.as_str());
        if month || oblique || ["das", "die", "ihr", "unser", "mein", "jede", "jeder"].contains(&before.as_str()) {
            let weak = ["das", "die"].contains(&before.as_str()) || (before == "der" && !month && !feminine(after, lang));
            return found(1, ordinal(n.whole, lang, if weak { "" } else if oblique { "n" } else { "r" }), "");
        }
    }
    if let Some(x) = rest.strip_prefix(['-', '–']).and_then(|x| number(x).filter(|y| y.size == x.len())) {
        return found(used, format!("{} {} {}", decimal(&n, "", lang, t), t.to, decimal(&x, after, lang, t)), tail);
    }
    if rest.is_empty() {
        return found(used, signed(decimal(&n, if tail.is_empty() { after } else { "" }, lang, t)), tail);
    }
    if rest.starts_with(char::is_alphabetic) || rest.starts_with(['-', '/']) {
        return found(used, format!("{} {}", with_noun(n.whole, "mot", lang), rest.trim_start_matches(['-', '/'])), tail);
    }
    None
}

fn sign_at(tokens: &[&str], i: usize, lang: &str, t: &Tongue) -> Option<Found> {
    for (short, long) in t.short {
        let n = short.split(' ').count();
        if tokens.len() >= i + n {
            let joined = tokens[i..i + n].join(" ");
            let whole = joined.trim_start_matches(LEAD);
            if let Some(rest) = whole.strip_prefix(short).filter(|r| r.chars().all(|c| TAIL.contains(&c))) {
                if (*short == "n." || *short == "M.") && !tokens.get(i + 1).is_some_and(|x| x.starts_with(|c: char| if lang == "it" { c.is_ascii_digit() } else { c.is_uppercase() })) {
                    continue;
                }
                let last = tokens.len() == i + n && short.ends_with('.') && rest.is_empty();
                return Some(Found { used: n, said: (*long).into(), tail: if last { ".".into() } else { rest.into() } });
            }
        }
    }
    let (body, tail) = cut(tokens[i]);
    let word = match body {
        "&" => t.and,
        "+" => t.plus,
        "=" | "→" | "|" | "•" | "·" | "*" | "/" => ",",
        _ => {
            let parts: Vec<&str> = body.split('.').collect();
            let web = parts.len() > 1 && parts.last().is_some_and(|e| ENDINGS.contains(&e.to_lowercase().split('/').next().unwrap_or(""))) && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || "-/@_".contains(c)));
            if !web && !body.contains(['&', '@', '#']) {
                return None;
            }
            let at = match lang {
                "fr" => "arobase",
                "es" | "pt" => "arroba",
                "it" => "chiocciola",
                "nl" => "apenstaartje",
                _ => "ät",
            };
            let said = body.trim_start_matches("www.").replace('&', &format!(" {} ", t.and)).replace('@', &format!(" {at} ")).replace(['#', '_', '/'], " ");
            let said = if web { said.replace('.', &format!(" {} ", t.dot)) } else { said };
            return Some(Found { used: 1, said: said.split_whitespace().collect::<Vec<_>>().join(" "), tail: tail.into() });
        }
    };
    Some(Found { used: 1, said: word.into(), tail: tail.into() })
}

fn plain(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '"' | '“' | '”' | '„' | '«' | '»' | '(' | ')' | '[' | ']' | '{' | '}' | '¡' | '¿' | '*' | '‚' => {}
            '’' | '‘' => out.push('\''),
            ';' => out.push(','),
            '–' | '—' => {
                while out.ends_with(' ') {
                    out.pop();
                }
                if !out.is_empty() && !out.ends_with([',', '.', '!', '?', ':']) {
                    out.push(',');
                }
            }
            c => out.push(c),
        }
    }
    out
}

pub fn pieces(text: &str, lang: &str) -> Vec<(String, String)> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let own = lang == ENGLISH;
    let Some(t) = tongue(lang).or(own.then_some(&FR)) else {
        return tokens.iter().map(|w| (w.to_string(), w.to_string())).collect();
    };
    let mut out: Vec<(String, String)> = vec![];
    let mut i = 0;
    while i < tokens.len() {
        let found = if own { english::at(&tokens, i) } else { sign_at(&tokens, i, lang, t).or_else(|| number_at(&tokens, i, lang, t)) };
        let (used, said) = found.map_or((1, tokens[i].to_string()), |f| (f.used, format!("{}{}", f.said, f.tail)));
        let said = if matches!(tokens[i], "–" | "—" | "-") { ",".into() } else { plain(&said) };
        let written = tokens[i..(i + used).min(tokens.len())].join(" ");
        if said.chars().any(char::is_alphanumeric) {
            out.push((written, said.trim().to_string()));
        } else if let Some(last) = out.last_mut() {
            last.0 += &format!(" {written}");
            if !last.1.ends_with(TAIL) {
                last.1.push_str(said.trim());
            }
        }
        i += used;
    }
    out
}

pub fn spoken(text: &str, lang: &str) -> String {
    pieces(text, lang).into_iter().map(|p| p.1).collect::<Vec<_>>().join(" ")
}

pub fn written(words: &mut Vec<(String, f64, f64)>, text: &str, lang: &str) {
    let all = pieces(text, lang);
    if all.iter().map(|p| p.1.split_whitespace().count()).sum::<usize>() != words.len() {
        return;
    }
    let mut out = vec![];
    let mut at = 0;
    for (shown, said) in all {
        let n = said.split_whitespace().count();
        let mine = &words[at..at + n];
        let shown: Vec<&str> = shown.split_whitespace().collect();
        for (k, w) in shown.iter().enumerate() {
            let place = |k: usize| {
                let x = k as f64 * n as f64 / shown.len() as f64;
                let j = (x.floor() as usize).min(n - 1);
                (j, x - j as f64)
            };
            let ((a, from), (b, to)) = (place(k), place(k + 1));
            let start = if from < 1e-6 { mine[a].1 } else { mine[a].1 + (mine[a].2 - mine[a].1) * from };
            let end = if to < 1e-6 && b > 0 { mine[b - 1].2 } else { mine[b].1 + (mine[b].2 - mine[b].1) * to };
            out.push((w.to_string(), start, end));
        }
        at += n;
    }
    *words = out;
}

pub struct Doubt {
    pub missing: String,
    pub extra: String,
    pub letters: usize,
}

fn heard_alike(c: char) -> Option<char> {
    match c {
        '\u{0640}' | '\u{064b}'..='\u{065f}' | '\u{0670}' | 'ء' => None,
        'أ' | 'إ' | 'آ' | 'ٱ' => Some('ا'),
        'ى' | 'ئ' => Some('ي'),
        'ؤ' => Some('و'),
        'ة' => Some('ه'),
        c => Some(c),
    }
}

pub fn doubt(text: &str, heard: &str, lang: &str) -> Option<Doubt> {
    let letters = |s: &str| -> (Vec<char>, Vec<usize>, Vec<String>) {
        let words: Vec<String> = spoken(s, lang).split_whitespace().map(str::to_string).collect();
        let (mut all, mut home) = (vec![], vec![]);
        for (i, w) in words.iter().enumerate() {
            for c in w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).filter_map(|c| if lang == "ar" { heard_alike(c) } else { Some(c) }) {
                all.push(c);
                home.push(i);
            }
        }
        (all, home, words)
    };
    let ((a, a_home, a_words), (b, b_home, b_words)) = (letters(text), letters(heard));
    let (n, m) = (a.len(), b.len());
    const FAR: f32 = 1e9;
    let mut last = [vec![FAR; m + 1], vec![FAR; m + 1], vec![FAR; m + 1]];
    let mut from = vec![[0u8; 3]; (n + 1) * (m + 1)];
    for i in 0..=n {
        let mut row = [vec![FAR; m + 1], vec![FAR; m + 1], vec![FAR; m + 1]];
        for j in 0..=m {
            let best = |v: [f32; 3]| (0..3).fold((FAR, 0u8), |x, k| if v[k] < x.0 { (v[k], k as u8) } else { x });
            if i == 0 && j == 0 {
                row[0][0] = 0.0;
                continue;
            }
            let at = i * (m + 1) + j;
            if i > 0 && j > 0 {
                let (c, k) = best([last[0][j - 1], last[1][j - 1], last[2][j - 1]]);
                (row[0][j], from[at][0]) = (c + if a[i - 1] == b[j - 1] { 0.0 } else { 1.0 }, k);
            }
            if i > 0 {
                (row[1][j], from[at][1]) = best([last[0][j] + 1.4, last[1][j] + 0.2, last[2][j] + 1.4]);
            }
            if j > 0 {
                (row[2][j], from[at][2]) = best([row[0][j - 1] + 1.4, row[1][j - 1] + 1.4, row[2][j - 1] + 0.2]);
            }
        }
        last = row;
    }
    let (mut i, mut j) = (n, m);
    let mut state = (0..3).min_by(|x, y| last[*x][m].total_cmp(&last[*y][m])).unwrap_or(0);
    let mut steps: Vec<(usize, usize, usize, bool)> = vec![];
    while i > 0 || j > 0 {
        let back = from[i * (m + 1) + j][state] as usize;
        match state {
            0 => (i, j) = (i - 1, j - 1),
            1 => i -= 1,
            _ => j -= 1,
        }
        steps.push((state, i, j, state == 0 && a[i] == b[j]));
        state = back;
    }
    steps.reverse();
    let mut worst: Option<Doubt> = None;
    let mut k = 0;
    while k < steps.len() {
        if steps[k].3 {
            k += 1;
            continue;
        }
        let (mut end, mut same) = (k, 0);
        for (q, s) in steps.iter().enumerate().skip(k) {
            same = if s.3 { same + 1 } else { 0 };
            if same > 2 {
                break;
            }
            if !s.3 {
                end = q + 1;
            }
        }
        let part = &steps[k..end];
        let (lost, more) = (part.iter().filter(|s| s.0 == 1).count(), part.iter().filter(|s| s.0 == 2).count());
        let size = lost.abs_diff(more);
        if size >= 7 && worst.as_ref().is_none_or(|w| size > w.letters) {
            let show = |kind: usize, home: &[usize], words: &[String]| {
                let mut at: Vec<usize> = part.iter().filter(|s| s.0 == kind).map(|s| home[if kind == 1 { s.1 } else { s.2 }]).collect();
                at.dedup();
                at.iter().map(|w| words[*w].as_str()).collect::<Vec<_>>().join(" ").trim_end_matches(TAIL).to_string()
            };
            worst = Some(Doubt { missing: if lost > more { show(1, &a_home, &a_words) } else { String::new() }, extra: if more > lost { show(2, &b_home, &b_words) } else { String::new() }, letters: size });
        }
        k = end.max(k + 1);
    }
    if worst.is_none() {
        let bare = |w: &[String]| w.iter().map(|w| w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>()).filter(|w| !w.is_empty()).collect::<Vec<_>>();
        let (wanted, got) = (bare(&a_words), bare(&b_words));
        let twice = |w: &[String], k: usize| w.len() >= 2 * k && w[w.len() - k..] == w[w.len() - 2 * k..w.len() - k];
        worst = (1..=4).find(|k| twice(&got, *k) && !twice(&wanted, *k)).map(|k| got[got.len() - k..].join(" ")).filter(|w| w.chars().count() > 3).map(|w| Doubt { missing: String::new(), letters: w.chars().count(), extra: w });
    }
    worst
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repeated_or_a_missing_phrase_is_found_and_small_slips_are_not() {
        let text = "Keine Schlange, keine böse Überraschung auf der Rechnung. Bereit für die nächste Fahrt?";
        let twice = doubt(text, "Keine Schlange, keine böse Überraschung auf der Rechnung, auf der Rechnung. Bereit für die nächste Fahrt?", "de").unwrap();
        assert!(twice.extra.contains("der Rechnung") && twice.missing.is_empty(), "{}", twice.extra);
        let lost = doubt(text, "Keine Schlange. Bereit für die nächste Fahrt?", "de").unwrap();
        assert!(lost.missing.contains("böse Überraschung"), "{}", lost.missing);
        assert!(doubt(text, "keine schlange keine böse überaschung auf der rechnung bereit für die nechste fahrt", "de").is_none());
        assert!(doubt("Nur neunundvierzig Euro neunzig, ab neun Uhr dreißig", "Nur 49,90 € ab 9:30 Uhr.", "de").is_none());
        assert_eq!(doubt("¿Listo para volver a rodar?", "¿Listo para volver a rodar? ¿A rodar?", "es").unwrap().extra, "a rodar");
        for heard in ["only $49.90 a month from 9.30am.", "Only $49.90 a month, from 9:30 a.m.", "Only $49.90 a month from 9.30 AM"] {
            assert!(doubt("Only $49.90 a month, from 9:30 am.", heard, ENGLISH).is_none(), "{heard}");
        }
        assert!(doubt("Bye bye, now now.", "Bye bye, now now.", "english").is_none());
        assert_eq!(doubt("Pas de file d'attente. Prêt à repartir ?", "Pas de file d'attente.", "fr").unwrap().missing, "Prêt à repartir");
    }

    #[test]
    fn arabic_spelling_and_vowel_marks_are_not_heard_as_missing_words() {
        let marked = "تُطَبِّقُ الشَّرِكَةُ الفِكْرَةَ الجَدِيدَةَ اليَوْمَ";
        assert!(doubt(marked, "تطبق الشركه الفكره الجديده اليوم", "ar").is_none());
        assert!(doubt(marked, "تطبق الشركه الفكره الجديده اليوم", "other").is_some());
        let text = "قهوتك جاهزة قبل أن تصل، وما زالت ساخنة في فنجانك.";
        assert!(doubt(text, "كهوتك جاهزه قبل ان تصل وما زالت ساخنه في فنجانك", "ar").is_none());
        assert!(doubt(text, "قهوتك جاهزة قبل أن تصل", "ar").unwrap().missing.contains("ساخنة"));
        assert!(doubt(text, "قهوتك جاهزة قبل أن تصل، وما زالت ساخنة في فنجانك. وما زالت ساخنة في فنجانك.", "ar").unwrap().missing.is_empty());
    }

    #[test]
    fn numbers_become_the_words_people_say() {
        for (lang, text, said) in [
            ("fr", "Seulement 49,90 € par mois, dès 9h30 le 24/12/2026.", "Seulement quarante-neuf euros quatre-vingt-dix par mois, dès neuf heures trente le vingt-quatre décembre deux mille vingt-six."),
            ("fr", "Économisez 15 % sur 1 250 commandes, 24h/24.", "Économisez quinze pour cent sur mille deux cent cinquante commandes, vingt-quatre heures sur vingt-quatre."),
            ("fr", "M. Dupont habite au 3e étage. 71, 80, 91, 200.", "monsieur Dupont habite au troisième étage. soixante et onze, quatre-vingts, quatre-vingt-onze, deux cents."),
            ("fr", "21 personnes, 3,5 km, 2x plus vite, le 1er mars", "vingt et une personnes, trois virgule cinq kilomètres, deux fois plus vite, le premier mars"),
            ("de", "Nur 49,90 € im Monat, ab 9:30 Uhr am 24.12.2026.", "Nur neunundvierzig Euro neunzig im Monat, ab neun Uhr dreißig am vierundzwanzigsten Dezember zweitausendsechsundzwanzig."),
            ("de", "Sparen Sie 15 % bei 1.250 Bestellungen, z. B. am 3. Mai.", "Sparen Sie fünfzehn Prozent bei tausendzweihundertfünfzig Bestellungen, zum Beispiel am dritten Mai."),
            ("de", "Seit 1985. Im 3. Stock, 1 Stunde, 2x schneller, 0,99 €.", "Seit neunzehnhundertfünfundachtzig. Im dritten Stock, eine Stunde, zweimal schneller, neunundneunzig Cent."),
            ("es", "Solo 49,90 € al mes, desde las 9:30 del 1/05/2026.", "Solo cuarenta y nueve euros con noventa al mes, desde las nueve y media del uno de mayo de dos mil veintiséis."),
            ("es", "21 días, 200 casas, 100 personas, el 15 %, 3.ª planta", "veintiún días, doscientas casas, cien personas, el quince por ciento, tercera planta"),
            ("it", "Solo 49,90 € al mese, dalle 9:30 del 24/12/2026.", "Solo quarantanove euro e novanta al mese, dalle nove e trenta del ventiquattro dicembre duemilaventisei."),
            ("it", "Il 15% su 1.250 ordini, 28 giorni, 3° piano", "Il quindici per cento su milleduecentocinquanta ordini, ventotto giorni, terzo piano"),
            ("pt", "Só R$ 49,90 por mês, a partir das 9h30 de 24/12/2026.", "Só quarenta e nove reais e noventa centavos por mês, a partir das nove e meia de vinte e quatro de dezembro de dois mil e vinte e seis."),
            ("pt", "2 casas, 200 pessoas, 1.250 pedidos, 3º andar", "duas casas, duzentas pessoas, mil duzentos e cinquenta pedidos, terceiro andar"),
            ("nl", "Slechts € 49,90 per maand, vanaf 9.30 uur op 24-12-2026.", "Slechts negenenveertig euro negentig per maand, vanaf negen uur dertig op vierentwintig december tweeduizend zesentwintig."),
            ("nl", "Bespaar 15% op 1.250 bestellingen, 3e verdieping, 22 dagen", "Bespaar vijftien procent op duizend tweehonderdvijftig bestellingen, derde verdieping, tweeëntwintig dagen"),
            ("de", "Mehr auf harbour.com. Müller & Söhne, 9-17 Uhr", "Mehr auf harbour Punkt com. Müller und Söhne, neun bis siebzehn Uhr"),
            ("es", "1 millón de clientes, 2.000.000 clientes", "un millón de clientes, dos millones de clientes"),
            (ENGLISH, "Only $49.90 a month, from 9:30 am on December 24, 2026.", "Only forty-nine dollars ninety a month, from nine thirty A M on December twenty-fourth, twenty twenty-six."),
            (ENGLISH, "Save 15% on 1,250 orders, 24/7. Open 9-17, at 7:00.", "Save fifteen percent on one thousand two hundred and fifty orders, twenty-four seven. Open nine to seventeen, at seven o'clock."),
            (ENGLISH, "The 3rd floor, 3.5 km, 2x faster, £0.99, €1, since 1985", "The third floor, three point five kilometres, two times faster, ninety-nine pence, one euro, since nineteen eighty-five"),
            (ENGLISH, "$20/month at 5 pm. A 10-minute walk & 21 steps, $2.5M", "twenty dollars a month at five P M. A ten-minute walk and twenty-one steps, two point five million dollars"),
            (ENGLISH, "I am 5. Is it 100? No. We ship 200 g, 101 dogs", "I am five. Is it one hundred? No. We ship two hundred grams, one hundred and one dogs"),
        ] {
            assert_eq!(spoken(text, lang), said);
        }
    }

    #[test]
    fn plain_words_stay_and_english_is_left_alone() {
        assert_eq!(spoken("«Bonjour» – dit-elle ; voilà : l’été", "fr"), "Bonjour, dit-elle, voilà: l'été");
        assert_eq!(spoken("Only $49.90, 24/7.", "en"), "Only $49.90, 24/7.");
        for (lang, block) in include_str!("../tests/spoken.txt").split("= ").filter(|b| !b.trim().is_empty()).map(|b| (&b[..2], b)) {
            for l in block.lines().skip(1).filter(|l| !l.contains(['«', '¿', '¡', '’', '–', ';', '"', '„', '&'])) {
                assert_eq!(spoken(l, lang), l.split_whitespace().collect::<Vec<_>>().join(" "));
            }
        }
    }

    #[test]
    fn captions_show_what_was_written_at_the_time_it_is_said() {
        let text = "Nur 49,90 € im Monat";
        let mut words: Vec<(String, f64, f64)> = spoken(text, "de").split(' ').enumerate().map(|(i, w)| (w.to_string(), i as f64, i as f64 + 0.8)).collect();
        written(&mut words, text, "de");
        assert_eq!(words.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["Nur", "49,90", "€", "im", "Monat"]);
        assert_eq!((words[1].1, words[2].2, words[3].1), (1.0, 3.8, 4.0));
    }
}
