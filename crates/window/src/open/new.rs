//! What is new on the big canvas: modules, documents, and parts of documents, and where there is room for them.
use super::*;
use crate::module::Part;

impl OpenProject {
    /// The colour of a module, by its number in a file.
    fn colour(kind: &Kind) -> u8 {
        GROUPS.iter().position(|colour| *colour == kind.colour).unwrap_or_default() as u8
    }

    /// The group of a module on the big canvas, and how it was added when it was not there.
    pub(super) fn group_for(&mut self, kind: &'static Kind, at: Option<[i32; 2]>) -> (Id, Change) {
        let grid = self.grid;
        if let Some(group) = self.boards[&grid].module_group(kind.id) {
            return (group, Change::default());
        }
        let groups: Vec<Id> = self.boards[&grid].groups.iter().filter(|(_, group)| group.group.is_none()).map(|(id, _)| *id).collect();
        let taken: Vec<Rect> = groups.into_iter().filter_map(|id| self.extent(id)).collect();
        // Two modules never stand on each other.
        let is_free = |at: &[i32; 2]| {
            let room = Rect::from_min_size(pos2(at[0] as f32, at[1] as f32), ROOM).expand(GAP / 2.0);
            !taken.iter().any(|other| other.intersects(room))
        };
        let [left, top] = at.filter(is_free).unwrap_or_else(|| {
            let right = taken.iter().map(|at| at.right() + GAP).reduce(f32::max);
            [right.unwrap_or_default() as i32, 0]
        });
        let home = Some([left, top, ROOM.x as i32, ROOM.y as i32]);
        let new = Group { name: kind.name.into(), module: Some(kind.id.into()), colour: Self::colour(kind), home, ..Group::default() };
        self.change_freely(|whole| whole.group(grid, &[], &[], new)).expect("nothing goes in it yet, so nothing is refused")
    }

    /// Adds a module to the big canvas, and gives its group.
    pub(crate) fn add_module(&mut self, kind: &'static Kind, at: Option<[i32; 2]>, ctx: &Context) -> Option<Id> {
        if !self.modules.start(kind, ctx) {
            return None;
        }
        let (group, change) = self.group_for(kind, at);
        self.keep(&format!("Add {}", kind.name), change);
        Some(group)
    }

    /// Where a document has room from its own corner on.
    fn round_document(&mut self, id: Id) -> Option<Rect> {
        let hands = hands!(self);
        let board = self.boards.get(&id)?;
        rooms(board, |id| kiln_work::board::Face::size(&hands, Place::canvas(board.id, *id))).reduce(Rect::union)
    }

    /// The room that a group of the big canvas takes, with all that is in it.
    fn extent(&mut self, group: Id) -> Option<Rect> {
        let grid = &self.boards[&self.grid];
        let home =
            grid.groups.get(&group)?.home.map(|[x, y, w, h]| Rect::from_min_size(pos2(x as f32, y as f32), vec2(w as f32, h as f32)));
        let documents: Vec<(Id, [i32; 2])> =
            grid.all_in(group).into_iter().filter_map(|item| Some((item.id(), grid.documents.get(&item.id())?.at))).collect();
        let rooms = documents.into_iter().filter_map(|(id, [x, y])| Some(self.round_document(id)?.translate(vec2(x as f32, y as f32))));
        rooms.collect::<Vec<_>>().into_iter().chain(home).reduce(Rect::union)
    }

    /// A free place for a document in the group of its module: right of what is there, or below it when the group would reach
    /// into that of another module.
    pub(super) fn free_in(&mut self, group: Id, id: Id) -> [i32; 2] {
        let own = self.round_document(id).unwrap_or(Rect::ZERO);
        let grid = &self.boards[&self.grid];
        let home = grid.groups[&group].home;
        let corner = home.map_or(Pos2::ZERO, |[x, y, ..]| pos2(x as f32, y as f32)) + Vec2::splat(GAP / 2.0);
        let is_empty = !grid.all_in(group).iter().any(|item| matches!(item, Item::Document(_)));
        let others: Vec<Id> = grid.groups.iter().filter(|(id, other)| **id != group && other.module.is_some()).map(|(id, _)| *id).collect();
        let others: Vec<Rect> = others.into_iter().filter_map(|id| self.extent(id)).collect();
        let at = match self.extent(group).filter(|_| !is_empty) {
            None => corner,
            Some(all) => {
                let right = pos2(all.right() + GAP, corner.y);
                let room = all.union(Rect::from_min_size(right, own.size())).expand(GAP / 2.0);
                let is_free = !others.iter().any(|other| other.intersects(room));
                if is_free { right } else { pos2(corner.x, all.bottom() + GAP) }
            }
        };
        let at = at - own.min;
        [at.x.round() as i32, at.y.round() as i32]
    }

