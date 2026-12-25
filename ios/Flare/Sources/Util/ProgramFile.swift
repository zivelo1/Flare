import Foundation

/// The program inside the app: a 64-bit Mach-O file.
enum ProgramFile {
    enum Problem: Error { case unknownFormat }

    /// Returns the program without its signature. The signature holds the name of
    /// the Apple account that signed it, often with an email address.
    ///
    /// It does the same as Apple's "codesign --remove-signature", which does not
    /// exist on an iPhone. The file is a header, a list of commands, and then the
    /// content. The signature is the last part of the content.
    static func withoutSignature(_ file: Data) throws -> Data {
        var program = Data(file)
        guard number(program, at: 0) == magic else { throw Problem.unknownFormat }
        let count = Int(try number32(program, at: countOffset))
        let length = Int(try number32(program, at: lengthOffset))
        var signature: Int?
        var lastSegment: Int?
        var command = headerBytes
        for _ in 0..<count {
            let size = Int(try number32(program, at: command + 4))
            guard size >= 8, command + size <= headerBytes + length else { throw Problem.unknownFormat }
            switch try number32(program, at: command) {
            case signatureCommand: signature = command
            case segmentCommand where name(program, at: command + 8) == "__LINKEDIT": lastSegment = command
            default: break
            }
            command += size
        }
        guard let signature else { return program }
        guard let lastSegment else { throw Problem.unknownFormat }

        let size = Int(try number32(program, at: signature + 4))
        let start = Int(try number32(program, at: signature + 8))
        let segmentStart = Int(try number32(program, at: lastSegment + segmentStartOffset))
        // Nothing may come after the signature. Otherwise the cut would lose it.
        guard start + Int(try number32(program, at: signature + 12)) == program.count, start > segmentStart
        else { throw Problem.unknownFormat }

        program.removeSubrange(start...)
        write(UInt64(start - segmentStart), to: &program, at: lastSegment + segmentLengthOffset)
        write(UInt32(count - 1), to: &program, at: countOffset)
        write(UInt32(length - size), to: &program, at: lengthOffset)
        // Close the gap in the list, so that the content stays in its place.
        program.replaceSubrange(signature..<(signature + size), with: Data())
        program.insert(contentsOf: Data(count: size), at: headerBytes + length - size)
        return program
    }

    private static let magic: UInt32 = 0xFEED_FACF
    private static let headerBytes = 32
    private static let countOffset = 16
    private static let lengthOffset = 20
    private static let segmentCommand: UInt32 = 0x19
    private static let segmentStartOffset = 40
    private static let segmentLengthOffset = 48
    private static let signatureCommand: UInt32 = 0x1D

    private static func number(_ data: Data, at offset: Int) -> UInt32? {
        guard offset >= 0, offset + 4 <= data.count else { return nil }
        return data[offset..<(offset + 4)].reversed().reduce(0) { $0 << 8 | UInt32($1) }
    }

    private static func number32(_ data: Data, at offset: Int) throws -> UInt32 {
        guard let value = number(data, at: offset) else { throw Problem.unknownFormat }
        return value
    }

    private static func name(_ data: Data, at offset: Int) -> String? {
        guard offset + 16 <= data.count else { return nil }
        return String(bytes: data[offset..<(offset + 16)].prefix { $0 != 0 }, encoding: .utf8)
    }

    private static func write<T: FixedWidthInteger>(_ value: T, to data: inout Data, at offset: Int) {
        let bytes = withUnsafeBytes(of: value.littleEndian) { Data($0) }
        data.replaceSubrange(offset..<(offset + bytes.count), with: bytes)
    }
}
