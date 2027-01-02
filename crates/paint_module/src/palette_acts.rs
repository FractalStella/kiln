//! What is done to the palette of a drawing, and to the colours of a canvas that has only a few. Those of one that takes them by
//! a wire are changed in the node that they come from.
use crate::module::Paint;
use crate::palette_form::palette_of;
use crate::wires::COLOURS as PALETTE_WIRE;
use egui::ViewportId;
use kiln_layers::few::{FewColours, Own};
use kiln_layers::machines::Machine;
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_nodes::logic::REROUTE;
use kiln_nodes::wires::{Dot, To, Took};
use kiln_paint_nodes::kinds;
use kiln_paint_nodes::palettes::{COLOURS, PALETTE_KIND, keeping, kept};
use kiln_window::{Level, Requests};

/// What a palette file, and the programs that read one, can hold.
const MOST: usize = 256;

/// A change of a palette. Colours are named by their place.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Edit {
    All(Vec<[u8; 3]>),
    Add([u8; 3]),
    Change(usize, [u8; 3]),
    Remove(usize),
    Move(usize, usize),
}

impl Edit {
    fn name(&self) -> &'static str {
        match self {
            Edit::All(_) => "Change the palette",
            Edit::Add(_) => "Add a colour",
            Edit::Change(..) => "Change a colour",
            Edit::Remove(_) => "Remove a colour",
            Edit::Move(..) => "Move a colour",
        }
    }

    /// For a canvas with few colours, or a node that keeps its own. Says why it cannot be done.
    fn of_few(&self, few: &FewColours) -> Result<FewColours, &'static str> {
        let id = |n: &usize| few.list().get(*n).map(|own| own.id);
        match self {
            Edit::All(list) => few.with_all(list).ok_or("It keeps at least one colour"),
            Edit::Add(colour) => few.with_new(*colour).ok_or("That colour is already in the palette"),
            Edit::Change(n, colour) => {
                id(n).and_then(|id| few.with_colour(id, *colour)).ok_or("The old console shows that colour like another one that is here")
            }
            Edit::Remove(n) => id(n).and_then(|id| few.without(id)).ok_or("It keeps at least one colour"),
            Edit::Move(n, to) => id(n).and_then(|id| few.with_moved(id, *to)).ok_or("It is there already"),
        }
    }

    /// For the palette of the drawing.
    fn of_plain(&self, list: &[[u8; 3]]) -> Result<Vec<[u8; 3]>, &'static str> {
        let mut new = list.to_vec();
        match self {
            Edit::All(all) => new.clone_from(all),
            Edit::Add(colour) if list.contains(colour) => return Err("That colour is already in the palette"),
            Edit::Add(colour) => new.push(*colour),
            Edit::Change(n, colour) => new.get_mut(*n).into_iter().for_each(|own| *own = *colour),
            Edit::Remove(n) if *n < new.len() => _ = new.remove(*n),
            Edit::Move(n, to) if *n.max(to) < new.len() => {
                let own = new.remove(*n);
                new.insert(*to, own);
            }
            Edit::Remove(_) | Edit::Move(..) => {}
        }
        Ok(new)
    }
}

/// The palette of a drawing as it was, for undo.
pub(crate) struct PaletteWas(pub Vec<[u8; 3]>);

/// A colour that is dragged in the picker: it becomes one step when the button is let go.
pub(crate) enum Waits {
    /// The palette of the drawing of this canvas was so.
    Drawing(Place, Vec<[u8; 3]>),
    /// This node gets these colours. The canvas shows them then.
    Node(Place, Vec<Own>),
}

/// The colours that the panel lists.
#[derive(Default)]
pub(crate) struct Listed {
    pub colours: Vec<[u8; 3]>,
    /// The canvas has only these.
    pub is_few: bool,
    pub machine: Option<&'static Machine>,
    /// What the node is called that they come from.
    pub node: Option<&'static str>,
}

impl Paint {
    /// The node that the colours of a canvas come from.
    fn palette_node(&self, canvas: Place, kiln: &Requests) -> Option<Place> {
        let mut place = self.layers(canvas)?.palette.as_ref()?.from.place;
        // A wire can go round corners, and nothing can lead into itself.
        while let Some(node) = kiln.boards()?.get(&place.document)?.nodes.get(&place.item.id()).filter(|node| node.kind == REROUTE) {
            place = match node.takes.values().next()? {
                Took::One(from) => from.place,
                Took::Many(all) => all.first()?.1.place,
            };
        }
        Some(place)
    }

