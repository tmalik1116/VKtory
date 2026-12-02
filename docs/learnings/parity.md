# Parity: victory-gpu mechanisms and their vkback counterparts (2026-11-27)

The inventory AGENTS.md rule 9 points to ("port before you debug"). One row per mechanism that
encodes title or D3D12 semantics, in victory-gpu (`crates/victory-gpu/src`) or in what vkd3d-proton did
for it. vkback must now do that work itself. Update a row in the same commit that changes it.

## Current state

- Audit of greenfield/main **9fa32428**, read-only, no runs. vkback paths are under `greenfield/`:
  `vkback/src/...`, `frame/src/...` and `umem/src/...`. vkd3d-proton is the fork at
  `<vkd3d-proton checkout>/libs/vkd3d` (fa4d61c1), read from source.
- Log counts come from `<scratch>/textures/t11/vk.log` (t11, textures round 2).
- Already ported: the five rediscovered today (FirstElement, base-level images for views without a
  resource object, Rule::Start, the slot keep, MipLevels 0) plus the console sampler, null descriptors,
  raw twins, the t255 and view-address tables, the depth-plane twin, value waits, single-argument
  ExecuteIndirect, rect lists, list reset and the builder skip. Each was checked at file:line.
- **The big gaps are pipeline and view state that vkd3d used to apply.** None of these is in vkback,
  and none is counted (rule 5):
  - the depth bounds test;
  - alpha to coverage, sample mask and primitive restart;
  - fragment shader interlock (the extension behind the ROVs);
  - every viewport but the first;
  - stencil-aspect SRVs and component swizzles (A8, X8, Shader4ComponentMapping);
  - integer-correct clear values.
- **Ranks 1, 5, 6 and 10 ported** on greenfield/parity-pipe (2026-11-27, 5b0ecc41..68db29f8). The
  counting run (<scratch>/parity/p0) shows that **none of them is used in the prison cell**: depth-bounded
  draws only during the cutscene skip (2 pipelines, ~1,000 draws), `OMSetDepthBounds` always 0..1 in the
  cell, and no alpha to coverage, sample mask, strip restart or interlock draw at all. They do not explain
  the flat blocks or the missing hair. vkback's log line "pipeline state since the last line" keeps counting
  them.
- The open bugs, by candidate (details under "Ranked gaps"):
  - **flat blocks:** depth bounds (1), stencil SRVs (2), the stencil twin (3);
  - **hair:** interlock (5), alpha to coverage (6), restart (10);
  - **glyphs:** A8 and component swizzles (4), GPU writes that never dirty textures (7).
    A8 is fixed (a8-unorm.md, 2026-11-30): A8_UNORM_KHR without swizzle, as vkd3d-proton.
- History: almost all victory-gpu texture, resource and descriptor code arrived in the fxceless squash
  **578d459c**, so most rows have no per-mechanism commit. The run named is the one in the code comment
  (fxceless run numbers). Rows from upstream name the upstream commit.
- Correction to vkback-pitfalls.md: "dispatches over 65,535 groups are clamped" is stale for indirect
  dispatches. `shaders/clamp.comp` runs x up to 2^20, as victory-gpu 84eae352 does. Direct dispatches
  were not checked.

## Hand-off: parity-pipe (2026-11-27)

- Branch greenfield/parity-pipe, worktree <checkout>, off greenfield/main 9fa32428.
  Commits: 5b0ecc41 (depth bounds flag sent; pipestate.rs counts), 825b1cf8 (depth bounds), e5bbc296
  (interlock, robustBufferAccess), 20e0a548 (alpha to coverage, sample mask), 68db29f8 (restart; mesh
  pipelines without dynamic topology), a872d930 (census notes), d2613f85 (sRGB storage views).
- Runs (<scratch>/parity/): p0 counting, p2 all four ports with 7 shots (pair sheet p2/pair-1-4-7.png
  against t15), p3 census, p4 sRGB storage views with 7 shots.
- p4 (merged int-next 87b5fa6c + d2613f85, UMEM_BINDLOG): no null-UAV note, so every sRGB storage view is
  now valid; no device loss; 15 fps in the cell; blocks and missing hair unchanged (p4/pair-p2-p4.png).
- Ruled out as the cause of the flat blocks and the missing hair: depth bounds, alpha to coverage,
  sample mask, strip restart and interlock (none used in the cell).
- Still counted by census.rs, not ported because nothing hits them in the cell: several viewports,
  depth copies, twin before copies, render-target stand-in mismatches. The first-copy count stays until
  the n01 question is answered.
- Next: the PE side should send the title's render-target formats instead of the stand-ins; port
  `twin_use` for copies when a count shows it; multi-viewport when a pass uses it.

## Hand-off: parity-4 (2026-11-27)

- Branch greenfield/parity-4, worktree <checkout>, off greenfield/int-next ff24bbf9, merged
  greenfield/main cf6c589a (b53ded9c). Commits: ad24d732 (notes: distinct examples per kind and window), 046b8caa
  (texture readbacks land after the list), 7edb71ad (uncommitted buffer views split: CPU memory / no memory),
  f831818e (query results and labels land after the list).
- **Rule-14 tool (notes.rs):** every note kind keeps up to 8 distinct examples per 5 s window with counts (first 64
  hits of a window formed, then every 64th). The log prints each kind hit in the window ("+N this window") with its
  examples, then one line of quiet kinds. `<scratch>/par4/issues.py <vk.log>` turns a log into a markdown table
  (kind, windows hit, per-window min/median/max, total, distinct examples).
