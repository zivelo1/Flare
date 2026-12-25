// Apple's session may be used on another queue, but its type does not say so.
@preconcurrency import AVFoundation
import SwiftUI

struct QRScannerView: View {
    /// False: this is not a code of Flare, so go on.
    let found: (String) async -> Bool
    @State private var denied = false

    var body: some View {
        ZStack(alignment: .bottom) {
            Color.black.ignoresSafeArea()
            CameraView(found: found).ignoresSafeArea()
            RoundedRectangle(cornerRadius: 28, style: .continuous)
                .strokeBorder(Color.glow, lineWidth: 3).frame(width: 250, height: 250)
                .frame(maxHeight: .infinity)
            Text("Point the camera at the code on their screen")
                .font(.subheadline.weight(.medium)).padding(14)
                .background(.ultraThinMaterial, in: Capsule()).padding(.bottom, 32)
        }
        .navigationBarTitleDisplayMode(.inline)
        .task { denied = await !AVCaptureDevice.requestAccess(for: .video) }
        .alert("Flare cannot use the camera. Allow it in the phone's settings.", isPresented: $denied) {
            SettingsButton()
            Button("Cancel", role: .cancel) {}
        }
    }
}

private struct CameraView: UIViewControllerRepresentable {
    let found: (String) async -> Bool

    func makeUIViewController(context: Context) -> Scanner { Scanner(found: found) }
    func updateUIViewController(_: Scanner, context: Context) {}

    final class Scanner: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
        private let found: (String) async -> Bool
        /// The camera sees a wrong code many times. One message is enough.
        private var refused: String?
        private let session = AVCaptureSession()
        private let queue = DispatchQueue(label: "com.flare.mesh.camera")
        private lazy var preview = AVCaptureVideoPreviewLayer(session: session)

        init(found: @escaping (String) async -> Bool) {
            self.found = found
            super.init(nibName: nil, bundle: nil)
        }

        @available(*, unavailable)
        required init?(coder: NSCoder) { fatalError("not used") }

        override func viewDidLoad() {
            super.viewDidLoad()
            let output = AVCaptureMetadataOutput()
            guard let camera = AVCaptureDevice.default(for: .video),
                  let input = try? AVCaptureDeviceInput(device: camera),
                  session.canAddInput(input), session.canAddOutput(output) else { return }
            session.addInput(input)
            session.addOutput(output)
            output.setMetadataObjectsDelegate(self, queue: .main)
            output.metadataObjectTypes = [.qr]
            preview.videoGravity = .resizeAspectFill
            view.layer.addSublayer(preview)
        }

        override func viewDidLayoutSubviews() {
            super.viewDidLayoutSubviews()
            preview.frame = view.bounds
        }

        override func viewWillAppear(_ animated: Bool) {
            super.viewWillAppear(animated)
            queue.async { [session] in session.startRunning() }
        }

        override func viewWillDisappear(_ animated: Bool) {
            super.viewWillDisappear(animated)
            queue.async { [session] in session.stopRunning() }
        }

        func metadataOutput(
            _: AVCaptureMetadataOutput, didOutput objects: [AVMetadataObject], from _: AVCaptureConnection
        ) {
            guard let code = objects.first as? AVMetadataMachineReadableCodeObject,
                  let text = code.stringValue, text != refused else { return }
            queue.async { [session] in session.stopRunning() }
            Task {
                guard await !found(text) else { return }
                refused = text
                // The camera must not start again after the user left this screen.
                guard view.window != nil else { return }
                queue.async { [session] in session.startRunning() }
            }
        }
    }
}
