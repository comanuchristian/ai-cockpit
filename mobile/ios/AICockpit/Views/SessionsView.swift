import SwiftUI

/// „Jetzt“: nur, was gerade zählt – Rückfragen, fertige Sitzungen, laufende. Ruhendes und Erledigtes dahinter.
struct NowView: View {
    @EnvironmentObject private var model: AppModel
    @State private var query = ""

    var body: some View {
        List {
            if model.statusError != nil || model.status == nil {
                Section { StatusHint() }
            }
            PendingSection()
            if let board = model.board {
                if query.isEmpty { overview(board) } else { results(board) }
            }
        }
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .automatic),
                    prompt: "Sitzung oder Projekt suchen")
        .refreshable { await model.fetchStatus() }
    }

    @ViewBuilder
    private func overview(_ board: Board) -> some View {
        let active = board.sessions(in: [.question, .review, .working])
        let restCount = board.sessions(in: [.idle, .done]).count
        if active.isEmpty {
            Section {
                VStack(spacing: 8) {
                    Image(systemName: "checkmark.circle").font(.largeTitle).foregroundStyle(Theme.green)
                    Text("Nichts zu tun").font(.headline)
                    Text("Keine Rückfragen und nichts Neues. Über „+“ startest du eine Aufgabe oder Sitzung.")
                        .font(.subheadline).foregroundStyle(.secondary).multilineTextAlignment(.center)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 24)
            }
        }
        ForEach([Bucket.question, .review, .working], id: \.self) { b in
            let list = active.filter { board.bucket($0) == b }
            if !list.isEmpty {
                Section {
                    ForEach(list) { s in SessionRow(session: s, board: board) }
                } header: {
                    BucketHeader(bucket: b, count: list.count)
                } footer: {
                    if b == .review { Text("Nach links wischen: als erledigt ausblenden.") }
                }
            }
        }
        if restCount > 0 {
            Section {
                NavigationLink(value: Route.finished(projectId: nil)) {
                    Label("Erledigt & ruhend", systemImage: "archivebox")
                        .badge(restCount)
                }
            }
        }
    }

    /// Suche über alle Sitzungen (auch erledigte) und Projekte.
    @ViewBuilder
    private func results(_ board: Board) -> some View {
        let st = board.status
        let projects = st.projects.filter { Overview.matches(query, [$0.path]) }
        let sessions = board.sessions().filter {
            Overview.matches(query, [$0.title, st.projectPath($0.projectId), $0.reply ?? ""])
        }
        if !projects.isEmpty {
            Section("Projekte") {
                ForEach(projects.prefix(20)) { p in ProjectRow(project: p, board: board) }
            }
        }
        if !sessions.isEmpty {
            Section("Sitzungen") {
                ForEach(sessions.prefix(50)) { s in SessionRow(session: s, board: board, showsBucket: true) }
            }
        }
        if projects.isEmpty && sessions.isEmpty {
            Section { Text("Nichts gefunden.").foregroundStyle(.secondary) }
        }
    }
}

struct BucketHeader: View {
    let bucket: Bucket
    let count: Int

    var body: some View {
        HStack(spacing: 6) {
            Circle().fill(Theme.bucketColor(bucket)).frame(width: 8, height: 8)
            Text("\(bucket.title) (\(count))")
        }
    }
}

/// Ruhende und erledigte Sitzungen, optional nur eines Projekts.
struct FinishedSessionsView: View {
    @EnvironmentObject private var model: AppModel
    let projectId: String?

    var body: some View {
        List {
            if let board = model.board {
                let idle = board.sessions(projectId: projectId, in: [.idle])
                let done = board.sessions(projectId: projectId, in: [.done])
                if idle.isEmpty && done.isEmpty {
                    Text("Keine.").foregroundStyle(.secondary)
                }
                if !idle.isEmpty {
                    Section {
                        ForEach(idle) { s in SessionRow(session: s, board: board, showsProject: projectId == nil) }
                    } header: {
                        BucketHeader(bucket: .idle, count: idle.count)
                    } footer: {
                        Text("Fertig, aber seit über einem Tag unverändert, und Terminals.")
                    }
                }
                if !done.isEmpty {
                    Section {
                        ForEach(done) { s in SessionRow(session: s, board: board, showsProject: projectId == nil) }
                    } header: {
                        BucketHeader(bucket: .done, count: done.count)
                    } footer: {
                        Text("Beendet, Aufgabe erledigt oder hier ausgeblendet. Ausgeblendete kommen zurück, sobald sich in der Sitzung etwas tut.")
                    }
                }
            } else {
                StatusHint()
            }
        }
        .navigationTitle("Erledigt & ruhend")
        .refreshable { await model.fetchStatus() }
    }
}

