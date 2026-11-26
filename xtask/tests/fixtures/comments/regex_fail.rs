// Deliberate violation: a regex construction with no comment above it.
fn pattern() -> regex::Regex {
    let unused = 1;
    let also_unused = 2;
    let _ = (unused, also_unused);


    let re = regex::Regex::new("a+").unwrap();
    re
}
