import SwiftUI

/// iOS also starts Flare without a screen, when a phone that it knows comes near.
/// Then the radio must be ready before iOS asks for it.
final class AppDelegate: NSObject, UIApplicationDelegate {
    @MainActor let model = AppModel()

    func application(
        _: UIApplication, didFinishLaunchingWithOptions _: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        model.open()
        return true
    }
}

@main
struct FlareApp: App {
    @UIApplicationDelegateAdaptor private var delegate: AppDelegate

    var body: some Scene {
        WindowGroup { RootView().environmentObject(delegate.model) }
    }
}

struct RootView: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.scenePhase) private var scenePhase
    @State private var cover = CoverWindow()

    var body: some View {
        ZStack {
            Color.page.ignoresSafeArea()
            content
        }
        .tint(.flareText)
        .onOpenURL { model.store?.openInvite($0.absoluteString) }
        .onChange(of: scenePhase) { phase in
            // iOS takes a picture of the app for the app switcher. The cover
            // keeps the messages out of that picture.
            if phase == .active { cover.hide() } else if model.phase == .ready { cover.show() }
            model.store?.setBackground(phase == .background)
            switch phase {
            case .background:
                model.lockNow()
            case .active:
                if model.phase == .opening { model.open() }
                Notifications.clear()
            default:
                break
            }
        }
    }

    @ViewBuilder private var content: some View {
        switch model.phase {
        case .opening:
            PrivacyCover()
        case .oldData:
            DataProblemView(problem: nil)
        case let .broken(problem):
            DataProblemView(problem: problem)
        case .welcome:
            OnboardingView()
        case .ready:
            if model.locked {
                LockScreenView()
            } else if let store = model.store {
                MainTabView().environmentObject(store)
            }
        }
    }
}

/// A window over the whole app, also over open sheets.
@MainActor
final class CoverWindow {
    private var window: UIWindow?

    func show() {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        guard window == nil, let scene = scenes.first else { return }
        let window = UIWindow(windowScene: scene)
        window.windowLevel = .alert + 1
        window.rootViewController = UIHostingController(rootView: PrivacyCover())
        window.isHidden = false
        self.window = window
    }

    func hide() {
        window = nil
    }
}

struct PrivacyCover: View {
    var body: some View {
        LinearGradient(colors: [.night, .dusk], startPoint: .top, endPoint: .bottom)
            .overlay(FlareMark())
            .ignoresSafeArea()
    }
}

/// The data cannot be opened. The user decides what happens; the app never
/// deletes anything alone.
struct DataProblemView: View {
    /// Nil: the data is from a version before 2.0.
    let problem: String?
    @EnvironmentObject private var model: AppModel
    @State private var asks = false

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Spacer()
            if let problem {
                Text("Flare cannot open your data").display(.title)
                Text("The key or the file is damaged, or the data comes from another phone.")
                Text(problem).font(.footnote.monospaced()).foregroundStyle(.secondary)
            } else {
                Text("Flare is new inside").display(.title)
                Text("Version 2 has new encryption. It cannot read messages and contacts of the old version, and it cannot talk to old versions.")
                Text("To start, erase the old data. Then add your contacts again.")
            }
            Spacer()
            if problem != nil {
                Button("Try again") { model.open() }.buttonStyle(MainButtonStyle())
            }
            Button("Erase and start new", role: .destructive) { asks = true }
                .buttonStyle(QuietButtonStyle())
        }
        .padding(24)
        .alert("Erase all Flare data on this phone?", isPresented: $asks) {
            Button("Erase everything", role: .destructive) { model.eraseEverything() }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("Messages, contacts and your identity are deleted. You cannot undo this.")
        }
    }
}
