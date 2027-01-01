//! Lays pictures over each other, from the lowest to the highest: with blend modes, masks, corrections and groups that are
//! mixed by themselves first. `mixer.wgsl` is the part that runs on the card.

use bytemuck::{Pod, Zeroable};
use kiln_base::blend::{Blend, BlendSpace};
use kiln_base::correct::Map;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingResource,
    BindingType, Buffer, BufferBindingType, BufferUsages, Color, ColorTargetState, ColorWrites, CommandEncoder, FragmentState, IndexFormat,
    LoadOp, Operations, PipelineLayout, PipelineLayoutDescriptor, RenderPass, RenderPassColorAttachment, RenderPassDescriptor,
    RenderPipeline, RenderPipelineDescriptor, ShaderModule, ShaderStages, StoreOp, TextureFormat, TextureSampleType, TextureView,
    TextureViewDimension, VertexBufferLayout, VertexState, VertexStepMode, include_wgsl, vertex_attr_array,
};

use crate::{Card, Picture};

/// One thing to lay over what is there.
#[derive(Debug)]
pub enum Step<'a> {
    Draw(What<'a>, Look<'a>),
    /// These are mixed with each other first, and the result is laid over like one picture.
    Group(Vec<Step<'a>>, Look<'a>),
    /// These are mixed straight onto what is there, and that change shows as much as the opacity, the mask and the cut say.
    /// The rest of the look does not count.
    Through(Vec<Step<'a>>, Look<'a>),
}

/// What is laid over.
#[derive(Debug)]
pub enum What<'a> {
    /// A picture in colour, with its first pixel at this place on the canvas.
    Picture(&'a Picture, [i32; 2]),
    /// One colour everywhere.
    Colour([u8; 3]),
    /// No picture: the colours under it change.
    Correction(&'a Map),
}

/// How a picture is laid over what is there.
#[derive(Clone, Copy, Debug)]
pub struct Look<'a> {
    /// 0 to 1.
    pub opacity: f32,
    pub blend: Blend,
    /// Shown in this colour: dark parts take it, light parts fade to white.
    pub tint: Option<[u8; 3]>,
    pub mask: Option<Mask<'a>>,
    pub cut: Option<Cut<'a>>,
    /// Bends what a [`Step::Draw`] draws, and its mask with it.
    pub bend: Option<&'a Bend>,
}

impl Default for Look<'_> {
    /// As it is: all of it shows, laid over what is there.
    fn default() -> Self {
        Look { opacity: 1.0, blend: Blend::Normal, tint: None, mask: None, cut: None, bend: None }
    }
}

/// A grey picture that hides what it is dark over.
#[derive(Clone, Copy, Debug)]
pub struct Mask<'a> {
    pub picture: &'a Picture,
    pub at: [i32; 2],
    /// How much shows outside the picture, 0 to 1.
    pub outside: f32,
}

/// What cuts a picture to its own shape: it only shows where this has paint. It does not bend with the picture:
/// what is cut to a bent picture takes steps that draw that one bent.
#[derive(Clone, Copy, Debug)]
pub enum Cut<'a> {
    /// A picture in colour, with its first pixel at this place.
    Picture(&'a Picture, [i32; 2]),
    /// What these steps make by themselves.
    Steps(&'a [Step<'a>]),
}

/// A grid that bends a picture: the corners of its cells, row by row, where they go on the canvas.
#[derive(Clone, Debug, PartialEq)]
pub struct Bend {
    /// How many cells it has across and down.
    pub cells: [u32; 2],
    /// One more across and one more down than there are cells.
    pub corners: Vec<[f32; 2]>,
    /// Mixes the pixels beside each other where the picture is bent. Without it every pixel keeps a colour of the picture.
    pub smooth: bool,
}

/// A part of the canvas: left, top, right and bottom.
type Area = [u32; 4];

/// What is mixed has more steps of colour than a picture, so dark colours do not show steps.
const MIXED: TextureFormat = TextureFormat::Rgba16Float;
const SHOWN: TextureFormat = TextureFormat::Rgba8Unorm;
/// The side of the empty picture that is copied over a part to clear it.
const EMPTY_SIDE: u32 = 256;

/// The flags of `mixer.wgsl`.
mod flag {
    pub const MASK: u32 = 1;
    pub const CUT: u32 = 2;
    pub const TINT: u32 = 4;
    pub const LINEAR: u32 = 8;
    pub const CORRECTION: u32 = 16;
    pub const SMOOTH: u32 = 32;
    pub const GROUP: u32 = 64;
    pub const THROUGH: u32 = 128;
}

