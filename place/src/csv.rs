//! Rows of a CSV file with a header, as Python's `csv.DictReader` reads them: fields split at commas outside quotes, and a
//! doubled quote inside quotes read as one.

pub fn rows(text: &str) -> Vec<Vec<(String, String)>> {
    let mut lines = Vec::new();
    for line in text.lines() {
        if line.len() > 0 {
            lines.push(fields(line));
        }
    }
    let mut out = Vec::new();
    if lines.len() == 0 {
        return out;
    }
    let header = lines[0].clone();
    for k in 1..lines.len() {
        let mut row = Vec::new();
        for (j, name) in header.iter().enumerate() {
            let value = if j < lines[k].len() { lines[k][j].clone() } else { String::new() };
            row.push((name.clone(), value));
        }
        out.push(row);
    }
    out
}

pub fn get<'a>(row: &'a Vec<(String, String)>, key: &str) -> &'a str {
    for (k, v) in row {
        if k.as_str() == key {
            return v.as_str();
        }
    }
    panic!("no column {}", key)
}

fn fields(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let chars: Vec<char> = line.chars().collect();
    let mut k = 0;
    while k < chars.len() {
        let c = chars[k];
        if quoted {
            if c == '"' {
                if k + 1 < chars.len() && chars[k + 1] == '"' {
                    field.push('"');
                    k += 1;
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' {
            quoted = true;
        } else if c == ',' {
            out.push(field.clone());
            field = String::new();
        } else {
            field.push(c);
        }
        k += 1;
    }
    out.push(field);
    out
}
