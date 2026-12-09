import SwiftUI

struct RootView: View {
    @EnvironmentObject private var model: AppModel
    var body: some View {
        Group {
            if model.computers.isEmpty {
                WelcomeView()
            } else {
                MainTabs()
            }
        }
        .sheet(item: $model.sheet) { sheet in
            switch sheet {
            case .add: AddComputerSheet()
            case .pair(let link): PairSheet(link: link)
            case .new(let kind, let pid): NewView(initialKind: kind, initialProject: pid)
            }
        }
        .overlay(alignment: .bottom) {
            if let t = model.toast {
                ToastView(toast: t)
                    .padding(.horizontal, 12)
                    .padding(.bottom, 60)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
                    .onTapGesture { model.toast = nil }
            }
        }
        .animation(.easeOut(duration: 0.2), value: model.toast)
    }
}

struct ToastView: View {
    let toast: Toast

    var body: some View {
        Text(toast.text)
            .font(.subheadline)
            .foregroundStyle(toast.isError ? Color.white : Color(uiColor: .systemBackground))
            .frame(maxWidth: 696, alignment: .leading)
            .padding(.vertical, 12)
            .padding(.horizontal, 14)
            .background(toast.isError ? Theme.red : Color.primary, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            .shadow(color: .black.opacity(0.25), radius: 15, y: 8)
            .accessibilityAddTraits(.isStaticText)
    }
}

/// Noch kein Rechner gekoppelt.
struct WelcomeView: View {
    @EnvironmentObject private var model: AppModel

    var body: some View {
        NavigationStack {
            List {
                Section {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Mit deinem AI-Cockpit verbinden").font(.headline)
                        Step(n: 1, text: "Am Rechner im AI-Cockpit die Einstellungen öffnen (Zahnrad unten links).")
                        Step(n: 2, text: "Unter „Smartphone“ auf „Smartphone koppeln“ klicken.")
                        Step(n: 3, text: "Den QR-Code mit der Kamera oder hier in der App scannen.")
                    }
                    .padding(.vertical, 6)
                }
                Section {
                    Button { model.sheet = .add } label: {
                        Label("Rechner koppeln", systemImage: "qrcode.viewfinder")
                    }
                    .buttonStyle(PrimaryButtonStyle())
                    .listRowBackground(Color.clear)
                    .listRowInsets(EdgeInsets())
                }
                Section {
                    Text("Aufträge und Stand werden auf diesem Gerät verschlüsselt. Nur dein AI-Cockpit kann sie öffnen – der Server sieht nichts davon.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                        .listRowBackground(Color.clear)
                }
            }
            .navigationTitle("AI-Cockpit")
        }
    }

    private struct Step: View {
        let n: Int
        let text: String
        var body: some View {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text("\(n).").font(.subheadline.weight(.semibold)).foregroundStyle(Theme.accent)
                Text(text).font(.subheadline)
            }
        }
    }
}

/// Vier Bereiche: Jetzt (was braucht mich), Projekte, Aufgaben, Mehr. Neues über „+“ oben rechts.
struct MainTabs: View {
    @EnvironmentObject private var model: AppModel

    var body: some View {
        TabView(selection: $model.tab) {
            Screen(path: $model.nowPath) { NowView() }
                .tabItem { Label("Jetzt", systemImage: "bolt.horizontal.circle") }
                .badge(model.board?.needsMeCount ?? 0)
                .tag(AppTab.now)
            Screen(path: $model.projectsPath) { ProjectsView() }
                .tabItem { Label("Projekte", systemImage: "folder") }
                .tag(AppTab.projects)
            Screen(path: $model.tasksPath) { TasksView() }
                .tabItem { Label("Aufgaben", systemImage: "rectangle.split.3x1") }
                .tag(AppTab.tasks)
            Screen(path: .constant([]), showsNew: false) { MoreView() }
                .tabItem { Label("Mehr", systemImage: "ellipsis.circle") }
                .tag(AppTab.more)
        }
    }
}

/// Navigationsrahmen mit Kopfzeile (Rechner, Stand, Verbindungspunkt), „+“ und allen Zielen.
struct Screen<Content: View>: View {
    @EnvironmentObject private var model: AppModel
    @Binding var path: [Route]
    var showsNew = true
    @ViewBuilder var content: Content

    var body: some View {
        NavigationStack(path: $path) {
            content
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .principal) { header }
                    if model.computers.count > 1 {
                        ToolbarItem(placement: .topBarLeading) { ComputerMenu() }
                    }
                    if showsNew {
                        ToolbarItem(placement: .topBarTrailing) { NewButton(projectId: nil) }
                    }
                }
                .navigationDestination(for: Route.self) { route in
                    switch route {
                    case .session(let id): SessionDetailView(sessionId: id)
                    case .project(let id): ProjectDetailView(projectId: id)
                    case .finished(let pid): FinishedSessionsView(projectId: pid)
                    case .doneTasks(let pid): DoneTasksView(projectId: pid)
                    }
                }
        }
    }

    private var header: some View {
        let name = model.status?.computer ?? model.current?.name ?? "AI-Cockpit"
        let sub: String = {
            if let s = model.status { return "Stand \(TimeText.ago(s.ts))" }
            return model.statusError == nil ? "verbinde …" : "keine Verbindung"
        }()
        let dot: Color = model.statusError != nil ? Theme.red : (model.status != nil ? Theme.green : Color.secondary.opacity(0.4))
        return HStack(spacing: 8) {
            Circle().fill(dot).frame(width: 9, height: 9)
            VStack(spacing: 0) {
                Text(name).font(.headline).lineLimit(1)
                Text(sub).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
            }
        }
        .accessibilityElement(children: .combine)
    }
}

/// Rechner wechseln (nur bei mehreren gekoppelten Rechnern).
struct ComputerMenu: View {
    @EnvironmentObject private var model: AppModel

    var body: some View {
        Menu {
            ForEach(model.computers) { pc in
                Button {
                    model.select(pc.box)
                } label: {
                    if pc.box == model.currentBox { Label(pc.name, systemImage: "checkmark") } else { Text(pc.name) }
                }
            }
        } label: {
            Image(systemName: "desktopcomputer")
        }
        .accessibilityLabel("Rechner wechseln")
    }
}

/// „+“: neue Aufgabe oder Sitzung, optional im gegebenen Projekt.
struct NewButton: View {
    @EnvironmentObject private var model: AppModel
    let projectId: String?

    var body: some View {
        Menu {
            Button { model.sheet = .new(.task, projectId: projectId) } label: {
                Label("Neue Aufgabe", systemImage: "rectangle.badge.plus")
            }
            Button { model.sheet = .new(.session, projectId: projectId) } label: {
                Label("Neue Sitzung", systemImage: "text.bubble")
            }
        } label: {
            Image(systemName: "plus")
        }
        .disabled(model.status?.projects.isEmpty ?? true)
        .accessibilityLabel("Neu")
    }
}

/// Hinweis, solange kein Stand da ist oder ein Fehler vorliegt.
struct StatusHint: View {
    @EnvironmentObject private var model: AppModel

    var body: some View {
        if let err = model.statusError {
            Label(err, systemImage: "exclamationmark.triangle")
                .font(.footnote)
                .foregroundStyle(.secondary)
        } else if model.status == nil {
            HStack(spacing: 8) {
                ProgressView()
                Text("Lade …").foregroundStyle(.secondary)
            }
        }
    }
}
