//! Text-mode drawing of the menu on the UEFI console.
//!
//! The firmware console font usually covers ASCII only, so menu titles
//! should be ASCII until the graphical menu exists.

use core::fmt::Write;

use uefi::proto::console::text::{Color, Output};
use uefi::system;

use crate::Item;

const TEXT: Color = Color::LightGray;
const ACCENT: Color = Color::LightGreen;
const BACKGROUND: Color = Color::Black;
const SELECTED_TEXT: Color = Color::Black;
const SELECTED_BACKGROUND: Color = Color::Green;

const LEFT: usize = 4;
const FIRST_ITEM_ROW: usize = 4;

pub fn draw(items: &[Item], selected: usize, countdown: Option<u32>, message: Option<&str>) {
    system::with_stdout(|out| {
        let (columns, rows) = size(out);
        let _ = out.enable_cursor(false);
        let _ = out.set_color(TEXT, BACKGROUND);
        let _ = out.clear();

        let _ = out.set_color(ACCENT, BACKGROUND);
        let _ = out.set_cursor_position(LEFT, 1);
        let _ = write!(out, "DoggeBOOT {}", env!("CARGO_PKG_VERSION"));

        let width = columns.saturating_sub(LEFT * 2);
        for (i, item) in items.iter().enumerate() {
            let (fg, bg) = if i == selected {
                (SELECTED_TEXT, SELECTED_BACKGROUND)
            } else {
                (TEXT, BACKGROUND)
            };
            let _ = out.set_color(fg, bg);
            let _ = out.set_cursor_position(LEFT, FIRST_ITEM_ROW + i);
            let _ = write!(out, " {:<w$}", item.title(), w = width.saturating_sub(1));
        }

        let _ = out.set_color(TEXT, BACKGROUND);
        if let Some(text) = message {
            let _ = out.set_cursor_position(LEFT, FIRST_ITEM_ROW + items.len() + 1);
            let _ = out.set_color(Color::Yellow, BACKGROUND);
            let _ = write!(out, "{text}");
            let _ = out.set_color(TEXT, BACKGROUND);
        }

        let _ = out.set_cursor_position(LEFT, rows.saturating_sub(2));
        let _ = match countdown {
            Some(seconds) => write!(
                out,
                "Up/Down: choose   Enter: boot   Starting in {seconds} s"
            ),
            None => write!(out, "Up/Down: choose   Enter: boot"),
        };
    });
}

/// Replaces the screen with a single line, e.g. while an image loads.
pub fn status(text: &str) {
    system::with_stdout(|out| {
        let _ = out.set_color(TEXT, BACKGROUND);
        let _ = out.clear();
        let _ = out.set_cursor_position(LEFT, 1);
        let _ = write!(out, "{text}");
    });
}

fn size(out: &Output) -> (usize, usize) {
    match out.current_mode() {
        Ok(Some(mode)) => (mode.columns(), mode.rows()),
        _ => (80, 25),
    }
}
