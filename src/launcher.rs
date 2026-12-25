//! Finding and invoking umu-run.

use std::{
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

use crate::options::LaunchOptions;

/// Official umu-launcher release bundled into this application.
const EMBEDDED_UMU_RUN_VERSION: &str = "1.4.4";
const EMBEDDED_UMU_RUN: &[u8] = include_bytes!("../vendor/umu-run-1.4.4");

/// How to invoke umu once it has been located.
#[derive(Clone, Debug)]
pub enum UmuRunner {
    /// The official umu-run zipapp embedded in this binary and extracted to
    /// the user's data directory.
    Embedded(PathBuf),
    /// An executable entry point (for example the installed `umu-run`).
    Script(PathBuf),
    /// A Python entry point (for example `umu/umu_run.py`): run it with
    /// `python3`.
    Python(PathBuf),
}

impl UmuRunner {
    pub fn describe(&self) -> String {
        match self {
            UmuRunner::Embedded(_) => format!("embedded {EMBEDDED_UMU_RUN_VERSION}"),
            UmuRunner::Script(path) => path.display().to_string(),
            UmuRunner::Python(path) => {
                let python = python_command();
                format!("{python} {}", path.display())
            }
        }
    }

    /// Build the command for `umu-run <exe> [args...]` with the configured
    /// environment. The working directory is the folder containing the game
    /// so relative paths used by the game resolve as a user would expect.
    pub fn command(&self, exe: &Path, options: &LaunchOptions) -> Command {
        let mut cmd = match self {
            UmuRunner::Script(script) => Command::new(script),
            UmuRunner::Python(script) | UmuRunner::Embedded(script) => {
                let mut cmd = Command::new(python_command());
                cmd.arg(script);
                cmd
            }
        };

        for (key, value) in options.env_vars() {
            cmd.env(key, value);
        }

        if let Some(dir) = exe.parent() {
            cmd.current_dir(dir);
        }

        cmd.arg(exe);
        for arg in options.args() {
            cmd.arg(arg);
        }

        cmd
    }

    /// Spawn umu-run for `exe` with stdout and stderr captured as pipes, so
    /// the UI can stream the launcher log while the game runs. The child is
    /// returned so the caller can watch its status without leaving a zombie.
    pub fn spawn_captured(&self, exe: &Path, options: &LaunchOptions) -> std::io::Result<Child> {
        self.command(exe, options)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    }
}

fn python_command() -> String {
    std::env::var("PYTHON").unwrap_or_else(|_| "python3".to_string())
}

/// Terminate the launcher process and everything it started (the Proton game
/// window, wineserver, and so on). umu-run starts its game child in a new
/// session, so killing only the direct child is not enough; on Linux the
/// descendant tree is collected from `/proc` first.
pub fn terminate_process_tree(root: u32) {
    #[cfg(target_os = "linux")]
    {
        let mut pids = process_tree(root);
        // Send SIGTERM to descendants first, then the launcher itself.
        for pid in pids.iter().rev() {
            unsafe {
                libc::kill(*pid as i32, libc::SIGTERM);
            }
        }

        // Escalate to SIGKILL for anything still alive a moment later.
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            pids.retain(|pid| std::path::Path::new(&format!("/proc/{pid}")).exists());
            for pid in pids.iter().rev() {
                unsafe {
                    libc::kill(*pid as i32, libc::SIGKILL);
                }
            }
        });
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = root;
    }
}

#[cfg(target_os = "linux")]
fn process_tree(root: u32) -> Vec<u32> {
    use std::collections::HashMap;

    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();

    if let Ok(entries) = std::fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let Some(pid) = entry.file_name().to_str().and_then(|s| s.parse::<u32>().ok())
            else {
                continue;
            };
            let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
                continue;
            };
            // Field 2 is the command in parentheses and may contain spaces.
            let Some(close) = stat.rfind(')') else {
                continue;
            };
            let mut fields = stat[close + 1..].split_whitespace();
            // fields: state, ppid, ...
            let _state = fields.next();
            let Some(ppid) = fields.next().and_then(|s| s.parse::<u32>().ok()) else {
                continue;
            };
            children.entry(ppid).or_default().push(pid);
        }
    }

    let mut result = Vec::new();
    let mut stack = vec![root];
    while let Some(pid) = stack.pop() {
        result.push(pid);
        if let Some(kids) = children.get(&pid) {
            stack.extend(kids.iter().copied());
        }
    }
    result
}

fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        match std::fs::metadata(path) {
            Ok(metadata) => metadata.is_file() && metadata.permissions().mode() & 0o111 != 0,
            Err(_) => false,
        }
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

fn which(bin: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    std::env::split_paths(&path_var)
        .map(|dir| dir.join(bin))
        .find(|path| is_executable(path))
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
}

