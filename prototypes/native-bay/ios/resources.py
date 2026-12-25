"""Stage shared iPhone and iPad resources without changing the Capacitor project."""

from pathlib import Path
import plistlib
import shutil
import sys


def prepare(dest: Path) -> None:
    src = Path(__file__).resolve().parents[3] / "app/ios/App/App"
    shutil.copytree(src / "Assets.xcassets", dest / "Assets.xcassets", dirs_exist_ok=True)
    shutil.copy(src / "Base.lproj/LaunchScreen.storyboard", dest)
    info = plistlib.loads((src / "Info.plist").read_bytes())
    # The Rust target has no bridge controller or OAuth callback.
    for key in ("UIMainStoryboardFile", "CAPACITOR_DEBUG", "CFBundleURLTypes"):
        info.pop(key, None)
    (dest / "Info.plist").write_bytes(plistlib.dumps(info))

    privacy = plistlib.loads((src / "PrivacyInfo.xcprivacy").read_bytes())
    # This variant keeps saves locally. It contains none of the web app's
    # leaderboard, login, analytics or purchase SDKs. The render loop measures
    # elapsed time and Rust accesses files in the app's own sandbox.
    privacy["NSPrivacyCollectedDataTypes"] = []
    privacy["NSPrivacyAccessedAPITypes"] = [
        {
            "NSPrivacyAccessedAPIType": "NSPrivacyAccessedAPICategory" + category,
            "NSPrivacyAccessedAPITypeReasons": [reason],
        }
        for category, reason in (("SystemBootTime", "35F9.1"), ("FileTimestamp", "C617.1"))
    ]
    (dest / "PrivacyInfo.xcprivacy").write_bytes(plistlib.dumps(privacy))


if __name__ == "__main__":
    prepare(Path(sys.argv[1]))