    pub(crate) fn listed(&self, canvas: Place, kiln: &Requests) -> Listed {
        let plain = || self.drawings.get(&canvas.document).map(|rest| rest.drawing.palette.clone()).unwrap_or_default();
        let Some(few) = self.layers(canvas).and_then(|layers| layers.colours()) else {
            return Listed { colours: plain(), ..Listed::default() };
        };
        let node = self.palette_node(canvas, kiln);
        let kind = node.and_then(|place| kinds().get(&kiln.boards()?.get(&place.document)?.nodes.get(&place.item.id())?.kind));
        // What is being dragged is not in the node yet.
        let soon = |own: &Own| match &self.palette_waits {
            Some((_, Waits::Node(place, list))) if Some(*place) == node => {
                list.iter().find(|other| other.id == own.id).unwrap_or(own).colour
            }
            _ => own.colour,
        };
        Listed {
            colours: few.list().iter().map(soon).collect(),
            is_few: true,
            machine: few.machine(),
            node: kind.map(|kind| kind.name).or_else(|| self.layers(canvas)?.palette.as_ref().map(|_| "joined")),
        }
    }

    /// The nodes of a drawing that give colours now, each with its name.
    pub(crate) fn palettes_of_nodes(&self, document: Id, kiln: &Requests) -> Vec<(String, Vec<[u8; 3]>)> {
        let (Some(follow), Some(board)) = (kiln.follow, kiln.boards().and_then(|boards| boards.get(&document))) else { return vec![] };
        let of = |id: &Id| {
            let place = Place::node(document, *id);
            let colours: Vec<[u8; 3]> = palette_of(follow, place)?.0.iter().map(|own| own.colour).collect();
            (!colours.is_empty()).then(|| (kiln.name(place).unwrap_or_default(), colours))
        };
        board.nodes.iter().filter(|(_, node)| node.kind != REROUTE).filter_map(|(id, _)| of(id)).collect()
    }

    /// Changes the palette that the panel lists. While a button is down in the window `held`, the change is no step yet.
    pub(crate) fn edit_palette(&mut self, canvas: Place, edit: &Edit, held: Option<ViewportId>, kiln: &mut Requests) {
        if let Err(why) = self.try_edit_palette(canvas, edit, held, kiln) {
            kiln.say(Level::Info, why);
        }
        self.give_steps(canvas, kiln);
    }

    fn try_edit_palette(&mut self, canvas: Place, edit: &Edit, held: Option<ViewportId>, kiln: &mut Requests) -> Result<(), String> {
        let few = self.layers(canvas).and_then(|layers| Some((layers.colours()?.clone(), layers.palette.is_some())));
        match few {
            Some((_, true)) => self.edit_in_node(canvas, edit, held, kiln),
            Some((few, _)) => {
                let to = edit.of_few(&few)?;
                self.end_open(canvas, kiln);
                let Some(sheets) = self.canvases.get_mut(&canvas) else { return Ok(()) };
                let becomes = few.changes(&to);
                sheets.slides = held;
                sheets.painting.change(held.is_none(), |layers| layers.set_colours(Some(to))).ok_or("Finish the stroke first")?;
                self.recolour_kit(&becomes);
                Ok(())
            }
            None => {
                let Some(rest) = self.drawings.get_mut(&canvas.document) else { return Ok(()) };
                let new = edit.of_plain(&rest.drawing.palette)?;
                if new != rest.drawing.palette {
                    let was = std::mem::replace(&mut rest.drawing.palette, new);
                    match (&self.palette_waits, held) {
                        (Some((_, Waits::Drawing(..))), Some(_)) => {}
                        (_, Some(window)) => self.palette_waits = Some((window, Waits::Drawing(canvas, was))),
                        (_, None) => palette_step(canvas, edit.name(), was, kiln),
                    }
                }
                Ok(())
            }
        }
    }

    /// The colours come by a wire, so the node changes, and everything that uses it follows.
    fn edit_in_node(&mut self, canvas: Place, edit: &Edit, held: Option<ViewportId>, kiln: &mut Requests) -> Result<(), String> {
        let place = self.palette_node(canvas, kiln).ok_or("The wire of its palette brings nothing now: cut it first")?;
        let boards = kiln.boards().ok_or("The boards are not there yet")?;
        let node = boards.get(&place.document).and_then(|board| board.nodes.get(&place.item.id())).ok_or("Its palette is gone")?;
        let kind = kinds().get(&node.kind).ok_or("This Kiln does not know the node that these colours come from")?;
        if kind.key != PALETTE_KIND {
            return Err(match kind.setting(COLOURS) {
                Some(_) => format!("Change these colours in the node “{}” itself", kind.name),
                None => format!("The node “{}” makes these colours: change what goes into it, or cut its wire first", kind.name),
            });
        }
        let waits = match &self.palette_waits {
            Some((_, Waits::Node(of, list))) if *of == place => list.clone(),
            _ => vec![],
        };
        let kept = if waits.is_empty() { kept(kind, node) } else { waits };
        let given = || kiln.follow.and_then(|follow| palette_of(follow, place)).map_or(vec![], |palette| palette.0.to_vec());
        let list = if kept.is_empty() { given() } else { kept };
        // The panel lists those of the canvas, which can have some more at the end that the picture still uses.
        let few = FewColours::from_list(&list, None).ok_or("The palette is empty: add colours to its node first")?;
        let last = match edit {
            Edit::Change(n, _) | Edit::Remove(n) => *n,
            Edit::Move(n, to) => *n.max(to),
            Edit::All(_) | Edit::Add(_) => 0,
        };
        if last >= few.list().len() {
            return Err("The palette no longer has this colour, and only the picture still does".into());
        }
        let new = edit.of_few(&few)?.list().to_vec();
        self.palette_waits = Some((held.unwrap_or(ViewportId::ROOT), Waits::Node(place, new)));
        if held.is_none() {
            self.settle_palette(kiln);
        }
        Ok(())
    }

