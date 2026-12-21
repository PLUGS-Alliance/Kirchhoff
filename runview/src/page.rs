//! The page: the template with its style, its code, its typeface and the bundle put in.
//!
//! The bundle goes inside a `<script type="application/json">`, so the one thing that could end it early is a `<`.
//! page_safe's `guard` (proved: its output holds no `<`, and JSON reads `\u003c` as the same character) writes each
//! one as `\u003c`. The style and the code are this crate's own files, not a run's.

pub struct Parts<'a> {
    pub template: &'a str,
    pub style: &'a str,
    pub code: &'a str,
    pub font_base64: &'a str,
    pub title: &'a str,
}

/// Each `{{name}}` of the template filled once, in this order: style (with its own `{{font}}`), code, title, bundle.
pub fn fill(parts: &Parts, bundle_json: &str) -> Result<String, String> {
    let guarded = page_safe::guard(bundle_json.as_bytes());
    let bundle = match String::from_utf8(guarded) {
        Ok(s) => s,
        Err(_) => return Err(String::from("the bundle is not UTF-8")),
    };
    let style = once(parts.style, "{{font}}", parts.font_base64)?;
    let title = escape(parts.title);
    let mut page = once(parts.template, "{{style}}", &style)?;
    page = once(&page, "{{code}}", parts.code)?;
    page = once(&page, "{{title}}", &title)?;
    page = once(&page, "{{bundle}}", &bundle)?;
    Ok(page)
}

/// `text` with `hole` put in place exactly once; a hole that is missing or twice is refused.
fn once(text: &str, hole: &str, with: &str) -> Result<String, String> {
    let found: Vec<&str> = text.split(hole).collect();
    if found.len() != 2 {
        return Err(format!("the template has {} of {}, not 1", found.len() - 1, hole));
    }
    let mut out = String::from(found[0]);
    out.push_str(with);
    out.push_str(found[1]);
    Ok(out)
}

fn escape(text: &str) -> String {
    match String::from_utf8(page_safe::escape(text.as_bytes())) {
        Ok(s) => s,
        Err(_) => String::new(),
    }
}
