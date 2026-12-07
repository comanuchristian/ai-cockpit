import SwiftUI

/// Kanban-Aufgaben, gruppiert wie die Spalten der Web-App.
struct TasksView: View {
    @EnvironmentObject private var model: AppModel

    var body: some View {
        List {
            if model.statusError != nil || model.status == nil {
                Section { StatusHint() }
            }
            PendingSection()
            if let status = model.status {
                if status.tasks.isEmpty {
                    Section {
                        Text("Noch keine Aufgaben.")
                            .foregroundStyle(.secondary)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 20)
                    }
                }
                ForEach(CockpitStatus.columns, id: \.self) { col in
                    let items = status.tasks.filter { status.column(of: $0) == col }
                    if !items.isEmpty {
                        Section("\(col) (\(items.count))") {
                            ForEach(items.prefix(col == "Erledigt" ? 10 : 100)) { t in
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(t.title)
                                    Text(status.projectPath(t.projectId)).font(.footnote).foregroundStyle(.secondary)
                                }
                                .contentShape(Rectangle())
                                .onTapGesture {
                                    // Aufgabe mit Sitzung → zur Sitzung springen
                                    guard let sid = t.sessionId, status.sessions.contains(where: { $0.id == sid }) else { return }
                                    model.tab = .sessions
                                    model.focusSessionId = sid
                                }
                            }
                        }
                    }
                }
            }
            Section {
                Button {
                    model.tab = .new
                } label: {
                    Label("Neue Aufgabe", systemImage: "plus")
                }
            }
        }
        .refreshable { await model.fetchStatus() }
    }
}
