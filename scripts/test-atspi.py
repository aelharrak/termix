#!/usr/bin/env python3
"""Accessibility test through AT-SPI, as a screen reader sees TermiX.

Started by scripts/test-atspi.sh with a running TermiX (PID in argv[1],
runtime directory in argv[2]). Checks that the window's buttons have names
and that activating "New tab" through its accessible action opens a tab.
"""

import pathlib
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi  # noqa: E402

PID = int(sys.argv[1])
RUNTIME = pathlib.Path(sys.argv[2])
failures = 0


def check(ok, message):
    global failures
    print(("ok    " if ok else "FAIL  ") + message)
    failures += 0 if ok else 1


def panes():
    return len(list((RUNTIME / "termix").glob(f"status-{PID}-*")))


def find_app():
    desktop = Atspi.get_desktop(0)
    for _ in range(40):
        for index in range(desktop.get_child_count()):
            app = desktop.get_child_at_index(index)
            if app is not None and app.get_process_id() == PID:
                return app
        time.sleep(0.25)
    return None


def walk(node, depth=0):
    if node is None or depth > 40:
        return
    yield node
    for index in range(node.get_child_count()):
        yield from walk(node.get_child_at_index(index), depth + 1)


app = find_app()
check(app is not None, "TermiX appears in the accessibility tree")
if app is None:
    sys.exit(1)

buttons = [node for node in walk(app) if node.get_role() == Atspi.Role.BUTTON]
check(len(buttons) >= 5, f"buttons are exposed ({len(buttons)})")
unnamed = [button for button in buttons if not (button.get_name() or "").strip()]
check(not unnamed, f"every button has a name ({len(unnamed)} without)")

new_tab = next((b for b in buttons if (b.get_name() or "").startswith("New tab")), None)
check(new_tab is not None, 'a "New tab" button is reachable')
if new_tab is not None:
    before = panes()
    action = new_tab.get_action_iface()
    performed = action is not None and action.do_action(0)
    time.sleep(1.5)
    check(bool(performed) and panes() == before + 1, f"its accessible action opens a tab ({before} → {panes()})")

terminals = [node for node in walk(app) if node.get_role() == Atspi.Role.TERMINAL]
check(bool(terminals) and all((t.get_name() or "") == "Terminal" for t in terminals),
      f'terminals are named "Terminal" ({len(terminals)})')

# A screen reader must be able to read what the pane shows.
if terminals:
    try:
        text = terminals[0].query_text()
        count = text.get_character_count()
        contents = text.get_text(0, count)
        check(bool(contents.strip()), f"the terminal's text is readable ({count} characters)")
    except Exception as error:  # noqa: BLE001
        check(False, f"the terminal's text is readable ({error})")

# Every tab has a close button, and the second tab closes through its
# accessible action.
close_buttons = [b for b in walk(app) if b.get_role() == Atspi.Role.BUTTON
                 and (b.get_name() or "").startswith("Close terminal tab")]
check(len(close_buttons) >= 2, f"each tab has a close button ({len(close_buttons)})")
if len(close_buttons) >= 2:
    before = panes()
    action = close_buttons[-1].get_action_iface()
    performed = action is not None and action.do_action(0)
    time.sleep(1.5)
    check(bool(performed) and panes() == before - 1,
          f"its accessible action closes the tab ({before} → {panes()})")

sys.exit(1 if failures else 0)
