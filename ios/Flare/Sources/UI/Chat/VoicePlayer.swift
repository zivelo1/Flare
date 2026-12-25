import AVFoundation
import SwiftUI

/// Plays a voice message. The app opens the sound only when the user taps: a file
/// from another phone may be made to harm this one.
struct VoicePlayer: View {
    let id: String
    @EnvironmentObject private var store: FlareStore
    @StateObject private var model = Model()

    var body: some View {
        HStack(spacing: 10) {
            Button { Task { await toggle() } } label: {
                Image(systemName: model.playing ? "stop.fill" : "play.fill").frame(width: 32, height: 32)
            }
            .accessibilityLabel(model.playing ? "Stop" : "Play voice message")
            VStack(alignment: .leading, spacing: 6) {
                Text("Voice message").font(.subheadline)
                ProgressView(value: model.progress).tint(.flare)
            }
            .frame(width: 140)
        }
        .onDisappear { model.stop() }
    }

    private func toggle() async {
        if model.playing {
            model.stop()
        } else if let data = await store.media(id), !model.play(data) {
            store.notice = String(localized: "This voice message is damaged.")
        }
    }

    @MainActor final class Model: NSObject, ObservableObject, AVAudioPlayerDelegate {
        @Published private(set) var playing = false
        @Published private(set) var progress = 0.0
        private var player: AVAudioPlayer?
        private var timer: Timer?

        /// False if the recording is damaged.
        func play(_ data: Data) -> Bool {
            do {
                try AVAudioSession.sharedInstance().setCategory(.playback)
                try AVAudioSession.sharedInstance().setActive(true)
                let player = try AVAudioPlayer(data: data)
                player.delegate = self
                playing = player.play()
                self.player = player
            } catch {
                stop()
                return false
            }
            timer = Timer.scheduledTimer(withTimeInterval: 0.1, repeats: true) { [weak self] _ in
                MainActor.assumeIsolated {
                    guard let self, let player = self.player, player.duration > 0 else { return }
                    self.progress = min(1, player.currentTime / player.duration)
                }
            }
            return true
        }

        func stop() {
            timer?.invalidate()
            player?.stop()
            player = nil
            playing = false
            progress = 0
        }

        nonisolated func audioPlayerDidFinishPlaying(_ player: AVAudioPlayer, successfully flag: Bool) {
            Task { @MainActor in self.stop() }
        }
    }
}
