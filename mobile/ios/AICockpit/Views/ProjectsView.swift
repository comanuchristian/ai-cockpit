import SwiftUI

/// Alle Projekte: oben die aktiven (zuletzt aktiv zuerst), darunter nach Ordnern gruppiert. Mit Suche.
struct ProjectsView: View {
    @EnvironmentObject private var model: AppModel
    @State private var query = ""

    var body: some View {
        List {
            if model.statusError != nil || model.status == nil {
                Section { StatusHint() }
            }
            if let board = model.board {
                let all = board.status.projects
                if all.isEmpty {
                    Text("Im AI-Cockpit gibt es noch keine Projekte.").foregroundStyle(.secondary)
                } else if !query.isEmpty {
                    let hits = all.filter { Overview.matches(query, [$0.path]) }
                    Section {
                        if hits.isEmpty { Text("Nichts gefunden.").foregroundStyle(.secondary) }
                        ForEach(hits) { p in ProjectRow(project: p, board: board, showsFolder: true) }
                    }
                } else {
                    let active = board.activeProjects
                    if !active.isEmpty {
                        Section("Aktiv") {
                            ForEach(active.prefix(8)) { p in ProjectRow(project: p, board: board, showsFolder: true) }
                        }
                    }
                    ForEach(Overview.grouped(all), id: \.folder) { g in
                        Section(g.folder.isEmpty ? "Oberste Ebene" : g.folder) {
                            ForEach(g.projects) { p in ProjectRow(project: p, board: board) }
                        }
                    }
                }
            }
        }
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .automatic), prompt: "Projekt suchen")
        .refreshable { await model.fetchStatus() }
    }
}

/// Projektzeile mit Zählern (Rückfrage / fertig / arbeitet / offene Aufgaben).
struct ProjectRow: View {
    let project: Project
    let board: Board
    var showsFolder = false

    var body: some View {
        let c = board.counts(projectId: project.id)
        let openTasks = board.status.tasks.filter {
            $0.projectId == project.id && board.status.column(of: $0) != "Erledigt"
        }.count
        let folder = Overview.folder(of: project.path)
        NavigationLink(value: Route.project(project.id)) {
            HStack(spacing: 10) {
                Image(systemName: "folder.fill").foregroundStyle(Theme.accent)
                VStack(alignment: .leading, spacing: 1) {
                    Text(Overview.name(of: project.path)).lineLimit(1)
                    if showsFolder && !folder.isEmpty {
                        Text(folder).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                    }
                }
                Spacer(minLength: 6)
                CountBadge(n: c[.question] ?? 0, color: Theme.orange, symbol: "questionmark")
                CountBadge(n: c[.review] ?? 0, color: Theme.green, symbol: "checkmark")
                CountBadge(n: c[.working] ?? 0, color: Theme.blue, symbol: "ellipsis")
                if openTasks > 0 {
                    Text("\(openTasks)")
                        .font(.caption.weight(.medium))
                        .foregroundStyle(.secondary)
                        .padding(.horizontal, 6).padding(.vertical, 1)
                        .overlay(Capsule().stroke(Color.secondary.opacity(0.4)))
                        .accessibilityLabel("\(openTasks) offene Aufgaben")
                }
            }
        }
    }
}

struct CountBadge: View {
    let n: Int
    let color: Color
    let symbol: String

    var body: some View {
        if n > 0 {
            HStack(spacing: 2) {
                Image(systemName: symbol).font(.system(size: 9, weight: .bold))
                Text("\(n)").font(.caption.weight(.semibold))
            }
            .foregroundStyle(.white)
            .padding(.horizontal, 6).padding(.vertical, 2)
            .background(color, in: Capsule())
        }
    }
}

/// Ein Projekt: laufende Sitzungen, offene Aufgaben, Erledigtes dahinter.
struct ProjectDetailView: View {
    @EnvironmentObject private var model: AppModel
    let projectId: String

    var body: some View {
        List {
            if let board = model.board {
                let st = board.status
                let sessions = board.sessions(projectId: projectId, in: [.question, .review, .working])
                let rest = board.sessions(projectId: projectId, in: [.idle, .done]).count
                let tasks = st.tasks.filter { $0.projectId == projectId }
                let openTasks = tasks.filter { st.column(of: $0) != "Erledigt" }
                let doneTasks = tasks.count - openTasks.count

                if st.project(projectId) == nil {
                    Text("Dieses Projekt gibt es am Rechner nicht mehr.").foregroundStyle(.secondary)
                }
                let folder = Overview.folder(of: st.projectPath(projectId))
                if !folder.isEmpty {
                    Section { Label(folder, systemImage: "folder").font(.subheadline).foregroundStyle(.secondary) }
                }
                Section("Sitzungen") {
                    if sessions.isEmpty {
                        Text("Gerade nichts offen.").foregroundStyle(.secondary)
                    }
                    ForEach(sessions) { s in SessionRow(session: s, board: board, showsProject: false) }
                    if rest > 0 {
                        NavigationLink(value: Route.finished(projectId: projectId)) {
                            Label("Erledigt & ruhend", systemImage: "archivebox").badge(rest)
                        }
                    }
                }
                Section("Aufgaben") {
                    if openTasks.isEmpty {
                        Text("Keine offenen Aufgaben.").foregroundStyle(.secondary)
                    }
                    ForEach(sortedByColumn(openTasks, st)) { t in TaskRow(task: t, status: st, showsProject: false) }
                    if doneTasks > 0 {
                        NavigationLink(value: Route.doneTasks(projectId: projectId)) {
                            Label("Erledigte Aufgaben", systemImage: "checkmark.circle").badge(doneTasks)
                        }
                    }
                }
                if st.project(projectId) != nil {
                    Section {
                        Button { model.sheet = .new(.task, projectId: projectId) } label: {
                            Label("Neue Aufgabe", systemImage: "rectangle.badge.plus")
                        }
                        Button { model.sheet = .new(.session, projectId: projectId) } label: {
                            Label("Neue Sitzung", systemImage: "text.bubble")
                        }
                    }
                }
            } else {
                StatusHint()
            }
        }
        .navigationTitle(Overview.name(of: model.status?.projectPath(projectId) ?? "Projekt"))
        .navigationBarTitleDisplayMode(.large)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) { NewButton(projectId: projectId) }
        }
        .refreshable { await model.fetchStatus() }
    }

    private func sortedByColumn(_ tasks: [CockpitTask], _ st: CockpitStatus) -> [CockpitTask] {
        let order = Dictionary(uniqueKeysWithValues: CockpitStatus.columns.enumerated().map { ($1, $0) })
        return tasks.enumerated()
            .sorted { (order[st.column(of: $0.1)] ?? 9, $0.0) < (order[st.column(of: $1.1)] ?? 9, $1.0) }
            .map(\.1)
    }
}
