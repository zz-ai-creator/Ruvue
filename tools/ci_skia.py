"""Select the reviewed rust-skia Windows SDK for Ruvis and generated hosts."""
import hashlib
import os
from pathlib import Path
import subprocess
import tomllib


# The published x64 archive includes SVG, text layout and WebP together.
# Cargo still selects the features for each host, including CPU-only builds.
VERSION = "0.157.0"
KEY = "30669978c3f39a73e8a7-x86_64-pc-windows-msvc-ganesh-jpegd-jpege-pdf-svg-textlayout-vulkan-webpd-webpe"
URL = f"https://github.com/rust-skia/skia-binaries/releases/download/{VERSION}/skia-binaries-{KEY}.tar.gz"
SHA256 = "a2dbd247fb6c8145826d77fea4653f2e0ebbf6ed61fb4f5d17197e4d9ecf6ee7"


def install(archive, env_file):
    with archive.open("rb") as file:
        digest = hashlib.file_digest(file, "sha256").hexdigest()
    if digest != SHA256:
        raise ValueError(f"Unexpected Skia SDK SHA-256 {digest}")
    with env_file.open("a", encoding="utf8") as env:
        # skia-bindings strips the literal file:// prefix before opening the path.
        print(f"SKIA_BINARIES_URL=file://{archive.resolve().as_posix()}", file=env)
        print(f"RUVUE_SKIA_SHA256={digest}", file=env)


def main():
    if os.environ["RUNNER_OS"] != "Windows" or os.environ["RUNNER_ARCH"] != "X64":
        raise RuntimeError("Expected a Windows x64 runner")
    with (Path(__file__).resolve().parents[1] / "Cargo.lock").open("rb") as lock:
        versions = [p["version"] for p in tomllib.load(lock)["package"] if p["name"] == "skia-bindings"]
    if versions != [VERSION]:
        raise ValueError(f"Review the Windows Skia SDK for skia-bindings {versions}")
    archive = Path(os.environ["RUNNER_TEMP"]) / "ruvue-skia.tar.gz"
    subprocess.run(["curl.exe", "--fail", "--silent", "--show-error", "--location",
                    "--proto", "=https", "--retry", "3", "--output", archive, URL], check=True)
    install(archive, Path(os.environ["GITHUB_ENV"]))
    print(f"Windows Skia {VERSION} {KEY} SHA-256 {SHA256}")


if __name__ == "__main__":
    main()
