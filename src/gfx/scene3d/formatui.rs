use super::*;

pub(super) const OTHER_FORMATS: [(&str, &str, &str); 5] = [
    ("obj", "OBJ with materials", "Points, faces and UVs, with a material file and the pictures"),
    ("stl", "STL for 3D printing", "Triangles only, Z up"),
    ("ply", "PLY with vertex colours", "Points, faces and painted colours, Z up"),
    ("usdc", "USD", "Written through the free program Blender"),
    ("abc", "Alembic", "Written through the free program Blender"),
];

/// The formats Kiln writes itself.
pub(super) fn without_blender(kind: &str) -> bool {
    matches!(kind, "obj" | "stl" | "ply")
}

type Job = std::sync::mpsc::Receiver<anyhow::Result<String>>;

#[derive(Default)]
pub struct FormatState {
    want: Option<&'static str>,
    job: Option<Job>,
}

pub(super) fn write_format(scene: &BuildScene, shared: &Shared, kind: &str, folder: &std::path::Path) -> anyhow::Result<String> {
    let stem = glb::slug(&scene.name);
    let put = |name: String, bytes: &[u8]| -> anyhow::Result<String> {
        Ok(crate::util::files::save_file(folder.join(&name), bytes).map(|()| name)?)
    };
    if formats::triangles_of(scene).is_empty() {
        return Err(anyhow::anyhow!("There is nothing visible with faces to export"));
    }
    match kind {
        "obj" => {
            let out = formats::obj_out(scene, shared, &format!("{stem}.mtl"));
            put(format!("{stem}.mtl"), out.mtl.as_bytes())?;
            for (file, bytes) in &out.pictures {
                put(file.clone(), bytes)?;
            }
            put(format!("{stem}.obj"), out.obj.as_bytes())
        }
        "stl" => put(format!("{stem}.stl"), &formats::stl_out(scene, 1.0)),
        "ply" => put(format!("{stem}.ply"), &formats::ply_out(scene)),
        _ => Err(anyhow::anyhow!("Unknown format {kind}")),
    }
}

impl BuildTab {
    pub(super) fn ask_format_export(&mut self, kind: &'static str) {
        if self.formats.job.is_some() {
            crate::modules::notify_brief("Still writing the last export");
            return;
        }
        if !without_blender(kind) && !crate::platform::blender::ui::require("Exporting this format") {
            return;
        }
        self.formats.want = Some(kind);
        crate::ui::files::export_folder("model_format", || crate::ui::files::Dialog::new().set_title("Choose a folder to export into"));
    }

    pub(super) fn poll_format_export(&mut self, ctx: &egui::Context, scene: &BuildScene, shared: &Shared) {
        if let Some(folder) = crate::ui::files::take("model_format") {
            if let Some(kind) = self.formats.want.take() {
                if without_blender(kind) {
                    match write_format(scene, shared, kind, &folder) {
                        Ok(name) => crate::modules::notify_brief(format!("Wrote {name} to {}", folder.display())),
                        Err(e) => crate::modules::notify_brief(format!("Export failed: {e}")),
                    }
                } else {
                    match glb::export_glb_plain(scene, shared) {
                        Ok(bytes) => {
                            let to = folder.join(format!("{}.{kind}", glb::slug(&scene.name)));
                            let (tx, rx) = std::sync::mpsc::channel();
                            std::thread::spawn(move || {
                                let _ = tx.send(formats::convert_out(&bytes, &to).map(|()| to.display().to_string()));
                            });
                            self.formats.job = Some(rx);
                            crate::modules::notify_brief("Converting…");
                        }
                        Err(e) => crate::modules::notify_brief(format!("Export failed: {e}")),
                    }
                }
            }
        }
        if let Some(job) = &self.formats.job {
            match job.try_recv() {
                Ok(done) => {
                    self.formats.job = None;
                    match done {
                        Ok(path) => crate::modules::notify_brief(format!("Wrote {path}")),
                        Err(e) => crate::modules::notify_brief(format!("Export failed: {e}")),
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.formats.job = None;
                    crate::modules::notify_brief("The export stopped unexpectedly");
                }
            }
        }
    }
}
