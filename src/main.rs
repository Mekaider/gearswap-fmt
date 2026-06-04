use std::process::ExitCode;

fn main() -> ExitCode {
    // Restore default SIGPIPE handling so `gearswap-fmt ... | head` exits quietly
    // rather than panicking on a broken pipe (Rust ignores SIGPIPE by default).
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    ExitCode::from(gearswap_fmt::cli::run() as u8)
}
