# Architecture

```
 user's files (outside repo)             Azram Legacy
 ───────────────────────────             ─────────────────────────────────────────
 game assets ──────────────────────────► azram-pipeline + azram-game
                                         (azram-formats, azram-shader)
                                                    │
                                                    ▼
                                         cache_dir: converted data
                                                    │
 game executable ─► azram-loader ────► title code (native x86-64)
                    prepare, map, bind      │ imports
                                            ▼
                                         azram-hle ── host Windows (shared APIs)
                                            │ D3D12.X
                                            ▼
                                         azram-gpu ─► host D3D12
                                            │ shaders at pipeline creation
                                            ▼
                                         azram-shader ◄─► cache_dir
```

## Platform backends

Windows executes the compatibility runtime inside the native Windows process.
Linux currently starts the Windows-compatible runtime in a dedicated Proton/Wine prefix and uses VKD3D/DXGI for the host graphics stack. Native Linux PE loading is planned, not implemented.

See [Linux architecture](architecture-linux.md) and [Linux port plan](linux-port.md).

Shaders are translated when the title creates a pipeline, from the bytes it
passes, wherever it loaded them from (executable, archive, memory).
Converting them ahead of time from files is only a warm-up.

## Crates

| Crate | Role |
|-------|------|
| `azram-core` | config, asset-policy guard, logging |
| `azram-pe` | read-only PE32+ and import-library analysis |
| `azram-loader` | prepare, map, bind and start the title image |
| `azram-hle` | console API implementations, host pass-through policy |
| `azram-gpu` | D3D12.X objects, command lists and GPU memory → host D3D12 |
| `azram-shader` | Xbox shader containers → host shaders |
| `azram-formats` | the GPU's texture layouts (sizes, tiling, detiling), audio codecs; planned: BCPack |
| `azram-pipeline` | converter trait, content-addressed cache |
| `azram-game` | the title-specific formats, build identities, hooks |
| `apps/azram` | command-line front end |
| `xtask` | asset-policy check, git hooks |
| `tests/fixtures/hle-probe` | a stand-in "title" (our own code) for loader tests |

Everything except `azram-game` is platform-level and can be tested with
any Xbox Series title.

## Import resolution

For every `dll!function` the title imports, in order:

1. our implementation in `azram-hle::modules` (always wins);
2. the host's own function, if `HostPolicy` allows that DLL;
3. an export of a DLL the title ships beside its executable, mapped like
   the executable (only DLLs neither of the above serves);
4. a generated stub that names the import when called (`--unimplemented
   trap` breaks into the debugger and aborts; `zero` logs once and returns 0).

`LoadLibrary*` of a console-only DLL we implement (e.g. `xgameruntime.dll`)
returns a pseudo handle; `GetProcAddress` on it finds our functions.
`LoadLibrary*` of a title DLL returns its mapped image, mapping it first if
nothing imports it. By name, as by import, a title gets only host DLLs
`HostPolicy` passes through, and `GetProcAddress` on one returns our
override where import binding would.
`QueryApiImpl` hands out our runtime objects by provider and interface id
(`azram-hle::modules::xgameruntime` lists the areas); online areas answer
as an offline console. Game saves are files under `AZRAM_DATA_DIR`.

Title storage is a drive on the console, and titles build paths on that.
`azram-hle::modules::files` binds every path-taking title import
(kernel32 and the C/C++ runtime) and rewrites paths on a virtual drive to
the host folder behind it; persistent local storage is one such drive over
a folder under `AZRAM_DATA_DIR`. Other paths reach the host unchanged.

An exe's code reaches its static TLS as slot 0; mapped as a DLL it gets
another slot, so the loader redirects those loads (`azram-loader::tls`).
`azram run --execute` installs a crash reporter that names faults as
`module+rva` and unwinds the faulting thread's stack
(`azram-loader::crash`).

`azram census` shows this classification without running anything (it
does not map title DLLs; `azram run` without `--execute` does).

## Shaders

`azram_shader::ir::build` turns a native program into SSA, one
instruction per machine instruction. `azram_shader::structure` then
removes EXEC: lane masks become per-lane booleans, wave-wide mask tests
become per-lane branches, and vector instructions keep a guard only where
a lane can reach them with its EXEC bit clear. `azram_shader::resource`
traces each descriptor and scalar memory address to the root parameter it
comes from (table, heap, root descriptor or constant). A descriptor a
waterfall loop reads from the first lane (`v_readfirstlane_b32`) is traced
to the per-lane load or choice that gives each lane its own (a mask's
`v_cndmask_b32`, or an if/else whose arms each set it: traced on the paths
the lanes take, from structurisation), and accessed with a non-uniform heap
index in one pass. `azram translate`
runs every shader it finds (containers, SGD5 files) through these and
lists what they cannot handle yet.
