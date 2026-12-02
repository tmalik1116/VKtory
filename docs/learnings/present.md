# vkback present: into the title's own window

*Merged 2026-11-29 (merge-1129): `VKB_PRESENT_BLIT` removed (its removal condition, the maintainer's look, met by the test-1129b play test); the blit stays only where the area filter does not apply.*

## Current state (2026-11-30, present-pacing)

- **Pacing:** FIFO swapchain (vsync, no tearing), surface minimum but at least 3 images plus one (4 on Xwayland), the
  title never waits for the display (acquire timeout 0, present on the submission thread). The title window is
  **borderless full screen** on the primary monitor (victory-hle lifecycle.rs `full_screen`), so KWin turns VRR on and
  each frame is shown when it is ready (48-165 Hz on the LG; below that amdgpu repeats frames). No windowed mode any
  more. Details and numbers: "Pacing: vsync, full screen, VRR" below.

## Present planes: the Series S version (2026-12-02)

- **The Series S version presents two planes; the Series X version one.** A per-frame log of the Present call
  and the textures the frame hands to the display (barrier layout 31), Seen on: 8610484 (RX 6800 XT): Series X
  names one 3840x2160 R8G8B8A8_UNORM texture in both; Series S's call names its 1920x1080 R8G8B8A8_UNORM frame
  (plane 0, `planes` = 2) and the same barrier also hands over a 3840x2160 R8G8B8A8_UNORM texture: subtitles,
  prompts and menus, cleared to (0, 0, 0, 0) and transparent elsewhere (11.6% non-zero). Each version alternates
  two such sets of buffers frame by frame.
- **Why Series S was black on every card:** the window showed the last texture handed over (`present_hint`),
  which for Series S is that top plane. A pixel probe frame showed the title's last draw writing the 1920x1080
  frame with the right colours; the shown source was the 3840x2160 texture with only a subtitle block in it.
- **The top plane is premultiplied** (measured, not documented): over 137k non-zero sampled texels no colour
  channel is above its alpha. vkback blends it ONE, ONE_MINUS_SRC_ALPHA over the letterboxed frame
  (present/plane.rs: a linear blit to the letterbox size, a copy to a buffer, the overlay panel's blend draw).
- **Not known:** where the console places and how it scales each plane, and in which space its display blends
  (victory-gpu's `Plane` struct holds only token, count and resources; the rest of the plane parameters is not
  read). Both planes are taken to fill the screen, which matches the subtitle position seen.
- **Tool note:** a `<shot>.trace` frame in the Series X version lost the device twice (GPUVM fault in the
  32-bit window, presents 1666 and 1780) while untraced runs did not; the planes were read from the log
  line instead.

## Earlier state (2026-11-27)

- Done and in greenfield/main (c51a0cb4): vkback presents into the title's own Wine window
  through a child X window on its own xcb connection; input stays Wine's. One window, picture
  and keyboard proven (runs n1, n2, c1).
- Limits: winex11 only (no Wayland); shadow mode (`VICTORY_VKBACK=1`) shows nothing from vkback.
- Open: `present: window show` costs about 2 ms of renderer time per present (not looked into);
  window shots stalled the renderer (perf-spikes.md); *fixed 2026-11-29 (fastshot):* present/shot.rs, 12-37 us per shot.

Branch `greenfield/present-game-window` (2026-11-27). Code: `greenfield/vkback/src/present.rs`,
`present/xcb.rs`, victory-gpu `vklive.rs` (`send_window`), victory-hle `lifecycle.rs` (the hook
reports the title's top-level window).

## How it works

- **X11 event tests:** `real_events_decode` uses events and errors from an X server. A set
  `DISPLAY` can still point to a server the process cannot reach, and headless CI needs a
  server of its own to exercise the test. The CI job starts Xvfb for this check. To run it
  locally with Xvfb and xauth installed, run from `greenfield/`:
  `xvfb-run -a cargo test -p vkback --lib --locked present::xcb::tests::real_events_decode -- --ignored --exact`.

- **winex11 keeps each HWND's X window in the window property `__wine_x11_whole_window`.**
  *Solid* (Proton experimental_11.0 winex11 window.c `whole_window_prop`, set in
  `create_whole_window` and removed in `destroy_whole_window`; the string is in Proton
  Experimental 11's winex11.so). The PE side reads it with `GetPropW` and hands it over with
  `OP_LIVE_WINDOW` (30): at the first present, then once a second (winex11 makes the whole
  window again on some style changes). There is no client-window property in Wine 11.
- **We mirror winex11's Vulkan client window.** Wine's own Vulkan surface is a child X window
  of the whole window (init.c `x11drv_client_surface_create` -> window.c `create_client_window`:
  bit/win gravity NorthWest, backing store NotUseful, border 0, no input mask, placed at
  client - visible offset). vkback makes the same kind of child on a connection of its own
  (`xcb_connect(NULL)`, the process's DISPLAY), at (0,0) with the whole window's size, and
  puts the swapchain on it. It watches the whole window with StructureNotify (each client has
  its own event mask on a window) to follow its size, see minimise (unmap) and destroy.
- **Input stays Wine's.** The child selects no input, so the X server sends keys and the
  mouse on to the whole window, as for winex11's own client window.
- **xcb, not Xlib.** *Solid* (winex11 x11drv_main.c `error_handler`/`ignore_error`): Xlib's
  error handler is process-wide, winex11 installs its own, and it passes errors on displays it
  doesn't know to Xlib's default handler, which exits the process. One BadWindow on our own
  Xlib display (a resize racing a destroyed game window) would end the title. On an xcb
  connection errors are events we read; vkback counts them and logs each kind once. umem's
  instance enables `VK_KHR_xcb_surface` for this.
- **Whole window = client area here.** *Solid* (run n1): the title window's client was
  2560x1414 when created, the whole window 2552x1406 a moment later (mid-maximise), then the
  window manager set it to 1880x1052 and later 2520x1412; the presenter followed each change
  ("the game window is now WxH; swapchain made again"). With a decorated, managed window
  winex11's visible rect is the client rect, so a child at (0,0) covering the whole window covers
  the client area. A Wine-drawn frame (an undecorated window with WS_CAPTION) would be covered
  too: not seen with this title.
- **GetGeometry on a gone window gives BadDrawable (9), not BadWindow (3).** *Solid*
  (unit test `present::xcb::tests::real_events_decode`, against the X server).
- **A top-level window's resize goes to the window manager.** *Solid* (same test): a
  ConfigureWindow on a child of the root is redirected (SubstructureRedirect) and not applied.
  Our child sits one level down in Wine's window, so it is resized directly.

## Limits

- **Only winex11.** Under winewayland `__wine_x11_whole_window` is never set; the PE side logs
  once that nothing can be shown. Wayland support is out of scope.
- **Shadow mode (`VICTORY_VKBACK=1`) shows nothing from vkback**: the D3D12 path's DXGI swap
  chain owns the title's window there, and no window is sent. `VKB_LIVE_SHOT` needs a
  presenter, so it does not work in shadow mode either.
- In standalone there is no DXGI swap chain at all (`queue.rs` skips the host present when
  `standalone_present()`; no "presenting to a window" line in standalone logs), so nothing else
  presents into the window.
- A resize waits for the device to go idle (`recreate`): without
  `VK_EXT_swapchain_maintenance1` only that says the old swapchain's images are done. Rare
  (maintainer resizes), so not worth more yet.

## Measured (2026-11-27, intro and first cutscene, same driver, b1 = main-cpu, n1 = this branch)

| | b1 (own 1280x720 window) | n1 (game window, 1880x1052 then 2520x1412) |
| --- | --- | --- |
| presents per second, 40-100 s | 17.0 | 17.6 |
| present -> shown (renderer), median / p90 | 2.7 / 7.0 ms | 3.1 / 8.6 ms |
| present to present, median | 33.4 ms | 33.4 ms |

*Inconclusive* (one run each): the small rise in present cost fits the larger blit (3.9x the
pixels). The multi-second present spikes in both runs are `VKB_LIVE_SHOT` readbacks (the shot
waits for its fence and writes the PPM on the renderer thread), not the window.

## Proof runs (<scratch>/window/)

- **One window.** *Solid* (n1, n2): `_NET_CLIENT_LIST` holds only the title's Wine window
  ("Americas", 0x1e00001) at 42/75/100 s; on main-cpu (b1) there was a second one,
  "VIctory vkback (live) | frame ...". The maintainer watched n1 and confirmed the picture is in the
  game window.
- **The picture is in the game window.** *Solid*: `import -window 0x1e00001` (X GetImage of
  the Wine window) at 75 s shows the title's cutscene: `n1/xwin-75.png` (world draws, up to
  7358 draws/frame).
- **Keyboard through X reaches the title.** n2: no keys file; `tools/xkey.py` sent Return
  (XSendEvent, propagate) to our child window every 4 s from 30 to 70 s, with one synthetic
  FocusIn first; the game window was the active window throughout (`_NET_ACTIVE_WINDOW`
  0x1e00001). The title went from the intro (44 s) into the cutscenes (77 s, 100 s), as b1 did
  with the keys file. *Solid*: control run c1 (same build, no input at all) stayed on the
  account picker screen at 44, 77 and 100 s, so the X-sent keys moved the title on.

## Open

- Shadow mode has no vkback picture (see Limits); fine while standalone is the target.
- The Bink intro shows green (`n1/shot-1`), in b1 too: not a present issue (gf-bink's work).
- `present: window show` costs about 2 ms of renderer time per present in both builds
  (120-140 ms per 60 presents); not looked into.

## Downscale into the window: area filter (present-scale, 2026-11-29)

- The title presents 3840x2160 `R8G8B8A8_UNORM` (SDR, display-encoded values; the swapchain is `B8G8R8A8_UNORM`,
  `SRGB_NONLINEAR`). Window 1880x1052 in the runs (letterbox 1870x1052, shrink 2.05x); the old one-tap bilinear
  `vkCmdBlitImage` skips source pixels at any shrink above 2x (broken chain-link wires, shimmering foliage).
- Now (greenfield/present-scale, `present/scale.rs`, `shaders/present_scale.comp`): compute AREA (box) filter in linear
  light (sRGB decode, coverage-weighted average, encode) into an intermediate RGBA8 STORAGE image sized to the letterbox,
  then a 1:1 (NEAREST) blit into the swapchain image and the held copy. Same size, an enlargement, an unsampleable source
  or `VKB_PRESENT_BLIT=1` keep the bilinear blit. Float sources are averaged as already linear (none presented so far).
- Cost (timestamps around barrier wait, dispatch and copies, logged every 256 presents): filter 0.09-0.23 ms (GPU clock
  dependent), old blit 0.034 ms.
- Proof: the raw source dump (`shot-N.src.bin`; since fastshot 2026-11-29 only on request, `touch <run>/shot.src`) reproduces both pictures offline (<scratch>/pscale/offline.py): the
  game's shot equals the numpy area filter to 1 8-bit step (mean 0.000), the blit run equals the numpy bilinear (mean 0.02).
  So the A/B is on the exact same frame; crops in <scratch>/pscale/*.png.
- Overlay (compile line) frames did not occur in any present-scale run (stalls stay under the 200 ms threshold even with a
  cold RADV cache), so the overlay's compose over the filtered held copy was not seen on screen; the held copy itself is
  filled every frame (keep is on by default) and ran clean under VK_LAYER_KHRONOS_validation.

## Pacing: vsync, full screen, VRR (present-pacing, 2026-11-29/30)

Question (maintainer 2026-11-29): play looked smoother in the OBS preview on a 60 Hz screen than in the game window on the
165 Hz screen. Maintainer decision: vsync for console parity, never the double-buffered snap (30 -> 20/15); then, after the
measurements below, full screen + VRR as the normal way the game runs.

- **What the surface offers** *(solid, vulkaninfo on Xwayland, Mesa 26.3.1 RADV, KWin 6.8.3, xorg-xwayland 24.1.15)*:
  IMMEDIATE, MAILBOX, FIFO, FIFO_RELAXED; minImageCount 3 (MAILBOX 4); VK_KHR_present_id/present_wait,
  VK_EXT_present_timing, VK_EXT_swapchain_maintenance1 offered by the device.
- **The title asks for 33.333 ms** (SetFrameIntervalX; frame.rs paces with its own clock, not the display) *(solid,
  log "frame interval")*. trustno1 bacb40209: the title picks the interval from its 30 fps setting and the display's
  60/120 Hz. On 164.96 Hz that is 5.5 refreshes a frame: even perfect frames show 5,6,5,6 refreshes apart
  (30.3/36.4 ms); on 60 Hz it is exactly 2. *Likely* most of "smoother on the OBS screen" (not measured on screen).
- **Reference:** victory-gpu host.rs present: `Present(0, 0)` on FLIP_DISCARD without the tearing flag (mailbox in
  vkd3d-proton), so the D3D12 path did not vsync either; not followed (the console flips at vblank). PresentX's
  present parameters are not read (queue.rs `present`).
- **Windowed, vsync changes nothing** *(solid, one boat MEASURE pair, old1 IMMEDIATE vs fifo1 FIFO 4 images)*: KWin
  composites windows at its refresh, so neither mode tears and the display intervals were the same: fps 24.3 vs 23.7,
  on-screen interval mean 43.1/43.8 ms, sd 22.7/26.0, frame-to-frame change p50 8.8/8.6 ms, vkQueuePresent to on
  screen p50 12.5/13.4 ms. The vkQueuePresent call (submission thread) p50 0.33 ms, 12 calls over 5 ms in both runs
  (FIFO does not make it wait: Mesa's X11 WSI hands FIFO presents to its own thread).
- **The maintainer plays maximised, not full screen** (play runs: 2520x1412), and DP-3's KWin policy is "Vrr: Automatic",
  which engages for full-screen windows only. Before 2026-11-29 the window was fitted and maximised (lifecycle.rs
  `fit`/`maximize`, removed).
- **Full screen engages VRR** *(solid, fs1)*: the title window is made `WS_POPUP` at the primary monitor's size;
  winex11 announces it as `_NET_WM_STATE_FULLSCREEN` (window.c `update_net_wm_states`: covers the monitor, no
  caption). Swapchain 2560x1440 FIFO, 4 images. The 165 Hz screen's CRTC property VRR_ENABLED read 1 for the whole
  world part of the run (0 for the first 38 s, the loading screens, and after the run ended; world from 40 s). fps 23.96 (old1 24.3,
  fifo1 23.7: inside the spread), no device loss, presents 4506 shown 4350 (old1 4614/4422: the same skip rate).
- **But not in every run** *(observed, gate1 2026-11-30, same build)*: VRR_ENABLED was 1 during the loading screens
  (2-22 s) and 0 for the whole world part. *Guess, not proven:* KWin's "Automatic" follows the ACTIVE window, and
  focus was elsewhere during that agent run (the maintainer at the PC). vrrwatch.sh now logs `_NET_ACTIVE_WINDOW` next to
  VRR_ENABLED to settle it; the maintainer's own play (game focused) is the case that matters.
- **Below the VRR range:** the LG ULTRAGEAR's EDID range is 48-165 Hz; 165/48 > 2, so amdgpu DC's below-the-range
  program (frame doubling, LFC) shows a 24 fps frame twice at 48 Hz rather than dropping out of VRR *(from the
  driver's design, not measured on screen: its state is only in root-only debugfs)*.
- **Limit of the on-screen trace:** the `onscreen` times (vkWaitForPresentKHR returned) are not locked to refreshes
  even windowed at a fixed 165 Hz (interval / 6.06 ms is spread over all fractions), so Xwayland's present-complete
  events arrive with ms of jitter. They give the latency to the display and the interval spread, but cannot prove
  VRR cadence; VRR_ENABLED does that. VK_EXT_present_timing (offered) would give real display times if needed.
- **The maintainer's eye decides** (smoothness is subjective, maintainer 2026-11-29): the play build goes to the maintainer.

## Handing the present to the submission thread: the fence and swapchain stay in use until it has run (2026-11-30)

- **Cause:** `show` sets `in_flight` when it hands the blit to the submission thread, before that thread has called
  `vkQueueSubmit(.., fence)` and `vkQueuePresentKHR(swapchain)`. The next `show` then called `vkGetFenceStatus`/
  `vkResetFences` and `vkAcquireNextImageKHR` while the other thread could still be inside those calls. The fence
  and the swapchain are externally synchronized parameters (Vulkan spec, "Threading Behavior"); a signaled fence
  does not mean the present has returned. RADV accepted it, so nothing showed on screen.
- **How to recognise it:** `UNASSIGNED-Threading-MultipleThreads-Read`/`-Write` under the validation layer, naming
  threads `vkback-live` and `vkback-submit`. Measured on an RX 6800 XT (RDNA2, Mesa 26.3.1), base commit ac9badb, one
  run with thread-safety checks: three reports, all `VkFence` (`vkGetFenceStatus` vs `vkQueueSubmit`). The swapchain
  pair did not fire in that run (timing-dependent).
- **What holds:** the renderer touches the fence and the swapchain only when `Out::queued` is 0 (comment at the check in
  `show`).
