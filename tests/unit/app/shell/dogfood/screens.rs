//! `tools/shots.sh`: a picture of every module, menu, right-click menu and window, at every size. A module's own
//! dialogs that only its private state can open are shot by its `shots_*` tests; Forge with an engine by its e2e tests.
use super::*;
use crate::test_support::shots::{self, Driver, Node};
use std::collections::BTreeSet;

/// Widgets right-clicked per screen, and menu entries ending in "…" opened per screen.
const MAX_PROBES: usize = 120;
const MAX_DIALOGS: usize = 40;
/// Below the top bar, where the module's own widgets are.
const BODY_TOP: f32 = 48.0;

#[derive(Clone)]
enum Screen {
    Home,
    /// A tab and whether it holds its example.
    Tab(&'static str, bool),
    /// A tab with its example, after some of its actions, one after another with a space between them.
    After(&'static str, &'static str),
}
/// The tab of a panel that comes to the front before the picture of an area is taken.
const FRONTS: [(&str, &str); 1] = [("modelling_fill", "Properties")];
/// Large parts of a tab that its example does not open: the tab, the actions that do, and the name of the picture.
const AREAS: [(&str, &str, &str); 5] = [
    ("modelling", "uv_area", "modelling_uv"),
    ("modelling", "texture_area", "modelling_texture"),
    ("modelling", "texture_area paint_text", "modelling_text"),
    ("modelling", "texture_area fill_layer", "modelling_fill"),
    ("modelling", "sculpt_area add_level add_level add_level add_sculpt_layer", "modelling_sculpt"),
];

/// The app on one screen, fresh, so nothing a probe opened stays for the next one.
fn open(screen: &Screen) -> Rig {
    // Asked for by one screen, the Blender window would cover every screen after it.
    crate::platform::blender::ui::close();
    let mut r = rig_on(shots::gpu().1);
    r.app.prefs.wall = suite::MODULES.iter().filter(|m| suite::built(m.id)).map(|m| m.id.to_string()).collect();
    let (id, example, action) = match screen {
        Screen::Tab(id, example) => (id, *example, None),
        Screen::After(id, action) => (id, true, Some(*action)),
        Screen::Home => {
            r.app.switch_to(None);
            return r;
        }
    };
    let i = r.idx(id);
    if let Some(m) = suite::MODULES.iter().find(|m| m.tabs.contains(id)) {
        r.app.switch_to(Some(m));
    }
    r.app.cur = i;
    // The app builds no tab of a hidden module, which left those pages blank.
    if r.app.tabs[i].placeholder()
        && let Some(def) = crate::app::shell::tab_table::find(id)
    {
        r.app.tabs[i] = (def.make)(&r.app.gpu, &r.rs);
    }
    if example {
        let g = r.app.gpu.clone();
        let mut cx = TabCtx { gpu: &g, rs: &r.rs, shared: &mut r.app.shared, dt: 0.016 };
        let tab = &mut r.app.tabs[i];
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.example(&mut cx))).is_err() {
            println!("{id}: its example panicked");
        }
        for action in action.into_iter().flat_map(str::split_whitespace) {
            let found = tab.key_lists(&r.ctx).iter().find_map(|list| list.find(action));
            tab.run(found.expect("an action of the tab"), &mut cx);
        }
    }
    r
}

/// What one frame draws: the whole app, or for a hidden module its tab alone (the app shows no hidden module, so it
/// would be a blank page).
fn painter<'a>(r: &'a mut Rig, screen: &Screen) -> impl FnMut(&mut egui::Ui) + 'a {
    let alone = match screen {
        Screen::Tab(id, _) | Screen::After(id, _) => {
            suite::MODULES.iter().find(|m| m.tabs.contains(id)).is_none_or(|m| suite::hidden(m.id)).then_some(*id)
        }
        Screen::Home => None,
    };
    let mut frame = eframe::Frame::_new_kittest();
    move |ui: &mut egui::Ui| {
        let _ = tabs::take_notes();
        r.app.toasts.clear();
        match alone {
            None => eframe::App::ui(&mut r.app, ui, &mut frame),
            Some(id) => {
                ui.painter().rect_filled(ui.max_rect(), 0.0, theme::BACKGROUND);
                let i = r.app.tabs.iter().position(|t| t.id() == id).expect("tab");
                let g = r.app.gpu.clone();
                let mut cx = TabCtx { gpu: &g, rs: &r.rs, shared: &mut r.app.shared, dt: 0.016 };
                r.app.tabs[i].ui(ui, &mut cx);
            }
        }
    }
}

fn labels(nodes: &[Node]) -> BTreeSet<(String, String)> {
    nodes.iter().map(|n| (n.role.clone(), n.label.clone())).collect()
}

fn clickable(n: &Node) -> bool {
    matches!(n.role.as_str(), "Button" | "CheckBox" | "RadioButton" | "ComboBox" | "MenuItem")
}

