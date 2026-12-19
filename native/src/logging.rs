//! Log filtering for harmless GTK noise.

use super::*;

/// Drops GDK's frame-timing warnings ("Duplicate call to
/// gdk_frame_timings_presented()…"): the compositor presented a frame about
/// one refresh off from GDK's estimate, which is harmless noise. Every other
/// message goes to GLib's default writer unchanged.
pub(crate) fn install_log_filter() {
    glib::log_set_writer_func(|level, fields| {
        let field = |key: &str| {
            fields
                .iter()
                .find(|field| field.key() == key)
                .and_then(|field| field.value_str())
        };
        if matches!(field("GLIB_DOMAIN"), Some("Gdk" | "Gtk"))
            && field("MESSAGE").is_some_and(is_frame_timing_noise)
        {
            return glib::LogWriterOutput::Handled;
        }
        glib::log_writer_default(level, fields)
    });
}

pub(crate) fn is_frame_timing_noise(message: &str) -> bool {
    message.contains("gdk_frame_timings_presented()")
        || message.contains("gdk_frame_timings_submitted()")
        || (message.contains("reported baselines") && message.contains("Baselines must be inside"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_only_frame_timing_warnings() {
        assert!(is_frame_timing_noise(
            "Duplicate call to gdk_frame_timings_presented() with different values: presentation time is 16.679ms off from expected"
        ));
        assert!(is_frame_timing_noise(
            "gdk_frame_timings_submitted() called on submitted frame."
        ));
        assert!(!is_frame_timing_noise(
            "runtime check failed: (regex == nullptr)"
        ));
        assert!(is_frame_timing_noise(
            "GtkImage 0x5f1 reported baselines of minimum -2147483648 and natural -2147483648, but sizes of minimum 16 and natural 16. Baselines must be inside the widget size."
        ));
        assert!(!is_frame_timing_noise("Failed to open display"));
    }
}
