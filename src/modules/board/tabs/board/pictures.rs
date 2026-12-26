//! The pictures of cards. One that a card lets go of is kept until the file is closed, so that undo can bring it back;
//! only those on a card are saved.
use super::*;

#[derive(Clone)]
pub(super) struct Img {
    pub png: Arc<Vec<u8>>,
    /// Empty for a picture that cannot be read. Its file is kept, for a Kiln or a person who can.
    pub rgba: Arc<Vec<u8>>,
    pub w: u32,
    pub h: u32,
    pub tex: Option<egui::TextureHandle>,
}

impl Img {
    pub fn read(png: &[u8]) -> Img {
        let (w, h, px) = crate::imgfmt::decode_rgba(png).unwrap_or_default();
        Img { png: Arc::new(png.to_vec()), rgba: Arc::new(px), w, h, tex: None }
    }
    pub fn unread(&self) -> bool {
        self.rgba.is_empty()
    }
}

/// What asked for a file with a dialog: the answer is for that card, whichever is open by then.
#[derive(Default)]
pub(super) struct Asked {
    pub pictures: Option<(usize, u32)>,
    pub file: Option<(usize, u32)>,
}

impl Board {
    /// Keeps a picture under a number no other one has had.
    fn keep(&mut self, img: Img) -> u32 {
        let last = self.imgs.keys().copied().max().unwrap_or(0).max(self.doc.next_img);
        self.doc.next_img = last + 1;
        self.imgs.insert(last + 1, img);
        last + 1
    }
    /// Numbers the pictures of a board that came from a file, where `pictures` have the numbers it uses. One that is here
    /// already keeps its number.
    pub(super) fn adopt_pictures(&mut self, bd: &mut Bd, pictures: &HashMap<u32, Img>) {
        let mut unread = 0;
        for id in bd.columns.iter_mut().flat_map(|c| &mut c.cards).flat_map(|c| &mut c.images) {
            let Some(img) = pictures.get(id) else {
                unread += 1;
                *id = 0;
                continue;
            };
            let known = self.imgs.iter().find(|(_, m)| Arc::ptr_eq(&m.png, &img.png) || *m.png == *img.png).map(|(k, _)| *k);
            *id = known.unwrap_or_else(|| {
                unread += img.unread() as usize;
                self.keep(img.clone())
            });
        }
        for c in bd.columns.iter_mut().flat_map(|c| &mut c.cards) {
            c.images.retain(|id| *id > 0);
        }
        if unread > 0 {
            notify(Level::Warn, crate::util::text::pl(format!("{unread} picture(s) of the board {} could not be read", bd.name)));
        }
    }
    /// The pictures of a file of this project, which keep their numbers.
    pub(super) fn load_pictures(&mut self, e: &HashMap<String, Vec<u8>>) {
        for c in self.doc.boards.iter_mut().flat_map(|b| &mut b.columns).flat_map(|c| &mut c.cards) {
            let name = c.name().to_string();
            c.images.retain(|id| {
                let img = e.get(&format!("img/{id}.png")).map(|png| Img::read(png));
                if img.as_ref().is_none_or(Img::unread) {
                    crate::project::note_damage(format!("a picture of the card “{name}”"));
                }
                let there = img.is_some();
                if let Some(img) = img {
                    self.imgs.insert(*id, img);
                }
                there
            });
        }
    }
    /// A picture for the one picked card.
    pub(super) fn add_image(&mut self, w: u32, h: u32, rgba: Vec<u8>) {
        match self.focus().filter(|_| self.picked.len() == 1) {
            Some(at) => self.add_image_to(at, w, h, rgba),
            None => notify(Level::Info, "Pick one card first, then paste or add its picture"),
        }
    }
    pub(super) fn add_image_to(&mut self, (b, id): (usize, u32), w: u32, h: u32, rgba: Vec<u8>) {
        if self.doc.boards.get(b).and_then(|bd| card(bd, id)).is_none() {
            notify(Level::Info, "The card this picture was for is gone");
            return;
        }
        let png = match crate::imgfmt::png(w, h, &rgba, image::ExtendedColorType::Rgba8) {
            Ok(png) => png,
            Err(e) => {
                notify(Level::Warn, format!("Couldn't keep the picture: {e}"));
                return;
            }
        };
        let im = self.keep(Img { png: Arc::new(png), rgba: Arc::new(rgba), w, h, tex: None });
        if let Some(c) = card_mut(&mut self.doc.boards[b], id) {
            c.images.push(im);
        }
    }
    pub(super) fn tex(&mut self, ctx: &egui::Context, id: u32) {
        if let Some(s) = self.imgs.get_mut(&id).filter(|s| s.tex.is_none() && !s.unread()) {
            s.tex = Some(crate::ui::texture::upload(
                ctx,
                format!("board_{id}"),
                [s.w as usize, s.h as usize],
                &s.rgba,
                egui::TextureOptions::LINEAR,
            ));
        }
    }
    /// The picture that was clicked, over the middle of the board and no larger than it.
    pub(super) fn picture_window(&mut self, ctx: &egui::Context, room: Rect) {
        let Some(id) = self.pic else { return };
        let Some(t) = self.imgs.get(&id).and_then(|m| m.tex.clone()) else {
            self.pic = None;
            return;
        };
        let size = picture_size(t.size_vec2(), room.size());
        let answer = Dialog::new("Picture")
            // One for each picture: a window keeps the size it opened with.
            .id(&format!("board_picture_{id}"))
            .cancel("Close")
            .width(size.x.max(theme::size::CARD_W))
            .height(size.y)
            .show(ctx, |ui, _| {
                ui.centered_and_justified(|ui| ui.add(egui::Image::new(&t).shrink_to_fit()));
            });
        if !answer.waiting() {
            self.pic = None;
        }
    }
}
/// How large the window of a picture opens in `room`: the picture and its frame, all of it in view.
pub(super) fn picture_size(picture: egui::Vec2, room: egui::Vec2) -> egui::Vec2 {
    // The dialog's margins, its title and its row of buttons.
    let buttons = theme::size::CONTROL + 2.0 * theme::size::GAP_M;
    let frame = vec2(theme::SPACE_XL, theme::SPACE_XL + theme::size::HEADER + buttons);
    let well = (room - frame - egui::Vec2::splat(2.0 * theme::SPACE_XL)).max(egui::Vec2::splat(1.0));
    crate::ui::list_view::fitted(picture, well) + frame
}
