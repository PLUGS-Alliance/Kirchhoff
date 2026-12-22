//! `classspec [FOLDER] [--device DEVICE.json]`: bench/classspec.py's command line, in Rattle. The class is the one that
//! the device file names, or the pinned one, and FOLDER is its `results.bench`. For each kept design in the folder it
//! adds the `class_spec` block, the specification and the engine's sealed stamp, writes the file back, and prints a
//! table. The builder, the kinds and the limits come in through the engine's ports and adapters.

use adapters::{opened, root, whole_path, Disk};
use classspec::facts::{graders, Class, Weights};
use classspec::value::{from_json, read, sorted_matching, stem_of};
use engine::ports::{refused, Refused, Specification, Store};
use engine::stations::AtProfile;

fn run(folder: Option<String>, device: Option<String>) -> Result<(), Refused> {
    let root = root()?;
    let mut disk = Disk::new(&root, false);
    let (mut config, spec) = opened(&mut disk, device.as_deref(), false)?;
    let class = Class::read(&read(&mut disk, &config.file("merits")?)?, &better(&config)?, Some(low_line(&mut disk, &config)?))?.is_of(&spec.spec.class)?;
    let weights_key = engine::config::need_text(config.score()?, &["weights_key"])?;
    let weights = Weights::read(&read(&mut disk, &config.weights)?, &weights_key, &class)?;
    let kinds_path = config.file("kinds")?;
    let kinds = gates::circuit::Kinds::from_json(&engine::grade::parse(&mut disk, &kinds_path)?).map_err(Refused)?;
    let mut builder = engine::builder::Family::read(&mut disk, &config)?;
    // Which net, pin and type plays which part: the class's family file and its circuit stations' facts, both read
    // already, so the stamp's ledger is as it was.
    let roles = gates::roles::Roles::from_json(
        &engine::grade::parse(&mut disk, &config.file("family")?)?,
        &engine::grade::parse(&mut disk, &config.file("circuit")?)?,
    )
    .map_err(Refused)?;
    let profile = spec.default_profile();
    let limits = AtProfile { spec: &spec, profile: profile.clone() };
    let document = match spec.spec.class_document() {
        Some(found) => from_json(&found?)?,
        None => return refused(String::from("the pinned files hold no class file")),
    };
    let merits = classspec::judge::merit_rows(&document, &class)?;
    let folder = match folder {
        Some(folder) => folder,
        None => config.class.need("results.bench").map_err(Refused)?,
    };
    let mut kept = Vec::new();
    for path in sorted_matching(&mut disk, &folder, "", ".json")? {
        let result = read(&mut disk, &path)?;
        kept.push((path, result));
    }
    let mut shares = Vec::new();
    for (_, result) in &kept {
        let built = classspec::value::got(result, "built").truthy();
        let design = classspec::value::got(result, "design");
        shares.push(if built && design.truthy() {
            classspec::builds::share(&mut builder, &kinds, &roles, &limits, &class, &classspec::value::to_json(&design)?)?
        } else {
            None
        });
    }
    let mut named = Vec::new();
    for (path, result) in &kept {
        named.push((String::from(stem_of(path)), result.clone()));
    }
    let line = spec.line();
    let judged = classspec::judge::judge(&named, &shares, &class, &weights, &merits, &line)?;
    let kind = graders(&mut config, &class.stamp)?;
    let sealed = engine::stamp::make(&mut disk, &spec, &config, &profile, &kind)?;
    let stamp = from_json(sealed.stamp())?;
    let mut i = 0;
    while i < kept.len() {
        let whole = classspec::judge::stamped(&kept[i].1, &judged[i], &line, &stamp);
        let mut text = pyjson::dumps_indent(&whole, 1);
        text.push('\n');
        disk.write(&kept[i].0, text.as_bytes())?;
        i += 1;
    }
    for out in classspec::judge::table(&stamp, &line, &judged)? {
        println!("{}", out);
    }
    Ok(())
}

/// Which way each figure is better: engine/engine.json's `score.better`, read with the engine's config.
fn better(config: &engine::config::Config) -> Result<pyjson::Value, Refused> {
    from_json(engine::config::need(config.score()?, &["better"])?)
}

/// The low line: `stations.stage.low_mains` of the class's circuit facts.
fn low_line(disk: &mut Disk, config: &engine::config::Config) -> Result<f64, Refused> {
    let path = config.file("circuit")?;
    let facts = read(disk, &path)?;
    classspec::value::float(classspec::value::at(classspec::value::at(classspec::value::at(&facts, "stations")?, "stage")?, "low_mains")?)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut folder = None;
    let mut device = None;
    let mut i = 1;
    while i < args.len() {
        if args[i].as_str() == "--device" && i + 1 < args.len() {
            i += 1;
            device = Some(whole_path(&args[i]));
        } else {
            folder = Some(whole_path(&args[i]));
        }
        i += 1;
    }
    if let Err(Refused(why)) = run(folder, device) {
        eprintln!("refused: {}", why);
        std::process::exit(1);
    }
}
