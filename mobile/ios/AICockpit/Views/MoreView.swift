import SwiftUI

/// Rechner verwalten, letzte Ergebnisse, Hinweise.
struct MoreView: View {
    @EnvironmentObject private var model: AppModel
    @State private var toRemove: Computer?

    var body: some View {
        List {
            if model.status?.pushAllowed == false {
                Section {
                    Label("Mitteilungen sind für diesen Rechner nicht freigeschaltet.", systemImage: "bell.slash")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
            }

            PendingSection()

            Section("Letzte Aufträge") {
                let results = (model.status?.results ?? []).reversed()
                if results.isEmpty {
                    Text("Noch keine.").foregroundStyle(.secondary)
                }
                ForEach(Array(results)) { r in
                    VStack(alignment: .leading, spacing: 2) {
                        Label {
                            Text(r.text.isEmpty ? (r.ok ? "Erledigt" : "Fehlgeschlagen") : r.text)
                        } icon: {
                            Image(systemName: r.ok ? "checkmark.circle.fill" : "xmark.circle.fill")
                                .foregroundStyle(r.ok ? Theme.green : Theme.red)
                        }
                        .font(.subheadline)
                        .foregroundStyle(r.ok ? Color.primary : Theme.red)
                        Text(TimeText.ago(r.at)).font(.caption).foregroundStyle(.secondary)
                    }
                }
            }

            Section {
                ForEach(model.computers) { pc in
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(pc.name).font(.body.weight(.medium))
                            Text("als „\(pc.deviceName)“ · \(hostOf(pc.relay))\(pc.confirmed ? "" : " · nicht bestätigt")")
                                .font(.caption).foregroundStyle(.secondary)
                        }
                        Spacer()
                        if pc.box == model.currentBox {
                            Image(systemName: "checkmark").foregroundStyle(Theme.accent)
                        }
                    }
                    .contentShape(Rectangle())
                    .onTapGesture { model.select(pc.box) }
                    .swipeActions {
                        Button("Löschen", role: .destructive) { toRemove = pc }
                    }
                    .contextMenu {
                        Button("Löschen", systemImage: "trash", role: .destructive) { toRemove = pc }
                    }
                }
                Button {
                    model.sheet = .add
                } label: {
                    Label("Rechner hinzufügen", systemImage: "plus")
                }
            } header: {
                Text("Gekoppelte Rechner")
            } footer: {
                Text("Tippen zum Wechseln, nach links wischen zum Löschen.")
            }

            Section {
                Text("Aufträge und Stand sind Ende-zu-Ende-verschlüsselt. Der Schlüssel liegt nur auf diesem Gerät und im AI-Cockpit; das Relay sieht nur Chiffretext.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                if let v = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String {
                    LabeledContent("Version", value: v)
                }
            }
        }
        .confirmationDialog(
            "Kopplung löschen?",
            isPresented: Binding(get: { toRemove != nil }, set: { if !$0 { toRemove = nil } }),
            titleVisibility: .visible,
            presenting: toRemove
        ) { pc in
            Button("„\(pc.name)“ entfernen", role: .destructive) { model.remove(pc) }
        } message: { _ in
            Text("Im AI-Cockpit das Gerät bitte ebenfalls entfernen.")
        }
    }

    private func hostOf(_ relay: String) -> String {
        URL(string: relay)?.host ?? relay
    }
}
