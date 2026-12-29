//! A test of merging with git in a terminal. git starts this same program for each file, as it starts Kiln.

mod common;

use std::process::exit;

use kiln_git::merge::conflicts;
use kiln_git::run::Git;
use kiln_sharing::driver::{FLAG, install, run};

use common::{KINDS, alone};

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|first| first == FLAG) {
        exit(run(&args[1..], KINDS, |text| eprintln!("{text}")));
    }
    git_in_a_terminal_merges_with_kiln();
    println!("test git_in_a_terminal_merges_with_kiln ... ok");
}

fn git_in_a_terminal_merges_with_kiln() {
    let at = tempfile::tempdir().unwrap();
    let ben = alone(at.path());
    // A folder whose name means something to a shell and to git.
    let folder = at.path().join("it's 100%P $HOME Kiln");
    std::fs::create_dir(&folder).unwrap();
    let program = folder.join(if cfg!(windows) { "kiln.exe" } else { "kiln" });
    std::fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
    install(&ben.project.folder, &program).unwrap();

    let scene = |x: u8, y: u8| format!("[gd_scene format=3]\n\n[node name=\"A\" type=\"Node2D\"]\nz_index = {x}\ny_sort = {y}\n");
    ben.draw("a b.kpaint", &[(1, 10), (2, 20)]);
    ben.draw("clash.kpaint", &[(1, 10), (2, 20)]);
    ben.write("a.tscn", &scene(1, 1));
    ben.commit("Drawings");
    ben.terminal(&["switch", "-qc", "side"]);
    ben.draw("a b.kpaint", &[(1, 11), (2, 20)]);
    ben.draw("clash.kpaint", &[(1, 11), (2, 21)]);
    ben.write("a.tscn", &scene(2, 1));
    ben.commit("Side");
    ben.terminal(&["switch", "-q", "main"]);
    ben.draw("a b.kpaint", &[(1, 10), (2, 22)]);
    ben.draw("clash.kpaint", &[(1, 12), (2, 20)]);
    ben.write("a.tscn", &scene(1, 2));
    ben.commit("Main");

    let said = Git::at(&ben.project.folder, ["merge", "side"]).output().unwrap();
    let text = String::from_utf8_lossy(&[said.stdout, said.stderr].concat()).into_owned();
    assert!(text.contains("Both sides changed the same in clash.kpaint: layers/1.png"), "{text}");
    assert_eq!(conflicts(&ben.project.folder), ["clash.kpaint"], "{text}");
    ben.assert_drawn("a b.kpaint", &[(1, 11), (2, 22)]);
    ben.assert_drawn("clash.kpaint", &[(1, 12), (2, 20)]);
    assert_eq!(ben.read("a.tscn"), scene(2, 2));

    // A file that both sides have as text, which only comes here when the user says so in `.gitattributes`.
    let names = ["base", "mine", "theirs"].map(|name| folder.join(name).to_str().unwrap().to_string());
    let write = |texts: [&str; 3]| names.iter().zip(texts).for_each(|(name, text)| std::fs::write(name, text).unwrap());
    let merge = || run(&[&names[..], &["a.txt".to_string()]].concat(), KINDS, |_| ());
    write(["1\n2\n3\n4\n", "a\n2\n3\n4\n", "1\n2\n3\nb\n"]);
    assert_eq!((merge(), std::fs::read_to_string(&names[1]).unwrap()), (0, "a\n2\n3\nb\n".into()));
    write(["1\n", "a\n", "b\n"]);
    assert_eq!(merge(), 1);
    assert!(std::fs::read_to_string(&names[1]).unwrap().starts_with("<<<<<<< yours\na\n"));
    write(["1", "a\0", "b"]);
    assert_eq!((merge(), std::fs::read_to_string(&names[1]).unwrap()), (1, "a\0".into()));
    assert_eq!(run(&names, KINDS, |_| ()), 2);
}