/// `Uniform` in `mixer.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Uniform {
    place: [f32; 4],
    mask: [f32; 4],
    cut: [f32; 4],
    tint: [f32; 4],
    correction: [[f32; 4]; 3],
    canvas: [f32; 2],
    opacity: f32,
    mask_outside: f32,
    blend: u32,
    flags: u32,
    kind: u32,
    unused: u32,
}

/// What a group is mixed in.
struct Level {
    mixed: Picture,
    /// A copy of it, for the next step to read: a picture cannot be read while it is drawn into.
    under: Picture,
}

/// Lays pictures over each other. It keeps what it mixed, so that only the part that changed is mixed again.
pub struct Mixer {
    card: Card,
    inputs: BindGroupLayout,
    mixes: RenderPipeline,
    shows: RenderPipeline,
    /// Stands for a picture that a step does not have.
    nothing: Picture,
    empty: Picture,
    /// The canvas first, then one for each group inside another.
    levels: Vec<Level>,
    shown: Option<Picture>,
}

impl Mixer {
    /// Prepares the card. This takes a moment, so a mixer is kept.
    pub fn new(card: &Card) -> Mixer {
        let device = &card.device;
        let shader = device.create_shader_module(include_wgsl!("mixer.wgsl"));
        let entry = |binding, ty| BindGroupLayoutEntry { binding, visibility: ShaderStages::VERTEX_FRAGMENT, ty, count: None };
        let picture = BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable: false },
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        };
        let uniform = BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
        let inputs = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("mixer"),
            entries: &[entry(0, uniform), entry(1, picture), entry(2, picture), entry(3, picture), entry(4, picture)],
        });
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("mixer"),
            bind_group_layouts: &[Some(&inputs)],
            immediate_size: 0,
        });
        let corner = VertexBufferLayout {
            array_stride: size_of::<Corner>() as u64,
            step_mode: VertexStepMode::Vertex,
            attributes: &vertex_attr_array![0 => Float32x2, 1 => Float32x2],
        };
        Mixer {
            card: card.clone(),
            mixes: pipeline(card, &layout, &shader, ["corner", "mixed"], &[Some(corner)], MIXED),
            shows: pipeline(card, &layout, &shader, ["everywhere", "shown"], &[], SHOWN),
            inputs,
            nothing: Picture::colour(card, [1, 1]),
            empty: card.target([EMPTY_SIDE; 2], MIXED),
            levels: vec![],
            shown: None,
        }
    }

    /// The memory on the card that it takes to mix these steps, in bytes, without the pictures themselves.
    pub fn bytes_for(size: [u32; 2], steps: &[Step]) -> u64 {
        // Each level has two pictures of 8 bytes for each pixel, and what is shown has 4.
        u64::from(size[0]) * u64::from(size[1]) * (16 * depth(steps) as u64 + 4)
    }

    /// The picture that was mixed last, with its colours multiplied by their opacity. It is another one after the size of the
    /// canvas changed.
    pub fn shown(&self) -> Option<&Picture> {
        self.shown.as_ref()
    }

    /// Lets go of the memory on the card. The next picture is mixed from nothing.
    pub fn rest(&mut self) {
        self.levels.clear();
        self.shown = None;
    }

    /// Mixes the steps, from the lowest to the highest, on a canvas of this size. With `area` (left, top, right, bottom) only
    /// that part is mixed again and the rest stays as it was: nothing may have changed there. The size must be 1 or more, and
    /// not over [`Card::largest`].
    pub fn mix(&mut self, size: [u32; 2], space: BlendSpace, steps: &[Step], area: Option<Area>) {
        let whole = [0, 0, size[0], size[1]];
        if self.shown.as_ref().is_none_or(|shown| shown.size() != size) {
            self.rest();
        }
        let area = if self.shown.is_some() { area.map_or(Some(whole), |area| meet(area, whole)) } else { Some(whole) };
        let Some(area) = area else { return };
        let depth = depth(steps);
        if area == whole {
            self.levels.truncate(depth);
        }
        while self.levels.len() < depth {
            self.levels.push(Level { mixed: self.card.target(size, MIXED), under: self.card.target(size, MIXED) });
        }
        let shown = self.shown.take().unwrap_or_else(|| self.card.target(size, SHOWN));

        let mut job = Job { mixer: self, work: self.card.device.create_command_encoder(&Default::default()), size, space, area };
        job.level(0, steps);
        job.show(&shown);
        let work = job.work.finish();
        self.card.queue.submit([work]);
        self.shown = Some(shown);
    }
}

