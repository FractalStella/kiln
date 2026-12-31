use super::*;
use crate::gfx::gfx3d::mesh::shapes::Shape;

/// A crate whose faces have a painted material.
fn painted() -> (Doc, Id) {
    let mut doc = Doc::default();
    let m = doc.add_material("Wood");
    (doc.material_mut(m).unwrap().roughness, doc.material_mut(m).unwrap().metal) = (0.7, 0.2);
    doc.add_mesh("Crate", Shape::Cube { size: 1.0 }.mesh(), vec![m], None, Default::default());
    let sheet = doc.add_sheet(m, [2, 1]).unwrap();
    (doc, sheet)
}

fn skin(surface: bool) -> Skins {
    let surface = surface.then(|| Arc::new(vec![255, 255, 0, 255, 255, 0, 255, 255]));
    let colour = Arc::new(vec![255, 0, 0, 255, 0, 0, 255, 255]);
    let skin = Skin { size: [2, 1], colour, surface, roughness: 0.7, metal: 0.2, normal: None };
    BTreeMap::from([(1, skin)])
}

#[test]
fn a_sheet_starts_like_its_material_and_goes_with_the_last_one() {
    let (mut doc, id) = painted();
    let sheet = doc.sheet(id).unwrap();
    assert_eq!((sheet.name.as_str(), sheet.roughness, sheet.metal), ("Wood", 0.7, 0.2));
    let other = doc.add_material("Paint");
    doc.material_mut(other).unwrap().sheet = Some(id);
    let first = doc.materials[0].id;
    doc.delete_material(first);
    assert_eq!(doc.sheet_of(other).map(|s| s.id), Some(id));
    doc.delete_material(other);
    assert!(doc.sheets().is_empty());
}

#[test]
fn the_game_file_holds_a_sheet_once_with_its_pictures() {
    let (mut doc, id) = painted();
    let mut material = |name: &str| {
        let m = doc.add_material(name);
        doc.material_mut(m).unwrap().sheet = Some(id);
        doc.add_mesh(name, Shape::Cube { size: 1.0 }.mesh(), vec![m], None, Default::default());
    };
    material("Second");
    for surface in [false, true] {
        let skins: Skins = skin(surface).into_values().map(|s| (id, s)).collect();
        let file = doc.glb("test", &skins).unwrap();
        let gltf::Gltf { document: doc, blob } = gltf::Gltf::from_slice(&file).unwrap();
        let blob = blob.unwrap();
        let images: Vec<_> = doc.images().collect();
        assert_eq!(images.len(), 1 + surface as usize);
        let gltf::image::Source::View { view, .. } = images[0].source() else { panic!("not in the file") };
        let png = &blob[view.offset()..view.offset() + view.length()];
        assert_eq!(crate::imgfmt::decode_rgba(png).unwrap(), (2, 1, skins[&id].colour.to_vec()));
        assert_eq!(doc.materials().len(), 2);
        for m in doc.materials() {
            let look = m.pbr_metallic_roughness();
            assert_eq!(look.base_color_factor(), [1.0; 4]);
            assert_eq!(look.base_color_texture().unwrap().texture().source().index(), 0);
            assert_eq!(look.metallic_roughness_texture().is_some(), surface);
            assert_eq!(look.roughness_factor(), if surface { 1.0 } else { 0.7 });
        }
    }
}

#[test]
fn a_damaged_file_leaves_no_material_on_a_sheet_that_is_gone() {
    let (mut doc, id) = painted();
    doc.sheets[0].size = [0, u32::MAX];
    doc.materials[0].sheet = Some(id + 100);
    let mut again = doc.clone();
    again.materials[0].sheet = Some(id);
    doc.mend_sheets();
    assert!(doc.materials[0].sheet.is_none() && doc.sheets().is_empty());
    again.mend_sheets();
    assert_eq!(again.sheets()[0].size, [1, MOST_PIXELS]);
}

#[test]
fn a_painted_model_comes_back_from_its_file_as_it_went() {
    use super::super::import::Imported;
    let (doc, id) = painted();
    let mut skins: Skins = skin(true).into_values().map(|s| (id, s)).collect();
    skins.get_mut(&id).unwrap().normal = Some(Arc::new([128, 128, 255, 255].repeat(2)));
    let read = Imported::from_gltf(&doc.glb("test", &skins).unwrap(), None).unwrap();
    assert_eq!(read.left_out, [] as [&str; 0]);
    let theirs = read.doc.sheets()[0].id;
    let (was, now) = (&skins[&id], &read.skins[&theirs]);
    assert_eq!((&was.size, &was.colour, &was.surface, &was.normal), (&now.size, &now.colour, &now.surface, &now.normal));
    // Taken into a scene that has a sheet of that name.
    let (mut here, _) = painted();
    let taken = here.take_in(read.doc);
    let new = taken.sheets[&theirs];
    assert_eq!((taken.roots.len(), here.sheets().len()), (1, 2));
    assert_eq!((here.sheet(new).unwrap().name.as_str(), here.materials[1].sheet), ("Wood 2", Some(new)));
}

#[test]
fn a_picture_that_cannot_be_read_is_named() {
    let (doc, id) = painted();
    let skins: Skins = skin(false).into_values().map(|s| (id, s)).collect();
    let file = doc.glb("test", &skins).unwrap();
    let at = file.windows(4).position(|w| w == b"\x89PNG").unwrap();
    let mut broken = file.clone();
    broken[at..at + 4].fill(0);
    let read = super::super::import::Imported::from_gltf(&broken, None).unwrap();
    assert!(read.left_out[0].contains("colour picture of the material Wood"), "{:?}", read.left_out);
    assert!(read.doc.sheets().is_empty() && read.skins.is_empty() && read.doc.materials[0].sheet.is_none());
}

#[test]
fn a_material_can_go_on_another_sheet_or_on_none() {
    let (mut doc, first) = painted();
    let other = doc.add_material("Paint");
    let second = doc.add_sheet(other, [4, 4]).unwrap();
    doc.set_sheet(other, Some(first + 100));
    assert_eq!(doc.sheet_of(other).map(|s| s.id), Some(second), "there is no such sheet");
    doc.set_sheet(other, Some(first));
    assert_eq!(doc.sheets().iter().map(|s| s.id).collect::<Vec<_>>(), [first]);
    doc.set_sheet(other, None);
    assert!(doc.sheet_of(other).is_none() && doc.sheets().len() == 1);
}
