#!/usr/bin/env python3
"""Writes native/po/es.po and native/po/de.po from native/po/termix.pot.

Translations live here as a table (msgid -> Spanish, German) so both files
stay complete and in template order. A msgid missing from the table stops
the script, listing what to add. Run after scripts/update-pot.py.
"""

import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
POT = ROOT / "native" / "po" / "termix.pot"

TIPS_EN = (
    "Ctrl+Shift+P opens the command palette: every action, theme, and profile.\n"
    "Ctrl+Shift+E and Ctrl+Shift+D split the pane; Alt+arrows move between panes.\n"
    "Ctrl+Shift+Space picks a URL or path on screen; Ctrl+Alt+R searches your history."
)

T = {
    "Preferences": ("Preferencias", "Einstellungen"),
    "Split side by side (Ctrl+Shift+E)": ("Dividir en paralelo (Ctrl+Mayús+E)", "Nebeneinander teilen (Strg+Umschalt+E)"),
    "Split top and bottom (Ctrl+Shift+D)": ("Dividir arriba y abajo (Ctrl+Mayús+D)", "Oben und unten teilen (Strg+Umschalt+D)"),
    "Search (Ctrl+Shift+F)": ("Buscar (Ctrl+Mayús+F)", "Suchen (Strg+Umschalt+F)"),
    "Close the focused pane": ("Cerrar el panel activo", "Aktiven Bereich schließen"),
    "New tab (Ctrl+Shift+T)": ("Pestaña nueva (Ctrl+Mayús+T)", "Neuer Tab (Strg+Umschalt+T)"),
    "Dismiss": ("Descartar", "Ausblenden"),
    "BROADCAST · ": ("DIFUSIÓN · ", "RUNDSENDEN · "),
    "ZOOMED · ": ("AMPLIADO · ", "VERGRÖSSERT · "),
    "No active terminal": ("Ningún terminal activo", "Kein aktives Terminal"),
    "Git…": ("Git…", "Git…"),
    "Unknown directory": ("Carpeta desconocida", "Unbekannter Ordner"),
    "Git status unavailable": ("Estado de Git no disponible", "Git-Status nicht verfügbar"),
    "Terminal": ("Terminal", "Terminal"),
    "Close terminal tab": ("Cerrar pestaña", "Tab schließen"),
    "New output": ("Salida nueva", "Neue Ausgabe"),
    "Tab name (empty: automatic)": ("Nombre de la pestaña (vacío: automático)", "Tabname (leer: automatisch)"),
    "Profile: {}": ("Perfil: {}", "Profil: {}"),
    "Could not start shell": ("No se pudo iniciar el shell", "Shell konnte nicht gestartet werden"),
    "New Tab": ("Pestaña nueva", "Neuer Tab"),
    "New Window": ("Ventana nueva", "Neues Fenster"),
    "Rename Tab": ("Renombrar pestaña", "Tab umbenennen"),
    "Rename Tab…": ("Renombrar pestaña…", "Tab umbenennen…"),
    "Move Tab to New Window": ("Mover pestaña a una ventana nueva", "Tab in neues Fenster verschieben"),
    "Close Tab": ("Cerrar pestaña", "Tab schließen"),
    "Reopen Closed Tab": ("Reabrir pestaña cerrada", "Geschlossenen Tab wieder öffnen"),
    "Reopen Closed Pane": ("Reabrir panel cerrado", "Geschlossenen Bereich wieder öffnen"),
    "Split Right": ("Dividir a la derecha", "Rechts teilen"),
    "Split Down": ("Dividir hacia abajo", "Unten teilen"),
    "Close Pane": ("Cerrar panel", "Bereich schließen"),
    "Zoom Pane": ("Ampliar panel", "Bereich vergrößern"),
    "Equalize Panes": ("Igualar paneles", "Bereiche angleichen"),
    "Swap Panes": ("Intercambiar paneles", "Bereiche tauschen"),
    "Save Layout…": ("Guardar disposición…", "Anordnung speichern…"),
    "Layout name": ("Nombre de la disposición", "Name der Anordnung"),
    "Layout: {}": ("Disposición: {}", "Anordnung: {}"),
    "Go to: {}": ("Ir a: {}", "Gehe zu: {}"),
    "Run: ": ("Ejecutar: ", "Ausführen: "),
    "Type (project): ": ("Escribir (proyecto): ", "Eingeben (Projekt): "),
    "{} failed (code {})": ("{} falló (código {})", "{} fehlgeschlagen (Code {})"),
    "Move Divider Left": ("Mover separador a la izquierda", "Trenner nach links"),
    "Move Divider Right": ("Mover separador a la derecha", "Trenner nach rechts"),
    "Move Divider Up": ("Mover separador hacia arriba", "Trenner nach oben"),
    "Move Divider Down": ("Mover separador hacia abajo", "Trenner nach unten"),
    "Broadcast Input to Tab": ("Difundir la entrada en la pestaña", "Eingabe an alle Bereiche senden"),
    "Previous Prompt": ("Indicador anterior", "Vorherige Eingabeaufforderung"),
    "Next Prompt": ("Indicador siguiente", "Nächste Eingabeaufforderung"),
    "Search": ("Buscar", "Suchen"),
    "Search…": ("Buscar…", "Suchen…"),
    "Copy": ("Copiar", "Kopieren"),
    "Copy as HTML": ("Copiar como HTML", "Als HTML kopieren"),
    "Copy Last Output": ("Copiar la última salida", "Letzte Ausgabe kopieren"),
    "Copy output": ("Copiar la salida", "Ausgabe kopieren"),
    "Command running": ("Comando en ejecución", "Befehl läuft"),
    "Quick Select": ("Selección rápida", "Schnellauswahl"),
    "Quick Select…": ("Selección rápida…", "Schnellauswahl…"),
    "Quick select": ("Selección rápida", "Schnellauswahl"),
    "Search Command History": ("Buscar en el historial de comandos", "Befehlsverlauf durchsuchen"),
    "Command history": ("Historial de comandos", "Befehlsverlauf"),
    "Record Session": ("Grabar sesión", "Sitzung aufzeichnen"),
    "Pin or Unpin Tab": ("Fijar o soltar pestaña", "Tab anheften oder lösen"),
    "Tab pinned": ("Pestaña fijada", "Tab angeheftet"),
    "Tab unpinned": ("Pestaña soltada", "Tab gelöst"),
    "Unpin the tab to close it": ("Suelte la pestaña para cerrarla", "Lösen Sie den Tab, um ihn zu schließen"),
    "Tab Overview": ("Vista general de pestañas", "Tab-Übersicht"),
    "Tab Color: {}": ("Color de la pestaña: {}", "Tabfarbe: {}"),
    "Red": ("Rojo", "Rot"),
    "Orange": ("Naranja", "Orange"),
    "Yellow": ("Amarillo", "Gelb"),
    "Green": ("Verde", "Grün"),
    "Teal": ("Verde azulado", "Blaugrün"),
    "Blue": ("Azul", "Blau"),
    "Purple": ("Morado", "Lila"),
    "Pink": ("Rosa", "Rosa"),
    "⏺ Recording": ("⏺ Grabando", "⏺ Aufnahme"),
    "Recording saved: {}": ("Grabación guardada: {}", "Aufnahme gespeichert: {}"),
    "Recording needs the script program (util-linux).": ("La grabación necesita el programa script (util-linux).", "Die Aufnahme benötigt das Programm script (util-linux)."),
    "Search every history · Enter types · Ctrl+Enter copies": ("Todos los historiales · Intro escribe · Ctrl+Intro copia", "Alle Verläufe · Eingabe tippt · Strg+Eingabe kopiert"),
    "Open Scrollback in Editor": ("Abrir el historial en el editor", "Verlauf im Editor öffnen"),
    "Enter copies · Ctrl+Enter opens · Alt+Enter inserts": ("Intro copia · Ctrl+Intro abre · Alt+Intro inserta", "Eingabe kopiert · Strg+Eingabe öffnet · Alt+Eingabe fügt ein"),
    "URL": ("URL", "URL"),
    "Path": ("Ruta", "Pfad"),
    "Hash": ("Hash", "Hash"),
    "Paste": ("Pegar", "Einfügen"),
    "Select All": ("Seleccionar todo", "Alles auswählen"),
    "Zoom In": ("Ampliar", "Vergrößern"),
    "Zoom Out": ("Reducir", "Verkleinern"),
    "Reset Zoom": ("Restablecer zoom", "Zoom zurücksetzen"),
    "Command Palette…": ("Paleta de comandos…", "Befehlspalette…"),
    "Command palette": ("Paleta de comandos", "Befehlspalette"),
    "Type a command or a theme": ("Escriba un comando o un tema", "Befehl oder Thema eingeben"),
    "Theme: {}": ("Tema: {}", "Thema: {}"),
    "Dark": ("Oscuro", "Dunkel"),
    "Light": ("Claro", "Hell"),
    "High Contrast": ("Alto contraste", "Hoher Kontrast"),
    "Custom": ("Personalizado", "Benutzerdefiniert"),
    "Block": ("Bloque", "Block"),
    "Bar": ("Barra", "Balken"),
    "Underline": ("Subrayado", "Unterstrich"),
    "Search the terminal": ("Buscar en el terminal", "Im Terminal suchen"),
    "Find text or a regular expression": ("Texto o expresión regular", "Text oder regulärer Ausdruck"),
    "Previous match": ("Resultado anterior", "Vorheriger Treffer"),
    "Next match": ("Resultado siguiente", "Nächster Treffer"),
    "Close search": ("Cerrar búsqueda", "Suche schließen"),
    "Recent searches": ("Búsquedas recientes", "Letzte Suchen"),
    "RECENT SEARCHES": ("BÚSQUEDAS RECIENTES", "LETZTE SUCHEN"),
    "No recent searches": ("Sin búsquedas recientes", "Keine letzten Suchen"),
    ".* Regex": (".* Regex", ".* Regex"),
    "Aa Match case": ("Aa Mayúsculas", "Aa Groß/klein"),
    "Enter text to search.": ("Escriba el texto que buscar.", "Suchtext eingeben."),
    "No match found.": ("Sin resultados.", "Kein Treffer."),
    "Invalid search pattern": ("Patrón de búsqueda no válido", "Ungültiges Suchmuster"),
    "Cancel": ("Cancelar", "Abbrechen"),
    "Save": ("Guardar", "Speichern"),
    "Theme": ("Tema", "Thema"),
    "Custom palette": ("Paleta personalizada", "Eigene Palette"),
    "Background": ("Fondo", "Hintergrund"),
    "Foreground": ("Texto", "Vordergrund"),
    "Accent": ("Acento", "Akzent"),
    "Surface": ("Superficie", "Fläche"),
    "Border": ("Borde", "Rand"),
    "Appearance": ("Apariencia", "Darstellung"),
    "Font family": ("Tipo de letra", "Schriftart"),
    "Used for terminal content": ("Para el contenido del terminal", "Für den Terminalinhalt"),
    "Scrollback lines": ("Líneas de historial", "Verlaufszeilen"),
    "100 – 1,000,000": ("100 – 1.000.000", "100 – 1.000.000"),
    "Background transparency": ("Transparencia del fondo", "Hintergrundtransparenz"),
    "Corner radius": ("Radio de las esquinas", "Eckenradius"),
    "Font ligatures": ("Ligaduras", "Ligaturen"),
    "Render => != -> as glyphs": ("Mostrar => != -> como glifos", "=> != -> als Glyphen darstellen"),
    "Match system style": ("Seguir el estilo del sistema", "Systemstil folgen"),
    "Switch themes with the desktop's light/dark mode": ("Cambiar de tema con el modo claro/oscuro del escritorio", "Thema mit dem hellen/dunklen Modus des Desktops wechseln"),
    "Light theme": ("Tema claro", "Helles Thema"),
    "Dark theme": ("Tema oscuro", "Dunkles Thema"),
    "Behavior": ("Comportamiento", "Verhalten"),
    "Cursor shape": ("Forma del cursor", "Cursorform"),
    "Blinking cursor": ("Cursor parpadeante", "Blinkender Cursor"),
    "Copy on select": ("Copiar al seleccionar", "Beim Auswählen kopieren"),
    "Selected text goes to the clipboard": ("El texto seleccionado va al portapapeles", "Ausgewählter Text kommt in die Zwischenablage"),
    "Restore session": ("Restaurar la sesión", "Sitzung wiederherstellen"),
    "Reopen tabs, splits, and directories at launch": ("Reabrir pestañas, divisiones y carpetas al iniciar", "Tabs, Teilungen und Ordner beim Start wieder öffnen"),
    "Choose a valid font family and size.": ("Elija un tipo de letra y un tamaño válidos.", "Wählen Sie eine gültige Schriftart und -größe."),
    "Theme colors must use the #RRGGBB format.": ("Los colores del tema deben usar el formato #RRGGBB.", "Themenfarben müssen das Format #RRGGBB haben."),
    "Could not save preferences": ("No se pudieron guardar las preferencias", "Einstellungen konnten nicht gespeichert werden"),
    "Close this pane?": ("¿Cerrar este panel?", "Diesen Bereich schließen?"),
    "Close this tab?": ("¿Cerrar esta pestaña?", "Diesen Tab schließen?"),
    "Close this window?": ("¿Cerrar esta ventana?", "Dieses Fenster schließen?"),
    "Still running: {}": ("Aún en ejecución: {}", "Läuft noch: {}"),
    "Close": ("Cerrar", "Schließen"),
    "Confirm before closing": ("Confirmar antes de cerrar", "Vor dem Schließen nachfragen"),
    "When a program still runs in the pane, tab, or window": ("Cuando un programa sigue en el panel, la pestaña o la ventana", "Wenn im Bereich, Tab oder Fenster noch ein Programm läuft"),
    "Command Palette": ("Paleta de comandos", "Befehlspalette"),
    "Keyboard shortcuts": ("Atajos de teclado", "Tastenkürzel"),
    "Show all shortcuts": ("Mostrar todos los atajos", "Alle Tastenkürzel anzeigen"),
    "None": ("Ninguno", "Keines"),
    "Press keys…": ("Pulse las teclas…", "Tasten drücken…"),
    "Click, then press the new shortcut (Backspace: default, Escape: cancel)": ("Haga clic y pulse el atajo nuevo (Retroceso: predeterminado, Esc: cancelar)", "Klicken, dann das neue Kürzel drücken (Rücktaste: Standard, Esc: Abbrechen)"),
    "Profiles": ("Perfiles", "Profile"),
    "Name": ("Nombre", "Name"),
    "Command": ("Comando", "Befehl"),
    "Directory": ("Carpeta", "Ordner"),
    "#RRGGBB": ("#RRGGBB", "#RRGGBB"),
    "Remove profile": ("Quitar perfil", "Profil entfernen"),
    "Add Profile": ("Añadir perfil", "Profil hinzufügen"),
    "Profile names use letters, digits, '-' and '_'.": ("Los nombres de perfil usan letras, cifras, «-» y «_».", "Profilnamen bestehen aus Buchstaben, Ziffern, „-“ und „_“."),
    "Two profiles have the same name: {}": ("Dos perfiles tienen el mismo nombre: {}", "Zwei Profile haben denselben Namen: {}"),
    "Profile commands and directories must be one short line.": ("Los comandos y carpetas de perfil deben ocupar una línea corta.", "Profilbefehle und -ordner müssen eine kurze Zeile sein."),
    "Import…": ("Importar…", "Importieren…"),
    "Export…": ("Exportar…", "Exportieren…"),
    "base16 YAML, iTerm2 .itermcolors, or TermiX palette": ("YAML base16, .itermcolors de iTerm2 o paleta de TermiX", "base16-YAML, iTerm2-.itermcolors oder TermiX-Palette"),
    "No palette found in this file.": ("No hay ninguna paleta en este archivo.", "In dieser Datei wurde keine Palette gefunden."),
    "Could not export the palette": ("No se pudo exportar la paleta", "Palette konnte nicht exportiert werden"),
    "Output copied": ("Salida copiada", "Ausgabe kopiert"),
    "No output to copy": ("No hay salida que copiar", "Keine Ausgabe zum Kopieren"),
    "Copied": ("Copiado", "Kopiert"),
    "Layout saved": ("Disposición guardada", "Anordnung gespeichert"),
    "Focus Tabs and Header": ("Ir a las pestañas y la cabecera", "Zu Tabs und Kopfleiste wechseln"),
    "Sensitive": ("Sensible", "Sensibel"),
    "Red frame; confirm before pasting or broadcasting into the tab": ("Marco rojo; confirmar antes de pegar o difundir en la pestaña", "Roter Rahmen; vor Einfügen oder Rundsenden nachfragen"),
    "This tab uses a sensitive profile.": ("Esta pestaña usa un perfil sensible.", "Dieser Tab nutzt ein sensibles Profil."),
    "Broadcast input in a sensitive tab?": ("¿Difundir la entrada en una pestaña sensible?", "Eingabe in einem sensiblen Tab rundsenden?"),
    "Everything you type will be sent to every pane of this tab.": ("Todo lo que escriba se enviará a cada panel de esta pestaña.", "Alles, was Sie tippen, geht an jeden Bereich dieses Tabs."),
    "Broadcast": ("Difundir", "Rundsenden"),
    "Show": ("Mostrar", "Anzeigen"),
    "Exit sent to this pane only": ("Exit enviado solo a este panel", "Exit nur an diesen Bereich gesendet"),
    "This looks like a secret. Pasted into a shell it can end up in its history, in recordings, or on a shared screen.": ("Parece un secreto. Pegado en un shell puede acabar en su historial, en grabaciones o en una pantalla compartida.", "Das sieht nach einem Geheimnis aus. In einer Shell kann es im Verlauf, in Aufnahmen oder auf einem geteilten Bildschirm landen."),
    "Alert: {}": ("Alerta: {}", "Warnung: {}"),
    "Alert pattern": ("Patrón de alerta", "Warnmuster"),
    "Regular expression; a match in a hidden pane marks its tab and notifies": ("Expresión regular; una coincidencia en un panel oculto marca su pestaña y avisa", "Regulärer Ausdruck; ein Treffer in einem verborgenen Bereich markiert seinen Tab und benachrichtigt"),
    "The alert pattern is not a valid regular expression.": ("El patrón de alerta no es una expresión regular válida.", "Das Warnmuster ist kein gültiger regulärer Ausdruck."),
    "Color {}": ("Color {}", "Farbe {}"),
    "Terminal colors": ("Colores del terminal", "Terminalfarben"),
    "Normal colors on the first row, bright on the second; used by the Custom theme.": ("Colores normales en la primera fila, brillantes en la segunda; los usa el tema Personalizado.", "Normale Farben in der ersten Reihe, helle in der zweiten; vom Thema Benutzerdefiniert verwendet."),
    "Low text contrast ({}:1); 4.5:1 or more is easier to read.": ("Contraste de texto bajo ({}:1); 4,5:1 o más se lee mejor.", "Geringer Textkontrast ({}:1); ab 4,5:1 liest es sich leichter."),
    "Status bar": ("Barra de estado", "Statusleiste"),
    "Git": ("Git", "Git"),
    "Last command": ("Último comando", "Letzter Befehl"),
    "Encoding": ("Codificación", "Kodierung"),
    "Shell": ("Shell", "Shell"),
    "Size": ("Tamaño", "Größe"),
    "About TermiX": ("Acerca de TermiX", "Über TermiX"),
    "A lightweight, customizable native desktop terminal": ("Un terminal de escritorio nativo, ligero y personalizable", "Ein leichtes, anpassbares natives Desktop-Terminal"),
    "TermiX closed unexpectedly last time. The report is in {}; please attach it to a bug report.": ("TermiX se cerró inesperadamente la última vez. El informe está en {}; adjúntelo a un informe de error.", "TermiX wurde zuletzt unerwartet beendet. Der Bericht liegt in {}; bitte einem Fehlerbericht beifügen."),
    "Visual bell": ("Campana visual", "Visuelle Glocke"),
    "Flash the pane instead of a sound": ("Hacer parpadear el panel en lugar de un sonido", "Bereich aufblitzen lassen statt eines Tons"),
    "Welcome to TermiX": ("Bienvenido a TermiX", "Willkommen bei TermiX"),
    "A few choices to start; everything can be changed later in Preferences (Ctrl+,).": ("Unas elecciones para empezar; todo se puede cambiar después en Preferencias (Ctrl+,).", "Ein paar Entscheidungen zum Start; alles lässt sich später in den Einstellungen ändern (Strg+,)."),
    "Font size": ("Tamaño de letra", "Schriftgröße"),
    "Good to know": ("Conviene saber", "Gut zu wissen"),
    TIPS_EN: (
        "Ctrl+Mayús+P abre la paleta de comandos: todas las acciones, temas y perfiles.\n"
        "Ctrl+Mayús+E y Ctrl+Mayús+D dividen el panel; Alt+flechas pasa de un panel a otro.\n"
        "Ctrl+Mayús+Espacio elige una URL o ruta en pantalla; Ctrl+Alt+R busca en su historial.",
        "Strg+Umschalt+P öffnet die Befehlspalette: alle Aktionen, Themen und Profile.\n"
        "Strg+Umschalt+E und Strg+Umschalt+D teilen den Bereich; Alt+Pfeile wechseln zwischen Bereichen.\n"
        "Strg+Umschalt+Leertaste wählt eine URL oder einen Pfad auf dem Bildschirm; Strg+Alt+R durchsucht den Verlauf.",
    ),
    "Start": ("Empezar", "Loslegen"),
    "Search preferences": ("Buscar en las preferencias", "Einstellungen durchsuchen"),
    "Presentation Mode": ("Modo presentación", "Präsentationsmodus"),
    "Presentation mode on": ("Modo presentación activado", "Präsentationsmodus an"),
    "Presentation mode off": ("Modo presentación desactivado", "Präsentationsmodus aus"),
    "Interface size": ("Tamaño de la interfaz", "Größe der Oberfläche"),
    "Search in All Tabs": ("Buscar en todas las pestañas", "In allen Tabs suchen"),
    "Search in all tabs": ("Búsqueda en todas las pestañas", "Suche in allen Tabs"),
    "Type to filter the lines of every tab": ("Escriba para filtrar las líneas de todas las pestañas", "Tippen, um die Zeilen aller Tabs zu filtern"),
    "Export Settings…": ("Exportar ajustes…", "Einstellungen exportieren…"),
    "Import Settings…": ("Importar ajustes…", "Einstellungen importieren…"),
    "Settings file": ("Archivo de ajustes", "Einstellungsdatei"),
    "Settings exported.": ("Ajustes exportados.", "Einstellungen exportiert."),
    "Could not export the settings": ("No se pudieron exportar los ajustes", "Einstellungen konnten nicht exportiert werden"),
    "Could not read this file.": ("No se pudo leer este archivo.", "Diese Datei konnte nicht gelesen werden."),
    "Open a program?": ("¿Abrir un programa?", "Ein Programm öffnen?"),
    "This link points to a file that may run on your computer.": ("Este enlace apunta a un archivo que puede ejecutarse en su equipo.", "Dieser Link zeigt auf eine Datei, die auf Ihrem Rechner ausgeführt werden kann."),
    "Open": ("Abrir", "Öffnen"),
    "The clipboard contains control characters, which can type hidden commands.": ("El portapapeles contiene caracteres de control, que pueden escribir comandos ocultos.", "Die Zwischenablage enthält Steuerzeichen, die versteckte Befehle eingeben können."),
    "Each line may run as a separate command.": ("Cada línea puede ejecutarse como un comando aparte.", "Jede Zeile kann als eigener Befehl ausgeführt werden."),
    "{} finished": ("{} terminó", "{} beendet"),
    "Run COMMAND in the new tab's shell": ("Ejecutar COMMAND en el shell de la pestaña nueva", "COMMAND in der Shell des neuen Tabs ausführen"),
    "Start the new tab in DIRECTORY": ("Abrir la pestaña nueva en DIRECTORY", "Den neuen Tab in DIRECTORY öffnen"),
    "Open the [profile.NAME] from config.ini": ("Abrir el [profile.NAME] de config.ini", "Das [profile.NAME] aus config.ini öffnen"),
    "Open a saved layout": ("Abrir una disposición guardada", "Eine gespeicherte Anordnung öffnen"),
    "Open in the last used window instead of a new one": ("Abrir en la última ventana usada en vez de una nueva", "Im zuletzt benutzten Fenster statt in einem neuen öffnen"),
    "Show or hide TermiX (bind it to a keyboard shortcut)": ("Mostrar u ocultar TermiX (asígnelo a un atajo de teclado)", "TermiX zeigen oder verbergen (an ein Tastenkürzel binden)"),
    "Print the version and exit": ("Mostrar la versión y salir", "Version ausgeben und beenden"),
    "Keyboard Shortcuts": ("Atajos de teclado", "Tastenkürzel"),
    "More than {} matches": ("Más de {} resultados", "Mehr als {} Treffer"),
    "Filter shortcuts": ("Filtrar atajos", "Tastenkürzel filtern"),
    "Previous or next tab": ("Pestaña anterior o siguiente", "Vorheriger oder nächster Tab"),
    "Move the tab left or right": ("Mover la pestaña a la izquierda o a la derecha", "Tab nach links oder rechts verschieben"),
    "Move between panes": ("Pasar de un panel a otro", "Zwischen Bereichen wechseln"),
    "Open a link or file:line": ("Abrir un enlace o archivo:línea", "Link oder Datei:Zeile öffnen"),
    "Keep pane sizes": ("Mantener el tamaño de los paneles", "Größe der Bereiche beibehalten"),
    "Restore terminal contents": ("Restaurar el contenido de los terminales", "Terminalinhalt wiederherstellen"),
    "Restored splits keep their divider instead of starting equal": ("Los paneles restaurados conservan su divisor en lugar de empezar iguales", "Wiederhergestellte Bereiche behalten ihren Teiler, statt gleich groß zu starten"),
    "SSH: {}": ("SSH: {}", "SSH: {}"),
    "The last 200 lines of each pane, saved privately on disk; never for sensitive tabs": ("Las últimas 200 líneas de cada panel, guardadas en privado en el disco; nunca para pestañas sensibles", "Die letzten 200 Zeilen jedes Bereichs, privat auf der Festplatte gespeichert; nie für sensible Tabs"),
    "When off, a search in lower case ignores case and one with a capital letter matches it exactly": ("Desactivado: una búsqueda en minúsculas ignora mayúsculas y una con mayúscula las respeta", "Aus: Eine Suche in Kleinbuchstaben ignoriert die Groß-/Kleinschreibung, eine mit Großbuchstaben beachtet sie"),
    "restored from the previous session": ("restaurado de la sesión anterior", "aus der vorherigen Sitzung wiederhergestellt"),
    "Bell": ("Campana", "Glocke"),
    "Lock or Unlock Pane": ("Bloquear o desbloquear el panel", "Bereich sperren oder entsperren"),
    "Pane locked: typing is ignored": ("Panel bloqueado: se ignora lo que se escribe", "Bereich gesperrt: Eingaben werden ignoriert"),
    "Pane unlocked": ("Panel desbloqueado", "Bereich entsperrt"),
    "Sensitive SSH hosts": ("Hosts SSH sensibles", "Sensible SSH-Hosts"),
    "Tabs opened from the palette for these hosts are marked sensitive": ("Las pestañas abiertas desde la paleta para estos hosts se marcan como sensibles", "Tabs, die aus der Palette für diese Hosts geöffnet werden, gelten als sensibel"),
    "The sensitive SSH hosts are too long or contain quotes.": ("Los hosts SSH sensibles son demasiado largos o contienen comillas.", "Die sensiblen SSH-Hosts sind zu lang oder enthalten Anführungszeichen."),
    "A sensitive tab has a red outline, refuses broadcast input, checks what you paste, and its contents are never saved.": ("Una pestaña sensible tiene un contorno rojo, rechaza la difusión, revisa lo que pegas y su contenido nunca se guarda.", "Ein sensibler Tab hat einen roten Rahmen, lehnt Rundsenden ab, prüft Eingefügtes, und sein Inhalt wird nie gespeichert."),
    "Advanced": ("Avanzado", "Erweitert"),
    "Colors": ("Colores", "Farben"),
    "Cursor": ("Cursor", "Cursor"),
    "Discard": ("Descartar", "Verwerfen"),
    "Output": ("Salida", "Ausgabe"),
    "SSH": ("SSH", "SSH"),
    "SSH & security": ("SSH y seguridad", "SSH und Sicherheit"),
    "Session": ("Sesión", "Sitzung"),
    "Session & panes": ("Sesión y paneles", "Sitzung und Bereiche"),
    "Shown at the bottom of the window": ("Se muestra en la parte inferior de la ventana", "Unten im Fenster angezeigt"),
    "System style": ("Estilo del sistema", "Systemstil"),
    "Text and window": ("Texto y ventana", "Text und Fenster"),
    "Unsaved changes": ("Cambios sin guardar", "Ungespeicherte Änderungen"),
}