/// How many levels these steps need: one, and more for groups and for steps that cut, which are mixed by themselves.
fn depth(steps: &[Step]) -> usize {
    let under = |step: &Step| {
        let (inside, look) = match step {
            Step::Draw(_, look) => (0, look),
            Step::Group(steps, look) | Step::Through(steps, look) => (depth(steps), look),
        };
        // What cuts a group is mixed while the group waits in its own level.
        let waits = usize::from(inside > 0);
        inside.max(if let Some(Cut::Steps(steps)) = look.cut { waits + depth(steps) } else { 0 })
    };
    1 + steps.iter().map(under).max().unwrap_or(0)
}

/// The part that two areas share, if there is one.
fn meet(a: Area, b: Area) -> Option<Area> {
    let both = [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])];
    (both[0] < both[2] && both[1] < both[3]).then_some(both)
}

/// A corner of a cell: where it goes on the canvas, and where it is in the picture.
type Corner = [[f32; 2]; 2];

/// A program for the card, with its two functions in the shader.
fn pipeline(
    card: &Card,
    layout: &PipelineLayout,
    shader: &ShaderModule,
    [vertex, fragment]: [&str; 2],
    buffers: &[Option<VertexBufferLayout>],
    format: TextureFormat,
) -> RenderPipeline {
    card.device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(fragment),
        layout: Some(layout),
        vertex: VertexState { module: shader, entry_point: Some(vertex), compilation_options: Default::default(), buffers },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module: shader,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Mixing one picture.
struct Job<'a> {
    mixer: &'a Mixer,
    work: CommandEncoder,
    size: [u32; 2],
    space: BlendSpace,
    area: Area,
}

