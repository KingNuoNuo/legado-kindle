#!/usr/bin/env python3
"""Build the KPM package (.kpkg) and a static KPM repository from dist/ artifacts."""
import hashlib
import json
import os
import shutil
import tarfile
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
PKG_SRC = HERE / "legado-kindle"
WORKSPACE = HERE.parent.parent
DIST = WORKSPACE / "dist"
BINARY = DIST / "legado-kindle"
WORKER = DIST / "legado-engine"
RUN_SH = HERE.parent / "deploy" / "run.sh"


def main():
    manifest = json.loads((PKG_SRC / "manifest.json").read_text(encoding="utf-8"))
    version = ".".join(str(x) for x in manifest["version"])
    platforms = manifest.get("supported_platforms") or []
    plat_label = "-".join(platforms) if platforms else "kindleany"
    artifact_name = f"{manifest['id']}_{version}_{plat_label}.kpkg"

    if not BINARY.is_file():
        raise SystemExit(f"missing binary: {BINARY}")
    if not WORKER.is_file():
        raise SystemExit(f"missing worker binary: {WORKER}")
    if not RUN_SH.is_file():
        raise SystemExit(f"missing launcher: {RUN_SH}")

    stage = Path(tempfile.mkdtemp(prefix="kpm-build-"))
    try:
        # package files
        shutil.copy2(PKG_SRC / "manifest.json", stage / "manifest.json")
        for hook in ("install.sh", "uninstall.sh", "launch.sh"):
            shutil.copy2(PKG_SRC / hook, stage / hook)
        (stage / "app").mkdir()
        shutil.copy2(BINARY, stage / "app" / "legado-kindle")
        shutil.copy2(WORKER, stage / "app" / "legado-engine")
        shutil.copy2(RUN_SH, stage / "app" / "run.sh")
        ui_font = PKG_SRC / "assets" / "ui-font.ttf"
        if ui_font.is_file():
            shutil.copy2(ui_font, stage / "app" / "ui-font.ttf")
        for asset_name in ("icon.png", "splash.png"):
            asset_src = PKG_SRC / "assets" / asset_name
            if asset_src.is_file():
                (stage / "assets").mkdir(exist_ok=True)
                shutil.copy2(asset_src, stage / "assets" / asset_name)
        # 预解码开屏图为灰度 raw（YDR1），应用启动时直接 mmap/读取，避免慢 CPU 上 PNG 解码耗时
        (stage / "assets").mkdir(exist_ok=True)
        splash_src = PKG_SRC / "assets" / "splash.png"
        splash_raw = None
        if splash_src.is_file():
            try:
                from PIL import Image
                with Image.open(splash_src) as im:
                    im = im.convert("L")
                    w, h = im.size
                    splash_raw = b"YDR1" + w.to_bytes(4, "little") + h.to_bytes(4, "little") + im.tobytes()
            except Exception as exc:
                print("splash raw generate skipped:", exc)
        if splash_raw is None:
            pre = PKG_SRC / "assets" / "splash.bin"
            if pre.is_file():
                splash_raw = pre.read_bytes()
        if splash_raw is not None:
            (stage / "assets" / "splash.bin").write_bytes(splash_raw)

        # 主要组件 MD5 清单：随包附带，供安装器在设备安装后逐项校验
        main_components = [
            "app/legado-kindle",
            "app/legado-engine",
            "app/run.sh",
            "app/ui-font.ttf",
            "assets/icon.png",
            "assets/icon.bin",
            "assets/splash.png",
            "assets/splash.bin",
        ]
        md5_lines = []
        for rel in main_components:
            fp = stage / rel
            if not fp.is_file():
                continue
            h = hashlib.md5()
            with fp.open("rb") as f:
                for chunk in iter(lambda: f.read(1024 * 1024), b""):
                    h.update(chunk)
            md5_lines.append(f"{h.hexdigest()}  {rel}")
        if not md5_lines:
            raise SystemExit("no main components found for md5sums.txt")
        (stage / "md5sums.txt").write_bytes(("\n".join(md5_lines) + "\n").encode("utf-8"))

        def fix(ti):
            ti.uid = ti.gid = 0
            ti.uname = ti.gname = "root"
            if ti.isdir():
                ti.mode = 0o755
            elif ti.name.endswith(".sh") or ti.name.endswith("/app/legado-kindle") or ti.name == "app/legado-kindle" or ti.name.endswith("/app/legado-engine") or ti.name == "app/legado-engine":
                ti.mode = 0o755
            else:
                ti.mode = 0o644
            return ti

        out_dir = DIST / "kpm"
        out_dir.mkdir(parents=True, exist_ok=True)
        kpkg = out_dir / artifact_name
        with tarfile.open(kpkg, "w:gz") as tf:
            for item in sorted(os.listdir(stage)):
                tf.add(stage / item, arcname=item, filter=fix)

        # static repository
        repo = DIST / "kpm-repo"
        rel_url = f"packages/{manifest['id']}/artifacts/{artifact_name}"
        art_dir = repo / "packages" / manifest["id"] / "artifacts"
        art_dir.mkdir(parents=True, exist_ok=True)
        shutil.copy2(kpkg, art_dir / artifact_name)
        repo_manifest = {
            "manifest_version": 2,
            "id": f"{manifest['id']}-repo",
            "name": f"{manifest['name']} 软件源",
            "description": f"{manifest['name']} 原生阅读器的自建 KPM 软件源",
            "packages": {
                manifest["id"]: {
                    "name": manifest["name"],
                    "author": manifest["author"],
                    "description": manifest["description"],
                    "artifacts": [
                        {
                            "url": rel_url,
                            "version": manifest["version"],
                            "dependencies": manifest.get("dependencies") or [],
                            "supported_platforms": manifest.get("supported_platforms"),
                        }
                    ],
                }
            },
        }
        (repo / "manifest.json").write_text(
            json.dumps(repo_manifest, ensure_ascii=False, indent=2), encoding="utf-8"
        )
        print("built", kpkg, kpkg.stat().st_size, "bytes")
        print("repo", repo / "manifest.json", "->", rel_url)
    finally:
        shutil.rmtree(stage, ignore_errors=True)


if __name__ == "__main__":
    main()
