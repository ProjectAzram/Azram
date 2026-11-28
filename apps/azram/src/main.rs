//! `azram`: the command-line front end.
//!
//! Every command reads the user's own files and writes only to stdout or to
//! the user's cache directory (outside the repository).

mod census;
mod find;
mod graphics;
mod inspect;
mod platform;
mod run;
mod shader;
#[cfg(windows)]
mod translate;

use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{CommandFactory, Parser, Subcommand, ValueEnum};

/// The build number the Release workflow sets (`git rev-list --count` of
/// the commit), or `local` for a build made anywhere else.
const BUILD: &str = match option_env!("RELEASE_BUILD_NUMBER") {
    Some(n) if !n.is_empty() => n,
    _ => "local",
};

/// The commit the Release workflow built, or `local`.
const COMMIT: &str = match option_env!("RELEASE_BUILD_COMMIT") {
    Some(c) if !c.is_empty() => c,
    _ => "local",
};

#[derive(Parser)]
#[command(
    name = "azram",
    version,
    about = "Run an Xbox Series title natively on Windows. Without a command, in a console \
             (as when azram.exe is double-clicked), it asks what it needs and starts the game."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Print this program's version, release build number and commit as
    /// `key=value` lines (`local` for a build not made by the Release
    /// workflow). The launcher compares the build number with the newest
    /// release.
    Version,
    /// Summarise one PE image: headers, sections, imports, TLS, build id.
    Inspect {
        file: PathBuf,
        /// List every imported function.
        #[arg(long)]
        imports: bool,
        /// List every exported function.
        #[arg(long)]
        exports: bool,
    },
    /// Aggregate the imports of every PE image under the given paths and
    /// show which ones our runtime covers. Defaults to the configured
    /// game and test-title directories.
    Census {
        paths: Vec<PathBuf>,
        /// Do not count host pass-through as covered.
        #[arg(long)]
        strict: bool,
        /// List every missing `dll!function`, most used first.
        #[arg(long)]
        missing: bool,
    },
    /// List the `dll!export` pairs an import library describes.
    LibExports {
        lib: PathBuf,
        /// List every export, not just per-DLL counts.
        #[arg(long)]
        list: bool,
    },
    /// Find shader containers in files or directories (also inside engine
    /// archives, if uncompressed) and report their layout.
    ShaderInfo {
        paths: Vec<PathBuf>,
        /// Print one line per container found.
        #[arg(long)]
        verbose: bool,
        /// Also list the decoded native instructions (implies --verbose).
        #[arg(long)]
        disasm: bool,
    },
    /// Run every shader found (containers, SGD5 files) through the
    /// translator and report what it cannot handle yet.
    #[cfg(windows)]
    Translate {
        paths: Vec<PathBuf>,
        /// Check emitted DXIL with dxil.dll's validator (`AZRAM_DXIL`,
        /// else the newest Windows SDK's).
        #[arg(long)]
        validate: bool,
        /// Also create a host D3D12 pipeline for each emitted shader.
        #[arg(long)]
        pipelines: bool,
        /// Print one line per program and outcome.
        #[arg(long)]
        list: bool,
        /// Worker threads (default: every logical core).
        #[arg(long)]
        jobs: Option<usize>,
        /// Warm the run's shader cache: a file of shader hashes (the 16
        /// hex digits a run's log names a shader by, anywhere in a line);
        /// the containers with those hashes are translated into the
        /// cache and nothing else is done. Set `AZRAM_HOST_WAVE` and
        /// `AZRAM_VIEW_LIMIT` to what the run's log says of the host.
        #[arg(long)]
        warm: Option<PathBuf>,
    },
    /// Prepare, map and bind a title executable; with --execute, run it.
    Run {
        /// The title's executable. Default: the one the game folder's
        /// MicrosoftGame.config names (the folder is asked for once and
        /// saved to azram.toml).
        exe: Option<PathBuf>,
        /// What unimplemented imports do when called.
        #[arg(long, value_enum, default_value_t = Unimplemented::Trap)]
        unimplemented: Unimplemented,
        /// Disable host pass-through (everything must be implemented by us).
        #[arg(long)]
        strict: bool,
        /// Actually start the title. Without it, stop after binding.
        #[arg(long)]
        execute: bool,
        /// The console model the title sees (device type, memory).
        #[arg(long, value_enum, default_value_t = Console::SeriesX)]
        console: Console,
        /// Linux: Proton installation used by the compatibility backend.
        #[cfg(not(windows))]
        #[arg(long)]
        proton: Option<PathBuf>,
        /// Linux: native 64-bit d3dcompiler_47.dll.
        #[cfg(not(windows))]
        #[arg(long)]
        compiler: Option<PathBuf>,
        /// Linux: optional VKD3D-Proton x64 DLL directory.
        #[cfg(not(windows))]
        #[arg(long)]
        vkd3d_dir: Option<PathBuf>,
        /// Linux: prefix, cache and save state directory.
        #[cfg(not(windows))]
        #[arg(long)]
        state_dir: Option<PathBuf>,
        /// Linux: bind imports and stop before starting title code.
        #[cfg(not(windows))]
        #[arg(long)]
        bind_only: bool,
        /// Arguments for the title, after `--` (it reads the whole command
        /// line; a title that relaunches itself passes some).
        #[arg(last = true)]
        title_args: Vec<String>,
    },
    /// Show the resolved configuration and check it.
    Config {
        /// First save this folder as the game folder in azram.toml.
        #[arg(long)]
        game_dir: Option<PathBuf>,
        /// Print the effective graphics settings as JSON, without running a title.
        #[arg(long, conflicts_with = "game_dir")]
        graphics: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Unimplemented {
    Trap,
    Zero,
}

#[derive(Clone, Copy, ValueEnum)]
enum Console {
    SeriesX,
    SeriesS,
}

fn main() -> Result<()> {
    azram_core::logging::init("info");
    // The audio recorder `run` starts for `AZRAM_AUDIO_CAPTURE`.
    #[cfg(all(windows, feature = "diagnostics"))]
    if azram_hle::modules::audio::capture::child() {
        return Ok(());
    }
    let Some(command) = Cli::parse().command else {
        if std::io::stdin().is_terminal() {
            #[cfg(windows)]
            play::run();
        }
        // A script or a launcher has nobody to answer the questions or watch
        // the game: print the usage instead.
        let _ = Cli::command().print_help();
        std::process::exit(2);
    };
    match command {
        Command::Version => {
            print!("{}", version_text());
            Ok(())
        }
        Command::Inspect {
            file,
            imports,
            exports,
        } => inspect::run(&file, imports, exports),
        Command::Census {
            paths,
            strict,
            missing,
        } => census::run(paths, strict, missing),
        Command::LibExports { lib, list } => inspect::lib_exports(&lib, list),
        Command::ShaderInfo {
            paths,
            verbose,
            disasm,
        } => shader::run(paths, verbose || disasm, disasm),
        #[cfg(windows)]
        Command::Translate {
            paths,
            validate,
            pipelines,
            list,
            jobs,
            warm,
        } => {
            graphics::initialize(&azram_core::Config::load()?)?;
            // The warm-up keys its translations on the same host facts a run
            // gets from the device; the switches below still override them.
            if warm.is_some() && !azram_hle::modules::d3d12x::probe_translation_host() {
                eprintln!("no host D3D12 device: the warm-up's shaders may not match a run's cache");
            }
            // `AZRAM_VIEW_LIMIT=<null slot>`: translate as on a host whose view heap is capped
            if let Some(n) = std::env::var("AZRAM_VIEW_LIMIT").ok().and_then(|v| v.parse().ok()) {
                azram_shader::emit::set_view_heap_limit(n);
            }
            // `AZRAM_HOST_WAVE=32`: translate as for a GPU whose waves are at most 32 lanes
            if let Some(n) = std::env::var("AZRAM_HOST_WAVE").ok().and_then(|v| v.parse().ok()) {
                azram_shader::emit::set_host_max_wave(n);
            }
            if let Some(file) = warm {
                return translate::warm(paths, &file, jobs);
            }
            translate::run(paths, validate, pipelines, list, jobs)
        }
        Command::Run {
            exe,
            unimplemented,
            strict,
            execute,
            console,
            title_args: _,
            #[cfg(not(windows))]
            proton,
            #[cfg(not(windows))]
            compiler,
            #[cfg(not(windows))]
            vkd3d_dir,
            #[cfg(not(windows))]
            state_dir,
            #[cfg(not(windows))]
            bind_only,
        } => {
            let exe = match exe {
                Some(exe) => exe,
                None => default_exe()?,
            };
            #[cfg(windows)]
            {
                let _ = (unimplemented, strict, execute, console);
                return run::run(&exe, unimplemented, strict, execute, console);
            }
            #[cfg(not(windows))]
            {
                let cfg = azram_core::Config::load()?;
                let game_dir = cfg.require_game_dir()?.to_owned();
                let spec = platform::LinuxLaunch {
                    game_dir,
                    exe,
                    proton_dir: proton,
                    compiler,
                    vkd3d_dir,
                    state_dir,
                    bind_only: bind_only || !execute,
                };
                let _ = (unimplemented, strict, console);
                return platform::launch_linux(spec);
            }
        }
        Command::Config { game_dir, graphics } => {
            if graphics {
                let plan = graphics::plan(&azram_core::Config::load()?)?;
                println!("{}", plan.to_json()?);
                return Ok(());
            }
            if let Some(dir) = game_dir {
                check_game_dir(&dir)?;
                save_game_dir(&dir)?;
            }
            show_config()
        }
    }
}

/// The executable the game folder's MicrosoftGame.config names. With no
/// folder configured and a terminal to ask in, the folder is asked for and
/// saved to the config file.
fn default_exe() -> Result<PathBuf> {
    use std::io::IsTerminal;
    let cfg = azram_core::Config::load()?;
    let dir = if let Some(dir) = cfg.game_dir.clone() {
        dir
    } else if std::io::stdin().is_terminal() {
        ask_game_dir()?
    } else {
        cfg.require_game_dir()?.to_owned()
    };
    let manifest = dir.join("MicrosoftGame.config");
    let text = std::fs::read_to_string(&manifest)
        .with_context(|| format!("reading {}", manifest.display()))?;
    let name = manifest_exe(&text)
        .with_context(|| format!("{} names no executable", manifest.display()))?;
    Ok(dir.join(name))
}

/// Asks for the game folder until one with a MicrosoftGame.config is given,
/// then saves it.
fn ask_game_dir() -> Result<PathBuf> {
    println!("No game folder is set. Enter the folder containing the compatible Xbox Series build");
    println!("(the one with MicrosoftGame.config in it):");
    read_game_dir()
}

/// Reads folders until one with a MicrosoftGame.config is given, then saves
/// it.
fn read_game_dir() -> Result<PathBuf> {
    use std::io::{BufRead, Write};
    loop {
        print!("> ");
        std::io::stdout().flush()?;
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line)? == 0 {
            anyhow::bail!("no game folder given");
        }
        let dir = PathBuf::from(line.trim().trim_matches('"'));
        if dir.as_os_str().is_empty() {
            continue;
        }
        if let Err(e) = check_game_dir(&dir) {
            println!("{e:#}, try again:");
            continue;
        }
        save_game_dir(&dir)?;
        return Ok(dir);
    }
}

