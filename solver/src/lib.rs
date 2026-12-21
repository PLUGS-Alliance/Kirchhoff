//! The Solver port of the circuit stations: a list of decks in, each deck's answer out.
//!
//! A deck is SPICE's text (Nagel, ERL M520, 1975), as `circuit_stations` writes it. An answer is what ngspice
//! recorded over the run: the time, and each node's voltage and each coil's current by name, as columns of numbers.
//! The stations judge answers and never know how they were found, so a second adapter (ngspice ported into Rattle,
//! solving in this process) can take the place of the first (ngspice in KiCad's image, through Docker) with no change
//! to a station. README.md has the shape that such an adapter fills.

/// What ngspice recorded: the names of its vectors, lowered, and each vector's values. The first is the time.
pub struct Answer {
    names: Vec<String>,
    columns: Vec<Vec<f64>>,
}

/// One deck's outcome: its name, its answer or why there is none, and what the solver said on the way.
pub struct Told {
    pub name: String,
    pub answer: Result<Answer, String>,
    pub said: String,
}

/// The port. `decks` is a list of (name, text); `workers` says how many it may solve at once. It gives one `Told`
/// for each deck, in the decks' order, and a deck that cannot be solved is an `Err` in its own `Told`, never a
/// failure of the whole list.
pub trait Solver {
    fn solve(&mut self, decks: &[(String, String)], workers: usize) -> Vec<Told>;
}

/// The first `count` characters of a text, as Python's `text[:count]` takes them.
pub fn first_chars(text: &str, count: usize) -> String {
    let mut out = String::new();
    let mut n = 0;
    for c in text.chars() {
        if n == count {
            break;
        }
        out.push(c);
        n += 1;
    }
    out
}

/// What an adapter says when ngspice wrote no answer, as bench/solve.py says it.
pub fn no_answer(said: &str) -> String {
    format!("ngspice gave no answer: {}", first_chars(said, 400))
}

fn lower(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        out.push(c.to_ascii_lowercase());
    }
    out
}

fn find(bytes: &[u8], what: &[u8]) -> Option<usize> {
    if what.len() == 0 || bytes.len() < what.len() {
        return None;
    }
    let mut at = 0;
    while at + what.len() <= bytes.len() {
        let mut k = 0;
        while k < what.len() && bytes[at + k] == what[k] {
            k += 1;
        }
        if k == what.len() {
            return Some(at);
        }
        at += 1;
    }
    None
}

fn count_after_colon(line: &str) -> Result<usize, String> {
    match line.find(':') {
        Some(at) => match line[at + 1..].trim().parse::<usize>() {
            Ok(n) => Ok(n),
            Err(_) => Err(format!("invalid literal for int(): {}", line)),
        },
        None => Err(format!("no count in {}", line)),
    }
}

impl Answer {
    /// An answer from columns that a solver holds in memory. Each column has as many values as the first.
    pub fn from_columns(names: Vec<String>, columns: Vec<Vec<f64>>) -> Result<Answer, String> {
        if names.len() != columns.len() || names.is_empty() {
            return Err(String::from("an answer needs one name for each column, and the time first"));
        }
        let rows = columns[0].len();
        for column in &columns {
            if column.len() != rows {
                return Err(String::from("an answer's columns differ in length"));
            }
        }
        let mut lowered = Vec::new();
        for name in &names {
            lowered.push(lower(name.as_str()));
        }
        Ok(Answer { names: lowered, columns })
    }

    /// ngspice's binary file, as bench/solve.py reads it: a header up to "Binary:", with the count of vectors, the
    /// count of points and the list of names, then each point's values as little-endian doubles.
    pub fn from_raw(bytes: &[u8]) -> Result<Answer, String> {
        let mark = b"Binary:\n";
        let cut = match find(bytes, mark) {
            Some(at) => at + mark.len(),
            None => return Err(String::from("substring not found")),
        };
        let head = String::from_utf8_lossy(&bytes[..cut]).to_string();
        let lines: Vec<&str> = head.lines().collect();
        let mut count: Option<usize> = None;
        let mut points: Option<usize> = None;
        let mut listing: Option<usize> = None;
        let mut k = 0;
        while k < lines.len() {
            let line = lines[k];
            if count.is_none() && line.starts_with("No. Variables") {
                count = Some(count_after_colon(line)?);
            }
            if points.is_none() && line.starts_with("No. Points") {
                points = Some(count_after_colon(line)?);
            }
            if listing.is_none() && line.starts_with("Variables:") {
                listing = Some(k);
            }
            k += 1;
        }
        let (Some(count), Some(points), Some(at)) = (count, points, listing) else {
            return Err(String::from("its header lacks the counts or the names"));
        };
        let mut names = Vec::new();
        let mut j = 0;
        while j < count {
            if at + 1 + j >= lines.len() {
                return Err(String::from("list index out of range"));
            }
            let mut words = lines[at + 1 + j].split_whitespace();
            let _ = words.next();
            match words.next() {
                Some(name) => names.push(lower(name)),
                None => return Err(String::from("list index out of range")),
            }
            j += 1;
        }
        let need = match count.checked_mul(points).and_then(|n| n.checked_mul(8)) {
            Some(n) => n,
            None => return Err(String::from("its counts are too large")),
        };
        if bytes.len() - cut < need {
            return Err(String::from("buffer is smaller than requested size"));
        }
        let mut columns = Vec::new();
        let mut c = 0;
        while c < count {
            let mut column = Vec::new();
            let mut row = 0;
            while row < points {
                let at = cut + (row * count + c) * 8;
                let mut bits: u64 = 0;
                let mut b = 8;
                while b > 0 {
                    b -= 1;
                    bits = (bits << 8) | bytes[at + b] as u64;
                }
                column.push(f64::from_bits(bits));
                row += 1;
            }
            columns.push(column);
            c += 1;
        }
        Ok(Answer { names, columns })
    }

