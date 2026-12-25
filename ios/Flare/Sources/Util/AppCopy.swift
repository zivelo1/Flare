import Foundation

/// Makes a file of this app that can go to another person.
///
/// The program that installed Flare changed it: the installed app holds the name
/// of the Apple account and the ID of the phone. So the copy takes only the known
/// parts, with the settings from before the installation and without a signature.
enum AppCopy {
    enum Problem: Error { case incomplete }

    /// Slow: do not call it on the main thread.
    static func make(from app: URL = Bundle.main.bundleURL, version: String) throws -> URL {
        let files = FileManager.default
        let work = files.temporaryDirectory.appendingPathComponent("share", isDirectory: true)
        if files.fileExists(atPath: work.path) { try files.removeItem(at: work) }
        let payload = work.appendingPathComponent("Payload", isDirectory: true)
        let copy = payload.appendingPathComponent("Flare.app", isDirectory: true)
        try files.createDirectory(at: copy, withIntermediateDirectories: true)

        let parts = try files.contentsOfDirectory(atPath: app.path).filter {
            [settings, "Assets.car", "PkgInfo"].contains($0) || $0.hasPrefix("AppIcon") || $0.hasSuffix(".lproj")
        }
        guard parts.contains(settings) else { throw Problem.incomplete }
        for part in parts {
            try files.copyItem(at: app.appendingPathComponent(part), to: copy.appendingPathComponent(part))
        }
        try files.copyItem(at: app.appendingPathComponent(settings), to: copy.appendingPathComponent("Info.plist"))
        let program = copy.appendingPathComponent(programName)
        try ProgramFile.withoutSignature(Data(contentsOf: app.appendingPathComponent(programName))).write(to: program)
        try files.setAttributes([.posixPermissions: 0o755], ofItemAtPath: program.path)

        let result = work.appendingPathComponent("Flare-\(version).ipa")
        try zip(payload, to: result)
        try files.removeItem(at: payload)
        return result
    }

    /// The build writes this copy of Info.plist into the app.
    private static let settings = "Original.plist"
    private static let programName = "Flare"

    /// iOS makes a ZIP file when an app asks for a folder "for uploading".
    private static func zip(_ folder: URL, to result: URL) throws {
        var problem: NSError?
        var outcome = Result<Void, Error>.failure(Problem.incomplete)
        NSFileCoordinator().coordinate(readingItemAt: folder, options: .forUploading, error: &problem) { zipped in
            // The system deletes its file after this block.
            outcome = Result { try FileManager.default.moveItem(at: zipped, to: result) }
        }
        if let problem { throw problem }
        try outcome.get()
    }
}