# msgid -> ((Spanish singular, plural), (German singular, plural))
PLURALS = {
    "{} line ignored": (("{} línea ignorada", "{} líneas ignoradas"), ("{} Zeile ignoriert", "{} Zeilen ignoriert")),
    "…and {} more": (("…y {} más", "…y {} más"), ("…und {} weitere", "…und {} weitere")),
    "Paste {} line?": (("¿Pegar {} línea?", "¿Pegar {} líneas?"), ("{} Zeile einfügen?", "{} Zeilen einfügen?")),
    "… {} more line": (("… {} línea más", "… {} líneas más"), ("… {} weitere Zeile", "… {} weitere Zeilen")),
    "{} match": (("{} resultado", "{} resultados"), ("{} Treffer", "{} Treffer")),
}

LANGUAGES = {"es": ("Spanish", 0), "de": ("German", 1)}


def template_ids():
    """(msgid, msgid_plural or None) in template order."""
    ids, current, plural = [], None, None
    for line in POT.read_text(encoding="utf-8").splitlines() + ["msgid END"]:
        if line.startswith("msgid_plural "):
            plural = line[len('msgid_plural "'):-1]
        elif line.startswith("msgid "):
            if current:
                ids.append((current, plural))
            current, plural = line[len('msgid "'):-1], None
    unescape = lambda text: text.replace("\\n", "\n").replace('\\"', '"').replace("\\\\", "\\")
    return [(unescape(m), unescape(p) if p else None) for m, p in ids]


