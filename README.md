# TermiX

![TermiX with a Git-aware prompt](docs/screenshots/termix.png)

A lightweight, customizable native desktop terminal for Linux. The application UI is GTK 4 and the terminal surface is GNOME VTE for GTK 4. TermiX does not use a browser or WebView.

Website, screenshots, and install commands: https://aelharrak.github.io/termix/

## Native prototype

The Rust app opens a GTK window with native terminal tabs and side-by-side or stacked split panes. Each pane has its own VTE terminal and shell. Split and close controls follow the focused pane; closing a pane collapses its split container. The status bar shows the active directory and asynchronously refreshed Git branch, modified and untracked file counts, conflict count, and upstream ahead/behind counts; it colors the branch green when clean, yellow when changed, and red on conflicts. Bash, Zsh, and Fish panes show cached Git state and project tool markers, and each shell uses history scoped to Git repositories. TermiX loads each user's normal shell configuration and does not edit personal startup files. Git and developer context refresh in background workers and are read from private per-session caches. Theme, font, ligatures, background transparency, rounded corners, and scrollback are configurable in `$XDG_CONFIG_HOME/termix/config.ini` (normally `~/.config/termix/config.ini`). No Starship dependency is required.

## Keyboard shortcuts and search

- `Ctrl+Shift+P`: command palette — search and run any action, switch themes, or open a profile.
- `Ctrl+Shift+T`: new tab
- `Ctrl+Shift+Z`: reopen the last closed tab (up to 10), with its split layout and directories. `Ctrl+Alt+Z` reopens the last closed pane, split the same way, in its directory.
- `Ctrl+Shift+N`: new window (also in the launcher's right-click menu).
- `Ctrl+Shift+E`: split side by side
- `Ctrl+Shift+D`: split top and bottom
- `Ctrl+Shift+F`: search the active terminal; supports regular expressions, case matching, previous/next results, and up to 100 saved recent searches. The panel shows which match is selected and how many the scrollback holds ("3 / 12"), updated while you type. Like VTE, which it uses, Previous and Next move from line to line: a second match on the same line is counted but not visited. Without Match case, a query in lower case ignores case and one with a capital letter matches it exactly (smart case).
- `Ctrl+Shift+W`: close the active tab; closing the last tab closes the window.
- `Ctrl+Page Up` / `Ctrl+Page Down`: switch to the previous/next tab.
- `Ctrl+Shift+Page Up` / `Ctrl+Shift+Page Down`: move the active tab left/right. Tabs can also be dragged onto another tab, and middle-click closes a tab.
- `Alt+←` / `Alt+→` / `Alt+↑` / `Alt+↓`: move to the nearest pane in that direction. With a single pane, or no pane that way, the key goes to the running program.
- `Ctrl+Shift+C` / `Ctrl+Shift+V`: copy the selection / paste from the clipboard. Pasting several lines, or text with control characters, first shows a preview and asks; escape sequences are removed from a confirmed paste.
- `Ctrl+Shift+H`: copy the selection as HTML, with its colors.
- `Ctrl+Shift+R` (or double-click a tab): rename the tab; an empty name restores the automatic title.
- `Ctrl+Shift+M`: move the tab to a new window; its shells, running programs, and scrollback come along. Dragging a tab onto a tab of another TermiX window moves it there.
- `Ctrl+Shift+O`: copy the output of the last command (Bash, Zsh, and Fish's default prompt).
- `Ctrl+Shift+Space`: quick select — the URLs, paths, and Git hashes on screen, newest first; Enter copies, Ctrl+Enter opens, Alt+Enter inserts at the prompt. Paths with spaces are picked up shell-escaped (`My\ Documents`), as `ls` prints them: copy and insert keep the escape, opening uses the real path.
- `Ctrl+Shift+S`: open the scrollback in `$VISUAL`/`$EDITOR` (or `less`) in a new tab; the copy is deleted when the editor exits.
- `Alt+Shift+=`: give every pane of the tab the same size. `Alt+Shift+X`: swap the active pane with the other side of its split.
- `Ctrl+F6`: move the focus to the tab strip and header buttons, and back to the terminal.
- `Ctrl+?`: Keyboard Shortcuts, every action with the shortcut in use (including your `[keybindings]`), filterable.
- `Ctrl+Alt+R`: search the command history of every project and shell (Bash, Zsh, Fish); Enter types the command at the prompt, Ctrl+Enter copies it.
- `Ctrl+Shift+\`: tab overview, a card per tab with its last lines.
- `Ctrl+Shift+G`: search the recent lines of every tab; choosing one switches to it and highlights the line.
- `Ctrl+Shift+F11`: presentation mode — larger text, and no paths or Git details in the status bar, tab titles, or prompts (from the next prompt on).
- Drop files on a pane to type their shell-quoted paths; dropped text is pasted with the usual checks.
- In the command palette: Pin or Unpin Tab (a pinned tab moves left, loses its close button, and Close Tab leaves it alone), Tab Color, Record Session, and your favorite commands.
- `Alt+Shift+←` / `→` / `↑` / `↓`: move the nearest pane divider. Double-click a divider to share its space equally again.
- `Ctrl+Shift+↑` / `Ctrl+Shift+↓`: jump to the previous / next prompt in the scrollback (Bash and Zsh).
- `Ctrl+Shift+A`: select all.
- `Ctrl++` / `Ctrl+-` / `Ctrl+0`: zoom the active pane in / out / back to 100 %.
- `Ctrl+Shift+Enter`: zoom the active pane to fill its tab, and back.
- `Ctrl+Shift+B`: broadcast input — what you type in one pane goes to every pane of the tab. The tab is outlined in red and the status bar shows BROADCAST while it is on. Leaving a shell is not broadcast: `exit`, `logout`, or Ctrl+D on an empty line closes only the pane you typed it in, and the other panes get their line cleared. A password is never broadcast: while a pane waits for one (sudo, ssh — the program turned echo off), what you type there stays there, and other panes waiting for a password receive nothing.
- `Ctrl+,`: Preferences.

Every shortcut except tab navigation can be changed in a `[keybindings]` section of `config.ini`, using GTK accelerator names; a line replaces all default shortcuts of that action:

    [keybindings]
    new-tab = "<Control>t"
    split-right = "<Alt>e"

Actions: `new-tab`, `close-tab`, `reopen-tab`, `new-window`, `split-right`, `split-down`, `zoom-pane`, `broadcast`, `search`, `copy`, `paste`, `select-all`, `command-palette`, `preferences`, `zoom-in`, `zoom-out`, `zoom-reset`, `rename-tab`, `move-tab-to-window`, `copy-html`, `resize-left`, `resize-right`, `resize-up`, `resize-down`, `previous-prompt`, `next-prompt`, `copy-last-output`, `quick-select`, `open-scrollback`, `equalize-panes`, `swap-panes`, `save-layout`, `focus-header`, `search-history`, `record-session`, `pin-tab`, `tab-overview`, `search-all-tabs`, `presentation-mode`. The right-click menu and the command palette show the shortcuts in use. Shortcuts and profiles can also be edited in Preferences: click a shortcut and press the new keys (Backspace restores the default).

Background tabs show a dot when new output arrives (red when a program rings the bell). When a command that ran for at least 10 seconds finishes while its pane is not in view, TermiX sends a desktop notification.

`Ctrl+click` on `path:line` or `path:line:column` (compiler errors, `grep -n`) opens the file at that line: in the command set by `editor` (with `{file}`, `{line}`, `{column}`), otherwise in VS Code, VSCodium, Zed, or Sublime Text when installed, otherwise in the file's default application. Images in sixel format are displayed inline.

Profiles open a tab with a command, a directory, and a colored tab marker. Open them from the command palette:

    [profile.prod]
    command = "ssh prod.example.com"
    directory = "~"
    color = "#e5484d"

When the window closes, TermiX saves its tabs, split layout, and each pane's directory to `$XDG_STATE_HOME/termix/session` (normally `~/.local/state/termix/session`) and reopens them at the next launch, with equal panes unless Keep pane sizes is on (`keep_pane_sizes = true`). It is also saved every 30 seconds while it changes, and when the desktop ends TermiX (SIGTERM or SIGHUP at logout or shutdown), so a crash loses at most half a minute. Closing every tab starts the next launch fresh. Turn this off with Restore session in Preferences (`restore_session = false`). Restore terminal contents (`restore_contents = true`, off by default) also shows each pane's last 200 lines, dimmed, above its new prompt; they are stored in `session-contents` next to the session, readable only by you, and never for sensitive tabs. Restoring again keeps the older lines but not a second marker.

New tabs and splits open in the active pane's directory: the Bash and Zsh integrations report each `cd` to TermiX (OSC 7). When a shell exits (`exit`, `Ctrl+D`), its pane closes, or its tab when it was the only pane.

URLs (`http`, `https`, `ftp`, `file`) show a pointer cursor; `Ctrl+click` opens them, and also opens hyperlinks that programs declare with OSC 8. Only those schemes and `mailto:` are opened.

Right-click a pane for a menu with copy, paste, select all, search, split, close pane, zoom, and new tab; Copy is disabled while nothing is selected. When a program such as vim or htop captures the mouse, it receives the right-click instead; hold Shift to open the menu anyway.

After a command fails, the prompt shows its exit status in red (`✗ 1`), and a command that took two seconds or more shows its duration (`took 12s`), in Bash, Zsh, and Fish's default prompt. The shell also writes each command's status to a private file (`TERMIX_STATUS_FILE`): a tab whose last command failed has a red title, and a tab with a running program shows a spinner. Closing a pane, tab, or window while a program still runs in it asks first (`confirm_close = false` turns this off). While `ssh` runs, the tab is titled `ssh HOST` and underlined in a color chosen from the host name.

Favorite commands: a `[commands]` section in config.ini (`Tests = "cargo test"`) adds `Run: Tests` to the palette, which runs it in the active pane. A `.termix/commands` file in a project (same format) adds `Type (project): …` entries, which type the command at the prompt **without running it**, since a cloned repository could ship any command.

`alert_pattern` (a regular expression, also in Preferences) watches panes that are out of view: the first matching line marks the tab in red and sends a notification. Desktop notifications for long commands now say whether they failed and with which code.

The session also keeps each tab's name, pin, and color. On first launch, a welcome window offers a theme, a font size, and the desktop light/dark style. The bell flashes the pane's outline (`visual_bell`). If TermiX crashes, the report goes to `~/.local/state/termix/crash.log` and the next start says so; About TermiX (palette) shows the versions to include in a bug report. `config.ini` starts with `config_version`, so later versions can migrate it.

Record Session opens a tab that runs your shell under util-linux `script`; when that shell exits, the recording becomes an asciicast file in `~/Videos/TermiX/` (`asciinema play FILE`).

Pasting text that looks like a credential (GitHub, GitLab, Slack, AWS, Google, Anthropic or other API keys, JSON Web Tokens, private keys) asks first and shows it shortened. A profile with `sensitive = true` (for example production) gets a red frame, and pasting or turning on broadcast in it always asks.

The palette accepts approximate searches (`sprt` finds Split Right), lists recently run entries first, and offers `Go to: …` for the directories you use most (ranked by frequency and recency, kept privately in `~/.local/state/termix/directories`; delete the file to forget them). Clicking a TermiX notification brings its pane into view. Preferences can export the whole config.ini and import one. Ctrl+click on a `file://` link to a program (an executable, `.desktop`, `.AppImage`, …) asks before opening it. With Match system style, GNOME's high-contrast setting switches TermiX to the High Contrast theme.

The palette lists the hosts of `~/.ssh/config` and the files it `Include`s as `SSH: HOST` (patterns like `*.internal` are skipped); each opens a new tab running `ssh HOST`. Hosts matching Sensitive SSH hosts (`sensitive_hosts = "prod-*, *.bank"`) open as sensitive tabs: red outline, no broadcast, contents never saved. A favorite command may hold fields, as in `Deploy = "deploy {env} --tag {tag}"`: the palette asks for each one before typing the command. Lock or Unlock Pane (palette, right-click menu, or a shortcut of your choice) makes a pane ignore typing, pastes, and broadcast input while its output keeps flowing; a dashed outline shows it. When a program rings the bell while TermiX is in the background, a desktop notification says so. Sixel images (`img2sixel`, `chafa -f sixel`) show when your VTE was built with them; About TermiX lists VTE's features (`+SIXEL`). Save Layout (command palette) stores the current tab's splits and directories under `~/.config/termix/layouts/`; each saved layout appears in the palette as `Layout: NAME` and opens as a new tab. OSC 8 hyperlinks show their real address on hover.

Bash and Zsh `Ctrl+R` search command history stored per Git project. Fish retains its native history search, backed by a project-specific history session, and its native autosuggestions. Tab completion remains shell-native; Git, Docker, Kubernetes, and AWS completion depend on the selected shell's installed completion definitions. Bash starts like a normal interactive shell (`/etc/bash.bashrc`, then `~/.bashrc`) and then loads the installed `bash-completion` package when no startup file did, so `git <Tab>` works even when `~/.bashrc` does not enable completion. Zsh loads an already-installed autosuggestions plugin when found; no plugin is installed as a dependency.

## Preferences

Open Preferences from the title bar to change the theme, font, scrollback, transparency, corner radius, ligatures, light/dark themes that follow the desktop style, cursor shape and blinking, copy on select, session restore, the 16 terminal colors of the Custom theme, which items the status bar shows (`status_bar`: directory, git, command — the last command's code and duration —, encoding, shell, size), the five colors of a custom palette (a warning appears when text contrast falls below 4.5:1; Import… reads base16 YAML schemes, iTerm2 `.itermcolors` files, and exported TermiX palettes; Export… writes one), keyboard shortcuts, and profiles. Preferences has a search field, and an Interface size slider scales the menus, tabs, and dialogs without changing the terminal font. Saving applies changes immediately to open terminal panes and writes `$XDG_CONFIG_HOME/termix/config.ini` (normally `~/.config/termix/config.ini`). The file can also be edited by hand: TermiX applies the changes to open windows as soon as the file is saved, and a banner lists the lines it ignored and why.

    [terminal]
    font = "JetBrains Mono 10"
    scrollback_lines = 10000
    theme = "catppuccin"
    ligatures = true
    transparency = 0.10
    border_radius = 10
    cursor_shape = "block"
    cursor_blink = true
    copy_on_select = false
    restore_session = true
    keep_pane_sizes = false
    sensitive_hosts = ""
    restore_contents = false
    confirm_close = true
    follow_system_style = false
    light_theme = "light"
    dark_theme = "catppuccin"
    editor = ""

    [theme.custom]
    background = "#131419"
    foreground = "#e8e9ed"
    accent = "#a9d77c"
    surface = "#191a20"
    border = "#292b33"

`theme` accepts `dark`, `light`, `dracula`, `nord`, `catppuccin`, `gruvbox`, `tokyo-night`, `high-contrast`, or `custom`. `cursor_shape` accepts `block`, `ibeam` (or `bar`), or `underline`. Custom colors must be `#RRGGBB`; transparency is limited to 0–0.45 and corner radius to 0–16 px. Scrollback must be from 100 to 1,000,000 lines. Install the selected font separately; Nerd Fonts work by selecting their installed family name. Ligatures require a font that supports OpenType `liga`/`calt`. GTK has no portable compositor API for background blur, so TermiX does not expose a blur toggle.

## Command line

    termix [-e COMMAND] [-w DIRECTORY] [-p PROFILE] [-l LAYOUT] [--tab] [--toggle] [--version]

`-e` runs a one-line command in the new tab's shell, `-w` starts it in a directory (relative paths are resolved against the caller's directory), `-p` opens a `[profile.NAME]`, and `-l` a saved layout. `--tab` opens in the last used window instead of a new one. `--toggle` shows or hides TermiX: bind `termix --toggle` to a keyboard shortcut in GNOME Settings → Keyboard → Custom Shortcuts for a drop-down terminal.

Scripts can also drive a running TermiX over D-Bus (new tabs, commands in new tabs, layouts, window actions such as `split-right`): see docs/dbus.md. With nautilus-python installed, `packaging/nautilus/termix-nautilus.py` adds "Open in TermiX" to the Files context menu (the Debian package installs it). When TermiX is already running, the new window opens in that instance. `man termix` describes the options once the Debian package is installed.

## Language and accessibility

The interface follows the system language; English, French, Spanish, and German are available. Translations live in `native/po/*.po` and are compiled by `native/build.rs` at build time, without gettext tools; the Spanish and German files are generated from the table in `scripts/translations/es_de.py`. To add a language, copy `fr.po` to `<code>.po` and translate the `msgstr` lines. `TERMIX_TEXT_DIRECTION=rtl` lays the interface out right to left to check it for Arabic or Hebrew.

Icon buttons, the tab close buttons, search fields, and terminals have names for screen readers. Every action is reachable from the keyboard through the command palette (`Ctrl+Shift+P`), and buttons show a focus ring when reached with the keyboard. The High Contrast theme uses black, white, and yellow.

## Developer environment and performance

Bash, Zsh, and Fish detect the listed project tools and Git state asynchronously, displaying the latest cached result while refresh runs. Fish uses its native right prompt and preserves a user's existing right prompt when configured.

GTK 4/GSK selects a supported renderer and can use OpenGL or Vulkan when those backends are available; Cairo remains a fallback. TermiX does not force a renderer. For diagnosis, GTK supports `GSK_RENDERER=opengl` or `GSK_RENDERER=vulkan`, subject to the installed GTK build and graphics driver. The startup target of under 50 ms and idle memory target of under 100 MB are design goals. A release build measured on the GTK Broadway backend (five runs, one tab) used 53–57 MB resident after one second idle and mapped its window in 99–196 ms; Broadway adds its own latency, so measure on your desktop with `bash scripts/bench-performance.sh`; it runs a separate instance with throwaway settings and also reports output throughput (a 20 MB `cat`; 36–40 MiB/s on Broadway) and memory with 10 tabs (57 MB on Broadway, against 52 MB with one). CI enforces generous memory and throughput limits on Broadway (`TERMIX_BENCH_ENFORCE`); startup time is only reported there. With `TERMIX_STARTUP_METRICS=1`, TermiX prints the time of each startup phase: on Broadway, its own code takes about 10 ms of the 80 ms before the window shows. The status bar queries Git only while the window is active.

## Toolchain

- Rust stable, pinned by rust-toolchain.toml (1.100.0 on the build host)
- gtk4 Rust bindings 0.11.5
- vte4 Rust bindings 0.10.0
- GTK 4 and VTE GTK 4 system libraries

Ubuntu 26.04 provides VTE's GTK 4 development package.

## Requirements

Install the native development libraries:

    sudo apt update
    sudo apt install --yes build-essential pkg-config libgtk-4-dev libvte-2.91-gtk4-dev

Install Rust using rustup if it is not already available.

## Development

    ./scripts/dev.sh

Or run directly:

    cargo run --manifest-path native/Cargo.toml

TermiX runs as a single instance: while a TermiX window is open, launching it again opens a window of the running instance. Close every TermiX window before running a new build.

## Tests

    cargo test --manifest-path native/Cargo.toml
    ./scripts/test-shell.sh

The Rust tests cover configuration parsing and warnings, Git status parsing, `/proc` parsing, the session format, shortcuts, the command line, paste checks, and the embedded translation. The shell script checks syntax, OSC 7 encoding, tool detection, and Bash completion for each installed shell (Bash, Zsh, Fish), without starting the app. Every parser also gets thousands of random inputs (`native/src/fuzz.rs`), with round-trip checks for config.ini and the session file. `./scripts/test-ui.sh` starts TermiX on a private Broadway display and checks the window, `-w`/`-e`, the shell integration, and closing; under a session bus (`dbus-run-session`) it also runs window actions (splits, tabs, close, equalize, swap) and counts the panes. `python3 scripts/update-pot.py --check` fails when the code uses text missing from `native/po/fr.po`, and keeps `native/po/termix.pot` current. The UI test also checks that every icon button has a description (`TERMIX_CHECK_A11Y`) and that a crash leaves a report (`TERMIX_TEST_CRASH`); `./scripts/test-leaks.sh` opens and closes 80 terminals through the window actions and fails if memory grows (on Broadway: +0.4 MB after the rounds). `./scripts/test-atspi.sh` inspects TermiX through AT-SPI as a screen reader does (named buttons and terminals, and the New tab button's accessible action opens a tab); it needs Xvfb, which CI installs. CI runs the Rust tests on Fedora and Arch too, and a weekly job runs cargo-mutants. docs/testing.md is the checklist for testing by hand on a desktop. A CI job audits dependencies with cargo-deny (`native/deny.toml`) and another reports line coverage; releases ship a CycloneDX SBOM, checksums, and signed build provenance. `.github/workflows/ci.yml` runs all of these, the benchmark, `rustfmt`, `clippy`, and validation of the AppStream file, desktop file, and man page.

To test a build while your own TermiX stays open, set `TERMIX_APPLICATION_ID` (for example `dev.termix.terminal.Dev`): the test instance and yours never exchange windows. `scripts/screenshot.sh` regenerates `docs/screenshots/termix.png` (`TERMIX_SCREENSHOT=file.png` renders the first window to a PNG and quits).

## Release build

    ./scripts/build-linux.sh

Or run directly:

    cargo build --release --manifest-path native/Cargo.toml

The binary is written to `native/target/release/termix`.

## Debian package

Download `termix_1.0.0_amd64.deb` from the [latest release](https://github.com/aelharrak/termix/releases/latest) (with `SHA256SUMS` and a CycloneDX SBOM), then install it:

```bash
sudo apt install ./termix_1.0.0_amd64.deb
termix
```

Once the APT repository is published (see Other packages), `apt upgrade` can keep TermiX up to date:

```bash
sudo install -d /etc/apt/keyrings
curl -fsSL https://aelharrak.github.io/termix/apt/termix-archive-keyring.asc | sudo tee /etc/apt/keyrings/termix.asc > /dev/null
echo "deb [signed-by=/etc/apt/keyrings/termix.asc] https://aelharrak.github.io/termix/apt stable main" | sudo tee /etc/apt/sources.list.d/termix.list
sudo apt update && sudo apt install termix
termix
```

Or build an Ubuntu 26.04 `.deb` with:

    ./scripts/build-deb.sh

The package is written to `native/target/debian/termix_<version>_<architecture>.deb`. Install it with `sudo apt install ./native/target/debian/termix_*.deb`. The package includes the AppStream metadata, the man page, and the license. It depends on the system GTK 4 and VTE GTK 4 runtime libraries; it does not bundle them.

## Other packages

- Flatpak (experimental): `packaging/flatpak/dev.termix.terminal.yml`. Shells, Git, and the editor run on the host through `flatpak-spawn`; inside the sandbox TermiX cannot see the host's processes, so tab titles show directories and close confirmation and finished-command notifications are off.
- Arch Linux: `packaging/aur/PKGBUILD` builds the `v1.0.0` release tarball: `cd packaging/aur && makepkg -si`. It is not on the AUR yet. Fedora and openSUSE: `packaging/rpm/termix.spec`; no `.rpm` is published yet, so build from source (see Requirements; on Fedora: `sudo dnf install git gcc cargo rust gtk4-devel vte291-gtk4-devel`).
- Ubuntu PPA and Debian: `debian/` (offline build from crates vendored by `scripts/vendor.sh`).
- A signed APT repository on GitHub Pages, built by `.github/workflows/pages.yml` from the releases once the `APT_SIGNING_KEY` secret exists.
- docs/publishing.md lists the steps for GitHub, Flathub, the PPA, AUR, COPR, and Weblate; ROADMAP.md lists what comes next; `docs/site/` is the project site (features, screenshots, themes, shortcuts, install), published by `.github/workflows/pages.yml` when GitHub Pages uses "GitHub Actions" as its source; `scripts/make-demo.sh` re-records the demo.
- Pushing a `v*` tag runs `.github/workflows/release.yml`, which builds the `.deb` and publishes a GitHub release with that version's CHANGELOG section.

Changes are listed in CHANGELOG.md. CONTRIBUTING.md explains the checks, translations, and releases.

## Architecture

See docs/architecture.md and docs/adr/. The application is built entirely with Rust and native GTK/VTE libraries.

## License

MIT. See LICENSE.
