# Linux Architecture

## Overview

Azram keeps platform-independent compatibility analysis and shader generation separate from host process execution.

```text
Linux CLI
  | discovers game, Proton, compiler, and state paths
  v
Platform Backend
  | validates external paths and state directories
  v
Proton/Wine Process
  | Windows-compatible Azram executable
  v
Azram Loader -> Azram HLE -> Azram GPU -> VKD3D/DXGI -> Vulkan
```

The Linux backend orchestrates the Windows runtime. It does not yet execute an Xbox PE image natively inside the Linux process.

## Backend responsibilities

### Linux CLI

- Parse Linux-specific run options.
- Resolve the game folder from configuration or Linux game directories.
- Discover Proton installations.
- Discover `d3dcompiler_47.dll`.
- Select cache, data, and prefix state outside the repository.
- Start the existing Proton launcher.

### Proton launcher

- Initialize a dedicated Wine prefix.
- Mount the game, executable, Proton, compiler, and state directories.
- Keep the title offline.
- Configure DXVK and VKD3D DLL overrides.
- Expose only required read-only paths.
- Prevent state or game paths from overlapping source directories.
- Serialize concurrent launches with a lock file.

### Windows-compatible runtime

- Prepare and load PE images.
- Implement Xbox HLE exports.
- Translate D3D12.X command streams.
- Translate and cache shaders.
- Apply graphics profiles and real-time optimization switches.

## Platform-neutral components

The following components do not require a Windows process to exist:

- Configuration and asset policy.
- PE32+ structural parsing.
- Game build identity and format parsing.
- Shader container parsing.
- Shader intermediate representation and structure analysis.
- Content-addressed shader cache.
- Real-time performance controller.
- Measurement configuration and synthetic tests.

## Platform-specific components

Windows-only components include:

- PE image loading and static TLS.
- Windows exception/unwind handling.
- Win32 thread and crash bridges.
- Direct3D 12/DXGI host resources.
- DXIL validation and D3D12 pipeline compilation.
- Windows console, dialog, and input APIs.

Linux uses the existing implementations through Proton until native equivalents are available.

## Runtime data flow

```text
frame measurements
  -> azram-core optimizer
  -> reversible graphics actions
  -> GPU/HLE profile switches
  -> submit/texture/shader policies
  -> host D3D12/VKD3D
```

Optimization decisions must be reversible and must not alter user configuration files.

## Cache boundaries

```text
repository  : source, policies, tests
cache       : translated shaders, pipeline libraries, profiling samples
persistent  : saves and title storage
prefix      : Wine/Proton state
logs        : crash and diagnostics outside repository
```

No cache entry or state file can become a repository file.

## Future native target

A later native target will need a separate executable execution backend and host graphics backend. It will not be introduced as a Linux cfg flag alone. It will require implementation and validation of PE execution, Win32 ABI/NT behavior, thread lifecycle, exception handling, virtual memory, and host graphics APIs.
