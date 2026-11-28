# Azram

Azram is an experimental Xbox Series compatibility runtime for Grand Theft Auto VI and, over time, other Xbox Series titles.

> **Development status:** Azram is publicly available while it is still under active development. Compatibility, performance, Linux support, and gameplay correctness are incomplete and change frequently. Ready-made builds or Linux packages do not imply a completed or playable release.

It combines an Xbox-oriented executable loader, console API implementation, Direct3D 12 translation layer, shader compiler, GPU work scheduler, and Linux/Proton launch backend. Azram does not ship, purchase, download, or provide the game executable or any build of it. The user supplies a compatible Xbox Series build and installation they already have access to. Azram is not a storefront or game distributor, and all generated data remains outside the source repository.

> **Project status:** Linux support is under active development. The native Linux frontend and Proton orchestration compile, while full native in-process execution remains a Windows/Wine compatibility path. Do not treat Linux as feature-complete gameplay support.

## What Azram does

Azram runs an Xbox Series x86-64 PE image inside a compatibility host:

1. Reads and prepares the title executable.
2. Maps the title image and packaged title DLLs.
3. Resolves console imports to Azram HLE implementations, host APIs, title DLL exports, or explicit stubs.
4. Recreates Xbox D3D12.X command streams on the host graphics backend.
5. Converts Xbox shader containers into DXIL through the existing translator and cache.
6. Records timing, memory, pipeline, and GPU activity for profile-guided optimization.
7. Keeps generated caches, saves, logs, and screenshots outside the repository.

## Supported execution paths

### Windows

The reference execution path is native Windows 10/11 x64:

- In-process PE loading and relocation.
- Windows TLS, unwind, exception, thread, and crash handling.
- Native Direct3D 12/DXGI host device.
- DirectX shader compiler and pipeline validation integration.
- Full diagnostics and measurement scripts.

### Linux

Linux uses the existing Steam/Proton compatibility boundary:

- Builds a native Linux `azram` frontend.
- Discovers Steam or Flatpak Proton installations.
- Creates a dedicated Wine prefix.
- Configures DXVK, VKD3D-Proton, and `d3dcompiler_47.dll`.
- Starts the Windows-compatible Azram runtime in Proton.
- Keeps prefix, shader cache, saves, and logs under XDG user data.

A native Linux PE/Xbox loader is not yet implemented. Linux is therefore a platform-integrated Proton launcher and validation target, not a replacement for the Windows runtime.

## Requirements

### Linux

- Linux x64 distribution.
- Rust toolchain pinned by `rust-toolchain.toml`.
- Steam Flatpak or a standard Steam Proton installation.
- Proton 11 or a compatible tested version.
- Vulkan-compatible GPU drivers.
- VKD3D-Proton/DXVK compatible with the selected Proton build.
- A native x64 `d3dcompiler_47.dll`.
- A compatible Xbox Series build and installation the user already has access to. Azram does not obtain or distribute it.

### Windows

- Windows 10/11 x64.
- AVX2-capable CPU.
- Direct3D 12 graphics device supporting Shader Model 6.6 and mesh shaders.
- Rust toolchain and pinned target.

## Build

### Linux

```sh
rustup toolchain install
cargo build --release --locked --target x86_64-unknown-linux-gnu -p azram
cargo check --workspace --all-targets --locked --target x86_64-unknown-linux-gnu
cargo test --workspace --locked --target x86_64-unknown-linux-gnu
```

The Linux launcher binary is:

```sh
target/x86_64-unknown-linux-gnu/release/azram
```

### Windows

```powershell
rustup toolchain install
cargo build --release --locked --target x86_64-pc-windows-msvc -p azram
cargo test --workspace --locked --target x86_64-pc-windows-msvc
```

## Configuration

Azram reads `azram.toml`, unless `AZRAM_CONFIG` names another configuration file.

```toml
[paths]
game_dir = '/absolute/path/to/game'
cache_dir = '/home/user/.cache/azram/cache'
data_dir = '/home/user/.local/share/azram/data'

[graphics]
profiles = ['base']
async_submit = true
async_present = true
```

Linux backend variables:

```sh
export AZRAM_PROTON_DIR='/path/to/Proton 11.0'
export AZRAM_D3DCOMPILER47='/path/to/d3dcompiler_47.dll'
export AZRAM_VKD3D_DIR='/path/to/vkd3d-proton/x64'
export AZRAM_STATE_DIR="$XDG_DATA_HOME/azram/proton"
export AZRAM_GAME_DIR='/path/to/game'
```

Run the Linux backend:

```sh
./target/x86_64-unknown-linux-gnu/release/azram run --execute \
  --proton "$AZRAM_PROTON_DIR" \
  --compiler "$AZRAM_D3DCOMPILER47" \
  --vkd3d-dir "$AZRAM_VKD3D_DIR" \
  --state-dir "$AZRAM_STATE_DIR"
```

Bind imports without executing title code:

```sh
./target/x86_64-unknown-linux-gnu/release/azram run --bind-only
```

Show resolved configuration:

```sh
azram config
azram config --graphics
```

## Linux launcher

Use the Linux wrapper from the checkout:

```sh
chmod +x run-gta6.sh scripts/run-gta6-linux.sh scripts/measure-linux.sh
./run-gta6.sh \
  --game-dir '/path/to/game' \
  --proton '/path/to/Proton 11.0' \
  --compiler '/path/to/d3dcompiler_47.dll'
```

