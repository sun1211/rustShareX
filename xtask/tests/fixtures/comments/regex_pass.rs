fn pattern() -> regex::Regex {
    // Matches one or more "a" characters
    regex::Regex::new("a+").unwrap()
}
