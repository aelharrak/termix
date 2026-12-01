//! Translations through gettext. The catalogs compiled from po/*.po by
//! build.rs are embedded, written to `$XDG_DATA_HOME/termix/locale` at
//! startup (only when changed), and bound to the "termix" domain.

use super::*;
use std::{
    cell::RefCell,
    collections::HashMap,
    ffi::{CString, c_char, c_int},
    fs, io,
    os::unix::ffi::OsStrExt,
    path::Path,
};

const DOMAIN: &str = "termix";

/// (language, compiled .mo catalog) for every po/*.po file.
const CATALOGS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/catalogs.rs"));

/// LC_ALL in glibc and musl.
const LC_ALL: c_int = 6;

unsafe extern "C" {
    fn setlocale(category: c_int, locale: *const c_char) -> *mut c_char;
    fn bindtextdomain(domain: *const c_char, directory: *const c_char) -> *mut c_char;
    fn bind_textdomain_codeset(domain: *const c_char, codeset: *const c_char) -> *mut c_char;
}

thread_local! {
    /// Translated strings, looked up once each (there are about a hundred).
    static CACHE: RefCell<HashMap<&'static str, &'static str>> = RefCell::default();
}

/// Uses the user's locale and finds TermiX's catalogs. Call before any `tr`.
pub(crate) fn init_translations() {
    let directory = glib::user_data_dir().join("termix").join("locale");
    for (language, catalog) in CATALOGS {
        if let Err(error) = write_catalog(&directory, language, catalog) {
            eprintln!("TermiX: could not install the {language} translation: {error}");
        }
    }
    let Ok(directory) = CString::new(directory.as_os_str().as_bytes()) else {
        return;
    };
    // SAFETY: called once at startup, before other threads read the locale;
    // every pointer is a valid NUL-terminated string that outlives the call.
    unsafe {
        setlocale(LC_ALL, c"".as_ptr());
        bindtextdomain(c"termix".as_ptr(), directory.as_ptr());
        bind_textdomain_codeset(c"termix".as_ptr(), c"UTF-8".as_ptr());
    }
}

fn write_catalog(directory: &Path, language: &str, catalog: &[u8]) -> io::Result<()> {
    let directory = directory.join(language).join("LC_MESSAGES");
    let path = directory.join(format!("{DOMAIN}.mo"));
    if fs::read(&path).is_ok_and(|installed| installed == catalog) {
        return Ok(());
    }
    fs::create_dir_all(&directory)?;
    let temporary = path.with_extension(format!("mo.{}.tmp", std::process::id()));
    fs::write(&temporary, catalog)?;
    fs::rename(temporary, path)
}

/// The translation of `msgid` in the user's language.
pub(crate) fn tr(msgid: &'static str) -> &'static str {
    CACHE.with_borrow_mut(|cache| {
        *cache.entry(msgid).or_insert_with(|| {
            let translated = glib::dgettext(Some(DOMAIN), msgid);
            if translated == msgid {
                msgid
            } else {
                // lean-ctx: leaks one string per distinct msgid (a fixed, small set).
                Box::leak(translated.as_str().into())
            }
        })
    })
}

/// The singular or plural translation for `count`, with "{}" replaced by it.
pub(crate) fn ntr(singular: &str, plural: &str, count: usize) -> String {
    glib::dngettext(Some(DOMAIN), singular, plural, count as _).replace("{}", &count.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_catalog_is_embedded() {
        let languages = super::CATALOGS
            .iter()
            .map(|(language, _)| *language)
            .collect::<Vec<_>>();
        assert_eq!(languages, ["de", "es", "fr"]);
        for (_, catalog) in super::CATALOGS {
            assert_eq!(&catalog[..4], &0x9504_12de_u32.to_le_bytes());
        }
    }
}
