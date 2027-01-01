//! The graphics card, and the pictures that are kept on it.

use std::sync::mpsc;

use wgpu::{
    BufferDescriptor, BufferUsages, COPY_BYTES_PER_ROW_ALIGNMENT, Device, Extent3d, MapMode, Origin3d, PollType, Queue,
    TexelCopyBufferInfo, TexelCopyBufferLayout, TexelCopyTextureInfo, Texture, TextureAspect, TextureDescriptor, TextureDimension,
    TextureFormat, TextureUsages, TextureView,
};

/// The graphics card that Kiln's window draws with.
#[derive(Clone, Debug)]
pub struct Card {
    pub device: Device,
    pub queue: Queue,
}

/// A picture on the card.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub(crate) texture: Texture,
    pub(crate) view: TextureView,
}

impl Card {
    /// The most pixels across or down that a picture can have on this card.
    pub fn largest(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }

    /// An empty picture that is drawn into.
    pub(crate) fn target(&self, size: [u32; 2], format: TextureFormat) -> Picture {
        self.make(size, format, TextureUsages::RENDER_ATTACHMENT)
    }

    /// An empty picture, for what `usage` says besides being read and written.
    fn make(&self, [width, height]: [u32; 2], format: TextureFormat, usage: TextureUsages) -> Picture {
        let texture = self.device.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: usage | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Picture { texture, view }
    }
}

impl Picture {
    /// An empty picture in colour. Its pixels are red, green, blue and opacity, a byte each.
    pub fn colour(card: &Card, size: [u32; 2]) -> Picture {
        card.make(size, TextureFormat::Rgba8Unorm, TextureUsages::empty())
    }

    /// An empty picture with one byte for each pixel, such as a mask.
    pub fn grey(card: &Card, size: [u32; 2]) -> Picture {
        card.make(size, TextureFormat::R8Unorm, TextureUsages::empty())
    }

    /// How many pixels it has across and down.
    pub fn size(&self) -> [u32; 2] {
        [self.texture.width(), self.texture.height()]
    }

    /// What egui needs to show it.
    pub fn view(&self) -> &TextureView {
        &self.view
    }

    /// The memory it takes on the card, in bytes.
    pub fn bytes(&self) -> u64 {
        u64::from(self.texture.width()) * u64::from(self.texture.height()) * u64::from(self.pixel())
    }

    /// Writes `pixels`, which are `size` pixels across and down, with their first one at `at`.
    pub fn write(&self, card: &Card, at: [u32; 2], size: [u32; 2], pixels: &[u8]) {
        if size.contains(&0) {
            return;
        }
        card.queue.write_texture(
            TexelCopyTextureInfo { origin: Origin3d { x: at[0], y: at[1], z: 0 }, ..self.texture.as_image_copy() },
            pixels,
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0] * self.pixel()), rows_per_image: None },
            Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        );
    }

    /// Reads its pixels back, or says why the card did not give them. It waits for the card, so not for every frame.
    pub fn read(&self, card: &Card) -> Result<Vec<u8>, String> {
        let ([width, height], pixel) = (self.size(), self.pixel());
        // The card only writes rows of certain lengths: each gets some bytes too many, which are taken out below.
        let row = (width * pixel).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = card.device.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(row) * u64::from(height),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut work = card.device.create_command_encoder(&Default::default());
        work.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
            },
            self.texture.size(),
        );
        card.queue.submit([work.finish()]);

        let (tell, told) = mpsc::channel();
        buffer.slice(..).map_async(MapMode::Read, move |result| {
            // Nobody waits for it only when the wait below failed, and then that is what is told.
            let _ = tell.send(result);
        });
        card.device.poll(PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        told.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
        let bytes = buffer.slice(..).get_mapped_range().map_err(|e| e.to_string())?;
        Ok(bytes.chunks_exact(row as usize).flat_map(|line| &line[..(width * pixel) as usize]).copied().collect())
    }

    /// Copies a part of another picture of the same kind, as part of other work.
    pub(crate) fn copy_from(&self, work: &mut wgpu::CommandEncoder, from: &Picture, from_at: [u32; 2], to: [u32; 2], size: [u32; 2]) {
        let place = |picture: &Picture, [x, y]: [u32; 2]| (picture.texture.clone(), Origin3d { x, y, z: 0 });
        let ((from, from_at), (into, at)) = (place(from, from_at), place(self, to));
        let info = |texture, origin| TexelCopyTextureInfo { texture, mip_level: 0, origin, aspect: TextureAspect::All };
        let size = Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 };
        work.copy_texture_to_texture(info(&from, from_at), info(&into, at), size);
    }

    /// How many bytes one pixel has.
    fn pixel(&self) -> u32 {
        // Only formats with depth or with blocks of pixels have no answer, and no picture here has one of those.
        self.texture.format().block_copy_size(None).unwrap_or(4)
    }
}
