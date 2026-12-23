//! Turns lists of known ROMs into the metadata pack that Diptych reads.
//!
//! Usage: `diptych-db <own list.tsv> <list.dat>... --hacks <list.dat>...`. Prints one line per ROM, sorted by hash:
//! `sha1<TAB>title<TAB>version<TAB>region<TAB>game code<TAB>base game<TAB>CRC-32<TAB>cover`.
//! All but hash and title may be empty.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::error::Error;
use std::path::Path;
use std::{env, fs};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let own = args
        .next()
        .ok_or("usage: diptych-db <own list.tsv> <list.dat>... --hacks <list.dat>...")?;

    let mut entries = BTreeMap::new();
    let mut hacks = false;
    for path in args {
        if path == "--hacks" {
            hacks = true;
            continue;
        }
        for listed in parse_dat(&fs::read_to_string(&path)?).map_err(|e| format!("{path}: {e}"))? {
            let sha1 = match checked_sha1(&listed.sha1) {
                // The lists of hacks are written by hand, and a few hashes are damaged
                Err(e) if hacks => {
                    eprintln!("{path}: skipped {}: {e}", listed.name);
                    continue;
                }
                result => result.map_err(|e| format!("{path}: {}: {e}", listed.name))?,
            };
            let entry = Entry {
                crc32: if is_hex(&listed.crc32, 8) {
                    listed.crc32.clone()
                } else {
                    String::new()
                },
                cover: cover(&listed.name),
                ..if hacks { hack(&listed) } else { released(&listed) }
            };
            if let Some(other) = entries.insert(sha1, entry) {
                return Err(format!("{path}: {} has the same hash as {}", listed.name, other.title).into());
            }
        }
    }
    drop_shared_codes(&mut entries);
    // Our own list wins over the others. It has the first four columns of the pack.
    for line in fs::read_to_string(&own)?.lines() {
        let [sha1, title, version, region] = line.split('\t').collect::<Vec<_>>()[..] else {
            return Err(format!("{own}: not four columns: {line:?}").into());
        };
        let entry = Entry {
            title: title.to_owned(),
            version: version.to_owned(),
            region: region.to_owned(),
            ..Entry::default()
        };
        entries.insert(checked_sha1(sha1)?, entry);
    }
    for (sha1, entry) in entries {
        let Entry {
            title,
            version,
            region,
            code,
            base,
            crc32,
            cover,
        } = entry;
        println!("{sha1}\t{title}\t{version}\t{region}\t{code}\t{base}\t{crc32}\t{cover}");
    }
    Ok(())
}

/// A game as a list has it.
#[derive(Debug, Default, PartialEq)]
struct Listed {
    name: String,
    description: String,
    version: String,
    file: String,
    sha1: String,
    crc32: String,
    serial: String,
}

/// Reads every game in a clrmamepro list.
fn parse_dat(text: &str) -> Result<Vec<Listed>, String> {
    let mut games = Vec::new();
    let mut game = Listed::default();
    for line in text.lines().map(str::trim) {
        if line == "game (" {
            game = Listed::default();
        } else if let Some(quoted) = line.strip_prefix("name ") {
            quoted.trim_matches('"').clone_into(&mut game.name);
        } else if let Some(quoted) = line.strip_prefix("description ") {
            quoted.trim_matches('"').clone_into(&mut game.description);
        } else if let Some(quoted) = line.strip_prefix("version ") {
            quoted.trim_matches('"').clone_into(&mut game.version);
        } else if let Some(rom) = line.strip_prefix("rom ( ") {
            if game.name.is_empty() {
                return Err(format!("no name before {line}"));
            }
            // The file name comes first and may contain anything, so look for the rest from the end
            let after = |key: &str| {
                let (_, rest) = rom.rsplit_once(key)?;
                rest.split(' ').next().map(|value| value.trim_matches('"').to_owned())
            };
            game.sha1 = after(" sha1 ").unwrap_or_default();
            game.crc32 = after(" crc ").unwrap_or_default().to_ascii_lowercase();
            game.serial = after(" serial ").unwrap_or_default();
            if let Some((file, _)) = rom.strip_prefix("name \"").and_then(|rest| rest.split_once("\" ")) {
                file.clone_into(&mut game.file);
            }
            games.push(std::mem::take(&mut game));
        }
    }
    if games.is_empty() {
        return Err("no games".to_owned());
    }
    Ok(games)
}

