# VKtory tasks

Open work for contributors, grouped by area. Each item has a goal, what is already known, and where to start.
Measurements and the reasoning behind them live in `docs/learnings/`; read the "Current state" section of the
topic file before you start. Every number below was measured on the reference system (AMD RX 9070 XT / RDNA4,
16 GB VRAM, Ryzen 7 5800X, 32 GB DDR4-3600 CL18 (2x16 GB), Mesa/RADV 26.3, Linux, KWin/Wayland via Xwayland, Proton 11), unless noted. Re-measure on
other hardware before you rely on one.

Ground rules that apply to every item:

- **The console is the reference.** A fix names the console mechanism it reproduces; a guess that only hides a
  symptom is not a fix.
- **Measure before you change, and after.** Single runs vary a lot (the same binary spans 42.7-51.5 ms a frame in
  one scene). Compare interleaved runs of each build, and judge by frame time, not by one thread's time.
- **Fail loudly.** A clamp, default, zero or skip of title data is either quoted console behaviour or a counted,
  logged error (see "Loud-fail counters" below). No silent fallbacks.
- **A bug item names the commit it was seen on** (`Seen on:`). Before working on it, retest on current main:
  a later fix may already have removed it.

---

## Current status (2026-11-30)

| Scene | fps | Frame time | Notes |
| --- | --- | --- | --- |
| Boat scene: world start with its cutscenes, every frame counted | **23.1** | mean 43.5 ms, p99 164 ms, max 382 ms | 2026-11-29, warm caches, one run; before the last change 20.9 fps, p50 34.3, p90 72.7, p99 194 ms |
| Prison cell scene, steady state after its cutscenes | **22-23** (one slow run 19.4) | mean 42.7-45.1 ms, p90 58-61 ms | 2026-11-29, three interleaved runs |
| House scene: free roam at the house/dock | 17.4-19.1 fps standing (2026-11-30 baseline) | | renderer CPU ~55 ms/frame (index slots ~19, draw recording ~10), GPU ~43 ms/frame; see "House scene: 30 fps" |

- How to reach and run each scene: `docs/SCENES.md`.
- Goal: a stable 30 fps (every frame at or under 33.3 ms). No scene is there yet. In the boat run, about two
  thirds of all frames were over 33.3 ms before the last change.
- Where a frame goes in the prison cell: the GPU is busy ~35 ms a present and the renderer thread is on the CPU
  ~33-34 ms a present, so both must drop to reach 30 fps. In the boat run the slowest frames are the present
  waiting for page remaps during streaming (up to ~200 ms), then renderer volume, then GPU (~30 ms a frame).
- Run-to-run spread is large: other boat runs on builds from the same day measured 20.9-25.7 fps.
- The old D3D12 path ran the same world at 62-68 ms a frame.
- VRAM peak is ~12.7-12.9 GB of 16 GB in both scenes; title memory is ~11 GB, of which ~3 GB is in VRAM.
- The prison cell numbers predate three later merges (flat title address model, arena blocks made ahead, distant
  shadow fix); it has not been re-measured since.

What renders correctly (judged against console footage and a picture gate in both scenes):

