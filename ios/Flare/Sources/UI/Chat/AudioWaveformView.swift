import SwiftUI

/// The loudness of a recording, newest on the right. Levels go from 0 to 1.
struct AudioWaveformView: View {
    let levels: [CGFloat]

    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array(shown.enumerated()), id: \.offset) { _, level in
                Capsule().fill(Color.flare).frame(width: 3, height: 4 + level * 24)
            }
        }
        .accessibilityHidden(true)
    }

    private var shown: [CGFloat] {
        let missing = max(0, Constants.waveformBars - levels.count)
        return Array(repeating: 0, count: missing) + levels.suffix(Constants.waveformBars)
    }
}
