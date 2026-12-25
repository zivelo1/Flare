import AVFoundation
import SwiftUI

/// Tap to start, tap to send. A bar with "Delete" shows while it records.
struct VoiceRecordButton: View {
    let done: (Data) -> Void
    @StateObject private var recorder = VoiceRecorder()
    @State private var noAccess = false
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        Button {
            Task { noAccess = await !recorder.start() }
        } label: {
            Image(systemName: "mic.fill").frame(width: 40, height: 40)
        }
        .foregroundStyle(.secondary)
        .accessibilityLabel("Record a voice message")
        .fullScreenCover(isPresented: .constant(recorder.recording)) {
            // Also when the app locks: a recording must not go on unseen.
            recordingScreen.onDisappear { recorder.cancel() }
        }
        .onChange(of: scenePhase) { if $0 == .background { recorder.cancel() } }
        .alert("Flare cannot use the microphone. Allow it in the phone's settings.", isPresented: $noAccess) {
            SettingsButton()
            Button("Cancel", role: .cancel) {}
        }
    }

    private var recordingScreen: some View {
        VStack(spacing: 28) {
            Spacer()
            AudioWaveformView(levels: recorder.levels).scaleEffect(2).frame(height: 70)
            Text(Duration.seconds(recorder.seconds), format: .time(pattern: .minuteSecond))
                .font(.largeTitle.monospacedDigit().weight(.semibold))
            Text("Up to \(Int(Constants.voiceMaxSeconds)) seconds").foregroundStyle(.secondary)
            Spacer()
            Button("Send") { if let data = recorder.finish() { done(data) } }.buttonStyle(MainButtonStyle())
            Button("Delete") { recorder.cancel() }.buttonStyle(QuietButtonStyle())
        }
        .padding(24)
        .background(Color.page.ignoresSafeArea())
    }
}

struct SettingsButton: View {
    @Environment(\.openURL) private var openURL

    var body: some View {
        Button("Open settings") {
            if let settings = URL(string: UIApplication.openSettingsURLString) { openURL(settings) }
        }
    }
}

@MainActor
final class VoiceRecorder: ObservableObject {
    @Published private(set) var recording = false
    @Published private(set) var levels: [CGFloat] = []
    @Published private(set) var seconds: TimeInterval = 0
    private var recorder: AVAudioRecorder?
    private var timer: Timer?

    private static let settings: [String: Any] = [
        AVFormatIDKey: Int(kAudioFormatMPEG4AAC),
        AVSampleRateKey: Constants.voiceSampleRate,
        AVNumberOfChannelsKey: 1,
        AVEncoderBitRateKey: Constants.voiceBitRate,
    ]

    /// False if the user did not allow the microphone.
    func start() async -> Bool {
        let session = AVAudioSession.sharedInstance()
        let allowed = await withCheckedContinuation { answer in
            session.requestRecordPermission { answer.resume(returning: $0) }
        }
        guard allowed else { return false }
        let file = FileManager.default.temporaryDirectory
            .appendingPathComponent(UUID().uuidString).appendingPathExtension("m4a")
        do {
            try session.setCategory(.playAndRecord, options: .defaultToSpeaker)
            try session.setActive(true)
            let recorder = try AVAudioRecorder(url: file, settings: Self.settings)
            recorder.isMeteringEnabled = true
            // iOS stops alone at the limit; the user can still send it.
            recording = recorder.record(forDuration: Constants.voiceMaxSeconds)
            self.recorder = recorder
        } catch {
            cancel()
            return true
        }
        (levels, seconds) = ([], 0)
        timer = Timer.scheduledTimer(withTimeInterval: 0.08, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.measure() }
        }
        return true
    }

    private func measure() {
        guard let recorder, recorder.isRecording else { return }
        recorder.updateMeters()
        seconds = recorder.currentTime
        // From silence (-50 dB) to loud (0 dB).
        levels.append(CGFloat(max(0, (recorder.averagePower(forChannel: 0) + 50) / 50)))
        levels = levels.suffix(Constants.waveformBars)
    }

    /// The recording, or nil if it is too short.
    func finish() -> Data? {
        let long = seconds >= Constants.voiceMinSeconds
        recorder?.stop()
        let data = recorder.flatMap { try? Data(contentsOf: $0.url) }
        cancel()
        return long ? data : nil
    }

    /// Stops, and deletes the file: it is not encrypted.
    func cancel() {
        guard let recorder else { return }
        timer?.invalidate()
        recorder.stop()
        recorder.deleteRecording()
        self.recorder = nil
        recording = false
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }
}