- **Landing (landing.rs):** victory-gpu's `defer_read_back` / `defer_write` for writes into memory umem does not back
  (the title allocator's CPU-attribute allocations: READBACK/UPLOAD resources). The bytes go into a 16 MiB cached host
  ring; at the submit the landings go with its serial to vkback-unix, whose watcher hands them in order with the
  timestamps, before the fences of that serial, as `DONE_LAND` pairs (codes.rs `Landing`); the PE fence thread (a
  Wine thread: title pages may be write-watched) copies the rows. The next OP_LIVE_DONE call frees the ring pieces
  (`landing::LANDED`). Shadow mode and the replay tools have no consumer (counted as dropped).
  *Superseded 2026-11-29 (memtimeline):* the readbacks and query results that landed were in blocks of the
  title's XMemAllocDefault GPU memory types; once those are umem's (a38e5551b) no landing was left in prison or boat
  (t4), and the landing path (ring, `DONE_LAND`, PE `land`) plus the upload staging were removed: a destination or
  source umem does not back is a rule-32 error now (memory-timeline.md). A title READBACK resource with CPU
  attributes (resource.rs `for_resource`) would show up as that error.
- **What the readbacks are (r1):** two per frame, 5x1 and 1x1 R32G32B32A32_SFLOAT (80 and 16 bytes, pitch 256) into
  0x6b0x0000 buffers: the exposure meter victory-gpu found in run 90 (the title reads them on the CPU; victory-gpu
  list.rs comment). r1: 1,050 landed (49 KiB) in 50 world s. The 40 s shot matches h6 (no visible exposure change in
  the cell; `<scratch>/par4/pair-h6-r1.png`).
- **Query results (r1):** 60 per window into four buffers 0x2830000-0x2b70000 were dropped. Kind 2 was already
  written as stamps; other kinds now land. Rank 8 below said a CPU write would be a half fix because heaps would move
  into umem; results the CPU reads sit in READBACK memory, which gets CPU attributes (resource.rs `for_resource`)
  and stays ordinary with heap-umem too, so landing is the mechanism for them (f831818e, separate commit).
- **"buffer view over memory that is not committed" (r1):** every sampled example is a stale or unfilled descriptor:
  0x8 (lengths 0-4160), 0xb00000000/0xb00000008, 0xc00000000/0xc00000008 (64-18,352 bytes), no title allocation
  there. victory-gpu nulls them as well (descriptor/host.rs `buffer_srv`: `shadow::find(address, len)?`). The
  textures-5 example (0xc9b2e0000 len 71896, h6 0xc4a620000 len 22916) was not sampled in r1; the kind is now split
  by readability. A view over readable CPU memory would need a per-use copy (victory-gpu's shadow); not ported
  until a run shows one. *Finding:* perf-8's descjob.rs (aside path, most index slots) notes the same kind as
  "(made aside)" with no address and without the split: it hides which views those are.

- **r2** (<scratch>/par4/r2, branch at b53ded9c = merged main cf6c589a, BINDLOG, shot at world+40): no device
  loss, 17.4-17.9 fps late (main n16: 17.3-17.8), the shot matches n16 (`<scratch>/par4/pair-n16-r2.png`). 1,893
  landings (318 KiB) by the end; the PE log shows the first ones with real, changing values (5x1: 2550.5, 4.1e-5,
  317184, 1, ... ; 1x1: 80.7, 453.8, 11970.3, 0). Query results that landed are kind 0 (occlusion, 58-59 per resolve):
  before f831818e the title's occlusion queries into these buffers read stale data.
- **Still-counted kinds per window, r2** (`<scratch>/par4/r2/issues.md`, full examples there; per window min/median/max):

  | kind | per window | distinct examples | status |
  |---|---|---|---|
  | slot is not a view | 29/72k/1.4M | constant-like words in the heap (`[3f800000, 0, 0]`) | nulled as D3D12; expected |
  | buffer view of address 0 (null) | 1/75k/79k | `slot N len 0` | mirrored (victory-gpu null) |
  | pipeline skipped (structure builder) | 4.8k/21k/34k | 26 pipelines | VKB_NO_RTBUILD, known |
  | census: depth view stand-in format | 2.7k/11.5k/11.5k | 8 pipelines, D16S8 | diagnostic, 0 real mismatches; census removed 2026-12-01 (issue #125) |
  | buffer view shorter than one element after the cut | 42/239/244 | `0xd9xxxxx+0x0` zero-length views | nulled; as victory-gpu `buffer_view_ok` (count 0) |
  | texture upload from memory umem does not back (staged) | 42/180/180 | 3 (the hair tables) | done (textures-5) |
  | buffer view over memory that is not committed | 1/147/212 | only `(made aside)` | **unexamined: descjob.rs hides them** |
  | texture readback into memory umem does not back (landed) | 28/120/120 | 5x1 / 1x1 RGBA32F per list | done (046b8caa) |
  | address 0 handed to the GPU: view address | 16/36/562 | per pipeline/table | diagnostic |
  | query results into memory umem does not back (landed) | 15/60/60 | 4 buffers, kind 0 | done (f831818e) |
  | buffer view not on 4 bytes over no title memory | 10/55/78 | `0xa`, `0xb`, `0xd0000000b` | nulled; stale words |
  | texture without contents (several) | rare | XOR targets, null placed views | known, textures rows; XOR: all host-written (xor-swizzle.md), R_X title fill on greenfield/tex-xor |
  | buffer view over no memory (null) | 2/2/3 | `0xc00000000`, `0xd00000008`, `0x8` | nulled; mirrored |

## Hand-off: parity-2 (2026-11-27)

- Branch greenfield/parity-2, worktree <checkout>, off greenfield/int-next 23a212bd
  (= greenfield/main). Commits:
  - fbe4936f: blending off on integer targets (victory-gpu `host_blend`; pipestate.rs `host_state`).
  - 122562c9: pipelines take the title's own target and depth formats. The PE side appends them to
    `to_bytes`, and frame::gfx decodes the tail through repr(C) layouts; older recordings still decode.
    Main effect: D16_UNORM_S8_UINT targets (118). The PE's `pc_format` made their pipelines D24S8, which vkback
    maps to D32_SFLOAT_S8_UINT, against a D16_UNORM_S8_UINT attachment. The census now checks depth views too:
    p3's 0 only covered colour targets.
  - eafae0c1: attachment views carry only COLOR_ATTACHMENT or DEPTH_STENCIL_ATTACHMENT usage (vkd3d RTV/DSV views),
    a finding of the review below.
- Run q1 (<scratch>/parity2/q1): the build at eafae0c1, with UMEM_BINDLOG and a shot at 25 s
  (the prologue card; the blocks on the head are unchanged; q1/shot-1.png). Results:
  - "census: depth view the PE side's stand-in format would have mismatched" up to 16,704 per log window:
    D16S8 depth targets (title 118, host 45 → D32_SFLOAT_S8_UINT, view D16_UNORM_S8_UINT). Before 122562c9
    each of those draws ran with a pipeline/attachment format mismatch.
  - 0 real mismatches (target or depth view against the pipeline); 0 colour stand-ins (the PE side refused
    no colour format); 0 "blending off on an integer render target" pipelines in this window.
  - No device loss (binds.txt has 1.1 M lines); 30 fps through the cutscene. The run ended on the shot,
    so there are no settled world numbers. GTT budget 15,884 MB.
- warm.rs keys hash the state's Debug form, so the warm list re-learns once after 122562c9.

### Review of d2613f85 (sRGB storage views) against vkd3d-proton and victory-gpu

- *Matches:* EXTENDED_USAGE only on MUTABLE_FORMAT images (vkd3d resource.c:1068-1070); STORAGE only with
  ALLOW_UNORDERED_ACCESS for the extended case (resource.c:976); linear view format for sRGB UAVs, null
  slot for a view format without storage (victory-gpu descriptor/host.rs:4021-4039 `fits`/`typed_store`;
  the format checked is the view's after linearisation, as `made_in`); depth UAVs stay on the twin path.
- *Deviation, fixed (eafae0c1):* vkd3d restricts each view's usage (resource.c:5834), vkback's `attach_view`
  did not. An sRGB RTV of an image that now has STORAGE inherited it (VUID-VkImageViewCreateInfo-usage-02275).
  The same was already true of sRGB RTVs of UNORM images.
- *Deviations, left (written here):*
  - vkd3d sets EXTENDED_USAGE whenever a usage isn't supported by the image's format
    (`vkd3d_format_needs_extended_usage`, resource.c:626). vkback drops unsupported usage instead,
    except for the sRGB UAV case. That is valid, but a view format that could render or store gets nothing.
    0 such cases counted.
  - vkback gives STORAGE to every storable image, even without ALLOW_UNORDERED_ACCESS; victory-gpu
    refuses UAVs of such resources (`fits` `!allowed`). vkback is more permissive, and the console's rule is
    unchecked.
  - No VkImageFormatListCreateInfo (vkd3d resource.c:379, 850): possible DCC loss on every image (perf). *Measured 2026-11-27: no DCC loss on this GPU (GFX12), gpu-time.md.*
  - `view_for` shares one view between SRV and UAV keys and restricts only to SAMPLED where the view format
    lacks storage. A view format that lacks COLOR_ATTACHMENT on an image that has it still inherits it.

### Missing rows a static port could close (parity-3 round, 2026-11-27 13:30)

Done on greenfield/parity-3 (8343c77c + int-next 8378c949), one commit each; the cell hits none of them
(no counts in n10/n11/p1), so they are untested in a run beyond "p1 clean". p1 (<scratch>/parity3/p1,
BINDLOG): 90 world s, 15 fps settled, ~50 ms GPU, no device loss, normal picture; EXIT 137 after the
title's normal end path (same log lines as s3's EXIT 0; not looked into).
- twin_use around copies/resolves: done (d57ebfc7 at rebase time, now 3a8d539e).
- depth/stencil copies by plane: done (copysub.rs `sub_layers`, `plane_texel_bytes`).
- depth-colour image copies: done through a buffer (ash 0.38 has no maintenance8; RADV offers it:
  switching needs an ash bump or a hand-made feature struct).
- null RTV keeps its slot: done (viewdesc.rs `null_target_keeps_slot`).
- all viewports and scissors: done (viewport.rs; pipelines rebuilt once: dynamic state changed).
  Written difference: no viewport set -> full-target default, not vkd3d's draw-nothing dummy.
- depth clip: done (VK_EXT_depth_clip_enable via umem, pipejob `depth_clip`).
- border colours: done (VK_EXT_custom_border_color via umem, viewdesc `border_color`).
- heap sampler sanitising: done (viewdesc `sanitise_sampler`).
- ResolveSubresource: partly: clip and planes done; depth and differing formats are counted and not
  recorded (a render-pass resolve is next).
Left as asked: image format lists (perf A/B), read-only DSV / view usage / topology counts (other rows).


Outside the other agents' areas (textures-4: ExecuteIndirect, stencil twin, hair/conservative raster; perf:
sync, umem binds; streaming: backing lookup; correctness: clears, stores):
- *Depth twin before copies (`twin_use`):* `twin_bring(src, false)` before copies and resolves, and
  `depth_written(dst)` after them, as list.rs:948/1318.
- *Depth/stencil buffer copies by plane:* plane index → STENCIL aspect, 1-byte stencil rows, D16S8 row length
  as vkd3d utils.c:158-167.
- *Depth↔colour image copies:* enable maintenance8 if RADV offers it, otherwise a buffer round trip as
  vkd3d command.c:9805-9830.
- *All viewports and scissors:* viewport_count from the title, set WITH_COUNT, scissors clamped as vkd3d
  command.c:8406-8466 and 12917.
- *Depth clip:* VK_EXT_depth_clip_enable instead of depth clamp, as vkd3d state.c:3742/3775.
- *Read-only DSV:* depth write off through dynamic DEPTH_WRITE_ENABLE when the DSV is read-only
  (draw.rs:4322 `depth_state`).
- *Null RTV keeps its slot:* a null imageView in its attachment slot instead of dropping the draw
  (draw.rs:1072-1085).
- *Console topologies:* count fans, quads, adjacency and patches (rule 5) as draw.rs:967-983 logs them.
- *Border colours:* VK_EXT_custom_border_color for non-standard borders (sampler.rs:87).
- *Heap sampler sanitising:* NaN and inverted LOD clamps as vkd3d does.
- *ResolveSubresource:* clip, view format and depth as list.rs:1290-1360.
- *Image format lists:* family format list on MUTABLE images (vkd3d resource.c:379). Needs a perf A/B.
- *View usage from the image's usage:* store usage in `Img`, then restrict each view to (image usage ∩ view
  format features).
- *Screen passes first, 10 s budget:* pipejob priority, as pipeline/make.rs:15-22. Only matters with a cold cache.

Status words:
- *mirrored*: checked at the vkback site.
- *partly*: the port is incomplete; the row says what is missing.
- *missing*: no vkback counterpart.
- *different*: deliberately different, and the row says where the reason is written. "(unwritten)" marks
  a difference whose reason is not written anywhere yet.
- *not needed*: does not apply on Vulkan; the row says why.

## Ranked gaps (most likely to cause visible bugs or perf loss now)

1. **Depth bounds test.** Flat blocks. *Ported (825b1cf8 on greenfield/parity-pipe; the flag is sent
   since 5b0ecc41). Not the blocks: no depth-bounded draw in the cell (p0).*
   - *Reference:* victory-gpu c96b4f2b (#82) put it in: pipeline/host.rs:205-232 and 937-1000,
     draw.rs:1169 and 4697. Without it, "such draws passed at every depth"; with it, the first room was
     lit by its lamp. That is the same cell as the open bug.
   - *vkback:* nothing.
     - The PE side leaves the flag out of `GraphicsState::to_bytes` (pipeline/host.rs:46-49).
     - frame/src/gfx.rs reads a 52-byte DESC.
     - `set_depth_bounds` is the trait's no-op (frame/src/backend.rs:140, reached from live.rs:1422).
     - vkback/src/pipejob.rs `make_gfx` never sets `depth_bounds_test_enable`.
   - *Effect:* light volumes shade their whole scissored rectangle in front of everything.
2. **Stencil SRVs read the depth aspect.** Flat blocks.
   - *Reference:* formats 22/47/120 should view the STENCIL aspect with a (0,R,0,0) swizzle (vkd3d
     resource.c:5598-5611). victory-gpu logs that the lighting takes material class and the room bit from
     stencil (descriptor/host.rs:4210-4238).
   - *vkback:* vkback/src/lib.rs:2332 `view_for` always picks DEPTH, and lib.rs:5096 uses the image's
     format for depth images.
3. **No stencil-plane twin.** Flat blocks. *Ported (greenfield/textures-4 83072053, vkback/src/twin.rs): a twin per
   plane, R8_UINT for the stencil plane; the flat blocks are gone in t19 (textures-garbled.md round 4).*
   - *Reference:* resource.rs:362-456 `twin_texture` and descriptor/host.rs:4126-4150 twin the stencil
     plane as R8_UINT. The comment says the tiled lighting writes a material class into depth and masks
     into stencil, then draws each class with depth "equal".
   - *vkback:* vkback/src/lib.rs:2856 `depth_twin`: "stencil planes are not twinned: shortcut".
4. **A8_UNORM, B8G8R8X8 and Shader4ComponentMapping.** Glyphs.
   - *A8:* vkback/src/fmt.rs:56 maps A8 (65) to R8_UNORM with an identity view, so alpha reads 1 and the
     coverage lands in red. vkd3d uses A8_UNORM_KHR or a swizzle (utils.c:106, resource.c:5613).
   - *X8:* frame/src/vkformat.rs:117 makes X8 into B8G8R8A8, so the X byte reads as alpha (vkd3d
     resource.c:5629 forces a=1).
   - *Component mapping:* decoded at vkback/src/viewdesc.rs:25 and never used. `ViewKey`
     (vkback/src/lib.rs:126) has no swizzle field. vkd3d resource.c:7074 honours it.
   - *Fix:* one `ViewKey` change covers all three.
5. **No fragment shader interlock.** Hair. *Ported (e5bbc296): the extension and its features are enabled;
   robustBufferAccess stays on. No pipeline declares interlock in the cell (p0), and none of 2,785 cached
   SPIR-V modules (t15) does: the hair is not an ordered-section shader there, or it is not drawn.*
   - *Reference:* victory-shader 389db9ef turns the console's ordered sections into ROVs ("the title's
     hair cards keep their nearest layers that way", emit/mod.rs:1315). vkd3d enables the extension and
     refuses ROV shaders without it (device.c:10861).
   - *vkback:* umem/src/lib.rs:428-461 does not enable VK_EXT_fragment_shader_interlock, although RADV
     gfx1201 offers it.
6. **Alpha to coverage and sample mask.** Hair, foliage. *Ported (20e0a548), with vkd3d's guard against
   sample-mask exports. 0 draws use either in the cell (p0).*
   - *Reference:* passed to vkd3d (state.c:4600, 4636). Alpha to coverage goes off when the pixel shader
     exports coverage (state.c:5094).
   - *vkback:* parsed in frame/src/gfx.rs:38-41 and dropped. The multisample state at
     vkback/src/pipejob.rs:122 sets neither.
7. **GPU writes into title memory never dirty the textures over them.** Glyphs. *Not the hair
   (textures-5, 2026-11-27): the hair's width table was a dropped CPU upload (nested creation records
   plus upload memory umem does not back, textures-garbled.md round 5). Related gap found then: texture
   readbacks into memory umem does not back were dropped (victory-gpu `defer_read_back`), see the row
   "Uploads/readbacks through memory umem does not back"; ported by parity-4 (046b8caa).*
   - *Reference:* land.rs notes landed GPU results as written.
   - *vkback:* texwatch only sees the PE side's WRITTEN events (vkback/src/texwatch.rs:127). Nothing
     marks a texture dirty after these writes:
     - `copy_memory_range` (vkback/src/lib.rs:4438);
     - `copy_buffer_region` (lib.rs:5421);
     - UAV writes;
     - label writes.
   - *Effect:* an atlas or strand texture that a GPU copy or a compute pass rewrites keeps its old fill.
8. **Query resolves dropped.** Culling.
   - *Values:* mirrored from list.rs:1518-1580.
   - *Drop:* t11 logs "query results over memory that is not committed: 0x57f0000" (34 issue lines). The
     target heap comes from victory-gpu's own allocator (resource.rs `create_heap`), so it is not in umem.
   - *Effect:* the title reads stale results. A binary occlusion result of 0 means invisible, so objects
     can be culled.
   - *Fix:* same root as `<scratch>/textures/heap-umem.patch` (prepared, not run; textures-3 owns it). The
     resolve site is vkback/src/lib.rs:5430. *Not done on the vkback side on purpose (maintainer,
     2026-11-27):* a CPU write of the constant results into the non-umem heap would be a half fix (rule 17);
     timestamps already land at completion through the stamps path.
     *Update parity-4 (f831818e):* results now land after the list where umem does not back them (the
     victory-gpu `defer_write`); READBACK memory stays ordinary even with heap-umem, see the parity-4 hand-off.
9. **Clear values and rects.** Flat blocks, ID and mask targets. *Rects ported (890c532b on
   greenfield/correctness, vkback/src/clear.rs; they never ran in c5b). The per-format value is written
   and tested but held back (f1da5908): c5 and c5b lost the device with it (devlost/README.md); the
   next run notes which (format, colour) it would change.*
   - *Values:* vkback/src/lib.rs:5232 passes `ClearColorValue { float32 }` for every format, and
     typeless images are *_UINT. A 1.0 clear of R8_UINT gives 0, and 0.5 gives 255. vkd3d converts and
     clamps per format (command.c:15872).
   - *Rects:* ignored, the whole subresource is cleared (counted; 0 in t11).
10. **Primitive restart.** Hair strips. *Ported (68db29f8). 0 strip-cut draws in the cell (p0).*
    - *Reference:* `IBStripCutValue` from pipeline/host.rs:262 (kind 13); vkd3d sets it at state.c:4462.
    - *vkback:* parsed in frame/src/gfx.rs:64 and never set. vkback/src/pipejob.rs:109 has no
      `primitive_restart_enable`, so cut indices draw spikes.

Next in line (census run <scratch>/parity/p3, 2026-11-27, census commit a872d930 on
greenfield/parity-pipe: counts per 5 s in the prison cell after the cutscene skip):
- **UAV validity:** *ported (d2613f85). Hit in the cell: ~170-240 per 5 s, all R8G8B8A8_UNORM storage
  views of an R8G8B8A8_SRGB image made without STORAGE usage. 0 views in a format without storage.*
  - sRGB views need their linear format, and non-storage images need EXTENDED_USAGE plus a format list
    (descriptor/host.rs:4021-4100 `fits`/`typed_store`, fa464bbd).
  - Today vkback/src/lib.rs:2338 makes a sampled-only view and lib.rs:1735 writes it to the storage
    binding anyway.
- **Only viewport and scissor 0:** vkback/src/pipejob.rs:110, lib.rs:4098, 4190. *0 draws with more than one
  viewport or scissor in p3 (cutscene skip and cell): not ported yet. Reference for the port: vkd3d
  command.c:8406-8466 (viewport/scissor WITH_COUNT, scissors clamped to viewport and render area, zero
  viewports as a dummy) and command.c:12917 (width <= 0 becomes 1 with height 0).*
- **Depth copies:** *0 in p3 (no depth/colour copy, no stencil-plane copy, no buffer copy of a depth image,
  no copy past a newer twin): not ported yet. The port of `twin_use` is small (`twin_bring(src, false)`
  before, `depth_written(dst)` after).*
  - Depth-to-colour copies use plain `cmd_copy_image` without maintenance8 or a meta copy (vkd3d
    command.c:9805).
  - Depth and stencil buffer copies ignore the plane.
  - Copies and resolves don't bring the depth twin first (list.rs:948, 1318 `twin_use`).
- **First copy into a title texture:** the uncovered texels should be zeros (`texture::zeros`; runs n01
  and textures-1, a baked atlas over a face). *Counted: 108 first GPU copies into textures filled from
  title memory during the cutscene skip, 0-1 per 5 s in the cell. Not ported: vkback fills such textures
  from title memory, which is what the console's texture is; victory-gpu's zeros replaced a host copy cut
  from a block that held other bytes. Open question for the n01 atlas: does title memory there hold the
  title's own clear, or another texture's bytes (then GPU writes into it are not landing, rank 7)?*
- **Render-target stand-ins:** *RADV gfx1201 (vulkaninfo, <scratch>/parity/vi.json) renders to E5B9G9R9,
  A4R4G4B4, B4G4R4A4, B5G5R5A1 and A1R5G5B5 with blending and storage, and has D16_UNORM_S8_UINT as an
  optimal depth-stencil format: no image needs a stand-in. p3: 0 target views whose format differs
  from the pipeline's, 0 render-target images without COLOR_ATTACHMENT. Open: the PE side still sends
  stand-in formats in the pipeline (resource.rs `target_format`), which would mismatch the first time
  such a target is drawn to; vkback should get the title's formats.*
  - The PE side maps pipeline target formats (67→10, 86/115→28) but vkback makes the images in the title
    format, dropping COLOR_ATTACHMENT silently (vkback/src/lib.rs:1733-1742).
  - To check on RADV: R9G9B9E5 targets, A4R4G4B4 (needs the 4444 feature), and D16_UNORM_S8_UINT
    (118-120).
- **Screen passes first, with a 10 s pipeline budget** (pipeline/make.rs:15-22, a9896686, run
  textures-d2: no lamps). Matters only with a cold cache.
- **Pipelines being made: compile hold instead of dropped draws** (pipeline/make.rs `ready`, half a
  second per frame, then dropped; count shown in a GDI popup, 06a07fa8 overlay.rs on linux/avatarmanz).
  vkback: *different* (greenfield/overlay a69e2d0f, pipewait.rs): frames with drops are held at the
  present until the batch is made, "Compiling shaders N/M" drawn into the swapchain; reason in
  vkback-live-textures-pipelines.md "Compile hold". *Superseded 2026-11-30:* the overlay switch only hid the line (draws wait either way) and is
  gone; the line is always shown.

## Descriptors, views, samplers, formats

| Mechanism | victory-gpu site | vkback site | Status | Motivating commit/run | Risk if missing |
|---|---|---|---|---|---|
| Stencil SRVs (22/47/120): stencil aspect, (0,R,0,0) | descriptor/host.rs:4210-4238; vkd3d resource.c:5598 | imgview.rs `view_for` (STENCIL_ASPECT from viewdesc::components) | ported (f8436891, in greenfield/main) | 578d459c (depth twins); vkd3d | Lighting class and room bit read from depth bits: per-tile wrong lighting (rank 2) |
| Texture SRV component mapping | descriptor/host.rs:4240 passes the desc; vkd3d resource.c:7074 | viewdesc.rs `components`, `ViewKey.comps` | ported (f8436891) | vkd3d | Forced 0/1 or moved channels lost (rank 4) |
| A8_UNORM reads (0,0,0,a) | vkd3d utils.c:106 / resource.c:5613; victory-gpu leaves it to vkd3d (upstream 97c8783) | fmt.rs → R8_UNORM with (0,0,0,R) (viewdesc.rs `components`) | ported (f8436891) | upstream 97c8783 | Font and mask alpha reads 1 (rank 4) |
| B8G8R8X8 alpha = 1 | vkd3d resource.c:5629 | frame/src/vkformat.rs:117 → B8G8R8A8, alpha ONE (viewdesc.rs `components`) | ported (f8436891) | vkd3d | X byte read as alpha |
| Texture fill from title memory (every level, any run size) | texture.rs:1500 `Staging::detile` (CPU, all runs), :1845 `staging`; resource.rs:1324/1336 `read_from`/`base_level` | fill.rs `gpu_fill_prepare` (detile.comp word runs + vkCmdCopyBuffer byte runs), live.rs `provide` (CPU outside umem) | different (GPU detile), texels equal on rec5 (vk-texdiff, tex-diff.md); byte runs greenfield/tex-diff c277ade1 | tex-diff 2026-11-27 | 1-/2-byte formats with mips stayed clear |
| Console sampler (CreateSamplerX, 27 words) | sampler.rs:31-170 `Fields::host` | lib.rs:5906-5946 `console_sampler` | mirrored | ccdd5602; e6fe8ec/e34cb53 via 75cfb234 | n/a |
| Heap D3D12 sampler sanitising | vkd3d (victory-gpu passes it, descriptor/host.rs:4343) | lib.rs:3768-3815 `make_sampler` | partly | n/a | NaN or inverted LODs give an invalid VkSampler; low |
| Border colours | sampler.rs:87 float4; vkd3d custom border colours | viewdesc.rs:224-231: three standard colours only | partly | vkd3d | Non-standard borders wrong (shadow-map edges); low-medium |
| Comparison and static samplers; heap of 2048 | sampler.rs:37-83; shader meta | lib.rs:3742-3801, 4866 | mirrored | vkback 314de0af | n/a |
| Null descriptors (dimension kept) | descriptor/host.rs:4769-4935 `null_for` | lib.rs:1047 `null_fill`, 3032 `write_null_slot` | mirrored | test descriptor/host.rs:5019 | n/a |
| SRV/UAV with resource 0 | vkd3d null descriptor | lib.rs:5089, 2357: a 1x1 RGBA8 image | different (unwritten) | n/a | Integer view over a float image is undefined; low |
| Stale view records read as null | descriptor.rs:553-583 | lib.rs:4840-4848 | mirrored | n/a | n/a |
| Typed UAV the host can't store → null | descriptor/host.rs:4021-4100 `fits`, `typed_store`; resource.rs:2556-2560 | uav.rs `uav_key` (linear sRGB views, null otherwise, noted); `storage_needs_extended_usage` (EXTENDED_USAGE + STORAGE, as vkd3d resource.c:1068) | ported (d2613f85; reviewed on parity-2, see "Review of d2613f85") | fa464bbd (B5G5R5A1 UAV, upstream #2462) | Was hit in the cell (p3) |
| sRGB UAV → linear format; EXTENDED_USAGE + format list | descriptor/host.rs:4021-4029; vkd3d resource.c:379 `vkd3d_get_format_compatibility_list`, 1068 | linear view and EXTENDED_USAGE: d2613f85; format list: none (every image is MUTABLE_FORMAT without a VkImageFormatListCreateInfo) | partly (format list missing) | 578d459c | Without a format list RADV may turn compression (DCC) off on every image: *measured 2026-11-27: not on GFX12*, RADV keeps DCC for mutable images without a list there (gpu-time.md) |
| View of another format family | descriptor/host.rs:4047 `fits` | lib.rs:5096 (Vulkan refuses → null) | mirrored (by Vulkan's rule) | n/a | n/a |
| View usage per view kind | vkd3d resource.c:5834 VkImageViewUsageCreateInfo: SRV SAMPLED (7070), UAV STORAGE (6976), RTV COLOR_ATTACHMENT (8892), DSV DEPTH_STENCIL_ATTACHMENT (9008) | lib.rs `attach_view` (eafae0c1); imgview.rs `view_for` SAMPLED only where the view format has no storage | partly: sampled/storage views share a cache entry and inherit COLOR_ATTACHMENT (invalid for a view format without it; needs the image's usage in `Img`) | review of d2613f85 | Invalid views (validation errors; undefined on RADV) |
| Depth-plane UAV/SRV colour twin | descriptor/host.rs:4103-4161 `twin_uav`; resource.rs:362 | lib.rs:2859 `depth_twin`, 2918, 2929, 5127 | mirrored | 578d459c | n/a |
| Stencil-plane twin (R8_UINT) | descriptor/host.rs:4123-4145 `twin_uav`; resource.rs:442-475 `twin_texture` | twin.rs `depth_twin(id, plane)`, viewdesc.rs `uav_stencil` | mirrored (copied by aspect, not drawn by a pass: twin.rs doc) | 578d459c; vkback 83072053 (t19: flat blocks gone) | n/a (was rank 3) |
| ResourceMinLODClamp | vkd3d resource.c:5806 | lib.rs:5100-5120 | mirrored | vkback f66cb986 (title sets none, t5) | n/a |
| Base-level images (`Made::base`, `from_base`) | resource.rs:1336, descriptor/host.rs:4408 | lib.rs:1724-1731, 4674, 5103; placed.rs:136-160 | partly: views without a resource object only; placed and committed resource objects get the full chain | 8d79927a; vkback fb98b02c (t11) | Object textures with unmapped big levels: fill refused or VRAM waste |
| Levels on demand (`first_shown`) | descriptor/host.rs:4244-4268, tiles.rs | placed: `hold_lower` placed.rs:117; objects: none | partly | 578d459c | Committed textures without memory in top levels read zeros there |
| Filler words 1 and 13 out of the placed key | descriptor/host.rs `without_filler` | lib.rs:4985-4990 | mirrored | n/a | n/a |
| Placed view over a GPU-written texture (`alias_of`) | resource.rs:1481; texture.rs:173 | placed.rs:12 `alias_at`, lib.rs:5006 | mirrored (compares bpp only) | 578d459c, run 88 (sky light cache zeros) | n/a |
| Views elsewhere in a GPU-written texture's memory | texture.rs:576 (diagnostic only) | none | missing on both | run 177 | Stale texels |
| Rule::Start supersede | descriptor/host.rs:600-720, 864; `heads_meet` (trustno1 71add4c99) | placed.rs `supersede_placed`, `heads_meet` | mirrored, with heads_meet since greenfield/up-vkback-1 (textures under 4 KiB packed back to back no longer supersede each other); the superseded slots' cache reset as `unmake` since ec520f0c (vkback-fix-1: a list read of the same words makes the slot again, an index-slot read leaves it null as `waiting_texture`; `COPIED_GRACE` not ported) | 310c6eb6; vkback 12574d74 (t5) | n/a |
| A slot that could not be made is made again at the next read of its record (`quick`/`made` set only when made, reset by `unmake`) | descriptor/host.rs:3131 `mirror` (`shown != key`), 2456-2472 `unmake`, 2724 `make_at` (null where no view is kept) | slotwrite.rs `Exit` (Written / Final / Retry / Uncached / Own) + `slot_exit`, backoff.rs, arena.rs `take_retry_slots`, live/slots.rs `forget_slots` | ported (ec520f0c, vkback-fix-1; audit A2): live's words cache no longer outlives a failure; retries after 1, 2, 4 ... 64 presents | audit A2 (twelve exits nulled and stayed cached after 2d4f44a9) | A slot nulled on a passing failure stays null while the title writes the same words. Open: buffer views over uncommitted memory keep their words |
| Slot keep for retired images | descriptor/host.rs:2836 `keep` | placed.rs:76-101 | mirrored | vkback 4781a9be | n/a |
| Keep-shown and neutral grey stand-ins | descriptor/host.rs:326-540 | none: a refused texture reads null (lib.rs:5030, 5078) | not needed for ordering (vkback fills in submission order) | d1c412c5, 4cd2d133 | A refused texture reads alpha 0 where the D3D12 path showed grey or the old view (156k refusals in t11): alpha-tested hair may vanish |
| Show a fresh image only after earlier batches ran (`show_new_later`) | descriptor/host.rs:333-348, 3216-3248; pool.rs `begun_before` (4cd2d133) | arena.rs `hold_new`, `take_retry_slots`; slotwrite.rs | ported (b299105a), fixed 2d4f44a9: null meanwhile, never the old view | devlost3 h1/h3; regress f1 | Device loss (old batches read fresh memory); kept old bytes garbled textures (int/p1) |
| Slot rewrites the layer starts under a submission in flight (`VIEWS_REMADE`) | descriptor/host.rs `texture_views_remade`, `VIEWS_REMADE` (fxceless 4679615a; `VICTORY_VIEWS_REMADE_QUIET` defers the pass) | remade.rs `count_remade` from placed.rs `supersede_placed`/`hold_lower`, arena.rs `take_retry_slots` | ported as measurement only (greenfield/small; no deferral) | fork PR #1219 (device loss) | Slots rewritten while a sent batch reads them in place: suspect for losses, unproven |
| Refused slots retried when room returns | descriptor/host.rs:1147 `TextureQueue::room` | residency.rs:80-87, live.rs:732 `retry_slots` | mirrored | vkback 4c096e5d (hs4) | n/a |
| t255 stride table | descriptor/host.rs:1254 `view_stride` | bufview.rs:51-60, lib.rs:4911 | mirrored | vkback vk18 | n/a |
| View-address table | descriptor/host.rs:3535-3567; `view_address` (fxceless 9a9091d1) for RT-structure SRVs | lib.rs push_one (maintainer words 0x101/0x102), bufview.rs `write_buffer`, `write_structure_view` | mirrored, RT-structure SRVs (dimension 11: `Location`) included (instance-node.md) | 027e367a, 0a5e247b | n/a |
| Raw twins at slot + 2^21 | descriptor/host.rs:3740, 1494 | lib.rs:89, 3040 | mirrored (exact copies: d3d12-path-gaps.md) | n/a | n/a |
| Buffer FirstElement × element size | descriptor/host.rs:3501 `buffer_range`, 3621 | bufview.rs:19; lib.rs:4932-4974 | mirrored | vkback 7b1d6752 | n/a |
| Buffer views the host refuses → null | descriptor/host.rs:3669 `buffer_view_ok` | bufview.rs:150-160 (cut at run/limit) | different (spans review ed4aa0b4, geometry.md) | run 10 (2026-11-24) | n/a |
| CBV 64 KiB / 256 alignment | descriptor/host.rs:4163-4194 | bufview.rs:153; exact.rs | different (d3d12-path-gaps.md) | 1d2f4763 | n/a |
| Structured views made raw | descriptor/host.rs:3641 | none | not needed (NVIDIA workaround, PR #193) | 578d459c | n/a |
| Placed texture UAVs | descriptor/host.rs:4356: null, "writes lost" (a reference gap) | lib.rs:4977-5050 makes them | different (vkback is right; to add to d3d12-path-gaps.md) | n/a | n/a |
| Only shader-visible heaps own slots; send-on-write | descriptor.rs:38-80, descriptor/sent.rs | lib.rs:4689-4704 | mirrored | 9d3dfbff/017ac677; vkback 314de0af, f5815f81 | n/a |
| Heap sync off the submitting thread (`sync_aside`) | descriptor/sync.rs `begin_sync_heaps`, `SyncedHeaps::drop` (the round waited for before the queue) | descjob.rs: index-slot bytes on the `vkback-desc` thread, the submission thread waits (`Ticket`) | mirrored (early rounds left out; image descriptors made on the renderer); order rule fixed 5589f4ee (vkback-fix-1, audit A0): collecting goes off only at a join, since vkback's jobs hold bytes made earlier while victory-gpu makes each slot from the record under its lock (host.rs:3131, 3170) | vkback d7056876 (perf-8 ABBA: renderer -6 ms a present) | n/a |
| Shader cache keyed by everything a translation depends on | victory-shader build.rs:64 `VICTORY_SHADER_SWITCHES`, emit/mod.rs `translation_fingerprint()` (source hash, every `VICTORY_*` switch, host settings) | shader.rs `cache_folder`: `tr-<BLAKE3(translate-dir --fingerprint, tool binaries)>` | mirrored since bc6142dd (vkback-fix-2, audit A24; before: three switches by hand). The fingerprint gained `memory_runs`, `memory_read_views`, `early_depth` | victory-shader | Stale shaders, void A/B runs |
| Translations kept on disk | pipeline/library.rs: the host's pipeline library, one file, mapped (`Blob`; run 60: 1,352 MB of process memory when read into a buffer) | shaderdb.rs: one SQLite file per translator key in the shader store (`db/tr-<key>.sqlite`), WAL, nothing mapped; read on vkback-xlate / vkback-pipe, written on vkback-shaderdb | different on purpose (rule 31: no mapped data, no file IO on the renderer; vkback keeps translations, the driver keeps compiled pipelines); shader-db.md | vkback 461af69a (greenfield/shader-db) | 20 million files in the scratch dir (a file per shader, ~31,000 per run folder) |
| Early list: pipelines a draw used are started when the title creates them | pipeline/library.rs `wanted_early` / `note_used` (decision 0007), a file of keys | warm.rs: the keys follow from the shader store's recorded pipelines (`warm::key_of` at the start read), no file of its own | mirrored in effect; different in storage (one record of used pipelines, not two; not per translator build) | vkback 461af69a | A cold list after every translator change: each pipeline made at its first draw (shader-db d1: 18 stalls against 4) |
| A panic while a pipeline or its translation is made fails that pipeline, not the thread | pipeline/make.rs:87-98 (`catch_unwind` around `HostPipeline::new`, "whoever waits for it is woken"), 778-789 (worker loop) | pipejob.rs `Workers::new`; xlate.rs `start`/`guarded` (translation pool, container writer) | mirrored (the pool and the container writer since 8d2f08a0, vkback-fix-2, audit A26) | victory-gpu | Pipelines "being made" for the rest of the run; after four panics no translation at all |
| A draw whose pipeline is not made in time | pipeline/make.rs:281, 436 `wait_budget` then `ready` leaves the draw out, each frame | pipewait.rs: waits (no drops); after `STUCK` (60 s) the pipeline is stuck: later draws left out without a wait, counted, frames shown, made if its job ends (`stuck_draw`); xlate.rs: a job running past 60 s is stuck | different on purpose (pipewait.rs "no drops"; the stuck state since 8d2f08a0: before, every draw waited 60 s again) | verify r1 (drops left wrong skin for the session); audit A26 | A hang by instalments |
| Lists recorded on many threads | host.rs:280 `HostList` (title threads); vkd3d command.c:3139 (pool per allocator) | tape.rs: vkCmd* taped on the renderer, replayed into worker-owned pools, resolved on the submission thread | different (decisions stay serial; only driver emission threaded) | vkback 6af0dab3 (rec-par ABBA: renderer -5.4 ms a present, fps not separated) | n/a |
| Texture uploads' recording | victory-gpu records uploads into the title's lists on the title's threads (texture.rs, draw.rs `heap_textures`) | setup job's fills taped and replayed on the recording threads (submit.rs `take_setup`, `VKB_FILL_TAPE`, image-create 74614e012) | different (vkback fills at Execute; emission threaded like the lists') | image-create ABBA: take_setup 423-460 -> 15-16 ms per 45 s | n/a |
| Texture memory blocks | pool.rs `Ranges::take` (first fit by address, 64 MiB blocks, grown inline by its caller) | arena.rs first fit by address, 256 MiB blocks, free lengths counted per block (image-create); spare blocks made ahead on thread vkback-arena (boat30-2 ed6f28372) | mirrored placement; vkback adds the length count, and makes blocks off the renderer (the reference grows inline) | image-create ABBA: arena 927-970 -> 180-222 ms per 45 s; boat30-2: GTT block time in slow frames 2,280 -> 0 ms | renderer frames of 300-860 ms at a GTT block (~285 ms each, kernel page clearing) |
| List recordings built off the renderer | host.rs:280 `HostList` (each list recorded into a host list on the title's thread as it is called); vkd3d command.c:3139 | live/liststage.rs `Decoder` on thread `vkback-decode`: the title's list calls and the records they read sorted into per-list recordings; the renderer gets each Execute with its lists as closed then | different (vkback replays calls at Execute, so the recording is its own; the order the renderer sees is unchanged) | vkback 1b6d6372 (cpu-perf-1 ABBA: renderer -6.0 ms a present, fps unchanged) | n/a |
| Slot written with no view resets all of it (`make_at` with nothing kept) | descriptor/host.rs:2724 `make_at`: `null_for`, `twin_made(index, false)`, `keep(index, None)` | slotwrite.rs `slot_reset` before the nulls (twin, exact home, stride entries) | mirrored | vkback e41ade14 (perf-9; before, the twin and stride entries stayed) | a nulled slot kept marking a depth twin written |
| View made once per record words (`make_listed`, `ListViews`) | descriptor/host.rs:2739, 5865 (per recording; constants, samplers out) | none: tried across recordings in e41ade14, no gain, removed b82d7877 (perf-spikes.md hand-off 9) | not needed (vkback's cost is the per-slot state, not the decode) | perf-9 | n/a |
| Root signature, push layout | root.rs:1-40 | translator meta, PS at word 32 (vkback-pitfalls.md) | different (written); over 32 words only noted | 2026-11-26 replay | A stage over 32 maintainer words reads wrong constants |

## Resources, textures, copies, clears

| Mechanism | victory-gpu site | vkback site | Status | Motivating commit/run | Risk if missing |
|---|---|---|---|---|---|
| MipLevels 0 = full chain | resource.rs:657 `mip_count` | frame/src/d3d.rs:235, lib.rs:1718 | mirrored | vkback 929b33e6 | n/a |
| Held levels (`placed_bytes_from`, `read_from`) | resource.rs:1313-1406 | frame/src/tiling.rs:532, placed.rs:117 | mirrored | vkback 12574d74, 0c92e3da | n/a |
| Title-filled vs GPU-written (flags & 7) | texture.rs:638 `title_written` | lib.rs:4728, 5029 | mirrored | 578d459c | n/a |
| Texture refresh trigger (guards, backing match) | watch.rs, texture.rs | texwatch.rs (PE guards; 40f51217 backing) | different (texwatch.rs:1-15, textures-garbled.md §1) | 40f51217 (vk50 yard) | n/a |
| Uploads/readbacks through memory umem does not back (CPU-attribute allocations) | list.rs `copy_texture_region`: `upload` + `defer_fill_buffer`; `read_back` + `defer_read_back`, host.rs `read_backs` | uploads: fill.rs `stage_title_bytes` (CPU-staged into the upload ring at record time); readbacks: landing.rs `read_back` (host ring, landed by the PE fence thread before the fences of the submit, `DONE_LAND`) | mirrored (uploads 325337d2, readbacks parity-4 046b8caa) | textures-5 h4/h5; parity-4 r1 (5x1 + 1x1 RGBA32F exposure meter, 2 per frame, = victory-gpu run 90) | n/a |
| GPU writes into title memory dirty textures | land.rs, watch `put_beside` | none: lib.rs:4438, 5421, UAV and label writes mark nothing | missing | record-1, textures-4 | Rank 7 |
| GPU-written textures tiled back into title memory (`texback`) | texback.rs (`texture_written`, `textures_back` at close, `land`) | texback.rs (slot reads -> `end_list`; GPU re-tile into umem, no CPU step); linear UAVs in place (lib.rs `make_linear_in_place`) | ported, different (greenfield/boat 67a5f02e, 99de4b67; texback.md) | run rw1; boat b2 | XOR-mode targets not covered (as on the D3D12 path); offset views of render targets still read stale memory |
| First copy into a title texture: uncovered texels zero | list.rs:~1120-1145, texture.rs:973 `zeros` | lib.rs:5538 fills from title memory first | different (title bytes as on the console; see Next in line; 0-1 per 5 s in the cell, p3) | runs n01, textures-1, n04 (atlas over a face) | Junk blocks where a bake didn't write |
| Copy source filled before a copy | list.rs ~943 (upstream #671) | lib.rs:5543 `ensure_image(src, true)` | mirrored | upstream #671 | n/a |
| Depth twin brought back before copy/resolve (`twin_use`) | list.rs ~948, 1318 | lib.rs:2929/2982 only from slot reads and depth writes | missing (0 hits in p3) | 578d459c | Copies of a compute-written depth read old depth |
| Depth↔colour image copies | vkd3d command.c:9805-9830, meta copy 10043 | lib.rs:5507, 5598 plain `cmd_copy_image`; maintenance8 not enabled | missing | vkd3d | Invalid copy (depth pyramids, soft-fade depth) |
| Depth/stencil buffer copies by plane | vkd3d utils.c:158-167 | lib.rs:5558, 5584: plane becomes a layer, DEPTH only | missing | vkd3d | Stencil uploads/readbacks invalid; D16S8 row length wrong |
| D24S8 → D32_SFLOAT_S8_UINT | vkd3d utils.c:728 | fmt.rs:44 | mirrored | vkd3d | n/a |
| D16_UNORM_S8_UINT (118-120) | resource.rs:245 `pc_format` (D24S8 stands in) | fmt.rs:77-81 native; pipelines too since 122562c9 (they named D32_SFLOAT_S8_UINT from the PE's 45 before: every draw into a D16S8 target mismatched); D32_SFLOAT_S8_UINT where the device has none (`fmt::D16S8_AS_D32`, set by `Dev::from_umem`; NVIDIA 620.73: 2 images in the world, 19,392 draws in 300 s lost their depth target before), the bias unit kept at 2^-16 by `pipejob::depth_bias` (`VK_EXT_depth_bias_control`: the UNORM representation forced, the factor times 256, as vkd3d-proton's `vkd3d_get_depth_bias_representation` does for D16 and D24); `make_image` refuses any other format the device lacks (creating one is undefined: NVIDIA's driver divides by zero at its clear); `VKB_NO_D16S8=1` runs the stand-in on a device that has the format | different: RADV has it as an optimal depth-stencil format (vulkaninfo 2026-11-27) | 28494774 | n/a |
| Render-target stand-ins 86/115/67 | resource.rs:254-313 `target_format`, `stands_in`; pipeline/host.rs:248 | PE `to_bytes` appends the title's own target and depth formats; frame::gfx `rt_formats`/`depth_format` are the title's, `host_*` the PE's; census.rs counts views the host format would have mismatched; make_image still drops COLOR_ATTACHMENT for a format that can't render (counted) | different: vkback takes the title's formats, RADV renders all of them (122562c9, greenfield/parity-2) | 578d459c (NVIDIA refused 86/115) | n/a |
| ResolveSubresource: clip, format, depth | list.rs:1290-1360 | lib.rs:5620-5634: COLOR only, mip-0 extent, format ignored | partly | 754619f3; 578d459c ("the console clips a larger source") | Out-of-bounds or wrong-format resolves |
| ResolveSubresource of a typeless (integer-mapped) image in a typed format | vkd3d command.c:12755-12810 `d3d12_command_list_resolve_subresource` -> `select_resolve_path(.., format, mode)` (render-pass or compute resolve in `format`) | lib.rs `resolve`: vkCmdResolveImage in the image's own format; integer formats take one sample | missing, counted since 9d0c68a8 (vkback-fix-2, audit A28: note "resolve of an integer-mapped (typeless) image ..."); 0 in prison and boat runs | vkd3d | Unresolved edges on typeless multisampled targets |
| Upload (footprint -> subresource) with a source box: the box's corner is an offset into the footprint | vkd3d command.c:9551-9557 `vk_buffer_image_copy_from_d3d12`, vkd3d_private.h:6691-6698 `vkd3d_format_get_data_offset` | lib.rs `copy_texture_region` + copysub.rs `footprint_corner` (also the readback's destination corner, landing.rs) | mirrored since cee8ecd0 (vkback-fix-2, audit A27; before, the footprint's top-left texels were read); deviation: slice rows round up to blocks | vkd3d | Wrong texels where a title uploads part of a footprint |
| CopyTextureRegion with an empty source box copies nothing | vkd3d command.c:11151-11155 (`!validate_d3d12_box(src_box)` returns), 10257-10262 | lib.rs `copy_texture_region` head, copysub.rs `box_extent` | mirrored since cee8ecd0 (counted; the extents were plain subtractions) | vkd3d | A wrapped extent from the title's words |
| Clear colour per view format | vkd3d command.c:15856-15940 | clear.rs `color_value` written (890c532b), held back (f1da5908): float bits again, would-change noted | missing (held back) | vkd3d | Rank 9; device losses c5/c5b under study |
| Clear rects | list.rs:1369-1470; vkd3d command.c:3510, 3606 | clear.rs `clip`, `clear_rects`: clipped, vkCmdClearAttachments (890c532b) | mirrored | vkd3d | n/a |
| Clear subresource range | D3D12 view | lib.rs:5225-5263 | mirrored | n/a | n/a |
| Texture → buffer readback | list.rs ~1028 (deferred, run 90) | landing.rs `read_back`: in place where umem backs the footprint, landed otherwise | different (in place where it can be); source box origin and BC row length fixed, DstX/Y/Z offset into the footprint (victory-gpu refuses them; counted, 0 in r1) (parity-4 046b8caa) | run 90 | n/a |
| Uploads from D3D12 heaps | resource.rs `create_heap` → `Memory::new` | lib.rs:5547 "texture upload of unknown resources" (~5.8k/run) | missing (heap-umem.patch prepared) | textures-garbled.md round 2 | Small uploads and query results lost (rank 8) |
| Self-copy over one memory skipped | list.rs ~930 | separate images | not needed | run 205 | n/a |
| Reserved resources, UpdateTileMappings | tiles.rs | base-level images | different (textures-garbled.md round 2 §3); title makes no reserved resources | runs 188/189 | n/a |
| Residency line, idle let-go, target reserve | resource.rs:1740, 2098, 1789; `evict_unused` takes the free bytes of the texture heaps off the card's use (`placement::free_bytes`) | residency.rs `over_line`, `past_line`: both lines take the free bytes of their own heap's arena blocks off its use (the D3D12 path has no GTT line) | mirrored | 578d459c, tex-letgo.md | n/a |
| Command buffer memory | vkd3d command.c:2506-2545 (pool per allocator, reset, recycled handles capped at 256) | one pool; `trim_pool` once a second (residency.rs); setup buffers reset and reused, 8 kept (submit.rs `VKB_SETUP_RECYCLE`, image-create 74614e012) | different (vkback owns one pool for the run) | 26bb00e6, vram.md | VRAM fills with recycled command streams |
| Host-copy plumbing (inplace, land, safecopy, titlewrite, copystat, upload, texture/ahead) | those files | umem in place | not needed (upload.rs's 40-bit rule still runs PE-side, unverified for vkback) | record-1, faults-1 | n/a |
| Typeless/sRGB views | resource.rs:600-655 | MUTABLE_FORMAT lib.rs:1743, 3897 | mirrored (BC images lack BLOCK_TEXEL_VIEW_COMPATIBLE; need unverified) | 578d459c | n/a |

## Draw state, output merger, watch

| Mechanism | victory-gpu site | vkback site | Status | Motivating commit/run | Risk if missing |
|---|---|---|---|---|---|
| Depth bounds test | pipeline/host.rs:205-232, 937-1000; draw.rs:1169, 4697 | PE `to_bytes` sends the flag; pipejob.rs `make_gfx` (only with a depth aspect, vkd3d state.c:5585); pipestate.rs `ListState::record` (dynamic, per draw, 0..1 at list start) | ported (825b1cf8, greenfield/parity-pipe) | c96b4f2b (#82) | Not used in the cell (p0) |
| Alpha to coverage | pipeline/host.rs:775 to vkd3d state.c:4636 | pipejob.rs `make_gfx`; off when the PS writes SampleMask (vkd3d state.c:5092, `pipestate::spirv_uses`) | ported (20e0a548) | 76838628 (never ported) | 0 draws in the cell (p0) |
| Sample mask | pipeline/host.rs:776 to vkd3d state.c:4600 | pipejob.rs `make_gfx` | ported (20e0a548) | 76838628 | 0 draws in the cell (p0) |
| ROVs / fragment shader interlock | victory-shader emit/mod.rs:1315 (389db9ef); vkd3d device.c:133, 1587, 9306, 10861 | umem/src/lib.rs full_features device | ported (e5bbc296) | 389db9ef | 0 interlock pipelines in the cell (p0) |
| Primitive restart | pipeline/host.rs:262, 783 to vkd3d state.c:4807, command.c:8542 | pipejob.rs `DYNAMIC_INPUT`; pipestate.rs `restart` per draw | ported (68db29f8) | 76838628 | 0 strip-cut draws in the cell (p0) |
| Conservative raster, forced sample count | to vkd3d: state.c:3757-3770 (conservative), 3753 (ForcedSampleCount ignored) | pipejob.rs make_gfx (overestimate), pipestate.rs host_state (noted without the extension; forced count noted) | mirrored (vkback c25ad370; t21: 9 pipelines) | 76838628 | n/a |
| Logic ops | to vkd3d state.c:4172 | lib.rs:3460 note | partly (counted, 0 in t11) | 76838628 | none seen |
| Integer targets: blending off | pipeline/host.rs:131-190 `host_blend` | pipestate.rs `host_state` (same guards; integer test on the Vulkan format, `fmt::is_vk_integer`), noted per pipeline | ported (fbe4936f, greenfield/parity-2) | eb5061cc (R8_UINT world target) | n/a |
| Depth clip vs clamp | vkd3d state.c:3742, 3775 (depth_clip_enable ext) | pipejob.rs:114 `depth_clamp_enable(!depth_clip)` | partly | 76838628 | Small |
| Depth bias; blend and dual source; cull, fill, stencil | to vkd3d | pipejob.rs:111-133, fmt.rs:101-137 | mirrored | 76838628 | n/a |
| All viewports and scissors | draw.rs:1130-1157, 4675 | lib.rs:4098, 4190; pipejob.rs:110 count 1 | partly (0 multi-viewport draws in p3) | 76838628 | Per-primitive viewport passes (cascades, cube faces) all land in 0 |
| Scissor when the title sets none | D3D12: zero scissor | lib.rs:4099 full extent | different (unwritten) | n/a | Low |
| Viewport Y flip | vkd3d | lib.rs:4190 | mirrored | n/a | n/a |
| Null RTV keeps its slot | draw.rs:1072-1085 | lib.rs:4070-4081 drops the whole draw (counted, 0 in t11) | partly | n/a | Draws lost |
| Read-only DSV | draw.rs:4322-4343 `depth_state`; vkd3d command.c:15350, 8481-8493 | pipestate.rs `ListState::record` (dynamic depth write and stencil write mask), twin.rs `depth_written` per plane | mirrored (vkback de464c96; layouts stay GENERAL) | vkd3d; t18: 17,755 read-only binds per minute | n/a |
| Resource states and layouts | draw.rs host states | GENERAL + title barriers as epochs (lib.rs:4807-4834) | different (vkback-pitfalls.md, ba9fa228) | ba9fa228 | DCC cost of GENERAL on RDNA4 not measured |
| Rect lists via geometry stage, CPU fallback | primitive.rs, pipeline/host.rs `rect_list_gs` | lib.rs:3558-3665, 4033-4113; shader.rs:315 | mirrored | d996e8f7, 9cd2b6f7, 0a523405 | n/a |
| Console topologies (fans, quads, adjacency, patches) | draw.rs:967-983 triangle list, logged | lib.rs:4100-4106 silently | partly (rule 5) | 28494774 | Wrong on both paths; vkback doesn't count |
| Thread-dimension dispatches (0x20) | draw.rs:4229, list.rs:1506 | lib.rs:5806-5812, 4332 | mirrored | bc3cd4b0, 810efe58 | n/a |
| Bind cache for targets | draw.rs:1053-1128 | lib.rs:3870-3885 | mirrored (perf) | n/a | n/a |
| Vertex and index binds only where changed | vkd3d command.c:8547-8552 `dirty_vbos`, 7683-7688 (rebind all when strides become dynamic again), 9189-9204 index | pipestate.rs `DynSet::vertex_changed`, `index_changed`, `pipeline` | mirrored (vkback e50ec3e4 without the 7683 guard: exposure draw with stride 0, exposure-pair.md; guard in 38f7df87) | vkd3d | n/a |
| Per-list default state | draw.rs:960 `reset` | lib.rs:5636-5660 | mirrored | vkback 86915cda, 9271aa57 | n/a |
| State replay after a list cut | draw.rs:1186-1215 | holds submissions instead | not needed | n/a | n/a |
| Shadow host copies, picked writes, copy-back | shadow.rs, picked.rs | none | not needed (umem in place) | decision 0007 | n/a |
| Views not on 4 bytes | shadow.rs:5888 nulls them | exact.rs homes | different (d3d12-path-gaps.md) | vkback acf148c1 | n/a |
| Write watch, guards, one page at several addresses | watch.rs:17-35, 1210 | shared PE guards; texwatch.rs:12-15 backing; f02dd14f | mirrored (shared) | 40f51217, f02dd14f | n/a |
| Ambient stand-in for traced light | ambient.rs | none | not ported (not console behaviour; reason unwritten) | 06031237 / 4f45ab88 | Interiors darker than a D3D12 run with VICTORY_AMBIENT: compare pictures with that in mind |
| Console method 0x248 "pixel shader depth order" | list.rs:2447 ignored | not received | gap on both | 28494774 | Unknown; possibly POPS or hair ordering |
| Robustness | vkd3d keeps robustBufferAccess with robustness2 (device.c:2625) | umem/src/lib.rs and vkback dev.rs keep every queried feature | mirrored (e5bbc296) | n/a | n/a |

## Lists, queues, indirect, queries, pipelines

| Mechanism | victory-gpu site | vkback site | Status | Motivating commit/run | Risk if missing |
|---|---|---|---|---|---|
| Query resolve values | list.rs:1518-1580 (`defer_write` for every kind) | landing.rs `resolve_query_data` | mirrored values; outside umem: timestamps as stamps, other kinds landed after the list (`land_bytes`, parity-4) | 28494774; t11 0x57f0000; parity-4 r1 (4 buffers 0x2830000-0x2b70000, 60 per window) | Rank 8 |
| Bottom-of-pipe label and timestamp writes | list.rs:2303-2330 | landing.rs `write_label` (landed outside umem, parity-4); live.rs `on_stamps`; codes.rs `DONE_STAMP_*` | mirrored | 28494774 | n/a |
| Value waits, held queues, release at present | list.rs:2083-2260; queue.rs `Held` | live.rs:91-125, 802-990 | mirrored | 578d459c; vkback b4c1b1a3 (live4) | n/a |
| Present on the queue worker (blit submit, QueuePresent) | vkd3d swapchain.c `dxgi_vk_swap_chain_Present` -> `d3d12_command_queue_enqueue_callback` (command.c:26432, run at :26653) | submit.rs `Job::Call`/`queue_call`, present.rs `Queued` | partly (acquire and recording stay on the renderer; no per-image release semaphores) | greenfield/streaming-2 bdef1adb; streaming.md ABBA 1 | Renderer waits for the submission thread each present (perf only) |
| Present planes (PresentX with several planes: the Series S version's frame plus a subtitle/menu plane) | queue.rs `present` (records plane 0's resources only; shows nothing itself); vkd3d-proton: no counterpart (one swapchain image a present) | live/present.rs (plane 0 = the call's resource when the frame handed it to the display; the other texture handed over in the same frame is the plane above), present/plane.rs (scaled, blended premultiplied over the frame) | different: no counterpart; both planes fill the screen (the plane parameters' placement and colour space are not read) | Series S black picture, 2026-12-02 | The Series S version's picture is black (only its mostly transparent top plane shown) |
| Sparse binds ordered against GPU work (title memory map/unmap) | tiles.rs (UpdateTileMappings on the queue); vkd3d command.c:26335-26385 `d3d12_command_queue_flush_sparse` | umem/src/binds.rs (`flush`, `queue_submit`), vkback dev.rs `submit_on` | ported (greenfield/umem-binds 25e957df; two timelines and batched flushes, umem-binds.md) | devlost s4/n1; d1 bind churn | TCP read permission fault + ring timeout (device loss) |
| Fence ordering across queues | queue.rs, fence.rs | one Vulkan queue in submission order (live.rs:802-870) | different (simpler) | live4 | Async compute overlap lost (perf only) |
| ExecuteIndirect single-argument, type 105, count buffer | list.rs:2001-2055, signature.rs | lib.rs:5301-5420, frame/src/indirect.rs:28-50 | mirrored | 35b054ec | n/a |
| ExecuteIndirect `max > 1` | indirect.rs:80-92, 417 | lib.rs:5308 first record only (counted, 0 in t11 and t17) | partly | 35b054ec | GPU-driven multi-draws lose all but the first (the title uses none in the cell) |
| Indirect clamp values | indirect.rs:45-235 | shaders/clamp.comp | mirrored | a9c2e991, 84eae352 | n/a |
| Per-list indirect budget 2^27 | indirect.rs:25-29, 160-205 | none | missing | f85101b6 | Garbage records can run for seconds |
| Indirect windows and batches | indirect/batch.rs | one clamp per call in epoch prologues (lib.rs:1522-1565) | different (precise sync) | perf | One 1-thread dispatch per indirect call |
| Indirect DispatchMeshX | list.rs:1918-1932 drops | lib.rs:5289-5296 drops | gap on both (d3d12-path-gaps.md) | n/a | Lost mesh work |
| Structure-builder pipelines skipped | pipeline.rs:290-340 `of_builder` | live.rs:667, lib.rs:435-442 (PE decision sent) | mirrored | 211d763f | n/a |
| Barrier groups as global barriers | list.rs:1599-1634, 2270 | lib.rs:4807-4834 (+ read-to-read skip) | mirrored | 28494774 | n/a |
| Pipeline wait budget 500 ms | pipeline/make.rs:281-294 | lib.rs:3693-3712 | mirrored | 35b054ec | n/a |
| Screen passes first, 10 s budget | pipeline/make.rs:15-22, 296-331 | none | missing | a9896686 (textures-d2: no lamps) | Cold cache: one-shot lighting bakes dropped for the run |
| Wave64 for compute, mesh, task | host.rs:1011-1020 | pipejob.rs:80-90 | mirrored | n/a | n/a |
| Input layout, append-aligned offsets | pipeline/host.rs:340-388 | lib.rs:3818-3865 | mirrored (not re-verified line by line) | 28494774 | n/a |
| CopyResource stand-in/self-copy skips | list.rs:900-980 | lib.rs:5507-5540 | partly (stand-ins don't exist) | run 205 | Low |
| Host-copy machinery, thin lists, async submit, TDR, panels, timeline | host/*.rs, list/thin.rs, queue/, tdr.rs, timeline/ | umem in place; submission thread; VKB_LAT | not needed | n/a | n/a |

## Cheap checks that settle several rows

- One counting run settles ranks 1-4: count, per world frame, pipelines with DepthBoundsTestEnable and
  `OMSetDepthBounds` calls, stencil-format SRVs (22/47/120), A8 and X8 views, and non-default component
  mappings.
- `<shot>.skip` (28ad6024) can then take out depth-bounded pipelines: if the blocks change with them, rank 1
  is confirmed.
- vulkaninfo on this device settles the stand-in rows: COLOR_ATTACHMENT for E5B9G9R9 and A4R4G4B4, and
  optimal depth support for D16_UNORM_S8_UINT. *Done 2026-11-27: all supported (see Next in line).*
- RenderDoc on the hair draw (rule 19): is its pixel shader an interlock shader, and does its pipeline set
  alpha to coverage and a strip cut? *Partly answered by p0 (2026-11-27): no draw in the cell uses any of
  them, so the hair draw is either missing (dropped, culled, never issued) or uses none of these states.*
- Mesh pipelines declared PRIMITIVE_TOPOLOGY dynamic (VUID 07065); fixed with rank 10 (68db29f8).