/// Saves `dir` to the config file, and remembers it.
fn save_game_dir(dir: &Path) -> Result<()> {
    let saved = azram_core::Config::save_game_dir(dir)?;
    println!("game folder saved to {}", saved.display());
    remember_game_dir(dir);
    Ok(())
}

/// Remembers `dir` for later builds, whose azram.exe is unpacked to another
/// folder.
fn remember_game_dir(dir: &Path) {
    if let Err(e) = find::remember(dir) {
        println!("WARNING: a later build will not know this folder ({e:#})");
    }
}

/// A game folder holds the title's MicrosoftGame.config and lies outside
/// the repository.
fn check_game_dir(dir: &Path) -> Result<()> {
    anyhow::ensure!(
        dir.join("MicrosoftGame.config").is_file(),
        "no MicrosoftGame.config in {}",
        dir.display()
    );
    azram_core::ensure_outside_repo(dir)?;
    Ok(())
}

/// The `Name` of the manifest's first `<Executable>` element (not
/// `<ExecutableList>`, which holds them).
fn manifest_exe(manifest: &str) -> Option<&str> {
    let mut rest = manifest;
    while let Some(start) = rest.find("<Executable") {
        rest = &rest[start + "<Executable".len()..];
        if !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let tag = &rest[..rest.find('>')?];
        let (at, _) = tag
            .match_indices("Name=\"")
            .find(|(i, _)| tag[..*i].ends_with(char::is_whitespace))?;
        let value = &tag[at + "Name=\"".len()..];
        let name = &value[..value.find('"')?];
        return (!name.is_empty()).then_some(name);
    }
    None
}

