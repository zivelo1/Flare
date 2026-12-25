import Combine
import LocalAuthentication
import SwiftUI

struct LockScreenView: View {
    @EnvironmentObject private var model: AppModel
    @State private var code = ""
    @State private var message = ""
    @State private var checking = false
    @State private var wait: TimeInterval = 0
    @FocusState private var typing: Bool
    private let clock = Timer.publish(every: 1, on: .main, in: .common).autoconnect()

    var body: some View {
        VStack(spacing: 20) {
            Spacer()
            FlareMark(size: 170)
            SecureField("Code", text: $code)
                .accessibilityLabel("Code")
                .textContentType(.oneTimeCode)
                .multilineTextAlignment(.center).font(.title2)
                .padding(16)
                .background(.white.opacity(0.12), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                .focused($typing)
                .onSubmit(enter)
            Text(waitText ?? message).font(.subheadline).foregroundStyle(Color.glow)
                .frame(minHeight: 22)
            Button(checking ? "Checking…" : "Open", action: enter)
                .buttonStyle(MainButtonStyle())
                .disabled(code.isEmpty || checking)
            if model.lock?.biometrics == true {
                Button("Use fingerprint or face", action: scan).padding(.top, 4)
            }
            Spacer()
        }
        .foregroundStyle(.white)
        .padding(28)
        .background(LinearGradient(colors: [.night, .dusk], startPoint: .top, endPoint: .bottom).ignoresSafeArea())
        .environment(\.colorScheme, .dark)
        .onReceive(clock) { _ in wait = model.lock?.wait ?? 0 }
        .onAppear {
            wait = model.lock?.wait ?? 0
            if model.lock?.biometrics == true { scan() } else { typing = true }
        }
    }

    private var waitText: String? {
        guard wait > 0 else { return nil }
        return String(localized: "Too many wrong codes. Wait \(Int(wait) + 1) seconds.")
    }

    private func enter() {
        guard !code.isEmpty, !checking else { return }
        checking = true
        let entered = code
        code = ""
        Task {
            let answer = await model.enter(entered)
            checking = false
            wait = model.lock?.wait ?? 0
            // Ready for the next try without a tap on the field.
            typing = true
            switch answer {
            case .wrong: message = String(localized: "Wrong code.")
            case nil: message = String(localized: "That did not work. Try again.")
            case .unlock, .erase: break
            }
        }
    }

    private func scan() {
        let context = LAContext()
        // No fallback to the phone's own code: the lock has its own codes.
        context.localizedFallbackTitle = ""
        guard context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil) else { return }
        Task {
            let reason = String(localized: "Open Flare")
            if (try? await context.evaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, localizedReason: reason)) == true {
                model.unlock()
            }
        }
    }
}
