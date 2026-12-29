"""Assemble the public site from the CLI, its wasm build and the original paintings."""
import shutil
import subprocess
from pathlib import Path

from package import notices


def run(*args):
    subprocess.run(args, check=True)


def build():
    out = Path("dist/pages")
    target = "wasm32-unknown-unknown"
    run("cargo", "build", "--release", "--locked", "--bin", "nighthawk")
    run("cargo", "build", "--release", "--locked", "--example", "studio", "--target", target)

    shutil.copytree("site", out, dirs_exist_ok=True, ignore=shutil.ignore_patterns(".DS_Store"))
    shutil.copyfile(f"target/{target}/release/examples/studio.wasm", out / "studio.wasm")
    for script in ["install.sh", "install.ps1", "examples/eyrie/eyrie.nh", "examples/eyrie/nighthawk.toml"]:
        shutil.copy(script, out)

    shutil.copy("examples/studio/nighthawk.toml", out / "studio.toml")
    shutil.copy("examples/studio/wet.nh", out)

    shutil.copytree("LICENSES", out / "LICENSES", dirs_exist_ok=True)
    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    shutil.copy(sysroot / "share/doc/rust/COPYRIGHT-library.html", out / "LICENSES")
    (out / "notices.txt").write_text("\n\n".join(notices(target)), encoding="utf-8")

    run("target/release/nighthawk", "render", "examples/eyrie/eyrie.nh",
        "-c", "examples/eyrie/nighthawk.toml", "--scale", "1.5", "-o", "dist/eyrie.png")
    run("cwebp", "-quiet", "-q", "89", "dist/eyrie.png", "-o", out / "eyrie.webp")
    for name in ["Skyways", "Alpenglow"]:
        source = Path("examples") / name.lower()
        run("cwebp", "-quiet", "-q", "88", source / f"{name}.png", "-o", out / f"{name}.webp")
        shutil.copy(source / f"{name}-speedpaint.mp4", out / f"{name}.mp4")
    for name in ["marks/headland", "lochan", "tiles/sirocco", "pigment/current"]:
        run("cwebp", "-quiet", "-q", "89", f"renders/{name}.png", "-o", out / f"{Path(name).name}.webp")


if __name__ == "__main__":
    build()
