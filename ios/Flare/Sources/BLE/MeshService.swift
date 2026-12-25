import Foundation
import UIKit
import os.log

/// Connects the radios to the core: pieces in, pieces out, and a regular tick.
final class MeshService {
    private let node: FlareNode
    private let queue = DispatchQueue(label: "com.flare.mesh.radio", qos: .userInitiated)
    private let log = Logger(subsystem: "com.flare.mesh", category: "mesh")
    private var radios: [Radio] = []
    private var bluetooth: BLEManager?
    private var tick: DispatchSourceTimer?
    private var scanTurn: DispatchWorkItem?
    private var open: Set<String> = []
    private var background = false

    /// Called on the radio queue when something may have changed.
    private let changed: () -> Void
    /// Called on the radio queue if the phone itself has a problem.
    private let failure: (Error) -> Void
    private let problem: (RadioProblem?) -> Void

    init(
        node: FlareNode, changed: @escaping () -> Void, failure: @escaping (Error) -> Void,
        problem: @escaping (RadioProblem?) -> Void
    ) {
        self.node = node
        self.changed = changed
        self.failure = failure
        self.problem = problem
        let bluetooth = BLEManager(queue: queue, listener: self)
        self.bluetooth = bluetooth
        radios = [bluetooth, MultipeerManager(queue: queue, listener: self)]
    }

    func start(background: Bool) {
        queue.async { [self] in
            guard tick == nil else { return }
            self.background = background
            radios.forEach { $0.start() }
            let timer = DispatchSource.makeTimerSource(queue: queue)
            timer.schedule(deadline: .now(), repeating: Constants.tickInterval)
            timer.setEventHandler { [weak self] in self?.everyMinute() }
            timer.resume()
            tick = timer
            nextScanTurn()
        }
    }

    func setBackground(_ background: Bool) {
        queue.async { [self] in
            self.background = background
            guard tick != nil else { return }
            scanTurn?.cancel()
            nextScanTurn()
        }
    }

    /// Closes all links. Returns when nothing uses the core any more.
    func stop() {
        queue.sync {
            tick?.cancel()
            tick = nil
            scanTurn?.cancel()
            radios.forEach { $0.stop() }
        }
    }

    /// Sends what the core has ready. Call it after every user action.
    func pump() {
        queue.async { self.send() }
    }

    private func everyMinute() {
        attempt { try node.tick() }
        send()
        changed()
    }

    /// Searches for phones, then rests if the battery needs it.
    ///
    /// There is no rest in the background: iOS stops the app there, so nothing
    /// would start the search again. iOS itself searches less often then.
    private func nextScanTurn() {
        attempt {
            let plan = try node.powerPlan()
            if let bluetooth { bluetooth.closeExtra(node.extraLinks(links: bluetooth.openedLinks)) }
            bluetooth?.scan()
            let rests = plan.useBurstMode && !background
            let rest = rests ? Double(plan.burstSleepMs) / 1000 : 0
            let active = rests ? Double(plan.burstScanMs) / 1000 : Constants.scanRestart
            after(active) { [self] in
                if rest > 0 { bluetooth?.pauseScan() }
                after(rest) { self.nextScanTurn() }
            }
        }
    }

    private func after(_ seconds: TimeInterval, _ work: @escaping () -> Void) {
        let turn = DispatchWorkItem(block: work)
        scanTurn = turn
        queue.asyncAfter(deadline: .now() + seconds, execute: turn)
    }

    private func send() {
        for link in node.linksWaiting() {
            for radio in radios {
                while let room = radio.room(on: link), let piece = next(link, room) {
                    radio.send(piece, on: link)
                }
            }
        }
    }

    private func next(_ link: String, _ room: Int) -> Data? {
        var piece: Data?
        attempt { piece = try node.nextPiece(link: link, mtu: UInt32(room)) }
        // The last piece has left. A message can be on its way now.
        if piece == nil { changed() }
        return piece
    }

    private func attempt(_ work: () throws -> Void) {
        do {
            try work()
        } catch {
            log.error("\(error.localizedDescription)")
            failure(error)
        }
    }
}

extension MeshService: RadioListener {
    func opened(_ link: String, kind: LinkType) -> Bool {
        guard node.linkConnected(link: link, kind: kind) else { return false }
        open.insert(link)
        changed()
        return true
    }

    func closed(_ link: String) {
        guard open.remove(link) != nil else { return }
        node.linkDisconnected(link: link)
        changed()
    }

    func received(_ piece: Data, on link: String) {
        attempt { try node.receive(link: link, piece: piece) }
        node.dataMoved()
        send()
        changed()
    }

    func ready() {
        send()
    }

    func failed(_ link: String) {
        node.linkSendFailed(link: link)
    }

    func found() {
        node.peerDiscovered()
    }

    func problemChanged(_ problem: RadioProblem?) {
        self.problem(problem)
    }
}
