//! Optional slur filter: replaces slurs with asterisks. The words, and how to
//! write them, are in slurs.txt.

use once_cell::sync::Lazy;
use regex::Regex;
use std::cmp::Reverse;

static FILTER: Lazy<Filter> = Lazy::new(|| Filter::parse(include_str!("slurs.txt")));

/// Four or more single letters in a row, like "n-i-g-g-a".
static SPELLED_OUT: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\b[a-z0-9](?:[^a-z0-9_]{1,3}[a-z0-9]){3,}\b").unwrap());

struct Filter {
    /// Plain-letter entries, matched against folded text.
    folded: Regex,
    /// Entries with an accented or non-Latin letter, matched as written.
    verbatim: Regex,
    /// Harmless phrases. A slur found inside one of these is left alone.
    harmless: Regex,
}

impl Filter {
    fn parse(list: &str) -> Filter {
        let (mut folded, mut verbatim, mut harmless) = (Vec::new(), Vec::new(), Vec::new());
        for line in list.lines() {
            let entry = line.split('#').next().unwrap_or("").trim();
            if let Some(phrase) = entry.strip_prefix('!') {
                harmless.push(
                    regex::escape(phrase)
                        .replace(r"\*", "[a-z0-9_]*")
                        .replace(' ', "[^a-z0-9_]+"),
                );
            } else if !entry.is_ascii() {
                verbatim.push(regex::escape(entry).replace(r"\*", "[a-zа-яё]*"));
            } else if !entry.is_empty() {
                folded.push(entry);
            }
        }
        // The first alternative that fits wins, so "nig nog" has to come before "nig".
        folded.sort_by_key(|entry| Reverse(entry.len()));
        let folded: Vec<String> = folded.into_iter().map(folded_pattern).collect();

        Filter {
            folded: Regex::new(&format!(
                r"\b{{start-half}}(?:{})[sz$]*\b{{end-half}}",
                folded.join("|")
            ))
            .unwrap(),
            verbatim: Regex::new(&format!(r"(?i)\b(?:{})s?\b", verbatim.join("|"))).unwrap(),
            harmless: Regex::new(&format!(
                r"\b{{start-half}}(?:{})\b{{end-half}}",
                harmless.join("|")
            ))
            .unwrap(),
        }
    }
}

/// `text` with slurs masked if the filter is switched on.
pub fn apply(enabled: bool, text: &str) -> String {
    if enabled {
        mask(text)
    } else {
        text.to_string()
    }
}

/// Replaces every slur with one asterisk per character. Spaces and the number
/// of characters stay the same.
pub fn mask(text: &str) -> String {
    let join = |chars: &[(usize, char)]| chars.iter().map(|&(_, c)| c).collect::<String>();

    // Folded characters, each with its byte position in `text`.
    let mut chars: Vec<(usize, char)> = text
        .char_indices()
        .filter_map(|(at, c)| Some((at, fold(c)?)))
        .collect();

    // Take the separators out of "n-i-g-g-a" so it reads as one word.
    let spelled_out: Vec<_> = SPELLED_OUT
        .find_iter(&join(&chars))
        .map(|m| m.range())
        .collect();
    let mut index = 0;
    chars.retain(|(_, c)| {
        let separator = !c.is_ascii_alphanumeric() && spelled_out.iter().any(|r| r.contains(&index));
        index += 1;
        !separator
    });

    let folded = join(&chars);
    let position = |i: usize| chars.get(i).map_or(text.len(), |&(at, _)| at);
    let harmless: Vec<_> = FILTER.harmless.find_iter(&folded).map(|m| m.range()).collect();
    let mut slurs: Vec<_> = FILTER
        .folded
        .find_iter(&folded)
        .filter(|m| !harmless.iter().any(|h| h.start <= m.start() && m.end() <= h.end))
        .map(|m| position(m.start())..position(m.end()))
        .collect();
    slurs.extend(FILTER.verbatim.find_iter(text).map(|m| m.range()));

    text.char_indices()
        .map(|(at, c)| {
            if !c.is_whitespace() && slurs.iter().any(|s| s.contains(&at)) {
                '*'
            } else {
                c
            }
        })
        .collect()
}

