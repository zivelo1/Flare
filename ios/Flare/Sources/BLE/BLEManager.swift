import CoreBluetooth
import Foundation
import os.log

/// Bluetooth links. This phone connects to others, and others connect to it.
///
/// It announces only that it runs Flare: no name, no ID and no version.
final class BLEManager: NSObject, Radio {
    private struct Neighbour {
        let peripheral: CBPeripheral
        let since: Date
        var write: CBCharacteristic?
        var busy = false
        /// Set while this phone waits for an answer of the other one.
        var question: UUID?
    }

    private let queue: DispatchQueue
    private weak var listener: RadioListener?
    private let log = Logger(subsystem: "com.flare.mesh", category: "bluetooth")

    private var central: CBCentralManager?
    private var peripheral: CBPeripheralManager?
    private var running = false

    /// Phones we connect to, or try to.
    private var neighbours: [UUID: Neighbour] = [:]
    /// Second addresses of phones that we already reach, and since when.
    private var ignored: [UUID: Date] = [:]
    /// Phones that connected to us.
    private var visitors: [UUID: CBCentral] = [:]
    private var notify: CBMutableCharacteristic?
    /// A piece that iOS had no room for. Nothing else is sent before it.
    private var held: (piece: Data, visitor: CBCentral)?

    init(queue: DispatchQueue, listener: RadioListener) {
        self.queue = queue
        self.listener = listener
    }

    // The two directions are two links, even between the same two phones.
    private static func outgoing(_ id: UUID) -> String { "out-\(id.uuidString)" }
    private static func incoming(_ id: UUID) -> String { "in-\(id.uuidString)" }

    func start() {
        running = true
        if central == nil {
            // iOS uses these names to start the app again in the background.
            central = CBCentralManager(delegate: self, queue: queue, options: [
                CBCentralManagerOptionRestoreIdentifierKey: "com.flare.mesh.central",
            ])
            peripheral = CBPeripheralManager(delegate: self, queue: queue, options: [
                CBPeripheralManagerOptionRestoreIdentifierKey: "com.flare.mesh.peripheral",
            ])
        } else {
            advertise()
            scan()
        }
    }

    func stop() {
        running = false
        pauseScan()
        if peripheral?.state == .poweredOn {
            peripheral?.stopAdvertising()
            peripheral?.removeAllServices()
        }
        for neighbour in neighbours.values { central?.cancelPeripheralConnection(neighbour.peripheral) }
        dropAll()
    }

    private func dropAll() {
        let links = neighbours.keys.map(Self.outgoing) + visitors.keys.map(Self.incoming)
        neighbours.removeAll()
        visitors.removeAll()
        held = nil
        links.forEach { listener?.closed($0) }
    }

    // MARK: Search

    func scan() {
        guard running, let central, central.state == .poweredOn else { return }
        let old = Date().addingTimeInterval(-Constants.connectTimeout)
        for (id, neighbour) in neighbours where neighbour.write == nil && neighbour.since < old {
            central.cancelPeripheralConnection(neighbour.peripheral)
            neighbours[id] = nil
        }
        central.stopScan()
        central.scanForPeripherals(withServices: [Constants.service])
    }

    /// The links that this phone opened, the oldest first.
    var openedLinks: [String] {
        neighbours.filter { $0.value.write != nil }
            .sorted { $0.value.since < $1.value.since }
            .map { Self.outgoing($0.key) }
    }

    /// Closes second links to the same phone. They would take the place of others.
    func closeExtra(_ links: [String]) {
        let old = Date().addingTimeInterval(-Constants.addressLifetime)
        ignored = ignored.filter { $0.value > old }
        for (id, neighbour) in neighbours where links.contains(Self.outgoing(id)) {
            ignored[id] = Date()
            central?.cancelPeripheralConnection(neighbour.peripheral)
        }
    }

    func pauseScan() {
        if central?.state == .poweredOn { central?.stopScan() }
    }

    private func connect(_ device: CBPeripheral) {
        guard neighbours[device.identifier] == nil, ignored[device.identifier] == nil,
              neighbours.count < Constants.maxOutgoingConnections else { return }
        neighbours[device.identifier] = Neighbour(peripheral: device, since: Date())
        device.delegate = self
        central?.connect(device)
    }

