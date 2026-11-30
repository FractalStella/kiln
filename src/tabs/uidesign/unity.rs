use super::{Action, K, Screen, UiDesign, anchor_pairs, layout, order};
use eframe::egui::{Rect, pos2, vec2};
use std::collections::{HashMap, HashSet};

const RES: &str = "Resources/KilnUI";

fn px(v: f32) -> String {
    format!("{}px", super::f(v))
}
fn rgba(c: [f32; 4]) -> String {
    let t = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as i32;
    format!("rgba({}, {}, {}, {})", t(c[0]), t(c[1]), t(c[2]), super::f(c[3].clamp(0.0, 1.0)))
}
fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\n', "&#10;")
}
fn cs(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}
pub fn scene_name(s: &str) -> String {
    let s = s.trim();
    if s.starts_with("Assets/") {
        return s.to_string();
    }
    let file = s.trim_start_matches("res://").rsplit('/').next().unwrap_or(s);
    file.rsplit_once('.').map_or(file, |(a, _)| a).to_string()
}
pub fn screen_slugs(screens: &[Screen]) -> Vec<String> {
    let mut used = HashSet::new();
    screens
        .iter()
        .map(|s| {
            let base = crate::export::slug(&s.name).to_lowercase();
            let mut nm = base.clone();
            let mut k = 1;
            while !used.insert(nm.clone()) {
                k += 1;
                nm = format!("{base}_{k}");
            }
            nm
        })
        .collect()
}