/// Reduces a character to plain lowercase ASCII, so one pattern covers every way
/// of writing a letter and folded positions are also byte positions. Letters
/// with no Latin base become `_`, symbols become a space, and invisible
/// characters (combining accents, zero-width spaces) are dropped.
fn fold(c: char) -> Option<char> {
    let c = match c as u32 {
        // Full-width forms, then the bold, italic and script maths alphabets.
        n @ 0xff01..=0xff5e => char::from_u32(n - 0xfee0)?,
        n @ 0x1d400..=0x1d6a3 => char::from_u32(u32::from(b'a') + (n - 0x1d400) % 26)?,
        _ => c,
    };
    Some(match c.to_lowercase().next()? {
        '_' => '-',
        c if c.is_whitespace() => ' ',
        c if c.is_ascii() => c,
        '\u{ad}'
        | '\u{300}'..='\u{36f}'
        | '\u{200b}'..='\u{200f}'
        | '\u{2060}'
        | '\u{20d0}'..='\u{20ff}'
        | '\u{fe00}'..='\u{fe0f}'
        | '\u{feff}' => return None,
        '‘' | '’' | 'ʼ' => '\'',
        '\u{2010}'..='\u{2015}' => '-',
        // Accented letters, then Greek and Cyrillic ones that look Latin.
        'à'..='å' | 'ā' | 'ă' | 'ą' | 'α' | 'δ' | 'λ' | '∆' | 'а' => 'a',
        'ç' | 'ć' | 'č' | 'с' => 'c',
        'ď' | 'đ' => 'd',
        'è'..='ë' | 'ē' | 'ė' | 'ę' | 'ě' | 'ε' | 'σ' | 'е' => 'e',
        'ğ' | 'ģ' => 'g',
        'ì'..='ï' | 'ī' | 'į' | 'ı' | 'ι' | 'і' => 'i',
        'ķ' | 'κ' | 'к' => 'k',
        'ł' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ő' | 'ο' | 'о' => 'o',
        'р' => 'p',
        'ř' => 'r',
        'ś' | 'š' | 'ş' | 'ș' => 's',
        'ť' | 'ţ' | 'ț' => 't',
        'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' | 'у' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        // Chinese, Japanese and Korean put no spaces around Latin words.
        c if c.is_alphanumeric() && c < '\u{2e80}' => '_',
        _ => ' ',
    })
}

/// Regex for one plain-letter entry of the list.
fn folded_pattern(entry: &str) -> String {
    let core = entry.trim_matches('*');
    let is_stem = core != entry;
    let spell = |hyphen: &str| {
        let words = core.split(' ').map(|word| {
            let runs = word.as_bytes().chunk_by(|a, b| a == b);
            let runs = runs.map(|run| letters(run[0], run.len(), is_stem, hyphen));
            runs.collect::<Vec<_>>().join(hyphen)
        });
        words.collect::<Vec<_>>().join("[ -]*")
    };

    // Long words may be hyphenated between syllables.
    let whole = spell(if core.len() >= 5 { "-?" } else { "" });
    if !is_stem {
        return whole;
    }
    let any = |open: bool| if open { "[a-z0-9_]*" } else { "" };
    let (before, after) = (any(entry.starts_with('*')), any(entry.ends_with('*')));
    format!("{before}{}{after}|{whole}", spell(""))
}

/// Regex for `count` of the same letter in a row, including its usual stand-ins.
/// "x" and "*" can replace any vowel.
fn letters(letter: u8, count: usize, is_stem: bool, hyphen: &str) -> String {
    let one = match letter {
        b'a' => "[a4@x*]".to_string(),
        b'e' => "[e3x*]".to_string(),
        b'i' => "[i1!|x*]".to_string(),
        b'o' => "[o0x*]".to_string(),
        b'u' => "[ux*]".to_string(),
        b'y' => "[yx*]".to_string(),
        b's' => "[s$]".to_string(),
        b't' => "[t7]".to_string(),
        other => regex::escape(&char::from(other).to_string()),
    };
    match count {
        1 if is_stem => format!("{one}+"),
        // Doubling a letter often makes a different word (Danish "kikke", Dutch
        // "Jaap"), but three or more is someone stretching the sound.
        1 => format!("{one}(?:{one}{{2,}})?"),
        _ => format!("{one}(?:{hyphen}{one}){{{},}}", count - 1),
    }
}

#[cfg(test)]
mod tests {
    use super::mask;

    fn entries() -> impl Iterator<Item = String> {
        include_str!("slurs.txt")
            .lines()
            .map(|line| line.split('#').next().unwrap().trim())
            .filter(|entry| !entry.is_empty() && !entry.starts_with('!'))
            .map(|entry| entry.replace('*', ""))
    }

