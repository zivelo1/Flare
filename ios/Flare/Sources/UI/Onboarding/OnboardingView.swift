import SwiftUI

/// Three steps: what Flare does, what it cannot do, and your name.
struct OnboardingView: View {
    @EnvironmentObject private var model: AppModel
    @State private var step = 0
    @State private var name = ""
    @State private var saving = false

    private static let largestPicture: CGFloat = 260
    /// Small enough that a small phone shows the field above the keyboard.
    private static let pictureShare: CGFloat = 0.4

    var body: some View {
        VStack(spacing: 20) {
            GeometryReader { space in
                ScrollView {
                    VStack(alignment: .leading, spacing: 20) {
                        HorizonView(
                            phones: step * 3, height: min(Self.largestPicture, space.size.height * Self.pictureShare),
                            decoration: true)
                            .animation(.easeInOut, value: step)
                        switch step {
                        case 0:
                            page("Messages without internet",
                                 "Flare sends your message from phone to phone with Bluetooth. No mobile network, no Wi-Fi, no account.")
                        case 1:
                            page("Know the limits",
                                 "Others cannot read your messages. But a message arrives only if phones come near each other. And somebody close to you can see that your phone uses Flare.")
                        default:
                            page("What is your name?", "People you add see it. It can be any name.")
                            TextField("Name", text: $name).font(.title3).padding(16)
                                .background(Color.card, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                                .submitLabel(.done)
                                .onSubmit(next)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            Button(step < 2 ? "Next" : "Start", action: next)
                .buttonStyle(MainButtonStyle())
                .disabled(!canGoOn)
        }
        .padding(20)
        .background(Color.page.ignoresSafeArea())
    }

    private var canGoOn: Bool {
        !saving && (step < 2 || !name.trimmingCharacters(in: .whitespaces).isEmpty)
    }

    private func next() {
        guard canGoOn else { return }
        if step < 2 { step += 1 } else { finish() }
    }

    private func page(_ title: LocalizedStringKey, _ text: LocalizedStringKey) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title).display(.title)
            Text(text).font(.body).foregroundStyle(.secondary)
        }
    }

    private func finish() {
        saving = true
        Notifications.askOnce()
        Task {
            await model.finishWelcome(name: name)
            saving = false
        }
    }
}