/// Abgeschickte Aufträge, deren Ergebnis noch aussteht.
struct PendingSection: View {
    @EnvironmentObject private var model: AppModel

    var body: some View {
        let list = model.pending.filter { $0.box == model.currentBox }
        if !list.isEmpty {
            Section("Unterwegs") {
                ForEach(list, id: \.id) { p in
                    HStack(spacing: 10) {
                        ProgressView()
                        VStack(alignment: .leading, spacing: 2) {
                            Text(p.label).lineLimit(1)
                            Text("wartet auf den Rechner · \(TimeText.ago(p.at))")
                                .font(.caption).foregroundStyle(.secondary)
                        }
                    }
                }
            }
        }
    }
}

/// Kompakte Zeile: Titel, Projekt, Zeit und eine Zeile Inhalt (Frage oder Ende der Antwort). Tippen öffnet die Sitzung.
struct SessionRow: View {
    @EnvironmentObject private var model: AppModel
    let session: Session
    let board: Board
    var showsProject = true
    var showsBucket = false

    var body: some View {
        let bucket = board.bucket(session)
        NavigationLink(value: Route.session(session.id)) {
            HStack(alignment: .top, spacing: 10) {
                Image(systemName: Theme.bucketSymbol(bucket, session: session))
                    .font(.body)
                    .foregroundStyle(Theme.bucketColor(bucket))
                    .frame(width: 22)
                    .padding(.top, 1)
                VStack(alignment: .leading, spacing: 3) {
                    HStack(alignment: .firstTextBaseline) {
                        Text(session.title).font(.body.weight(.medium)).lineLimit(1)
                        Spacer(minLength: 4)
                        Text(TimeText.short(session.lastActivity)).font(.caption).foregroundStyle(.secondary)
                    }
                    if showsProject || showsBucket {
                        Text(subline(bucket)).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                    }
                    if let line = preview {
                        Text(line)
                            .font(.subheadline)
                            .foregroundStyle(bucket == .question ? Theme.orange : .secondary)
                            .lineLimit(2)
                    }
                }
            }
            .padding(.vertical, 2)
        }
        .swipeActions(edge: .trailing) {
            if board.isDismissed(session) {
                Button { model.restore(session) } label: { Label("Einblenden", systemImage: "arrow.uturn.backward") }
                    .tint(Theme.blue)
            } else if bucket != .done && bucket != .question {
                Button { model.dismiss(session) } label: { Label("Erledigt", systemImage: "checkmark") }
                    .tint(Theme.green)
            }
        }
    }

    private func subline(_ bucket: Bucket) -> String {
        var parts: [String] = []
        if showsProject { parts.append(board.status.projectPath(session.projectId)) }
        if showsBucket { parts.append(SessionStatus.label(session)) }
        return parts.joined(separator: " · ")
    }

    private var preview: String? {
        if let q = session.questions.first { return q.question.isEmpty ? q.header : q.question }
        guard let r = session.reply else { return nil }
        // Ende der Antwort: Dort steht meist das Ergebnis oder die Frage
        // Markdown-Zeichen am Zeilenanfang (Listen, Überschriften, Zitate) weglassen
        let lines = r.split(whereSeparator: \.isNewline)
            .map { $0.trimmingCharacters(in: CharacterSet(charactersIn: "-*#> \t")) }
            .filter { !$0.isEmpty }
        return lines.suffix(2).joined(separator: " ")
    }
}

/// Eine Sitzung im Ganzen: Rückfrage, letzte Antwort, Antwortfeld unten.
struct SessionDetailView: View {
    @EnvironmentObject private var model: AppModel
    let sessionId: String
    @State private var sending = false
    @State private var confirmArchive = false
    @FocusState private var fieldFocused: Bool

    var body: some View {
        Group {
            if let board = model.board, let s = board.status.session(sessionId) {
                content(s, board)
            } else if model.status == nil {
                StatusHint().frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                ContentUnavailableView("Sitzung nicht mehr da", systemImage: "terminal",
                                       description: Text("Sie wurde am Rechner geschlossen oder archiviert."))
            }
        }
        .navigationBarTitleDisplayMode(.inline)
    }

