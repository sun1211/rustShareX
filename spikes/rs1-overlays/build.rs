fn main() {
    // screencapturekit links a Swift bridge; the Swift runtime lives in the OS on macOS 12+.
    #[cfg(target_os = "macos")]
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}
