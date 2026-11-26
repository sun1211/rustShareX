// Deliberate violation: control flow without comments in a function of 3+ statements.
fn classify(n: i32) -> &'static str {
    let a = n + 1; // only this line is commented
    let b = a * 2;
    if b > 10 {
        return "big";
    }
    "small"
}
