//! Smallest program that links reqwest (blocking, rustls) and sends one request, to measure what it adds to a binary.
fn main() {
    let url = std::env::args().nth(1).unwrap_or_else(|| "http://127.0.0.1:1/".to_owned());
    let status = reqwest::blocking::get(&url).map(|r| r.status().as_u16()).unwrap_or(0);
    std::process::exit(i32::from(status == 0));
}
