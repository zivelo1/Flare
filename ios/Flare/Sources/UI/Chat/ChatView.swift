import SwiftUI
import UniformTypeIdentifiers

struct ChatView: View {
    let conversationId: String
    @EnvironmentObject private var store: FlareStore
    @AppStorage(Constants.settingReadReceipts) private var readReceipts = false
    @Environment(\.scenePhase) private var scenePhase
    @State private var messages: [ChatMessage] = []
    @State private var draft = ""

    var body: some View {
        ScrollViewReader { scroll in
            ScrollView {
                LazyVStack(spacing: 6) {
                    banner
                    ForEach(messages, id: \.id) { message in
                        MessageBubble(
                            message: message, showSender: kind != .direct,
                            explain: message.id == messages.last(where: \.outgoing)?.id,
                            // A photo needs more space than its empty frame.
                            photoLoaded: {
                                if message.id == messages.last?.id { scroll.scrollTo(message.id, anchor: .bottom) }
                            })
                    }
                }
                .padding(.horizontal, 12).padding(.vertical, 8)
            }
            .scrollDismissesKeyboard(.interactively)
            .onChange(of: messages.last?.id) { last in
                if let last { withAnimation(.easeOut(duration: 0.2)) { scroll.scrollTo(last, anchor: .bottom) } }
            }
        }
        .background(Color.page.ignoresSafeArea())
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if canWrite {
                MessageBar(draft: $draft, allowsMedia: kind != .broadcast, sendText: sendText, sendMedia: sendMedia)
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { ToolbarItem(placement: .principal) { title } }
        .toolbar(.hidden, for: .tabBar)
        .onAppear { store.visibleConversation = conversationId }
        .onDisappear { store.visibleConversation = nil }
        .task(id: Reload(revision: store.revision, active: scenePhase == .active)) { await load() }
    }

    private struct Reload: Equatable {
        let revision: Int
        let active: Bool
    }

    private var conversation: Conversation? {
        store.conversations.first { $0.id == conversationId }
    }

    private var kind: ConversationKind {
        conversationId == broadcastConversation() ? .broadcast : conversation?.kind ?? .direct
    }

    /// The page of a deleted chat closes. Until then it must not promise anything.
    private var isDeleted: Bool { kind != .broadcast && conversation == nil }

    private var canWrite: Bool {
        !isDeleted && (kind != .group || conversation?.ready == true)
    }

    private func load() async {
        guard let new = await store.messages(in: conversationId) else { return }
        messages = new
        // Read means: the user can see it now.
        guard scenePhase == .active, new.contains(where: { !$0.outgoing && !$0.isRead }) else { return }
        await store.act { [readReceipts] in
            try $0.markRead(conversationId: conversationId, tellSenders: readReceipts)
        }
    }

    private func sendText() {
        let text = draft
        draft = ""
        Task {
            // Give the text back if it could not be stored.
            if await store.act({ try $0.sendText(conversationId: conversationId, text: text) }) == nil { draft = text }
        }
    }

    private func sendMedia(_ data: Data, _ type: MediaType) {
        Task { await store.act { try $0.sendMedia(conversationId: conversationId, kind: type, data: data) } }
    }

    // MARK: Parts

    @ViewBuilder private var title: some View {
        let label = NameLabel(
            name: conversation?.shownTitle ?? (kind == .broadcast ? String(localized: "Everybody nearby") : ""),
            verified: conversation?.verified ?? false
        ).font(.headline)
        switch kind {
        case .direct: NavigationLink(value: Route.person(conversationId)) { label }.buttonStyle(.plain)
        case .group: NavigationLink(value: Route.group(conversationId)) { label }.buttonStyle(.plain)
        case .broadcast: label
        }
    }

    @ViewBuilder private var banner: some View {
        switch kind {
        case .broadcast:
            note("megaphone.fill", "Public and not encrypted. Phones carry it for 24 hours, so people far away can read it too. It shows your name and your Flare ID. Do not write anything private.", .port)
        case .group where !canWrite:
            note("person.3.fill", "You are not in this group any more.", .secondary)
        case .direct where conversation?.ready == false:
            note("key.fill", "Your phones do not know each other yet. Messages wait here until you come near each other, or until other phones help.", .secondary)
        case .direct where conversation?.verified == false:
            NavigationLink(value: Route.person(conversationId)) {
                note("checkmark.shield", "Encrypted. Compare the safety number to be sure who this is.", .secondary)
            }
            .buttonStyle(.plain)
        default:
            if messages.isEmpty, !isDeleted {
                note("lock.fill", "Only you and the people in this chat can read the messages.", .secondary)
            }
        }
    }

    private func note(_ icon: String, _ text: LocalizedStringKey, _ color: Color) -> some View {
        Label(text, systemImage: icon)
            .font(.footnote).foregroundStyle(color)
            .padding(12).frame(maxWidth: .infinity, alignment: .leading)
            .background(Color.card, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            .padding(.bottom, 8)
    }
}

private struct MessageBubble: View {
    let message: ChatMessage
    let showSender: Bool
    /// Show the status in words too.
    let explain: Bool
    let photoLoaded: () -> Void

    var body: some View {
        VStack(alignment: message.outgoing ? .trailing : .leading, spacing: 3) {
            if showSender, !message.outgoing {
                Text(message.senderName).font(.caption.weight(.semibold)).foregroundStyle(Color.flareText)
                    .padding(.leading, 6)
            }
            content
                .foregroundStyle(message.outgoing ? .white : .primary)
                .background(
                    message.outgoing ? Color.dusk : Color.card,
                    in: RoundedRectangle(cornerRadius: 18, style: .continuous))
                .contextMenu {
                    if message.kind == .text {
                        Button {
                            // Only for this phone. iOS sends other copies to your Mac and iPad too.
                            UIPasteboard.general.setItems(
                                [[UTType.utf8PlainText.identifier: message.text]], options: [.localOnly: true])
                        } label: {
                            Label("Copy", systemImage: "doc.on.doc")
                        }
                    }
                }
            HStack(spacing: 5) {
                Text(message.shortTime)
                if let status = message.status {
                    Trail(status: status)
                    if explain || status == .failed { Text(status.title) }
                }
            }
            .font(.caption2).foregroundStyle(.secondary).padding(.horizontal, 6)
        }
        .frame(maxWidth: .infinity, alignment: message.outgoing ? .trailing : .leading)
        .padding(message.outgoing ? .leading : .trailing, 48)
        .padding(.bottom, 4)
        .id(message.id)
    }

    @ViewBuilder private var content: some View {
        switch message.kind {
        case .text:
            Text(message.text).padding(.horizontal, 14).padding(.vertical, 9)
        case .voice:
            VoicePlayer(id: message.id).padding(.horizontal, 12).padding(.vertical, 8)
        case .image:
            PhotoView(id: message.id, loaded: photoLoaded)
        }
    }
}

/// Loads the photo when it comes on the screen, and drops it when it leaves:
/// all photos of a long chat do not fit into the memory.
private struct PhotoView: View {
    let id: String
    let loaded: () -> Void
    @EnvironmentObject private var store: FlareStore
    @State private var photo: UIImage?
    @State private var damaged = false
    /// Stays, so that the list does not jump when the photo comes back.
    @State private var size: CGSize?

    var body: some View {
        if damaged {
            Label("This photo is damaged", systemImage: "photo").padding(12)
        } else {
            Color.card
                .overlay { if let photo { Image(uiImage: photo).resizable() } }
                .aspectRatio(size ?? CGSize(width: 4, height: 3), contentMode: .fit)
                .frame(maxWidth: 260, maxHeight: 320)
                .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
                .accessibilityLabel("Photo")
                .task { await load() }
                .onDisappear { photo = nil }
        }
    }

    private func load() async {
        guard let data = await store.media(id) else { return }
        photo = await Task.detached { Media.open(data) }.value
        damaged = photo == nil
        if let photo, size == nil {
            size = photo.size
            loaded()
        }
    }
}

private struct MessageBar: View {
    @Binding var draft: String
    let allowsMedia: Bool
    let sendText: () -> Void
    let sendMedia: (Data, MediaType) -> Void
    @State private var takesPhoto = false
    @State private var photo: Photo?

    private struct Photo: Identifiable {
        let id = UUID()
        let image: UIImage
    }

    var body: some View {
        HStack(alignment: .bottom, spacing: 8) {
            if allowsMedia {
                Button { takesPhoto = true } label: { Image(systemName: "camera.fill").frame(width: 40, height: 40) }
                    .foregroundStyle(.secondary).accessibilityLabel("Take a photo")
            }
            TextField("Message", text: $draft, axis: .vertical)
                .lineLimit(1...5)
                .padding(.horizontal, 14).padding(.vertical, 9)
                .background(Color.field, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
            if allowsMedia, isEmpty {
                VoiceRecordButton { sendMedia($0, .voice) }
            } else {
                Button(action: sendText) {
                    Image(systemName: "arrow.up").font(.headline).foregroundStyle(Color.night)
                        .frame(width: 40, height: 40).background(Color.flare, in: Circle())
                }
                .disabled(isEmpty).opacity(isEmpty ? 0.4 : 1).accessibilityLabel("Send")
            }
        }
        .padding(.horizontal, 12).padding(.vertical, 8)
        .background(.bar)
        .fullScreenCover(isPresented: $takesPhoto) {
            ImageCaptureView { image in photo = Photo(image: image) }.ignoresSafeArea()
        }
        .sheet(item: $photo) { photo in
            ImagePreviewSheet(photo: photo.image) { sendMedia($0, .image) }
        }
    }

    private var isEmpty: Bool {
        draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }
}
