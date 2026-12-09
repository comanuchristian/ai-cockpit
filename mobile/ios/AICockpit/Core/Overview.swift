// Ordnen für die Übersicht: Welche Sitzung braucht mich, welche ist erledigt, wie hängen Projekte zusammen.
// Reine Logik ohne Oberfläche (getestet in LogicTests).

import Foundation

/// Wohin eine Sitzung in der Übersicht gehört (Reihenfolge = Wichtigkeit).
enum Bucket: Int, CaseIterable, Comparable {
    case question  // Claude fragt etwas
    case review    // Claude ist fertig – ansehen
    case working   // läuft gerade
    case idle      // ruht: länger nichts passiert, Terminals
    case done      // beendet, Aufgabe erledigt oder vom Nutzer ausgeblendet

    static func < (a: Bucket, b: Bucket) -> Bool { a.rawValue < b.rawValue }

    /// Zählt für „braucht dich“ (Abzeichen, oben in der Übersicht).
    var needsMe: Bool { self == .question || self == .review }

    var title: String {
        switch self {
        case .question: return "Rückfrage"
        case .review: return "Fertig – ansehen"
        case .working: return "Arbeitet"
        case .idle: return "Ruht"
        case .done: return "Erledigt"
        }
    }
}

enum Overview {
    /// „Fertig“ ohne Reaktion länger als das gilt als ruhend und rutscht aus der Übersicht.
    static let idleAfter: Double = 24 * 3600

    /// Ausgeblendete Sitzungen: Sitzungs-id → lastActivity beim Ausblenden.
    /// Tut sich danach etwas (neue lastActivity), ist die Sitzung wieder sichtbar.
    static func bucket(_ s: Session, task: CockpitTask?, dismissedAt: Double?, now: Double) -> Bucket {
        if s.status == "needs_input" { return .question } // Rückfragen nie verstecken
        if s.status == "exited" { return .done }
        if let t = task, t.state == "done" || t.merged { return .done }
        if let d = dismissedAt, d >= s.lastActivity { return .done }
        if s.agent == "shell" { return .idle }
        switch s.status {
        case "working", "starting": return .working
        case "waiting": return now - s.lastActivity > idleAfter ? .idle : .review
        default: return .idle
        }
    }

    /// Letzter Teil des Pfads („Kunde A / Webshop“ → „Webshop“).
    static func name(of path: String) -> String {
        path.components(separatedBy: " / ").last ?? path
    }

    /// Ordner eines Projekts („Kunde A / Webshop“ → „Kunde A“, oberste Ebene → "").
    static func folder(of path: String) -> String {
        let parts = path.components(separatedBy: " / ")
        return parts.dropLast().joined(separator: " / ")
    }

    /// Projekte nach Ordnern gruppiert, Ordner und Projekte alphabetisch, oberste Ebene zuerst.
    static func grouped(_ projects: [Project]) -> [(folder: String, projects: [Project])] {
        let groups = Dictionary(grouping: projects) { folder(of: $0.path) }
        return groups.keys
            .sorted { a, b in a.isEmpty != b.isEmpty ? a.isEmpty : a.localizedStandardCompare(b) == .orderedAscending }
            .map { k in (k, groups[k]!.sorted { name(of: $0.path).localizedStandardCompare(name(of: $1.path)) == .orderedAscending }) }
    }

    /// Suche: alle Wörter müssen vorkommen (Groß-/Kleinschreibung und Akzente egal).
    static func matches(_ query: String, _ fields: [String]) -> Bool {
        let words = query.split(whereSeparator: \.isWhitespace).map(String.init)
        guard !words.isEmpty else { return true }
        let hay = fields.joined(separator: " ")
        return words.allSatisfy { hay.range(of: $0, options: [.caseInsensitive, .diacriticInsensitive]) != nil }
    }
}

/// Stand plus Ausblendungen: alles, was die Ansichten zum Ordnen brauchen.
struct Board {
    let status: CockpitStatus
    let dismissed: [String: Double]
    let now: Double

    init(status: CockpitStatus, dismissed: [String: Double], now: Double = Date().timeIntervalSince1970) {
        self.status = status
        self.dismissed = dismissed
        self.now = now
    }

    func task(for s: Session) -> CockpitTask? {
        status.tasks.first { $0.sessionId == s.id }
    }

    func bucket(_ s: Session) -> Bucket {
        Overview.bucket(s, task: task(for: s), dismissedAt: dismissed[s.id], now: now)
    }

    func isDismissed(_ s: Session) -> Bool {
        if let d = dismissed[s.id] { return d >= s.lastActivity }
        return false
    }

    /// Sitzungen, sortiert nach Wichtigkeit, dann neueste zuerst.
    func sessions(projectId: String? = nil, in buckets: Set<Bucket> = Set(Bucket.allCases)) -> [Session] {
        let pairs: [(Session, Bucket)] = status.sessions
            .filter { projectId == nil || $0.projectId == projectId }
            .map { ($0, bucket($0)) }
            .filter { buckets.contains($0.1) }
        return pairs
            .sorted { (a: (Session, Bucket), b: (Session, Bucket)) -> Bool in
                a.1 != b.1 ? a.1 < b.1 : a.0.lastActivity > b.0.lastActivity
            }
            .map { $0.0 }
    }

    /// Anzahl „braucht dich“ (Rückfrage + fertig).
    var needsMeCount: Int { status.sessions.filter { bucket($0).needsMe }.count }

    func counts(projectId: String) -> [Bucket: Int] {
        var c: [Bucket: Int] = [:]
        for s in status.sessions where s.projectId == projectId { c[bucket(s), default: 0] += 1 }
        return c
    }

    /// Projekte mit laufender Arbeit oder offenen Aufgaben, zuletzt aktive zuerst.
    var activeProjects: [Project] {
        var last: [String: Double] = [:]
        for s in status.sessions where bucket(s) <= .working {
            last[s.projectId] = max(last[s.projectId] ?? 0, s.lastActivity)
        }
        for t in status.tasks where status.column(of: t) != "Erledigt" && last[t.projectId] == nil {
            last[t.projectId] = 0
        }
        return status.projects
            .filter { last[$0.id] != nil }
            .sorted { (a: Project, b: Project) -> Bool in
                let x = last[a.id] ?? 0, y = last[b.id] ?? 0
                return x != y ? x > y : a.path < b.path
            }
    }
}
