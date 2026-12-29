//! Writes a new resource file (`.tres`) whose parts have the scripts of one of Kiln's packages for games.

use kiln_base::text::numbered_name;

use crate::value::Value;

/// A resource file while it is made: `file`, `part` and `list` give the values to use in it, and `finish` the whole text.
pub struct Resource {
    /// The folder of the package, such as `res://addons/kiln_scenes`.
    package: String,
    files: Vec<File>,
    parts: String,
    part_ids: Vec<String>,
}

struct File {
    class: String,
    path: String,
    id: String,
}

impl Resource {
    /// Starts an empty resource. Its scripts are in the folder `package`.
    pub fn new(package: &str) -> Resource {
        Resource { package: package.into(), files: vec![], parts: String::new(), part_ids: vec![] }
    }

    /// Uses another file of the game, by its `res://` path. An empty path is no file at all.
    pub fn file(&mut self, class: &str, path: &str) -> Value {
        if path.is_empty() {
            return Value("null".into());
        }
        let known = self.files.iter().position(|file| file.path == path);
        let at = known.unwrap_or_else(|| {
            let id = format!("e{}", self.files.len() + 1);
            self.files.push(File { class: class.into(), path: path.into(), id });
            self.files.len() - 1
        });
        Value(format!("ExtResource({})", Value::from(self.files[at].id.as_str())))
    }

    /// Adds a part with a script of the package, and gives the value that stands for it. A part that uses another one is
    /// added after it, because the engine reads the file from top to bottom.
    pub fn part(&mut self, id: &str, script: &str, settings: &[(&str, Value)]) -> Value {
        let script = self.script(script);
        let id = numbered_name(id, "_", |id| self.part_ids.iter().any(|there| there == id));
        let written = Value::from(id.as_str());
        self.parts += &format!("[sub_resource type=\"Resource\" id={written}]\nscript = {script}\n{}\n", lines(settings));
        self.part_ids.push(id);
        Value(format!("SubResource({written})"))
    }

    /// A list of parts that all have this script.
    pub fn list(&mut self, script: &str, parts: &[Value]) -> Value {
        let parts: Vec<&str> = parts.iter().map(|part| part.0.as_str()).collect();
        Value(format!("Array[{}]([{}])", self.script(script), parts.join(", ")))
    }

    /// The whole file. The resource itself has the class `class`, from this script of the package.
    pub fn finish(mut self, class: &str, script: &str, settings: &[(&str, Value)]) -> String {
        let script = self.script(script);
        let file = |f: &File| {
            let [class, path, id] = [&f.class, &f.path, &f.id].map(|text| Value::from(text.as_str()));
            format!("[ext_resource type={class} path={path} id={id}]\n")
        };
        let files: String = self.files.iter().map(file).collect();
        let steps = self.files.len() + self.part_ids.len() + 1;
        let class = Value::from(class);
        format!(
            "[gd_resource type=\"Resource\" script_class={class} load_steps={steps} format=3]\n\n{files}\n{}[resource]\nscript = {script}\n{}",
            self.parts,
            lines(settings)
        )
    }

    /// Uses a script of the package.
    fn script(&mut self, file: &str) -> Value {
        self.file("Script", &format!("{}/{file}", self.package))
    }
}

fn lines(settings: &[(&str, Value)]) -> String {
    settings.iter().map(|(name, value)| format!("{name} = {value}\n")).collect()
}
