//! tests/spice.py: `spice FOLDER` has ngspice solve every deck under FOLDER, in KiCad's image with no network, 12 at
//! once, and prints a line for each deck. The exit code is 1 if a deck has no answer. The image, the folder of
//! spice_inside.py and the number at once are data: engine/engine.json's adapters.solver and tests/run.json's spice.

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let Some(folder) = arguments.get(1) else {
        eprintln!("IndexError: list index out of range");
        std::process::exit(1);
    };
    let stop = |why: String| -> ! {
        eprintln!("{}", why);
        std::process::exit(1)
    };
    let root = match spec_pinned::root() {
        Ok(root) => root,
        Err(why) => stop(why.0),
    };
    let run = match fullrun::run_file(&root) {
        Ok(run) => run,
        Err(why) => stop(why),
    };
    let settings = match fullrun::spice_settings(&root, &run) {
        Ok(settings) => settings,
        Err(why) => stop(why),
    };
    match fullrun::spice(&settings, folder, true) {
        Ok(0) => {}
        Ok(_) => std::process::exit(1),
        Err(why) => stop(why),
    }
}
