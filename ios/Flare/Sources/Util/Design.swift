import SwiftUI
import UIKit

/// The look of Flare: a signal flare over the sea at night. The Android app uses
/// the same colours (ui/theme/FlareTheme.kt).
extension Color {
    /// The sky and the sea of the horizon. The same in light and dark mode.
    static let night = Color(hex: 0x10172B)
    static let nightSea = Color(hex: 0x0A0F1E)
    static let dusk = Color(hex: 0x34305E)

    static let flare = Color(hex: 0xFF6B35)
    /// Flare orange for small text: dark enough to read on a light screen.
    static let flareText = Color(light: 0xBF3F0E, dark: 0xFF8F66)
    static let glow = Color(hex: 0xFFC857)
    /// Ship lights: green on one side, red on the other.
    static let starboard = Color(light: 0x0E7C6B, dark: 0x3FCFB4)
    static let port = Color(light: 0xC0303A, dark: 0xFF7A80)

    static let page = Color(light: 0xEEF1F7, dark: 0x0C1222)
    static let card = Color(light: 0xFFFFFF, dark: 0x182138)
    static let field = Color(light: 0xE1E6F0, dark: 0x232E4A)

    init(hex: UInt32) {
        self.init(UIColor(hex: hex))
    }

    init(light: UInt32, dark: UInt32) {
        self.init(UIColor { UIColor(hex: $0.userInterfaceStyle == .dark ? dark : light) })
    }
}

private extension UIColor {
    convenience init(hex: UInt32) {
        let part = { (shift: UInt32) in CGFloat((hex >> shift) & 0xFF) / 255 }
        self.init(red: part(16), green: part(8), blue: part(0), alpha: 1)
    }
}

extension View {
    /// Wide, heavy letters for the few large titles.
    func display(_ style: Font.TextStyle = .largeTitle) -> some View {
        font(.system(style).weight(.heavy)).fontWidth(.expanded)
    }

    func cardStyle() -> some View {
        padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Color.card, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
    }

    /// Lists on the page colour, with cards.
    func pageStyle() -> some View {
        scrollContentBackground(.hidden).background(Color.page.ignoresSafeArea())
    }
}

struct MainButtonStyle: ButtonStyle {
    @Environment(\.isEnabled) private var enabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.headline)
            .frame(maxWidth: .infinity, minHeight: 52)
            // Dark text: white on this orange is too hard to read.
            .foregroundStyle(Color.night)
            .background(Color.flare, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
            .opacity(enabled ? 1 : 0.4)
            .scaleEffect(configuration.isPressed ? 0.98 : 1)
            .animation(.easeOut(duration: 0.12), value: configuration.isPressed)
    }
}

struct QuietButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.headline)
            .frame(maxWidth: .infinity, minHeight: 52)
            .foregroundStyle(.primary)
            .background(Color.field, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
            .opacity(configuration.isPressed ? 0.7 : 1)
    }
}
