//! Compiles the translations in po/*.po into gettext .mo catalogs, so building
//! TermiX needs no gettext tools. The catalogs are embedded in the binary and
//! installed at startup (see src/i18n.rs).

use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=po");
    let out = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let mut catalogs = String::from("&[\n");
    let mut files = fs::read_dir("po")
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    files.sort();
    for path in files {
        if path.extension().is_none_or(|extension| extension != "po") {
            continue;
        }
        let language = path.file_stem().unwrap().to_string_lossy().into_owned();
        let source = fs::read_to_string(&path).expect("readable .po file");
        let catalog = Path::new(&out).join(format!("{language}.mo"));
        fs::write(&catalog, compile(&parse(&source))).expect("writable OUT_DIR");
        catalogs.push_str(&format!(
            "    ({language:?}, include_bytes!({:?})),\n",
            catalog.display().to_string()
        ));
    }
    catalogs.push(']');
    fs::write(Path::new(&out).join("catalogs.rs"), catalogs).expect("writable OUT_DIR");
}

/// One translated message: the key (msgid, plus "\0" and msgid_plural for
/// plurals) and the translation (plural forms separated by "\0").
type Message = (String, String);

#[derive(Default)]
struct Entry {
    fuzzy: bool,
    id: String,
    plural: Option<String>,
    forms: Vec<String>,
}

/// Which string the last keyword started; continuation lines extend it.
enum Field {
    None,
    Id,
    Plural,
    Form(usize),
}

fn parse(source: &str) -> Vec<Message> {
    let mut messages = Vec::new();
    let mut entry = Entry::default();
    let mut field = Field::None;
    for line in source.lines().map(str::trim).chain([""]) {
        let starts_entry = line.is_empty() || line.starts_with('#') || line.starts_with("msgid ");
        if starts_entry && !matches!(field, Field::None) {
            finish(std::mem::take(&mut entry), &mut messages);
            field = Field::None;
        }
        if line.starts_with("#,") && line.contains("fuzzy") {
            entry.fuzzy = true;
        } else if let Some(rest) = line.strip_prefix("msgid_plural ") {
            entry.plural = Some(unquote(rest));
            field = Field::Plural;
        } else if let Some(rest) = line.strip_prefix("msgid ") {
            entry.id = unquote(rest);
            field = Field::Id;
        } else if let Some(rest) = line.strip_prefix("msgstr[") {
            let (index, text) = rest.split_once("] ").expect("msgstr[N] \"…\"");
            let index = index.parse::<usize>().expect("plural form index");
            entry
                .forms
                .resize(entry.forms.len().max(index + 1), String::new());
            entry.forms[index] = unquote(text);
            field = Field::Form(index);
        } else if let Some(rest) = line.strip_prefix("msgstr ") {
            entry.forms = vec![unquote(rest)];
            field = Field::Form(0);
        } else if line.starts_with('"') {
            let text = unquote(line);
            match field {
                Field::Id => entry.id.push_str(&text),
                Field::Plural => entry.plural.get_or_insert_default().push_str(&text),
                Field::Form(index) => entry.forms[index].push_str(&text),
                Field::None => {}
            }
        }
    }
    messages
}

/// Keeps entries that are fully translated and not fuzzy (the header always).
fn finish(entry: Entry, messages: &mut Vec<Message>) {
    let header = entry.id.is_empty();
    if !header
        && (entry.fuzzy || entry.forms.is_empty() || entry.forms.iter().any(String::is_empty))
    {
        return;
    }
    let key = match entry.plural {
        Some(plural) => format!("{}\0{plural}", entry.id),
        None => entry.id,
    };
    messages.push((key, entry.forms.join("\0")));
}

fn unquote(text: &str) -> String {
    let inner = text.trim().trim_start_matches('"').trim_end_matches('"');
    let mut out = String::new();
    let mut characters = inner.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        match characters.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

/// The GNU .mo format: a header, two tables of (length, offset), the strings.
fn compile(messages: &[Message]) -> Vec<u8> {
    let mut messages = messages.to_vec();
    messages.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    messages.dedup_by(|a, b| a.0 == b.0);
    let count = messages.len() as u32;
    let originals = 28;
    let translations = originals + 8 * count;
    let mut strings = translations + 8 * count;
    let mut tables = Vec::new();
    let mut data = Vec::new();
    for column in [0, 1] {
        for message in &messages {
            let text = if column == 0 { &message.0 } else { &message.1 };
            tables.extend((text.len() as u32).to_le_bytes());
            tables.extend(strings.to_le_bytes());
            data.extend(text.as_bytes());
            data.push(0);
            strings += text.len() as u32 + 1;
        }
    }
    let mut out = Vec::new();
    for word in [
        0x9504_12de_u32,
        0,
        count,
        originals,
        translations,
        0,
        strings,
    ] {
        out.extend(word.to_le_bytes());
    }
    out.extend(tables);
    out.extend(data);
    out
}
