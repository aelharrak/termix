# Contributing to TermiX

Thank you for helping. Bug reports, translations, and code are all welcome.

## Set up

    sudo apt install build-essential pkg-config libgtk-4-dev libvte-2.91-gtk4-dev
    ./scripts/dev.sh

TermiX runs as a single instance. To test a build while your own TermiX stays
open, give it another application ID and throwaway directories:

    TERMIX_APPLICATION_ID=dev.termix.terminal.Dev \
    XDG_CONFIG_HOME=/tmp/termix-dev/config XDG_STATE_HOME=/tmp/termix-dev/state \
    cargo run --manifest-path native/Cargo.toml

## Before sending a change

    cd native && cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
    ./scripts/test-shell.sh
    ./scripts/test-ui.sh          # needs gtk4-broadwayd (package libgtk-4-bin)

CI runs the same checks, plus AppStream, desktop-file, and man-page validation.
Add a line to the `[Unreleased]` section of CHANGELOG.md for anything a user
would notice.

## Code

- One module per concern under `native/src/` (see docs/architecture.md).
- GTK widgets stay on the main thread; slow work (Git) runs on a worker.
- Terminal signal handlers look their window up with `window_context`, so a
  tab can move between windows.
- User-visible text goes through `tr("…")` (or `ntr` for plurals).
- Parsers get a unit test and a random-input test (`crate::fuzz`).

## Translations

Translations live in `native/po/<language>.po` and are compiled by
`native/build.rs`; no gettext tools are needed to build.

1. Copy `native/po/fr.po` to `native/po/<code>.po` (for example `de.po`).
2. Set `Language:` and `Plural-Forms:` in the header for your language.
3. Translate each `msgstr`. Keep `{}` placeholders.
4. Build and run with `LANGUAGE=<code>` to check.

Spanish and German are generated from the table in
`scripts/translations/es_de.py`: add new strings there, then run it after
`scripts/update-pot.py`.

When a hosted translation service (such as Weblate) is set up for the
repository, it will work on these same files.

## Releases

1. Update the version in `native/Cargo.toml`, the AppStream `<releases>`, the
   man page header, and the CHANGELOG (rename `[Unreleased]`).
2. Commit, then tag: `git tag v0.2.0 && git push --tags`.
3. The Release workflow builds the `.deb` and publishes the GitHub release.

## Conduct

Be kind and assume good faith. Criticize code, not people. Harassment or
discrimination of any kind is not accepted; maintainers may remove content or
contributors that break this.
