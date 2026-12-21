// Kiln's build script (Cargo.toml: build = "build/main.rs"). Everything it makes goes to OUT_DIR, never into git.
mod app;
mod credits;
mod godot;
mod godot_api;
mod godot_icons;
mod godot_props;
mod host;
mod labels;
mod packages;

fn main() {
    app::generate();
    godot::generate();
    packages::generate();
    host::generate();
    labels::generate();
}
