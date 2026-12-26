"""Inspect the actual Gradle deliverables, including AGP's stripped native binary."""
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from zipfile import ZipFile


def check(ok, reason):
    if not ok:
        raise SystemExit(reason)


def check_webview(dex, name):
    # AndroidX Core (via Play Billing) uses WebView.findAddress as a
    # *static* address parser in LinkifyCompat. Reject every other use,
    # including constructors, methods, fields and subclasses.
    if b"Landroid/webkit/WebView;" not in dex:
        return
    dexdump = Path(os.environ["ANDROID_HOME"]) / "build-tools/36.0.0/dexdump"
    with tempfile.NamedTemporaryFile(suffix=".dex") as code:
        code.write(dex)
        code.flush()
        with subprocess.Popen([dexdump, "-d", code.name], stdout=subprocess.PIPE) as process:
            allowed = False
            owner = b""
            for line in process.stdout:
                if line.startswith(b"  Class descriptor"):
                    owner = line
                if b"Landroid/webkit/WebView;" in line:
                    check(b"'Landroidx/core/text/util/LinkifyCompat;'" in owner and
                          b"invoke-static" in line and b"Landroid/webkit/WebView;.findAddress:" in line,
                          f"unexpected web runtime: {name}")
                    allowed = True
            check(process.wait() == 0 and allowed, f"cannot verify WebView references in {name}")


def inspect(path):
    bundle = path.suffix == ".aab"
    prefix = "base/" if bundle else ""
    library = prefix + "lib/arm64-v8a/libtetrilaunch_bay.so"
    with ZipFile(path) as archive:
        names = archive.namelist()
        check([n for n in names if n.endswith(".so")] == [library], "unexpected game library or ABI")
        # NativeActivity delegates only the store boundary to Android. Check
        # both SDKs, the JNI entry and (in the protected job) the expected
        # publishable key. Do not print credentials in diagnostic messages.
        needed = {b"Lcom/tetrilaunch/app/GameActivity;", b"pollStore", b"full_game",
                  b"Lcom/revenuecat/purchases/Purchases;",
                  b"Lcom/android/billingclient/api/BillingClient;"}
        store_key = os.environ.get("VITE_REVENUECAT_ANDROID_KEY")
        if store_key:
            check(re.fullmatch(r"goog_[A-Za-z0-9_-]+", store_key), "invalid Play SDK key")
            needed.add(store_key.encode())
        for name in names:
            check(not name.endswith((".html", ".js", ".mjs", ".wasm"))
                  and not name.startswith(prefix + "assets/public/"), f"unexpected web payload: {name}")
            if name.endswith(".dex"):
                dex = archive.read(name)
                check(dex.startswith(b"dex\n"), f"invalid DEX: {name}")
                check(not any(marker in dex for marker in
                              (b"Lcom/getcapacitor/", b"Lorg/apache/cordova/")),
                      f"unexpected web runtime: {name}")
                check_webview(dex, name)
                needed = {marker for marker in needed if marker not in dex}
                print(f"{path}: inspected {name} ({len(dex)} bytes)")
        check(not needed, "missing native Play billing bridge, entitlement or expected SDK key")
        check(archive.read(prefix + "assets/OFL.txt") == Path("../../../app/public/fonts/OFL.txt").read_bytes(),
              "missing or changed font notice")
        manifest = archive.read(prefix + ("manifest/" if bundle else "") + "AndroidManifest.xml")
        # AAB protobuf strings use UTF-8 while binary XML may use UTF-16.
        for value in ["com.tetrilaunch.app", "android.app.NativeActivity", "GameActivity",
                      "com.android.vending.BILLING", "android.app.lib_name", "tetrilaunch_bay"]:
            check(any(value.encode(codec) in manifest for codec in ("utf8", "utf-16-le")), f"manifest lacks {value}")

        with tempfile.NamedTemporaryFile() as game:
            native = archive.read(library)
            check(b"pollStore" in native, "missing Rust store callback")
            game.write(native)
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
