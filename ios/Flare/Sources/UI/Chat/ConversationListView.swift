import SwiftUI

struct ConversationListView: View {
    @EnvironmentObject private var store: FlareStore
    @State private var newGroup = false
    @State private var addPerson = false

    var body: some View {
        List {
            // One thing at a time: "no phone in range" says nothing while the
            // user must first allow or switch on something.
            if store.problem == nil || store.stats.neighbours > 0 {
                // A section of its own: so the list below gets round corners.
                Section {
                    HorizonView(phones: Int(store.stats.neighbours))
                        .listRowInsets(EdgeInsets())
                        .listRowBackground(Color.clear)
                }
            }

            if let problem = store.problem {
                Section { ProblemCard(problem: problem).padding(.vertical, 8) }
                    .listRowBackground(Color.card)
            } else if store.stats.clockMayBeWrong {
                Section { ClockCard().padding(.vertical, 8) }
                    .listRowBackground(Color.card)
            }

            if !store.requests.isEmpty {
                Section {
                    NavigationLink(value: Route.requests) {
                        Label("\(store.requests.count) people want to add you", systemImage: "person.badge.plus")
                            .font(.subheadline.weight(.semibold)).foregroundStyle(Color.flareText)
                    }
                }
                .listRowBackground(Color.card)
            }

            if chats.isEmpty {
                Section {
                    VStack(alignment: .leading, spacing: 12) {
                        Text("Add the first person").font(.headline)
                        Text("Meet, and scan the code on their phone. Then both of you can write without internet.")
                            .font(.subheadline).foregroundStyle(.secondary)
                        Button("Add a person") { addPerson = true }.buttonStyle(MainButtonStyle())
                    }
                    .padding(.vertical, 12)
                }
                .listRowBackground(Color.card)
            }

            Section {
                NavigationLink(value: Route.chat(everybody.id)) { ConversationRow(conversation: everybody) }
                ForEach(chats, id: \.id) { chat in
                    NavigationLink(value: Route.chat(chat.id)) { ConversationRow(conversation: chat) }
                }
            }
            .listRowBackground(Color.card)
        }
        .listStyle(.insetGrouped)
        .pageStyle()
        .navigationTitle("Chats")
        .navigationDestination(for: Route.self) { $0.screen }
        .toolbar {
            ToolbarItem(placement: .topBarLeading) {
                NavigationLink(value: Route.settings) { Image(systemName: "gearshape") }
                    .accessibilityLabel("Settings")
            }
            ToolbarItem(placement: .topBarTrailing) {
                Menu {
                    Button { addPerson = true } label: { Label("Add a person", systemImage: "person.badge.plus") }
                    Button { newGroup = true } label: { Label("New group", systemImage: "person.3") }
                } label: { Image(systemName: "plus") }
                    .accessibilityLabel("New")
            }
        }
        .sheet(isPresented: $newGroup) { CreateGroupView() }
        .sheet(isPresented: $addPerson) { FindContactView() }
    }

    private var chats: [Conversation] {
        store.conversations.filter { $0.kind != .broadcast }
    }

    /// Always in the list, also before the first public message.
    private var everybody: Conversation {
        store.conversations.first { $0.kind == .broadcast } ?? Conversation(
            id: broadcastConversation(), kind: .broadcast, title: "", verified: false,
            ready: true, unread: 0, lastMessage: nil)
    }
}

/// Every screen that a list can open.
enum Route: Hashable {
    case chat(String), person(String), group(String), requests, settings, lock

    @MainActor @ViewBuilder var screen: some View {
        switch self {
        case let .chat(id): ChatView(conversationId: id)
        case let .person(id): ContactDetailView(id: id)
        case let .group(id): GroupView(id: id)
        case .requests: RequestsView()
        case .settings: SettingsView()
        case .lock: DestructionCodeSetupView()
        }
    }
}

private struct ConversationRow: View {
    let conversation: Conversation

    var body: some View {
        HStack(spacing: 12) {
            Avatar(id: conversation.id, name: conversation.title, kind: conversation.kind.avatar)
            VStack(alignment: .leading, spacing: 3) {
                HStack {
                    NameLabel(name: conversation.shownTitle, verified: conversation.verified).font(.headline)
                    Spacer()
                    if let last = conversation.lastMessage {
                        Text(last.shortTime).font(.caption).foregroundStyle(.secondary)
                    }
                }
                HStack {
                    Text(preview).font(.subheadline).foregroundStyle(.secondary).lineLimit(1)
                    Spacer()
                    if conversation.unread > 0 {
                        Text(verbatim: "\(conversation.unread)")
                            .font(.caption.weight(.bold)).foregroundStyle(Color.night)
                            .padding(.horizontal, 7).padding(.vertical, 2)
                            .background(Color.flare, in: Capsule())
                            .accessibilityLabel("New message").accessibilityValue(Text(verbatim: "\(conversation.unread)"))
                    } else if let status = conversation.lastMessage?.status {
                        Trail(status: status)
                    }
                }
            }
        }
        .padding(.vertical, 4)
        // iOS starts the line below at the first text, which is the letter in the picture.
        .alignmentGuide(.listRowSeparatorLeading) { _ in Avatar.standardSize + 12 }
    }

    private var preview: String {
        guard let last = conversation.lastMessage else {
            switch conversation.kind {
            case .broadcast: return String(localized: "Public: everybody can read this")
            case .direct where !conversation.ready: return String(localized: "Come near each other once to start")
            default: return String(localized: "No messages yet")
            }
        }
        if conversation.kind != .direct, !last.outgoing { return "\(isolated(last.senderName)): \(isolated(last.preview))" }
        return isolated(last.preview)
    }

    /// Keeps the direction of a foreign text to itself. Without this, the "?" of
    /// an English message stands on the wrong side in the Hebrew app.
    private func isolated(_ text: String) -> String { "\u{2068}\(text)\u{2069}" }
}

extension ConversationKind {
    var avatar: Avatar.Kind {
        switch self {
        case .direct: return .person
        case .group: return .group
        case .broadcast: return .everybody
        }
    }
}

extension Conversation {
    var shownTitle: String {
        kind == .broadcast ? String(localized: "Everybody nearby") : title
    }
}

extension ChatMessage {
    var date: Date { Date(timeIntervalSince1970: Double(sentAtMs) / 1000) }

    var preview: String {
        switch kind {
        case .text: return text
        case .voice: return String(localized: "Voice message")
        case .image: return String(localized: "Photo")
        }
    }

    var shortTime: String {
        Calendar.current.isDateInToday(date)
            ? date.formatted(date: .omitted, time: .shortened)
            : date.formatted(.dateTime.day().month(.abbreviated))
    }
}
