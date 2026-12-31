<!-- Modified for the Lightcorf fork (2026); original licence retained. See docs/fork-license-audit.md. -->
# Lightcraft BW Core Image (experimental macOS branch)

Last updated: 2026-12-05. Task: SYNC.8 / INSTALL.5. Branch: `lightcorf`.

This branch defaults to Apple's CIRAWFilter (macOS 12+) and offers LightCraft Native (Rust) in
Settings → Performance → RAW processing.
Windows, Linux and WASM retain the independent Rust decoder. This is a deliberate system-framework
exception to the project's pure-Rust implementation policy; the bindings and worker are Rust source.
The selected processor is fixed for the entire process. Neither processor silently falls back to the other. Camera support and rendering depend on the installed
Apple RAW decoder and OS build; old and new backends are not expected to produce identical images.

## Choosing the processor

In **Settings → Performance → RAW processing**, choose **Apple Core Image** or
**LightCraft Native (Rust)**, then quit and reopen the app. The active processor is shown separately;
selecting the active choice again cancels a pending change. The choice applies to all RAW photos,
including existing library entries and virtual copies. Colour, detail and framing can differ.

The atomic machine preference is `<config>/raw-processing.json` (`{"backend":"coreimage"}` or
`{"backend":"native"}`). Desktop, CLI and headless MCP read it once per process; an already-running
control/MCP connection continues using that process's active choice. No setting means Core Image on
macOS and native elsewhere. Invalid/unreadable settings are preserved and RAW processing pauses with
an actionable error until a valid choice is saved and the process restarted. Memory-only desktop
sessions cannot save the preference. Non-macOS hosts do not offer Apple processing.

`app.rawProcessing {}` reports `active`, `selected`, `restartRequired`, `persistent`, `available`,
`capabilities` and `error`; `{"backend":"native"}` saves the next-launch choice. Saving failure leaves
the previous choice intact. App identity, bundle identifier, configuration and library defaults do not
change when selecting Native. The helper is unused in Native mode. Native mode restores the existing
sensor features subject to their usual camera/model availability; Core Image restrictions below apply
only while Apple processing is active.

Library opening rechecks mismatched provenance in the background. Rendering/export requires current
source metadata; synchronous hosts refresh it before rendering. Refresh changes source facts, not
saved edits/history, masks/crops, or Reset baselines, and never reapplies import presets or enables lens
correction automatically. Original files are not changed. An offline original remains stale until
reconnected and reloaded. Cache identities include the active backend and source provenance, and a
smart preview from the other backend is rejected. Older native cache names are invalidated; reconnect
originals to regenerate proxies before taking them offline.

Catalog format **16** includes the journal operation first added in fork format 10 (and carried through formats 13 and 15) to preserve an older photo's implicit import/Reset look
before replacing decoder facts. Older libraries upgrade on opening; older app builds refuse the upgraded
library. Keep a library backup when testing alongside an earlier build.

New RAW imports in this macOS app default to sharpening **15** with either processor. Presets and
sidecars can override it; switching does not change existing sharpening or Reset values.
Remove Hot Pixels is available in Native mode. New Core Image imports leave it off; the control is
disabled in Apple mode, and commands reject changes to this sensor-only option and imported DCP
profiles. Existing Native choices remain stored across processor changes.

Regression coverage includes atomic preference writes and errors, immutable runtime selection,
Core Image → Native → Core Image in separate processes, seven supplied files, preserved edits/history
and Reset baselines, virtual copies, offline sources and cache isolation. Native UI acceptance evidence
is kept in `target/raw-processor-setting/`. Native control-channel acceptance passed all three
launches, selector clicks/cancellation, preserved history/virtual copies/Reset, and all seven camera
JPEG exports. The Core Image PNG before/after switching is byte-identical; sample hashes match.
Settings screenshots were inspected in both active modes, with Metal and no headless fallback.

## Isolation and interfaces

