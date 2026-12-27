//! ink-compile <folder> <file.ink>...: writes each story's compiled JSON into the folder.
fn main() {
    let mut args = std::env::args().skip(1);
    let folder = std::path::PathBuf::from(args.next().expect("a folder"));
    for file in args.map(std::path::PathBuf::from) {
        let source = std::fs::read_to_string(&file).expect("an .ink file");
        let story = bladeink_compiler::Compiler::new().compile(&source).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        std::fs::write(folder.join(file.with_extension("json").file_name().unwrap()), story).unwrap();
    }
}
