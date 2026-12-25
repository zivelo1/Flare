import CoreBluetooth
import Foundation

/// Every tunable value of the iOS app. Limits for messages, groups and searches
/// come from the core.
enum Constants {
    // Bluetooth names. The Android app uses the same ones.
    static let service = CBUUID(string: "7A8B0011-F5A0-4D6B-8C3E-1B2A3C4D5E6F")
    static let writeCharacteristic = CBUUID(string: "7A8B0012-F5A0-4D6B-8C3E-1B2A3C4D5E6F")
    static let notifyCharacteristic = CBUUID(string: "7A8B0013-F5A0-4D6B-8C3E-1B2A3C4D5E6F")

    /// Phones we connect to ourselves. Others can still connect to us.
    static let maxOutgoingConnections = 5
    /// iOS never stops trying to connect, and a phone changes its Bluetooth
    /// address every few minutes. So old attempts must be cancelled.
    static let connectTimeout: TimeInterval = 60
    /// Bluetooth allows no larger value in one piece.
    static let largestValue = 512
    /// A phone that does not answer in this time is gone, or stopped Flare.
    static let answerTimeout: TimeInterval = 10
    /// Phones use a new Bluetooth address after about this time.
    static let addressLifetime: TimeInterval = 900
    /// Without power saving, the search restarts this often. Only then does iOS
    /// report a phone that it has already reported.
    static let scanRestart: TimeInterval = 30
    static let tickInterval: TimeInterval = 60

    /// Bonjour name for direct Wi-Fi. Must match NSBonjourServices in Info.plist.
    static let wifiService = "flare-mesh"
    static let wifiPieceBytes = 16 * 1024
    static let wifiInviteTimeout: TimeInterval = 30
    static let wifiRetryPause: TimeInterval = 10
    /// More links would share the same radio time.
    static let maxWifiLinks = 7

    // Files and settings
    static let databaseFile = "messages.db"
    /// The database of versions before 2.0. It cannot be used any more.
    static let oldDatabaseFile = "flare.db"
    static let oldKeychainAccount = "com.flare.mesh.device-passphrase"
    static let keychainService = "com.flare.mesh"
    static let databaseKeyAccount = "database-key"
    static let databaseKeyBytes = 32
    static let lockAccount = "app-lock"
    static let settingWelcomeDone = "welcome_done"
    static let settingReadReceipts = "read_receipts"
    static let settingBatterySaver = "battery_saver"

    // App lock
    static let minCodeLength = 6
    static let freeAttempts = 5
    static let firstWait: TimeInterval = 30
    static let longestWait: TimeInterval = 3600

    // Media
    static let photoMaxSide: CGFloat = 1024
    static let photoSmallestSide: CGFloat = 256
    /// A received photo is opened at most this large.
    static let photoOpenSide: CGFloat = 2048
    static let photoQualities: [CGFloat] = [0.7, 0.5, 0.35, 0.2]
    static let voiceBitRate = 16_000
    static let voiceSampleRate = 16_000
    /// 60 KB at 16 kbit/s is 30 seconds. This leaves room for the file header.
    static let voiceMaxSeconds: TimeInterval = 25
    static let voiceMinSeconds: TimeInterval = 0.7
    static let waveformBars = 24
}
