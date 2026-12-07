import SwiftUI

/// Neue Kanban-Aufgabe oder neue Claude-Sitzung in einem Projekt.
struct NewView: View {
    @EnvironmentObject private var model: AppModel

    enum Kind: Hashable { case task, session }

    @AppStorage("new.kind") private var kindRaw = "task"
    @AppStorage("new.start") private var start = true
    @State private var projectId = ""
    @State private var title = ""
    @State private var text = ""
    @State private var busy = false

    private var kind: Kind { kindRaw == "session" ? .session : .task }

    var body: some View {
        let projects = model.status?.projects ?? []
        Form {
            if model.statusError != nil || model.status == nil {
                Section { StatusHint() }
            }
            Section {
                Picker("Art", selection: $kindRaw) {
                    Text("Kanban-Aufgabe").tag("task")
                    Text("Neue Sitzung").tag("session")
                }
                .pickerStyle(.segmented)
                .listRowBackground(Color.clear)
                .listRowInsets(EdgeInsets())
            }
            if model.status != nil && projects.isEmpty {
                Section {
                    Text("Im AI-Cockpit gibt es noch keine Projekte.").foregroundStyle(.secondary)
                }
            } else if !projects.isEmpty {
                Section {
                    Picker("Projekt", selection: $projectId) {
                        ForEach(projects) { p in Text(p.path).tag(p.id) }
                    }
                    if kind == .task {
                        TextField("Titel, z. B. Login-Fehler beheben", text: $title)
                    }
                    TextField(kind == .task ? "Beschreibung (optional)" : "Was soll Claude tun?",
                              text: $text, axis: .vertical)
                        .lineLimit(4...12)
                    if kind == .task {
                        Toggle("Gleich starten", isOn: $start)
                    }
                } footer: {
                    if kind == .task {
                        Text("„Gleich starten“ legt am Rechner einen eigenen Worktree an und startet eine Sitzung.")
                    }
                }
                Section {
                    Button(action: submit) {
                        if busy { ProgressView().tint(Theme.onAccent) } else { Text("Verschlüsselt senden") }
                    }
                    .buttonStyle(PrimaryButtonStyle())
                    .disabled(busy)
                    .listRowBackground(Color.clear)
                    .listRowInsets(EdgeInsets())
                } footer: {
                    Text("Der Auftrag wird auf diesem Gerät verschlüsselt. Nur dein AI-Cockpit kann ihn öffnen.")
                }
            }
        }
        .scrollDismissesKeyboard(.interactively)
        .onAppear { fixProject(projects) }
        .onChange(of: projects.map(\.id)) { _, _ in fixProject(projects) }
    }

    private func fixProject(_ projects: [Project]) {
        if !projects.contains(where: { $0.id == projectId }) { projectId = projects.first?.id ?? "" }
    }

    private func submit() {
        let t = title.trimmingCharacters(in: .whitespacesAndNewlines)
        let x = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if kind == .task && t.isEmpty { return model.show("Bitte einen Titel angeben.", error: true) }
        if kind == .session && x.isEmpty { return model.show("Bitte eine Nachricht eingeben.", error: true) }
        guard !projectId.isEmpty else { return }
        busy = true
        let k = kind
        Task {
            let ok = k == .task
                ? await model.createTask(projectId: projectId, title: t, description: x, start: start)
                : await model.createSession(projectId: projectId, text: x)
            busy = false
            if ok {
                title = ""
                text = ""
                model.tab = k == .task ? .tasks : .sessions
            }
        }
    }
}
