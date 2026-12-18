//! Building a Paint tab, and the colour and tool-option helpers it keeps.
use super::*;

impl Paint {
    pub(super) fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        rs.renderer.write().callback_resources.insert(Pipes::new(&gpu.device, rs.target_format));
        let s = Saved::default();
        Self {
            tool_order: super::tool_column::load(),
            tool_order_was: None,
            quick: super::quick::load(),
            quick_renaming: None,
            quick_deleted: None,
            wanted_history: None,
            gpu: gpu.clone(),
            srgb_target: rs.target_format.is_srgb(),
            docs: HashMap::new(),
            linked: None,
            cur: None,
            open: vec![],
            board_on: false,
            board_pos: Default::default(),
            board_rects: vec![],
            board_acc: egui::Vec2::ZERO,
            view_set: false,
            refs: HashMap::new(),
            refs_shown: s.refs_shown,
            tool: s.tool,
            opts: s.opts,
            c1: s.c1,
            c2: s.c2,
            clear: s.clear,
            tile_off: (0, 0),
            pen_seen: false,
            pen_at: None,
            back_undoes: false,
            drag_button: None,
            nav_tex: None,
            timelapse: HashMap::new(),
            replay: None,
            timelapse_short: false,
            timelapse_clear_armed: false,
            harmony: 0,
            recent: vec![],
            palette: s.palette,
            hex1: ops::rgb2hex(s.c1),
            zoom: 8.0,
            pan: egui::Vec2::ZERO,
            fit_pending: true,
            fit_state: None,
            canvas_rect: ERect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
            drag: None,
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
            outline: vec![],
            word_size: 64.0,
            word_auto: true,
            word_font: 0,
            word_align: layers::Align::Left,
            word_gap: 100,
            text_edit: None,
            text_synced: None,
            text_dirty: false,
            text_fresh: false,
            text_focus: false,
            text_c1: [0; 4],
            clip: None,
            clip_mark: None,
            tip_cursor: None,
            mouse: None,
            rng: 0x9e3779b9,
            extract_n: 16,
            palette_before: None,
            adjust: adjust::Params::default(),
            live: None,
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
            bar_rulers: false,
            bar_add_ruler: false,
            anims: HashMap::new(),
            dialog: None,
            thumbs: HashMap::new(),
            layer_thumbs: HashMap::new(),
            loads: loading::Loads::default(),
            pngs: Mutex::new(HashMap::new()),
            layer_marks: std::collections::HashSet::new(),
            layer_marks_doc: None,
            layer_drag: None,
            brushes_mine: brush_panel::load_mine(),
            brush_shelf: super::pinned::with_tool_pins(crate::gfx::brush::library::Shelf::load()),
            brush_lib: None,
            brush_previews: brush_panel::Previews::default(),
            brush_sample: None,
            brush_name: String::new(),
            brush_error: None,
            brush_pop: None,
            drop: None,
            drop_seen: false,
            brush_tweaks: Default::default(),
            brush_changed: None,
            wet_carry: None,
            damp: Default::default(),
            before_pin: None,
            pin_recording: None,
            clone_src: None,
            clone_off: None,
            status: String::new(),
            status_note: String::new(),
            start: Instant::now(),
            ev_cursor: 0,
            pressure: None,
            pen_pressure: true,
            pen_curve: pen_curve::PenCurve::default(),
            pen_curve_loaded: false,
            pen_cal: Vec::new(),
            spring: None,
            cursor_tool: String::new(),
            tool_flash: None,
            queued: Vec::new(),
            shortcuts: Default::default(),
            wheel: s.wheel,
            wheel_hsv: crate::theme::colour_wheel::hsv_from_rgb(s.c1),
            shift_held: false,
            fine: None,
            pace: 0.0,
            line_from: None,
            kept: HashMap::new(),
            export_pick: (file_formats::ExportFmt::Png, 90, file_formats::ExportColour::default()),
            game: Default::default(),
            want_panel: None,
            effects_for: None,
            fx_drag: None,
            flip_view: false,
            rot: 0.0,
            flip_w: None,
            page_px: egui::Vec2::ZERO,
        }
    }

    pub(super) fn set_color(&mut self, n: u8, c: [u8; 3]) {
        self.clear[usize::from(n == 2)] = false;
        if n == 2 {
            self.c2 = c;
        } else {
            self.c1 = c;
            self.hex1 = ops::rgb2hex(c);
        }
    }
    pub(super) fn push_recent(&mut self, c: [u8; 3]) {
        self.recent.retain(|x| *x != c);
        self.recent.insert(0, c);
        self.recent.truncate(14);
    }
    pub(super) fn swap_colors(&mut self) {
        let (a, b, clear) = (self.c1, self.c2, self.clear);
        self.set_color(1, b);
        self.set_color(2, a);
        self.clear = [clear[1], clear[0]];
    }
    /// Shows `text` in the status bar as news of a thing done, in the normal colour; `status` set directly warns.
    pub(super) fn note(&mut self, text: impl Into<String>) {
        self.status = text.into();
        self.status_note = self.status.clone();
    }
    /// Makes colour `n` (1 brush, 2 second) transparent (QA-0045).
    pub(super) fn set_clear(&mut self, n: u8) {
        self.clear[usize::from(n == 2)] = true;
    }
    /// Colour `n` (1 brush, 2 second) as the tools paint it: fully transparent when it is set to transparent.
    pub(super) fn paint_colour(&self, n: u8) -> [u8; 4] {
        let second = n == 2;
        if self.clear[usize::from(second)] { [0; 4] } else { rgba(if second { self.c2 } else { self.c1 }) }
    }

    /// The options `tool` paints with, before pen pressure.
    pub(super) fn tool_opts(&self, tool: Tool) -> Opts {
        let mut o = self.opts.clone();
        if tool == Tool::Eraser {
            o.brush = o.eraser_brush.clone();
            o.size = o.eraser_size;
            o.round = o.eraser_round;
        }
        o
    }
    /// The pen's pressure (shaped by the pen curve) when pressure sets the size.
    pub(super) fn size_pressure(&self) -> Option<f32> {
        self.shaped_pressure().filter(|_| self.pen_pressure)
    }
}