    /// Closes the link if the other phone does not answer in time. iOS itself
    /// waits 30 seconds, for example after the other phone stopped Flare.
    private func expectAnswer(_ id: UUID) {
        let question = UUID()
        neighbours[id]?.question = question
        queue.asyncAfter(deadline: .now() + Constants.answerTimeout) { [weak self] in
            guard let self, let neighbour = neighbours[id], neighbour.question == question else { return }
            log.info("a phone does not answer")
            central?.cancelPeripheralConnection(neighbour.peripheral)
        }
    }

    private func advertise() {
        guard running, let peripheral, peripheral.state == .poweredOn, !peripheral.isAdvertising else { return }
        let write = CBMutableCharacteristic(
            type: Constants.writeCharacteristic, properties: [.write], value: nil, permissions: [.writeable])
        let notify = CBMutableCharacteristic(
            type: Constants.notifyCharacteristic, properties: [.notify], value: nil, permissions: [.readable])
        let service = CBMutableService(type: Constants.service, primary: true)
        service.characteristics = [write, notify]
        peripheral.removeAllServices()
        peripheral.add(service)
        self.notify = notify
        peripheral.startAdvertising([CBAdvertisementDataServiceUUIDsKey: [Constants.service]])
    }

    // MARK: Sending

    func room(on link: String) -> Int? {
        for (id, neighbour) in neighbours where Self.outgoing(id) == link {
            guard neighbour.write != nil, !neighbour.busy else { return nil }
            // The size for a single radio write. A larger one is split by iOS
            // into a slow transfer that many Android phones do not support.
            return min(neighbour.peripheral.maximumWriteValueLength(for: .withoutResponse), Constants.largestValue)
        }
        for (id, visitor) in visitors where Self.incoming(id) == link {
            return held == nil ? min(visitor.maximumUpdateValueLength, Constants.largestValue) : nil
        }
        return nil
    }

    func send(_ piece: Data, on link: String) {
        for (id, neighbour) in neighbours where Self.outgoing(id) == link {
            guard let write = neighbour.write else { return }
            neighbours[id]?.busy = true
            expectAnswer(id)
            neighbour.peripheral.writeValue(piece, for: write, type: .withResponse)
        }
        for (id, visitor) in visitors where Self.incoming(id) == link {
            push(piece, to: visitor)
        }
    }

    private func push(_ piece: Data, to visitor: CBCentral) {
        guard let notify, let peripheral else { return }
        if !peripheral.updateValue(piece, for: notify, onSubscribedCentrals: [visitor]) {
            held = (piece, visitor)
        }
    }
}

// MARK: - We connect to other phones

extension BLEManager: CBCentralManagerDelegate, CBPeripheralDelegate {
    func centralManagerDidUpdateState(_ central: CBCentralManager) {
        listener?.problemChanged(Self.problem(central.state))
        if central.state == .poweredOn {
            for neighbour in neighbours.values where neighbour.write == nil {
                neighbour.peripheral.delegate = self
                central.connect(neighbour.peripheral)
            }
            scan()
        } else {
            dropAll()
        }
    }

    private static func problem(_ state: CBManagerState) -> RadioProblem? {
        switch state {
        case .poweredOff: return .off
        case .unauthorized: return .notAllowed
        case .unsupported: return .missing
        // The radio is ready, or it says more in a moment.
        case .poweredOn, .resetting, .unknown: return nil
        @unknown default: return nil
        }
    }

    func centralManager(_ central: CBCentralManager, willRestoreState dict: [String: Any]) {
        let restored = dict[CBCentralManagerRestoredStatePeripheralsKey] as? [CBPeripheral] ?? []
        for device in restored {
            neighbours[device.identifier] = Neighbour(peripheral: device, since: Date())
        }
    }

    func centralManager(
        _ central: CBCentralManager, didDiscover device: CBPeripheral,
        advertisementData: [String: Any], rssi: NSNumber
    ) {
        listener?.found()
        connect(device)
    }

    func centralManager(_ central: CBCentralManager, didConnect device: CBPeripheral) {
        // One limit for all steps until the link is ready.
        expectAnswer(device.identifier)
        device.discoverServices([Constants.service])
    }

    func centralManager(_ central: CBCentralManager, didFailToConnect device: CBPeripheral, error: Error?) {
        forget(device)
    }

    func centralManager(
        _ central: CBCentralManager, didDisconnectPeripheral device: CBPeripheral, error: Error?
    ) {
        forget(device)
        // It may come back into range soon.
        if running { connect(device) }
    }

