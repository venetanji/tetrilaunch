import UIKit

// UIKit can reconnect the single scene without restarting the game.
// Keep winit as the owner of its window, controller and Metal view.
@MainActor
@objc(TetrilaunchSceneDelegate)
final class GameScene: UIResponder, UIWindowSceneDelegate {
    private static weak var scene: UIWindowScene?
    private(set) static weak var gameWindow: UIWindow?

    func scene(_ scene: UIScene, willConnectTo session: UISceneSession,
               options connectionOptions: UIScene.ConnectionOptions) {
        Self.scene = scene as? UIWindowScene
        Self.attach()
    }

    func sceneDidDisconnect(_ scene: UIScene) {
        guard Self.scene === scene else { return }
        Self.gameWindow?.windowScene = nil
        Self.scene = nil
    }

    static func register(_ view: UIView) {
        gameWindow = view.window
        attach()
    }

    private static func attach() {
        guard let scene, let window = gameWindow else { return }
        window.windowScene = scene
        window.frame = scene.coordinateSpace.bounds
        window.makeKeyAndVisible()
        window.layoutIfNeeded()
        if window.windowScene === scene && !window.isHidden {
            // simctl --console captures stderr even when unified logging is off.
            FileHandle.standardError.write(Data("Tetrilaunch window attached to UIKit scene\n".utf8))
        }
    }
}

@MainActor
@_cdecl("tetrilaunch_attach_view")
public func tetrilaunchAttachView(_ pointer: UnsafeMutableRawPointer) {
    GameScene.register(Unmanaged<UIView>.fromOpaque(pointer).takeUnretainedValue())
}
