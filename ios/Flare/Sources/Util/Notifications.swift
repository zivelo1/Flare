import UserNotifications

/// Local notifications. They never show names or text: a locked phone may be
/// in somebody else's hands.
enum Notifications {
    static func askOnce() {
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge]) { _, _ in }
    }

    static func newMessage() {
        // The same ID replaces the last one, so messages do not pile up.
        post(id: "message", text: String(localized: "New message"), sound: .default)
    }

    /// Without a sound: a stranger can cause it.
    static func newRequest() {
        post(id: "request", text: String(localized: "Somebody wants to add you"), sound: nil)
    }

    static func clear() {
        UNUserNotificationCenter.current().removeAllDeliveredNotifications()
    }

    private static func post(id: String, text: String, sound: UNNotificationSound?) {
        let content = UNMutableNotificationContent()
        content.body = text
        content.sound = sound
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: id, content: content, trigger: nil))
    }
}
