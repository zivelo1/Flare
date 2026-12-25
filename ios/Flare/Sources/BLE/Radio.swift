import Foundation

/// A way to reach other phones. It only moves bytes; the core decides what to
/// send. Everything runs on the queue of `MeshService`.
protocol Radio: AnyObject {
    func start()
    func stop()
    /// The largest piece this link takes now. Nil while it is busy.
    func room(on link: String) -> Int?
    func send(_ piece: Data, on link: String)
}

protocol RadioListener: AnyObject {
    /// False if the connection should be closed again.
    func opened(_ link: String, kind: LinkType) -> Bool
    func closed(_ link: String)
    func received(_ piece: Data, on link: String)
    /// A link can take the next piece.
    func ready()
    func failed(_ link: String)
    func found()
    func problemChanged(_ problem: RadioProblem?)
}

/// Why Bluetooth cannot reach other phones.
enum RadioProblem { case off, notAllowed, missing }