    /// A colour that was dragged is let go.
    pub(crate) fn settle_palette(&mut self, kiln: &mut Requests) {
        match self.palette_waits.take().map(|(_, waits)| waits) {
            Some(Waits::Drawing(canvas, was)) => palette_step(canvas, "Change a colour", was, kiln),
            Some(Waits::Node(place, list)) => {
                kiln.change("Change the palette", move |whole| whole.set(place, COLOURS, keeping(&list)).unwrap_or_default());
            }
            None => {}
        }
    }

    /// Lets a canvas have only some colours, or any again.
    pub(crate) fn set_few(&mut self, canvas: Place, how: Few, kiln: &mut Requests) {
        if let Err(why) = self.try_set_few(canvas, how, kiln) {
            kiln.say(Level::Info, why);
        }
        self.give_steps(canvas, kiln);
    }

    fn try_set_few(&mut self, canvas: Place, how: Few, kiln: &mut Requests) -> Result<(), String> {
        self.end_open(canvas, kiln);
        let palette = self.drawings.get(&canvas.document).map(|rest| rest.drawing.palette.clone()).unwrap_or_default();
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return Ok(()) };
        let layers = sheets.painting.layers();
        if let Some(wired) = &layers.palette {
            if how != Few::Any {
                return Err(format!(
                    "Its colours come by a wire from “{}”: cut that first",
                    kiln.name(wired.from.place).unwrap_or_default()
                ));
            }
            let to = To { place: canvas, dot: Dot::new(PALETTE_WIRE) };
            kiln.change("Cut the wire of the palette", move |whole| whole.cut(&to));
            return Ok(());
        }
        let few = match how {
            Few::Any => None,
            Few::Palette => Some(FewColours::new(&palette, None).ok_or("The palette is empty: add colours to it first")?),
            Few::Own => {
                let used: Vec<[u8; 3]> = layers.used_colours().into_iter().map(|(colour, _)| colour).collect();
                if used.len() > MOST {
                    return Err(format!("The picture has more than {MOST} colours: extract a palette from it first"));
                }
                Some(FewColours::new(&used, None).ok_or("Nothing is painted yet: pick With this palette")?)
            }
            Few::Machine(machine) => Some(layers.colours_on(machine, &palette).ok_or("Nothing is painted yet, and the palette is empty")?),
        };
        sheets.painting.change(true, |layers| layers.set_colours(few)).ok_or("Finish the stroke first")?;
        Ok(())
    }

    /// Makes the main colours of the picture the palette. A canvas with few colours goes to the nearest of them.
    pub(crate) fn extract_palette(&mut self, canvas: Place, most: usize, kiln: &mut Requests) {
        self.end_open(canvas, kiln);
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return };
        let picture = sheets.all();
        let found = kiln_base::colour::main_colours(picture.read(picture.area()).as_flattened(), most);
        // A large plain area gives the same colour several times.
        let Some(list) = FewColours::new(&found, None) else { return kiln.say(Level::Info, "Nothing is painted yet") };
        let layers = sheets.painting.layers();
        let own = layers.colours().filter(|_| layers.palette.is_none()).map(|few| FewColours::new(&found, few.machine()));
        match own {
            Some(few) => _ = sheets.painting.change(true, |layers| layers.set_colours(few)),
            None => {
                let all = list.list().iter().map(|own| own.colour).collect();
                return self.edit_palette(canvas, &Edit::All(all), None, kiln);
            }
        }
        self.give_steps(canvas, kiln);
    }

    /// The colours that the user paints with go along when the palette changes them.
    fn recolour_kit(&mut self, changes: &[[[u8; 3]; 2]]) {
        let becomes = |colour: [u8; 3]| changes.iter().find(|[was, _]| *was == colour).map_or(colour, |[_, now]| *now);
        self.kit.colours = self.kit.colours.map(|colour| colour.map(becomes));
    }
}

/// Which colours a canvas is to have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Few {
    Any,
    /// Those of the palette of the drawing.
    Palette,
    /// Those that its picture has.
    Own,
    /// What an old console can show of it.
    Machine(&'static Machine),
}

fn palette_step(canvas: Place, name: &str, was: Vec<[u8; 3]>, kiln: &mut Requests) {
    let bytes = was.len() * size_of::<[u8; 3]>();
    kiln.did(canvas, name, Box::new(PaletteWas(was)), bytes);
}
