# Performance and Optimization

## Principle

Every optimization must improve a measured workload without making the runtime less stable. A switch is not considered complete because it compiles or because it improves one synthetic benchmark.

## Existing mechanisms

Azram already includes a shader cache, pipeline cache, graphics profiles, heap readiness caching, descriptor synchronization, indirect draw planning, texture management, write-combined memory handling, GPU/CPU sampling hooks, and async submission switches.

The real-time controller in `azram-core` consumes sustained frame, GPU, CPU, and idle measurements. It can enable reversible pressure responses and restore defaults after recovery.

## Baseline requirements

Before measuring an optimization, record:

- CPU model and core affinity.
- GPU model and VRAM.
- Driver version.
- OS and compositor.
- Proton or Wine version.
- Azram build and commit.
- Graphics profile and every environment override.
- Scene or cutscene name.
- Resolution and output mode.
- Frame time, GPU time, submit time, idle time, memory, and device-loss count.

One run is insufficient. Compare repeated runs in the same scene.

## Optimization layers

### CPU and submit thread

- Reduce repeated descriptor and heap scans.
- Reuse recording and page-readiness snapshots.
- Coalesce title page mappings and copies.
- Split expensive indirect draw work into bounded batches.
- Preallocate queues and remove unnecessary locks.
- Pin or partition workers only after measurement.
- Remove polling and logging from hot paths.

### GPU command submission

- Merge compatible barriers.
- Batch resource transitions.
- Prefer async copy queues when measured to improve frame throughput.
- Avoid idle queue waits except on explicit synchronization boundaries.
- Keep submission windows bounded and reversible.
- Backpressure queue growth instead of accumulating delayed work.

### Shader translation

- Fingerprint shader containers with the complete translator and host key.
- Warm likely pipelines before the scene reaches the first use.
- Separate shader translation from pipeline creation.
- Parallelize independent shader jobs.
- Prioritize shaders used by visible or near-term draw sequences.
- Reuse pipeline libraries and content-addressed shader entries.

### Memory and texture streaming

- Account for CPU and GPU memory together.
- Set streaming priorities from descriptor usage, distance, and view frequency.
- Evict idle textures before increasing title/host memory pressure.
- Avoid mapping pool pages individually when batch mapping is stable.
- Roll back cache or streaming changes after frame-rate or image regressions.

### Linux/Proton

- Profile DXVK and VKD3D state independently.
- Test synchronous and async pipeline behavior.
- Track Wine process synchronization overhead.
- Measure GPU idle time caused by host queue stalls.
- Compare native Steam Proton and Flatpak Steam layouts.
- Keep Proton-specific fixes behind profile or environment switches.

## Real-time policy

The controller should classify:

- GPU bottleneck.
- CPU/submit bottleneck.
- Memory pressure.
- Streaming stall.
- Pipeline or shader compile stall.
- Compositor/presentation stall.
- Device-loss or driver hang risk.

A policy may change only one class at a time. The runtime must restore defaults after sustained recovery and after a device loss.

## Acceptance criteria

An optimization can be enabled by default only if it has:

- Repeated measurements showing improvement or neutral impact.
- No device-loss, image, or crash regression.
- Tested coverage on at least one NVIDIA and one AMD system where applicable.
- A documented rollback switch.
- No proprietary assets or derived measurements committed to the repository.

## Reporting

Reports should include only reproducible figures and machine metadata. Logs, shader dumps, screenshots, game files, cache files, and paths must remain outside the repository and outside public reports unless explicitly reviewed by the tester.
