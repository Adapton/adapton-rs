//! Run the packaged Fresh/repair recipes beside the installed drivers.
use std::{env, io, process::Command};

fn main() -> io::Result<()> {
    let exe = env::current_exe()?;
    let status = Command::new("python3")
        .arg("-c")
        .arg(include_str!("../../dashboard/replay.py"))
        .arg("--bin-dir")
        .arg(exe.parent().unwrap())
        .args(env::args_os().skip(1))
        .status()?;
    std::process::exit(status.code().unwrap_or(1))
}
