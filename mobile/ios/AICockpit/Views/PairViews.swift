import AVFoundation
import SwiftUI
import UIKit

/// Bestätigen und Koppeln mit einem Rechner aus einem Kopplungs-Link.
struct PairSheet: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.dismiss) private var dismiss
    let link: PairLink
    @State private var deviceName = UIDevice.current.model // „iPhone“ bzw. „iPad“
    @State private var busy = false

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Text("Dieses Gerät verschlüsselt Aufträge mit seinem eigenen Schlüssel. Nur dein AI-Cockpit kann sie öffnen. Der Server sieht nichts davon.")
                        .font(.subheadline)
                }
                Section("Name dieses Geräts") {
                    TextField("z. B. iPhone", text: $deviceName)
                        .textInputAutocapitalization(.words)
                }
                Section {
                    LabeledContent("Rechner", value: link.name)
                    LabeledContent("Relay", value: URL(string: link.relay)?.host ?? link.relay)
                } footer: {
                    if !link.relay.lowercased().hasPrefix("https://relay.comanu.de") {
                        Text("Selbst betriebenes Relay – nur koppeln, wenn du diese Adresse kennst.")
                    }
                }
                Section {
                    Button {
                        busy = true
                        Task {
                            let ok = await model.pair(link, deviceName: deviceName)
                            busy = false
                            if ok { dismiss() }
                        }
                    } label: {
                        if busy { ProgressView().tint(Theme.onAccent) } else { Text("Koppeln") }
                    }
                    .buttonStyle(PrimaryButtonStyle())
                    .disabled(busy)
                    .listRowBackground(Color.clear)
                    .listRowInsets(EdgeInsets())
                }
            }
            .navigationTitle("Mit „\(link.name)“ koppeln")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Abbrechen") { dismiss() } }
            }
        }
    }
}

/// Weiteren Rechner hinzufügen: QR-Code scannen oder Link einfügen.
struct AddComputerSheet: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.dismiss) private var dismiss
    @State private var linkText = ""
    @State private var error: String?
    @State private var scanned = false

    var body: some View {
        NavigationStack {
            List {
                Section {
                    QRScannerView { code in
                        guard !scanned else { return }
                        if PairLink.parse(code) != nil {
                            scanned = true
                            take(code)
                        } else {
                            error = "Dieser QR-Code ist kein Kopplungs-Code des AI-Cockpits."
                        }
                    }
                    .frame(height: 300)
                    .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                    .listRowInsets(EdgeInsets())
                } header: {
                    Text("QR-Code scannen")
                } footer: {
                    Text("Am Rechner: Einstellungen → Smartphone → „Smartphone koppeln“.")
                }

                Section {
                    TextField("https://…/pair#pair=…", text: $linkText, axis: .vertical)
                        .lineLimit(1...4)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .keyboardType(.URL)
                    HStack {
                        PasteButton(payloadType: String.self) { items in
                            if let s = items.first { Task { @MainActor in linkText = s; take(s) } }
                        }
                        .labelStyle(.titleAndIcon)
                        .buttonBorderShape(.capsule)
                        Spacer()
                        Button("Übernehmen") { take(linkText) }
                            .disabled(linkText.trimmingCharacters(in: .whitespaces).isEmpty)
                    }
                } header: {
                    Text("Oder Link einfügen")
                }

                if let error {
                    Section {
                        Label(error, systemImage: "exclamationmark.triangle").foregroundStyle(Theme.red)
                    }
                }
            }
            .navigationTitle("Rechner koppeln")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Abbrechen") { dismiss() } }
            }
        }
    }

    private func take(_ text: String) {
        // Erfolgreich: Das Blatt wechselt von selbst zur Kopplungs-Bestätigung.
        if model.handle(link: text) {
            error = nil
        } else {
            error = "Kein gültiger Kopplungs-Link. Erlaubt sind https-Adressen (http nur für localhost)."
        }
    }
}

/// Kamera-Vorschau mit QR-Erkennung (AVFoundation).
struct QRScannerView: UIViewControllerRepresentable {
    let onCode: (String) -> Void

    func makeUIViewController(context: Context) -> ScannerController {
        let c = ScannerController()
        c.onCode = onCode
        return c
    }

    func updateUIViewController(_ controller: ScannerController, context: Context) {
        controller.onCode = onCode
    }

    static func dismantleUIViewController(_ controller: ScannerController, coordinator: ()) {
        controller.stop()
    }

    final class ScannerController: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
        var onCode: ((String) -> Void)?
        private let session = AVCaptureSession()
        private var preview: AVCaptureVideoPreviewLayer?
        private let message = UILabel()
        private var lastCode: String?

        override func viewDidLoad() {
            super.viewDidLoad()
            view.backgroundColor = .black
            message.textColor = .white
            message.numberOfLines = 0
            message.textAlignment = .center
            message.font = .preferredFont(forTextStyle: .subheadline)
            message.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(message)
            NSLayoutConstraint.activate([
                message.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 20),
                message.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -20),
                message.centerYAnchor.constraint(equalTo: view.centerYAnchor),
            ])
            switch AVCaptureDevice.authorizationStatus(for: .video) {
            case .authorized: setup()
            case .notDetermined:
                AVCaptureDevice.requestAccess(for: .video) { ok in
                    DispatchQueue.main.async { ok ? self.setup() : self.show("Kein Kamerazugriff. Bitte in den Einstellungen erlauben oder den Link einfügen.") }
                }
            default:
                show("Kein Kamerazugriff. Bitte in den Einstellungen erlauben oder den Link einfügen.")
            }
        }

        private func show(_ text: String) { message.text = text }

        private func setup() {
            guard let device = AVCaptureDevice.default(for: .video),
                  let input = try? AVCaptureDeviceInput(device: device),
                  session.canAddInput(input) else {
                show("Keine Kamera verfügbar. Bitte den Link einfügen.")
                return
            }
            session.addInput(input)
            let output = AVCaptureMetadataOutput()
            guard session.canAddOutput(output) else { return show("Kamera lässt sich nicht nutzen.") }
            session.addOutput(output)
            output.setMetadataObjectsDelegate(self, queue: .main)
            output.metadataObjectTypes = [.qr]
            let layer = AVCaptureVideoPreviewLayer(session: session)
            layer.videoGravity = .resizeAspectFill
            layer.frame = view.bounds
            view.layer.insertSublayer(layer, at: 0)
            preview = layer
            let s = session
            DispatchQueue.global(qos: .userInitiated).async { s.startRunning() }
        }

        override func viewDidLayoutSubviews() {
            super.viewDidLayoutSubviews()
            preview?.frame = view.bounds
        }

        func stop() {
            let s = session
            DispatchQueue.global(qos: .userInitiated).async { if s.isRunning { s.stopRunning() } }
        }

        func metadataOutput(_ output: AVCaptureMetadataOutput, didOutput objects: [AVMetadataObject],
                            from connection: AVCaptureConnection) {
            guard let code = (objects.first as? AVMetadataMachineReadableCodeObject)?.stringValue,
                  code != lastCode else { return }
            lastCode = code
            UINotificationFeedbackGenerator().notificationOccurred(.success)
            onCode?(code)
        }
    }
}
