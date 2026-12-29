"""Create a release archive from a native Cargo build."""

import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


def notices(target=None):
    yield """For the Rust standard library and its dependencies, see LICENSES/COPYRIGHT-library.html.
For the full Mixbox terms, see LICENSES/Mixbox-2.0.0.txt.

Mixbox 2.0 © 2022 Secret Weapons. All rights reserved.
Sarka Sochorova and Ondrej Jamriska
https://github.com/scrtwpns/mixbox
The unmodified Rust crate is included under Creative Commons
Attribution-NonCommercial 4.0 International.
https://creativecommons.org/licenses/by-nc/4.0/
"""

    # Read notices from the actual dependency versions built for the selected target.
    command = ["cargo", "tree", "--locked", "-e", "normal", "--prefix", "none", "--format", "{p}", "--no-dedupe"]
    if target:
        command.extend(["--target", target])
    tree = subprocess.check_output(command, text=True).splitlines()
    dependencies = {line.split(" (")[0] for line in tree}
    if "mixbox v2.0.0" not in dependencies:
        raise RuntimeError("Review the Mixbox attribution and bundled license for the new dependency set")

    metadata = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--format-version=1"]))
    for package in metadata["packages"]:
        name = f"{package['name']} v{package['version']}"
        if not package["source"] or package["name"] == "mixbox" or name not in dependencies:
            continue

        directory = Path(package["manifest_path"]).parent
        files = sorted(p for p in directory.iterdir() if p.is_file() and
                       p.name.lower().startswith(("license", "copyright", "notice", "unlicense")))
        if not files:
            raise RuntimeError(f"Missing license for {name}")
        yield f"{name} ({package['license']})"
        for path in files:
            yield path.read_text(encoding="utf-8")


def package(target):
    system = {"Darwin": "macos", "Windows": "windows", "Linux": "linux"}[platform.system()]
    cpu = {"amd64": "x86_64", "aarch64": "arm64"}.get(platform.machine().lower(), platform.machine().lower())
    if target != f"{system}-{cpu}":
        raise SystemExit(f"Runner is {system}-{cpu}, expected {target}")

    binary = "nighthawk.exe" if system == "windows" else "nighthawk"
    source = Path("target/release") / binary
    version = subprocess.check_output([source, "--version"], text=True).strip().split()[-1]
    tag = os.environ["GITHUB_REF_NAME"]
    if tag not in (f"v{version}", f"v{version.removesuffix('.0')}"):
        raise SystemExit(f"{tag} does not match binary version {version}")

    name = f"nighthawk-{tag}-{target}"
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp) / name
        root.mkdir()
        shutil.copy2(source, root / binary)
        shutil.copy2("nighthawk.toml", root)
        for folder in ("examples", "docs", "LICENSES"):
            shutil.copytree(folder, root / folder, ignore=shutil.ignore_patterns(".DS_Store"))
        sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
        shutil.copy2(sysroot / "share/doc/rust/COPYRIGHT-library.html", root / "LICENSES")
        (root / "THIRD-PARTY-NOTICES.txt").write_text("\n\n".join(notices()), encoding="utf-8")

        # Exercise the shipped files without relying on a source checkout.
        with tempfile.TemporaryDirectory() as output:
            subprocess.run([root / binary, "render", "examples/tiles/sirocco.nh", "--scale", "0.5",
                            "-c", "examples/tiles/sirocco.toml", "-o", Path(output) / "colour.png",
                            "--material", Path(output) / "maps"],
                           cwd=root, check=True)
        fmt = "zip" if system == "windows" else "gztar"
        print(shutil.make_archive(f"dist/{name}", fmt, tmp, name))


if __name__ == "__main__":
    package(sys.argv[1])
