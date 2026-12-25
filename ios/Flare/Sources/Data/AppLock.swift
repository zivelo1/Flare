import Foundation
import os.log

/// The lock screen codes. Only slow, salted hashes are stored.
///
/// The lock protects the screen, not the file: the database has its own key.
struct AppLock: Codable {
    private let unlockHash: String
    private let eraseHash: String
    let biometrics: Bool
    private var failures = 0
    /// In the time of `now`.
    private var lastFailure: TimeInterval = 0

    enum Answer {
        case unlock, erase, wrong
    }

    /// Without an erase code, the hash of a random code that nobody knows takes
    /// its place. So nothing shows if there is an erase code or not.
    init(unlockCode: String, eraseCode: String?, biometrics: Bool) throws {
        unlockHash = try hashLockCode(code: unlockCode)
        eraseHash = try hashLockCode(code: eraseCode ?? UUID().uuidString)
        self.biometrics = biometrics
    }

    static func load() throws -> AppLock? {
        guard let data = try KeyStore.read(Constants.lockAccount) else { return nil }
        var lock = try JSONDecoder().decode(AppLock.self, from: data)
        // The phone started again since then, so the wait starts again too.
        lock.lastFailure = min(lock.lastFailure, now)
        return lock
    }

    /// Seconds since the phone started. Unlike the date, the user cannot change
    /// it to end the wait.
    private static var now: TimeInterval {
        TimeInterval(clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW)) / TimeInterval(NSEC_PER_SEC)
    }

    func save() throws {
        try KeyStore.write(JSONEncoder().encode(self), as: Constants.lockAccount)
    }

    static func remove() throws {
        try KeyStore.delete(Constants.lockAccount)
    }

    /// Seconds until the unlock code works again. The wait doubles with each
    /// wrong code, so nobody can try all codes.
    var wait: TimeInterval {
        let extra = failures - Constants.freeAttempts
        guard extra >= 0 else { return 0 }
        let whole = min(Constants.firstWait * pow(2, Double(extra)), Constants.longestWait)
        return max(0, lastFailure + whole - Self.now)
    }

    /// Checks a code. Slow on purpose: do not call it on the main thread.
    mutating func check(_ code: String) throws -> Answer {
        // The erase code works also during the wait: somebody may have tried
        // codes before they force the user to open Flare.
        let waits = wait > 0
        if !waits {
            // Count first. Closing the app during the check must not give a free try.
            failures += 1
            lastFailure = Self.now
            saveCount()
        }
        // Always check both, so that the time does not show which code exists.
        let unlocks = try verifyLockCode(code: code, stored: unlockHash)
        let erases = try verifyLockCode(code: code, stored: eraseHash)
        if erases { return .erase }
        guard unlocks, !waits else { return .wrong }
        failures = 0
        saveCount()
        return .unlock
    }

    /// If the phone cannot store the count, this object still has it. The codes
    /// must work also then, for example on a full phone.
    private func saveCount() {
        do { try save() } catch { Logger(subsystem: "com.flare.mesh", category: "lock").error("cannot store the count") }
    }
}
