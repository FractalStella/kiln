//! A card without a window, and small pictures to mix on it.
#![allow(dead_code, reason = "each test file uses some of it")]

use std::pin::pin;
use std::sync::LazyLock;
use std::task::{Context, Poll, Waker};

use kiln_base::blend::{Blend, BlendSpace, CLEAR, Paint, mix};
use kiln_gpu::{Card, Look, Mixer, Picture, Step, What};
use wgpu::{Backends, DeviceDescriptor, Instance, InstanceDescriptor, RequestAdapterOptions};

/// How many pixels the small pictures have across and down.
pub const SIDE: u32 = 32;
pub const SIZE: [u32; 2] = [SIDE; 2];

/// The card of this computer. A computer without one draws with its processor, which these tests are fine with.
pub fn card() -> &'static Card {
    static CARD: LazyLock<Card> = LazyLock::new(|| {
        let instance = Instance::new(InstanceDescriptor {
            backends: Backends::PRIMARY | Backends::GL,
            ..InstanceDescriptor::new_without_display_handle()
        });
        let adapter =
            wait(instance.request_adapter(&RequestAdapterOptions::default())).expect("no graphics card, and nothing that stands for one");
        let wanted = DeviceDescriptor { required_limits: adapter.limits(), ..Default::default() };
        let (device, queue) = wait(adapter.request_device(&wanted)).expect("the graphics card is there but does not answer");
        Card { device, queue }
    });
    &CARD
}

/// Waits for an answer of the card.
fn wait<T>(answer: impl Future<Output = T>) -> T {
    let mut answer = pin!(answer);
    loop {
        if let Poll::Ready(answer) = answer.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            return answer;
        }
        std::thread::yield_now();
    }
}

/// Pixels of a small picture, each made from its place.
pub fn pixels(f: impl Fn(u8, u8) -> [u8; 4]) -> Vec<[u8; 4]> {
    (0..SIDE as u8).flat_map(|y| (0..SIDE as u8).map(move |x| (x, y))).map(|(x, y)| f(x, y)).collect()
}

/// Many colours, some of them partly clear or all clear.
pub fn lower() -> Vec<[u8; 4]> {
    pixels(|x, y| [x * 8, y * 8, 255 - x * 4 - y * 3, [255, 255, 180, 0][usize::from(y / 2 % 4)]])
}

/// Other colours, which meet those of [`lower`] in many ways.
pub fn upper() -> Vec<[u8; 4]> {
    pixels(|x, y| [255 - y * 7, x * 5 + y * 2, x * 8, [255, 128, 0, 60][usize::from(x / 2 % 4)]])
}

/// Puts pixels on the card.
pub fn send(pixels: &[[u8; 4]]) -> Picture {
    let picture = Picture::colour(card(), SIZE);
    picture.write(card(), [0, 0], SIZE, pixels.as_flattened());
    picture
}

/// Puts a mask on the card: a byte for each pixel.
pub fn send_grey(pixels: &[u8]) -> Picture {
    let picture = Picture::grey(card(), SIZE);
    picture.write(card(), [0, 0], SIZE, pixels);
    picture
}

/// A picture as it is, with nothing special.
pub const PLAIN: Look = Look { opacity: 1.0, blend: Blend::Normal, tint: None, mask: None, cut: None, bend: None };

/// Lays a small picture over the canvas from its first corner.
pub fn draw<'a>(picture: &'a Picture, look: Look<'a>) -> Step<'a> {
    Step::Draw(What::Picture(picture, [0, 0]), look)
}

/// What the card makes of these steps.
pub fn mixed(space: BlendSpace, steps: &[Step]) -> Vec<[u8; 4]> {
    let mut mixer = Mixer::new(card());
    mixer.mix(SIZE, space, steps, None);
    read(&mixer)
}

/// The picture of a mixer.
pub fn read(mixer: &Mixer) -> Vec<[u8; 4]> {
    let pixels = mixer.shown().expect("nothing was mixed").read(card()).expect("the card gives no pixels");
    pixels.as_chunks().0.to_vec()
}

/// What the processor makes of it: `f` gets the number of each pixel and its place.
pub fn by_processor(space: BlendSpace, f: impl Fn(usize, [i32; 2]) -> Paint) -> Vec<[u8; 4]> {
    let side = SIDE as usize;
    (0..side * side).map(|n| space.encode_pixel(f(n, [(n % side) as i32, (n / side) as i32]))).collect()
}

/// Two pictures over each other by the processor, for [`by_processor`].
pub fn over(space: BlendSpace, under: [u8; 4], top: [u8; 4], opacity: f32, blend: Blend, at: [i32; 2]) -> Paint {
    mix(mix(CLEAR, space.decode_pixel(under), 1.0, Blend::Normal, at), space.decode_pixel(top), opacity, blend, at)
}

/// Fails when more than `few` pixels differ by more than two steps of colour. The card multiplies colours by their opacity,
/// so that is done here to those of the processor.
pub fn assert_same(name: &str, card: &[[u8; 4]], processor: &[[u8; 4]], few: usize) {
    let far = |(card, processor): &(&[u8; 4], &[u8; 4])| {
        let [r, g, b, a] = **processor;
        let times = |v: u8| (u32::from(v) * u32::from(a) + 127) / 255;
        card.iter().zip([times(r), times(g), times(b), u32::from(a)]).any(|(a, b)| u32::from(*a).abs_diff(b) > 2)
    };
    let wrong: Vec<_> = card.iter().zip(processor).enumerate().filter(|(_, pair)| far(pair)).collect();
    assert!(wrong.len() <= few, "{name}: {} pixels differ, such as {:?}", wrong.len(), wrong.first());
}
