# VIctory on Linux and Steam Deck

VIctory and Julia's Launcher are Windows programs: the engine is built on Direct3D 12 and Windows APIs throughout,
so there is no native Linux build. The Linux package holds **the same programs as the Windows release** and a script,
`play.sh`, that runs them through **Proton or Wine**, with **vkd3d-proton** as the Direct3D 12.

You need your **own legally obtained copy** of the game. This package holds no game files and does not help to get
any (see [LEGAL.md](../LEGAL.md)).

> [!WARNING]
> Linux support is new. The script and the launcher's Linux changes were written and built on Windows; the
> settings the engine uses under Wine come from a Linux tester's measurements (RX 9070 XT, CachyOS,
> proton-cachyos 11 with vkd3d-proton 3.2). Tell us how it goes, with your logs.

## What you need

- **64-bit Linux** or a **Steam Deck** (SteamOS 3).
- **Proton 9 or newer** (Steam's own, GE-Proton or proton-cachyos), or **Wine 9 or newer** with
  [vkd3d-proton](https://github.com/HansKristian-Work/vkd3d-proton) in its prefix (`winetricks` puts it there).
  Proton is the easier way: it brings vkd3d-proton and DXVK. Install it from Steam (any Windows game's
  *Properties > Compatibility*, or the *Proton* entries in the library's tools), or put GE-Proton / proton-cachyos
  in `~/.steam/root/compatibilitytools.d`.
- **A recent Vulkan driver**: Mesa (RADV) for AMD and Intel, NVIDIA's proprietary driver for NVIDIA. Older drivers
  lack what vkd3d-proton needs.
- **The same graphics card and memory as on Windows**: a dedicated card with 6 GB or more, 16 GB of RAM or more
  (about 20 GB are used; swap helps).
- **`vm.max_map_count` of 1048576** (SteamOS, Fedora, Arch and CachyOS already have it). The engine maps the game's
  memory in many pieces, and the old default (65530) can stop it. `./play.sh --check` tells you, and how to raise it.

## Starting

```sh
unzip VIctory-Linux-*.zip -d ~/Games/victory     # any folder
cd ~/Games/victory
chmod +x play.sh
./play.sh --check        # the Proton/Wine found, Vulkan, the memory map limit
./play.sh                # Julia's Launcher (its window may not open yet: see below)
./play.sh --mode UltraLow --game /path/to/your/game   # the game without the launcher
```

`play.sh` picks a runner by itself: proton-cachyos first (what the Linux tests ran on), then GE-Proton, Proton
Experimental, the newest Proton, then the system's Wine. `--runner <folder or wine>` picks one yourself and
`--list-runners` shows what was found. With [umu-launcher](https://github.com/Open-Wine-Components/umu-launcher)
installed, Proton runs inside Steam's runtime through `umu-run` (`--no-umu` turns that off).

Everything lives in `~/.local/share/victory-linux` (`--prefix` or `VI_LINUX_HOME` for another folder): its own Wine
prefix, logs (`logs/`), vkd3d-proton's shader cache (`vkd3d-cache/`) and, without the launcher, the engine's cache
and data. Nothing is installed elsewhere.

### The launcher's window

Julia's Launcher is a .NET Framework (WinForms) program. Under Proton and Wine it runs on **Wine Mono**, which
Proton brings and most distributions package (`wine-mono`).

> [!IMPORTANT]
> In our only test so far (Wine 9.0 with Wine Mono 8.1, no graphics card) the launcher ran and made its settings
> (`--print-env`), but **its window never appeared**: the process stayed alive with an empty screen. Newer Proton
> versions bring a newer Wine Mono and may do better; nobody has tried yet. Until then:

1. **play without the launcher** (next section): `./play.sh --mode UltraLow --game /path/to/your/game`;
2. or try `./play.sh --dotnet` once: it installs Microsoft's .NET Framework 4.8 in the prefix with `winetricks`
   (slow), in place of Wine Mono; then start `./play.sh` again. Not tested by us either.

Under Wine the launcher shows a short Linux note, skips the Setup steps that only mean something on Windows (power
plan, virtual memory, graphics preference, driver profiles, Resizable BAR) and does not offer the engine switches
that broke under Wine. In the Setup page, **Your game folder** also looks in your Linux home (`~/Downloads`,
`~/Games`, ...); `./play.sh --game /path/to/your/game` tells it where.

### Without the launcher

```sh
./play.sh --list-modes
./play.sh --mode UltraLow --game /path/to/your/game     # the folder is remembered
./play.sh --mode Recommended --version 1
```

`--mode` starts the game straight away with a mode's settings: the ones the launcher makes in this prefix (your
choices and your hardware) once the launcher has run there, else the ones in `modes/` (made by the release's
build, for a 12 GB card). Any `VICTORY_*` variable already in your environment is kept over the mode's, e.g.
`VICTORY_FPS_MAX=30 ./play.sh --mode UltraLow`. The session log is in `~/.local/share/victory-linux/logs`.
The F8 cheats come with the launcher; `--mode` does not put them in place.

More options for `--mode` (see `./play.sh --help`):

- `--console series-x`: the Series X profile, the game's own higher outputs (4K with its 2/3 render scale), more
  video memory and RAM. The launcher and the default use Series S.
- `--gamescope "-w 3840 -h 2160 -W 2560 -H 1440 -f"`: inside [gamescope](https://github.com/ValveSoftware/gamescope),
  e.g. a 4K output on a 1440p screen.
- `--mangohud`: [MangoHud](https://github.com/flightlessmango/MangoHud)'s overlay, for frame times.

`play.sh` warns when less than about 12 GiB of RAM are free (the game swaps and stutters below that) and stops Wine's
server for its prefix when the game ends.

## Steam Deck

- **Desktop Mode**: as above, from Konsole. Start with **UltraLow**.
- **Game Mode**: in Desktop Mode, *Steam > Games > Add a Non-Steam Game to My Library*, browse to `play.sh` (file
  type: All Files), then in its *Properties*:
  - *Launch Options*: `--mode UltraLow --game /home/deck/path/to/your/game`;
  - *Compatibility*: **leave it off**: `play.sh` is a Linux script and picks Proton itself.
- The Deck's 16 GB are shared between the processor and the graphics: expect low FPS and long loading. Not tested
  on a Deck yet.

## What is different under Linux

The engine finds Wine by itself and sets these, whatever the launcher chose (`crates/victory-gpu/src/wine.rs`):

| Setting | Under Wine | Why |
|---|---|---|
| `VICTORY_THIN`, `VICTORY_UPLOAD_AHEAD`, `VICTORY_UNDER_WIDE` | 0 | they make many small memory calls, each a round trip to Wine's single-threaded server |
| `VICTORY_JOIN_PARTS` | 1 | the same |
| `VICTORY_PIPELINE_WAIT_MS` | 30 | a few pipelines never finish compiling on RADV, and a long wait was paid every frame |
| `VICTORY_PORT_CONSTANTS` | 0 | drew an all-black window under RADV/vkd3d-proton |
| `VICTORY_FAULT_UNLOCKED`, `VICTORY_SAFE_COPY` | 0 | crashed on memory faults Wine did not route in time |
| `VICTORY_CARD_STEPS` | 1 | 2 corrupted faces on RDNA 3/4 |

With `THIN=0 JOIN_PARTS=1 UPLOAD_AHEAD=0 PIPELINE_WAIT_MS=30`, a Linux tester's frames went from 328 ms to 117 ms on another VIctory build.
`VICTORY_WINE=0` keeps the launcher's values (for testing).

Not available under Linux: NVIDIA Smooth Motion through the Windows driver profile, AMD Fluid Motion Frames,
NVSmooth30 and the Resizable BAR set-up; these are Windows driver features. Instead you can try (not tested by us):

- `--smooth-motion`: NVIDIA RTX 40/50, the Linux driver's own Smooth Motion (recent drivers);
- `--nvapi`: NVIDIA, exposes NVAPI to the game for DLSS (`PROTON_ENABLE_NVAPI=1`).

## Known limits

- **Slower than Windows on the same PC**: the engine's memory bookkeeping goes through Wine's server, and a memory
  fault is a Linux signal before Wine handles it. The settings above take most of it back.
- **The first minutes stutter** while vkd3d-proton compiles pipelines; its cache is kept for the next games.
- A `D3D12Core.dll` beside `victory.exe` (Microsoft's Agility SDK, for Windows 10) would be loaded in place of
  vkd3d-proton's: `play.sh` renames it to `D3D12Core.dll.windows`. The `D3D12` folder's copy is never read there.
- Hardware sharing and some of the launcher's hardware readings (video memory, Resizable BAR) may be missing or
  wrong under Wine.

## Credits

Several of `play.sh`'s choices come from [VIctory-xmem](https://github.com/lobomfz/VIctory-xmem) by lobomfz (GPL-3.0),
the Linux-first VIctory fork, and from [xmem-launcher](https://github.com/k-qno1/xmem-launcher) by k-qno1: where Proton
is looked for, `GLIBC_TUNABLES=glibc.pthread.rseq=0` and fsync, no `winemenubuilder`, the free-memory warning, Wine's
server stopped after the game, gamescope and MangoHud. xmem goes further, with a patched RADV, vkd3d-proton and
wineserver built for its own engine; this package runs the Windows release as it is.

## Logs and problems

- `./play.sh --debug ...` writes Proton's and vkd3d-proton's logs to `~/.local/share/victory-linux/logs`.
- The launcher's *Help* page sends the game's logs as on Windows.
- Bugs: an [issue](https://github.com/edupode/cold-project-vi/issues) with your distribution, Proton/Wine version,
  graphics card and driver, the mode, and the logs.