impl Job<'_> {
    /// Mixes the steps in a level, which is cleared first.
    fn level(&mut self, level: usize, steps: &[Step]) {
        self.clear(&self.mixer.levels[level].mixed);
        self.steps(level, steps);
    }

    /// Mixes the steps over what is in a level.
    fn steps(&mut self, level: usize, steps: &[Step]) {
        for step in steps {
            // Nothing is drawn for a step, nor for a whole group, that is outside the area.
            let Some(area) = self.reach(step).and_then(|reach| meet(reach, self.area)) else { continue };
            let group = [0, 0];
            match step {
                Step::Draw(what, look) => self.lay(level, what, look, area, 0),
                Step::Group(steps, look) => {
                    self.level(level + 1, steps);
                    self.lay(level, &What::Picture(&self.mixer.levels[level + 1].mixed, group), look, area, flag::GROUP);
                }
                Step::Through(steps, look) => {
                    self.copy(&self.mixer.levels[level].mixed, &self.mixer.levels[level + 1].mixed, self.area);
                    self.steps(level + 1, steps);
                    self.lay(level, &What::Picture(&self.mixer.levels[level + 1].mixed, group), look, area, flag::THROUGH);
                }
            }
        }
    }

    /// The part of the canvas that a step can change.
    fn reach(&self, step: &Step) -> Option<Area> {
        let whole = [0, 0, self.size[0], self.size[1]];
        match step {
            Step::Group(steps, _) | Step::Through(steps, _) => steps
                .iter()
                .filter_map(|step| self.reach(step))
                .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]),
            Step::Draw(_, Look { bend: Some(bend), .. }) => around(&bend.corners, whole),
            Step::Draw(What::Colour(_) | What::Correction(_), _) => Some(whole),
            Step::Draw(What::Picture(picture, at), _) => around(&flat(picture, *at), whole),
        }
    }

    /// Copies an area from one picture to another.
    fn copy(&mut self, from: &Picture, to: &Picture, [left, top, right, bottom]: Area) {
        to.copy_from(&mut self.work, from, [left, top], [left, top], [right - left, bottom - top]);
    }

    /// Lays one picture over what is in a level, inside `area`.
    fn lay(&mut self, level: usize, what: &What, look: &Look, area: Area, flags: u32) {
        let Level { mixed, under } = &self.mixer.levels[level];
        self.copy(mixed, under, area);

        let [width, height] = self.size.map(|v| v as f32);
        let canvas = [[0.0, 0.0], [width, 0.0], [0.0, height], [width, height]];
        let mut uniform = Uniform {
            place: [0.0, 0.0, width, height],
            canvas: [width, height],
            opacity: look.opacity.clamp(0.0, 1.0),
            blend: look.blend.index() as u32,
            flags,
            ..Default::default()
        };
        if self.space == BlendSpace::Linear {
            uniform.flags |= flag::LINEAR;
        }
        if let Some([r, g, b]) = look.tint {
            uniform.flags |= flag::TINT;
            uniform.tint = [r, g, b, 255].map(|v| f32::from(v) / 255.0);
        }
        if let Some(mask) = look.mask {
            uniform.flags |= flag::MASK;
            uniform.mask = place(mask.picture, mask.at);
            uniform.mask_outside = mask.outside;
        }
        let cut = look.cut.map(|cut| match cut {
            Cut::Picture(picture, at) => (picture, at),
            Cut::Steps(steps) => {
                // A group waits in the level above this one until it is laid over.
                let free = level + 1 + usize::from(flags & (flag::GROUP | flag::THROUGH) != 0);
                self.level(free, steps);
                (&self.mixer.levels[free].mixed, [0, 0])
            }
        });
        if let Some((picture, at)) = cut {
            uniform.flags |= flag::CUT;
            uniform.cut = place(picture, at);
        }

        let made;
        let (picture, corners) = match what {
            What::Picture(picture, at) => {
                uniform.place = place(picture, *at);
                // A group is never bent, as what is in it can be.
                let is_between = flags == 0 && look.bend.is_some_and(|bend| bend.smooth);
                uniform.flags |= if is_between { flag::SMOOTH } else { 0 };
                (*picture, flat(picture, *at))
            }
            What::Colour(colour) => {
                made = self.row(&[*colour]);
                (&made, canvas)
            }
            What::Correction(map) => {
                uniform.flags |= flag::CORRECTION;
                (uniform.kind, uniform.correction) = numbers(map);
                made = self.row(map.table().map_or(&[[0; 3]], |table| table));
                (&made, canvas)
            }
        };
        let ([across, down], corners) = match look.bend.filter(|_| flags == 0) {
            Some(bend) => (bend.cells, &bend.corners[..]),
            None => ([1, 1], &corners[..]),
        };
        // A grid whose corners do not fit its cells would read past its end.
        if corners.len() != ((across + 1) * (down + 1)) as usize || across == 0 || down == 0 {
            debug_assert!(false, "{across} x {down} cells with {} corners", corners.len());
            return;
        }
        let corners = self.corners([across, down], corners);
        let cells = self.cells([across, down]);
        let nothing = &self.mixer.nothing;
        let mask = look.mask.map_or(nothing, |mask| mask.picture);
        let cut = cut.map_or(nothing, |(picture, _)| picture);
        let inputs = self.inputs(uniform, [picture, mask, cut, under]);

        let mut pass = draw_into(&mut self.work, &mixed.view, LoadOp::Load);
        pass.set_scissor_rect(area[0], area[1], area[2] - area[0], area[3] - area[1]);
        pass.set_pipeline(&self.mixer.mixes);
        pass.set_bind_group(0, &inputs, &[]);
        pass.set_vertex_buffer(0, corners.slice(..));
        pass.set_index_buffer(cells.slice(..), IndexFormat::Uint32);
        pass.draw_indexed(0..across * down * 6, 0, 0..1);
    }

    /// Turns what was mixed into the picture that is shown.
    fn show(&mut self, shown: &Picture) {
        let nothing = &self.mixer.nothing;
        let flags = if self.space == BlendSpace::Linear { flag::LINEAR } else { 0 };
        let inputs = self.inputs(Uniform { flags, ..Default::default() }, [nothing, nothing, nothing, &self.mixer.levels[0].mixed]);
        let [left, top, right, bottom] = self.area;
        let mut pass = draw_into(&mut self.work, &shown.view, LoadOp::Load);
        pass.set_scissor_rect(left, top, right - left, bottom - top);
        pass.set_pipeline(&self.mixer.shows);
        pass.set_bind_group(0, &inputs, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Clears the area in a picture.
    fn clear(&mut self, picture: &Picture) {
        let [left, top, right, bottom] = self.area;
        if [right - left, bottom - top] == self.size {
            draw_into(&mut self.work, &picture.view, LoadOp::Clear(Color::TRANSPARENT));
            return;
        }
        // The card only clears whole pictures, so an empty one is copied over the area.
        for y in (top..bottom).step_by(EMPTY_SIDE as usize) {
            for x in (left..right).step_by(EMPTY_SIDE as usize) {
                let size = [(right - x).min(EMPTY_SIDE), (bottom - y).min(EMPTY_SIDE)];
                picture.copy_from(&mut self.work, &self.mixer.empty, [0, 0], [x, y], size);
            }
        }
    }

    /// Some colours as a picture of one row, such as the table of a correction.
    fn row(&self, colours: &[[u8; 3]]) -> Picture {
        let size = [colours.len() as u32, 1];
        let picture = Picture::colour(&self.mixer.card, size);
        let pixels: Vec<u8> = colours.iter().flat_map(|[r, g, b]| [*r, *g, *b, 255]).collect();
        picture.write(&self.mixer.card, [0, 0], size, &pixels);
        picture
    }

    /// The corners of a grid for the card, each with its place in the picture.
    fn corners(&self, [across, down]: [u32; 2], corners: &[[f32; 2]]) -> Buffer {
        let inside = (0..=down).flat_map(|y| (0..=across).map(move |x| [x as f32 / across as f32, y as f32 / down as f32]));
        let all: Vec<Corner> = corners.iter().zip(inside).map(|(at, inside)| [*at, inside]).collect();
        self.buffer(bytemuck::cast_slice(&all), BufferUsages::VERTEX)
    }

    /// The cells of a grid for the card: two triangles each, by the numbers of their corners.
    fn cells(&self, [across, down]: [u32; 2]) -> Buffer {
        let cell = |(x, y): (u32, u32)| {
            let first = y * (across + 1) + x;
            let below = first + across + 1;
            [first, below, first + 1, first + 1, below, below + 1]
        };
        let all: Vec<u32> = (0..down).flat_map(|y| (0..across).map(move |x| (x, y))).flat_map(cell).collect();
        self.buffer(bytemuck::cast_slice(&all), BufferUsages::INDEX)
    }

    /// Hands numbers to the card.
    fn buffer(&self, contents: &[u8], usage: BufferUsages) -> Buffer {
        self.mixer.card.device.create_buffer_init(&BufferInitDescriptor { label: None, contents, usage })
    }

    /// What the shader reads: the numbers, and the picture, its mask, what cuts it and what is under it.
    fn inputs(&self, uniform: Uniform, [picture, mask, cut, under]: [&Picture; 4]) -> BindGroup {
        let numbers = self.buffer(bytemuck::bytes_of(&uniform), BufferUsages::UNIFORM);
        self.mixer.card.device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &self.mixer.inputs,
            entries: &[
                BindGroupEntry { binding: 0, resource: numbers.as_entire_binding() },
                BindGroupEntry { binding: 1, resource: BindingResource::TextureView(&picture.view) },
                BindGroupEntry { binding: 2, resource: BindingResource::TextureView(&mask.view) },
                BindGroupEntry { binding: 3, resource: BindingResource::TextureView(&cut.view) },
                BindGroupEntry { binding: 4, resource: BindingResource::TextureView(&under.view) },
            ],
        })
    }
}

