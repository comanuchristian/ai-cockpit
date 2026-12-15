// Stand des Cockpits (entschlüsseltes JSON). Bewusst nachsichtig gelesen:
// fehlende oder unbekannte Felder und Status-Werte führen nie zum Absturz.

import Foundation

struct Project: Identifiable, Hashable {
    var id: String
    var path: String
}

struct QuestionOption: Hashable {
    var label: String
    var description: String
}

struct Question: Hashable {
    var question: String
    var header: String
    var multiSelect: Bool
    var options: [QuestionOption]
}

struct Session: Identifiable, Hashable {
    var id: String
    var projectId: String
    var title: String
    var agent: String
    var status: String
    var lastActivity: Double
    var questions: [Question]
    var reply: String?

    /// Nachrichten an Claude sind nur für laufende Claude-Sitzungen möglich.
    var canSend: Bool { agent == "claude" && status != "exited" && status != "needs_input" }
}

struct CockpitTask: Identifiable, Hashable {
    var id: String
    var projectId: String
    var title: String
    var state: String
    var sessionId: String?
    var merged: Bool
    /// Im Kanban weggeräumt (nur erledigte) – wird nirgends angezeigt
    var archived: Bool = false

    var isDone: Bool { state == "done" || merged }
}

struct OrderResult: Identifiable, Hashable {
    var id: String
    var ok: Bool
    var text: String
    var at: Double
}

struct CockpitStatus {
    var ts: Double
    var computer: String?
    var projects: [Project]
    var sessions: [Session]
    /// Sichtbare Aufgaben (ohne archivierte)
    var tasks: [CockpitTask]
    /// Alle Aufgaben, auch archivierte (um Sitzungen erledigter Aufgaben zu erkennen)
    var allTasks: [CockpitTask]
    var results: [OrderResult]
    var pushEnabled: Bool?
    var pushAllowed: Bool?

    init(json d: [String: Any]) {
        ts = JSONValue.double(d["ts"]) ?? Date().timeIntervalSince1970
        computer = d["computer"] as? String
        projects = Self.list(d["projects"]).compactMap { p in
            guard let id = JSONValue.string(p["id"]) else { return nil }
            return Project(id: id, path: (p["path"] as? String) ?? id)
        }
        sessions = Self.list(d["sessions"]).compactMap { s in
            guard let id = JSONValue.string(s["id"]) else { return nil }
            let questions: [Question] = Self.list(s["questions"]).map { q in
                Question(question: (q["question"] as? String) ?? "",
                         header: (q["header"] as? String) ?? "",
                         multiSelect: JSONValue.bool(q["multiSelect"]) ?? false,
                         options: Self.list(q["options"]).map {
                             QuestionOption(label: ($0["label"] as? String) ?? "", description: ($0["description"] as? String) ?? "")
                         })
            }
            return Session(id: id,
                           projectId: JSONValue.string(s["projectId"]) ?? "",
                           title: (s["title"] as? String) ?? "Sitzung",
                           agent: (s["agent"] as? String) ?? "",
                           status: (s["status"] as? String) ?? "",
                           lastActivity: JSONValue.double(s["lastActivity"]) ?? 0,
                           questions: questions,
                           reply: (s["reply"] as? String).flatMap { $0.isEmpty ? nil : $0 })
        }
        allTasks = Self.list(d["tasks"]).compactMap { t in
            guard let id = JSONValue.string(t["id"]) else { return nil }
            return CockpitTask(id: id,
                               projectId: JSONValue.string(t["projectId"]) ?? "",
                               title: (t["title"] as? String) ?? "Aufgabe",
                               state: (t["state"] as? String) ?? "",
                               sessionId: JSONValue.string(t["sessionId"]),
                               merged: JSONValue.bool(t["merged"]) ?? false,
                               archived: JSONValue.bool(t["archived"]) ?? false)
        }
        tasks = allTasks.filter { !$0.archived }
        results = Self.list(d["results"]).compactMap { r in
            guard let id = JSONValue.string(r["id"]) else { return nil }
            return OrderResult(id: id, ok: JSONValue.bool(r["ok"]) ?? false,
                               text: (r["text"] as? String) ?? "", at: JSONValue.double(r["at"]) ?? 0)
        }
        let push = d["push"] as? [String: Any]
        pushEnabled = JSONValue.bool(push?["enabled"])
        pushAllowed = JSONValue.bool(push?["allowed"])
    }

    private static func list(_ v: Any?) -> [[String: Any]] {
        (v as? [Any])?.compactMap { $0 as? [String: Any] } ?? []
    }

    func project(_ id: String) -> Project? { projects.first { $0.id == id } }
    func session(_ id: String) -> Session? { sessions.first { $0.id == id } }

    func projectPath(_ id: String) -> String {
        projects.first { $0.id == id }?.path ?? "(Projekt gelöscht)"
    }

    /// Sitzungen in der Reihenfolge der Web-App: Rückfrage, fertig, arbeitet, startet, beendet, Rest.
    var sortedSessions: [Session] {
        sessions.sorted {
            let a = SessionStatus.order($0.status), b = SessionStatus.order($1.status)
            return a != b ? a < b : $0.lastActivity > $1.lastActivity
        }
    }

    /// Spalte einer Aufgabe wie im Kanban am Rechner (`columnOf` in KanbanBoard.tsx).
    /// Gestartet, aber Sitzung nicht mehr da → „Prüfen“ (nicht „In Arbeit“, sonst bleibt sie dort für immer).
    func column(of t: CockpitTask) -> String {
        if t.state == "done" || t.merged { return "Erledigt" }
        if t.state == "open" { return "Offen" }
        guard let s = sessions.first(where: { $0.id == t.sessionId }) else { return "Prüfen" }
        switch s.status {
        case "needs_input": return "Rückfrage"
        case "waiting", "exited": return "Prüfen"
        default: return "In Arbeit"
        }
    }

    static let columns = ["Rückfrage", "Prüfen", "In Arbeit", "Offen", "Erledigt"]
}

enum SessionStatus {
    static func label(_ s: Session) -> String {
        if s.agent == "shell" && s.status != "exited" { return "Terminal" }
        switch s.status {
        case "needs_input": return "Rückfrage"
        case "waiting": return "fertig"
        case "working": return "arbeitet"
        case "starting": return "startet"
        case "exited": return "beendet"
        case "": return "unbekannt"
        default: return s.status
        }
    }

    static func order(_ status: String) -> Int {
        ["needs_input": 0, "waiting": 1, "working": 2, "starting": 3, "exited": 4][status] ?? 9
    }
}