- The prison cell with ray-traced indirect light at the console's wave sizes, the ray-tracing structure builder on.
- The boat intro and cutscenes, including the shore and sea (indirect mesh dispatches fixed), the boat floating
  (shader-written textures copied back for the title's CPU), animated faces, hair, the glass jar and other dithered
  glass (helper-lane fix), the night close-up.
- Video playback (Bink), audio, saves (autosaves are written and load), free roam after the boat mission.
- Shader compilation never drops draws: a draw waits for its pipeline while a small overlay shows progress. With a
  warm shader store, compiles during play are rare (3-6 translations and ~12 pipelines a run).

Known visible issues:

- Car headlights show their glare but cast no light on the road (street lamps do).
- In long sessions (30+ minutes of mixed play) parts of the static world slowly turn black and stay black; a reload
  from a save made at that spot looks fine.
- The player character's voice is silent during in-game phone calls; the other voices and sounds play.
- LOD cross-fades draw both levels at every pixel (the title's per-pixel sample mask is ignored), so fades can
  look doubled or z-fight.
- Streaming dips and hitches while the world streams in, and seconds-long stalls now and then.
- Occasionally (about 1 in 5 boat test runs) the boat scene shows no world for a few frames, as if the mission
  failed and restarted.
- The first run after a translator change is slow: shaders are translated again on both sides (see "One
  translation" below).

Stability: no crash in a 45-minute play session on a build from 2026-11-29. A rare title crash and a rare GPU device
loss are open (see Stability).

---

## Performance

Goal: a stable 30 fps in every reference scene (`docs/SCENES.md`), every frame at or under 33.3 ms with warm caches. Frames that had
to translate or compile new shaders are exempt and reported separately.

### House scene: 30 fps
- **Goal:** every frame at or under 33.3 ms in the house scene (free roam), warm caches; steady state while standing
  plus every frame of a short walk counted.
- **Known (baseline 2026-11-30, standing, warm caches, 150 s):** 55.7 ms mean (p99 113), 99 % of frames over the line.
  Both walls are above 33.3 ms: renderer CPU ~55 ms a frame (index slot reads at Execute ~19 ms, draw/dispatch
  recording ~10, run_list ~7, slot reads in lists ~6) and GPU ~43 ms a frame. Frames get slower the longer the run
  goes (5-35 s: 52.4 ms, renderer 45.6; 100-150 s: 57.4 ms, renderer 54.8), mostly in the slot reads and recording.
- **Reference view: the city (maintainer 2026-11-30).** The first seconds of the house save look at the city; that is the
  hard case and the target, not the water view. Baseline, world 2-4 s: 77.8 ms (12.9 fps). Three walls run side by
  side and each must get under 33.3 ms:
  - renderer thread (vkback) 65 ms: index slot reads at Execute 25 ms, draw/dispatch recording 14.5, run_list +
    in-list slot reads ~15. Fix shape: reuse a slot's resolution across frames unless the title wrote it (today slots
    that are not views are resolved again every frame); shrink the work, threads alone did not help (prison30).
  - GPU 50 ms: per-pass split of the city view still missing (prison: RT/GI compute largest).
  - title thread ~50 ms CPU a frame, part of it ours (victory_gpu record, `slot_dedupable`, `SentSlots::send`):
    ours-vs-game split still missing.
- **Next steps, in order:** (1) one measuring run of the house city view: gpuprof armed for world 2-4 s
  (`VKB_FREC_ARM`), perf on the title thread; gives the GPU pass list and the title-thread split. (2) Up to three
  agents, one per wall: index slot reuse first (largest, best understood), then the GPU passes, then the
  title-thread recording.
- **Lead: the creep over time.** Find what grows while the player stands still (slot counts, tables, caches): it
  costs ~5 ms a frame over two minutes, and may be what the black-world report after long sessions is about. The "black world after long sessions" report came from this area.
  Also seen in normal play (2026-11-30, own save, three minutes of free roam): 18.9 -> 14.5 fps. Most of it is the
  scene (5.5k -> 7.5k draws a frame), but the cost per draw grew too: renderer 8.5 -> 10.7 ms and GPU 8.0 -> 9.1 ms
  per 1000 draws.
- **Start:** `docs/SCENES.md`, `tools/frec/frames.py`, `docs/learnings/boat30.md` (method).

### Remaps during streaming: GPU binds
- **Goal:** the present no longer waits for page remaps in the streaming phase.
- **Known:** done so far: page-mapping copies into the title's GPU-only memory (no CPU access on the console) now
  bind only on the GPU, with no host mapping (host mmap calls per boat run 650k -> 296k, mapping work 22.5 -> 15.8 s).
  What is left is the GPU side: `vkQueueBindSparse` takes ~37 s summed over ~97k flushes (~0.38 ms each). Fewer,
  larger merged bind flushes are the next lever.
- **Start:** `greenfield/umem/src/` (binds, views), `crates/victory-hle/src/modules/xmem.rs`;
  `docs/learnings/boat30.md`, `docs/learnings/stream-spikes.md`.

### Remap release behind the submission thread
- **Goal:** a finished remap is released without waiting behind `vkQueueSubmit` and sparse-bind flushes.
- **Known:** reached-to-released p99 45.7 ms, max 181 ms, 12.8 s per boat run. Also: page-mapping copies on the
  streaming queue took up to 371 ms per call in an earlier run.
- **Start:** `greenfield/vkback/src/submit.rs`, `greenfield/umem/src/binds.rs`; `docs/learnings/boat30.md`
  ("Remap steps"), `docs/learnings/title-waits.md`.

### Renderer CPU: index slots
- **Goal:** cut the ~11-13 ms a present spent resolving descriptor index slots.
- **Known:** per present ~129k slot reads, ~84k slot-cache hits, ~33k writes, and ~11.5k slots that are "not a
  view", resolved again every frame because only resolved slots are cached. No single hot spot: `slot_reads`,
  slot cache `holds`, malloc, `decode_call`, umem lookups and `ViewTable::resolve` each take 3-7 %.
- **Start:** `greenfield/vkback/src/live/slots.rs`, `greenfield/vkback/src/slotcache.rs`,
  `greenfield/vkback/src/slotwrite.rs`; `docs/learnings/prison30.md`, `docs/learnings/cpu-perf-1.md`.

### Renderer CPU: list execution and draw recording
- **Goal:** cut `run_list` (~16 ms a present in the prison cell: recording ~7.5 ms, in-list slot reads ~3.5 ms).
- **Known:** splitting work onto more threads alone has not raised fps three times; the frame is a serial chain
  (see below), so measure the whole chain.
- **Start:** `greenfield/vkback/src/live.rs`, `greenfield/vkback/src/listrec.rs`,
  `greenfield/vkback/src/live/liststage.rs`; `docs/learnings/perf-spikes.md`, `docs/learnings/vkback-live-cpu.md`.

### The serial frame chain
- **Goal:** explain and remove the ~8-9 ms per frame in the prison cell where neither the GPU nor the renderer is
  the limit (frame 43-45 ms vs GPU ~35 and renderer ~33 ms).
- **Known:** the title sends a frame within ~20 ms, the renderer then works without a gap, and the GPU starts late
  (GPU idle 7.9 ms a present: recording 2.7, handed over 1.7, not begun 2.8). The heap sync on the title's
  submitting thread is down to ~12 ms a frame; sending early sync rounds as they are found is still open.
- **Start:** `crates/victory-gpu/src/descriptor/sync.rs`, `crates/victory-gpu/src/vklive.rs`,
  `greenfield/vkback/src/frec.rs`; `docs/learnings/cpu-perf-1.md`, `docs/learnings/prison30.md`.

### Texture refill loop
- **Goal:** bound texture refills so a faster title does not mean more refill work.
- **Known:** refill "fill prepare" took 75-84 ms in burst frames of the boat run and ~10 s over all slow frames;
  ~150 textures and 10-13 MB are refilled a present in the prison cell. Refills grew 3-10x whenever the title
  delivered frames faster.
- **Start:** `greenfield/vkback/src/fill.rs`, `greenfield/vkback/src/refresh.rs`,
  `greenfield/vkback/src/texwatch.rs`; `docs/learnings/cpu-perf-1.md` ("The refill loop").

### GPU time: ray tracing and GI compute
- **Goal:** GPU time per present well under 33 ms (prison cell now ~35 ms, boat ~30 ms).
- **Known:** prison cell, serialised: RT/GI compute 11.4 ms, other compute 7.5, geometry/screen 5.4, characters 5.2,
  BVH build 2.1, refit 0.9, shadows 1.9. Biggest families: `CS_RaytracingResolve` 2.0 ms in 1,262 dispatches,
  ray binning 1.7, screen-probe trace 1.2, gathers 0.7-0.9 each. Translation cost is the main suspect: the BVH
  builder and VBuffer walkers run 3-7x the console's instruction count (waterfall loops on by-address loads), and
  large RT programs spill 120-160 registers. An earlier experiment removed most builder loops with no GPU-time
  change, so measure each step on the card. An RGP capture of a full frame (overlap, occupancy) is still missing:
  it failed with `failed to set new pstate. (-16)` while the process had a second Vulkan device (the D3D12 host path,
  since removed); retry on stock RADV, and if the error stays, issue #9 has a RADV patch that lets the capture run.
  #9 also reports many tiny latency-bound compute dispatches (400-660 us each) on a 9070.
- **Start:** `crates/victory-shader/src/emit/lower.rs`, `greenfield/tools/xlcost/` (ranking tool),
  `greenfield/tools/gpuprof/`; `docs/learnings/gpu-time.md`, `docs/learnings/xlcost.md`, `docs/learnings/prison30.md`.

### Hardware BVH node test
- **Goal:** run the console's `image_bvh_intersect_ray` / `image_bvh64_intersect_ray` on the card's own
  instruction instead of emulating it in software, on stock RADV.
- **Known:** today `emit/intersect.rs` emulates the node test (formats in `bvh.rs`). SPIR-V has no inline assembly
  and no instruction for it; RADV already has the NIR intrinsic and ACO lowering (its own ray queries use them),
  so the missing piece is a narrow SPIR-V instruction mapped onto that intrinsic in `vtn_amd.c` (the `SPV_AMD_*`
  model, not generic inline assembly: the compiler must keep handling registers, scheduling and memory waits).
  lobomfz/VIctory-xmem ships such a patch inside its patched Mesa (commit "hw rt", mixed with its memory-alias
  extension); nobody has proposed it to Mesa. Unverified: whether RDNA4 runs the console's RDNA2 node format
  exactly (xmem runs it on a 9070 XT). Steps: (1) local experiment only: our translator against a Mesa with a
  minimal patch, ray-tracing passes timed against the software test on the card; (2) only if the win is large,
  write the extension cleanly (spec text, tests) and propose it upstream; players never need a patched Mesa.
- **Start:** `crates/victory-shader/src/emit/intersect.rs`, `crates/victory-shader/src/bvh.rs`, Mesa
  `src/compiler/spirv/vtn_amd.c`, `src/amd/compiler/` (bvh64_intersect_ray_amd); xmem `patches/mesa.patch`.

### Memory placement: VRAM vs GTT
- **Goal:** GPU-heavy title pages in VRAM without making CPU access slow, and one VRAM budget for title pages and
  our own images.
- **Known:** the title's write-combined heaps (~3 GB) now sit in VRAM (-6 ms GPU a present); the rest of title
  memory (~8.9 GB cached pool and heaps) is in GTT. Putting every pool chunk in VRAM made boot unusable, because the
  title and our HLE read it through cached views at load. Planned: GTT master plus VRAM replica for pages the CPU
  rarely reads. Outside measurements (issue #9, another fork on a 9070): the 192 MB `0x280` pool is read by the CPU
  every frame (moving it to VRAM cost 36 -> 8.5 fps there), so it stays in GTT with at most a replica; of the main
  pool 1,988 MB were never touched by the CPU and 4,248 MB were, which supports moving pages on first CPU touch. The same reporter then built GTT master + VRAM replica in their fork (issue #17, prison cell, 9070): GPU-only
  VRAM copies of pool pages the CPU never touched, the CPU keeps the RAM page, the card's view goes back to RAM on the
  first CPU access. +16-21 % at 1080p/1440p (34.9 -> 42.2 fps), about 3 ms a frame per GB moved, nothing at 4K (no VRAM
  left). Free VRAM is the limit: in the open world ~1.4 GB fit (+5-9 %), with tens of thousands of pages a minute going
  back because DirectStorage rewrites them. The untouched pages are scattered (no 64 MB block without a CPU-touched
  page), so the replica works per 64 KiB page. Open there: in ~4 % of returns the RAM page had changed before their
  own write. The image arena keeps 1.7-2.2 GB free inside its blocks (largest free range 138-256 MB), and
  texture copies duplicate ~1.8 GB of title bytes.
- **Start:** `greenfield/umem/src/lib.rs`, `crates/victory-hle/src/modules/umem.rs` (`TITLE_VRAM_MAX`),
  `greenfield/vkback/src/arena.rs`, `greenfield/vkback/src/residency.rs`; `docs/learnings/memory-placement.md`,
  `docs/learnings/prison30.md`, `docs/learnings/vram-3.md`.

### Seconds-long title stalls
- **Goal:** find what the title waits for when it delivers no frame for 0.3-2.6 s.
- **Known:** seen at 13-43 s and ~104 s into the boat run; the presenting thread is blocked, not busy (on the CPU
  18 ms of a 2,572 ms frame). Needs a stack dump of the presenting thread triggered when no title batch arrives for
  over 500 ms.
- **Start:** `greenfield/vkback/src/frec.rs`, `greenfield/wine/vkback-unix/src/lib.rs` (ptrace permission for
  dumps); `docs/learnings/boat30.md`.

### Small items
- File polling for debug triggers runs on the renderer thread at every present (6-8 `stat` calls): move it to the
  screenshot request thread (`greenfield/vkback/src/live/present.rs`).
- Every pipeline gets nine embedded immutable samplers even when it declares fewer; cost unmeasured
  (`greenfield/vkback/src/layout.rs`).
- About 9 % of sparse binds go to a CPU-only pool window the GPU never reads (`docs/learnings/known-wrong.md`).

---

## Present pacing and frame delivery

### Vsync with full-screen VRR (implemented, in review)
- **Goal:** even frame delivery without tearing, and without the double-buffered snap from 30 to 20 or 15 fps.
- **Known:** the title asks for a 33.333 ms frame interval. On a 165 Hz display that is 5.5 refreshes a frame, so
  even perfect frames alternate 5 and 6 refreshes apart; on 60 Hz it is exactly 2. The pending change uses a FIFO
  swapchain with 4 images, presents from the submission thread (the title never waits for the display), and makes
  the title window borderless full screen so the compositor enables VRR. Windowed mode goes away with it.
- **Start:** `greenfield/vkback/src/present.rs`, `crates/victory-hle/src/modules/lifecycle.rs`;
  `docs/learnings/present.md`.

### Pacing on displays without VRR
- **Goal:** on fixed-refresh displays, pace on-time frames to the title's interval, while a late frame shows at the
  next refresh rather than the next interval boundary.
- **Known:** `VK_KHR_present_wait`, `present_id` and `VK_EXT_present_timing` are offered by RADV on the reference
  system. Not started.
- **Start:** `greenfield/vkback/src/present.rs`; `docs/learnings/present.md`.

### Native Wayland presentation
- **Goal:** present without depending on winex11.
- **Known:** vkback presents into the title's own Wine window through a child X window on its own xcb connection.
  Low priority.
- **Start:** `greenfield/vkback/src/present/`; `docs/learnings/present.md`.

---

## Parity and correctness

### Headlights cast no light
- **Goal:** car headlights light the road as street lamps do.
- **Known:** the lamp glare draws, so the light source exists; the projected or spot light contribution is missing.
  Not known whether it is a regression. Start with a capture of the bad frame, then look at spot/projected light
  passes.
- **Seen on:** a build from 2026-11-29, before VKtory's first public commit. Not rechecked since; PR #19 (draws
  without a render target) may have fixed it, so retest on current main first.
- **Start:** `docs/learnings/running-the-game.md` (captures), `greenfield/vkback/src/pixprobe.rs`.

### Black world after long sessions
- **Goal:** the static world stays lit over hours of play.
- **Known:** the black areas grow over ~30 minutes of mixed play (cutscenes, day/night, location changes) and
  vanish after a reload, so it is state that goes bad, not a translation bug. Image arena size stays flat (no
  leak), but fragmentation grows (free space inside blocks 0.8 -> 2.0 GB). Suspects: texture lifetime bookkeeping
  (about 11 maps per texture, four different let-go sequences), GI/irradiance cache state, remaps. Try to force it
  early with a smaller VRAM budget.
- **Start:** `greenfield/vkback/src/residency.rs`, `greenfield/vkback/src/srclife.rs`,
  `greenfield/vkback/src/placed.rs`; `docs/learnings/memory-timeline.md`, `docs/learnings/tex-letgo.md`.

### Per-pixel sample mask for LOD cross-fades
- **Goal:** implement the console's per-quad-pixel coverage mask (`OMSetSampleMaskX`, list slot 0x470).
- **Known:** called ~75 times a frame in the world, 30 % with non-trivial masks: complementary 2x2 dither pairs
  that cross-fade two LODs. Ignored today, so both LODs draw every pixel (double draw, z-fighting, extra GPU cost).
  A Vulkan sample mask is per sample, not per quad pixel; a masked pixel-shader variant that discards by quad bit is
  the likely route (early depth then needs care).
- **Start:** `crates/victory-gpu/src/list.rs` (ignored method), `greenfield/vkback/src/pipestate.rs`,
  `crates/victory-shader/src/emit/`.

### Ray tracing and GI parity
- **Goal:** the ray-traced lighting matches the console.
- **Known:** the structure builder now gets valid headers and the prison cell is lit with directional bounce light.
  Open: a structure checker for box and child pointers (headers are checked), whether streamed structures are ever
  unpacked twice, and whether unbound pages in the title window should read as zero nodes (deliberate, not proven
  against the console). A side-by-side with console footage of the cell lighting is still to do.
- **Start:** `greenfield/vkback/src/rtcheck.rs`, `crates/victory-shader/src/bvh.rs`;
  `docs/learnings/wave-scan.md`, `docs/learnings/gi-chain.md`, `docs/learnings/instance-node.md`.

### Vulkan validation errors
- **Goal:** the house scene runs under the Khronos validation layer with no errors, so the validation run
  (AGENTS.md "validation run") can demand zero instead of "nothing new".
- **Known:** first baseline on 2026-11-30 (house, 52 world s; core checks, thread safety and shader checks, errors
  only): 28 distinct errors (most fixed since by PRs #18-#28; what is left is listed). RADV accepts all of them today, which is why nothing looked wrong. Until each is fixed
  it stays on this list, and the validation run accepts only the errors listed here. Remove a line with its fix.
  - Features used but not enabled: compute shader derivatives (`VkShaderModuleCreateInfo-pCode-08740`, `-08742`),
    mesh/task shader derivatives (`RuntimeSpirv-meshAndTaskShaderDerivatives-10153`).
  - Descriptor limits: every stage counts 12,910,592 resources against `maxPerStageResources` 8,388,606
    (`VkGraphicsPipelineCreateInfo-layout-01688`, `VkComputePipelineCreateInfo-layout-01687`,
    `VkRayTracingPipelineCreateInfoKHR-layout-03428`); owner "Descriptor heap as one array, not seven typed ones".
  - A 128 GiB buffer; the device maximum is 4 GiB (`VkBufferCreateInfo-size-06409`).
  - Shared images: a DMA-BUF image bound to memory exported with another handle type
    (`vkBindImageMemory-memory-02728`, `VkExportMemoryAllocateInfo-handleTypes-09860`).
- **Start:** the validation run in `docs/tools.md` ("Vulkan validation run"); `greenfield/vkback/src/dev.rs`
  (device features), `greenfield/vkback/src/layout.rs`, `greenfield/vkback/src/present.rs`.

### Pool-empty asserts patched away
- **Goal:** the title's pools never run full, so the loader no longer has to silence the title's own "pool empty"
  check; the patch, its switch and its site list are deleted.
- **Known:** when one of the title's fixed-size pools has no free slot, the title stops on an `int3`. With
  `VICTORY_POOL_NO_ASSERT=1` (set by every run setup today) the loader turns those `int3`s into NOPs, so a full
  pool returns null instead: two sites named in the loader plus 2,622 inlined allocator copies, which need a
  per-build site list. This hides a title assert (AGENTS.md: a crash beats a good-looking wrong run), and a
  caller that does not expect null may fault later. The fill it was made for (`INSTANCE_LIST` at 45000/45000 in
  the opening cutscene, ~frame 950) came from the old D3D12 host dropping culling work, which this renderer no
  longer has. Step 1: count the sites hit instead of patching them (boat with cutscenes, house); if no pool
  fills, delete everything. If one does, find why (on the console it does not) and fix that; a stopgap that
  stays meanwhile finds the sites in the loaded executable itself instead of reading a list.
- **Start:** `crates/victory-loader/src/hooks.rs` (`disarm_pool_asserts`, `POOL_ASSERTS`).

### Pipeline and view state gaps
- **Goal:** apply every pipeline and view state the title sets, or count it loudly.
- **Known:** an audit listed state the old D3D12 path applied that vkback did not: depth bounds, alpha to coverage,
  primitive restart, fragment shader interlock (ROVs), viewports beyond the first, stencil-aspect views, component
  swizzles (A8, X8), integer-correct clears. Some were ported and are not used in the reference scenes; check each
  row's current state before starting.
- **Start:** `docs/learnings/parity.md` ("Ranked gaps"), `greenfield/vkback/src/pipestate.rs`,
  `greenfield/vkback/src/viewdesc.rs`.

### Descriptor heap as one array, not seven typed ones
- **Goal:** the title's descriptor heap maps to Vulkan the way the console has it: one array whose slots hold any
  kind of view, within the device's `maxPerStageResources` (8,388,606).
- **Known:** the console's heap is plain memory (slot × 32 bytes) with no declared size and no types. Vulkan arrays are
  typed and sized in the layout, so vkback declares one array per descriptor type (set 0, bindings 0-6), each
  `heap_slots` long (1,245,184, the count the title passes to `CreateDescriptorHeap`), plus the raw twins on
  bindings 4/5. Every slot is reserved once per type although it holds one view at a time: 12,910,592 descriptors per
  stage after PR #34, 54 % over the limit (the per-stage validation errors in "Vulkan validation errors"). RADV accepts
  it today; another driver may refuse the pipelines. The layout is made at startup, before the title creates its
  heap, so `heap_slots` is a constant checked against the title's count.
- **Options:** `VK_EXT_mutable_descriptor_type` (one array of mutable descriptors, as vkd3d-proton does), or
  `VK_EXT_descriptor_heap` (D3D12-style heaps without typed arrays or a declared size, the closer match to the
  console). RADV on the reference system offers both. Check what each needs from victory-shader's descriptor
  addressing and the raw twins before choosing; the change touches every translated shader (TRANSLATOR_VERSION bump,
  whole-store diff).
- **Seen on:** a535d5c (validation run of PR #34).
- **Start:** `greenfield/vkback/src/layout.rs`, `desc_counts` (`lib.rs`), `descjob.rs`; vkd3d-proton's
  mutable-descriptor setup (`device.c`, `resource.c`).

### Descriptors read at record time
- **Goal:** answer whether snapshotting descriptor words when a list is recorded differs from the console, whose
  GPU reads them from memory at execution.
- **Known:** a title that rewrites a descriptor after recording but before execution would see a difference. Not
  checked whether this happens.
- **Start:** `crates/victory-gpu/src/descriptor/`, `greenfield/vkback/src/descjob.rs`.

### Destroy order
- **Goal:** no list reads a slot naming a resource vkback already destroyed.
- **Known:** 1-2 hits a run (one destroyed 38 ms earlier in the same frame). Either stale table entries the shaders
  never sample, or a destroy applied ahead of an earlier-recorded list.
- **Start:** `greenfield/vkback/src/lib.rs` (object destruction), `crates/victory-gpu/src/maporder.rs`.

### Null views read an unfilled image
- **Goal:** a null SRV/UAV (resource 0) reads 0, through the robustness2 null descriptor like every other empty slot.
- **Known:** `slotwrite.rs:421` calls `null_view` (`imgview.rs:42`), which makes a 1x1 image per view dimension
  with no fill, so what it reads is not proven to be 0; the same function writes null descriptors
  (`write_null_slot`) for every other "nothing there" case, and the device has `nullDescriptor`. Check the old
  D3D12 path's null-view handling first (rule 8), then `resource == 0` -> `write_null_slot`; delete `null_view`
  and its `nulls` cache.
- **Start:** `greenfield/vkback/src/slotwrite.rs`, `greenfield/vkback/src/imgview.rs`.

### Silent defaults for title values
- **Goal:** a title value outside D3D12's set fails loudly (rule 32) instead of becoming a default.
- **Known:** `fmt.rs:141` `blend_factor` `_ => ONE`, `fmt.rs:153` `blend_op` `_ => ADD`, `layout.rs:89` sampler
  address mode `_ => CLAMP_TO_EDGE` (D3D12's CLAMP = 3 rides on that arm: make it explicit), `copysub.rs:95`
  `footprint_len` assumes 4 bytes for an unmapped format, `pipestate.rs:165` clamps the render-target count to 8
  silently (`pipejob.rs:366` indexes past it; use `beyond_d3d12` where the description is decoded). The extra
  words of the ListResetX, CopyResourceX and CopyTextureRegionX records are ignored (`live.rs:1051`, "not decoded
  yet"): decode them or show they carry nothing.
- **Start:** the sites above.

### CopyResource onto itself
- **Goal:** find out why the title calls CopyResource with the same resource as source and destination
  (D3D12 requires two different resources; vkback skips it, the console's result, and reports it loudly:
  "CopyResource onto itself").
- **Known:** seen in a contributor's validation run (`VUID-vkCmdCopyImage-pRegions-00124` before PR #24), not yet
  in ours. The picture does not depend on it: the bytes stay as they were.
- **First:** check our side before calling it a title bug: the HLE decoding of the console call's arguments (which
  registers or stack slots hold destination and source; does the console form take extra arguments?) and that both
  ids are the title's resource objects. Only if the decoding is right, look at the title's caller.
- **Start:** `greenfield/vkback/src/live.rs` (`Call::CopyResource`), the HLE side that records the call,
  `greenfield/vkback/src/lib.rs` `copy_resource`.

### Newly made images show empty for a frame
- **Goal:** an image the title creates is visible to the next draw that uses it, as on the console.
- **Known:** the stats line counts "slot of an image made while batches sent before it ran: null until they ran
  (victory-gpu show_new_later)": a new image's slot stays null until earlier GPU work has run, about 2,600 times
  in 3 s while playing. In play on 2026-12-01, objects popped in or went black for what felt like one frame and
  were fine again; this is the candidate, not proven (the F9 mark came seconds later). First: F9 or a capture at
  the moment it happens, then match the null slots to the objects.
- **Start:** `crates/victory-gpu` (`show_new_later`), `greenfield/vkback/src/slotwrite.rs`.

### Loud-fail counters
- **Goal:** every clamp, default, zero or skip of title data is either quoted console behaviour or a counted error.
- **Known:** an inventory of ~330 sites exists; ~90 now report through one sink, and `VKB_STRICT=1` aborts on the
  first error with a stack. Next: run both reference scenes under strict mode, rank what fires, fix the causes.
  `XMemGetWorkingSetStatistics` is suspected to over-report the title's usage ~2x, which could change the title's
  own streaming or LOD choices.
- **Errors that fire today** (a normal play run, prison save, 2026-11-30; each needs its cause found and fixed, or
  shown to be what the console does and turned into a note):
  - "buffer view not on 4 bytes over no title memory (null)": 16 logged. Views at addresses in pages the title
    never mapped, or mapped a minute later (words with a zeroed low dword).
  - "buffer view not on 4 bytes past its title memory (tail reads 0)": 4 logged. An unaligned view whose tail runs
    past the title memory it starts in; cause not looked at yet.
  - "buffer view of an unknown buffer": 2 logged. A view of a buffer the renderer has no record of.
  - "title memory by address at or past the title window's end (shaders read 0, stores dropped)": in 10 runs
    (agent runs, 11-29/11-30). A shader address past the end of the title window.
  - "buffer view not on 4 bytes: title memory gone before its copy (stale copy read)": in 4 runs. The view's own
    copy outlived the title memory it was made from.
  - "mapping past the end of the address directory (shaders read 0 there)": 43,000-49,000 hits in two play sessions
    on 2026-11-29. A page mapping beyond the directory that resolves shader addresses.
  - "address 0 handed to the GPU: root address (maintainer word 0x104)": about 1,000 hits in the same two sessions.
  - "view of a resource without an image": 63 logged in one prison session on 2026-12-01, 51-141 in sessions on
    2026-11-30 (none in the house validation runs). A view names a resource destroyed tens of ms to seconds earlier
    (the message says when). Open: the title using a view of a destroyed resource, or our destroy order (see
    "Destroy order"); check which before handling it.
  - "memory copy over memory that is not committed": seen in the house scene. A copy whose range includes
    uncommitted title memory.
  - "pipeline with a program whose lane branches stayed per lane": owned by "Wave-wide regions with per-path
    descriptors" below.
- **Start:** `greenfield/umem/src/loud.rs`, `crates/victory-hle/src/loud.rs`, `crates/victory-hle/src/modules/xmem.rs`;
  `docs/learnings/loud-fail.md`.

### The title exits with code 1 seconds after reaching the world
- **Goal:** find why the title's main thread returns 1 shortly after world entry, and fix the cause.
- **Known:** issue #16 (RX 9070 XT, Mesa 26.3.1): 7 of 7 runs reach the world and end 5-22 s later with
  `title exited with 1`, no panic, no device loss, no error line. We saw the same signature twice on 2026-11-27
  (~15 s after the world; `docs/learnings/shader-store.md`, `docs/learnings/exposure-pair.md`), not since, and a
  45-minute session on a 2026-11-29 build ran without it, so it is not proven fixed. The line means the title's
  entry point returned (`apps/victory/src/run.rs`); the CRT exit, terminate and abort paths are hooked and would log
  their own line with the caller.
- **Next:** catch the return: log the title threads' last HLE calls and the caller chain when the entry point
  returns, then find the title code path that chose 1 (a failed check of something we answer: a file, a service,
  a memory or GPU query). Ask #16's reporter for the logs listed in the reply.
- **Start:** `apps/victory/src/run.rs`, `crates/victory-loader/src/windows.rs` (`spawn_main`),
  `crates/victory-hle/src/modules/kernel.rs`.

### The title drops to one draw a frame (boat runs, after a cutscene)
- **Goal:** find why the title sometimes draws only one draw a frame (a black screen) and, once, never leaves it.
- **Known:**
  - Boat: about 1 in 5 gate runs show a few such frames (looks like a mission fail and retry); not proven to be new.
  - Free play, 2026-11-30: at the end of a cutscene, where control goes to the character, the title went to one draw
    a frame at a steady 30 fps and stayed black for 32 s until the window was closed. The renderer was healthy (all
    fences reached, no waits, no warnings). Reloading the same save went through: one second of one-draw frames, then
    normal. So the title waits on something at that handoff (streaming, an async call, audio?).
  - Lead: the XAsync completion race fixed in the cool_fox fork is present in ours (see the fork notes).
- **Next time it hangs:** keep the game open and take thread stack dumps of the title: they show what it waits on.
- **Start:** `greenfield/tools/frec/frames.py`, `docs/learnings/boat30.md`.

### Player voice silent in phone calls
- **Goal:** the player character's lines play during phone calls.
- **Known:** caller voice and ring tones play; no audio warning in the log. Hypothesis: the call voice goes through
  a DSP effect (phone filter submix) or a speech decode path that is not served. Log every audio coprocessor command
  kind and DSP effect setup around a call.
- **Lead (fork sync 2026-11-30):** our DSP module (`dsp.rs`) completes every convolution with silence, and another
  fork found that the world's speakers (TVs, phone calls) go through those convolutions alone; computing mono
  1024-frame convolutions brought them back there. Do it our way: the output scaling comes from the hardware's
  definition or a console reference, never tuned by ear; the kinds still not computed (stereo, 512-frame, other
  transforms) fail loudly instead of returning silence. Reverb returns are dry for the same reason.
- **Start:** `crates/victory-hle/src/modules/dsp.rs`, then `audio.rs`.

---

## Shader translator

Route today: console RDNA ISA -> victory-shader -> DXIL -> dxil-spirv -> SPIR-V -> RADV.

### New direct SPIR-V translator (planned)
- **Goal:** translate console ISA -> IR -> SPIR-V directly, with no DXIL and no dxil-spirv, and delete the old
  route once the new one covers the shader store.
- **Known:** fresh architecture; clean, correct parts of victory-shader may be copied in. Design requirements:
  buffer device addresses for title memory (the flat title window); a first-class wave/EXEC model, where every
  instruction class that ignores EXEC (lane writes/reads, DPP, swizzles) is either covered or excluded by a test;
  wave-wide regions with per-path descriptors (see below); the console's 64-lane wave is a property of the IR,
  not of the host, and every cross-lane operation and lane mask goes through one lowering step, so wave64 emulation
  on 32-lane hosts (NVIDIA, Intel Arc) can be added later as a second lowering without re-architecting. The RDNA4
  wave64 path pays nothing for it, and none of it is built now (issues #1, #3). Steps: (1) design doc covering IR, wave model, address
  model and test plan; (2) skeleton, ray-tracing walkers first; (3) full store coverage plus on-card tests; (4) the
  old translator stays only as a differential reference; (5) switch over and delete the old crate and dxil-spirv.
  Not started; planned after the 30 fps work.
- **Start:** `crates/victory-shader/src/` (reference), `greenfield/vkback/translate/`,
  `docs/learnings/shaders-dxil-spirv.md`, `docs/learnings/flatimpl.md`, `docs/learnings/distshadow.md`.

### Loop limits: no silent cuts
- **Goal:** no translated loop is cut short where the console runs it to the end, and any cut that stays as a
  hang guard is a loud, counted error. After the new translator above: built into it, not retrofitted into the
  DXIL route.
- **Known:** every translated loop is left after N iterations per entry, and the lane leaves the program (a
  pixel is discarded); nothing records it, so a cut shows only as a wrong picture. Defaults per stage: pixel
  128, vertex and mesh 256, compute 4,096 (set 2026-11-24/26 because loops over data the host had not
  mirrored yet hung the GPU until the driver reset it; marked as a shortcut). Every run setup today also sets
  `VICTORY_SHADER_LOOP_LIMIT=4096`, which makes it 4,096 for all stages. Steps: (1) report each cut (a counter
  and the shader/loop id in a small buffer the renderer reads after each frame, logged as an error); (2) run
  the reference scenes and list which loops are cut; (3) fix the causes (data not there yet), then raise or drop
  the limits; a guard that stays logs every hit. The switch goes with step 3.
- **Start:** `crates/victory-shader/src/emit/lower.rs` (`count_iteration`, `abort_block`, `LOOP_LIMIT`) as the
  reference for the new translator; `crates/victory-shader/src/emit/mod.rs` (`loop_limit`).

### Wave-wide regions with per-path descriptors
- **Goal:** the 22 store shaders that keep per-lane branches (the console runs them wave-wide) translate
  wave-wide.
- **Known:** the game uses 5 of them: `CS_RaytracingResolve` (two variants), `CS_AlphTransmissionPrefilterMip`,
  `CS_Alpha_Schedule`, `CS_ProjDecalResolve_Scalarized`. Cause: resource tracking prunes descriptor phis by the
  lanes that reach an access, but in a wave-wide region every lane reaches every block. Each pipeline built from
  such a program is counted at run time (loud error "pipeline with a program whose lane branches stayed per lane").
  Fix: guard-aware reach in resource tracking plus waterfall detection. Fold
  this into the new translator if that starts first.
- **Start:** `crates/victory-shader/src/resource.rs`, `crates/victory-shader/src/emit/`;
  `docs/learnings/distshadow.md`.

### DPP and swizzles reading inactive lanes
- **Goal:** model the console's result when DPP16/DPP8 or `ds_swizzle` read an inactive source lane (zero or old
  value, or fetch-inactive).
- **Known:** neither case is modelled; in a per-lane region a non-running source is undefined.
- **Start:** `crates/victory-shader/src/emit/lower.rs`.

### Distant-shadow residue
- **Goal:** explain one remaining burst of out-of-window reads in `CS_RTDistantShadowTrace32`.
- **Known:** after the lane-write fix (from millions of bad accesses per 150 presents to one burst), 64 accesses
  remain in one boat run, at a BLAS base of -FLT_MAX read as an instance: a bounds sentinel or empty slot that the
  console never follows, or an EXEC-ignoring op that is not covered yet.
- **Start:** `greenfield/vkback/src/flatviews.rs` (past-window report), `docs/learnings/distshadow.md`.

### Register spills and waterfall loops in RT programs
- **Goal:** bring the heaviest RT programs closer to the console's code size (see "GPU time" above).
- **Known:** ranking by GPU ms x code-size ratio: ray binning (3.1x, 339 loops), BVH refit (4.9x), distant shadow
  trace (122 spilled registers), BVH copy (6.9x), screen-probe trace (3.5x). Uniform root-buffer accesses are
  lowered as per-lane lookups.
- **Start:** `greenfield/tools/xlcost/`, `crates/victory-shader/src/emit/lower.rs`, `crates/victory-shader/src/spill.rs`;
  `docs/learnings/xlcost.md`.

### On-card tests on the Vulkan path
- **Goal:** run the translator's ~100 on-card tests through the Vulkan route the game uses.
- **Known:** today they are Windows-only and run translated DXIL through host D3D12 under Proton, so they test
  instruction semantics but not vkback's binding model. One test (`rdna_forms`, "mad_legacy: written alike") fails
  and has not been investigated.
- **Start:** `crates/victory-shader/src/emit/host.rs`.

---

## Architecture cleanups

### One translation
- **Goal:** vkback alone translates shaders and computes the descriptor slot reads at execute time; the PE-side
  translation, `draw::State`, `shader_cache` and pipeline bookkeeping go.
- **Known:** every shader is translated twice today, with two caches, two keys and different settings. After a
  translator change the PE side alone retranslated 1,573 shaders in the boat run (~112 s CPU, 8-10 cores busy). The
  check: identical slot sets on the same scene before and after.
- **Start:** `crates/victory-gpu/src/draw.rs`, `crates/victory-gpu/src/shader_cache.rs`,
  `greenfield/vkback/src/live/liststage.rs`.

### One texture entry
- **Goal:** one `TexEntry` per texture with one `let_go` / `forget`, and one slot-retry type that always uncaches.
- **Known:** texture state is spread over ~11 maps; four let-go paths each skip different entries; three
  slot-retry queues. A candidate contributor to long-session bugs. ~1.5-2 days, medium risk; needs a picture check.
- **Start:** `greenfield/vkback/src/lib.rs`, `greenfield/vkback/src/residency.rs`, `greenfield/vkback/src/srclife.rs`,
  `greenfield/vkback/src/placed.rs`, `greenfield/vkback/src/arena.rs`.

### One tiling and format table
- **Goal:** console tiling and format facts in one place (victory-formats), re-exported where needed.
- **Known:** `greenfield/frame/src/tiling.rs` duplicates `crates/victory-formats/src/texture.rs` and has already
  drifted (three formats exist only in victory-formats, so the HLE can describe a layout vkback cannot fill). Six
  format tables in total; one computes the wrong bytes per pixel for four formats. Low risk, ~1 day.
  `greenfield/frame/src/vkformat.rs` is a second DXGI-to-Vulkan table that contradicts `fmt.rs` (D24S8 as real D24,
  typeless as float where `fmt.rs` picks integer); its `typeless` and `depth` fields are never read, and vkback
  reaches it only for six formats (67, 88, 90, 92, 93, 115) through `fmt::dxgi`'s `_` arm. First step: explicit
  arms for those six in `fmt::dxgi`, `_` returns None, delete `vkformat.rs` and `TextureInfo.vk`
  (`frame-textures` prints the DXGI number).
- **Start:** the two files above, `greenfield/frame/src/vkformat.rs`, `greenfield/vkback/src/fmt.rs`.

### The renderer outside `diagnostics`
- **Goal:** the vkback recorder and transport build unconditionally; the `diagnostics` feature keeps only real
  diagnostics.
- **Known:** the only renderer route compiles only with `--features diagnostics` (about 200 cfg sites), so every
  build uses it.
- **Start:** `crates/victory-gpu/src/lib.rs`, `crates/victory-gpu/Cargo.toml`.

### Slim victory-gpu
- **Goal:** remove D3D12-era layers no run uses.
- **Known:** opt-in paths nobody enables (`port_descriptors.rs`, 519 lines; `titlewrite` + decode, ~1,100 lines),
  a test-only `Written::Value`, root-signature tests that fail on every run because the host D3D12 serializer is
  gone, write watching requested on every title reservation although nothing reads it (removal decided).
- **Start:** `crates/victory-gpu/src/`, `crates/victory-hle/src/modules/xmem.rs` (`MEM_WRITE_WATCH`).

### One unix library
- **Goal:** fold the older `umem-unix` / `umem-pe` pair into `vkback-unix`; one loader, one table of call codes.
- **Start:** `greenfield/wine/`, `greenfield/wine/codes.rs`.

### Code for cases nothing produces
- **Goal:** no handling for formats, values or callers that cannot occur (AGENTS.md "Less code wins", existing
  code too); where the case is impossible, it fails loudly instead.
- **Known (sweep 2026-12-01):**
  - Format arms no producer reaches (every image format comes from `fmt::dxgi`): 9 arms in `fmt.rs`
    `is_vk_integer` (B8G8R8A8_UINT/SINT, A8B8G8R8_UINT/SINT, A2B10G10R10_SINT, A2R10G10B10_UINT/SINT, R64_UINT/SINT),
    7 in `clear.rs` `color_value` (3-channel 8/16-bit, A2R10G10B10_UINT, B8G8R8A8_UINT), A8B8G8R8_SRGB in `fmt.rs`
    `linear_of` (its "93 -> 88" doc is wrong) and in `present/scale.rs:81`.
  - Items with no caller: `zero_range` (`lib.rs:1907`), trait `GpuMemory` (`frame/src/backend.rs:168`),
    `Warm::is_known`, `vicrec` `Entry::is_draw`, `umem` `Memory::lookup_table`, the `_unused` stub (`lib.rs:4244`),
    the unread `_sample` parameter of `view_for`.
  - Slot-mask arms for slots >= RAW_TWIN (`descjob.rs:97,115,123`) and the clamp at `lib.rs:827`: slots are
    refused at `heap_slots` (1,245,184 < 2^21). With `VKB_HEAP_SLOTS` a constant, one assert replaces them.
  - Decode and replay arms for capture record kinds the recorder no longer writes (`BarrierGroups` 47,
    `CopyPageMappings` 104 in `frame/src/decode.rs`, `frame/src/replay.rs`): delete once no kept capture predates
    the switch.
  - Fallbacks for a failed worker-thread start (`tape.rs:248,320,343`, `submit.rs:302`): a run that cannot start
    its threads is broken; fail loudly at start instead.
- **Start:** the sites above; one small change per group, a validation run at the end.

### Oversized files
- **Goal:** every file under the 1,500-line limit, and the size check covering every crate in the game build.
- **Known:** `greenfield/vkback/src/lib.rs` 4,385 lines (a split by responsibility is mapped out),
  `crates/victory-shader/src/emit/lower.rs` 14,481, `crates/victory-shader/src/resource.rs` 4,064,
  `crates/victory-hle/src/modules/xmem.rs` 3,437. The size check only covers greenfield and victory-gpu.
- **Start:** `greenfield/vkback/tests/policy.rs`.

### Dead and answered toggles
- **Goal:** remove switches that have only one used setting, and the byte-watch probes that overlap `VKB_WATCH`.
- **Known:** 22 switches with an answered question or a single used setting are still read (sweep 2026-12-01):
  `UMEM_BIND_COALESCE` (on), `VKB_ARENA_BLOCK_MB` (256 MiB constant), `VKB_CLEAR_CONVERT` (on; the off branch clears
  integer images with float bits, `clear.rs:122`), `VKB_FAULT_SITES` (gone), `VKB_GPUCMP` (gone), `VKB_HEAP_SLOTS`
  (1,245,184 constant), `VKB_KEEP_DESTROYED` (off, the graveyard goes), `VKB_LINEAR_INPLACE` (on), `VKB_MARKS`
  (marks only in a profile frame and vk-replay), `VKB_MERGE_PASS` (on), `VKB_NARROW` (on; 5 branches in `sync.rs`),
  `VKB_PIPE_THREADS` and `VKB_TRANSLATE_THREADS` (constants), `VKB_PRESENT_CALL` (off), `VKB_ROOT_VRAM` (off),
  `VKB_STATS` (pick always on or off), `VKB_SYNC` (precise only; global and title-all go), `VKB_TEX_LAZY` and
  `VKB_TITLE_KIND` (vk-replay, default), `VKB_TEX_POLL` (off, the pre-texwatch poll path goes), `VKB_WINDOW`
  (constant), `VKB_XOR_DETILE` (on). Value in brackets: what stays. Also stale switch names in docs: `lib.rs:502`
  `batch` says VKB_BATCH (it is `!VKB_SYNC_OPS`), `watch.rs:5` VKB_WATCH_ZERO (read nowhere), `srclife.rs:43`
  "spill off" (the switch is gone).
- **Start:** `greenfield/vkback/src/switches.rs`, `greenfield/tools/policy/toggles.txt`, `docs/learnings/cleanup.md`.

### Event stream
- **Goal:** one definition of the event stream (vicrec's format) shared by the recording side and vkback live;
  decode once only if a measurement shows the cost.
- **Start:** `greenfield/vicrec/`, `crates/victory-gpu/src/record.rs`, `greenfield/vkback/src/live.rs`.

### Retire the file-capture toolchain
- **Goal:** delete everything that only reads capture files.
- **Known:** captures to a file (`VICTORY_RECORD`) were removed on 2026-11-29 and no capture is left to read, so
  these tools have nothing to run on: vkback's `vk-replay`, `vk-texdiff` and `vk-restore-test`; frame's
  `frame-decode`, `-indirect`, `-passes`, `-replay`, `-textures` and its examples; the capture-only parts of
  `frame` (`Replayer`, `memrestore`, snapshots), `vicrec::restore`, the capture fill in `vkback/src/tmem.rs`,
  and the `VKB_*` switches only they read. Kept: vicrec's event format (vkback live streams the title's calls
  in it), `vk-store`, `vk-xlcost`, `greenfield/tools`. Check each live maintainer before deleting (scan, tmem and
  residency share types with live). The one-shader hang repro (`VKB_TEST_SHADER`, dummy descriptors) comes back
  only when needed, as a small tool that reads the shader store.
- **Start:** `greenfield/vkback/src/bin/`, `greenfield/frame/`, `greenfield/vicrec/src/restore.rs`,
  `greenfield/tools/policy/toggles.txt`; `docs/learnings/replay-and-capture.md`.

### Texture writes without page guards
- **Goal:** detect title writes to textures without page guards (1.5-4.6 ms a frame of refresh work, and a race),
  for example from the title's own copy/upload calls plus GPU-written ranges; then retire the page watch from the
  Vulkan build.
- **Start:** `crates/victory-gpu/src/watch.rs`, `greenfield/vkback/src/texwatch.rs`.

---

## Tooling and run setup

### Build and run scripts: from minimal to complete
- **Goal:** the scripts in `tools/` (build.sh, build-dxil-probe.sh, store-warm.sh, play.sh, proton-run.sh,
  lock.sh, driven by `vktory.conf`) grow into the one way to build, run and measure: scene starts from a save,
  a measure mode (no shots, build lock held, fixed world window), warm caches, shot points.
- **Known:** the first version builds everything into one folder and starts a manual run with the standard
  switch set. The measurement helpers `greenfield/tools/frec/` (flight recorder reader, samplers) and
  `greenfield/tools/gpuprof/` are in the repo; scene starts, the picture gate and the measurement harness are not.
  vkback finds rect-gs next to translate-dir; a translate-dir copied alone brings back a triangle-grid artifact.
- **Start:** `tools/`, `docs/learnings/running-the-game.md`, `docs/learnings/picture-gate.md`, `docs/tools.md`.

### BCPack tables from the player's own files
- **Goal:** players get the BCPack format tables (`VICTORY_BCPACK_TABLES`) without anything shipping in the repo.
- **Known:** the decoder needs the format's constant tables (entropy models, rank tables, BC7 control words,
  dictionaries); they are not in this repository (docs/asset-policy.md). A raw search of the title's executable
  and DLLs did not find them as one block. A piecewise search (2026-11-30: the 30 distinctive 32-byte windows of
  the table file, also widened to 32 bits and byte-swapped) found none of them in the executable or any DLL: the
  title carries no BCPack decoder. `gameos.xvd`, the console OS image, is an encrypted XVD (header flags; 8.0
  bits/byte), so it cannot be searched without console keys. On the console the decode may run in the hardware
  decompression block. The remaining source is the GDK's BCPack tools, available only to GDK licensees.
- **Start:** `crates/victory-formats/src/bcpack.rs` (`Tables::parse` documents the file layout).

### Picture gate
- **Goal:** every run judges its own picture at fixed shot points against approved references.
- **Known:** the design and judge exist (tile SSIM, crop exposure, histogram, "scene present"). Open: wait until
  the picture is stable before judging (geometry streams in late under load), report loading-screen shots as "no
  evidence" rather than failures, refuse a reused run directory, one reference set holding both scenes.
- **Start:** `docs/learnings/picture-gate.md`.

### Lockstep title clock
- **Goal:** repeatable screenshots of the same scene: each present advances the title's clock by a fixed 1/30 s.
- **Known:** designed (census of the title's time sources, ~15 time-import wrappers, shots keyed by title frame).
- **Start:** `docs/learnings/picture-gate.md` (section A).

### Present overlay as a list of items
- **Goal:** the compile-progress line becomes the first of several overlay items drawn on the swapchain image
  after the title's output (for example an aim mark for pixel probes).
- **Start:** `greenfield/vkback/src/present/`, `greenfield/vkback/src/pipewait.rs`.

### Failing and flaky tests
- **Goal:** a clean test run.
- **Known:** a victory-hle save-game link-limit test needs an NTFS temp folder; an xmem test is flaky (failed 1 of
  2); the victory-gpu root-signature tests (see Slim victory-gpu).
- **Start:** `crates/victory-hle/src/modules/xgamesave.rs`, `crates/victory-hle/src/modules/xmem.rs`.

---

### Continuous integration on Linux
- **Goal:** a CI that builds and tests what the project actually ships, on Linux: the PE via cargo-xwin, vkback-unix, vk-store, translate-dir, the native tests (shader, formats, core, umem, vkback lib + policy), and clippy without warnings.
- **Known:** the inherited Windows workflow was removed; the workspace has ~45 clippy warnings to fix first.
- **Start:** `tools/build.sh`, `xtask/`.

## Stability

### Title crash: upload-chunk node list
- **Goal:** find and fix the corruption behind a rare title crash.
- **Known:** a use-after-release of a title upload chunk's node list: words in a released chunk get zeroed (often
  the first 12 bytes, the size of an indirect dispatch's arguments), and the title crashes when it walks the list
  to reuse the chunk. Earlier one crash per 2-3 world minutes; not seen in a recent 45-minute session, so the
  current rate is unknown. Corrupted words of the same pattern also show up as invalid views (nulled and counted
  today). Best lead: GPU writes through a raw UAV view that starts at the heap base.
- **Start:** `docs/learnings/title-crash.md`, `docs/learnings/memory-timeline.md`.

### Rare device loss on a command buffer page
- **Goal:** explain a one-time GPU page fault (SQC data read of a command-buffer page) during streaming.
- **Known:** not reproduced in 7 runs (~16 world minutes), including runs under the validation layer with GPU-assisted
  descriptor checks and a descriptor-buffer sentinel; none of vkback's own candidates is supported by evidence. Turn
  on the bind log in long runs so the next fault decodes.
- **Start:** `greenfield/vkback/src/desccheck.rs`, `greenfield/vkback/src/cbpool.rs`;
  `docs/learnings/cmdpool-fault.md`, `docs/learnings/device-loss.md`.

### Renderer failure handling
- **Goal:** a stopped renderer ends the process with the reason in the log and the exit code, instead of leaving the
  title waiting forever; a failed submit without device loss cannot leave a fence value that is never reached.
- **Start:** `greenfield/wine/vkback-unix/src/lib.rs` (landings), `greenfield/vkback/src/submit.rs`.

### Long sessions and VRAM headroom
- **Goal:** hours of play without VRAM pressure on the desktop.
- **Known:** at ~14 GB of VRAM use the compositor once failed to pin a framebuffer and the desktop froze (before
  textures could spill to GTT). Spilling now replaces refusals, but driver-internal VRAM grew 0.45 -> 2.7 GB with
  texture churn in one measurement. Keep room for the compositor on both heaps, and track memory by owner over long
  runs (`UMEM_MEMREPORT=1`).
- **Start:** `greenfield/vkback/src/residency.rs`, `greenfield/umem/src/memreport.rs`; `docs/learnings/vram.md`,
  `docs/learnings/vram-3.md`.

### Save calls on the title thread
- **Goal:** the save submit no longer blocks the title thread (~72 ms per save today); async queue termination and
  per-callback threads behave as on the console.
- **Start:** `crates/victory-hle/src/modules/xgamesave.rs`, `crates/victory-hle/src/modules/xasync.rs`;
  `docs/learnings/save.md`.

---

## Recently done (2026-11-28 to 2026-11-30)

- D3D12 host path removed: vkback standalone is the only renderer (victory-gpu 107.6k -> 21.1k lines).
- Flat title address model: the GPU reads all title memory through one window at title address + constant; the old
  page directory and copy numbers are gone (~1,000 lines net removed); reads past the window are counted.
- Distant-shadow walkers fixed: lane writes and reads by number inside per-lane branches now run wave-wide.
- Glass and dithered-discard pixel shaders: killed lanes stay as helpers, as on the console (521 shaders changed).
- Indirect mesh dispatches with a zero dimension no longer dropped (black shore and sea).
- Ray-tracing structures: per-dispatch tables now come from GPU-visible memory, so builder headers are valid; RT
  structure views carry their address.
- The title's write-combined heaps in VRAM; descriptor heap sync batched (prison cell 18-19 -> 22-23 fps).
- Image arena blocks made ahead on their own thread (boat 20.9 -> 23.1 fps, p99 194 -> 164 ms).
- Textures spill to GTT instead of being refused when VRAM is full (1 refusal against 12-18k in a run under
  pressure); partial fills read mapped pages and zeros elsewhere; copies whose source pages are gone are freed.
- Present downscale uses an area filter in linear light instead of one bilinear blit (0.09-0.25 ms).
- Async screenshots (12-37 us on the present thread), frame flight recorder, loud-fail sink with strict mode,
  shader store in one SQLite database per translator key.