`raw-backend` (L1) implements a safe protocol and supervised client; `raw-coreimage` (L1) contains the
native FFI, and only `apps/raw-worker` links it. Engine, desktop and CLI communicate with the worker
through pipes. A persistent worker reuses one float CIContext, processes one request at a time, and
never passes native objects to the parent. The protocol carries bounded JSON headers and little-endian
RGB32f payloads: maximum input 1 GiB, maximum output 128 megapixels, dimensions at most 65536 each.
Allocations and multiplication are checked; nonfinite pixels and inconsistent replies are rejected.
The client API's cancellation token or a 120-second request deadline kills the worker. Existing
file-loader callers use the deadline; cancelling a UI task during its file load can wait for that
decode to finish before the task acknowledges cancellation. A later request starts a new worker;
the failed input is never retried automatically. A missing helper or graphics-session access produces
an actionable error, not a Rust fallback. `LIGHTCRAFT_RAW_WORKER` can locate the matching helper in a
developer build. Normally it lives beside the executable, including inside `Contents/MacOS`.

Recipe `coreimage-linear-rec2020-v1`: full-resolution Apple development at as-shot WB, exposure,
baseline exposure, shadow bias and boost zero; draft, optional noise reduction/detail/sharpening,
local tone, gamut mapping, lens correction and optional highlight recovery disabled. Extended dynamic
range amount is 1; output is extended linear Rec.2020 with finite negative values and values above 1
preserved. Core Image applies orientation once; a top-down bitmap enters LightCraft without a second
EXIF transform. Smaller sources use the same full decode followed by LightCraft box resampling.

Apple supplies camera colour and demosaic. LightCraft keeps its WB adjustment, tone, RGB detail,
Tri-X 400/800/1600, Amount, grain and export pipeline. The as-shot neutral xy is converted into
LightCraft's Kelvin/tint scale. The old camera fit, matrices, profile tone and sensor highlight
reconstruction are bypassed. Embedded sensor lens opcodes/mattes are not transferred across Apple's
crop geometry in this first version; ordinary manual geometry/optics and RGB masks remain available.

New RAW imports in the macOS BW app start at sharpening **15** (previously 40), recorded as their import
look so Reset returns to 15 and the photo starts unedited. Import presets and sidecars can override
it. Existing photos retain their saved settings and original reset defaults; rendered files and the
other platforms' defaults are unchanged. Tri-X presets preserve this sharpening amount. This lowers
the initial strength. Upstream process V3 now connects Radius and Detail to pixel-scale sharpening;
V1/V2 retain their earlier rendering, and higher amounts can still produce halos.

`Photo.raw_backend`, `ProbeInfo.raw_backend` and `SourceInfo.raw_backend` carry provenance; catalog
fields are optional for old records. `photo.inspect` includes backend capabilities. RAW cache keys
include recipe, decoder and OS build. On an OS/recipe change RAW records are re-probed, including
previously supported records; settings/history are kept. Reopening an old library in this branch can
change its RAW appearance: use the isolated library, not the existing BW library.

## Upstream 0.22.0 integration