pub fn files(u: &UiDesign) -> Vec<(String, Vec<u8>)> {
    let doc = &u.doc;
    let (w, h) = (doc.w, doc.h);
    let slugs = screen_slugs(&doc.screens);
    let mut files = vec![];
    let mut used_imgs = HashSet::new();
    let mut uss = String::from(
        "/* Made in Kiln UI. Shared by every screen; one rule per control (.k<id>). */\n.kiln-screen { position: absolute; left: 0; top: 0; right: 0; bottom: 0; }\n.kiln-screen Label, .kiln-screen Button, .kiln-screen Toggle, .kiln-screen Slider, .kiln-screen ProgressBar { margin-left: 0; margin-top: 0; margin-right: 0; margin-bottom: 0; }\n.kiln-screen .unity-base-slider__tracker { background-color: rgb(90, 90, 90); border-width: 0; }\n.kiln-screen .unity-progress-bar__background { background-color: rgb(50, 50, 50); border-width: 0; }\n\n",
    );
    let mut wiring = String::new();
    for (si, s) in doc.screens.iter().enumerate() {
        let rects = layout(s, w, h);
        let byid: HashMap<u32, &super::Node> = s.nodes.iter().map(|n| (n.id, n)).collect();
        let mut names: HashMap<u32, String> = HashMap::new();
        let mut used = HashSet::new();
        for (i, _) in order(s) {
            let n = &s.nodes[i];
            let base = crate::export::slug(if n.name.is_empty() { n.kind.label() } else { &n.name });
            let mut nm = base.clone();
            let mut k = 1;
            while !used.insert(nm.clone()) {
                k += 1;
                nm = format!("{base}{k}");
            }
            names.insert(n.id, nm);
        }
        let mut first: HashMap<Option<u32>, u32> = HashMap::new();
        for n in s.nodes.iter().filter(|n| n.visible) {
            first.entry(n.parent).or_insert(n.id);
        }
        for (i, _) in order(s) {
            let n = &s.nodes[i];
            let par = n.parent.and_then(|p| byid.get(&p)).copied();
            let mut r: Vec<String> = vec![];
            let mut m = [0.0f32; 4];
            match par.map(|p| p.kind) {
                Some(K::VBox) => {
                    r.push("position: relative".into());
                    r.push("flex-shrink: 0".into());
                    r.push(format!("height: {}", px(n.size[1])));
                    if first.get(&n.parent) != Some(&n.id) {
                        m[1] = par.map_or(0.0, |p| p.sep);
                    }
                }
                Some(K::HBox) => {
                    r.push("position: relative".into());
                    r.push("flex-shrink: 0".into());
                    r.push(format!("width: {}", px(n.size[0])));
                    if first.get(&n.parent) != Some(&n.id) {
                        m[0] = par.map_or(0.0, |p| p.sep);
                    }
                }
                Some(K::Center) => {
                    r.push("position: absolute".into());
                    r.push("left: 50%".into());
                    r.push("top: 50%".into());
                    r.push(format!("width: {}", px(n.size[0])));
                    r.push(format!("height: {}", px(n.size[1])));
                    r.push("translate: -50% -50%".into());
                }
                _ if n.anchor == 9 => {
                    r.push("position: absolute".into());
                    for side in ["left", "top", "right", "bottom"] {
                        r.push(format!("{side}: 0"));
                    }
                }
                _ => {
                    r.push("position: absolute".into());
                    let pr = n.parent.and_then(|p| rects.get(&p)).copied().unwrap_or(Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h)));
                    let (ax, ay) = anchor_pairs(n.anchor);
                    let mut tr = ["0", "0"];
                    for (k, a, (lo, hi, len)) in [(0usize, ax, ("left", "right", "width")), (1, ay, ("top", "bottom", "height"))] {
                        let (pos, size, plen) = (n.pos[k], n.size[k], if k == 0 { pr.width() } else { pr.height() });
                        if a[0] != a[1] {
                            r.push(format!("{lo}: {}", px(pos)));
                            r.push(format!("{hi}: {}", px(plen - pos - size)));
                        } else if a[0] == 0.0 {
                            r.push(format!("{lo}: {}", px(pos)));
                            r.push(format!("{len}: {}", px(size)));
                        } else if a[0] == 1.0 {
                            r.push(format!("{hi}: {}", px(plen - pos - size)));
                            r.push(format!("{len}: {}", px(size)));
                        } else {
                            r.push(format!("{lo}: 50%"));
                            r.push(format!("{len}: {}", px(size)));
                            m[k] = pos + size / 2.0 - plen / 2.0;
                            tr[k] = "-50%";
                        }
                    }
                    if tr != ["0", "0"] {
                        r.push(format!("translate: {} {}", tr[0], tr[1]));
                    }
                }
            }
            r.push(format!("margin-left: {}; margin-top: {}; margin-right: {}; margin-bottom: {}", px(m[0]), px(m[1]), px(m[2]), px(m[3])));
            if !n.visible {
                r.push("display: none".into());
            }
            let boxed = |r: &mut Vec<String>, c: [f32; 4]| {
                r.push(format!("background-color: {}", rgba(c)));
                r.push(format!("border-top-left-radius: {0}; border-top-right-radius: {0}; border-bottom-left-radius: {0}; border-bottom-right-radius: {0}", px(n.radius.round())));
                r.push(format!(
                    "border-left-width: {0}; border-top-width: {0}; border-right-width: {0}; border-bottom-width: {0}",
                    px(n.border.round())
                ));
                r.push(format!("border-color: {}", rgba(n.border_col)));
            };
            let align = ["middle-left", "middle-center", "middle-right"][n.align.min(2) as usize];
            let justify = ["flex-start", "center", "flex-end"][n.align.min(2) as usize];
            if n.kind.has_text() {
                r.push(format!("color: {}", rgba(n.fg)));
                r.push(format!("font-size: {}", px(n.font.round())));
            }
            let mut extra = String::new();
            let sel = format!(".kiln-screen .k{}", n.id);
            match n.kind {
                K::Panel => boxed(&mut r, n.bg),
                K::Color => r.push(format!("background-color: {}", rgba(n.bg))),
                K::Label => {
                    r.push(format!("-unity-text-align: {align}"));
                    r.push("white-space: normal".into());
                    r.push("padding-left: 0; padding-right: 0; padding-top: 0; padding-bottom: 0".into());
                    if n.bg[3] > 0.0 {
                        boxed(&mut r, n.bg);
                    }
                }
                K::Button => {
                    boxed(&mut r, n.bg);
                    r.push(format!("-unity-text-align: {align}"));
                    r.push("padding-left: 12px; padding-right: 12px; padding-top: 0; padding-bottom: 0".into());
                    extra += &format!("{sel}:hover, {sel}:active, {sel}:focus {{ background-color: {}; }}\n", rgba(n.hover));
                }
                K::Check => {
                    extra += &format!(
                        "{sel} .unity-toggle__checkmark {{ -unity-background-image-tint-color: {c}; border-color: {c}; }}\n{sel} .unity-toggle__text {{ color: {c}; font-size: {}; }}\n",
                        px(n.font.round()),
                        c = rgba(n.fg)
                    )
                }
                K::Slider => extra += &format!("{sel} .unity-base-slider__dragger {{ background-color: {}; }}\n", rgba(n.fg)),
                K::Progress => extra += &format!("{sel} .unity-progress-bar__progress {{ background-color: {}; }}\n", rgba(n.fg)),
                K::Image => {
                    if let Some(im) = n.image.filter(|i| u.imgs.contains_key(i)) {
                        if used_imgs.insert(im) {
                            files.push((format!("{RES}/Images/{im}.png"), u.imgs[&im].png.clone()));
                        }
                        r.push(format!("background-image: url(\"Images/{im}.png\")"));
                        r.push("-unity-background-scale-mode: scale-to-fit".into());
                    }
                }
                K::VBox => {
                    r.push("flex-direction: column".into());
                    r.push(format!("justify-content: {justify}"));
                    r.push("align-items: stretch".into());
                }
                K::HBox => {
                    r.push("flex-direction: row".into());
                    r.push(format!("justify-content: {justify}"));
                    r.push("align-items: stretch".into());
                }
                K::Center => {}
            }
            uss += &format!("/* {} / {} */\n{sel} {{ {}; }}\n{extra}", esc_comment(&s.name), esc_comment(&names[&n.id]), r.join("; "));
        }
        uss += "\n";
        fn tree(s: &Screen, parent: Option<u32>, depth: usize, names: &HashMap<u32, String>, out: &mut String) {
            for n in s.nodes.iter().filter(|n| n.parent == parent) {
                let ind = "    ".repeat(depth + 2);
                let attrs = format!("name=\"{}\" class=\"k{}\"", xml(&names[&n.id]), n.id);
                let (tag, more) = match n.kind {
                    K::Label => ("Label", format!(" text=\"{}\"", xml(&n.text))),
                    K::Button => ("Button", format!(" text=\"{}\"", xml(&n.text))),
                    K::Check => ("Toggle", format!(" text=\"{}\" value=\"{}\"", xml(&n.text), n.value > 0.5)),
                    K::Slider => ("Slider", format!(" low-value=\"0\" high-value=\"100\" value=\"{}\"", super::f(n.value))),
                    K::Progress => ("ProgressBar", format!(" low-value=\"0\" high-value=\"100\" value=\"{}\"", super::f(n.value))),
                    _ => (
                        "VisualElement",
                        if matches!(n.kind, K::Color | K::Image) { " picking-mode=\"Ignore\"".to_string() } else { String::new() },
                    ),
                };
                let kids = s.nodes.iter().any(|m| m.parent == Some(n.id));
                if kids {
                    *out += &format!("{ind}<ui:{tag} {attrs}{more}>\n");
                    tree(s, Some(n.id), depth + 1, names, out);
                    *out += &format!("{ind}</ui:{tag}>\n");
                } else {
                    *out += &format!("{ind}<ui:{tag} {attrs}{more} />\n");
                }
            }
        }
        let mut body = String::new();
        tree(s, None, 0, &names, &mut body);
        let uxml = format!(
            "<ui:UXML xmlns:ui=\"UnityEngine.UIElements\" editor-extension-mode=\"False\">\n    <!-- {} : made in Kiln UI, designed at {}x{} -->\n    <Style src=\"KilnUI.uss\" />\n    <ui:VisualElement name=\"{}\" class=\"kiln-screen\" picking-mode=\"Ignore\">\n{body}    </ui:VisualElement>\n</ui:UXML>\n",
            esc_comment(&s.name),
            w,
            h,
            xml(&slugs[si])
        );
        files.push((format!("{RES}/{}.uxml", slugs[si]), uxml.into_bytes()));
        let mut cases = String::new();
        for n in s.nodes.iter().filter(|n| n.kind == K::Button) {
            let call = match &n.action {
                Action::Screen(t) => doc.screens.iter().position(|x| x.id == *t).map(|k| format!("Show(\"{}\")", cs(&slugs[k]))),
                Action::Scene(sc) if !sc.trim().is_empty() => Some(format!("SceneManager.LoadScene(\"{}\")", cs(&scene_name(sc)))),
                Action::Quit => Some("Quit()".into()),
                Action::Signal(sg) if !sg.trim().is_empty() => Some(format!("UiAction?.Invoke(\"{}\")", cs(sg.trim()))),
                _ => None,
            };
            if let Some(c) = call {
                cases += &format!("                Click(root, \"{}\", () => {c});\n", cs(&names[&n.id]));
            }
        }
        wiring += &format!("            case \"{}\":\n{cases}                break;\n", cs(&slugs[si]));
    }
    files.push((format!("{RES}/KilnUI.uss"), uss.into_bytes()));
    files.push((format!("{RES}/KilnTheme.tss"), b"@import url(\"unity-theme://default\");\n".to_vec()));
    let list = slugs.iter().map(|s| format!("\"{}\"", cs(s))).collect::<Vec<_>>().join(", ");
    files.push((
        "KilnUI.cs".into(),
        CS.replace("%SCREENS%", &list)
            .replace("%W%", &format!("{}", w.round() as i32))
            .replace("%H%", &format!("{}", h.round() as i32))
            .replace("%WIRING%", &wiring)
            .into_bytes(),
    ));
    files.push((
        "README.txt".into(),
        README
            .replace("%SCREENS%", &slugs.join(", "))
            .replace("%W%", &format!("{}", w.round() as i32))
            .replace("%H%", &format!("{}", h.round() as i32))
            .into_bytes(),
    ));
    files
}
fn esc_comment(s: &str) -> String {
    s.replace("*/", "* /").replace("--", "- -")
}

