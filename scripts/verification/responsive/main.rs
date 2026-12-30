#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;

#[cfg(target_os = "macos")]
fn main() {
    platform::check();
}

#[cfg(not(target_os = "macos"))]
fn main() {
    println!("Responsive View requires WebKit on macOS.");
}
