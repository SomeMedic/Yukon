#[cfg(debug_assertions)]
#[global_allocator]
static ALLOCATIONS: yukon_profile::strict::CountingAlloc = yukon_profile::strict::CountingAlloc;

fn main() {
    yukon_app::enter_pty_if_requested();
    yukon_app::enter_content_rules_if_requested();
    let code = yukon_app::run(std::env::args_os());
    yukon_app::logging::flush();
    std::process::exit(code);
}
