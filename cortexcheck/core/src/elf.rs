//! Takes one section's bytes out of an object file that Rust's assembler made. The programs name no address that only
//! a linker would know, so a relocation is a mistake.

fn number(data: &[u8], at: usize, size: usize) -> Option<usize> {
    let bytes = data.get(at..at.checked_add(size)?)?;
    let mut value = 0;
    for k in 0..size {
        value |= (bytes[k] as usize) << (8 * k);
    }
    Some(value)
}

/// The bytes of the section `name` of a 32-bit file.
pub fn section(data: &[u8], name: &str) -> Result<Vec<u8>, String> {
    look(data, name).unwrap_or_else(|| Err(String::from("not an object file of 32 bits")))
}

fn look(data: &[u8], name: &str) -> Option<Result<Vec<u8>, String>> {
    if data.get(0..5)? != b"\x7fELF\x01" {
        return None;
    }
    let table = number(data, 32, 4)?;
    let count = number(data, 48, 2)?;
    let names = number(data, 50, 2)?;
    let texts = number(data, table + 40 * names + 16, 4)?;
    let mut found = None;
    for k in 0..count {
        let head = table + 40 * k;
        let start = texts + number(data, head, 4)?;
        let rest = data.get(start..)?;
        let end = rest.iter().position(|&byte| byte == 0)?;
        let own = &rest[..end];
        if own == name.as_bytes() {
            let at = number(data, head + 16, 4)?;
            found = Some(data.get(at..at + number(data, head + 20, 4)?)?.to_vec());
        } else if own.starts_with(b".rel") && own.ends_with(name.as_bytes()) {
            return Some(Err(format!("{} has an address that only a linker knows", name)));
        }
    }
    Some(found.ok_or(format!("no section {}", name)))
}
