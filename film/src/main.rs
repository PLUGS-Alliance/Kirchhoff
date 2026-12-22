//! The film's own program (`film/README.md`).
//!
//! `film street CASE FILM DEVICE PLACE OUT` runs the made feeder of `scale/` (CASE, from `trial case`) three times over
//! one day, with the device in none of its homes, joining home by home, and in all of them.
//!
//! `film scene FILM DEVICE BOARD LABELS SHEETS HOUSE STREET OUT` writes OUT/scene.json and OUT/street.json, which are all
//! that the viewer reads of a device besides its 3D pictures and its saved runs. `-` stands for a file that a device lacks.

mod facts;
mod scene;
mod street;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let done = if args.len() == 7 && args[1] == "street" {
        street::write(&args[2], &args[3], &args[4], &args[5], &args[6])
    } else if args.len() == 10 && args[1] == "scene" {
        let paths = scene::Paths { film: &args[2], device: &args[3], board: &args[4], labels: &args[5], sheets: &args[6], house: &args[7], street: &args[8] };
        scene::write(&paths, &args[9])
    } else {
        Err(String::from("film street CASE FILM DEVICE PLACE OUT | film scene FILM DEVICE BOARD LABELS SHEETS HOUSE STREET OUT"))
    };
    if let Err(why) = done {
        eprintln!("film: {}", why);
        std::process::exit(2);
    }
}
