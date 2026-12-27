//! Writes Godot text resources (.tres) whose sub-resources use a game package's scripts
//! (Scenes' `scenes.tres`, Narration's looks).

/// Builds one `.tres`: external resources, sub-resources, then the main resource.
pub struct Tres {
    /// The package folder its scripts live in, e.g. "res://addons/kiln_scenes".
    package: String,
    ext: Vec<(String, String, String)>,
    subs: String,
    n_subs: usize,
}

impl Tres {
    pub fn new(package_res: &str) -> Self {
        Tres { package: package_res.to_string(), ext: vec![], subs: String::new(), n_subs: 0 }
    }
    /// An external resource by its res:// path; "null" for an empty path.
    pub fn ext(&mut self, ty: &str, path: &str) -> String {
        if path.is_empty() {
            return "null".into();
        }
        let id = match self.ext.iter().find(|e| e.1 == path) {
            Some(e) => e.2.clone(),
            None => {
                let id = format!("e{}", self.ext.len() + 1);
                self.ext.push((ty.to_string(), path.to_string(), id.clone()));
                id
            }
        };
        format!("ExtResource(\"{id}\")")
    }
    fn script(&mut self, file: &str) -> String {
        let path = format!("{}/{file}", self.package);
        self.ext("Script", &path)
    }
    /// A sub-resource with a package script; returns its id. Sub-resources are written
    /// before the ones that use them, as Godot needs.
    pub fn sub(&mut self, id: &str, script: &str, props: Vec<(&str, String)>) -> String {
        let script = self.script(script);
        self.subs += &format!("[sub_resource type=\"Resource\" id=\"{id}\"]\nscript = {script}\n");
        for (k, v) in props {
            self.subs += &format!("{k} = {v}\n");
        }
        self.subs += "\n";
        self.n_subs += 1;
        id.to_string()
    }
    /// A typed array of sub-resources, as Godot writes it.
    pub fn list(&mut self, script: &str, ids: &[String]) -> String {
        let script = self.script(script);
        let items: Vec<String> = ids.iter().map(|i| format!("SubResource(\"{i}\")")).collect();
        format!("Array[{script}]([{}])", items.join(", "))
    }
    /// The whole file: the main resource has the class `class_name` from the package script `script`.
    pub fn finish(mut self, class_name: &str, script: &str, props: Vec<(&str, String)>) -> String {
        let main = self.script(script);
        let ext: Vec<String> = self.ext.iter().map(|(t, p, i)| format!("[ext_resource type=\"{t}\" path=\"{p}\" id=\"{i}\"]")).collect();
        let mut out = format!(
            "[gd_resource type=\"Resource\" script_class=\"{class_name}\" load_steps={} format=3]\n\n{}\n\n{}[resource]\nscript = {main}\n",
            self.ext.len() + self.n_subs + 1,
            ext.join("\n"),
            self.subs
        );
        for (k, v) in props {
            out += &format!("{k} = {v}\n");
        }
        out
    }
}

/// A GDScript string literal.
pub fn text(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}
/// A float as Godot writes it (always with a decimal point).
pub fn num(f: f32) -> String {
    if f.fract() == 0.0 { format!("{f:.1}") } else { f.to_string() }
}
/// A Color(...) from 0-1 RGB and an alpha.
pub fn color(c: &[f32], alpha: f32) -> String {
    format!("Color({}, {}, {}, {})", num(c[0]), num(c[1]), num(c[2]), num(alpha))
}
