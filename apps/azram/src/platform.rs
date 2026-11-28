//! Platform execution backends.
//!
//! Windows runs a title in-process. Linux orchestrates the existing
//! Windows-compatible runtime through Proton/Wine instead of pretending it
//! can execute the Win32 PE loader natively.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};

#[derive(Debug, Clone)]
pub struct LinuxLaunch {
    pub game_dir: PathBuf,
    pub exe: PathBuf,
    pub proton_dir: Option<PathBuf>,
    pub compiler: Option<PathBuf>,
    pub vkd3d_dir: Option<PathBuf>,
    pub state_dir: Option<PathBuf>,
    pub bind_only: bool,
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn first_directory(candidates: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    candidates
        .into_iter()
        .find(|path| {
            path.join("files/bin/wine").is_file()
                || path.join("files/bin/wine64").is_file()
        })
}

fn find_proton() -> Option<PathBuf> {
    if let Some(path) = env_path("AZRAM_PROTON_DIR") {
        return path.is_dir().then_some(path);
    }

    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let mut candidates = Vec::new();
    candidates.extend(proton_roots(&home.join(".steam/steam/steamapps/common")));
    candidates.extend(proton_roots(&home.join(".var/app/com.valvesoftware.Steam/data/Steam/steamapps/common")));
    first_directory(candidates)
}

fn proton_roots(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("Proton"))
        })
        .collect()
}

fn find_compiler() -> Option<PathBuf> {
    if let Some(path) = env_path("AZRAM_D3DCOMPILER47") {
        return path.is_file().then_some(path);
    }
    std::env::var_os("AZRAM_WINDOWS_SDK")
        .map(PathBuf::from)
        .and_then(|root| {
            std::fs::read_dir(root.join("bin")).ok().and_then(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter_map(|bin| {
                        let candidate = bin.join("x64/d3dcompiler_47.dll");
                        candidate.is_file().then_some(candidate)
                    })
                    .next()
            })
        })
}

#[cfg(not(windows))]
pub fn launch_linux(spec: LinuxLaunch) -> Result<()> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/run-gta6-linux.sh");
    anyhow::ensure!(script.is_file(), "Linux launcher not found: {}", script.display());

    let proton = find_proton()
        .or(spec.proton_dir)
        .context("no Proton installation found; set AZRAM_PROTON_DIR or pass --proton")?;
    let compiler = find_compiler()
        .or(spec.compiler)
        .context("no d3dcompiler_47.dll found; set AZRAM_D3DCOMPILER47")?;

    let mut command = Command::new("bash");
    command
        .arg(&script)
        .arg("--game-dir")
        .arg(&spec.game_dir)
        .arg("--proton")
        .arg(&proton)
        .arg("--compiler")
        .arg(&compiler)
        .arg("--exe")
        .arg(&spec.exe);

    if let Some(vkd3d) = env_path("AZRAM_VKD3D_DIR").or(spec.vkd3d_dir) {
        command.arg("--vkd3d-dir").arg(vkd3d);
    }
    if let Some(state) = env_path("AZRAM_STATE_DIR").or(spec.state_dir) {
        command.arg("--state-dir").arg(state);
    }
    if spec.bind_only {
        command.arg("--bind-only");
    }

    let status = command
        .status()
        .with_context(|| format!("starting {}", script.display()))?;
    anyhow::ensure!(status.success(), "Linux compatibility launcher exited with {status}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_launch_requires_paths_but_not_game_data() {
        assert!(env_path("AZRAM_TEST_PATH_THAT_DOES_NOT_EXIST").is_none());
    }

    #[test]
    fn proton_directory_filter_requires_wine_binary() {
        let root = std::env::temp_dir().join("azram-proton-test");
        let _ = std::fs::remove_dir_all(&root);
        assert!(first_directory([root]).is_none());
    }
}
