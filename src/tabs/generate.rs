use super::*;
pub fn new(_gpu: &Gpu, _rs: &egui_wgpu::RenderState) -> Box<dyn Tab> { Box::new(Placeholder { id: "generate", title: "GENERATE" }) }