/// The entries that were not there before: an opened menu's.
fn entries(d: &Driver, before: &BTreeSet<(String, String)>) -> Vec<Node> {
    let mut seen = BTreeSet::new();
    d.nodes()
        .into_iter()
        .filter(|n| clickable(n) && !before.contains(&(n.role.clone(), n.label.clone())) && seen.insert(n.label.clone()))
        .collect()
}

/// Hovers every entry of the open menu and shoots the submenus that open. `paths` collects the way to each entry
/// that opens a window ("…").
#[allow(clippy::too_many_arguments)]
fn submenus(
    d: &mut Driver,
    draw: &mut dyn FnMut(&mut egui::Ui),
    dir: &Path,
    name: &str,
    before: &BTreeSet<(String, String)>,
    path: &[String],
    paths: &mut Vec<Vec<String>>,
) {
    for item in entries(d, before) {
        let mut here = path.to_vec();
        here.push(item.label.clone());
        if item.label.ends_with('…') {
            paths.push(here.clone());
        }
        let open = labels(&d.nodes());
        d.hover(item.rect.center(), draw);
        if !entries(d, &open).is_empty() {
            let name = format!("{name}_{}", shots::slug(&item.label));
            d.save(&dir.join(format!("{name}.png")));
            if here.len() < 3 {
                submenus(d, draw, dir, &name, &open, &here, paths);
            }
        }
    }
}

/// Opens the menu path (empty steps: a widget on the screen itself) and clicks its last entry.
fn follow(d: &mut Driver, draw: &mut dyn FnMut(&mut egui::Ui), path: &[String]) -> bool {
    for (step, label) in path.iter().enumerate() {
        let Some(n) = d.nodes().into_iter().find(|n| clickable(n) && &n.label == label) else { return false };
        if step + 1 == path.len() {
            d.click(n.rect.center(), egui::PointerButton::Primary, draw);
        } else {
            d.hover(n.rect.center(), draw);
        }
    }
    true
}

/// One screen at one size: the screen itself, its menus, the windows they open and its right-click menus.
/// False when nothing but the top bar is on it.
fn screen(what_on: &Screen, size: (u32, u32), dir: &Path, name: &str) -> bool {
    let mut r = open(what_on);
    let mut d = Driver::new(&r.rs, r.ctx.clone(), size);
    let mut draw = painter(&mut r, what_on);
    d.run(10, vec![], &mut draw);
    if let Some((_, tab)) = FRONTS.iter().find(|(area, _)| *area == name)
        && let Some(at) = d.nodes().iter().find(|n| n.label == *tab)
    {
        d.click(at.rect.center(), egui::PointerButton::Primary, &mut draw);
    }
    d.save(&dir.join(format!("{name}.png")));
    let rest = d.nodes();
    let at_rest = labels(&rest);
    let filled = rest.iter().any(|n| n.rect.top() > BODY_TOP);

    // The one menu of the top bar.
    let mut paths: Vec<Vec<String>> =
        rest.iter().filter(|n| clickable(n) && n.label.ends_with('…')).map(|n| vec![n.label.clone()]).collect();
    if let Some(button) = rest.iter().find(|n| n.label == "Module menu") {
        d.click(button.rect.center(), egui::PointerButton::Primary, &mut draw);
        d.save(&dir.join(format!("{name}_menu.png")));
        submenus(&mut d, &mut draw, dir, &format!("{name}_menu"), &at_rest, &["Module menu".into()], &mut paths);
        d.escape(&mut draw);
        d.escape(&mut draw);
    }

    // Right-click: every widget, and a grid over the body for what is painted by hand (canvases, views).
    let mut targets: Vec<(String, egui::Pos2)> = vec![];
    let mut seen = BTreeSet::new();
    for n in rest.iter().filter(|n| seen.insert((n.role.clone(), n.label.clone()))).take(MAX_PROBES) {
        targets.push((shots::slug(&n.label), n.rect.center()));
    }
    for (x, y) in (1..6).flat_map(|x| (1..5).map(move |y| (x, y))) {
        let at = egui::pos2(size.0 as f32 * x as f32 / 6.0, size.1 as f32 * y as f32 / 5.0);
        targets.push((format!("at_{x}_{y}"), at));
    }
    let mut menus = BTreeSet::new();
    for (what, at) in targets {
        d.click(at, egui::PointerButton::Secondary, &mut draw);
        if d.popup_open() {
            let added: Vec<String> = entries(&d, &at_rest).into_iter().map(|n| n.label).collect();
            if !added.is_empty() && menus.insert(added) {
                d.save(&dir.join(format!("{name}_rclick_{what}.png")));
            }
        }
        d.escape(&mut draw);
    }

    // Windows and dialogs, each from a fresh app.
    let mut done = BTreeSet::new();
    for path in paths.into_iter().filter(|p| done.insert(p.last().cloned())).take(MAX_DIALOGS) {
        let mut r = open(what_on);
        let mut d = Driver::new(&r.rs, r.ctx.clone(), size);
        let mut draw = painter(&mut r, what_on);
        d.run(10, vec![], &mut draw);
        if follow(&mut d, &mut draw, &path) {
            d.run(6, vec![egui::Event::PointerGone], &mut draw);
            d.save(&dir.join(format!("{name}_window_{}.png", shots::slug(path.last().map_or("", |s| s)))));
        }
    }
    filled
}

