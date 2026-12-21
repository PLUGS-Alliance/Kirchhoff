//! Paths against Python 3.11.3's `pathlib`, on the same texts.

use crate::{fits, join, last_chars, normal, resolve, sort_paths};

#[test]
fn paths_sort_by_part_as_pathlib_sorts_them() {
    let mut paths = Vec::new();
    for p in ["a/b", "a-c", "a/b/c", "a.b/x", "a", "b", "a/b-d/findings-x.json", "a/b/findings-y.json"] {
        paths.push(String::from(p));
    }
    sort_paths(&mut paths);
    let wanted = ["a", "a/b", "a/b/c", "a/b/findings-y.json", "a/b-d/findings-x.json", "a-c", "a.b/x", "b"];
    let mut k = 0;
    while k < wanted.len() {
        assert!(paths[k].as_str() == wanted[k], "{}", paths[k]);
        k += 1;
    }
}

#[test]
fn paths_are_written_as_pathlib_writes_them() {
    for (given, wanted) in [("a//b/", "a/b"), ("./a/./b", "a/b"), ("/x/../y", "/x/../y"), ("//z", "//z"), ("", "."), (".", "."), ("/", "/")] {
        assert!(normal(given).as_str() == wanted, "{}", normal(given));
    }
    assert!(join("/a/b", "c.txt").as_str() == "/a/b/c.txt");
    assert!(join("/a/b", "/c").as_str() == "/c");
    assert!(join("/a/b", "").as_str() == "/a/b");
    // `Path('/') / 'tmp'` is `/tmp`, and `Path('//') / 'x'` is `//x`.
    assert!(join("/", "tmp").as_str() == "/tmp");
    assert!(join("//", "x").as_str() == "//x");
}

#[test]
fn names_fit_a_pattern_of_one_star() {
    assert!(fits("findings-trip.json", "findings-*.json"));
    assert!(!fits("findings.json", "findings-*.json"));
    assert!(fits("deck.cir", "*.cir"));
    assert!(!fits("deck.cir.raw", "*.cir"));
}

#[test]
fn the_last_characters_are_counted_as_python_counts_them() {
    assert!(last_chars("abcdé", 2).as_str() == "dé");
    assert!(last_chars("ab", 300).as_str() == "ab");
}

#[test]
fn a_whole_path_resolves_with_one_slash_at_its_start() {
    match resolve("/tmp/../tmp/a//b") {
        Ok(path) => assert!(!path.starts_with("//") && path.ends_with("/a/b"), "{}", path),
        Err(why) => panic!("{}", why),
    }
}
