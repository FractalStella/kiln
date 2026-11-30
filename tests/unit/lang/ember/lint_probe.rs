#[test]
#[ignore]
fn probe_which_syntax_errors_the_lint_sees() {
    for src in [
        "extends Node\nfunc _ready():\n\tvar a = [1, 2\n",
        "extends Node\nfunc _ready(:\n\tpass\n",
        "extends Node\nfunc _ready():\n\tif true\n\t\tpass\n",
        "extends Node\nfunc _ready():\n\tvar x = (1 + \n",
    ] {
        let (_, d) = super::parse_lenient(src, super::Style::Gd);
        println!("LINTPROBE {:?} -> {:?}", src.lines().nth(2), d.iter().map(|x| (x.warn, x.msg.clone())).collect::<Vec<_>>());
    }
}