    /// Begins a new document of a module, and gives its id. `name` and `form` are what came of asking for it. `at`: where its
    /// corner goes, and in which group inside that of the module.
    pub(crate) fn new_document(
        &mut self,
        kind: &'static Kind,
        at: Option<([i32; 2], Option<Id>)>,
        is_example: bool,
        (name, form): (&str, Loaded),
        ctx: &Context,
    ) -> Option<Id> {
        let files = kind.files?;
        if !self.modules.start(kind, ctx) {
            return None;
        }
        let id = Id::random();
        // The module answers only for a document that there is.
        self.documents.insert(id, Document { state: State::Open, ..Document::new(kind, self.free_file(&files, name), None) });
        let Some(mut board) = self.ask(kind.id, |module, _| module.start(id, is_example, form)).flatten() else {
            self.documents.remove(&id);
            return None;
        };
        board.name = self.documents[&id].name();
        self.boards.insert(id, board);
        let (own, mut change) = self.group_for(kind, None);
        let inside = at.and_then(|(at, group)| Some((at, group?)));
        let inside = inside.filter(|(_, group)| self.boards[&self.grid].module_round(Some(*group)) == Some(own));
        let (at, group) = inside.unwrap_or_else(|| (self.free_in(own, id), own));
        let grid = self.grid;
        change.and(self.change_freely(|whole| whole.add_document(grid, id, Standing { at, group: Some(group), ..Standing::default() })));
        self.keep(&format!("New {}", files.name.to_lowercase()), change);
        Some(id)
    }

    /// The file of a new document: the first name that nobody has.
    fn free_file(&self, files: &Files, name: &str) -> PathBuf {
        let folder = self.project.folder.join(files.folder);
        let path = |name: &str| folder.join(format!("{name}.{}", files.end));
        // One that is not saved yet has its name already.
        let is_taken =
            |name: &str| path(name).exists() || self.documents.values().any(|document| is_same_place(&document.file, &path(name)));
        path(&numbered_name(&file_name(name, &format!("New {}", files.name.to_lowercase())), " ", is_taken))
    }

    /// Makes a part of a document, such as another canvas, and gives its place. `at`: where its corner goes on the board of the
    /// project, when there is room.
    pub(crate) fn new_part(&mut self, document: Id, part: &'static Part, at: Option<[i32; 2]>, form: Loaded) -> Option<Place> {
        let kind = self.kind_of(document)?;
        // It can have been deleted in another view while the user was asked.
        if !self.boards.contains_key(&document) {
            return None;
        }
        self.open_now(document);
        if !self.documents[&document].is_open() {
            return None;
        }
        let (id, mut canvas) = self.ask(kind.id, |module, _| module.add(document, part.id, form)).flatten()?;
        let place = Place::canvas(document, id);
        let size = kiln_work::board::Face::size(&hands!(self), place);
        let corner = self.boards[&self.grid].documents.get(&document).map(|standing| standing.at).unwrap_or_default();
        canvas.at = self.free_place(document, size, at.map(|[x, y]| [x - corner[0], y - corner[1]]));
        let names: BTreeSet<&str> = self.boards[&document].canvases.values().map(|canvas| canvas.name.as_str()).collect();
        canvas.name = numbered_name(&canvas.name, " ", |name| names.contains(name));
        // The only canvas had the name of its document, and keeps it now that both have one.
        let first = self.boards[&document].only_canvas().map(|first| (Place::canvas(document, first), self.boards[&document].name.clone()));
        self.change(part.name, |whole| {
            let mut step = first.map(|(first, name)| whole.rename_canvas(first, &name)).unwrap_or_default();
            step.and(whole.add_canvas(place, canvas));
            step
        });
        Some(place)
    }

    /// A place on the board of a document for something of this size: the wanted one when nothing of its module is there, else
    /// the first one to the right of the document.
    fn free_place(&mut self, document: Id, size: Vec2, wanted: Option<[i32; 2]>) -> [i32; 2] {
        let grid = &self.boards[&self.grid];
        let corner = |id: &Id| grid.documents.get(id).map_or(Pos2::ZERO, |own| pos2(own.at[0] as f32, own.at[1] as f32));
        let own = corner(&document);
        let others: Vec<(Id, Pos2)> = grid.documents.keys().filter(|id| **id != document).map(|id| (*id, corner(id))).collect();
        let all = self.round_document(document).unwrap_or(Rect::ZERO);
        let hands = hands!(self);
        let board = &self.boards[&document];
        let size_of = |id: &Id| kiln_work::board::Face::size(&hands, Place::canvas(document, *id));
        let mut taken: Vec<Rect> = rooms(board, size_of).collect();
        drop(hands);
        let others = others.into_iter().filter_map(|(id, at)| Some(self.round_document(id)?.translate(at - own)));
        taken.extend(others);
        let room = |at: Pos2| Rect::from_min_size(at, size).expand(GAP / 4.0);
        let hit = |at: Pos2| taken.iter().filter(|other| other.intersects(room(at))).map(|other| other.right()).reduce(f32::max);
        let mut at = wanted.map(|[x, y]| pos2(x as f32, y as f32)).filter(|at| hit(*at).is_none());
        if at.is_none() {
            let mut next = pos2(all.right() + GAP, all.top());
            while let Some(right) = hit(next) {
                next.x = right + GAP;
            }
            at = Some(next);
        }
        let at = at.unwrap_or_default();
        [at.x.round() as i32, at.y.round() as i32]
    }
}

/// The places of all that stands on a board. `size` says how large a canvas is.
fn rooms(board: &Board, size: impl Fn(&Id) -> Vec2) -> impl Iterator<Item = Rect> {
    let at = |at: [i32; 2], size: Vec2| Rect::from_min_size(pos2(at[0] as f32, at[1] as f32), size);
    let canvases = board.canvases.iter().map(move |(id, canvas)| at(canvas.at, size(id)));
    let nodes = board.nodes.values().map(move |node| at(node.at, NODE));
    let comments = board.comments.values().map(move |comment| at(comment.at, vec2(comment.size[0] as f32, comment.size[1] as f32)));
    canvases.chain(nodes).chain(comments)
}
