use crate::ui::theme;
use eframe::egui::{self, Color32, FontId, Rect, Sense, Stroke, pos2, text::LayoutJob, text::TextFormat, vec2};
use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub struct Terminal {
    parser: Arc<Mutex<vt100::Parser>>,
    writer: Box<dyn Write + Send>,
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    size: (u16, u16),
    pub alive: Arc<Mutex<bool>>,
    scroll: usize,
}

/// Pasted text as a terminal sends it. A shell that asked for brackets shows several lines and waits for Enter instead of
/// running them at once. Escape characters go, or the text could close the brackets itself.
fn paste_bytes(text: &str, bracketed: bool) -> String {
    let text = text.replace('\u{1b}', "").replace("\r\n", "\r").replace('\n', "\r");
    if bracketed { format!("\u{1b}[200~{text}\u{1b}[201~") } else { text }
}

fn nz(v: u16) -> NonZeroU16 {
    NonZeroU16::new(v.max(1)).unwrap_or(NonZeroU16::MIN)
}

pub fn shell() -> CommandBuilder {
    if cfg!(windows) {
        CommandBuilder::new(std::env::var("COMSPEC").unwrap_or_else(|_| "powershell.exe".into()))
    } else {
        CommandBuilder::new_default_prog()
    }
}

pub fn palette(i: u8) -> Color32 {
    const BASE: [[u8; 3]; 16] = [
        [27, 21, 19],
        [226, 84, 60],
        [150, 214, 110],
        [232, 182, 94],
        [110, 175, 240],
        [190, 150, 230],
        [63, 196, 178],
        [206, 189, 175],
        [86, 70, 62],
        [240, 120, 96],
        [176, 232, 140],
        [255, 210, 120],
        [140, 196, 255],
        [214, 180, 250],
        [110, 226, 208],
        [246, 236, 224],
    ];
    match i {
        0..=15 => {
            let c = BASE[i as usize];
            Color32::from_rgb(c[0], c[1], c[2])
        }
        16..=231 => {
            let n = i - 16;
            let step = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Color32::from_rgb(step(n / 36), step((n / 6) % 6), step(n % 6))
        }
        _ => {
            let g = 8 + (i - 232) * 10;
            Color32::from_rgb(g, g, g)
        }
    }
}

fn colour(c: vt100::Color, fallback: Color32) -> Color32 {
    match c {
        vt100::Color::Default => fallback,
        vt100::Color::Idx(i) => palette(i),
        vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
    }
}

pub fn key_bytes(key: egui::Key, mods: egui::Modifiers) -> Option<Vec<u8>> {
    use egui::Key as K;
    if mods.ctrl && !mods.alt {
        let name = key.name();
        if name.len() == 1 {
            let c = name.as_bytes()[0].to_ascii_lowercase();
            if c.is_ascii_lowercase() {
                return Some(vec![c - b'a' + 1]);
            }
        }
    }
    let s: &[u8] = match key {
        K::Enter => b"\r",
        K::Backspace => b"\x7f",
        K::Tab => {
            if mods.shift {
                b"\x1b[Z"
            } else {
                b"\t"
            }
        }
        K::Escape => b"\x1b",
        K::ArrowUp => b"\x1b[A",
        K::ArrowDown => b"\x1b[B",
        K::ArrowRight => b"\x1b[C",
        K::ArrowLeft => b"\x1b[D",
        K::Home => b"\x1b[H",
        K::End => b"\x1b[F",
        K::Delete => b"\x1b[3~",
        K::PageUp => b"\x1b[5~",
        K::PageDown => b"\x1b[6~",
        _ => return None,
    };
    Some(s.to_vec())
}

impl Terminal {
    pub fn start(dir: &Path, wake: impl Fn() + Send + 'static) -> anyhow::Result<Terminal> {
        Terminal::start_with(dir, shell(), wake)
    }

