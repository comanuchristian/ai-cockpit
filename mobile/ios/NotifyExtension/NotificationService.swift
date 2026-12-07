// Notification Service Extension: entschlüsselt die Mitteilung des Cockpits und ersetzt
// den neutralen Text („Neue Mitteilung“) durch Titel und Text. Misslingt das, bleibt der neutrale Text.

import UserNotifications

final class NotificationService: UNNotificationServiceExtension {
    private var contentHandler: ((UNNotificationContent) -> Void)?
    private var bestAttempt: UNMutableNotificationContent?

    override func didReceive(_ request: UNNotificationRequest,
                             withContentHandler contentHandler: @escaping (UNNotificationContent) -> Void) {
        self.contentHandler = contentHandler
        guard let content = request.content.mutableCopy() as? UNMutableNotificationContent else {
            contentHandler(request.content)
            return
        }
        bestAttempt = content
        if let (msg, box) = PushDecoder.decode(userInfo: content.userInfo,
                                               key: DeviceKey.load(create: false),
                                               computer: ComputerStore.computer(forBox:)) {
            content.title = msg.title
            content.body = msg.body
            var info = content.userInfo
            info["box"] = box
            if let sid = msg.sessionId { info["sessionId"] = sid }
            info.removeValue(forKey: "env") // Chiffretext wird nicht mehr gebraucht
            content.userInfo = info
            content.threadIdentifier = box
        }
        contentHandler(content)
    }

    override func serviceExtensionTimeWillExpire() {
        if let contentHandler, let bestAttempt { contentHandler(bestAttempt) }
    }
}
