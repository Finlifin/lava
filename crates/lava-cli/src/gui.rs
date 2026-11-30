//! Small desktop launcher; the editor remains in lava.exe.
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(windows)]
mod windows_shortcut;

#[cfg(windows)]
fn run() -> Result<i32, Box<dyn std::error::Error>> {
    use std::{
        env, fs,
        io::Write,
        os::windows::process::CommandExt,
        process::{Command, Stdio},
    };

    let exe = env::current_exe()?;
    let folder = exe.parent().ok_or("launcher has no parent directory")?;
    let args: Vec<_> = env::args_os().skip(1).collect();
    if exe.file_stem().is_some_and(|name| {
        name.to_string_lossy()
            .eq_ignore_ascii_case("Create-Lava-Shortcut")
    }) || args.first().is_some_and(|arg| arg == "--create-shortcut")
    {
        windows_shortcut::create(folder)?;
        return Ok(0);
    }

    // Real file handles are supplied even when Explorer gives us no standard handles.
    // Keep a per-launch log so a failed child never disappears without diagnostics.
    let log_dir = env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("Lava")
        .join("logs");
    fs::create_dir_all(&log_dir)?;
    let log_path = log_dir.join(format!("launch-{}.log", std::process::id()));
    let mut log = fs::File::create(&log_path)?;
    let target = folder.join("lava.exe");
    writeln!(log, "Launching {}", target.display())?;
    let result = Command::new(&target)
        .args(args)
        // Preserve the caller's cwd: relative file arguments must not change meaning.
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW (supported before Win10 1709)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log.try_clone()?)
        .status();
    match result {
        Ok(status) => {
            writeln!(log, "Exit: {status}")?;
            Ok(status.code().unwrap_or(1))
        }
        Err(error) => {
            writeln!(log, "Could not start lava.exe: {error}")?;
            Err(format!(
                "Could not start {}: {error}\nLog: {}",
                target.display(),
                log_path.display()
            )
            .into())
        }
    }
}

#[cfg(windows)]
fn main() {
    let code = match run() {
        Ok(code) => code,
        Err(error) => {
            windows_shortcut::show_error(&error.to_string());
            1
        }
    };
    std::process::exit(code);
}

#[cfg(not(windows))]
fn main() {
    eprintln!("lava-gui is a Windows desktop launcher; use lava on this platform.");
    std::process::exit(1);
}