    private func content(_ s: Session, _ board: Board) -> some View {
        let bucket = board.bucket(s)
        let task = board.task(for: s)
        return ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                VStack(alignment: .leading, spacing: 6) {
                    Text(s.title).font(.title3.weight(.semibold))
                    HStack(spacing: 8) {
                        StatusPill(session: s)
                        Text(TimeText.ago(s.lastActivity)).font(.footnote).foregroundStyle(.secondary)
                    }
                    if board.status.project(s.projectId) != nil {
                        Button { model.open(.project(s.projectId)) } label: {
                            Label(board.status.projectPath(s.projectId), systemImage: "folder")
                                .font(.subheadline)
                        }
                    } else {
                        Label(board.status.projectPath(s.projectId), systemImage: "folder")
                            .font(.subheadline).foregroundStyle(.secondary)
                    }
                    if let task {
                        Label("Aufgabe: \(task.title) · \(board.status.column(of: task))", systemImage: "rectangle.split.3x1")
                            .font(.footnote).foregroundStyle(.secondary)
                    }
                }

                if !s.questions.isEmpty {
                    AnswerForm(session: s)
                } else if s.status == "needs_input" {
                    Label("Claude wartet auf eine Bestätigung (z. B. Erlaubnis). Bitte am Rechner beantworten.",
                          systemImage: "desktopcomputer")
                        .font(.subheadline)
                        .padding(10)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(Theme.orange.opacity(0.1), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                }

                if let reply = s.reply {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("LETZTE ANTWORT").font(.caption2.weight(.semibold)).foregroundStyle(.secondary)
                        ReplyText(text: reply)
                    }
                } else if s.questions.isEmpty {
                    Text(s.agent == "shell" ? "Terminal – Inhalt nur am Rechner." : "Noch keine Antwort.")
                        .foregroundStyle(.secondary)
                }
            }
            .padding()
            .frame(maxWidth: 720, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
        .scrollDismissesKeyboard(.interactively)
        .refreshable { await model.fetchStatus() }
        .safeAreaInset(edge: .bottom) {
            if s.canSend { sendBar(s) }
        }
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Menu {
                    if board.isDismissed(s) {
                        Button { model.restore(s) } label: { Label("Wieder einblenden", systemImage: "arrow.uturn.backward") }
                    } else if bucket != .done && bucket != .question {
                        Button { model.dismiss(s) } label: { Label("Auf dem Handy ausblenden", systemImage: "eye.slash") }
                    }
                    if let task, !task.isDone {
                        Button { Task { _ = await model.markDone(task) } } label: {
                            Label("Aufgabe erledigt", systemImage: "checkmark.circle")
                        }
                    }
                    if s.status != "exited" {
                        Button(role: .destructive) { confirmArchive = true } label: {
                            Label("Am Rechner archivieren", systemImage: "archivebox")
                        }
                    }
                } label: {
                    Image(systemName: "ellipsis.circle")
                }
                .accessibilityLabel("Aktionen")
            }
        }
        .confirmationDialog("Sitzung am Rechner archivieren?", isPresented: $confirmArchive, titleVisibility: .visible) {
            Button("Archivieren", role: .destructive) { Task { _ = await model.archive(s) } }
        } message: {
            Text("Der Prozess endet, das Gespräch bleibt im Archiv des Cockpits und lässt sich dort fortsetzen.")
        }
    }

    private func draft(_ id: String) -> Binding<String> {
        Binding(get: { model.drafts[id] ?? "" }, set: { model.drafts[id] = $0 })
    }

    private func sendBar(_ s: Session) -> some View {
        let text = draft(s.id)
        let empty = text.wrappedValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        return HStack(alignment: .bottom, spacing: 8) {
            TextField(s.status == "waiting" ? "Antwort an Claude …" : "Nachricht (wartet, bis Claude fertig ist) …",
                      text: text, axis: .vertical)
                .lineLimit(1...6)
                .focused($fieldFocused)
                .padding(.vertical, 9)
                .padding(.horizontal, 12)
                .background(Color(uiColor: .secondarySystemBackground), in: RoundedRectangle(cornerRadius: 18, style: .continuous))
            Button {
                let t = text.wrappedValue.trimmingCharacters(in: .whitespacesAndNewlines)
                guard !t.isEmpty else { return }
                sending = true
                Task {
                    if await model.send(text: t, to: s) { fieldFocused = false }
                    sending = false
                }
            } label: {
                Group {
                    if sending { ProgressView().tint(Theme.onAccent) } else { Image(systemName: "arrow.up").font(.body.weight(.bold)) }
                }
                .frame(width: 38, height: 38)
                .foregroundStyle(Theme.onAccent)
                .background(Theme.accent, in: Circle())
            }
            .disabled(sending || empty)
            .opacity(sending || empty ? 0.5 : 1)
            .accessibilityLabel("Senden")
        }
        .padding(.horizontal)
        .padding(.vertical, 8)
        .background(.bar)
    }
}

