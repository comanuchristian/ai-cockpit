import SwiftUI

struct SessionsView: View {
    @EnvironmentObject private var model: AppModel

    var body: some View {
        ScrollViewReader { proxy in
            List {
                if model.statusError != nil || model.status == nil {
                    Section { StatusHint() }
                }
                PendingSection()
                if let status = model.status {
                    let list = status.sortedSessions
                    if list.isEmpty {
                        Section {
                            Text("Keine laufenden Sitzungen. Starte eine unter „Neu“.")
                                .foregroundStyle(.secondary)
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 20)
                        }
                    }
                    ForEach(list) { s in
                        Section {
                            SessionCard(session: s, projectPath: status.projectPath(s.projectId))
                        }
                        .id(s.id)
                        .listRowBackground(model.focusSessionId == s.id ? Theme.accent.opacity(0.15) : nil)
                    }
                }
            }
            .listSectionSpacing(.compact)
            .refreshable { await model.fetchStatus() }
            .scrollDismissesKeyboard(.interactively)
            .onChange(of: model.focusSessionId) { _, id in scroll(proxy, to: id) }
            .onChange(of: model.status?.sessions.count) { _, _ in scroll(proxy, to: model.focusSessionId) }
            .onAppear { scroll(proxy, to: model.focusSessionId) }
        }
    }

    private func scroll(_ proxy: ScrollViewProxy, to id: String?) {
        guard let id, model.status?.sessions.contains(where: { $0.id == id }) == true else { return }
        withAnimation { proxy.scrollTo(id, anchor: .top) }
        // Hervorhebung nach kurzer Zeit wieder entfernen
        Task {
            try? await Task.sleep(nanoseconds: 3_000_000_000)
            if model.focusSessionId == id { model.focusSessionId = nil }
        }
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

struct SessionCard: View {
    @EnvironmentObject private var model: AppModel
    let session: Session
    let projectPath: String
    @State private var sending = false

    private let shortLength = 320

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .top, spacing: 8) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(session.title).font(.headline)
                    Text([projectPath, TimeText.ago(session.lastActivity)].filter { !$0.isEmpty }.joined(separator: " · "))
                        .font(.footnote).foregroundStyle(.secondary)
                }
                Spacer(minLength: 0)
                StatusPill(session: session)
            }

            ForEach(Array(session.questions.enumerated()), id: \.offset) { _, q in
                QuestionView(question: q)
            }

            if let reply = session.reply { replyView(reply) }

            if session.canSend { sendField }
        }
        .padding(.vertical, 4)
    }

    // Eingeklappt das Ende zeigen: Dort steht meist das Ergebnis oder Claudes Frage.
    private func replyView(_ reply: String) -> some View {
        let long = reply.count > shortLength
        let open = model.expandedReplies.contains(session.id)
        let shown: String = {
            guard long && !open else { return reply }
            var tail = String(reply.suffix(shortLength))
            if let sp = tail.firstIndex(where: { $0.isWhitespace }) { tail = String(tail[tail.index(after: sp)...]) }
            return "… " + tail
        }()
        return VStack(alignment: .leading, spacing: 6) {
            Text(shown)
                .font(.subheadline)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
            if long {
                Text(open ? "Weniger zeigen" : "Ganze Antwort zeigen")
                    .font(.caption.weight(.medium))
                    .foregroundStyle(Theme.accent)
            }
        }
        .padding(10)
        .background(Color.primary.opacity(0.05), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        .contentShape(Rectangle())
        .onTapGesture {
            guard long else { return }
            if open { model.expandedReplies.remove(session.id) } else { model.expandedReplies.insert(session.id) }
        }
        .accessibilityHint(long ? "Tippen für die ganze Antwort" : "")
    }

    private var draft: Binding<String> {
        Binding(get: { model.drafts[session.id] ?? "" }, set: { model.drafts[session.id] = $0 })
    }

    private var sendField: some View {
        HStack(alignment: .bottom, spacing: 8) {
            TextField(session.status == "waiting" ? "Antwort an Claude …" : "Nachricht (wartet, bis Claude fertig ist) …",
                      text: draft, axis: .vertical)
                .lineLimit(1...6)
                .padding(.vertical, 8)
                .padding(.horizontal, 10)
                .background(Color.primary.opacity(0.06), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            Button {
                let text = draft.wrappedValue.trimmingCharacters(in: .whitespacesAndNewlines)
                guard !text.isEmpty else { return }
                sending = true
                Task {
                    _ = await model.send(text: text, to: session)
                    sending = false
                }
            } label: {
                if sending { ProgressView().tint(Theme.onAccent) } else { Image(systemName: "arrow.up") }
            }
            .buttonStyle(PrimaryButtonStyle())
            .frame(width: 52)
            .disabled(sending || draft.wrappedValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            .accessibilityLabel("Senden")
        }
    }
}

/// Offene Rückfrage von Claude – nur zum Lesen, beantwortet wird am Rechner.
struct QuestionView: View {
    let question: Question

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            if !question.header.isEmpty {
                Text(question.header.uppercased()).font(.caption2.weight(.semibold)).foregroundStyle(Theme.orange)
            }
            Text(question.question).font(.subheadline.weight(.semibold))
            ForEach(Array(question.options.enumerated()), id: \.offset) { _, o in
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    Image(systemName: question.multiSelectSymbol).font(.caption2)
                    Text(o.description.isEmpty ? o.label : "\(o.label) – \(o.description)")
                }
                .font(.subheadline)
                .foregroundStyle(.secondary)
            }
            Text("\(Image(systemName: "desktopcomputer"))  Auswahl bitte am Rechner treffen.")
                .font(.caption)
                .foregroundStyle(.secondary)
                .padding(.top, 2)
        }
        .padding(10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Theme.orange.opacity(0.1), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
    }
}

private extension Question {
    var multiSelectSymbol: String { multiSelect ? "square" : "circle" }
}