/// Starts to draw into a picture.
fn draw_into<'a>(work: &'a mut CommandEncoder, view: &TextureView, load: LoadOp<Color>) -> RenderPass<'a> {
    work.begin_render_pass(&RenderPassDescriptor {
        color_attachments: &[Some(RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: Operations { load, store: StoreOp::Store },
        })],
        ..Default::default()
    })
}

/// Where a picture is on the canvas: left, top, width and height.
fn place(picture: &Picture, [x, y]: [i32; 2]) -> [f32; 4] {
    let [width, height] = picture.size();
    [x as f32, y as f32, width as f32, height as f32]
}

/// The corners of a picture that is not bent.
fn flat(picture: &Picture, at: [i32; 2]) -> [[f32; 2]; 4] {
    let [x, y, width, height] = place(picture, at);
    [[x, y], [x + width, y], [x, y + height], [x + width, y + height]]
}

/// The whole pixels around some corners, as far as they are on the canvas.
fn around(corners: &[[f32; 2]], whole: Area) -> Option<Area> {
    let axis = |k: usize| corners.iter().map(move |corner| corner[k]);
    let low = |k| axis(k).fold(f32::MAX, f32::min).floor().max(0.0) as u32;
    let high = |k| axis(k).fold(0.0, f32::max).ceil() as u32;
    meet([low(0), low(1), high(0), high(1)], whole)
}

/// Which correction it is for the shader, and its numbers.
fn numbers(map: &Map) -> (u32, [[f32; 4]; 3]) {
    let on = |is_on: bool| f32::from(u8::from(is_on));
    match map {
        Map::Channels(_) => (0, [[0.0; 4]; 3]),
        Map::Light(_) => (1, [[0.0; 4]; 3]),
        Map::Hue { hue, vivid, bright, contrast, one_hue } => {
            (2, [[*hue, *vivid, *bright, *contrast], [on(*one_hue), 0.0, 0.0, 0.0], [0.0; 4]])
        }
        Map::Balance { push: [low, middle, high], keep_light } => {
            let tone = |[r, g, b]: [f32; 3], more| [r, g, b, more];
            (3, [tone(*low, on(*keep_light)), tone(*middle, 0.0), tone(*high, 0.0)])
        }
        Map::ByHue(_) => (4, [[0.0; 4]; 3]),
    }
}