SYNC.8 integrates upstream main `cf15fb888` (2026-12-05), 456 commits after the 0.21.1 pin.
Core Image/Native restart selection, metadata refresh, saved edits and import looks, isolated
caches, the exact-reference compressed ORF decoder, Tri-X and advanced CPU/GPU analog grain
remain in place. The combined render cache version is 92 and smart-preview encoding is 5 (combining
upstream's Apple ProRAW profile curve v4 with fork RAW backend provenance). Catalog format 16
combines upstream per-photo denoiser selection (v15) with the fork's `Op::SetImportLook`
(previous fork formats 10, 13 and 15).

The signed ARM64 HEIF/fonts build from `aa0a2dda7` is installed as Lightcorf 0.22.0, replacing
0.21.1. Installed seven-sample ORF/iPhone acceptance passed all three processor launches with 24
exports, byte-identical Core Image round trips, preserved edits/history/virtual copies/Reset 15
and Metal active without fallback. The 0.21.1 rollback bundle and fresh library/settings backups
remain available; see [local deployment](local-deployment.md).

## Upstream 0.21.1 integration

SYNC.7 integrates upstream main `2755f24de` (2026-11-26), 1,389 commits after the 0.18.0 pin.
Core Image/Native restart selection, metadata refresh, saved edits and import looks, isolated
caches, the exact-reference compressed ORF decoder (retained in `crates/raw/src/vendor/orf.rs` and
`orfc.rs` alongside upstream's migration of other formats to `craft-raw`), Tri-X and advanced
CPU/GPU analog grain (alongside upstream's V7 crystal grain) remain in place. The combined render
cache version is 88. Catalog format 15 combines upstream Lens Blur (v13) and Assisted Culling burst
rank (v14) with the fork's `Op::SetImportLook` (previous fork formats 10 and 13).

The signed ARM64 HEIF/fonts build from `f990571ae` is installed as Lightcorf 0.21.1, replacing
0.18.0. Installed seven-sample ORF/iPhone acceptance passed all three processor launches with 24
exports, byte-identical Core Image round trips, preserved edits/history/versions/virtual
copies/Reset 15 and Metal active without fallback. The 0.18.0 rollback bundle and fresh
library/settings backups remain available; see [local deployment](local-deployment.md).

## Upstream 0.18.0 integration

SYNC.6 integrates upstream main `a941d706` (2026-11-06), 296 commits after the 0.17.0 source pin.
Core Image/Native restart selection, metadata refresh, saved edits and import looks, isolated
caches, the exact-reference ORF decoder, Tri-X and advanced grain remain in place. The combined
render cache version is 77. Catalog format 13 combines upstream masks/lens-source/shared-grid
storage (formats 10–12) with the fork's import-look operation (previous fork format 10).
A synthetic format-10 upgrade test covers the old mask coordinates and processor-switch Reset
baseline. Import looks participate in upstream's shared-grid snapshot storage.

Upstream process V3 introduces working sharpening Radius/Detail; V4–V6 add calibrated tone
operators, raw highlight roll-off and joint colour noise reduction. Earlier process versions retain
their rendering; 8-bit output dithering starts at V3 and the V1/V2 CPU golden hashes remain unchanged.
Core Image still returns developed RGB rather than sensor mosaics, so sensor-DNG conversion,
sensor AI Denoise, hot-pixel removal and imported DCP processing remain unavailable. Fresh macOS
RAW imports still sharpen at 15.
Upstream's alternate ORF research is retained as documentation; the shipped decoder and its 23 exact
sensor references remain the fork implementation described in [ORF](orf.md).

The signed ARM64 HEIF/fonts build from `5853f257` is installed as Lightcorf 0.18.0,
replacing 0.17.0. Staged and installed seven-sample ORF/iPhone acceptance passed all three
processor launches; all 24 installed exports match staged output, with byte-identical Core Image
round trips, preserved edits/history/versions/virtual copies/Reset15 and unchanged personal data.
Metal is active without fallback. The old app and fresh library/settings backups remain available;
see [local deployment](local-deployment.md).

## Upstream 0.17.0 integration

SYNC.5 integrates upstream main `5a09d075` (2026-11-01), 693 commits after the 0.15.0 baseline.
Core Image/Native selection, ORF/ORI decoding, Tri-X, advanced grain and fresh-import sharpening 15
are retained. Upstream's reusable import probes, larger import-review previews, output-size guards,
export source oversampling and smart-album loop validation coexist with backend provenance and
stored import looks. Export checks size before refreshing RAW metadata. Both grain modes skip
invalid geometry; the legacy grain hash wraps neighboring cells safely even at extreme finite
coordinates (synthetic overflow regression). Render cache version 73 invalidates output from either parent; smart-preview
encoding remains 4 and catalog format remains 10. The fork still has no binary update feed.

Build inputs remain Rust 1.95, the pinned lockfile, HEIF and craft-fonts `b076417b`.
The local build and scratch-library acceptance record is in [local deployment](local-deployment.md).

The 0.17.0 ARM64 bundle from `4c9ba7bc` passes strict app/helper signatures and native acceptance
on five supplied Olympus/OM ORFs, a pinned iPhone XS RAW DNG and iPhone 12 Pro ProRAW.
Both processors develop and export all seven without preview-only fallback. Edits, history,
versions, virtual copies, Tri-X and Reset 15 survive the processor round trip; all seven Core Image
JPEGs and the primary PNG are byte-identical on return. Metal is active without fallback and
screenshots were inspected. This checks these files, not every iPhone or equal processor appearance.
INSTALL.2 replaced the installed 0.15.0 app with this verified 0.17.0 build on 2026-11-02.
Installed ORF/iPhone acceptance passed and all 24 exports match staged acceptance byte-for-byte;
personal data remains unchanged. The previous app and fresh library/settings backups are retained.
Bundle/archive paths, SHA-256, rollback and timing samples are in the deployment record.

## Previous 0.15.0 integration

SYNC.4 integrates upstream main `445dd310` (2026-10-30). The RAW hooks, sensor capability
guards, preview provenance and import defaults now live in upstream's smaller engine modules.
The Settings selector and grain controls use egui 0.37. Render cache version 72 invalidates
thumbnails from both parents; smart-preview encoding remains 4 and catalog format remains 10.
The source-only fork cannot install official LightCraft releases through the new upstream updater.
Builds require Rust 1.95 and use craft-fonts `b076417b`.

The merge-preview UI regression runs its generated DNGs in an isolated Native-processor
process on macOS, including the zoom and pan assertions. Core Image's rejection of generated
linear DNGs remains a documented limitation; validation still prevents saving an unreadable result.

The 0.15.0 ARM64 release at `6f303fad` passed all eight CI gates and staged native acceptance
with all seven supplied samples. Core Image → Native → Core Image preserved saved edits,
history, versions, virtual copies and Reset 15; JPEG/PNG exports passed, and the Core Image
PNG round trip is byte-identical. Metal stayed active without fallback and screenshots were
inspected. INSTALL.1 replaced the installed 0.11.0 app with this verified 0.15.0 build on
2026-10-31. Installed native acceptance passed, all 24 exports matched the staged results,
and all 2,798 personal-data/sample/plan file hashes were unchanged. The previous app and fresh
library/settings backups are retained. See [the deployment record](local-deployment.md#install1--current-lightcorf-installation-2026-10-31)
for rollback, verification and acceptance timing; original E-M10 qualification remains pending.

### Previous 0.11.0 integration

This branch integrates upstream main `31ee2643` with the existing Core Image recipe, ORF decoder,
Tri-X/advanced grain controls and import sharpening 15. Upstream background reload keeps backend
provenance and stored edits through the shared reload operations. Its reduced-DNG thumbnail loader
uses full Apple RAW decoding on macOS, then resizes; it does not flag those pixels as an embedded
reduced source. Smart-preview encoding version 4 stores backend provenance alongside upstream's
new decoder-facts tail and reads older facts without that optional field. Render cache version 70
invalidates thumbnails from either parent. Auto Sync carries disabling Advanced grain, camera local
tone and HDR without overwriting unrelated per-photo settings.

All eight CI gates passed on 2026-10-22, including the seven supplied-file Apple tests,
23-reference Rust ORF check, CPU/GPU grain checks, Auto Sync and import/reset regressions.
There are 22 explicit optional-data skips; original E-M10 remains pending. Native app acceptance
also passed all seven imports/exports, Tri-X/grain/Amount, reload, exact reopening and sharpening
15/Reset persistence; screenshots were inspected. Evidence: `target/upstream-sync-20261022/`.

## Capabilities

- Import, previews, exports, CLI/MCP and RAW HDR/panorama inputs use Apple RGB. Merge clipping uses a conservative observed RGB ceiling because sensor saturation is unavailable; values above 1 are not automatically treated as clipped.
- Unsupported RAWs can display labelled embedded previews; this is not RAW qualification.
- AI RAW denoise, sensor-DNG conversion/export and camera calibration cannot operate on mosaics here
  and are disabled with explanations. Original copying and rendered image exports remain available.
- Rendered/merged DNGs are decoded by Apple before saving; an unsupported result fails before the file
  is written. On the tested OS, Apple returns a zero-sized output for LightCraft linear DNGs: final
  HDR/panorama merges and rendered DNG export therefore fail with an explanation. JPEG/PNG/TIFF
  exports work. No Rust fallback is used to hide this incompatibility.
- No automatic Apple decoder-resource downloads. macOS updates can change the result even when a
  decoder's public version string stays the same; its OS build remains part of cache identity.
  If decoder resources change without an OS build change, use Reload from Disk to refresh provenance.

## Local acceptance corpus

Personal `_orfs/` samples are ignored, read-only test inputs, never committed or redistributed.
Checksums and output evidence live under `target/coreimage-raw/`.

| Camera | Files | Apple-oriented dimensions |
|---|---|---|
| Original E-M1 | `B6010001.ORF`, `P6130523.ORF` | 4608×3456; 3456×4608 |
| OM-1 | `_7190788.ORF`, `_C031132.ORF`, `_C031132.ORI` | 3888×5184; 8160×6120; 5184×3888 |
| E-M1X | `_X220064.ORF` | 3888×5184 |
| Panasonic DC-GX9 | `_1014216.RW2` | 5184×3888 |
| Original E-M10 | Fixture missing | Pending; no verified-support claim |

All seven provided files completed full float decoding on macOS 27.0.1 build 26A434, Apple decoder 8.
Native debug-app acceptance passed all seven imports and Tri-X JPEG exports, plus OM-1 preset
hover/apply, grain controls, Amount 0/49/50/100/200, undo/redo, PNG export and exact catalog reopen.
Fit and 100% native screenshots were inspected; Metal was active without fallback. Release acceptance
and the full quality-gate result are recorded in the local deployment document. E-PL7 is not an
acceptance target. The unchanged Rust sensor regression suite remains useful for the other platforms.

## Build, tests and delivery

Build the app/CLI **and** helper, with release fonts and optional HEIF as usual:

```sh
cargo build --release -p lightcraft -p lightcraft-cli -p lightcraft-raw-worker \
  --features lightcraft/heif,lightcraft-cli/heif
cargo test -p lightcraft-engine --test coreimage
cargo xtask ci
```

The existing engine unit fixtures intentionally exercise the Rust reference implementation on every
host. The macOS integration tests link the production engine in isolated configurations (explicit Apple policy), exercise
the personal samples when present, and verify full/preview equivalence, orientation/dimensions,
provenance, HDR range and sensor capability rejection. Worker protocol tests cover malformed/truncated
packets, missing/crashed/hung helpers, restart, cancellation, allocation limits and float preservation.
All eight `cargo xtask ci` gates passed on 2026-10-21 (fmt, clippy, HEIF, tests, parity, layers,
assets and WASM). There were 22 explicit optional-data skips, including the missing original E-M10;
none of the seven supplied-file or GPU acceptance checks skipped.
Native graphics tests need a normal macOS graphics session; the build sandbox may deny CIContext creation.

The bundle is now `Lightcorf.app`, identifier `com.diffico.lightcraft.bw.coreimage`.
Defaults are `~/Pictures/LightCraft BW Core Image Library` and
`~/Library/Application Support/LightCraft BW Core Image`. Explicit command-line/environment overrides
still work. The current installation is `~/Applications/Lightcorf.app`; the configuration and library
paths remain stable across the rename. See [local deployment](local-deployment.md) for version and staging details.

API references: Apple documents [baseline exposure zero as linear response](https://developer.apple.com/documentation/coreimage/cirawfilter/baselineexposure) and [EDR amount 1 as its default EDR](https://developer.apple.com/documentation/coreimage/cirawfilter/extendeddynamicrangeamount).

## Local release measurements

M1 Max, macOS 27.0.1 build 26A434, release builds: old BW source `ec987997` versus Core Image
`0139d009`. Three separate CLI runs per case, 1600-pixel Tri-X JPEG; medians include startup,
import/probe, development and encoding. Filesystem cache is mixed cold/warm. These compare complete
commands, not demosaic algorithms or image quality.

| Sample | Rust BW seconds | Core Image seconds | Core Image peak summed process RSS |
|---|---:|---:|---:|
| Original E-M1 `B6010001.ORF` | 0.39 | 1.13 | 1100 MiB |
| OM-1 `_7190788.ORF` | 0.53 | 1.34 | 1373 MiB |
| OM-1 high-res `_C031132.ORF` | 0.60 | 1.94 | 2609 MiB |

This version always develops the complete RAW before resizing, unlike Rust's small-preview path.
The measured fresh exports are 2.6–3.2× slower, with higher memory use. RSS sums parent and worker
and can count shared memory twice; it is not a measurement of unique physical memory. Ten repeated
20 MP OM-1 decodes in one worker took about 0.59 seconds each after startup; post-request worker RSS
was 770.5–770.9 MiB across the run. This short run does not establish absence of long-term leaks.

Cached UI edits were much faster: staged exposure edit 14.2 ms, installed exposure edit 44.5 ms,
then installed settled render 14.8 ms / UI update 0.41 ms. No GPU fallback occurred. A full 50 MP,
16-bit Tri-X TIFF export took 6.9 seconds. These results do not meet the ≤1-second full-export target;
preview decode/memory optimization remains follow-up work. Exact results and scripts are local in
`target/coreimage-raw/bench/`, `worker-memory.json` and `full-export/results.json`.

The verified installation, independent defaults and preserved BW files are recorded in
[local deployment](local-deployment.md#lightcraft-bw-core-image-separate-experimental-installation).

## Revision history

| Date | Task | Change |
|---|---|---|
| 2026-12-31 | SYNC.9 / INSTALL.6 | Upstream v0.24.0 (`f75ce2127`); retain fork ORF/Core Image/grain/Tri-X/sharpening 15; catalog format 31, cache 103; install signed ARM64 0.24.0 over 0.22.0 and verify strict signatures, Core Image worker, and Metal |
| 2026-12-05 | SYNC.8 / INSTALL.5 | Upstream 0.22.0 (`cf15fb888`); retain fork ORF/Core Image/grain/Tri-X/sharpening 15; catalog format 16, cache 92, smart preview v5; install signed ARM64 0.22.0 over 0.21.1 and pass installed 7-sample restart acceptance |
| 2026-11-26 | SYNC.7 / INSTALL.4 | Upstream 0.21.1 (`2755f24de`); retain fork ORF/Core Image/grain/Tri-X/sharpening 15; catalog format 15, cache 88; install signed ARM64 0.21.1 over 0.18.0 and pass installed 7-sample restart acceptance |
| 2026-11-06 | INSTALL.3 | Install verified 0.18.0 over 0.17.0; ORF/iPhone restart acceptance, byte-identical staged/installed exports, data and rollback verification |
| 2026-11-06 | SYNC.6 | Upstream 0.18.0; retain RAW policies and fork ORF/grain/preset; catalog format 13 combines upstream storage and prior fork format 10 |
| 2026-11-02 | INSTALL.2 | Install verified 0.17.0 over 0.15.0; installed ORF/iPhone processor-restart acceptance, matching staged exports and preserved data/rollback copies |
| 2026-11-02 | SYNC.5 | Upstream 0.17.0 with processor provenance, import looks, ORF and grain retained; cache version 73; signed ARM64 build and ORF/iPhone native restart acceptance |
| 2026-10-31 | INSTALL.1 | Install verified 0.15.0 over 0.11.0; installed processor-restart acceptance, stage/export equality, preserved data and rollback copies |
| 2026-10-30 | SYNC.4 | Upstream 0.15.0/egui 0.37 integration, moved module hooks, cache version 72, fork-only update guidance and verified staged release |
| 2026-10-22 | CI.5 | Restart-only processor preference, metadata/cache isolation, preserved edits/reset defaults and native sharpening 15 |
| 2026-10-21 | CI.2 | Installed release acceptance, separate defaults, preserved BW and measured performance |
| 2026-10-21 | CI.1 | Strict isolated Apple RAW backend, local camera corpus and separate macOS identity |
