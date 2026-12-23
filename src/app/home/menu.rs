// The right-click menu of a module on the wall.
use super::*;

pub(super) fn module_menu(
    resp: egui::Response,
    m: &'static suite::Module,
    recent: &[(SystemTime, PathBuf, &'static suite::Module)],
    pins: &[String],
    acts: &mut Vec<Act>,
) {
    let files: Vec<&PathBuf> = recent.iter().filter(|x| x.2.id == m.id).map(|x| &x.1).collect();
    let at = pins.iter().position(|x| x == m.id);
    crate::ui::menu::right_click(&resp, |ui| {
        ui.set_min_width(220.0);
        if crate::ui::menu::item(ui, "open", &format!("Open Kiln {}", m.title)).clicked() {
            acts.push(Act::Open(m));
            ui.close();
        }
        if at.is_some() {
            if crate::ui::menu::item(ui, "pivot", "Unpin").clicked() {
                acts.push(Act::SetPins(pins.iter().filter(|x| *x != m.id).cloned().collect()));
                ui.close();
            }
        } else if crate::theme::enabled_group(ui, pins.len() < PIN_MAX, "All six pins are taken. Drag this onto one to swap it in", |ui| {
            crate::ui::menu::item(ui, "pivot", "Pin to the top")
        })
        .inner
        .clicked()
        {
            acts.push(Act::SetPins(place_pin(pins, m.id, pins.len())));
            ui.close();
        }
        if !files.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new("Recent files").small().color(theme::TEXT_MUTED));
            for file in files.iter().take(6) {
                if crate::ui::menu::item(ui, "", &file_name(file)).on_hover_text(file.display().to_string()).clicked() {
                    acts.push(Act::OpenFile(m, (*file).clone()));
                    ui.close();
                }
            }
        }
        ui.separator();
        if crate::ui::menu::item(ui, "minus", "Take off the wall")
            .on_hover_text("Hides this module from the wall. Its files stay where they are; add it back any time")
            .clicked()
        {
            acts.push(Act::Remove(m));
            ui.close();
        }
    });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_ui(|ui| {
        ui.set_max_width(320.0);
        ui.label(
            egui::RichText::new(format!("Kiln {}", m.title))
                .font(egui::FontId::new(crate::theme::text::BODY, theme::logo_font()))
                .color(hearth::glaze(m.id)),
        );
        ui.label(m.blurb);
        let keys = at.map_or(String::new(), |k| format!("Ctrl+{} · ", k + 1));
        ui.label(
            egui::RichText::new(if m.ext.is_empty() {
                format!("{keys}Saved automatically · right-click for more")
            } else {
                crate::util::text::pl(format!("{keys}Saves .{} file(s) · right-click for more", m.ext))
            })
            .small()
            .color(theme::TEXT_MUTED),
        );
    });
}
