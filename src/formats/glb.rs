//! The parts of a .glb file (glTF 2.0 in one file) that everything which reads or writes one shares.
use anyhow::anyhow;
use serde_json::{Value, json};
use std::path::Path;

const MAGIC: &[u8; 4] = b"glTF";
/// The file's mark, version and length, then the length and the kind of its first part.
const HEAD: usize = 20;
/// What an accessor's numbers are.
pub const FLOAT: u32 = 5126;
pub const BYTE: u32 = 5121;
pub const SHORT: u32 = 5123;
pub const INT: u32 = 5125;
/// The use of a view that holds the corners of triangles.
const INDICES: u32 = 34963;

/// The numbers and pictures of a file, with the lists that say where each is.
#[derive(Default)]
pub struct Bin {
    data: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}
impl Bin {
    /// Bytes as they are, such as a picture. The answer is the number of their view.
    pub fn view(&mut self, bytes: &[u8]) -> usize {
        self.data.resize(self.data.len().next_multiple_of(4), 0);
        self.views.push(json!({"buffer": 0, "byteOffset": self.data.len(), "byteLength": bytes.len()}));
        self.data.extend_from_slice(bytes);
        self.views.len() - 1
    }
    /// `count` things of the glTF type `ty`, as numbers of one `kind`. The answer is the number of their accessor.
    pub fn numbers(&mut self, bytes: &[u8], kind: u32, count: usize, ty: &str) -> usize {
        let view = self.view(bytes);
        self.accessors.push(json!({"bufferView": view, "componentType": kind, "count": count, "type": ty}));
        self.accessors.len() - 1
    }
    /// `reach`: the lowest and the highest, which glTF asks of places and of times. Only as many of the three numbers
    /// are written as `ty` has.
    pub fn f32s(&mut self, v: &[f32], ty: &str, count: usize, reach: Option<([f32; 3], [f32; 3])>) -> usize {
        let at = self.numbers(bytemuck::cast_slice(v), FLOAT, count, ty);
        if let Some((low, high)) = reach {
            let used = match ty {
                "SCALAR" => 1,
                "VEC2" => 2,
                _ => 3,
            };
            self.accessors[at]["min"] = json!(low[..used]);
            self.accessors[at]["max"] = json!(high[..used]);
        }
        at
    }
    /// The corners of triangles, as numbers of points.
    pub fn indices(&mut self, v: &[u32]) -> usize {
        let at = self.numbers(bytemuck::cast_slice(v), INT, v.len(), "SCALAR");
        if let Some(view) = self.views.last_mut() {
            view["target"] = json!(INDICES);
        }
        at
    }
    /// The whole file. `root` says everything but where the numbers are.
    pub fn pack(self, mut root: Value) -> serde_json::Result<Vec<u8>> {
        let mut data = self.data;
        if !data.is_empty() {
            root["buffers"] = json!([{"byteLength": data.len()}]);
            root["bufferViews"] = Value::Array(self.views);
        }
        if !self.accessors.is_empty() {
            root["accessors"] = Value::Array(self.accessors);
        }
        data.resize(data.len().next_multiple_of(4), 0);
        let mut rest = vec![];
        if !data.is_empty() {
            rest.extend((data.len() as u32).to_le_bytes());
            rest.extend(b"BIN\0");
            rest.extend(data);
        }
        join(&root, &rest)
    }
}

/// A file of its JSON and all that comes after that, as `split` gives them.
pub fn join(root: &Value, rest: &[u8]) -> serde_json::Result<Vec<u8>> {
    let mut text = serde_json::to_vec(root)?;
    text.resize(text.len().next_multiple_of(4), b' ');
    let total = HEAD + text.len() + rest.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(MAGIC);
    out.extend(2u32.to_le_bytes());
    out.extend((total as u32).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(text);
    out.extend_from_slice(rest);
    Ok(out)
}
/// The JSON of a .glb file, and the bytes after it. None for anything else.
pub fn split(file: &[u8]) -> Option<(Value, &[u8])> {
    let length = json_length(file.first_chunk()?)?;
    let rest = &file[HEAD..];
    Some((serde_json::from_slice(rest.get(..length)?).ok()?, rest.get(length..)?))
}
/// How long the JSON is that follows the head of a .glb file. None when it is not one.
pub fn json_length(head: &[u8; HEAD]) -> Option<usize> {
    let length = [head[12], head[13], head[14], head[15]];
    head.starts_with(MAGIC).then(|| u32::from_le_bytes(length) as usize)
}
/// The JSON of a .glb or a .gltf file.
pub fn json_of(file: &[u8]) -> Option<Value> {
    if file.starts_with(MAGIC) { Some(split(file)?.0) } else { serde_json::from_slice(file).ok() }
}

/// What a glTF file names beside its JSON: bytes in the name itself, or a file. `base`: the folder of the file.
pub fn load_uri(uri: &str, base: Option<&Path>) -> anyhow::Result<Vec<u8>> {
    if let Some(rest) = uri.strip_prefix("data:") {
        let (_, data) = rest.split_once(',').ok_or_else(|| anyhow!("bad data uri"))?;
        return crate::util::text::unb64(data).ok_or_else(|| anyhow!("bad base64"));
    }
    let dec = crate::util::uri::decode(uri).ok_or_else(|| anyhow!("bad file name {uri}"))?;
    let p = crate::util::uri::beside(base.ok_or_else(|| anyhow!("external file {uri} needs a path"))?, &dec)?;
    Ok(std::fs::read(&p).map_err(|e| anyhow!("{}: {e}", p.display()))?)
}

/// What Godot keeps beside a model on how to bring it in, for one it has not seen yet. `source` is its place in the game,
/// `options` the lines of what differs from Godot's own choices.
pub fn godot_import(source: &str, options: &str) -> String {
    format!(
        "[remap]\n\nimporter=\"scene\"\nimporter_version=1\ntype=\"PackedScene\"\n\n[deps]\n\nsource_file=\"{source}\"\n\n[params]\n\ngltf/embedded_image_handling=3\n{options}"
    )
}

#[cfg(test)]
#[path = "../../tests/unit/formats/glb/tests.rs"]
mod tests;
