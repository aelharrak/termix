//! Record Session: a new tab runs the shell under util-linux `script` with
//! timing; when that shell exits, the recording is converted to asciicast v2
//! (`~/Videos/TermiX/termix-DATE.cast`, playable with `asciinema play`).
//! VTE does not hand applications the raw output, so `script` captures it.

use super::*;
use std::{fs, path::PathBuf};

/// One JSON string; asciicast needs JSON-escaped output text.
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            character if (character as u32) < 0x20 || character == '\u{7f}' => {
                out.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => out.push(character),
        }
    }
    out.push('"');
    out
}

/// asciicast v2 from `script` classic timing ("<delay> <bytes>" per line)
/// and its output file. UTF-8 sequences split between chunks are kept whole.
pub(crate) fn to_asciicast(
    timing: &str,
    output: &[u8],
    width: i64,
    height: i64,
    started: i64,
    shell: &str,
) -> String {
    // The typescript starts with a header line, translated with the locale
    // ("Script started on DATE [TERM=…]"), that the timing omits.
    let header_end = output.iter().position(|byte| *byte == b'\n');
    let mut position = match header_end {
        Some(end)
            if output.starts_with(b"Script")
                || (output[..end].ends_with(b"]") && output[..end].contains(&b'[')) =>
        {
            end + 1
        }
        _ => 0,
    };
    let mut cast = format!(
        "{{\"version\": 2, \"width\": {width}, \"height\": {height}, \"timestamp\": {started}, \"env\": {{\"TERM\": \"xterm-256color\", \"SHELL\": {}}}}}\n",
        json_string(shell)
    );
    let mut time = 0.0_f64;
    let mut pending: Vec<u8> = Vec::new();
    for line in timing.lines() {
        let mut fields = line.split_whitespace();
        let (Some(Ok(delay)), Some(Ok(count))) = (
            fields.next().map(str::parse::<f64>),
            fields.next().map(str::parse::<usize>),
        ) else {
            continue;
        };
        if !delay.is_finite() || delay < 0.0 {
            continue;
        }
        time += delay;
        let end = (position + count).min(output.len());
        pending.extend_from_slice(&output[position..end]);
        position = end;
        // Emit the longest valid UTF-8 prefix; keep a split character for later.
        let valid = match std::str::from_utf8(&pending) {
            Ok(_) => pending.len(),
            Err(error) if error.error_len().is_none() => error.valid_up_to(),
            Err(_) => pending.len(),
        };
        if valid == 0 {
            continue;
        }
        let text = String::from_utf8_lossy(&pending[..valid]).into_owned();
        pending.drain(..valid);
        cast.push_str(&format!("[{time:.6}, \"o\", {}]\n", json_string(&text)));
    }
    if !pending.is_empty() {
        cast.push_str(&format!(
            "[{time:.6}, \"o\", {}]\n",
            json_string(&String::from_utf8_lossy(&pending))
        ));
    }
    cast
}

fn recordings_directory() -> PathBuf {
    glib::user_special_dir(glib::UserDirectory::Videos)
        .unwrap_or_else(glib::home_dir)
        .join("TermiX")
}

/// Opens a recording tab in the active pane's directory.
pub(crate) fn start_recording(notebook: &Notebook, tabs: &TabRegistry, ui: &UiState) {
    if glib::find_program_in_path("script").is_none() {
        if let Some(terminal) = active_terminal(ui) {
            terminal.error_bell();
            announce(
                &terminal,
                tr("Recording needs the script program (util-linux)."),
            );
        }
        return;
    }
    let (width, height) = active_terminal(ui)
        .map(|terminal| (terminal.column_count(), terminal.row_count()))
        .unwrap_or((90, 28));
    let now = glib::DateTime::now_local().ok();
    let stamp = now
        .as_ref()
        .and_then(|now| now.format("%Y%m%d-%H%M%S").ok())
        .map(|stamp| stamp.to_string())
        .unwrap_or_else(|| "recording".to_owned());
    let started = now.map_or(0, |now| now.to_unix());
    let private = sandbox::runtime_directory();
    if fs::create_dir_all(&private).is_err() {
        return;
    }
    let output = private.join(format!("record-{stamp}.out"));
    let timing = private.join(format!("record-{stamp}.tim"));
    let command = format!(
        "script -q -T {} -O {}; exit",
        shell_quote(&timing.to_string_lossy()),
        shell_quote(&output.to_string_lossy())
    );
    add_terminal_tab_at(
        notebook,
        tabs,
        ui,
        active_working_directory(ui),
        Some(command),
    );
    let Some(terminal) = active_terminal(ui) else {
        return;
    };
    if let Some(page) = tab_page_of(terminal.upcast_ref())
        && let Some((_, tab)) = ui
            .header_tabs
            .borrow()
            .iter()
            .find(|(known, _)| *known == page)
    {
        *tab.custom_title.borrow_mut() = Some(tr("⏺ Recording").to_owned());
        tab.title.set_text(tr("⏺ Recording"));
    }
    let shell = sandbox::user_shell();
    terminal.connect_child_exited(move |terminal, _| {
        let cast = recordings_directory().join(format!("termix-{stamp}.cast"));
        let result = fs::read_to_string(&timing).and_then(|timing_text| {
            let bytes = fs::read(&output)?;
            fs::create_dir_all(cast.parent().unwrap_or(&cast))?;
            fs::write(
                &cast,
                to_asciicast(&timing_text, &bytes, width, height, started, &shell),
            )
        });
        let _ = fs::remove_file(&timing);
        let _ = fs::remove_file(&output);
        match result {
            Ok(()) => {
                let message =
                    tr("Recording saved: {}").replacen("{}", &cast.display().to_string(), 1);
                announce(terminal, &message);
                send_notification(
                    &message,
                    &glib::markup_escape_text("asciinema play"),
                    None,
                    false,
                );
            }
            Err(error) => eprintln!("TermiX: could not save the recording: {error}"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_script_timing_to_asciicast() {
        let output = "Script démarré sur 2026-11-17 [TERM=\"xterm\"]\nhé\x1b[0m\n".as_bytes();
        // "h" + first byte of "é", then its second byte and the rest.
        let cast = to_asciicast(
            "0.5 2\n0.25 6\n",
            output,
            80,
            24,
            1_700_000_000,
            "/bin/bash",
        );
        let lines = cast.lines().collect::<Vec<_>>();
        assert!(lines[0].starts_with("{\"version\": 2, \"width\": 80, \"height\": 24"));
        assert_eq!(lines[1], "[0.500000, \"o\", \"h\"]");
        assert_eq!(lines[2], "[0.750000, \"o\", \"é\\u001b[0m\\n\"]");
    }

    #[test]
    fn random_recordings_give_one_json_line_per_event() {
        for input in crate::fuzz::inputs(10, 2000, &["0.1 3\n", "1 0\n", "x y\n", "-1 2\n"]) {
            let cast = to_asciicast(&input, input.as_bytes(), 80, 24, 0, "sh");
            for line in cast.lines().skip(1) {
                assert!(
                    line.starts_with('[') && line.ends_with(']'),
                    "input: {input:?}"
                );
            }
        }
    }
}
