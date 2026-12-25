import SwiftUI

/// A round picture for a person or a group. The colour comes from the ID, so
/// two people with the same name look different.
struct Avatar: View {
    enum Kind { case person, group, everybody }

    let id: String
    let name: String
    var kind = Kind.person
    var size = Avatar.standardSize

    static let standardSize: CGFloat = 46

    private static let colors: [UInt32] = [
        0x3D5A99, 0x2B7A78, 0x8A4F7D, 0xA3552D, 0x5B6E3A, 0x6A4C93, 0x276C9E, 0x9C4A55,
    ]

    var body: some View {
        ZStack {
            Circle().fill(color.gradient)
            switch kind {
            case .person: Text(initials).font(.system(size: size * 0.38, weight: .semibold))
            case .group: Image(systemName: "person.3.fill").font(.system(size: size * 0.32))
            case .everybody: Image(systemName: "megaphone.fill").font(.system(size: size * 0.38))
            }
        }
        .foregroundStyle(.white)
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }

    private var color: Color {
        if kind == .everybody { return .dusk }
        let number = Int(id.prefix(2), radix: 16) ?? 0
        return Color(hex: Self.colors[number % Self.colors.count])
    }

    private var initials: String {
        let letters = name.split(separator: " ").prefix(2).compactMap(\.first)
        return letters.isEmpty ? "?" : String(letters).uppercased()
    }
}

/// A name with a green shield if the user checked the person's key.
struct NameLabel: View {
    let name: String
    let verified: Bool

    var body: some View {
        HStack(spacing: 4) {
            Text(name.isEmpty ? String(localized: "No name") : name).lineLimit(1)
            if verified {
                Image(systemName: "checkmark.shield.fill")
                    .font(.caption).foregroundStyle(Color.starboard)
                    .accessibilityLabel("Verified")
                    // Apple's check marks say "selected" too. That is wrong here.
                    .accessibilityRemoveTraits(.isSelected)
            }
        }
    }
}