def escape(text):
    return text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")


def main():
    ids = template_ids()
    missing = [m for m, p in ids if (m not in PLURALS if p else m not in T)]
    if missing:
        print("Add translations for:")
        for msgid in missing:
            print(f"  {msgid!r}")
        return 1
    for code, (name, column) in LANGUAGES.items():
        out = [
            f"# {name} translation of TermiX.",
            "# Copyright (c) 2026 Amine El Harrak and TermiX contributors",
            "# This file is distributed under the same license as TermiX (MIT).",
            "# Generated by scripts/translations/es_de.py; edit the table there.",
            'msgid ""',
            'msgstr ""',
            '"Project-Id-Version: TermiX 0.1.0\\n"',
            f'"Language: {code}\\n"',
            '"MIME-Version: 1.0\\n"',
            '"Content-Type: text/plain; charset=UTF-8\\n"',
            '"Content-Transfer-Encoding: 8bit\\n"',
            '"Plural-Forms: nplurals=2; plural=(n != 1);\\n"',
            "",
        ]
        for msgid, plural in ids:
            out.append(f'msgid "{escape(msgid)}"')
            if plural:
                one, many = PLURALS[msgid][column]
                out += [f'msgid_plural "{escape(plural)}"', f'msgstr[0] "{escape(one)}"', f'msgstr[1] "{escape(many)}"']
            else:
                out.append(f'msgstr "{escape(T[msgid][column])}"')
            out.append("")
        (ROOT / "native" / "po" / f"{code}.po").write_text("\n".join(out), encoding="utf-8")
        print(f"Wrote native/po/{code}.po ({len(ids)} messages)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
