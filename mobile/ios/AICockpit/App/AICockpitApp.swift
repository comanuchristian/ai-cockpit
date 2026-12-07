import SwiftUI
import UIKit
import UserNotifications

@main
struct AICockpitApp: App {
    @UIApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @StateObject private var model = AppModel.shared
    @Environment(\.scenePhase) private var phase

    var body: some Scene {
        WindowGroup {
            RootView()
                .environmentObject(model)
                .tint(Theme.accent)
                // Universal Link (https://relay.comanu.de/pair#pair=…) und sonstige Links
                .onOpenURL { url in
                    if !model.handle(link: url.absoluteString) {
                        model.show("Kein gültiger Kopplungs-Link.", error: true)
                    }
                }
                .onContinueUserActivity(NSUserActivityTypeBrowsingWeb) { activity in
                    if let url = activity.webpageURL { model.handle(link: url.absoluteString) }
                }
        }
        .onChange(of: phase) { _, newPhase in
            // Nur im Vordergrund abfragen (spart Akku und Datenvolumen)
            if newPhase == .active {
                model.startPolling()
                Task { await model.syncPush() }
            } else {
                model.stopPolling()
            }
        }
    }
}

final class AppDelegate: NSObject, UIApplicationDelegate, UNUserNotificationCenterDelegate {
    func application(_ application: UIApplication,
                     didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
        UNUserNotificationCenter.current().delegate = self
        // Token holen (geht auch ohne Erlaubnis); die Erlaubnis wird beim Koppeln erfragt.
        application.registerForRemoteNotifications()
        return true
    }

    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data) {
        Task { @MainActor in AppModel.shared.setPushToken(deviceToken) }
    }

    func application(_ application: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {
        // Z. B. im Simulator ohne Push – die App funktioniert dann ohne Mitteilungen.
    }

    // Mitteilung im Vordergrund trotzdem zeigen
    func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification,
                                withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void) {
        completionHandler([.banner, .list, .sound])
    }

    // Tippen auf eine Mitteilung → Sitzung öffnen
    func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
                                withCompletionHandler completionHandler: @escaping () -> Void) {
        let info = response.notification.request.content.userInfo
        var box = info["box"] as? String
        var sessionId = info["sessionId"] as? String
        // Falls die Extension nicht entschlüsseln konnte: hier noch einmal versuchen
        if sessionId == nil {
            if let (msg, b) = PushDecoder.decode(userInfo: info, key: DeviceKey.load(create: false),
                                                 computer: ComputerStore.computer(forBox:)) {
                box = b
                sessionId = msg.sessionId
            }
        }
        Task { @MainActor in
            AppModel.shared.openFromNotification(box: box, sessionId: sessionId)
            completionHandler()
        }
    }
}
