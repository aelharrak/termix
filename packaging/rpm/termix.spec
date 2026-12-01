# Fedora / openSUSE package. Set the URL to the published repository, then:
#   spectool -g -R packaging/rpm/termix.spec && rpmbuild -ba packaging/rpm/termix.spec
Name:           termix
Version:        1.0.0
Release:        1%{?dist}
Summary:        A lightweight, customizable native desktop terminal
License:        MIT
URL:            https://github.com/aelharrak/termix
Source0:        %{url}/archive/refs/tags/v%{version}.tar.gz#/%{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  pkgconfig(gtk4) >= 4.14
BuildRequires:  pkgconfig(vte-2.91-gtk4) >= 0.76
BuildRequires:  desktop-file-utils
BuildRequires:  libappstream-glib
Requires:       gtk4 >= 4.14
Requires:       vte291-gtk4 >= 0.76
Recommends:     git
Recommends:     bash-completion

%description
TermiX is a GTK 4 terminal built on VTE, with tabs, split panes, a command
palette, Git-aware prompts for Bash, Zsh, and Fish, session restore, and
confirmation before risky pastes.

%prep
%autosetup -n %{name}-%{version}

%build
cd native
cargo build --release --locked

%check
cd native
cargo test --locked
desktop-file-validate ../packaging/dev.termix.terminal.desktop
appstream-util validate-relax --nonet ../packaging/dev.termix.terminal.metainfo.xml

%install
install -Dm755 native/target/release/termix %{buildroot}%{_bindir}/termix
install -Dm644 native/icons/128x128.png %{buildroot}%{_datadir}/icons/hicolor/128x128/apps/termix.png
install -Dm644 packaging/dev.termix.terminal.desktop %{buildroot}%{_datadir}/applications/dev.termix.terminal.desktop
install -Dm644 packaging/dev.termix.terminal.metainfo.xml %{buildroot}%{_metainfodir}/dev.termix.terminal.metainfo.xml
install -Dm644 packaging/termix.1 %{buildroot}%{_mandir}/man1/termix.1

%files
%license LICENSE
%doc README.md CHANGELOG.md
%{_bindir}/termix
%{_datadir}/icons/hicolor/128x128/apps/termix.png
%{_datadir}/applications/dev.termix.terminal.desktop
%{_metainfodir}/dev.termix.terminal.metainfo.xml
%{_mandir}/man1/termix.1*

%changelog
* Thu Nov 26 2026 Amine El Harrak <amine.elharrak@gmail.com> - 1.0.0-1
- SSH hosts in the palette with sensitive hosts, pane locking, favorite
  commands with fields, keep pane sizes and content restore, search match
  position and smart case, quick select of escaped paths, Copy output
  notifications, and a Flatpak host helper.

* Tue Nov 17 2026 Amine El Harrak <amine.elharrak@gmail.com> - 0.1.0-1
- First package.
