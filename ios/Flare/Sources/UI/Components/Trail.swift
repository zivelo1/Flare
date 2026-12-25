import SwiftUI

/// The way of a message, as light: a dot is a phone, the line is the way.
///
/// `○` waits here, `●─` left this phone, `●─●` arrived, and it glows when read.
struct Trail: View {
    let status: MessageStatus
    var color: Color = .secondary

    var body: some View {
        HStack(spacing: 2) {
            switch status {
            case .waiting:
                dot(filled: false)
            case .sent:
                dot(filled: true)
                line
            case .delivered:
                dot(filled: true)
                line
                dot(filled: true)
            case .read:
                dot(filled: true)
                line
                dot(filled: true).shadow(color: .glow, radius: 3)
            case .failed:
                Image(systemName: "exclamationmark.triangle.fill").font(.caption2)
            }
        }
        .foregroundStyle(tint)
        .accessibilityElement()
        .accessibilityLabel(status.title)
    }

    private var tint: Color {
        switch status {
        case .read: return .glow
        case .failed: return .port
        default: return color
        }
    }

    private func dot(filled: Bool) -> some View {
        Circle().strokeBorder(lineWidth: filled ? 3 : 1.3).frame(width: 6, height: 6)
    }

    private var line: some View {
        Capsule().frame(width: 9, height: 1.5)
    }
}

extension MessageStatus {
    var title: LocalizedStringKey {
        switch self {
        case .waiting: return "Waits for a phone in range"
        case .sent: return "On its way"
        case .delivered: return "Arrived"
        case .read: return "Read"
        case .failed: return "Did not arrive in 7 days"
        }
    }
}