    private func forget(_ device: CBPeripheral) {
        guard let neighbour = neighbours.removeValue(forKey: device.identifier) else { return }
        guard neighbour.write != nil else { return }
        // This may be the link that we kept. Then we need another address again.
        if ignored[device.identifier] == nil { ignored.removeAll() }
        listener?.closed(Self.outgoing(device.identifier))
    }

    func peripheral(_ device: CBPeripheral, didDiscoverServices error: Error?) {
        guard let service = device.services?.first(where: { $0.uuid == Constants.service }) else {
            central?.cancelPeripheralConnection(device)
            return
        }
        device.discoverCharacteristics(
            [Constants.writeCharacteristic, Constants.notifyCharacteristic], for: service)
    }

    func peripheral(_ device: CBPeripheral, didDiscoverCharacteristicsFor service: CBService, error: Error?) {
        guard let notify = service.characteristics?.first(where: { $0.uuid == Constants.notifyCharacteristic })
        else {
            central?.cancelPeripheralConnection(device)
            return
        }
        device.setNotifyValue(true, for: notify)
    }

    func peripheral(
        _ device: CBPeripheral, didUpdateNotificationStateFor characteristic: CBCharacteristic, error: Error?
    ) {
        let write = characteristic.service?.characteristics?
            .first { $0.uuid == Constants.writeCharacteristic }
        guard error == nil, characteristic.isNotifying, let write, neighbours[device.identifier] != nil,
              listener?.opened(Self.outgoing(device.identifier), kind: .bluetooth) == true
        else {
            central?.cancelPeripheralConnection(device)
            return
        }
        neighbours[device.identifier]?.write = write
        neighbours[device.identifier]?.question = nil
        listener?.ready()
    }

    func peripheral(_ device: CBPeripheral, didModifyServices invalidatedServices: [CBService]) {
        central?.cancelPeripheralConnection(device)
    }

    func peripheral(_ device: CBPeripheral, didUpdateValueFor characteristic: CBCharacteristic, error: Error?) {
        guard let piece = characteristic.value, neighbours[device.identifier]?.write != nil else { return }
        listener?.received(piece, on: Self.outgoing(device.identifier))
    }

    func peripheral(_ device: CBPeripheral, didWriteValueFor characteristic: CBCharacteristic, error: Error?) {
        neighbours[device.identifier]?.busy = false
        neighbours[device.identifier]?.question = nil
        if let error {
            log.error("write failed: \(error.localizedDescription)")
            listener?.failed(Self.outgoing(device.identifier))
        }
        listener?.ready()
    }
}

// MARK: - Other phones connect to us

extension BLEManager: CBPeripheralManagerDelegate {
    func peripheralManagerDidUpdateState(_ peripheral: CBPeripheralManager) {
        if peripheral.state == .poweredOn { advertise() }
    }

    func peripheralManager(_ peripheral: CBPeripheralManager, willRestoreState dict: [String: Any]) {
        // The service is made again when Bluetooth is on. Phones connect again.
        peripheral.stopAdvertising()
    }

    func peripheralManagerDidStartAdvertising(_ peripheral: CBPeripheralManager, error: Error?) {
        if let error { log.error("cannot advertise: \(error.localizedDescription)") }
    }

    func peripheralManager(
        _ peripheral: CBPeripheralManager, central visitor: CBCentral,
        didSubscribeTo characteristic: CBCharacteristic
    ) {
        guard listener?.opened(Self.incoming(visitor.identifier), kind: .bluetooth) == true else { return }
        visitors[visitor.identifier] = visitor
        listener?.ready()
    }

    func peripheralManager(
        _ peripheral: CBPeripheralManager, central visitor: CBCentral,
        didUnsubscribeFrom characteristic: CBCharacteristic
    ) {
        guard visitors.removeValue(forKey: visitor.identifier) != nil else { return }
        if held?.visitor.identifier == visitor.identifier { held = nil }
        listener?.closed(Self.incoming(visitor.identifier))
        listener?.ready()
    }

    func peripheralManager(_ peripheral: CBPeripheralManager, didReceiveWrite requests: [CBATTRequest]) {
        for request in requests where visitors[request.central.identifier] != nil {
            if let piece = request.value {
                listener?.received(piece, on: Self.incoming(request.central.identifier))
            }
        }
        // iOS wants one answer for the whole group.
        if let first = requests.first { peripheral.respond(to: first, withResult: .success) }
    }

    func peripheralManagerIsReady(toUpdateSubscribers peripheral: CBPeripheralManager) {
        if let (piece, visitor) = held {
            held = nil
            push(piece, to: visitor)
        }
        listener?.ready()
    }
}