/// Clears the codes that several games share: they do not say which game a hack is made from.
fn drop_shared_codes(entries: &mut BTreeMap<String, Entry>) {
    let mut titles: HashMap<&str, HashSet<&str>> = HashMap::new();
    for entry in entries.values() {
        titles.entry(&entry.code).or_default().insert(&entry.title);
    }
    let shared: HashSet<String> = titles
        .into_iter()
        .filter(|(_, titles)| titles.len() > 1)
        .map(|(code, _)| code.to_owned())
        .collect();
    for entry in entries.values_mut() {
        if shared.contains(&entry.code) {
            entry.code.clear();
        }
    }
}

fn checked_sha1(text: &str) -> Result<String, String> {
    if is_hex(text, 40) {
        Ok(text.to_ascii_lowercase())
    } else {
        Err(format!("not a SHA-1: {text:?}"))
    }
}

fn is_hex(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// What a list says about a ROM.
#[derive(Debug, Default, PartialEq)]
struct Entry {
    title: String,
    /// Such as `Rev 1` or `Proto`. Empty for the usual version.
    version: String,
    region: String,
    /// The four characters in the header of a GBA game, or `NTR-` and those of a DS game.
    code: String,
    /// For a hack, the game it is made from, as far as the list says.
    base: String,
    /// Patches name the ROM they need by this.
    crc32: String,
    /// What the cover is called in the libretro collection, if it has one, without `.png`.
    cover: String,
}

/// Covers are called what the lists call the game, except for characters that file names cannot have.
fn cover(name: &str) -> String {
    name.replace(['&', '*', '/', ':', '`', '<', '>', '?', '\\', '|', '"'], "_")
}

fn released(listed: &Listed) -> Entry {
    let entry = entry(&listed.name);
    // DS games use many codes of GBA games for other games. `NTR-` is how Nintendo starts them.
    let prefix = match Path::new(&listed.file).extension().and_then(|kind| kind.to_str()) {
        Some("gba") => "",
        Some("nds") => "NTR-",
        _ => return entry,
    };
    let is_code = listed.serial.len() == 4 && listed.serial.bytes().all(|b| b.is_ascii_alphanumeric());
    // Homebrew has the region `World` and invents its codes, or shares them with other homebrew
    if !is_code || entry.region == "World" {
        return entry;
    }
    Entry {
        code: format!("{prefix}{}", listed.serial),
        ..entry
    }
}

/// Takes `Game (Japan) [T-En by Somebody]` apart. The version is in a field of its own or in the description.
fn hack(listed: &Listed) -> Entry {
    let (name, author) = listed.name.split_once(" [").unwrap_or((&listed.name, ""));
    let described = listed
        .description
        .split_once(" version (")
        .and_then(|(_, rest)| rest.split_once(')'))
        .map_or("", |(version, _)| version);
    let mut version = if listed.version.is_empty() {
        described
    } else {
        &listed.version
    }
    .to_owned();
    // Not `2009 Beta`
    let number = version.split(' ').next().unwrap_or_default();
    if number.contains('.') && number.starts_with(|c: char| c.is_ascii_digit()) {
        version.insert(0, 'v');
    }
    if author.starts_with("T-En") {
        version.insert_str(0, "English ");
        version.truncate(version.trim_end().len());
    }
    if name.ends_with(" (Debug)") {
        version.push_str(", Debug");
    }
    // Some entries name the hacked file instead of the game it is made from
    let base = listed.file.rsplit_once('.').map_or("", |(file, _)| file);
    let base = if base.contains(" (") {
        let Entry {
            title, version, region, ..
        } = entry(&base.split(" [").next().unwrap_or_default().replace(")(", ") ("));
        [title, region, version]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    } else {
        String::new()
    };
    Entry {
        title: entry(name).title,
        version,
        base,
        ..Entry::default()
    }
}

/// Takes `Legend, The - Part Two (Europe) (En,Fr) (Rev 1)` apart. The title becomes `The Legend - Part Two`.
fn entry(name: &str) -> Entry {
    let (plain, notes) = match name.split_once(" (") {
        Some((plain, notes)) => (plain, notes.trim_end_matches(')')),
        None => (name, ""),
    };
    let mut notes = notes.split(") (");
    Entry {
        title: plain.split(" - ").map(article_first).collect::<Vec<_>>().join(" - "),
        region: notes.next().unwrap_or_default().to_owned(),
        version: notes.filter(|note| !is_detail(note)).collect::<Vec<_>>().join(", "),
        ..Entry::default()
    }
}

fn article_first(part: &str) -> String {
    const ARTICLES: [&str; 14] = [
        "The", "A", "An", "Der", "Die", "Das", "Le", "La", "Les", "L'", "Los", "Las", "Il", "Gli",
    ];
    match part.rsplit_once(", ") {
        Some((rest, "L'")) => format!("L'{rest}"),
        Some((rest, article)) if ARTICLES.contains(&article) => format!("{article} {rest}"),
        _ => part.to_owned(),
    }
}

/// Notes on languages and hardware, which say nothing about which game or version it is.
fn is_detail(note: &str) -> bool {
    const HARDWARE: [&str; 6] = [
        "SGB Enhanced",
        "CGB+SGB Enhanced",
        "GB Compatible",
        "Rumble Version",
        "NP",
        "NDSi Enhanced",
    ];
    note.split(", ").all(|part| HARDWARE.contains(&part))
        || note.split(',').all(|part| {
            let language = part.split('-').next().unwrap_or_default().as_bytes();
            matches!(language, [first, second] if first.is_ascii_uppercase() && second.is_ascii_lowercase())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA1: &str = "0123456789ABCDEF0123456789abcdef01234567";

    #[test]
    fn reads_name_and_hash() {
        let dat = format!(
            "clrmamepro (\n\tname \"List\"\n)\n\ngame (\n\tname \"Game (USA)\"\n\tregion \"USA\"\n\
             \trom ( name \"Game sha1 (USA).gb\" size 1 crc 00FF00FF md5 00 sha1 {SHA1} serial \"X\" )\n)\n"
        );
        let expected = Listed {
            name: "Game (USA)".into(),
            file: "Game sha1 (USA).gb".into(),
            sha1: SHA1.into(),
            crc32: "00ff00ff".into(),
            serial: "X".into(),
            ..Listed::default()
        };
        assert_eq!(parse_dat(&dat).unwrap(), [expected]);
    }

    #[test]
    fn takes_hacks_apart() {
        for (name, description, field, file, title, version, base) in [
            (
                "Hack [Hack by A]",
                "Fan-made",
                "2.1",
                "Game Red (U)(Group).gba",
                "Hack",
                "v2.1",
                "Game Red · U · Group",
            ),
            (
                "Game, The (Japan) [T-En by B]",
                "English translation by B version (Beta 1)",
                "",
                "Game, The (Japan) (Rev 1) [T-En by B].gb",
                "The Game",
                "English Beta 1",
                "The Game · Japan · Rev 1",
            ),
            (
                "Hack (Debug) [Hack by C]",
                "Hack by C version (2009 Beta)",
                "",
                "hack.gbc",
                "Hack",
                "2009 Beta, Debug",
                "",
            ),
            ("Game [T-En by D]", "", "", "game.gba", "Game", "English", ""),
        ] {
            let listed = Listed {
                name: name.into(),
                description: description.into(),
                version: field.into(),
                file: file.into(),
                ..Listed::default()
            };
            let expected = Entry {
                title: title.into(),
                version: version.into(),
                base: base.into(),
                ..Entry::default()
            };
            assert_eq!(hack(&listed), expected);
        }
    }

    #[test]
    fn only_codes_from_nintendo_are_trusted() {
        for (name, file, serial, code) in [
            ("Game (USA)", "Game.gba", "ABCE", "ABCE"),
            ("Game (USA, Europe) (Rev 1)", "Game.gba", "ABCE", "ABCE"),
            ("Homebrew (World) (Demo 1)", "Game.gba", "ABCE", ""),
            ("Game (USA)", "Game.gba", "ABCDEF", ""),
            ("Game (USA)", "Game.gba", "", ""),
            ("Game (USA)", "Game.nds", "ABCE", "NTR-ABCE"),
            ("Game (USA)", "Game.gbc", "ABCE", ""),
        ] {
            let listed = Listed {
                name: name.into(),
                file: file.into(),
                serial: serial.into(),
                ..Listed::default()
            };
            assert_eq!(released(&listed).code, code, "{name} {file} {serial}");
        }
    }

    #[test]
    fn only_codes_of_one_game_are_kept() {
        let game = |title: &str, code: &str| Entry {
            title: title.into(),
            code: code.into(),
            ..Entry::default()
        };
        let list = [
            game("A", "AAAA"),
            game("A", "AAAA"),
            game("B", "BBBB"),
            game("C", "BBBB"),
        ];
        let mut entries = (0..).map(|n: u8| n.to_string()).zip(list).collect();

        drop_shared_codes(&mut entries);

        let codes: Vec<_> = entries.values().map(|entry| entry.code.as_str()).collect();
        assert_eq!(codes, ["AAAA", "AAAA", "", ""]);
    }

    #[test]
    fn covers_have_names_of_files() {
        assert_eq!(cover("A: B & C (USA) (Rev 1)"), "A_ B _ C (USA) (Rev 1)");
    }

    #[test]
    fn refuses_damaged_lists() {
        for dat in [
            "",
            &format!("game (\n\tname \"A\"\n\trom ( sha1 {SHA1} )\n)\ngame (\n\trom ( sha1 {SHA1} )\n)"),
        ] {
            assert!(parse_dat(dat).is_err(), "{dat}");
        }
        assert!(checked_sha1("12").is_err());
    }

    #[test]
    fn takes_names_apart() {
        for (name, title, version, region) in [
            ("Tetris (World)", "Tetris", "", "World"),
            (
                "Legend, The - Part, A (Europe) (En,Fr) (Rev 1)",
                "The Legend - A Part",
                "Rev 1",
                "Europe",
            ),
            ("Aventure, L' (France)", "L'Aventure", "", "France"),
            (
                "Red, Blue (Japan, USA) (SGB Enhanced, GB Compatible)",
                "Red, Blue",
                "",
                "Japan, USA",
            ),
            (
                "Game (USA) (SGB Enhanced) (Proto 2) (Virtual Console)",
                "Game",
                "Proto 2, Virtual Console",
                "USA",
            ),
            ("Game (Brazil) (Pt-BR,En)", "Game", "", "Brazil"),
            ("Game (USA) (NDSi Enhanced) (Rev 1)", "Game", "Rev 1", "USA"),
            ("Game (USA) (CGB+SGB Enhanced)", "Game", "", "USA"),
            ("Untagged", "Untagged", "", ""),
        ] {
            let expected = Entry {
                title: title.into(),
                version: version.into(),
                region: region.into(),
                ..Entry::default()
            };
            assert_eq!(entry(name), expected);
        }
    }
}
