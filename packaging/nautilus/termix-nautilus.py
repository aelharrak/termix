# "Open in TermiX" for the GNOME Files (Nautilus) context menu.
#
# Needs nautilus-python (Debian/Ubuntu: python3-nautilus; Fedora:
# nautilus-python). Install for the current user, then restart Files:
#
#   mkdir -p ~/.local/share/nautilus-python/extensions
#   cp packaging/nautilus/termix-nautilus.py ~/.local/share/nautilus-python/extensions/
#   nautilus -q
#
# Folders open in a new TermiX tab (or window, when none is open).

import subprocess
from gettext import gettext

from gi.repository import GObject, Nautilus


def _label():
    # Follow the desktop language for the two languages TermiX ships.
    import locale

    language = (locale.getlocale()[0] or "").split("_")[0]
    return "Ouvrir dans TermiX" if language == "fr" else gettext("Open in TermiX")


def _open(path):
    # A list of arguments, never a shell: folder names cannot inject commands.
    subprocess.Popen(["termix", "--tab", "-w", path], start_new_session=True)


class TermixMenuProvider(GObject.GObject, Nautilus.MenuProvider):
    def _item(self, name, folder):
        item = Nautilus.MenuItem(name=name, label=_label(), icon="utilities-terminal")
        item.connect("activate", lambda *_: _open(folder.get_location().get_path()))
        return item

    def get_file_items(self, files):
        # Only one local folder at a time.
        if len(files) != 1:
            return []
        folder = files[0]
        if not folder.is_directory() or folder.get_location().get_path() is None:
            return []
        return [self._item("TermixMenuProvider::OpenFolder", folder)]

    def get_background_items(self, folder):
        if folder.get_location().get_path() is None:
            return []
        return [self._item("TermixMenuProvider::OpenBackground", folder)]
