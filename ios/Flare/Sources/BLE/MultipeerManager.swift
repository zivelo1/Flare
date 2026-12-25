import Foundation
import MultipeerConnectivity
import os.log

/// Direct Wi-Fi links between iPhones. Faster than Bluetooth, for photos.
///
/// Each link has a session of its own. When a phone disappears without a word,
/// Apple's session keeps some of its state, and later links in that session
/// break again after a second.
///
/// The name on the network is random and changes at every start. The packets
/// are already encrypted by the core; Apple's encryption is a second layer.
final class MultipeerManager: NSObject, Radio {
    private struct Link {
        let peer: MCPeerID
        let session: MCSession
        var isOpen = false
    }

    private let queue: DispatchQueue
    private weak var listener: RadioListener?
    private let log = Logger(subsystem: "com.flare.mesh", category: "wifi")

    private var me = MCPeerID(displayName: UUID().uuidString)
    private var advertiser: MCNearbyServiceAdvertiser?
    private var browser: MCNearbyServiceBrowser?
    private var links: [String: Link] = [:]
    /// Phones that the search sees now.
    private var nearby: Set<MCPeerID> = []

    init(queue: DispatchQueue, listener: RadioListener) {
        self.queue = queue
        self.listener = listener
    }

    private static func name(_ peer: MCPeerID) -> String { "wifi-\(peer.displayName)" }

    func start() {
        guard browser == nil else { return }
        me = MCPeerID(displayName: UUID().uuidString)
        let advertiser = MCNearbyServiceAdvertiser(
            peer: me, discoveryInfo: nil, serviceType: Constants.wifiService)
        advertiser.delegate = self
        advertiser.startAdvertisingPeer()
        let browser = MCNearbyServiceBrowser(peer: me, serviceType: Constants.wifiService)
        browser.delegate = self
        browser.startBrowsingForPeers()
        (self.advertiser, self.browser) = (advertiser, browser)
    }

    func stop() {
        advertiser?.stopAdvertisingPeer()
        browser?.stopBrowsingForPeers()
        (advertiser, browser) = (nil, nil)
        nearby.removeAll()
        Array(links.keys).forEach(close)
    }

    func room(on link: String) -> Int? {
        links[link]?.isOpen == true ? Constants.wifiPieceBytes : nil
    }

    func send(_ piece: Data, on link: String) {
        guard let open = links[link] else { return }
        do {
            try open.session.send(piece, toPeers: [open.peer], with: .reliable)
        } catch {
            log.error("send failed: \(error.localizedDescription)")
            listener?.failed(link)
        }
    }

    /// A new session for this phone. Nil if there are too many links.
    private func newSession(for peer: MCPeerID) -> MCSession? {
        let name = Self.name(peer)
        // The other phone asks again only after it has lost the old link.
        close(name)
        guard browser != nil, links.count < Constants.maxWifiLinks else { return nil }
        let session = MCSession(peer: me, securityIdentity: nil, encryptionPreference: .required)
        session.delegate = self
        links[name] = Link(peer: peer, session: session)
        // The other phone can go away before the link is open.
        queue.asyncAfter(deadline: .now() + Constants.wifiInviteTimeout) { [weak self] in
            guard let self, let link = self.links[name], link.session === session, !link.isOpen else { return }
            self.lost(name)
        }
        return session
    }

    private func close(_ name: String) {
        guard let link = links.removeValue(forKey: name) else { return }
        link.session.delegate = nil
        link.session.disconnect()
        if link.isOpen { listener?.closed(name) }
    }

    /// Closes the link and tries again later. The search reports a phone only once.
    private func lost(_ name: String) {
        close(name)
        queue.asyncAfter(deadline: .now() + Constants.wifiRetryPause) { [weak self] in
            guard let self else { return }
            self.nearby.forEach(self.invite)
        }
    }

    /// Only the phone with the higher name invites, so there is one link.
    private func invite(_ peer: MCPeerID) {
        guard links[Self.name(peer)] == nil, me.displayName > peer.displayName,
              let session = newSession(for: peer) else { return }
        browser?.invitePeer(peer, to: session, withContext: nil, timeout: Constants.wifiInviteTimeout)
    }
}

// Apple calls these on its own threads, so each one moves to our queue.

extension MultipeerManager: MCSessionDelegate {
    func session(_ session: MCSession, peer: MCPeerID, didChange state: MCSessionState) {
        queue.async { [self] in
            let name = Self.name(peer)
            guard links[name]?.session === session else { return }
            switch state {
            case .connected:
                guard listener?.opened(name, kind: .wifi) == true else { return lost(name) }
                links[name]?.isOpen = true
                listener?.ready()
            case .notConnected:
                lost(name)
            case .connecting:
                break
            @unknown default:
                break
            }
        }
    }

    func session(_ session: MCSession, didReceive data: Data, fromPeer peer: MCPeerID) {
        queue.async { [self] in
            let name = Self.name(peer)
            if let link = links[name], link.session === session, link.isOpen { listener?.received(data, on: name) }
        }
    }

    // Flare does not use streams or files.
    func session(_: MCSession, didReceive stream: InputStream, withName _: String, fromPeer _: MCPeerID) {
        stream.close()
    }

    func session(
        _: MCSession, didStartReceivingResourceWithName _: String, fromPeer _: MCPeerID, with progress: Progress
    ) {
        progress.cancel()
    }

    func session(
        _: MCSession, didFinishReceivingResourceWithName _: String, fromPeer _: MCPeerID,
        at _: URL?, withError _: Error?
    ) {}
}

extension MultipeerManager: MCNearbyServiceAdvertiserDelegate, MCNearbyServiceBrowserDelegate {
    func advertiser(
        _: MCNearbyServiceAdvertiser, didReceiveInvitationFromPeer peer: MCPeerID, withContext _: Data?,
        invitationHandler: @escaping (Bool, MCSession?) -> Void
    ) {
        // Every phone may join: the core trusts no link, only signed content.
        queue.async { [self] in
            let session = newSession(for: peer)
            invitationHandler(session != nil, session)
        }
    }

    func advertiser(_: MCNearbyServiceAdvertiser, didNotStartAdvertisingPeer error: Error) {
        log.error("cannot advertise: \(error.localizedDescription)")
    }

    func browser(_ browser: MCNearbyServiceBrowser, foundPeer peer: MCPeerID, withDiscoveryInfo _: [String: String]?) {
        queue.async { [self] in
            guard browser === self.browser else { return }
            nearby.insert(peer)
            invite(peer)
        }
    }

    func browser(_ browser: MCNearbyServiceBrowser, lostPeer peer: MCPeerID) {
        queue.async { [self] in
            if browser === self.browser { nearby.remove(peer) }
        }
    }

    func browser(_: MCNearbyServiceBrowser, didNotStartBrowsingForPeers error: Error) {
        log.error("cannot search: \(error.localizedDescription)")
    }
}