const CS: &str = include_str!("../../../assets/unity/KilnUI.cs");

const README: &str = "Kiln UI for Unity (UI Toolkit). Needs Unity 2022.3 or newer; nothing to install.

1. Copy this whole folder into your project's Assets folder (for example Assets/Menus).
   Keep the Resources/KilnUI folder inside it as it is: the screens are loaded from there by name.
2. In your scene: GameObject > Create Empty, then Add Component > KilnUI.
3. Press Play. The first screen shows. Buttons switch screens, load scenes or quit.
   A scene a button opens must be in File > Build Settings (Scenes In Build).

Screens: %SCREENS%
Designed at %W%x%H%. The panel scales with the screen (Scale With Screen Size, reference %W%x%H%, match 0.5);
change Reference Resolution / Match on the component.

From your own scripts:
    var ui = FindObjectOfType<KilnUI>();
    ui.UiAction += name => { if (name == \"resume\") Time.timeScale = 1; };   // buttons set to \"Send signal\"
    ui.ValueChanged += (element, value) => Debug.Log(element + \" = \" + value); // sliders, check boxes
    ui.SetValue(\"Health\", 75);   // bars, sliders, check boxes by name
    ui.SetText(\"Title\", \"Hi\");   // labels and buttons by name
    ui.Show(\"pause\");            // switch screen

Re-exporting from Kiln overwrites these files. One Kiln UI export per project (the class is called KilnUI).
";
