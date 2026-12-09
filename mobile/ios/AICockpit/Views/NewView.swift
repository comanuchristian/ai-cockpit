import SwiftUI

/// Neue Kanban-Aufgabe oder neue Claude-Sitzung in einem Projekt (Blatt über „+“).
struct NewView: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.dismiss) private var dismiss

    let initialKind: NewKind?
    let initialProject: String?

    @AppStorage("new.kind") private var kindRaw = "task"
    @AppStorage("new.start") private var start = true
    /// Zuletzt gewähltes Projekt, damit es beim nächsten Mal vorausgewählt ist
    @AppStorage("new.project") private var lastProject = ""
    @State private var projectId = ""
    @State private var title = ""
    @State private var text = ""
    @State private var busy = false
    @FocusState private var focus: Field?

    private enum Field { case title, text }

    private var kind: NewKind { kindRaw == "session" ? .session : .task }

    var body: some View {
        let projects = (model.status?.projects ?? []).sorted { $0.path.localizedStandardCompare($1.path) == .orderedAscending }
        NavigationStack {
            Form {
                if model.statusError != nil || model.status == nil {
                    Section { StatusHint() }
                }
                Section {
                    Picker("Art", selection: $kindRaw) {
                        Text("Aufgabe").tag("task")
                        Text("Sitzung").tag("session")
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
                        .pickerStyle(.navigationLink)
                    }
                    Section {
                        if kind == .task {
                            TextField("Titel, z. B. Login-Fehler beheben", text: $title)
                                .focused($focus, equals: .title)
                                .submitLabel(.next)
                                .onSubmit { focus = .text }
                        }
                        TextField(kind == .task ? "Beschreibung (optional)" : "Was soll Claude tun?",
                                  text: $text, axis: .vertical)
                            .lineLimit(4...12)
                            .focused($focus, equals: .text)
                        if kind == .task {
                            Toggle("Gleich starten", isOn: $start)
                        }
                    } footer: {
                        Text(kind == .task
                             ? "„Gleich starten“ legt am Rechner einen eigenen Worktree an und startet eine Sitzung. Verschlüsselt – nur dein AI-Cockpit kann es lesen."
                             : "Startet am Rechner eine neue Sitzung mit dieser Nachricht. Verschlüsselt – nur dein AI-Cockpit kann es lesen.")
                    }
                }
            }
            .scrollDismissesKeyboard(.interactively)
            .navigationTitle(kind == .task ? "Neue Aufgabe" : "Neue Sitzung")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Abbrechen") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    if busy {
                        ProgressView()
                    } else {
                        Button("Senden", action: submit).bold().disabled(!canSubmit)
                    }
                }
            }
            .onAppear {
                if let initialKind { kindRaw = initialKind.rawValue }
                projectId = initialProject ?? lastProject
                fixProject(projects)
                focus = kind == .task ? .title : .text
            }
            .onChange(of: projects.map(\.id)) { _, _ in fixProject(projects) }
        }
    }

    private var canSubmit: Bool {
        guard !projectId.isEmpty else { return false }
        let needed = kind == .task ? title : text
        return !needed.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    private func fixProject(_ projects: [Project]) {
        if !projects.contains(where: { $0.id == projectId }) { projectId = projects.first?.id ?? "" }
    }

    private func submit() {
        let t = title.trimmingCharacters(in: .whitespacesAndNewlines)
        let x = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard canSubmit else { return }
        busy = true
        let k = kind
        let pid = projectId
        Task {
            let ok = k == .task
                ? await model.createTask(projectId: pid, title: t, description: x, start: start)
                : await model.createSession(projectId: pid, text: x)
            busy = false
            if ok {
                lastProject = pid
                dismiss()
            }
        }
    }
}
