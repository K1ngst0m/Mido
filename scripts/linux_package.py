"""Linux archive conventions shared by the game packagers."""
import hashlib
from pathlib import Path
import platform
import shutil
import subprocess
import tarfile


def target(parser, args):
    if args.arm64 and (args.platform != "linux" or args.appimage):
        parser.error("--arm64 requires a Linux tar.gz build")
    if args.platform != "linux":
        return None
    arch, machine, suffix = ("aarch64", 183, "arm64") if args.arm64 else ("x86_64", 62, "x64")
    with args.binary.open("rb") as stream:
        header = stream.read(64)
    # ELF64, little endian, executable or position-independent executable.
    if (len(header) != 64 or header[:7] != b"\x7fELF\x02\x01\x01"
            or int.from_bytes(header[16:18], "little") not in (2, 3)
            or int.from_bytes(header[18:20], "little") != machine):
        parser.error(f"Expected a Linux {arch} executable")
    return f"{arch}-unknown-linux-gnu", f"Linux-{suffix}"


def strip_debug(exe, arm64):
    arch = "aarch64" if arm64 else "x86_64"
    tool = "strip" if platform.machine() == arch else f"{arch}-linux-gnu-strip"
    if strip := shutil.which(tool):
        subprocess.run([strip, "--strip-debug", exe], check=True)


def archive_member(info):
    info.uid = info.gid = 0
    info.uname = info.gname = ""
    return info


def archive(out, tree):
    path = out / (tree.name + ".tar.gz")
    with tarfile.open(path, "w:gz") as tar:
        tar.add(tree, arcname=tree.name, filter=archive_member)
    return path


# https://github.com/VHSgunzo/uruntime/releases/download/v0.8.5/uruntime-appimage-squashfs-lite-x86_64
URUNTIME_SHA256 = "95fcae18298788ee08e8fc29c4e33ac85dcd2b01fb631dda33d60b8ab8e5b4a5"


def deck_appimage(tree, image, runtime):
    """The Steam Linux Runtime may not provide fusermount."""
    stub = runtime.read_bytes()
    if hashlib.sha256(stub).hexdigest() != URUNTIME_SHA256:
        raise ValueError("Expected uruntime-appimage-squashfs-lite-x86_64 v0.8.5")
    shutil.copyfile(Path(__file__).with_name("LICENSE-uruntime"), tree / "LICENSE-uruntime")
    payload = tree.parent / "root.squashfs"
    subprocess.run(["mksquashfs", tree, payload, "-processors","1","-all-root", "-noappend", "-comp", "gzip"],
                   check=True)
    staged = tree.parent / image.name
    with staged.open("wb") as out, payload.open("rb") as src:
        out.write(stub)
        shutil.copyfileobj(src, out)
    staged.chmod(0o755)
    staged.replace(image)
