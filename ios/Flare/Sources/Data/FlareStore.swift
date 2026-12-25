import Foundation
import SwiftUI
import UIKit

/// The core protects itself with a lock, so all threads may use it.
extension FlareNode: @unchecked Sendable {}

/// What the screens show. All calls to the core run on one background queue;
/// the results come back to the main thread.
@MainActor
final class FlareStore: ObservableObject {
    @Published private(set) var name = ""
    @Published private(set) var conversations: [Conversation] = []
    @Published private(set) var contacts: [Contact] = []
    @Published private(set) var requests: [Contact] = []
    @Published private(set) var groups: [GroupInfo] = []
    @Published private(set) var searches: [Search] = []
    @Published private(set) var stats = MeshStats(
        neighbours: 0, carriedPackets: 0, carriedBytes: 0, undelivered: 0, refusedPackets: 0,
        clockMayBeWrong: false)
    /// Why Bluetooth cannot reach others now.
    @Published private var bluetoothProblem: RadioProblem?
    /// The problem to show. A phone without Bluetooth can still reach others by
    /// Wi-Fi. Then "cannot send messages" is not true.
    var problem: RadioProblem? {
        bluetoothProblem == .missing && stats.neighbours > 0 ? nil : bluetoothProblem
    }
    /// Changes when a screen should read its messages again.
    @Published private(set) var revision = 0
    /// A short text at the bottom of the screen.
    @Published var notice: String?
    /// An invite that was opened from outside the app. The user must confirm it.
    @Published var openedInvite: OpenedInvite?
    /// The chat that the app must show now, after the user added a person or made a group.
    @Published var chatToOpen: String?

    struct OpenedInvite: Identifiable {
        let link: String
        let preview: InvitePreview
        var id: String { preview.id }
    }

    let node: FlareNode
    private var mesh: MeshService!
    private let queue = DispatchQueue(label: "com.flare.mesh.store", qos: .userInitiated)
    private var refreshing = false
    private var refreshAgain = false
    /// The conversation on the screen. It gets no notification.
    var visibleConversation: String?

    init(node: FlareNode) {
        self.node = node
        mesh = MeshService(
            node: node,
            changed: { [weak self] in Task { @MainActor in self?.refresh() } },
            failure: { [weak self] error in Task { @MainActor in self?.show(error) } },
            problem: { [weak self] problem in Task { @MainActor in self?.bluetoothProblem = problem } })
        node.setBatterySaver(on: UserDefaults.standard.bool(forKey: Constants.settingBatterySaver))
        UIDevice.current.isBatteryMonitoringEnabled = true
    }

    func start() {
        mesh.start(background: UIApplication.shared.applicationState == .background)
        refresh()
    }

    func setBackground(_ background: Bool) {
        mesh.setBackground(background)
    }

    /// Stops all work. After this nothing uses the database.
    func stop() {
        mesh.stop()
        queue.sync {}
    }

    // MARK: Reading

    private struct Snapshot {
        let name: String
        let conversations: [Conversation]
        let contacts: [Contact]
        let requests: [Contact]
        let groups: [GroupInfo]
        let searches: [Search]
        let stats: MeshStats
        let events: [FlareEvent]
    }

    /// Reads everything again. Many calls at once become one or two reads.
    func refresh() {
        guard !refreshing else {
            refreshAgain = true
            return
        }
        refreshing = true
        let level = UIDevice.current.batteryLevel
        if level >= 0 { node.setBattery(percent: UInt8(level * 100)) }
        Task {
            if let new = await run({ node in
                Snapshot(
                    name: try node.myName(), conversations: try node.conversations(),
                    contacts: try node.contacts(), requests: try node.contactRequests(),
                    groups: try node.groups(), searches: node.searches(),
                    stats: try node.stats(), events: node.takeEvents())
            }) {
                publish(new)
            }
            refreshing = false
            if refreshAgain {
                refreshAgain = false
                refresh()
            }
        }
    }

    private func publish(_ new: Snapshot) {
        name = new.name
        if conversations != new.conversations || !new.events.isEmpty {
            conversations = new.conversations
            revision += 1
        }
        if contacts != new.contacts { contacts = new.contacts }
        if requests != new.requests { requests = new.requests }
        if groups != new.groups { groups = new.groups }
        if searches != new.searches { searches = new.searches }
        if stats != new.stats { stats = new.stats }
        new.events.forEach(handle)
    }

    private func handle(_ event: FlareEvent) {
        switch event {
        case let .messageReceived(conversation, _):
            // Every phone can write to everybody nearby. That must not make others ring.
            if conversation != broadcastConversation(),
               conversation != visibleConversation || UIApplication.shared.applicationState != .active {
                Notifications.newMessage()
            }
        case .contactRequest:
            Notifications.newRequest()
        case let .searchMatched(_, contact):
            let found = contacts.first { $0.id == contact }?.name ?? ""
            notice = String(localized: "Found \(found)")
        case .searchEnded:
            notice = String(localized: "A search ended without a match.")
        case let .contactReady(contact):
            // The phone that shows its code sees nothing else when the other one scans it.
            guard let name = contacts.first(where: { $0.id == contact })?.name else { return }
            notice = String(localized: "You can write to \(name) now.")
        case .statusChanged, .groupChanged:
            break
        }
    }

    func messages(in conversation: String) async -> [ChatMessage]? {
        await run { try $0.messages(conversationId: conversation) }
    }

    /// The photo or the sound of one message. The list of messages has none.
    func media(_ message: String) async -> Data? {
        await run { try $0.message(id: message).data }
    }

    // MARK: Doing

    /// Runs one call to the core. Errors are shown to the user.
    func run<T>(_ work: @escaping (FlareNode) throws -> T) async -> T? {
        let node = node
        let result: Result<T, Error> = await withCheckedContinuation { done in
            queue.async { done.resume(returning: Result { try work(node) }) }
        }
        switch result {
        case let .success(value):
            return value
        case let .failure(error):
            show(error)
            return nil
        }
    }

    /// Like `run`, for something that changes data: sends it and updates the screens.
    @discardableResult
    func act<T>(_ work: @escaping (FlareNode) throws -> T) async -> T? {
        let value = await run(work)
        mesh.pump()
        refresh()
        return value
    }

    func openInvite(_ link: String) {
        Task {
            if let preview = await run({ try $0.previewInvite(link: link) }) {
                openedInvite = OpenedInvite(link: link, preview: preview)
            }
        }
    }

    func setBatterySaver(_ on: Bool) {
        node.setBatterySaver(on: on)
    }

    private func show(_ error: Error) {
        switch error as? FlareError {
        case .InvalidData:
            notice = String(localized: "This is not a Flare invite, or it was changed. Ask for a new one.")
        case let .Rejected(reason):
            notice = Self.explain(reason)
        case .Storage, .DatabaseLocked:
            notice = String(localized: "The phone could not save this. Check that it has free space.")
        case .Crypto, nil:
            notice = String(localized: "That did not work. Try again.")
        }
    }

    private static func explain(_ reason: String) -> String {
        switch reason {
        case "this is your own invite": return String(localized: "This is your own invite.")
        case "the two phone numbers are the same": return String(localized: "The two phone numbers are the same.")
        case "the phone number is too short": return String(localized: "The phone number is too short.")
        case "too many searches are running": return String(localized: "Too many searches are running. Stop one first.")
        case "the group is too large": return String(localized: "The group is too large.")
        case "the message is too long": return String(localized: "The message is too long. Send it in two parts.")
        // The screens do not offer the other ones.
        default: return String(localized: "That did not work. Try again.")
        }
    }
}