    /// The answer as ngspice's binary file, for a cache. `from_raw` reads it back as the same answer.
    pub fn to_raw(&self, title: &str) -> Vec<u8> {
        let rows = self.rows();
        let mut head = format!("Title: {}\nPlotname: Transient Analysis\nFlags: real\nNo. Variables: {}\nNo. Points: {}\nVariables:\n", title, self.names.len(), rows);
        let mut k = 0;
        while k < self.names.len() {
            head.push_str(&format!("\t{}\t{}\tvoltage\n", k, self.names[k]));
            k += 1;
        }
        head.push_str("Binary:\n");
        let mut out = Vec::new();
        out.extend_from_slice(head.as_bytes());
        let mut row = 0;
        while row < rows {
            for column in &self.columns {
                let bits = column[row].to_bits();
                let mut b = 0;
                while b < 8 {
                    out.push(((bits >> (8 * b)) & 0xff) as u8);
                    b += 1;
                }
            }
            row += 1;
        }
        out
    }

    pub fn rows(&self) -> usize {
        self.columns[0].len()
    }

    pub fn names(&self) -> &Vec<String> {
        &self.names
    }

    /// Whether ngspice recorded a vector of this name.
    pub fn has(&self, name: &str) -> bool {
        self.index(name).is_some()
    }

    fn index(&self, name: &str) -> Option<usize> {
        let mut k = 0;
        while k < self.names.len() {
            if self.names[k].as_str() == name {
                return Some(k);
            }
            k += 1;
        }
        None
    }

    pub fn column(&self, name: &str) -> Result<&Vec<f64>, String> {
        match self.index(name) {
            Some(k) => Ok(&self.columns[k]),
            None => Err(format!("KeyError: '{}'", name)),
        }
    }

    /// The time of each point.
    pub fn time(&self) -> &Vec<f64> {
        &self.columns[0]
    }

    /// A node's voltage, from another node: `v(a, b)` of bench/solve.py. The node "0" is the ground.
    pub fn v(&self, a: &str, b: &str) -> Result<Vec<f64>, String> {
        let rows = self.rows();
        let mut out = Vec::new();
        let first = self.node(a)?;
        let second = self.node(b)?;
        let mut k = 0;
        while k < rows {
            let x = match first {
                Some(column) => column[k],
                None => 0.0,
            };
            let y = match second {
                Some(column) => column[k],
                None => 0.0,
            };
            out.push(x - y + 0.0);
            k += 1;
        }
        Ok(out)
    }

    fn node(&self, name: &str) -> Result<Option<&Vec<f64>>, String> {
        if name == "0" {
            return Ok(None);
        }
        let low = lower(name);
        let wrapped = format!("v({})", low);
        if self.has(wrapped.as_str()) {
            return Ok(Some(self.column(wrapped.as_str())?));
        }
        Ok(Some(self.column(low.as_str())?))
    }

    /// A coil's current, by the name of its coil: `i(coil)`, or `coil#branch`.
    pub fn i(&self, coil: &str) -> Result<&Vec<f64>, String> {
        let wrapped = format!("i({})", coil);
        if self.has(wrapped.as_str()) {
            return self.column(wrapped.as_str());
        }
        let branch = format!("{}#branch", coil);
        if self.has(branch.as_str()) {
            return self.column(branch.as_str());
        }
        Err(format!("KeyError: '{}'", coil))
    }
}

#[test]
fn reads_back_what_it_writes() {
    let names = vec![String::from("time"), String::from("V(A)"), String::from("i(lx)")];
    let columns = vec![vec![0.0, 1e-6, 2e-6], vec![1.0, -2.5, 3.25], vec![0.0, 0.5, -0.125]];
    let answer = match Answer::from_columns(names, columns) {
        Ok(answer) => answer,
        Err(why) => panic!("{}", why),
    };
    let again = match Answer::from_raw(&answer.to_raw("test")) {
        Ok(answer) => answer,
        Err(why) => panic!("{}", why),
    };
    assert!(again.rows() == 3);
    let a = match again.v("a", "0") {
        Ok(a) => a,
        Err(why) => panic!("{}", why),
    };
    assert!(a[1] == -2.5);
    let b = match again.v("0", "A") {
        Ok(b) => b,
        Err(why) => panic!("{}", why),
    };
    assert!(b[2] == -3.25);
    let coil = match again.i("lx") {
        Ok(coil) => coil,
        Err(why) => panic!("{}", why),
    };
    assert!(coil[2] == -0.125);
}

#[test]
fn says_what_python_says() {
    assert!(no_answer("abc").as_str() == "ngspice gave no answer: abc");
    assert!(first_chars("héllo", 2).as_str() == "hé");
}
