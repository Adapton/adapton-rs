//! Run the Report 45 width sweep beside the installed drivers.
use std::{env, io, process::Command};

fn main() -> io::Result<()> {
    let exe = env::current_exe()?;
    let status = Command::new("python3")
        .arg("-c")
        .arg(include_str!("../../mergesort45.py"))
        .arg("--binary")
        .arg(
            exe.parent()
                .unwrap()
                .join(format!("mergesort45{}", env::consts::EXE_SUFFIX)),
        )
        .args(env::args_os().skip(1))
        .status()?;
    std::process::exit(status.code().unwrap_or(1))
}