/// Directory where this application keeps its extracted runtime payload.
fn data_dir() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        let path = PathBuf::from(xdg);
        if path.is_absolute() {
            return Some(path.join("umu-run-gui"));
        }
    }

    home_dir().map(|home| home.join(".local/share/umu-run-gui"))
}

/// Write the embedded zipapp to its versioned cache path when it is missing or
/// outdated. The zipapp is pure Python, so the cache does not depend on the
/// machine architecture.
fn ensure_embedded_runner() -> std::io::Result<PathBuf> {
    let dir = data_dir()
        .ok_or_else(|| std::io::Error::other("cannot determine the user data directory"))?
        .join("runtime");
    std::fs::create_dir_all(&dir)?;

    let path = dir.join(format!("umu-run-{EMBEDDED_UMU_RUN_VERSION}"));
    let up_to_date = std::fs::read(&path)
        .map(|bytes| bytes == EMBEDDED_UMU_RUN)
        .unwrap_or(false);

    if !up_to_date {
        let temp = dir.join(format!(
            ".umu-run-{EMBEDDED_UMU_RUN_VERSION}.{}.tmp",
            std::process::id()
        ));
        std::fs::write(&temp, EMBEDDED_UMU_RUN)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o755))?;
        }

        if let Err(err) = std::fs::rename(&temp, &path) {
            let _ = std::fs::remove_file(&temp);
            return Err(err);
        }
    }

    Ok(path)
}

/// Locate umu-run. The embedded official zipapp is the default; external
/// installations are only used if the embedded payload cannot be prepared.
pub fn find_umu_runner() -> Option<UmuRunner> {
    if let Ok(path) = ensure_embedded_runner() {
        return Some(UmuRunner::Embedded(path));
    }

    find_external_runner()
}

fn find_external_runner() -> Option<UmuRunner> {
    if let Some(dir) = exe_dir() {
        // Same folder: an executable umu-run (or one inside `umu/`).
        for relative in ["umu-run", "umu/umu-run"] {
            let path = dir.join(relative);
            if is_executable(&path) {
                return Some(UmuRunner::Script(path));
            }
        }

        // Same folder: a Python checkout layout.
        for relative in [
            "umu-run.py",
            "umu_run.py",
            "umu/umu_run.py",
            "umu/umu-run.py",
        ] {
            let path = dir.join(relative);
            if path.is_file() {
                return Some(UmuRunner::Python(path));
            }
        }
    }

    if let Some(path) = which("umu-run") {
        return Some(UmuRunner::Script(path));
    }

    if let Some(home) = home_dir() {
        let path = home.join(".local/bin/umu-run");
        if is_executable(&path) {
            return Some(UmuRunner::Script(path));
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::{AngleBackend, QuickOptions};

    #[test]
    fn command_puts_the_exe_first_then_quick_and_extra_flags() {
        let runner = UmuRunner::Script(PathBuf::from("/opt/umu-run"));
        let options = LaunchOptions {
            quick: QuickOptions {
                angle: Some(AngleBackend::Gl),
                ..Default::default()
            },
            extra_args: "-windowed".into(),
            ..Default::default()
        };
        let command = runner.command(Path::new("/games/foo.exe"), &options);

        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            vec!["/games/foo.exe", "--use-angle=gl", "-windowed"]
        );
        assert_eq!(command.get_current_dir(), Some(Path::new("/games")));
    }

    #[test]
    fn python_runner_passes_the_script_before_the_exe() {
        let runner = UmuRunner::Python(PathBuf::from("/opt/umu/umu_run.py"));
        let command = runner.command(Path::new("/games/foo.exe"), &LaunchOptions::default());

        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args, vec!["/opt/umu/umu_run.py", "/games/foo.exe"]);
    }

    #[test]
    fn embedded_runner_uses_python3_and_the_extracted_zipapp() {
        let runner = UmuRunner::Embedded(PathBuf::from("/cache/umu-run-1.4.4"));
        let command = runner.command(Path::new("/games/foo.exe"), &LaunchOptions::default());

        assert_eq!(
            command.get_program().to_string_lossy(),
            python_command(),
        );
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args, vec!["/cache/umu-run-1.4.4", "/games/foo.exe"]);
    }

    #[test]
    fn command_passes_extra_environment() {
        let options = LaunchOptions {
            extra_env: "PROTON_LOG=1".into(),
            wine_prefix: "/tmp/prefix".into(),
            ..Default::default()
        };
        let command = UmuRunner::Script(PathBuf::from("/opt/umu-run"))
            .command(Path::new("/games/foo.exe"), &options);
        let env = |key: &str| {
            command
                .get_envs()
                .find(|(k, _)| *k == std::ffi::OsStr::new(key))
                .and_then(|(_, v)| v)
                .map(|v| v.to_string_lossy().into_owned())
        };
        assert_eq!(env("PROTON_LOG").as_deref(), Some("1"));
        assert_eq!(env("WINEPREFIX").as_deref(), Some("/tmp/prefix"));
    }
}