## Linux launcher script

The Linux script provides Flatpak Steam access, audio socket checks, dedicated Proton state, and Vulkan DLL overrides:

```sh
./scripts/run-gta6-linux.sh \
  --game-dir '/path/to/game' \
  --proton '/path/to/Proton 11.0' \
  --compiler '/path/to/d3dcompiler_47.dll' \
  --vkd3d-dir '/path/to/vkd3d-proton/x64'
```

Use `--bind-only` to validate imports without starting the title. Use `--state-dir` to isolate prefix, caches, and saves.

## Shader translation and real-time optimization

### Existing translation pipeline

The shader translator:

- Parses Xbox shader containers and native instruction streams.
- Builds intermediate SSA and structured control flow.
- Rewrites wave, LDS, GDS, barrier, resource, and scalar behavior.
- Generates host shaders and pipeline identities.
- Stores translated shaders in a content-addressed cache.
- Reuses pipeline libraries across compatible runs.
- Separates pipeline creation from shader conversion.

### Real-time controller

A conservative controller already provides a testable core for frame-pressure adaptation:

- Uses sustained frame, GPU, CPU, and GPU-idle measurements.
- Enables optional prefetch and asynchronous submission under sustained pressure.
- Reverses optional actions after sustained recovery.
- Ignores invalid samples.
- Avoids profile changes with a single frame as evidence.

It is an optimization foundation, not yet a claim of in-game automatic speedups.

### Planned runtime optimizers

Future implementation should include:

- GPU sampling and CPU sampling profiles.
- Per-frame bottleneck classification.
- Shader pipeline prewarming from observed draw sequences.
- Descriptor recording readiness caches.
- Coalesced page-mapping copies.
- Split indirect dispatch planning.
- Texture-streaming priority queues.
- Adaptive submit windows and async-present policies.
- Warm pipeline-library replay.
- Linux-specific Proton/vkd3d timing validation.
- Automatic rollback after device loss or frame-rate regression.

Every optimization must be measurable against a baseline and safe to disable. Optimizations should remain opt-in until testing confirms stability across GPU vendors.

## Asset and state policy

Azram never stores the game, its executable, proprietary assets, shader dumps, extracted tables, screenshots, logs, or caches in the repository.

Generated locations:

- Cache: `$XDG_CACHE_HOME/azram/cache` or `$AZRAM_CACHE_DIR`.
- Persistent data: `$XDG_DATA_HOME/azram/data` or `$AZRAM_DATA_DIR`.
- Proton state: `$XDG_DATA_HOME/azram/proton` or `$AZRAM_STATE_DIR`.
- Windows cache/data defaults: `%LOCALAPPDATA%\azram`.

The policy is enforced by `azram-core` and by `cargo xtask policy`.

## Repository layout

| Path | Purpose |
|---|---|
| `apps/azram` | CLI and platform launch backend |
| `crates/azram-core` | configuration, policy, graphics plans, logging, optimizer |
| `crates/azram-loader` | PE preparation and Windows loader infrastructure |
| `crates/azram-hle` | Xbox API implementations |
| `crates/azram-gpu` | D3D12.X command translation and host GPU state |
| `crates/azram-shader` | shader parsing, SSA, lowering, and DXIL emission |
| `crates/azram-formats` | texture and audio format support |
| `crates/azram-pipeline` | content-addressed cache and converter interface |
| `crates/azram-game` | title-specific build identity and hooks |
| `crates/azram-pe` | PE32+ reading and import analysis |
| `scripts/run-gta6-linux.sh` | Linux Proton/Steam launcher |
| `docs/` | architecture and engineering measurements |

## Development

```sh
cargo xtask install-hooks
cargo xtask policy
cargo test --workspace --locked --target x86_64-unknown-linux-gnu
cargo clippy --workspace --all-targets --locked --target x86_64-unknown-linux-gnu
```

### Contribution rules

- Keep proprietary game data outside the repository.
- Do not commit generated shaders, caches, binaries, logs, screenshots, or dumps.
- Add tests that use synthetic data or public format constants.
- Gate Windows APIs behind `cfg(windows)`.
- Gate Linux Proton orchestration behind `cfg(not(windows))`.
- Verify each optimization before enabling it in a profile.
- Preserve the ability to roll performance settings back at runtime.

## Documentation

- [Architecture](docs/architecture.md)
- [Asset policy](docs/asset-policy.md)
- [Linux port plan](docs/linux-port.md)
- [Performance roadmap](docs/performance.md)
- [Engineering notes](docs/notes/README.md)
- [Project TODO](TODO.md)

## License

Azram is licensed under GPL-3.0-or-later. See [LICENSE](LICENSE).

Grand Theft Auto and related names are trademarks of their respective owners. Azram is not affiliated with or endorsed by those owners.

## Windows-only legacy tools

The following tools remain available for Windows users and Windows-specific measurements:

- `run-gta6.ps1`
- `start-measure.cmd`
- `scripts/measure-gta6.ps1`
- `scripts/measure-run.ps1`
- `scripts/shot-run.ps1`

Linux replacements are `run-gta6.sh`, `scripts/run-gta6-linux.sh`, and `scripts/measure-linux.sh`. Linux release packages do not contain `.ps1` or `.cmd` launcher scripts.
