"""Inspect the actual Gradle deliverables, including AGP's stripped native binary."""
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from zipfile import ZipFile


def check(ok, reason):
    if not ok:
        raise SystemExit(reason)


def inspect(path):
    bundle = path.suffix == ".aab"
    prefix = "base/" if bundle else ""
    library = prefix + "lib/arm64-v8a/libtetrilaunch_bay.so"
    with ZipFile(path) as archive:
        names = archive.namelist()
        check([n for n in names if n.endswith(".so")] == [library], "unexpected game library or ABI")
        # D8 can package generated resources in classes.dex even when javac
        # has no source files. Reject the retired bridge and its assets.
        for name in names:
            check(not name.endswith((".html", ".js", ".mjs", ".wasm"))
                  and not name.startswith(prefix + "assets/public/"), f"unexpected web payload: {name}")
            if name.endswith(".dex"):
                dex = archive.read(name)
                check(dex.startswith(b"dex\n"), f"invalid DEX: {name}")
                check(not any(marker in dex for marker in
                              (b"Lcom/getcapacitor/", b"Lorg/apache/cordova/", b"Landroid/webkit/WebView;")),
                      f"unexpected web runtime: {name}")
                print(f"{path}: inspected {name} ({len(dex)} bytes)")
        check(archive.read(prefix + "assets/OFL.txt") == Path("../../../app/public/fonts/OFL.txt").read_bytes(),
              "missing or changed font notice")
        manifest = archive.read(prefix + ("manifest/" if bundle else "") + "AndroidManifest.xml")
        # AAB protobuf strings use UTF-8 while binary XML may use UTF-16.
        for value in ["com.tetrilaunch.app", "android.app.NativeActivity", "android.app.lib_name", "tetrilaunch_bay"]:
            check(any(value.encode(codec) in manifest for codec in ("utf8", "utf-16-le")), f"manifest lacks {value}")

        with tempfile.NamedTemporaryFile() as game:
            game.write(archive.read(library))
            game.flush()
            elf = subprocess.check_output(["readelf", "-W", "-h", "-l", "--dyn-syms", "-d", game.name], text=True)
            check("AArch64" in elf and "DYN " in elf, "expected Android ARM64 shared object")
            for entry in ["ANativeActivity_onCreate", "android_main"]:
                check(re.search(rf"FUNC\s+GLOBAL\s+DEFAULT\s+\d+\s+{entry}$", elf, re.M), f"missing export {entry}")
            loads = [int(row.split()[-1], 16) for row in elf.splitlines() if row.strip().startswith("LOAD ")]
            check(loads and min(loads) >= 16384, "ELF segments need 16 KiB alignment")
            check("libc++_shared.so" not in elf and "libsteam" not in elf, "unpackaged runtime dependency")
    print(f"{path}: Rust NativeActivity, arm64-v8a, 16 KiB ELF, font notice")


if __name__ == "__main__":
    for package in sys.argv[1:]:
        inspect(Path(package))
