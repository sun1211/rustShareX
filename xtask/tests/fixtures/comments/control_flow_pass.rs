// Every control-flow construct is commented, including a run of same-kind one-liners.
fn classify(n: i32) -> &'static str {
    let a = n + 1;
    let b = a * 2;
    // Large values are reported first
    if b > 10 {
        return "big"; // early exit: nothing else to decide
    }
    // Guards: the next two one-liners continue this run
    if b < 0 { return "negative"; }
    if b == 0 { return "zero"; }
    "small"
}
