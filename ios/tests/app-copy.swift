// Run by app-copy.sh. Tests AppCopy.swift and ProgramFile.swift on a Mac.
import Foundation

let folder = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
let installed = folder.appendingPathComponent("Flare.app", isDirectory: true)
let program = try Data(contentsOf: installed.appendingPathComponent("Flare"))

func check(_ good: Bool, _ what: String) {
    print(good ? "ok      " : "FAILED  ", what)
    if !good { exit(1) }
}

let clean = try ProgramFile.withoutSignature(program)
check(clean.count < program.count, "the signature is gone")
check(try ProgramFile.withoutSignature(clean) == clean, "a program without a signature stays the same")

// A damaged file must give an error, not a crash.
for broken in [Data(), Data(program.prefix(3)), Data(program.prefix(40)), Data(count: 4096), program + Data([0])] {
    var refused = false
    do { _ = try ProgramFile.withoutSignature(broken) } catch { refused = true }
    check(refused, "refuses a damaged program of \(broken.count) bytes")
}

let file = try AppCopy.make(from: installed, version: "test")
try FileManager.default.moveItem(at: file, to: folder.appendingPathComponent("copy.ipa"))

try FileManager.default.removeItem(at: installed.appendingPathComponent("Original.plist"))
var refused = false
do { _ = try AppCopy.make(from: installed, version: "test") } catch { refused = true }
check(refused, "makes no file from an incomplete app")