/// What `azram version` prints.
fn version_text() -> String {
    format!(
        "version={}\nbuild={BUILD}\ncommit={COMMIT}\n",
        env!("CARGO_PKG_VERSION")
    )
}

fn show_config() -> Result<()> {
    let cfg = azram_core::Config::load()?;
    let status = |p: &Option<PathBuf>| match p {
        Some(p) if p.exists() => format!("{}", p.display()),
        Some(p) => format!("{}  (does not exist)", p.display()),
        None => "(not set)".to_owned(),
    };
    println!(
        "config file : {}",
        cfg.source
            .as_ref()
            .map_or("(none)".into(), |p| p.display().to_string())
    );
    println!("game_dir    : {}", status(&cfg.game_dir));
    println!("cache_dir   : {}", cfg.cache_dir.display());
    println!("data_dir    : {}", cfg.data_dir.display());
    for t in &cfg.test_titles {
        println!("test_title  : {}", status(&Some(t.clone())));
    }
    for p in cfg
        .game_dir
        .iter()
        .chain(&cfg.test_titles)
        .chain([&cfg.cache_dir, &cfg.data_dir])
    {
        if let Err(e) = azram_core::ensure_outside_repo(p) {
            println!("POLICY VIOLATION: {e}");
        }
    }
    Ok(())
}

