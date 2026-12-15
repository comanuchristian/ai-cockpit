import SwiftUI

/// Kanban-Aufgaben, gruppiert wie die Spalten am Rechner. Erledigte stehen hinter einer eigenen Zeile.
struct TasksView: View {
    @EnvironmentObject private var model: AppModel
    /// Projektfilter ("" = alle); bleibt beim nächsten Start erhalten
    @AppStorage("tasks.project") private var filter = ""

    var body: some View {
        List {
            if model.statusError != nil || model.status == nil {
                Section { StatusHint() }
            }
            PendingSection()
            if let st = model.status {
                let pid: String? = filter.isEmpty || st.project(filter) == nil ? nil : filter
                let tasks = st.tasks.filter { pid == nil || $0.projectId == pid }
                let open = tasks.filter { st.column(of: $0) != "Erledigt" }
                let done = tasks.count - open.count

                Section {
                    projectPicker(st, selected: pid)
                }
                if open.isEmpty {
                    Section {
                        Text(done > 0 ? "Alle Aufgaben erledigt." : "Noch keine Aufgaben.")
                            .foregroundStyle(.secondary)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 16)
                    }
                }
                ForEach(CockpitStatus.columns.filter { $0 != "Erledigt" }, id: \.self) { col in
                    let items = open.filter { st.column(of: $0) == col }
                    if !items.isEmpty {
                        Section {
                            ForEach(items) { t in TaskRow(task: t, status: st, showsProject: pid == nil) }
                        } header: {
                            HStack(spacing: 6) {
                                Circle().fill(Theme.columnColor(col)).frame(width: 8, height: 8)
                                Text("\(col) (\(items.count))")
                            }
                        }
                    }
                }
                if done > 0 {
                    Section {
                        NavigationLink(value: Route.doneTasks(projectId: pid)) {
                            Label("Erledigt", systemImage: "checkmark.circle").badge(done)
                        }
                    }
                }
            }
        }
        .refreshable { await model.fetchStatus() }
    }

    /// Zur Wahl stehen Projekte mit Aufgaben (und das gewählte, auch wenn es keine mehr hat).
    private func projectPicker(_ st: CockpitStatus, selected: String?) -> some View {
        let withTasks = Set(st.tasks.map(\.projectId))
        let projects = st.projects.filter { withTasks.contains($0.id) || $0.id == selected }
        return Picker(selection: $filter) {
            Text("Alle Projekte").tag("")
            ForEach(projects) { p in Text(p.path).tag(p.id) }
        } label: {
            Label("Projekt", systemImage: "line.3.horizontal.decrease.circle")
        }
        .pickerStyle(.menu)
        .onAppear { if selected == nil { filter = "" } }
    }
}

/// Aufgabenzeile; mit Sitzung führt sie dorthin. Wischen: als erledigt markieren.
struct TaskRow: View {
    @EnvironmentObject private var model: AppModel
    let task: CockpitTask
    let status: CockpitStatus
    var showsProject = true

    var body: some View {
        let col = status.column(of: task)
        let session = task.sessionId.flatMap { status.session($0) }
        let label = VStack(alignment: .leading, spacing: 2) {
            Text(task.title).lineLimit(2)
            let sub = [showsProject ? status.projectPath(task.projectId) : nil,
                       col == "Prüfen" && session == nil && task.state == "started" ? "Sitzung beendet" : nil,
                       task.merged ? "zusammengeführt" : nil]
                .compactMap { $0 }
            if !sub.isEmpty {
                Text(sub.joined(separator: " · ")).font(.caption).foregroundStyle(.secondary).lineLimit(1)
            }
        }
        Group {
            if let session {
                NavigationLink(value: Route.session(session.id)) { label }
            } else {
                label
            }
        }
        .swipeActions(edge: .trailing) {
            if !task.isDone {
                Button { Task { _ = await model.markDone(task) } } label: {
                    Label("Erledigt", systemImage: "checkmark")
                }
                .tint(Theme.green)
            }
        }
        .contextMenu {
            if !task.isDone {
                Button { Task { _ = await model.markDone(task) } } label: {
                    Label("Aufgabe erledigt", systemImage: "checkmark.circle")
                }
            }
        }
    }
}

/// Erledigte Aufgaben (am Rechner höchstens die letzten 30).
struct DoneTasksView: View {
    @EnvironmentObject private var model: AppModel
    let projectId: String?

    var body: some View {
        List {
            if let st = model.status {
                let done = st.tasks.filter {
                    (projectId == nil || $0.projectId == projectId) && st.column(of: $0) == "Erledigt"
                }
                if done.isEmpty { Text("Keine.").foregroundStyle(.secondary) }
                Section {
                    ForEach(done.reversed()) { t in TaskRow(task: t, status: st, showsProject: projectId == nil) }
                } footer: {
                    if !done.isEmpty { Text("Der Rechner schickt die letzten 30 erledigten Aufgaben.") }
                }
            } else {
                StatusHint()
            }
        }
        .navigationTitle("Erledigte Aufgaben")
        .refreshable { await model.fetchStatus() }
    }
}
