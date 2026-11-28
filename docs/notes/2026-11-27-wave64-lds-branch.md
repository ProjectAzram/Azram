# R-10: wave64 programs with LDS read and written in one lane branch on 32-lane cards (`AZRAM_WAVE64_GROUP_WIDE=1`, off by default)

On an RTX 5060 Laptop (at most 32 lanes per wave) three translated compute programs were refused
with `E_INVALIDARG`; the debug layer said they ask for 64-lane waves. One of them dispatches
80x45 groups in the first room every frame, just before a chain of passes that goes down to
1280x720 and back up to 2560x1440 in R11G11B10_FLOAT; with it left out, both images of that chain
were black in every frame shot. `AZRAM_WAVE_WHY=1` gave for them: LDS in a group of more
than 32 threads with an LDS read and write in one per-lane branch region, some with
`v_readlane`, `v_mbcnt` or masks read as data.

## Why they keep 64

A console wave of 64 lanes runs as two host waves of 32, which exchange cross-lane values
through LDS dwords and meet at a group barrier before every LDS access. A barrier must be reached
by every thread of the group, so it cannot stand inside a per-lane branch. Around such a branch
the waves meet where it starts and ends (`lds_meetings`), but a read and a write inside one
branch region cannot be ordered that way, and the program kept 64 lanes. The existing way out,
taking the branch wave-wide (`AZRAM_WAVE_WIDE=1`), was limited to groups of one console wave:
with several, each console wave decides on its own and a barrier inside the branch waits for
threads that never come.

## What changed

- `AZRAM_WAVE_WHY=1` now says which reason forces 64 (`forced-by=[...]`, with the offsets of
  the blocks), and `azram-gpu` logs it with the program's hash on a `shader keeps 64-lane waves`
  line after `shader translated`. Programs taken from the disk cache are not translated again,
  so clear the cache or warm it with the switch set. It prints only; nothing else changes.
- `AZRAM_WAVE64_GROUP_WIDE=1` (off by default) lets the wave-wide retry run in groups of any
  size. Each wave-wide branch is then taken by every thread of the group: a constant, never a
  decision that differs between threads, so the barriers inside it are reached by all. That is
  exact only where running the region in a console wave that would have skipped it changes
  nothing, and `forced_wide` checks this for each branch:
  - the branch skips a region: one way is its post-dominator, and there is no loop in the region;
  - every vector instruction in the region is off in every lane that does not want it (EXEC
    stays its guard; checked on the lane conditions with `Bools::meet`);
  - no scalar code in it writes memory or sends messages, and there is no `v_writelane`;
  - nothing after it reads a scalar, SCC or lane mask written in it, except an EXEC holding
    only lanes that wanted the region.
  If any wave-wide branch fails a check, the program keeps 64 lanes as before, and
  `AZRAM_WAVE_WHY=1` names the reason (`every thread through it: ...`). Lane reads, `v_mbcnt`
  and masks still go through the exchange dwords.

`ir::without_skips` already removes plain `s_cbranch_execz` skips in the IR for the same reason.
The new mode also covers the other skip forms the compiler uses (`s_cbranch_scc0` on the SCC of
`s_and_saveexec`, `vccz`, `execnz`).

The same switch fixes what stopped the first game run with it: a descriptor the console loads
or builds inside a lane branch, over other values in the same SGPRs, and uses after the join
with EXEC restored to lanes that all took the branch. The tracker (`resource.rs`) follows such a
join by the one edge the reading lanes can have come by, and judged that by reaching the access
alone. Once an outer early-out is left out (`ir::without_early_outs`) or an outer branch is
taken wave-wide, reaching the access no longer says which way the lanes went, so both edges
looked possible and the program failed with "a descriptor neither loaded nor built" (its form
without early-outs was dropped silently). The access's EXEC guard still says it, and only lanes
that run the access read its descriptor, so with the switch the tracker adds that guard to what
those lanes are known to satisfy. A wave none of whose lanes took the branch runs the access
with EXEC clear, as on the console, so taking the loaded descriptor there changes nothing.
The wave-wide retry also tries each form of the program in turn (deep, without skips, without
early-outs, as it stands), not only the first.

## What still keeps 64

- LDS read and written inside a loop whose exit is per lane (a wave-wide branch around a loop);
- a wave-wide branch that does not skip a region, such as an if/else on `vccz` whose two sides
  rejoin later: every thread cannot take both ways, so there is no exact constant for it;
- a region that leaves a scalar, SCC or non-EXEC lane mask for the code after it, or writes
  memory from scalar code, or uses `v_writelane`;
- programs with an indirect exit.

In the first game run with the switch, two of the three programs stop on the first two of
these (LDS in loops with per-lane exits, and an if/else inside such a loop). They stay at 64
lanes and are still refused on 32-lane cards.

## Measured

Authored tests (`emit/group_wide_tests.rs`), on an RTX 5060 Laptop:

- a 128-thread wave64 program that writes LDS and reads the dword of a lane in the other half
  of its console wave inside one `s_cbranch_scc0` branch keeps 64 lanes without the switch and
  gets 32 with it; every group barrier lies on every path through the lowered program; on the
  card every thread read its partner's write as a 64-lane wave would, with 128, 96, 64, 40 and 0
  threads in the branch;
- a 128-thread program with an early-out, a UAV descriptor loaded inside an inner lane branch
  over a lane mask in the same SGPRs and stored through after the join, and an LDS write inside
  and a partner's read after it: without the switch its form without the early-out fails to
  trace the descriptor and the program keeps 64 lanes; with it the descriptor is the loaded one,
  the program gets 32 lanes and validates, the barriers lie on every path, and on the card every
  store went through the loaded descriptor with the partner's value, with 128, 96, 64, 40 and
  0 threads below the bound.

Offline, on the console containers of the first game run (kept outside the repository): the
program behind the 1280x720 output now translates to 32 lanes with the switch, through the
existing exact form without early-outs, validates, and the RTX 5060 driver creates its pipeline;
without the switch it keeps 64 and the driver refuses it as before.

In the game (release build, `AZRAM_WAVE64_GROUPS=1 AZRAM_WAVE64_GROUP_WIDE=1`, cold shader
cache, 9 minutes): the program's pipeline is created and bound, no frame shot drops it any more,
and the device was not lost. In a first-room frame shot both images of the chain after it, black
before (mean 0,0,0), now hold a dark, blurred picture of the room and the yard outside. On
screen the glare that hid the yard through the window is gone. The white veil at the start of
the opening cutscene is still there, so it has another cause. The other two programs still keep
64 lanes and are refused, as above.

Frame time, same build and place (first room, then the yard), 9-minute unattended runs with
`AZRAM_WAVE_MORE_SKIPS=1 AZRAM_WAVE64_GROUPS=1`, median of samples above 2000 draws, warm
shader cache, the first run after the change discarded, two pairs with the second in reverse
order: with the switch 285.7 and 332.3 ms (289.9 in an earlier run), without it 334.3 and
328.6 ms. Runs with the same settings differ by up to about 50 ms, so the frame rate is unchanged
within noise (about 3 fps either way); the change is for the picture, not for speed.