/// Antworttext mit einfachem Markdown (fett, kursiv, Code, Links); Zeilenumbrüche bleiben.
struct ReplyText: View {
    let text: String

    var body: some View {
        let attributed = (try? AttributedString(markdown: text,
                                                 options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace)))
            ?? AttributedString(text)
        Text(attributed)
            .font(.subheadline)
            .textSelection(.enabled)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(12)
            .background(Color.primary.opacity(0.05), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }
}

/// Offene Rückfrage von Claude (AskUserQuestion): Optionen antippen und abschicken.
/// Der Rechner tippt die Auswahl ins Terminal; Freitext („Type something else“) geht nur am Rechner.
struct AnswerForm: View {
    @EnvironmentObject private var model: AppModel
    let session: Session
    /// Auswahl je Frage (Indizes der Optionen)
    @State private var picked: [Int: Set<Int>] = [:]
    @State private var sending = false

    var body: some View {
        let complete = session.questions.indices.allSatisfy { !(picked[$0] ?? []).isEmpty }
        VStack(alignment: .leading, spacing: 14) {
            ForEach(Array(session.questions.enumerated()), id: \.offset) { qi, q in
                VStack(alignment: .leading, spacing: 6) {
                    if !q.header.isEmpty {
                        Text(q.header.uppercased()).font(.caption2.weight(.semibold)).foregroundStyle(Theme.orange)
                    }
                    Text(q.question).font(.subheadline.weight(.semibold))
                    if q.multiSelect {
                        Text("Mehrere möglich").font(.caption).foregroundStyle(.secondary)
                    }
                    ForEach(Array(q.options.enumerated()), id: \.offset) { oi, o in
                        let on = picked[qi]?.contains(oi) ?? false
                        Button {
                            toggle(qi, oi, multi: q.multiSelect)
                        } label: {
                            HStack(alignment: .firstTextBaseline, spacing: 10) {
                                Image(systemName: q.multiSelect ? (on ? "checkmark.square.fill" : "square")
                                                                : (on ? "largecircle.fill.circle" : "circle"))
                                    .foregroundStyle(on ? Theme.orange : .secondary)
                                VStack(alignment: .leading, spacing: 1) {
                                    Text(o.label).foregroundStyle(.primary)
                                    if !o.description.isEmpty {
                                        Text(o.description).font(.caption).foregroundStyle(.secondary)
                                    }
                                }
                                Spacer(minLength: 0)
                            }
                            .padding(.vertical, 8)
                            .padding(.horizontal, 10)
                            .background(on ? Theme.orange.opacity(0.15) : Color.primary.opacity(0.04),
                                        in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .disabled(sending)
                    }
                }
            }
            Button {
                let answers = session.questions.indices.map { Array(picked[$0] ?? []).sorted() }
                sending = true
                Task {
                    _ = await model.answer(session, answers)
                    sending = false
                }
            } label: {
                if sending { ProgressView().tint(Theme.onAccent) } else { Text("Antwort senden") }
            }
            .buttonStyle(PrimaryButtonStyle())
            .disabled(!complete || sending)
            Text("\(Image(systemName: "desktopcomputer"))  Freitext und Erlaubnisfragen bitte am Rechner.")
                .font(.caption)
                .foregroundStyle(.secondary)
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Theme.orange.opacity(0.08), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        // Neue Frage in derselben Sitzung: Auswahl zurücksetzen
        .onChange(of: session.questions.map(\.question)) { _, _ in picked = [:] }
    }

    private func toggle(_ qi: Int, _ oi: Int, multi: Bool) {
        var set = picked[qi] ?? []
        if multi {
            if set.contains(oi) { set.remove(oi) } else { set.insert(oi) }
        } else {
            set = [oi]
        }
        picked[qi] = set
    }
}
