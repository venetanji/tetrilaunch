import RevenueCat
import UIKit

// winit runs the game on the UIKit main thread. One native request at a
// time, with its completion held until Rust polls again after any suspension.
@MainActor
@_cdecl("tetrilaunch_store_poll")
public func tetrilaunchStorePoll(_ action: Int32) -> Int32 {
    StoreBridge.shared.poll(action).rawValue
}

// A quote has no entitlement or checkout side effects. Copy on the
// calling thread so neither side needs to own the other side's memory.
@MainActor
@_cdecl("tetrilaunch_store_price")
public func tetrilaunchStorePrice(_ refresh: Int32, _ dest: UnsafeMutablePointer<UInt8>,
                                  _ capacity: Int32) -> Int32 {
    let bytes = StoreBridge.shared.price(refresh: refresh != 0).utf8
    guard bytes.count <= Int(capacity) else { return 0 }
    for (i, byte) in bytes.enumerated() { dest[i] = byte }
    return Int32(bytes.count)
}

@MainActor
private final class StoreBridge: NSObject, PurchasesDelegate {
    // Keep in sync with Career::store_result in src/store.rs.
    enum Status: Int32 {
        case idle = 0, trial, full, busy, unavailable, cancelled, failed, emptyRestore
    }

    static let shared = StoreBridge()
    private var sdk: Purchases?
    private var busy = false
    private var completion: Status?
    private var entitled: Bool?
    private var reported: Bool?
    private var quote = ""
    private var quoteRequest: Task<Void, Never>?

    func price(refresh: Bool) -> String {
        if refresh, let sdk {
            quote = ""
            quoteRequest?.cancel()
            quoteRequest = Task {
                guard let offers = try? await sdk.offerings(),
                      !Task.isCancelled,
                      let product = offers.current?.lifetime,
                      product.storeProduct.productType == .nonConsumable else { return }
                quote = product.localizedPriceString
            }
        }
        return quote
    }

    private override init() {
        super.init()
        guard let key = Bundle.main.object(forInfoDictionaryKey: "RevenueCatAPIKey") as? String,
              key.hasPrefix("appl_") else { return }
        sdk = Purchases.configure(withAPIKey: key)
        sdk?.delegate = self
    }

    nonisolated func purchases(_ purchases: Purchases, receivedUpdated info: CustomerInfo) {
        let active = info.entitlements.active["full_game"] != nil
        DispatchQueue.main.async { self.entitled = active }
    }

    func poll(_ action: Int32) -> Status {
        if busy { return .busy }
        if let result = completion {
            completion = nil
            switch result {
            case .full: reported = true
            case .trial, .emptyRestore: reported = false
            default: break
            }
            return result
        }
        if action == 0 {
            // Revocations, approvals after Ask to Buy, and SDK cache updates
            // must not overwrite a purchase or restore result in flight.
            guard let active = entitled, active != reported else { return .idle }
            reported = active
            return active ? .full : .trial
        }
        guard let sdk else { return .unavailable }
        busy = true
        Task {
            do {
                switch action {
                case 1:
                    guard Purchases.canMakePayments() else { return finish(.unavailable) }
                    let offers = try await sdk.offerings()
                    guard let package = offers.current?.lifetime,
                          package.storeProduct.productType == .nonConsumable,
                          !package.localizedPriceString.isEmpty else { return finish(.unavailable) }
                    confirm(package, sdk: sdk)
                case 2:
                    let customer = try await sdk.restorePurchases()
                    resolve(customer, missing: .emptyRestore)
                case 3:
                    // RevenueCat applies its own cache and offline policy.
                    let customer = try await sdk.customerInfo()
                    resolve(customer, missing: .trial)
                default:
                    finish(.failed)
                }
            } catch {
                finish(.failed)
            }
        }
        return .busy
    }

    private func resolve(_ customer: CustomerInfo, missing: Status) {
        entitled = customer.entitlements.active["full_game"] != nil
        finish(entitled == true ? .full : missing)
    }

    private func finish(_ result: Status) {
        completion = result
        busy = false
    }

    private func confirm(_ package: RevenueCat.Package, sdk: Purchases) {
        if entitled == true { return finish(.full) }
        // winit 0.30 creates a UIApplication window without a scene delegate.
        let app = UIApplication.shared
        guard app.applicationState == .active,
              let controller = app.windows.first(where: { $0.isKeyWindow })?.rootViewController,
              controller.viewIfLoaded?.window != nil,
              controller.presentedViewController == nil else { return finish(.unavailable) }

        let price = package.localizedPriceString
        let alert = UIAlertController(
            title: "Unlock Tetrilaunch",
            message: "One-time purchase of \(price) for all ten tiers and 30 puzzles.",
            preferredStyle: .alert
        )
        alert.addAction(UIAlertAction(title: "Cancel", style: .cancel) { _ in
            self.finish(.cancelled)
        })
        alert.addAction(UIAlertAction(title: "Buy for \(price)", style: .default) { _ in
            if self.entitled == true { return self.finish(.full) }
            sdk.purchase(package: package) { _, customer, error, cancelled in
                if cancelled { return self.finish(.cancelled) }
                guard error == nil, let customer else { return self.finish(.failed) }
                self.resolve(customer, missing: .failed)
            }
        })
        controller.present(alert, animated: true)
    }
}
