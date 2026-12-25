import SwiftUI

struct ImagePreviewSheet: View {
    let photo: UIImage
    let send: (Data) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var small: Data?
    @State private var failed = false

    var body: some View {
        VStack(spacing: 16) {
            Image(uiImage: small.flatMap(UIImage.init(data:)) ?? photo)
                .resizable().scaledToFit()
                .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
                .frame(maxHeight: .infinity)
            Text(failed ? "This photo cannot be made small enough." : "Flare makes photos small and removes the place where you took them.")
                .font(.footnote).foregroundStyle(.secondary).multilineTextAlignment(.center)
            Button("Send photo") {
                if let small { send(small) }
                dismiss()
            }
            .buttonStyle(MainButtonStyle()).disabled(small == nil)
            Button("Cancel") { dismiss() }.buttonStyle(QuietButtonStyle())
        }
        .padding(20)
        .background(Color.page.ignoresSafeArea())
        .task {
            let photo = photo
            small = await Task.detached { Media.compress(photo, limit: Int(maxMediaBytes())) }.value
            failed = small == nil
        }
    }
}
