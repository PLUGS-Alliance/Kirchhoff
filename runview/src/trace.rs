//! A trace the twin wrote as CSV (one header line, then numbers), cut to a window of its first column and to at most
//! a number of rows, keeping every k-th row so that the shape stays and nothing is made up.

use crate::util::{f, n, t};
use pyjson::Value;

pub struct Trace {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<f64>>,
    pub all_rows: usize,
    pub in_window: usize,
}

/// `from` and `to` bound the first column; `most` is the most rows kept (at least 2).
pub fn cut(csv: &str, from: f64, to: f64, most: usize) -> Trace {
    let mut lines = csv.lines();
    let columns: Vec<String> = match lines.next() {
        Some(head) => head.split(',').map(|c| String::from(c.trim())).collect(),
        None => Vec::new(),
    };
    let mut all = 0;
    let mut kept: Vec<Vec<f64>> = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        all += 1;
        let row: Vec<f64> = line.split(',').map(|c| pyjson::format::read_float(c.trim())).collect();
        if row.len() == 0 {
            continue;
        }
        let x = row[0];
        if x >= from && x <= to {
            kept.push(row);
        }
    }
    let in_window = kept.len();
    let most = if most < 2 { 2 } else { most };
    let step = if in_window > most { (in_window + most - 1) / most } else { 1 };
    let mut rows = Vec::new();
    let mut i = 0;
    while i < in_window {
        rows.push(kept[i].clone());
        i += step;
    }
    if in_window > 0 && (in_window - 1) % step != 0 {
        rows.push(kept[in_window - 1].clone());
    }
    Trace { columns: columns, rows: rows, all_rows: all, in_window: in_window }
}

pub fn to_value(name: &str, path: &str, tr: &Trace) -> Value {
    let mut cols = Vec::new();
    for c in &tr.columns {
        cols.push(t(c));
    }
    let mut rows = Vec::new();
    for r in &tr.rows {
        let mut cells = Vec::new();
        for x in r {
            cells.push(f(*x));
        }
        rows.push(Value::List(cells));
    }
    pyjson::object(vec![
        ("name", t(name)),
        ("file", t(path)),
        ("columns", Value::List(cols)),
        ("rows", Value::List(rows)),
        ("rows_in_file", n(tr.all_rows)),
        ("rows_in_window", n(tr.in_window)),
    ])
}
