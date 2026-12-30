"""Stage shared iPhone and iPad resources without changing the Capacitor project."""

from pathlib import Path
import os
import plistlib
import re
import shutil
import sys


def prepare(dest: Path, archive: bool = False) -> None:
    key = os.environ.get("VITE_REVENUECAT_IOS_KEY", "")
    if (archive or key) and not re.fullmatch(r"appl_[a-zA-Z0-9_-]+", key):
        sys.exit("An App Store public SDK key is required in VITE_REVENUECAT_IOS_KEY")
    src = Path(__file__).resolve().parents[3] / "app/ios/App/App"
    shutil.copytree(src / "Assets.xcassets", dest / "Assets.xcassets", dirs_exist_ok=True)
    shutil.copy(src / "Base.lproj/LaunchScreen.storyboard", dest)
    info = plistlib.loads((src / "Info.plist").read_bytes())
    # The Rust target has no bridge controller or OAuth callback.
    for field in ("UIMainStoryboardFile", "CAPACITOR_DEBUG", "CFBundleURLTypes", "RevenueCatAPIKey"):
        info.pop(field, None)
    # Only the Rust target owns this scene delegate. The Capacitor app shares
    # the input plist but has its own startup path.
    info["UIApplicationSceneManifest"] = {
        "UIApplicationSupportsMultipleScenes": False,
        "UISceneConfigurations": {
            "UIWindowSceneSessionRoleApplication": [{
                "UISceneConfigurationName": "Tetrilaunch",
                "UISceneDelegateClassName": "TetrilaunchSceneDelegate",
            }],
        },
    }
    if key:
        info["RevenueCatAPIKey"] = key
    (dest / "Info.plist").write_bytes(plistlib.dumps(info))

    privacy = plistlib.loads((src / "PrivacyInfo.xcprivacy").read_bytes())
    # The Rust game uses anonymous RevenueCat customers without login or
    # analytics. Match the core SDK's purchase-history privacy disclosure.
    privacy["NSPrivacyCollectedDataTypes"] = [
        {
            "NSPrivacyCollectedDataType": "NSPrivacyCollectedDataTypePurchaseHistory",
            "NSPrivacyCollectedDataTypeLinked": False,
            "NSPrivacyCollectedDataTypeTracking": False,
            "NSPrivacyCollectedDataTypePurposes": ["NSPrivacyCollectedDataTypePurposeAppFunctionality"],
        }
    ]
    privacy["NSPrivacyAccessedAPITypes"] = [
        {
            "NSPrivacyAccessedAPIType": "NSPrivacyAccessedAPICategory" + category,
            "NSPrivacyAccessedAPITypeReasons": [reason],
        }
        for category, reason in (("SystemBootTime", "35F9.1"), ("FileTimestamp", "C617.1"))
    ]
    (dest / "PrivacyInfo.xcprivacy").write_bytes(plistlib.dumps(privacy))


if __name__ == "__main__":
    prepare(Path(sys.argv[1]), sys.argv[2:] == ["archive"])
