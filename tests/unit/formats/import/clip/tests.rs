use super::*;
use std::io::Write;

/// A 4 x 4 Clip Studio file: a red paper and one 4 x 4 green layer that was moved 2 right and 1 up.
fn clip_file(dir: &Path) -> std::path::PathBuf {
    let mut raw = vec![255u8; 16];
    raw.extend([0u8, 200, 0, 0].repeat(16));
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(&raw).unwrap();
    let z = z.finish().unwrap();

    // One tile record: its length, a 19-letter name, then index, ?, width, height, "has data", ?, packed length, data.
    let mut tile = Vec::new();
    tile.extend(((8 + 38 + 28 + z.len()) as u32).to_be_bytes());
    tile.extend(19u32.to_be_bytes());
    tile.extend([0u8; 38]);
    for v in [0u32, 0, 4, 4, 1, 0] {
        tile.extend(v.to_be_bytes());
    }
    tile.extend((z.len() as u32).to_le_bytes());
    tile.extend(&z);
    tile.extend([0u8; 16]);
    let id = "pixels";
    let mut ext = Vec::new();
    ext.extend((id.len() as u64).to_be_bytes());
    ext.extend(id.bytes());
    ext.extend((tile.len() as u64).to_be_bytes());
    ext.extend(tile);

    let mut attr: Vec<u8> = "Parameter".bytes().flat_map(|c| [0, c]).collect();
    for v in [4u32, 4, 1] {
        attr.extend(v.to_be_bytes());
    }
    let db_path = dir.join("layers.db");
    let db = Connection::open(&db_path).unwrap();
    db.execute_batch(
        "create table Canvas(CanvasWidth real, CanvasHeight real, CanvasRootFolder int);
         insert into Canvas values(4, 4, 1);
         create table Layer(MainId int, LayerName text, LayerType int, LayerFolder int, LayerVisibility int, LayerOpacity int,
           LayerComposite int, LayerClip int, LayerMasking int, LayerNextIndex int, LayerFirstChildIndex int,
           LayerRenderMipmap int, LayerLayerMaskMipmap int, LayerOffsetX int, LayerOffsetY int,
           LayerRenderOffscrOffsetX int, LayerRenderOffscrOffsetY int, DrawColorEnable int, DrawColorMainRed int,
           DrawColorMainGreen int, DrawColorMainBlue int);
         insert into Layer values(1,'root',0,1,1,256,0,0,0,0,2,0,0, 0,0,0,0, 0,0,0,0);
         insert into Layer values(2,'Paper',1584,0,1,256,0,0,0,3,0,0,0, 0,0,0,0, 1,4294967295,0,0);
         insert into Layer values(3,'ink',1,0,1,256,0,0,0,0,0,1,0, 3,0,-1,-1, 0,0,0,0);
         create table ExternalChunk(ExternalID text, Offset int);
         insert into ExternalChunk values('pixels', 24);
         create table Mipmap(MainId int, BaseMipmapInfo int);
         insert into Mipmap values(1, 1);
         create table MipmapInfo(MainId int, Offscreen int);
         insert into MipmapInfo values(1, 1);
         create table Offscreen(MainId int, Attribute blob, BlockData blob);",
    )
    .unwrap();
    db.execute("insert into Offscreen values(1, ?1, ?2)", rusqlite::params![attr, id.as_bytes()]).unwrap();
    db.close().unwrap();

    let mut file = b"CSFCHUNK".to_vec();
    file.extend([0u8; 16]);
    for (tag, body) in [(b"CHNKExta", ext), (b"CHNKSQLi", std::fs::read(&db_path).unwrap())] {
        file.extend(tag);
        file.extend((body.len() as u64).to_be_bytes());
        file.extend(body);
    }
    let path = dir.join("a.clip");
    std::fs::write(&path, file).unwrap();
    path
}

fn layers(doc: &ImpDoc) -> Vec<(&str, i32, i32, [u8; 4])> {
    doc.nodes
        .iter()
        .filter_map(|n| match n {
            ImpNode::Layer { name, x, y, rgba, .. } => Some((name.as_str(), *x, *y, [rgba[0], rgba[1], rgba[2], rgba[3]])),
            ImpNode::Group { .. } => None,
        })
        .collect()
}

#[test]
fn a_moved_layer_keeps_its_place_and_the_paper_keeps_its_colour() {
    let dir = tempfile::tempdir().unwrap();
    let path = clip_file(dir.path());
    let doc = read(&path, &ImportOpts { paper: true, ..ImportOpts::default() }).unwrap();
    assert_eq!(layers(&doc), [("Paper", 0, 0, [255, 0, 0, 255]), ("ink", 2, -1, [0, 200, 0, 255])]);
    // A rig leaves the paper out.
    let rig = read(&path, &ImportOpts::default()).unwrap();
    assert_eq!(layers(&rig), [("ink", 2, -1, [0, 200, 0, 255])]);
}
