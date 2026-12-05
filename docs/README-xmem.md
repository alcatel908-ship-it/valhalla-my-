# VIctory xmem

[VIctory](https://github.com/Marvisak/VIctory) on Linux with an AMD card.
A patched RADV maps the title's memory straight into the GPU, the way the
console shares it, so nothing is copied back and forth every frame.

No game files in here. Bring your own dump.

## Status

Project owner is currently working on a rewrite in a new repo (private ATM). xmem is still maintained and will continue to improve.  

## Run

```sh
./setup.sh
# The first run asks for your game folder and writes run.conf (or write GAME=/path/to/your/dump in it)
./run.sh shaders
./run.sh play
```

`setup.sh` fetches and builds Mesa, vkd3d-proton, a wineserver for your Wine,
the Windows SDK and VIctory itself. It names any tool it misses.
Saves, caches and logs stay in `local/`.

The first `play` prepares every pipeline from your dump before the game opens:
several minutes and about 6 GiB of cache. If you interrupt it, run `play` again
and it resumes. With `VICTORY_WARM=0` the game opens at once
instead and each pipeline is made the first time it is drawn: missing
geometry and stutter at first, less each run as the cache fills.

Settings go after the mode, or in `run.conf`:

| Setting | Effect |
|---------|--------|
| `CONSOLE=series-s` | Series S profile |
| `VICTORY_OUTPUT=2560x1440` | Output size: 1280x720, 1664x936, 1920x1080, 2560x1440 or 3840x2160. 2560x1440 by default; with FSR 4, 3840x2160 unless set |
| `VICTORY_FULLSCREEN=1` | Borderless full screen |
| `VICTORY_FULLSCREEN_RES=2560x1440` | Its size, if not the screen's |
| `VICTORY_PILLARBOX=1` | With `VICTORY_FULLSCREEN=1`, black bars on a screen that is not 16:9 (ultrawide); uses a little more VRAM |
| `VICTORY_BVH_BUILDER=0` | No ray tracing |
| `VICTORY_BVH_HARDWARE=0` | Ray tracing without the card's own node test |
| `VICTORY_AMBIENT_ALPHA=1` | Dust and particles indoors: their light volume is held to this multiple of the light around, so the walls' sky light does not turn them into white specks and haze (0: the title's own) |
| `VICTORY_PAGES=0` | Title memory stays where it starts, RAM or card |
| `VICTORY_PAGE_PASS_MS`, `VICTORY_PAGE_MOVE_MB` | Paging interval and pass budget, default 400 ms and 32 MiB |
| `VICTORY_PAGE_ADAPTIVE=1` | Adjust the discretionary page budget using migration time and render-thread present intervals |
| `VICTORY_PAGE_SAMPLE=1`, `VICTORY_LOOP_PROBE=<shader hash prefix>` | Sample pages visited by a selected BVH traversal shader in a diagnostics build |
| `VICTORY_POOL_MOVE=1` | Drain occupied texture blocks under VRAM pressure |
| `VICTORY_CARD_PULL=0` | The CPU reads title memory on the card itself; `1`: always by the card's copies. Unset, copies only where the CPU reads it under 1000 MB/s (the log's `unified memory: the CPU reads` line says how fast) |
| `VICTORY_PAGES_SEEN=1` | Also move to the card title pages it was only shown, never read hot (off by default: on, they took the room of the textures; the card stood at its texture line about five times as often with ray tracing) |
| `VICTORY_COLD_FOR_TEXTURES=0` | While new textures find no room on the card, title pages on it that the card has not read lately move to RAM to make it (the coldest first, up to half of each paging pass), and title memory takes no more of the card meanwhile (on by default; `0`: as before, title memory keeps up to its 4 GB on a 16 GB card) |
| `VICTORY_TARGETS_LATER=0` | The texture queue keeps room free for render targets while the world loads (3 GB less those made); once they settled, a later growth of theirs keeps 256 MB free for 20 s instead of that whole reserve again (on by default; `0`: the whole reserve again, as before, which closed the queue for 20 to 30 s after every 64 MB the targets grew) |
| `VICTORY_TARGETS_SCALED=0` | Once the world's render targets are made (1 GiB or more), the room the texture queue keeps for them counts on a third more than the most they came to, not on 3 GB whatever the resolution (on by default; `0`: 3 GB, as before; at 1080p that kept 1.2 to 1.5 GB from the textures at the world's start) |
| `KEEP_FREE=4096` | MiB of RAM left to the rest of the system (default 8192); the game gets what is available less this, and stutters under 12 GiB |
| `VICTORY_FSR_4K=performance` | FSR 4 (quality, balanced or performance) to `VICTORY_OUTPUT`, 4K unless set, after `./setup.sh fsr4` |
| `VICTORY_FIDELITYFX_FRAMEGEN=1` | AMD frame generation (FSR 3.1) on top of `VICTORY_FSR_4K`. An interface the title presents on a plane of its own stays sharp; otherwise it is interpolated with the scene |
| `VICTORY_UI_PLANE=3840x2160` | Separate 4K HUD plane, including with host FSR |
| `VICTORY_FSR_HOST=1` | FSR 4 for the title's own upscaling at its own sizes, any profile (Series S: 720p to 1080p), after `./setup.sh fsr4` |
| `VICTORY_PRESENT_TIMING=1` | Log time spent in Present, successful render presents, SDK-generated frames and DXGI display timestamps where available |
| `VICTORY_LOD_SCALE=0.35` | How far detailed models reach: 1.0 (the title's) is 1,000 m, 0.1 is 145 m. 0.05 to 1.0; fewer draws, more pop-in |
| `VICTORY_SMALL_CULL=2.5` | Small objects go sooner the higher it is (the title's 1.0; 0.25 to 16) |
| `VICTORY_VEHICLE_LOD_BIAS=0.5` | Simpler distant vehicles the higher it is (the title's 0.0; -2 to 4) |
| `VICTORY_SKIP_BINK=1` | Skip the title's movies that play once (logos, intro); `all` skips the looping menu backgrounds too (they stay dark). Off by default |
| `VICTORY_SKIP_INTRO=1` | Skip only the intro movie, straight to the menu (the other movies play) |
| `VICTORY_WARM=0` | Open the game without preparing pipelines first; they are made at first use |
| `VICTORY_PLACED_COPIED=0` | Share GPU-written mips with compatible placed views, including views made after a copy. On by default in Valhalla-xmem (make-up, stubble, tattoos and clothing prints of the decoration bake); `0` turns it off |
| `VICTORY_KEEP_GPU_WRITTEN=1` | Preserve individual GPU-written mips through deferred title uploads. Enabled by `VICTORY_PLACED_COPIED=1` unless explicitly set to `0` |
| `VICTORY_KEEP_SHOWN=1` | What a texture slot shows while its new texture is made and uploaded: `2` (default) the old texture if it has the same dimension, `1` only one of the same kind elsewhere or in another size (else the gray stand-in), `0` none; `checked` is `1`, but a texture of the same description elsewhere is kept only if both memories begin and end with the same 4 KiB (from Darner) |
| `VICTORY_STALE_TEXTURES=old` | When a texture view the title writes makes older views stale (their slots read as nothing until uploaded again): `start` (default, from Darner) where it starts in the older one's first 4 KiB, or in all of it if that is shorter, and never for views at address 0; `old` the rule before (every view within 4 KiB: neighbouring colour tables of 256 bytes made each other stale, distant walls went black); `overlap` wherever they overlap; `0` never |
| `VICTORY_BAKE_SETTLE=0` | Before a draw of the title's decoration bake (make-up, stubble, tattoos, prints) reads its textures, wait for GPU work in flight (on by default, from Darner; without it skin could show colour noise) |
| `VICTORY_GONE_NEUTRAL=0` | A texture slot whose memory the title streamed out for longer than `VICTORY_TEXTURE_AWAY_MS` (3000) shows the gray stand-in instead of reading black, and is uploaded first when the memory comes back (on by default, from Darner) |
| `VICTORY_NEUTRAL_ALL_KINDS=0` | 1D, 3D and cube textures that are not there yet show a gray stand-in of their kind instead of reading black, as 2D textures do (on by default, from Darner) |
| `VICTORY_TEXTURE_HOT=0` | A texture the title changed without a write the guard saw (videos, loading animation) is checked at every frame for 64 frames, not only at the next audit (on by default, from Darner) |
| `VICTORY_TEXTURE_AUDIT_FRAMES=120` | Every how many frames a texture nothing told a write of is hashed anyway, to catch changes the guards miss (64 by default, as Darner; 120 before; 2 to 1024) |
| `VICTORY_READ_LOCK=0` | A texture refresh reads title memory under a lock that keeps the title from moving pages meanwhile (on by default, from Darner; without it a refresh could read a texture torn in the middle of a remap) |
| `VICTORY_BAKE_EXACT=0`, `VICTORY_EXACT_NO_WAIT=0` | The textures a decoration bake reads are read exactly as title memory holds them, past the usual check intervals (on by default, from Darner; against coloured dots on faces). `VICTORY_EXACT_NO_WAIT=0`: such a read always waits while the title moves pages, instead of reading through the kernel first |
| `VICTORY_TEXTURE_FIRST_UPLOAD_MB=0`, `VICTORY_FACE_HEADROOM_MB=<n>` | When the card is at its texture line, a slot that has no texture of its own yet (it draws black or gray, typically a face) may still get one, up to 128 MB past the line (0: off, as before; up to 512); with `VICTORY_FACE_HEADROOM_MB=<n>` (0 by default, Darner 256; up to 512) the ordinary queue stops that many MB under the line to leave that room (from Darner) |
| `VICTORY_SMALL_WHEN_FULL=0`, `VICTORY_SMALL_COPY_KB=<n>` | When the card is at its texture line, a new texture is made from its small levels (at most 256 KiB, `VICTORY_SMALL_COPY_KB`) instead of waiting with a gray or old texture in its slot, and grows to its full levels when there is room again (on by default, from Darner) |
| `VICTORY_KEEP_WHEN_FULL=0` | A slot goes on showing the texture it showed before (as `VICTORY_KEEP_SHOWN` allows) while its new texture is made, also when the card is full; `=0`: only while the card has room, as before (on by default, from Darner) |
| `VICTORY_UNORDERED_NOW_KB=<n>` | A small texture the host writes through unordered access alone (a page table) gets its host copy when its view is written into a view heap, not only when a list names it; at most this many KiB (1024 by default; 0: off, as before; from Darner) |
| `VICTORY_PANEL=full` | Performance panel: `full` (everything), `compact` (graph and a summary line), `fps` (just the frame rate) or `off`. `F3` hides it, `Shift+F3` steps through the modes; the in-game menu changes it at once |
| `VICTORY_LOG=warn` | How much VIctory logs: `info` (default), `warn`, `error` or `off`; quieter runs format and write less text. Also takes a filter such as `victory_gpu=warn,info`. `VERBOSE=1` turns the Wine, vkd3d-proton and DXVK lines back on |
| `VICTORY_MENU=0` | In-game settings menu on `F1` (on by default; `0` turns it off): Up/Down select, Left/Right change, Del clear. It edits the settings in this table, saves them at once to `local/menu.conf` (read after `run.conf`), and they apply at the next start (the menu's "Save and restart game" row restarts for you, "Quit game" closes it). Every setting, with its description and default, is listed in `run.conf.default`: add a switch there and it appears in the menu |
| `MUTE=1` | No sound |
| `LSFGVK_PROFILE=<profile>` | [lsfg-vk](https://lsfg-vk.dev) 2.x frame generation with that profile of its `conf.toml` (`LSFG_PROCESS=<entry>` for lsfg-vk 1.0). Off by default |

The residency log includes the duration of the last pass and the number of
pages demoted after a CPU access within two seconds of promotion. Use
`VICTORY_RT_STAMPS=1` in a diagnostics build to compare GPU dispatch timings
between runs. The BVH page samples locate shader accesses and report residency
at readback time. Compare runs with fixed paging settings to measure benefit.

Present timing reports successful render-thread calls and the SDK's generated
count for the current generator. DXGI timestamps are optional and one sample
can cover several display presents. Compare at the same save, output size and
refresh rate. At 60 Hz with one generated frame per rendered frame, the target
render interval is about 33.3 ms.

With `VICTORY_NATIVE_GRAPHICS=1`, native 0x1c8 pipelines cache variants by
bound target formats, depth, sample count and topology. The NGG translator
accepts fixed, directly drawn procedural triangles with a three-vertex,
one-primitive allocation and literal connectivity (0, 1, 2).

To compare raw SRV load reuse across branches, use `VICTORY_SHADER_OPT=63`
for the default passes and `VICTORY_SHADER_OPT=191` to add the experimental
pass. The shader cache keys include this setting. Compare the same capture
with warm pipelines and check both the resulting image and GPU frame time.

### Compare an Xbox frame with a Victory recording

The diagnostics build can compare the images in a completed `VICTORY_RECORD`
capture with SDR PNGs from the console. Match the game build, scene, camera,
output dimensions, SDR color space and frame order before comparing. For one
present, pass one opaque 8-bit RGB PNG. For a sequence captured with
`VICTORY_RECORD_FRAMES=N`, pass a directory containing `frame-1.png` through
`frame-N.png`, one Xbox reference per recorded present.

```sh
victory replay compare-xbox capture-1 xbox-frames --out comparison
```

Open `comparison/index.html` to see the Xbox reference, recorded Victory
image and difference mask for each present. By default any RGB difference
counts. `--threshold 3` highlights a pixel when any channel differs by more
than three 8-bit values. The report directory must be new.

The replay traces up to six regional peak differences per frame. Click an
image for coordinates, or select exact output pixels on a new run with
`--pixel 640,360 --pixel 900,500`. The table shows the last observed change
at each probe. The command log records list and command indices, pipeline
names where available, and raw texel values before and after each change.
These probes observe the presented texture. A final copy can lead back to an
intermediate texture through the ordinary `replay --pixel` tool. Writes of
identical values have no observable change. Each traced present reports
whether its replay reproduced the recorded RGB image. Image comparison also
works when GPU replay is unavailable. The comparison uses the capture and
reference PNGs independently of a game installation.

## Controls
Input: a gamepad connected or the keyboard as a pad while the window has focus:

| Keys | Pad |
|---|---|
| W A S D / I J K L | left / right stick |
| arrows | D-pad |
| Enter, Backspace, X, Y | A, B, X, Y |
| Q / E, Z / C | shoulders, triggers |
| F / H | stick clicks |
| Esc, Tab | Menu, View |

With `VICTORY_KBM_PC=1` (off by default), the keyboard and mouse use a PC-style layout:

| Input | Pad |
|---|---|
| `W A S D` | left stick |
| `I J K L` | right stick fallback (mouse look when locked) |
| mouse | right stick; `F2` or the backtick/tilde key locks/unlocks; `Esc`/`P` unlocks |
| left mouse / right mouse | RT / LT |
| `Left Shift` / `Right Shift`, `Enter` | A (sprint, confirm) |
| `Space`, `X` | X (jump, climb, vault) |
| `R`, `Backspace` | B (reload/melee, back/cancel) |
| `F` | Y (enter/exit vehicle) |
| `Tab` | LB (weapon wheel) |
| `Q` | RB (cover/handbrake) |
| `Left Ctrl` / `Right Ctrl` | L3 (crouch/stealth/horn) |
| `C`, `Caps Lock`, `H`, middle mouse | R3 (look behind/special) |
| `E`, `Right arrow` | D-pad Right (interact/talk) |
| `Up arrow`, `M` | D-pad Up (phone/menu) |
| `Down arrow`, `Z` | D-pad Down (character wheel/minimap) |
| `Left arrow`, `G` | D-pad Left (throw/context left) |
| `Esc` | Menu (also unlocks mouse look) |
| `P` | Pause/Map (also unlocks mouse look) |
| `V` | View |

`VICTORY_MOUSE_SENS` scales mouse look; `VICTORY_MOUSE_INVERT_Y=1` inverts Y.

## Patches

`patches/` holds what changes in Mesa, vkd3d-proton and Wine
(`<name>.<submodule>.patch`: in a submodule of it). Edit under
`deps/<name>`, rebuild with `./setup.sh <name>`, save with
`tools/patch.sh <name>`.

## Credits

[VIctory](https://github.com/Marvisak/VIctory) by Marvisak and contributors,
through [avatarmanz](https://github.com/avatarmanz/VIctory-7900XTX),
[fxceless](https://github.com/fxceless/victory-fork),
[DexNom](https://github.com/DexNom/VIctory),
[Belobug](https://github.com/Belobug/VIctory-Belobug-AMD),
[FQY55kai](https://github.com/FQY55kai/ZJOU-VICTORY),
[myokex](https://github.com/myokex/victory-amd),
[triippywhale](https://github.com/triippywhale/VIctory-7900XTX),
[trustno1-coder](https://github.com/trustno1-coder/VIctory-NVIDIA),
[PastiiJay](https://github.com/PastiiJay/klbf-lab), Geckomacabre,
cxy0072019-sketch and [gassy](https://codeberg.org/erry/coasting/src/branch/sex) for being a larper

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
