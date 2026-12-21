//! Reads the station's file, `stations/cortex-renode.json`: the chips, the cases, the limits and the planted faults.

use json::Json;

pub struct Watch {
    pub id: String,
    pub chip: String,
    pub prescaler: u32,
    pub reload: u32,
    pub window: u32,
    /// Whether it is fed once after it is set. If not, ST's counts from its own start value.
    pub first_feed: bool,
    pub feeds: u32,
    pub apart: u32,
    /// How long both simulators run, in thousandths of a second.
    pub runs: u32,
}

/// A fault that is planted in our model, and the check that has to see it.
pub struct Planted {
    pub id: String,
    pub check: String,
    /// What is changed: a kind of instruction, or a figure of the chip's file.
    pub change: String,
    pub to: String,
}

/// A place where the referee is known to leave Arm's manual, so its answer doesn't count there.
pub struct Departure {
    pub id: String,
    pub check: String,
    pub kinds: Vec<String>,
    pub fields: Vec<String>,
    /// The bits of a word that may differ. The others still have to be equal.
    pub bits: u32,
    /// What those bits have to be in our answer, by Arm's manual, where the station says it.
    pub ours: Option<u32>,
    /// The encodings it holds for, as bits of the two halfwords. All, if the station names none.
    pub first: (u32, u32),
    pub second: (u32, u32),
}

/// A place where a unit or a part of the referee's leaves its manual, and the flaw that makes ours do the same.
pub struct Followed {
    pub id: String,
    pub flaw: String,
}

/// Encodings that LLVM's disassembler gets wrong, as bits of the two halfwords.
pub struct Slip {
    pub id: String,
    pub first: (u32, u32),
    pub second: (u32, u32),
}

pub struct Station {
    pub toolchain: String,
    pub mips: u32,
    pub chips: Vec<String>,
    pub tests: u32,
    pub seed: u64,
    pub least: u32,
    pub longs: u32,
    pub longs_seed: u64,
    pub scenarios: u32,
    pub scenario_seed: u64,
    pub guards: u32,
    pub guards_seed: u64,
    pub watches: Vec<Watch>,
    pub words_apart: u32,
    pub encodings_apart: u32,
    pub counts_apart: u32,
    pub ticks_apart: u32,
    pub planted: Vec<Planted>,
    pub departures: Vec<Departure>,
    pub llvm: Vec<Slip>,
    pub followed: Vec<Followed>,
    /// How many scenes each kind of part has, their seed, and the converters' reference in volts.
    pub timer_scenes: u32,
    pub port_scenes: u32,
    pub converter_scenes: u32,
    pub parts_seed: u64,
    pub reference: f64,
    pub part_clocks_apart: u32,
    pub codes_apart: u32,
    /// Where the referee's parts leave their maker's manual.
    pub bent: Vec<Followed>,
}

fn field<'a>(of: &'a Json, path: &str) -> Result<&'a Json, String> {
    let mut at = of;
    for key in path.split('.') {
        match at.get(key) {
            Some(next) => at = next,
            None => return Err(format!("the station has no '{}'", path)),
        }
    }
    Ok(at)
}

fn text(of: &Json, path: &str) -> Result<String, String> {
    match field(of, path)? {
        Json::Text(text) => Ok(text.clone()),
        _ => Err(format!("'{}' is not text", path)),
    }
}

/// A whole number: by itself, or as the first of a figure with its mark and source.
fn number(of: &Json, path: &str) -> Result<u32, String> {
    let mut value = field(of, path)?;
    if let Json::List(three) = value {
        if three.len() == 3 {
            value = &three[0];
        }
    }
    let digits = match value {
        Json::Number(digits) => digits,
        Json::Text(digits) => digits,
        _ => return Err(format!("'{}' is not a number", path)),
    };
    let first = digits.split(' ').next().unwrap_or("");
    let parsed = match first.strip_prefix("0x") {
        Some(rest) => u32::from_str_radix(rest, 16),
        None => first.parse(),
    };
    parsed.map_err(|_| format!("'{}' is not a whole number", path))
}

fn list<'a>(of: &'a Json, path: &str) -> Result<&'a [Json], String> {
    match field(of, path)? {
        Json::List(items) => Ok(items),
        _ => Err(format!("'{}' is not a list", path)),
    }
}

