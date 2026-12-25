import Foundation
import Security
import SwiftUI
import os.log

/// Opens the data, and decides which part of the app is on the screen.
@MainActor
final class AppModel: ObservableObject {
    enum Phase: Equatable {
        case opening
        /// Data of a version before 2.0 exists. It cannot be read any more.
        case oldData
        /// The data cannot be opened. Nothing is deleted without the user.
        case broken(String)
        case welcome
        case ready
    }

    @Published private(set) var phase = Phase.opening
    @Published private(set) var store: FlareStore?
    @Published private(set) var lock: AppLock?
    @Published private(set) var locked = false
    /// Counts how often Flare was locked.
    private var locks = 0
    private let log = Logger(subsystem: "com.flare.mesh", category: "data")

    private static var folder: URL {
        get throws {
            try FileManager.default.url(
                for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
        }
    }

    private static var oldDatabase: URL {
        get throws {
            try FileManager.default
                .url(for: .documentDirectory, in: .userDomainMask, appropriateFor: nil, create: false)
                .appendingPathComponent(Constants.oldDatabaseFile)
        }
    }

    func open() {
        guard store == nil else { return }
        do { try Self.deleteLeftovers() } catch { log.error("cannot delete old files: \(error.localizedDescription)") }
        do {
            let file = try Self.folder.appendingPathComponent(Constants.databaseFile)
            if !FileManager.default.fileExists(atPath: file.path) {
                if FileManager.default.fileExists(atPath: try Self.oldDatabase.path) {
                    phase = .oldData
                    return
                }
                // The Keychain survives when the app is deleted. Old keys and
                // codes must not lock a new installation.
                try AppLock.remove()
                // Settings can come from a backup of another phone.
                UserDefaults.standard.removeObject(forKey: Constants.settingWelcomeDone)
                try KeyStore.write(
                    KeyStore.randomBytes(Constants.databaseKeyBytes), as: Constants.databaseKeyAccount)
            }
            guard let key = try KeyStore.read(Constants.databaseKeyAccount) else {
                phase = .broken("the key for the data is missing")
                return
            }
            lock = try AppLock.load()
            locked = lock != nil
            let node = try FlareNode.open(path: file.path, key: key)
            try Self.keepOutOfBackups()
            let store = FlareStore(node: node)
            self.store = store
            let welcomed = UserDefaults.standard.bool(forKey: Constants.settingWelcomeDone)
            phase = welcomed ? .ready : .welcome
            if welcomed { store.start() }
        } catch let error as KeyStore.Failure where error.status == errSecInteractionNotAllowed {
            // The phone started, and nobody unlocked it yet. The first visible
            // screen tries again.
            phase = .opening
        } catch {
            phase = .broken(error.localizedDescription)
        }
    }

    /// Recordings are not encrypted. One can stay if the phone ends the app.
    private static func deleteLeftovers() throws {
        let files = FileManager.default
        for file in try files.contentsOfDirectory(at: files.temporaryDirectory, includingPropertiesForKeys: nil) {
            try files.removeItem(at: file)
        }
    }

    private static func keepOutOfBackups() throws {
        var folder = try folder
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try folder.setResourceValues(values)
    }

    func finishWelcome(name: String) async {
        guard let store, await store.run({ try $0.setMyName(name: name) }) != nil else { return }
        UserDefaults.standard.set(true, forKey: Constants.settingWelcomeDone)
        phase = .ready
        store.start()
    }

    // MARK: Lock

    func setLock(_ new: AppLock?) throws {
        if let new { try new.save() } else { try AppLock.remove() }
        lock = new
        // The user may have left Flare while the codes were made.
        locked = new != nil && UIApplication.shared.applicationState == .background
    }

    func lockNow() {
        locks += 1
        if lock != nil { locked = true }
    }

    func unlock() {
        locked = false
    }

    /// Checks a code away from the main thread. Nil means: something failed.
    func enter(_ code: String) async -> AppLock.Answer? {
        guard var lock else { return .unlock }
        let before = locks
        let result = await Task.detached { () -> (AppLock, AppLock.Answer)? in
            guard let answer = try? lock.check(code) else { return nil }
            return (lock, answer)
        }.value
        guard let (updated, answer) = result else { return nil }
        self.lock = updated
        switch answer {
        // Not if the user left Flare during the check.
        case .unlock: if locks == before { unlock() }
        case .erase: eraseEverything()
        case .wrong: break
        }
        return answer
    }

    // MARK: Erase

    /// Deletes the identity, the messages and all settings, then starts new.
    /// The key goes first: without it, the file is unreadable at once.
    func eraseEverything() {
        store?.stop()
        store = nil
        // Each step runs, also if one before it failed.
        let steps: [() throws -> Void] = [
            { try KeyStore.delete(Constants.databaseKeyAccount) },
            { try KeyStore.delete(Constants.oldKeychainAccount) },
            { try AppLock.remove() },
            { try Self.deleteDatabase(Self.folder.appendingPathComponent(Constants.databaseFile)) },
            { try Self.deleteDatabase(Self.oldDatabase) },
            { try Self.deleteLeftovers() },
        ]
        let results = steps.map { step in Result { try step() } }
        if let app = Bundle.main.bundleIdentifier {
            UserDefaults.standard.removePersistentDomain(forName: app)
        }
        Notifications.clear()
        for case let .failure(error) in results {
            phase = .broken(error.localizedDescription)
            return
        }
        lock = nil
        locked = false
        phase = .opening
        open()
    }

    private static func deleteDatabase(_ file: URL) throws {
        for path in ["", "-wal", "-shm", "-journal"].map({ file.path + $0 })
        where FileManager.default.fileExists(atPath: path) {
            try FileManager.default.removeItem(atPath: path)
        }
    }
}
