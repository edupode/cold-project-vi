#!/usr/bin/env python3
"""The Linux package of a release (.github/workflows/release.yml): the Windows release's programs, play.sh and its
guide, and the modes' settings for `play.sh --mode`, in VIctory-Linux-<version>.zip (no folder inside; play.sh keeps
its executable bit).

The modes come from `"Julia's Launcher.exe" --print-env <folder> --generic`, run on the release's runner: what each
mode sets for a PC of no particular make. Taken out here: the runner's folders (play.sh puts the player's), and the
choices that depend on a PC's card or on the launcher's own settings there (frame generation, DLSS, language).

    python linux/make-package.py --dist dist --modes linux-modes --version 0.3.58 --out dist/VIctory-Linux-0.3.58.zip
"""
import argparse
import pathlib
import re
import sys
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
MODES = ["Recommended", "Fastest", "Sharp", "ModestPC", "UltraLow"]
# Folders of the PC the settings were made on, and choices that belong to its card or its launcher.ini.
DROP = re.compile(
    r"^VICTORY_(GAME_DIR|CACHE_DIR|DATA_DIR|MARK_SHOTS|SKIP_PIPELINES|WARMUP_\w+|STREAMLINE_DIR|DLSS\w*|FRAMEGEN\w*"
    r"|VI_FRAMEGEN\w*|FSR\w*|MENU_DLSS|MENU_FRAMEGEN|MENU_FG_TYPE|PANEL_FRAMEGEN|LANGUAGE)="
)
# What the launcher sets when nothing is chosen (Environment2).
NEUTRAL = ["VICTORY_MENU_DLSS=off", "VICTORY_MENU_FRAMEGEN=0", "VICTORY_MENU_FG_TYPE=auto", "VICTORY_PANEL_FRAMEGEN=OFF"]


def mode_text(path: pathlib.Path, name: str) -> str:
    keep = []
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        line = line.strip()
        if not line.startswith("VICTORY_") or DROP.match(line) or ":\\" in line:
            continue
        keep.append(line)
    keep = sorted(set(keep + NEUTRAL))
    head = [
        f"# {name}: the settings Julia's Launcher starts this mode with on a PC of no particular make",
        "# (--print-env --generic). play.sh --mode adds this PC's folders; your own VICTORY_* variables win.",
    ]
    return "\n".join(head + keep) + "\n"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--dist", required=True, help="the release's folder (victory.exe, Julia's Launcher.exe)")
    ap.add_argument("--modes", required=True, help="the folder --print-env --generic wrote")
    ap.add_argument("--version", required=True)
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    dist, modes = pathlib.Path(a.dist), pathlib.Path(a.modes)

    files = {  # name in the zip: source
        "victory.exe": dist / "victory.exe",
        "Julia's Launcher.exe": dist / "Julia's Launcher.exe",
        "LICENSE": ROOT / "LICENSE",
        "LEGAL.md": ROOT / "LEGAL.md",
        "rt_off_hashes.txt": ROOT / "scripts" / "rt_off_hashes.txt",
    }
    missing = [str(p) for p in files.values() if not p.is_file()]
    texts = {}
    for m in MODES:
        for v in ("1", "2"):
            src = modes / f"{m}-v{v}.env"
            if not src.is_file():
                missing.append(str(src))
                continue
            texts[f"modes/{m}-v{v}.env"] = mode_text(src, f"{m}, version {v}")
    if missing:
        print("missing: " + ", ".join(missing), file=sys.stderr)
        return 1
    # The guide sits beside LEGAL.md in the package, not one folder down.
    texts["README-Linux.md"] = (ROOT / "linux" / "README.md").read_text(encoding="utf-8").replace("](../LEGAL.md)", "](LEGAL.md)")

    out = pathlib.Path(a.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        script = zipfile.ZipInfo("play.sh", date_time=(2026, 1, 1, 0, 0, 0))
        script.create_system = 3  # Unix, so the mode below is read
        script.external_attr = (0o100755 & 0xFFFF) << 16
        script.compress_type = zipfile.ZIP_DEFLATED
        z.writestr(script, (ROOT / "linux" / "play.sh").read_bytes().replace(b"\r\n", b"\n"))
        for name, text in texts.items():
            z.writestr(name, text.replace("\r\n", "\n"))
        for name, src in files.items():
            z.write(src, name)
    print(f"{out}: {out.stat().st_size} bytes, version {a.version}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
