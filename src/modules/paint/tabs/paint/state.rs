//! Building a Paint tab, and the colour and tool-option helpers it keeps.
use super::*;

/// Colours the history keeps: more than one row shows, so a wider dock has more to show.
const RECENT_KEPT: usize = 32;

impl Paint {
    pub(super) fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        rs.renderer.write().callback_resources.insert(Pipes::new(&gpu.device, rs.target_format));
        super::filter_brush::register();
        let s = Saved::default();
        Self {
            docks: parts::Docks {
                tool_order: super::tool_column::load(),
                tool_order_was: None,
                quick: super::quick::load(),
                quick_history: super::quick::steps(),
                quick_renaming: None,
                quick_deleted: None,
                want_panel: None,
                effects_for: None,
            },
            wanted_history: None,
            gpu: gpu.clone(),
            srgb_target: rs.target_format.is_srgb(),
            canvases: parts::Canvases {
                copy_wanted: false,
                docs: HashMap::new(),
                linked: None,
                cur: None,
                open: vec![],
                own: Default::default(),
                sheets: Default::default(),
                looked: Default::default(),
                reopen_wanted: false,
                was_at: Default::default(),
                used: Default::default(),
                trash: HashMap::new(),
                undo_delete: vec![],
                gallery: Default::default(),
                main: None,
                refs: HashMap::new(),
                refs_shown: s.refs_shown,
                anims: HashMap::new(),
                thumbs: HashMap::new(),
                loads: loading::Loads::default(),
                imports: Default::default(),
                pngs: Default::default(),
                copies: Default::default(),
                kept: HashMap::new(),
                export_pick: (exporting::Out::File(file_formats::ExportFmt::Png), 90, file_formats::ExportColour::default(), 1),
                export_lossless: false,
                export_zip: false,
                export_name: None,
            },
            board: parts::Board {
                board_on: false,
                board_pos: Default::default(),
                board_rects: vec![],
                all_rects: vec![],
                bare: false,
                box_high: vec![],
                flat: vec![],
                flat_until: Instant::now(),
                to_canvas: false,
                esc_leaves: false,
                board_acc: egui::Vec2::ZERO,
                head_held: None,
                view_set: false,
                sel: Default::default(),
                inside: vec![],
            },
            joined: Default::default(),
            scribbles: Default::default(),
            preview: Default::default(),
            tool: s.tool,
            opts: s.opts,
            col: parts::Colours {
                c1: s.c1,
                c2: s.c2,
                clear: s.clear,
                harmony: 0,
                recent: vec![],
                palette: s.palette,
                extract_n: 16,
                palette_before: None,
                dragged: None,
                wheel: s.wheel,
                wheel_hsv: crate::ui::colour::wheel::hsv_from_rgb(s.c1),
            },
            tile_off: (0, 0),
            pen: parts::Pen {
                pen_at: None,
                pressure: None,
                pen_pressure: true,
                pen_curve: pen_curve::PenCurve::default(),
                pen_curve_loaded: false,
                pen_cal: Vec::new(),
            },
            back_undoes: false,
            keys_were: Default::default(),
            drag_button: None,
            nav_tex: None,
            lapse: parts::Lapse { timelapse: HashMap::new(), replay: None, timelapse_short: false, timelapse_clear_armed: None },
            view: parts::View {
                zoom: 8.0,
                pan: egui::Vec2::ZERO,
                fit_pending: true,
                fit_state: None,
                canvas_rect: ERect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
                dpi: crate::modules::PictureTags::SCREEN_DPI,
                flip_view: false,
                rot: 0.0,
                flip_w: None,
                page_px: egui::Vec2::ZERO,
            },
            drag: None,
            pick: parts::Pick {
                sel: None,
                shape: None,
                sels: Default::default(),
                sel_of: None,
                doc_open: None,
                sel_mode: lasso::SelMode::Replace,
                cur_mode: lasso::SelMode::Replace,
                sel_base: None,
                feather: 8,
                resize_by: 4,
                float: None,
                xform: None,
                crop: None,
                outline: vec![],
                clip: None,
                clip_mark: None,
            },
            text: Default::default(),
            tip_cursor: None,
            mouse: None,
            adjust: adjust::Params::default(),
            live: None,
            rules: parts::Rules {
                guides: Default::default(),
                guide_drag: None,
                aid_edits: Vec::new(),
                aid_check: Default::default(),
                old_rulers: Default::default(),
                assist_drag: None,
                assist_picked: None,
                assist_track: None,
                sym_drag: None,
                sym_arm: false,
                sym: Default::default(),
                sym_was: None,
                sym_held: false,
                bar_rulers: false,
                bar_add_ruler: false,
            },
            dialog: None,
            layer_list: parts::LayerList {
                layer_thumbs: Default::default(),
                layer_marks: std::collections::HashSet::new(),
                layer_marks_doc: None,
                layer_drag: None,
                under: None,
                fx_drag: None,
                under_pointer: false,
                delete_wanted: false,
                rename_wanted: None,
                rename_backdrop: Default::default(),
            },
            brushes: parts::BrushPanel {
                brushes_mine: brush_panel::load_mine(),
                brush_shelf: super::pinned::with_tool_pins(crate::gfx::brush::library::Shelf::load()),
                brush_lib: None,
                brush_previews: crate::gfx::brush::samples::Previews::default(),
                brush_sample: None,
                brush_name: String::new(),
                brush_editor: Default::default(),
                pin_recording: None,
            },
            kit: s.kit.unwrap_or_default(),
            wet_carry: None,
            damp: Default::default(),
            clone_src: None,
            clone_off: None,
            status: String::new(),
            status_note: String::new(),
            start: Instant::now(),
            ev_cursor: 0,
            spring: None,
            hold: None,
            cursor_tool: String::new(),
            tool_flash: None,
            queued: Vec::new(),
            shift_held: false,
            fine: None,
            pace: 0.0,
            line_from: None,
            game: Default::default(),
            frames: Default::default(),
        }
    }

    pub(super) fn set_color(&mut self, n: u8, c: [u8; 3]) {
        self.col.clear[usize::from(n == 2)] = false;
        if n == 2 {
            self.col.c2 = c;
        } else {
            self.col.c1 = c;
        }
    }
    pub(super) fn push_recent(&mut self, c: [u8; 3]) {
        self.col.recent.retain(|x| *x != c);
        self.col.recent.insert(0, c);
        self.col.recent.truncate(RECENT_KEPT);
    }
    pub(super) fn swap_colors(&mut self) {
        let (a, b, clear) = (self.col.c1, self.col.c2, self.col.clear);
        self.set_color(1, b);
        self.set_color(2, a);
        self.col.clear = [clear[1], clear[0]];
    }
    /// Shows `text` in the status bar as news of a thing done, in the normal colour; `status` set directly warns.
    pub(super) fn note(&mut self, text: impl Into<String>) {
        self.status = text.into();
        self.status_note = self.status.clone();
    }
    /// Makes colour `n` (1 brush, 2 second) transparent (QA-0045).
    pub(super) fn set_clear(&mut self, n: u8) {
        self.col.clear[usize::from(n == 2)] = true;
    }
    /// Colour `n` (1 brush, 2 second) as the tools paint it: fully transparent when it is set to transparent.
    pub(super) fn paint_colour(&self, n: u8) -> [u8; 4] {
        let second = n == 2;
        if self.col.clear[usize::from(second)] { [0; 4] } else { rgba(if second { self.col.c2 } else { self.col.c1 }) }
    }

    /// The pen's pressure (shaped by the pen curve) when pressure sets the size.
    pub(super) fn size_pressure(&self) -> Option<f32> {
        self.shaped_pressure().filter(|_| self.pen.pen_pressure)
    }
}