fn texts(of: &Json, path: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for item in list(of, path)? {
        match item {
            Json::Text(text) => out.push(text.clone()),
            _ => return Err(format!("'{}' holds something other than text", path)),
        }
    }
    Ok(out)
}

/// Which bits of a halfword count, and what they are. Every halfword fits if the station names none.
fn mask(of: &Json, half: &str) -> Result<(u32, u32), String> {
    let (mask, value) = (format!("{}_mask", half), format!("{}_value", half));
    if of.get(&mask).is_none() && of.get(&value).is_none() {
        return Ok((0, 0));
    }
    Ok((number(of, &mask)?, number(of, &value)?))
}

pub fn read(source: &str) -> Result<Station, String> {
    let file = &json::parse(source)?;
    let mut watches = Vec::new();
    for item in list(file, "checks.watchdog.cases")? {
        watches.push(Watch {
            id: text(item, "id")?,
            chip: text(item, "chip")?,
            prescaler: number(item, "prescaler")?,
            reload: number(item, "reload")?,
            window: number(item, "window")?,
            first_feed: !matches!(item.get("first_feed"), Some(Json::Bool(false))),
            feeds: number(item, "feeds")?,
            apart: number(item, "apart")?,
            runs: number(item, "runs")?,
        });
    }
    let mut planted = Vec::new();
    for item in list(file, "planted")? {
        planted.push(Planted {
            id: text(item, "id")?,
            check: text(item, "check")?,
            change: text(item, "change")?,
            to: text(item, "to")?,
        });
    }
    let mut departures = Vec::new();
    for item in list(file, "departures")? {
        departures.push(Departure {
            id: text(item, "id")?,
            check: text(item, "check")?,
            kinds: texts(item, "kinds")?,
            fields: texts(item, "fields")?,
            bits: number(item, "bits")?,
            ours: if item.get("ours").is_some() { Some(number(item, "ours")?) } else { None },
            first: mask(item, "first")?,
            second: mask(item, "second")?,
        });
    }
    let mut llvm = Vec::new();
    for item in list(file, "llvm_departures")? {
        llvm.push(Slip {
            id: text(item, "id")?,
            first: mask(item, "first")?,
            second: mask(item, "second")?,
        });
    }
    let mut followed = Vec::new();
    for item in list(file, "protection_departures")? {
        followed.push(Followed { id: text(item, "id")?, flaw: text(item, "flaw")? });
    }
    let mut bent = Vec::new();
    for item in list(file, "part_departures")? {
        bent.push(Followed { id: text(item, "id")?, flaw: text(item, "flaw")? });
    }
    let reference = match field(file, "checks.parts.reference")? {
        Json::List(three) => match three.first() {
            Some(Json::Text(volts)) => cortex::facts::measure(volts),
            _ => None,
        },
        _ => None,
    };
    Ok(Station {
        toolchain: text(file, "assembler.toolchain")?,
        mips: number(file, "referee.million_instructions_per_second")?,
        chips: texts(file, "chips")?,
        tests: number(file, "checks.instructions.tests")?,
        seed: number(file, "checks.instructions.seed")? as u64,
        least: number(file, "checks.instructions.least_of_a_kind")?,
        longs: number(file, "checks.encodings.long_ones")?,
        longs_seed: number(file, "checks.encodings.seed")? as u64,
        scenarios: number(file, "checks.exceptions.scenarios")?,
        scenario_seed: number(file, "checks.exceptions.seed")? as u64,
        guards: number(file, "checks.protection.scenes")?,
        guards_seed: number(file, "checks.protection.seed")? as u64,
        watches,
        words_apart: number(file, "limits.words_apart")?,
        encodings_apart: number(file, "limits.encodings_apart")?,
        counts_apart: number(file, "limits.watchdog_counts_apart")?,
        ticks_apart: number(file, "limits.watchdog_ticks_apart")?,
        planted,
        departures,
        llvm,
        followed,
        timer_scenes: number(file, "checks.parts.timer_scenes")?,
        port_scenes: number(file, "checks.parts.port_scenes")?,
        converter_scenes: number(file, "checks.parts.converter_scenes")?,
        parts_seed: number(file, "checks.parts.seed")? as u64,
        reference: reference.ok_or_else(|| String::from("'checks.parts.reference' is not a voltage"))?,
        part_clocks_apart: number(file, "limits.part_clocks_apart")?,
        codes_apart: number(file, "limits.codes_apart")?,
        bent,
    })
}