/// The windows of the app itself that no menu entry ending in "…" opens.
fn shell_windows(size: (u32, u32), dir: &Path) {
    let root = std::env::temp_dir().join(format!("kiln-shot-windows-{}", std::process::id()));
    type Setup = fn(&mut Shell, &Path, &Path);
    let windows: &[(&str, Setup)] = &[
        ("home_project", |_, _, _| {}),
        ("set_up_blender", |_, _, _| crate::platform::blender::ui::ask("Posing figures")),
        ("home_empty_wall", |a, _, _| {
            a.ws.current = None;
            a.prefs.wall.clear();
        }),
        ("add_module", |a, _, _| a.home.adding = true),
        ("guide", |a, _, _| a.home.guide.show_at(None)),
        ("guide_plan", |a, _, _| a.home.guide.show_at(Some(0))),
        // The Look page is the picture of the module itself.
        ("settings_text", |_, _, _| crate::modules::settings::open(crate::modules::settings::Page::Text)),
        ("settings_panels", |_, _, _| crate::modules::settings::open(crate::modules::settings::Page::Panels)),
        ("settings_keys", |_, _, _| crate::modules::settings::open(crate::modules::settings::Page::Keys)),
        ("settings_sound", |_, _, _| crate::modules::settings::open(crate::modules::settings::Page::Sound)),
        ("settings_storage", |_, _, _| crate::modules::settings::open(crate::modules::settings::Page::Storage)),
        ("settings_tools", |_, _, _| crate::modules::settings::open(crate::modules::settings::Page::Tools)),
        ("settings_computer", |_, _, _| crate::modules::settings::open(crate::modules::settings::Page::Computer)),
        ("settings_privacy", |_, _, _| crate::modules::settings::open(crate::modules::settings::Page::Privacy)),
        ("settings_updates", |_, _, _| crate::modules::settings::open(crate::modules::settings::Page::Updates)),
        ("settings_about", |_, _, _| crate::modules::settings::open(crate::modules::settings::Page::About)),
        ("help", |a, _, _| a.help = Some(Default::default())),
        ("new_project", |a, root, _| a.projects_ui.new = Some((String::new(), root.join("Projects"), true))),
        ("project_settings", |a, _, project| a.projects_ui.settings = Some(project.to_path_buf())),
        ("project_off", |a, _, project| {
            a.projects_ui.settings = Some(project.to_path_buf());
            a.projects_ui.confirm_off = true;
        }),
        ("clone_from_git_error", |a, _, _| {
            a.projects_ui.from_git = Some(crate::app::shell::projects_ui::FromGit {
                url: "https://github.com/example/game".into(),
                error: "Could not reach github.com".into(),
                job: None,
                log: Default::default(),
            })
        }),
        ("import_godot", |a, root, _| a.projects_ui.import_ask = Some(root.join("Some Godot game"))),
        ("dropped_file", |a, root, _| a.drop_choice = Some(root.join("picture.png"))),
        ("recover", |a, root, _| a.recover = vec![root.join("Old project.kiln")]),
        ("unsaved_close", |a, _, _| a.unsaved = Some(crate::app::shell::Act::Close)),
        ("rename_file", |a, _, _| a.renaming = Some(("hero.png".into(), String::new()))),
        ("usage_question", |a, root, _| {
            a.data_dir = Some(root.join("data"));
            a.prefs.usage = None;
        }),
        ("pinned_version", |a, root, _| {
            a.data_dir = Some(root.join("data"));
            a.ask_pinned_in_test = true;
            if let Some(folder) = a.ws.current.clone()
                && let Some(p) = a.ws.projects.iter_mut().find(|p| p.folder == folder)
            {
                p.about.kiln_version = "0.20.0".into();
            }
        }),
    ];
    for (name, setup) in windows {
        let _ = std::fs::remove_dir_all(&root);
        let mut r = open(&Screen::Home);
        r.app.ws.save_root = Some(root.clone());
        let project = r.app.ws.create("Shot project", &root, false).unwrap();
        r.app.ws.current = Some(project.clone());
        setup(&mut r.app, &root, &project);
        let mut d = Driver::new(&r.rs, r.ctx.clone(), size);
        d.run(10, vec![], &mut painter(&mut r, &Screen::Home));
        d.save(&dir.join(format!("window_{name}.png")));
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// Shared pieces and Paint's own windows, drawn alone.
fn pieces() {
    use crate::modules::paint::tabs::paint::new_texture;
    use crate::ui::colour::wheel::{self, Shape};
    shots::window("paint_new_canvas", |_, _| {
        let mut form = new_texture::Form::new("texture_1".into(), Default::default());
        move |ui, _, _| {
            let _ = form.window(ui.ctx(), [232, 222, 196], [37, 31, 25], new_texture::MAX_SIDE as u32);
        }
    });
    shots::window("colour_wheel", |_, _| {
        let mut hsv = wheel::hsv_from_rgb([255, 122, 46]);
        move |ui, _, _| {
            ui.horizontal(|ui| {
                for shape in [Shape::Square, Shape::Triangle] {
                    wheel::wheel(ui, &mut hsv, shape, 240.0);
                }
            });
        }
    });
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_every_window() {
    let only = std::env::var("KILN_SHOT_TABS").ok().filter(|o| !o.is_empty());
    let wanted = |id: &str| only.as_ref().is_none_or(|o| o.split(',').any(|x| x == id));
    // tools/shots.sh runs several of these side by side, "i/n" each taking every n-th screen.
    let (part, parts) = std::env::var("KILN_SHOT_PART")
        .ok()
        .and_then(|v| v.split_once('/').and_then(|(i, n)| Some((i.parse::<usize>().ok()?, n.parse::<usize>().ok()?))))
        .unwrap_or((0, 1));
    let mut next = 0;
    let mut mine = || {
        next += 1;
        (next - 1) % parts == part
    };
    let mut blank = vec![];
    for size in shots::SIZES {
        let Some(dir) = shots::dir(size) else { return };
        if wanted("home") && mine() {
            screen(&Screen::Home, size, &dir, "home");
            shell_windows(size, &dir);
        }
        for id in suite::ALL_TABS.iter().copied().filter(|id| wanted(id)) {
            for (example, suffix) in [(false, "_empty"), (true, "")] {
                if mine() && !screen(&Screen::Tab(id, example), size, &dir, &format!("{id}{suffix}")) {
                    blank.push(format!("{id}{suffix} {}x{}", size.0, size.1));
                }
            }
        }
        for (id, action, name) in AREAS.into_iter().filter(|(id, ..)| wanted(id)) {
            if mine() && !screen(&Screen::After(id, action), size, &dir, name) {
                blank.push(format!("{name} {}x{}", size.0, size.1));
            }
        }
    }
    if wanted("pieces") && mine() {
        pieces();
    }
    assert!(blank.is_empty(), "blank pages:\n{}", blank.join("\n"));
}

/// Forge with a game open in a running engine: its menus, their windows and its right-click menus, inside the app.
pub(crate) fn forge(engine: Box<dyn Tab>, rs: &egui_wgpu::RenderState, project: &Path, size: (u32, u32), dir: &Path) {
    let mut r = rig_on(rs.clone());
    let folder = r.app.ws.adopt(project).expect("the game folder opens as a project");
    r.app.ws.current = Some(folder);
    r.app.switch_to(suite::module("engine"));
    let i = r.idx("engine");
    r.app.tabs[i] = engine;
    r.app.cur = i;
    let mut d = Driver::new(&r.rs, r.ctx.clone(), size);
    let mut frame = eframe::Frame::_new_kittest();
    let mut draw = |ui: &mut egui::Ui| {
        let _ = tabs::take_notes();
        r.app.toasts.clear();
        eframe::App::ui(&mut r.app, ui, &mut frame);
    };
    d.run(20, vec![], &mut draw);
    d.save(&dir.join("forge_app.png"));
    let at_rest = labels(&d.nodes());
    if let Some(button) = d.nodes().into_iter().find(|n| n.label == "Module menu") {
        d.click(button.rect.center(), egui::PointerButton::Primary, &mut draw);
        d.save(&dir.join("forge_menu.png"));
        submenus(&mut d, &mut draw, dir, "forge_menu", &at_rest, &["Module menu".into()], &mut vec![]);
        d.escape(&mut draw);
        d.escape(&mut draw);
    }
    let mut menus = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for n in d.nodes().into_iter().filter(|n| seen.insert((n.role.clone(), n.label.clone()))).take(MAX_PROBES) {
        d.click(n.rect.center(), egui::PointerButton::Secondary, &mut draw);
        if d.popup_open() {
            let added: Vec<String> = entries(&d, &at_rest).into_iter().map(|n| n.label).collect();
            if !added.is_empty() && menus.insert(added) {
                d.save(&dir.join(format!("forge_rclick_{}.png", shots::slug(&n.label))));
            }
        }
        d.escape(&mut draw);
    }
}
