"""Package a release build in a fresh directory. Never archive the working tree."""
import hashlib
import json
import os
from pathlib import Path
import platform
import plistlib
import shutil
import subprocess
import tarfile
import tempfile

system = {"Darwin": "macos", "Linux": "linux"}[platform.system()]
name = f"spigot-{system}-{platform.machine()}"
target = Path(os.environ.get("CARGO_TARGET_DIR", "target"))
dist = target / "dist"
dist.mkdir(exist_ok=True)
archive = dist / f"{name}.tar.gz"


def notices():
    host = next(line.split()[1] for line in subprocess.check_output(
        ["rustc", "-vV"], text=True).splitlines() if line.startswith("host:"))
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--format-version=1", "--locked", "--filter-platform", host]))
    for p in metadata["packages"]:
        if not p["source"]:
            continue
        title = f'{p["name"]} {p["version"]}'
        yield f'\n=== {title} | {p["license"]} ===\n'
        yield f'Source: https://crates.io/api/v1/crates/{p["name"]}/{p["version"]}/download\n'
        folder = Path(p["manifest_path"]).parent
        for item in sorted(folder.iterdir()):
            if item.is_file() and item.name.lower().startswith(("license", "licence", "copying", "notice", "unlicense")):
                yield item.read_text(errors="replace") + "\n"


with tempfile.TemporaryDirectory(dir=dist) as tmp:
    root = Path(tmp) / name
    binaries = root / "bin"
    if system == "macos":
        contents = root / "Spigot.app" / "Contents"
        binaries = contents / "MacOS"
    binaries.mkdir(parents=True)
    for exe in ["spigot", "spigot-ui"]:
        source = target / "release" / exe
        data = source.read_bytes()
        for prefix in [str(Path.home()), str(Path.cwd()), "/Users/", "/Volumes/", "/home/runner/"]:
            if prefix.encode() in data:
                raise SystemExit(f"Build path found in {exe}. Check path remapping.")
        shutil.copyfile(source, binaries / exe)
        (binaries / exe).chmod(0o755)
    if system == "macos":
        with (contents / "Info.plist").open("wb") as out:
            plistlib.dump(dict(CFBundleExecutable="spigot-ui", CFBundleName="Spigot",
                               CFBundleIdentifier="io.github.hexadecimall.spigot",
                               CFBundlePackageType="APPL", CFBundleVersion="1",
                               CFBundleShortVersionString="0.1.0", NSHighResolutionCapable=True), out)
        subprocess.run(["codesign", "--force", "--sign", "-", str(contents.parent)], check=True)
        subprocess.run(["codesign", "--verify", "--deep", "--strict", str(contents.parent)], check=True)
    else:
        (root / "spigot.desktop").write_text("[Desktop Entry]\nType=Application\nName=Spigot\nExec=spigot-ui\nCategories=Game;Utility;\nTerminal=false\n")
    for file in ["LICENSE", "README.md", "SECURITY.md"]:
        shutil.copyfile(file, root / file)
    (root / "THIRD-PARTY.txt").write_text("".join(notices()))

    def normalize(info):
        info.uid = info.gid = 0
        info.uname = info.gname = ""
        info.mtime = 0
        info.pax_headers.clear()
        return info

    with tarfile.open(archive, "w:gz") as output:
        output.add(root, arcname=name, filter=normalize)
print(hashlib.sha256(archive.read_bytes()).hexdigest(), archive.name)