/// Paths given on the command line, or the configured game + test titles.
pub(crate) fn default_paths(paths: Vec<PathBuf>) -> Result<Vec<PathBuf>> {
    if !paths.is_empty() {
        return Ok(paths);
    }
    let cfg = azram_core::Config::load()?;
    let all: Vec<PathBuf> = cfg.game_dir.into_iter().chain(cfg.test_titles).collect();
    anyhow::ensure!(
        !all.is_empty(),
        "no paths given and none configured (see azram.example.toml)"
    );
    Ok(all)
}

#[cfg(test)]
mod tests {
    use clap::{CommandFactory, Parser};

    use super::{Cli, Command, manifest_exe, version_text};

    #[test]
    fn the_command_line_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn no_arguments_is_no_command() {
        let cli = Cli::try_parse_from(["azram"]).unwrap();
        assert!(cli.command.is_none());
    }

    #[test]
    fn version_is_a_command() {
        let cli = Cli::try_parse_from(["azram", "version"]).unwrap();
        assert!(matches!(cli.command, Some(Command::Version)));
        let cli = Cli::try_parse_from(["azram", "run", "--execute"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Command::Run { execute: true, .. })
        ));
    }

    #[test]
    fn version_text_is_three_key_value_lines() {
        let text = version_text();
        let keys: Vec<&str> = text
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|kv| kv.0)
            .collect();
        assert_eq!(keys, ["version", "build", "commit"]);
        assert!(text.lines().all(|l| !l.ends_with('=')), "{text}");
    }

    #[test]
    fn manifest_exe_is_the_first_executable() {
        let text = r#"<Game><ExecutableList><Executable Name="title.exe" Id="Game" OverrideDisplayName="The Title" /><Executable Name="other.exe" /></ExecutableList></Game>"#;
        assert_eq!(manifest_exe(text), Some("title.exe"));
        assert_eq!(manifest_exe("<Game></Game>"), None);
        assert_eq!(manifest_exe(r#"<Executable Name="" />"#), None);
        assert_eq!(manifest_exe("<Executable
  OverrideName=\"x\"
  Name=\"a.exe\"/>"), Some("a.exe"));
    }
}
