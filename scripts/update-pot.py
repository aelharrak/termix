#!/usr/bin/env python3
"""Keeps the translation files in step with the code.

- Every tr("…") / ntr("…", "…") literal in native/src must have an entry in
  native/po/fr.po (the reference translation); missing ones are listed and
  the script fails, so CI catches untranslated text.
- Writes native/po/termix.pot (all msgids, empty translations), the template
  Weblate and translators start new languages from.

Usage: python3 scripts/update-pot.py [--check]
  --check  only verify; do not write termix.pot (fails if it is out of date).
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SOURCES = ROOT / "native" / "src"
REFERENCE = ROOT / "native" / "po" / "fr.po"
TEMPLATE = ROOT / "native" / "po" / "termix.pot"

# tr("…") and the first two literals of ntr("…", "…", n), on one or more lines.
TR = re.compile(r'\btr\(\s*"((?:[^"\\]|\\.)*)"\s*,?\s*\)')
NTR = re.compile(r'\bntr\(\s*"((?:[^"\\]|\\.)*)"\s*,\s*"((?:[^"\\]|\\.)*)"')
# Text passed to helpers that call tr() themselves.
INDIRECT = [
    # ("Menu Label", "action-name") pairs: palette, menus, tab colors.
    re.compile(r'\(\s*"([A-Z][^"]*)",\s*"[a-z][a-z-]*"\s*\)'),
    re.compile(r'\bitem\(\s*"([^"]+)",'),
    re.compile(r'\bpreferences_(?:row|section)\(\s*"([^"]+)"'),
    re.compile(r'\bpreferences_row\(\s*"[^"]*",\s*Some\("([^"]+)"\)'),
    re.compile(r'\b(?:header_button|icon_button)\(\s*"[^"]*",\s*"([^"]+)"'),
    re.compile(r'\bshow_picker\(\s*&\w+,\s*"([^"]+)",\s*"([^"]+)"'),
    re.compile(r'\bentry\(\s*&[\w.]+,\s*"([^"]+)"'),
]


def unescape(text):
    return text.encode("utf-8").decode("unicode_escape").encode("latin-1").decode("utf-8")


def po_entries(text):
    """(msgid, msgid_plural or None) for each entry, header excluded."""
    entries, current, plural, field = [], None, None, None
    for line in text.splitlines() + [""]:
        line = line.strip()
        if line.startswith("msgid_plural "):
            plural, field = line[len("msgid_plural "):].strip('"'), "plural"
        elif line.startswith("msgid "):
            if current:
                entries.append((current, plural))
            current, plural, field = line[len("msgid "):][1:-1], None, "id"
        elif line.startswith('"') and field == "id":
            current += line[1:-1]
        elif line.startswith("msgstr"):
            field = None
    if current:
        entries.append((current, plural))
    return [(unescape(m), unescape(p) if p else None) for m, p in entries]


def escape(text):
    return text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")


def main():
    check = "--check" in sys.argv
    used = set()
    for path in sorted(SOURCES.glob("*.rs")):
        source = path.read_text(encoding="utf-8")
        used.update(unescape(m) for m in TR.findall(source))
        for singular, plural in NTR.findall(source):
            used.add(unescape(singular))
        for pattern in INDIRECT:
            for found in pattern.findall(source):
                for text in found if isinstance(found, tuple) else (found,):
                    used.add(unescape(text))
    reference = po_entries(REFERENCE.read_text(encoding="utf-8"))
    known = {msgid for msgid, _ in reference}
    missing = sorted(used - known)
    if missing:
        print("Missing from native/po/fr.po:")
        for msgid in missing:
            print(f'  msgid "{escape(msgid)}"')
    pot = ['msgid ""', 'msgstr ""', '"Content-Type: text/plain; charset=UTF-8\\n"', ""]
    for msgid, plural in reference:
        pot.append(f'msgid "{escape(msgid)}"')
        if plural:
            pot += [f'msgid_plural "{escape(plural)}"', 'msgstr[0] ""', 'msgstr[1] ""']
        else:
            pot.append('msgstr ""')
        pot.append("")
    text = "\n".join(pot)
    if check:
        if not TEMPLATE.exists() or TEMPLATE.read_text(encoding="utf-8") != text:
            print("native/po/termix.pot is out of date: run python3 scripts/update-pot.py")
            return 1
    else:
        TEMPLATE.write_text(text, encoding="utf-8")
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())