    fn assert_gone(text: &str) {
        let masked = mask(text);
        assert!(!masked.contains(char::is_alphanumeric), "{text:?} became {masked:?}");
        assert_eq!(masked.chars().count(), text.chars().count(), "{text:?}");
        assert_eq!(mask(&masked), masked, "{text:?}");
    }

    #[test]
    fn masks_every_entry() {
        for entry in entries() {
            assert_gone(&entry);
            assert_gone(&entry.to_uppercase());
            if entry != "lesbo" {
                assert_gone(&format!("\"{entry}s\"")); // "Lesbos" is an island
            }
        }
    }

    #[test]
    fn masks_disguised_spellings() {
        for entry in entries().filter(|entry| entry.is_ascii()) {
            let swap = |pairs: [(char, &str); 4]| {
                pairs.iter().fold(entry.clone(), |text, (from, to)| text.replace(*from, to))
            };
            assert_gone(&swap([('a', "4"), ('e', "3"), ('i', "1"), ('o', "0")]));
            assert_gone(&swap([('a', "â"), ('e', "é"), ('i', "ï"), ('o', "ø")]));
            assert_gone(&swap([('a', "а"), ('e', "е"), ('i', "і"), ('o', "о")])); // Cyrillic
            assert_gone(&entry.replacen(['a', 'e', 'i', 'o', 'u'], "*", 1));
            assert_gone(&entry.replacen(['a', 'e', 'i', 'o', 'u'], "x", 1));
            assert_gone(&entry.replace(' ', "-"));
            assert_gone(&entry.replace(' ', ""));

            let each = |change: fn(char) -> String| entry.chars().map(change).collect::<String>();
            assert_gone(&each(|c| format!("{c}\u{200b}")));
            assert_gone(&each(|c| char::from_u32(c as u32 + 0xfee0).unwrap().to_string()).replace('\u{ff00}', " "));
            if entry.len() >= 4 && !entry.contains(' ') {
                assert_gone(&each(|c| format!("{c}-")));
                assert_gone(&each(|c| format!("{c}. ")));
                assert_gone(&each(|c| format!("{c} ")));
            }
        }
        for text in ["niggaaaa", "faaaag", "nig-ga", "my|nigga", "N1GGΛ"] {
            assert!(!mask(text).to_lowercase().contains(['g', 'i']), "{text}");
        }
    }

    #[test]
    fn masks_only_the_slur() {
        assert_eq!(mask("One fag, two DYKES - three"), "One ***, two ***** - three");
        assert_eq!(mask("that coon's batty boy"), "that ****'s ***** ***");
        assert_eq!(mask("俺のniggaは"), "俺の*****は");
        assert_eq!(mask("Niggaz4Life (Deluxe)"), "*********** (Deluxe)");
        assert_eq!(mask(""), "");
    }

    #[test]
    fn leaves_harmless_words_alone() {
        for text in [
            // Words that contain an entry.
            "snigger niggardly Nigeria Niger trigger Knigge-Regeln Honig-Garnelen König-Gerhard",
            "raccoon cocoon tycoon coonskin spices Spice Girls suspicious despicable",
            "Pakistan Japanese gobbledygook homework homie leotard bastard Schwarzenegger",
            "Danish kikke dykke, Dutch Jaap, Finnish pakki kanakeitto, German spaßt",
            "Honiggeruch im Königgarten, ikanakereba naranai, kikanakerya",
            // Harmless phrases.
            "Dick Van Dyke, Dyke & The Blazers, Maine Coon, coon dog, Honky Tonk Women",
            "spic & span, a chink in my armour, homo sapiens, Et homo factus est, Jap, genau",
            "je suis en retard, mes retards, en transe, em transe, Negeri di atas awan",
            "uta o kike, jōtō da, mtoto wa kike, nikker med hodet, kako se spasti",
            // Numbers that could read as letters.
            "600k 900k 100k 24k 4x4 ak47 h2o 2Pac",
            // Spelled-out words that only start or end like one.
            "S-P-I-C-Y, T.Y.C.O.O.N., P A K I S T A N",
            // Left out on purpose, see slurs.txt.
            "Doo Wop (That Thing), wop wop wop, naega niga, ojos negros, trop tard, Netflix-Abo",
            "fuck this shit, bitch, f*** you, **** *****, gay queer lesbian trans",
        ] {
            assert_eq!(mask(text), text);
        }
    }
}
