import SwiftUI

/// The mark of Flare: a signal flare that bends into an "f". Made by scripts/make-graphics.py.
struct FlareMark: View {
    var size: CGFloat = 160

    var body: some View {
        Image("Mark").resizable().frame(width: size, height: size).accessibilityHidden(true)
    }
}