    pub fn start_with(dir: &Path, mut cmd: CommandBuilder, wake: impl Fn() + Send + 'static) -> anyhow::Result<Terminal> {
        let size = (24u16, 100u16);
        let pair = native_pty_system().openpty(PtySize { rows: size.0, cols: size.1, pixel_width: 0, pixel_height: 0 })?;
        cmd.cwd(dir);
        cmd.env("TERM", "xterm-256color");
        let child = pair.slave.spawn_command(cmd)?;
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;
        let parser = Arc::new(Mutex::new(vt100::Parser::new(nz(size.0), nz(size.1), 50_000)));
        let alive = Arc::new(Mutex::new(true));
        let (sink, live) = (parser.clone(), alive.clone());
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if let Ok(mut p) = sink.lock() {
                            p.process(&buf[..n]);
                        }
                        wake();
                    }
                }
            }
            if let Ok(mut a) = live.lock() {
                *a = false;
            }
            wake();
        });
        Ok(Terminal { parser, writer, master: pair.master, child, size, alive, scroll: 0 })
    }

    pub fn alive(&self) -> bool {
        self.alive.lock().map(|a| *a).unwrap_or(false)
    }

    pub fn send(&mut self, bytes: &[u8]) {
        let _ = self.writer.write_all(bytes);
        let _ = self.writer.flush();
        self.scroll = 0;
    }

    pub fn text(&self) -> String {
        self.parser.lock().map(|p| p.screen().contents()).unwrap_or_default()
    }

    fn resize(&mut self, rows: u16, cols: u16) {
        if (rows, cols) == self.size || rows < 2 || cols < 10 {
            return;
        }
        self.size = (rows, cols);
        let _ = self.master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 });
        if let Ok(mut p) = self.parser.lock() {
            p.set_size(nz(rows), nz(cols));
        }
    }

    /// Draws the screen, `id` being the widget that has the keyboard after a click.
    pub fn ui(&mut self, ui: &mut egui::Ui, id: egui::Id) {
        let font = FontId::monospace(crate::theme::text::BODY);
        let (cw, ch) = ui.ctx().fonts_mut(|f| (f.glyph_width(&font, 'M'), f.row_height(&font)));
        let avail = ui.available_size();
        let rows = ((avail.y / ch).floor() as u16).max(2);
        let cols = ((avail.x / cw.max(1.0)).floor() as u16).max(10);
        self.resize(rows, cols);
        let (rect, _) = ui.allocate_exact_size(avail, Sense::hover());
        let response = crate::theme::kit::name(ui, ui.interact(rect, id, Sense::click_and_drag()), "Terminal");
        if response.clicked() {
            response.request_focus();
        }
        let focused = response.has_focus();
        if focused {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true })
            });
            let events = ui.input(|i| i.events.clone());
            let bracketed = self.parser.lock().is_ok_and(|p| p.screen().bracketed_paste());
            let mut out: Vec<u8> = Vec::new();
            for e in events {
                match e {
                    egui::Event::Text(t) => out.extend_from_slice(t.as_bytes()),
                    egui::Event::Paste(t) => out.extend_from_slice(paste_bytes(&t, bracketed).as_bytes()),
                    egui::Event::Copy => out.push(3),
                    egui::Event::Cut => out.push(24),
                    egui::Event::Key { key, pressed: true, modifiers, .. } => {
                        if let Some(b) = key_bytes(key, modifiers) {
                            out.extend(b);
                        }
                    }
                    _ => {}
                }
            }
            if !out.is_empty() {
                self.send(&out);
            }
        }
        if response.hovered() {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            if wheel.abs() > 0.5 {
                let lines = (wheel / ch).round() as isize;
                self.scroll = (self.scroll as isize + lines).clamp(0, 50_000) as usize;
            }
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, theme::BACKGROUND);
        let Ok(mut p) = self.parser.lock() else { return };
        p.screen_mut().set_scrollback(self.scroll);
        self.scroll = p.screen().scrollback();
        let screen = p.screen();
        let (srows, scols) = screen.size();
        let (srows, scols) = (srows.get(), scols.get());
        for r in 0..srows {
            let mut job = LayoutJob::default();
            for c in 0..scols {
                let Some(cell) = screen.cell(r, c) else { continue };
                if cell.is_wide_continuation() {
                    continue;
                }
                let text = if cell.has_contents() { cell.contents().to_string() } else { " ".to_string() };
                let mut fg = colour(cell.fgcolor(), theme::TEXT_SECONDARY);
                let mut bg = colour(cell.bgcolor(), Color32::TRANSPARENT);
                if cell.inverse() {
                    std::mem::swap(&mut fg, &mut bg);
                    if fg == Color32::TRANSPARENT {
                        fg = theme::BACKGROUND;
                    }
                    if bg == Color32::TRANSPARENT {
                        bg = theme::TEXT_SECONDARY;
                    }
                }
                if cell.bold() && fg == theme::TEXT_SECONDARY {
                    fg = theme::TEXT;
                }
                job.append(&text, 0.0, TextFormat { font_id: font.clone(), color: fg, background: bg, ..Default::default() });
            }
            let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
            painter.galley(pos2(rect.left() + 4.0, rect.top() + r as f32 * ch), galley, theme::TEXT_SECONDARY);
        }
        if self.scroll == 0 && !screen.hide_cursor() {
            let (cr, cc) = screen.cursor_position();
            let at = Rect::from_min_size(pos2(rect.left() + 4.0 + cc as f32 * cw, rect.top() + cr as f32 * ch), vec2(cw, ch));
            if focused {
                painter.rect_filled(at, 0.0, theme::ACCENT.gamma_multiply(0.7));
            } else {
                painter.rect_stroke(at, 0.0, Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.6)), egui::StrokeKind::Inside);
            }
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/code/terminal/tests.rs"]
mod tests;
