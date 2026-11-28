# Linux Port Plan

## Scope

Azram already supports a Linux build of the frontend and a Proton/Wine compatibility launcher. Full title execution is not native Linux execution. The Windows PE loader and host Direct3D implementation continue to run inside the Proton/Wine compatibility environment.

The long-term goal is native Linux orchestration and, wherever practical, native Linux implementations of platform-neutral and translator components. Native Wine/Windows execution semantics remain required until a native Xbox PE runtime exists.

## Implemented

- Native Linux target in `rust-toolchain.toml`.
- Linux frontend build for `azram`.
- Linux/Windows CI split.
- Linux game-folder discovery.
- Proton environment discovery.
- Dedicated Wine prefix state.
- DXVK/VKD3D/Direct3D compiler setup in the shell launcher.
- Linux-only launcher CLI options.
- Asset-policy and derived-data checks shared across platforms.
- Platform-neutral shader IR and format crates.
- Conservative real-time performance controller core.

## Execution model

```text
Linux CLI
  -> select game and Proton paths
  -> create isolated prefix/state
  -> copy DXVK/VKD3D/compiler DLLs
  -> start Windows Azram executable through Proton Wine
  -> existing Windows loader/HLE/GPU/runtime executes title
```

## Remaining native implementation

### P0: Launcher reliability

- Validate Flatpak and native Steam layouts automatically.
- Detect the newest compatible Proton installation.
- Resolve VKD3D and DXVK versions without manual flags.
- Verify PulseAudio/PipeWire availability inside Flatpak.
- Check GPU and Vulkan driver compatibility before launch.
- Provide structured diagnostics for missing DLLs and DLL overrides.

### P0: Loader and execution bridge

- Verify PE TLS callbacks through Wine/Proton.
- Verify exception/unwind behavior.
- Verify thread interception and static TLS isolation.
- Verify title DLL mapping and late dynamic loading.
- Improve Wine crash reports and symbol resolution.
- Preserve Windows virtual-memory assumptions in write-combined regions.

### P1: GPU and presentation

- Detect Wine, DXVK, VKD3D-Proton, and GPU runtime versions.
- Validate DXGI and D3D12 feature support.
- Verify fullscreen/borderless presentation under compositor and Wayland.
- Measure descriptor-heaps, queue, pipeline, and copy behavior in Proton.
- Build Linux GPU profiles with real hardware measurements.
- Add device-loss recovery and reconnect behavior.

### P1: Input and audio

- Keep gamepad support through Wine/XInput when possible.
- Verify keyboard and raw input paths.
- Add Linux-native controller discovery as a future backend.
- Validate PulseAudio and PipeWire output and latency.
- Implement safe audio mixing and fallback behavior.

### P2: Native runtime

A native Linux PE loader would require:

- Linux process and ELF address-space integration.
- PE image mapping and section protection.
- Win32 ABI and NT status emulation.
- TLS, exception, unwind, loader, and thread stubs.
- Host resource and memory semantics.
- Host D3D12 or Vulkan translation implementation.

This is a separate runtime architecture and should not be claimed until executable code is actually loaded and running outside Proton/Wine.

## Distribution

Linux should ship:

- Native `azram` frontend.
- `run-gta6-linux.sh` launcher.
- `azram.example.toml`.
- License and third-party notices.
- Optional launcher package metadata for supported distributions.

The Windows release artifact remains separate.

## Validation matrix

Test every Linux change with:

- Native backend build and unit tests.
- Flatpak Steam and native Steam layouts.
- AMD, NVIDIA, and Intel Vulkan drivers.
- Proton stable and Proton experimental releases.
- PipeWire and PulseAudio hosts.
- X11 and Wayland compositors.
- Distinct Wine prefixes per configuration.
- Bind-only startup before title execution.
- Cache and state directories outside the source checkout.

A checkmark should require a reproducible report with CPU, GPU, driver, Proton, Wine, compositor, and frame result. It should not depend only on a successful command start.
