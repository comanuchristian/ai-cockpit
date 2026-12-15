// Zustand der App: gekoppelte Rechner, aktueller Stand, offene Aufträge, Push-Token.
// Alles, was das Gerät verlässt, wird vorher mit CockpitCrypto verschlüsselt.

import CryptoKit
import Foundation
import SwiftUI
import UIKit
import UserNotifications

struct PendingOrder: Codable, Hashable {
    var id: String
    var box: String
    var label: String
    var at: Double
}

struct Toast: Equatable, Identifiable {
    let id = UUID()
    var text: String
    var isError: Bool
}

enum AppTab: Hashable { case now, projects, tasks, more }

/// Ziele innerhalb eines Tabs (NavigationStack).
enum Route: Hashable {
    case session(String)
    case project(String)
    /// Ruhende und erledigte Sitzungen (nil = alle Projekte)
    case finished(projectId: String?)
    /// Erledigte Aufgaben (nil = alle Projekte)
    case doneTasks(projectId: String?)
}

enum NewKind: String { case task, session }

/// Blatt über der App: Rechner hinzufügen, Kopplung bestätigen oder Neues anlegen.
/// Ein gemeinsames Blatt, damit der Wechsel von „hinzufügen“ zu „koppeln“ sauber klappt.
enum RootSheet: Identifiable, Equatable {
    case add
    case pair(PairLink)
    case new(NewKind?, projectId: String?)

    var id: String {
        switch self {
        case .add: return "add"
        case .pair(let l): return "pair-" + l.box + l.token
        case .new: return "new"
        }
    }
}

@MainActor
final class AppModel: ObservableObject {
    static let shared = AppModel()

    @Published private(set) var computers: [Computer] = []
    @Published private(set) var currentBox: String?
    @Published private(set) var status: CockpitStatus?
    @Published private(set) var statusError: String?
    @Published private(set) var pending: [PendingOrder] = []
    @Published var toast: Toast?
    @Published var tab: AppTab = .now
    @Published var nowPath: [Route] = []
    @Published var projectsPath: [Route] = []
    @Published var tasksPath: [Route] = []
    @Published var sheet: RootSheet?
    @Published var drafts: [String: String] = [:]
    /// Ausgeblendete Sitzungen je Rechner: box → (Sitzungs-id → lastActivity beim Ausblenden)
    @Published private(set) var dismissedByBox: [String: [String: Double]] = [:]

    /// Schlüssel dieser Installation (nil nur, wenn der Schlüsselbund versagt)
    let key: P256.KeyAgreement.PrivateKey?
    private(set) var pushToken: String?

    private let pollInterval: UInt64 = 4_000_000_000
    private var pollTask: Task<Void, Never>?
    private var toastTask: Task<Void, Never>?
    private let pendingKey = "pending.v1"
    private let currentKey = "current.v1"
    private let dismissedKey = "dismissed.v1"

    init() {
        key = DeviceKey.load(create: true)
        computers = ComputerStore.load()
        let saved = UserDefaults.standard.string(forKey: currentKey)
        currentBox = computers.first { $0.box == saved }?.box ?? computers.first?.box
        if let data = UserDefaults.standard.data(forKey: pendingKey),
           let list = try? JSONDecoder().decode([PendingOrder].self, from: data) {
            pending = list
        }
        if let data = UserDefaults.standard.data(forKey: dismissedKey),
           let map = try? JSONDecoder().decode([String: [String: Double]].self, from: data) {
            dismissedByBox = map
        }
        #if DEBUG
        // Nur Entwicklung: Kopplungs-Link per Startargument, z. B. im Simulator
        //   xcrun simctl launch booted de.comanu.aicockpit -debugPairLink "http://localhost:8787/pair#pair=…"
        if let l = UserDefaults.standard.string(forKey: "debugPairLink"), let link = PairLink.parse(l) {
            if UserDefaults.standard.bool(forKey: "debugAutoPair") {
                Task { await pair(link, deviceName: "Simulator") }
            } else {
                sheet = .pair(link)
            }
        }
        // Startansicht für Bildschirmfotos: -debugTab projects|tasks|more, -debugRoute finished|project:<id>|session:<id>
        switch UserDefaults.standard.string(forKey: "debugTab") {
        case "projects": tab = .projects
        case "tasks": tab = .tasks
        case "more": tab = .more
        default: break
        }
        if UserDefaults.standard.string(forKey: "debugTab") != nil || UserDefaults.standard.string(forKey: "debugRoute") != nil {
            Task { await fetchStatus() }
        }
        if let r = UserDefaults.standard.string(forKey: "debugRoute") {
            let route: Route? = r == "finished" ? .finished(projectId: nil)
                : r.hasPrefix("project:") ? .project(String(r.dropFirst(8)))
                : r.hasPrefix("session:") ? .session(String(r.dropFirst(8))) : nil
            if let route {
                switch tab {
                case .projects: projectsPath = [route]
                case .tasks: tasksPath = [route]
                default: nowPath = [route]
                }
            }
        }
        #endif
    }

    var current: Computer? { computers.first { $0.box == currentBox } }
    var deviceId: String? { key.map { CockpitCrypto.deviceId($0.publicKey) } }

    /// Stand samt Ausblendungen des gewählten Rechners (nil, solange kein Stand da ist).
    var board: Board? {
        status.map { Board(status: $0, dismissed: dismissedByBox[currentBox ?? ""] ?? [:]) }
    }

    // MARK: - Ausblenden („Erledigt“ am Handy)

    /// Sitzung aus der Übersicht nehmen, bis sich in ihr wieder etwas tut. Am Rechner ändert sich nichts.
    func dismiss(_ s: Session) {
        guard let box = currentBox else { return }
        dismissedByBox[box, default: [:]][s.id] = s.lastActivity
        persistDismissed()
    }

    func restore(_ s: Session) {
        guard let box = currentBox else { return }
        dismissedByBox[box]?[s.id] = nil
        persistDismissed()
    }

    /// Einträge zu Sitzungen, die es nicht mehr gibt, verwerfen (Speicher bleibt klein).
    private func pruneDismissed(_ s: CockpitStatus, box: String) {
        guard let map = dismissedByBox[box], !map.isEmpty else { return }
        let ids = Set(s.sessions.map(\.id))
        let kept = map.filter { ids.contains($0.key) }
        if kept.count != map.count {
            dismissedByBox[box] = kept.isEmpty ? nil : kept
            persistDismissed()
        }
    }

    private func persistDismissed() {
        if let data = try? JSONEncoder().encode(dismissedByBox) { UserDefaults.standard.set(data, forKey: dismissedKey) }
    }

    // MARK: - Speichern

    private func persist() {
        ComputerStore.save(computers)
        UserDefaults.standard.set(currentBox, forKey: currentKey)
        if let data = try? JSONEncoder().encode(pending) { UserDefaults.standard.set(data, forKey: pendingKey) }
    }

    private func update(_ box: String, _ change: (inout Computer) -> Void) {
        guard let i = computers.firstIndex(where: { $0.box == box }) else { return }
        change(&computers[i])
        persist()
    }

    // MARK: - Meldungen

    func show(_ text: String, error: Bool = false) {
        toast = Toast(text: text, isError: error)
        toastTask?.cancel()
        toastTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 4_500_000_000)
            if !Task.isCancelled { self?.toast = nil }
        }
    }

    // MARK: - Aufträge

    /// Auftrag verschlüsseln und ins Postfach des Rechners legen. Gibt die Auftrags-id zurück.
    @discardableResult
    func sendOrder(to pc: Computer, _ fields: [String: Any], label: String,
                   withPub: Bool = false, track: Bool = true) async throws -> String {
        guard let key else { throw RelayError(message: "Kein Schlüssel auf diesem Gerät") }
        let id = UUID().uuidString.lowercased()
        var msg = fields
        msg["id"] = id
        msg["ts"] = Int(Date().timeIntervalSince1970)
        let peer = try CockpitCrypto.publicKey(from: pc.macPub)
        let env = try CockpitCrypto.seal(json: msg, priv: key, peer: peer, box: pc.box, dir: .toMac, withPub: withPub)
        try await RelayClient.post(relay: pc.relay, box: pc.box, envelope: env)
        if track {
            pending.append(PendingOrder(id: id, box: pc.box, label: label, at: Date().timeIntervalSince1970))
            pending = Array(pending.suffix(20))
            persist()
        }
        return id
    }

    func pendingCount(for box: String?) -> Int { pending.filter { $0.box == box }.count }

    /// Antwort an eine laufende Sitzung.
    func send(text: String, to session: Session) async -> Bool {
        guard let pc = current else { return false }
        do {
            try await sendOrder(to: pc, ["type": "send", "sessionId": session.id, "text": String(text.prefix(20_000))],
                                label: session.title)
            drafts[session.id] = nil
            show("Verschlüsselt verschickt.")
            return true
        } catch {
            show("Senden fehlgeschlagen: \(error.localizedDescription)", error: true)
            return false
        }
    }

    /// Auftrag an den gewählten Rechner mit Rückmeldung als Meldung.
    private func order(_ fields: [String: Any], label: String) async -> Bool {
        guard let pc = current else { return false }
        do {
            try await sendOrder(to: pc, fields, label: label)
            show("Verschlüsselt verschickt.")
            return true
        } catch {
            show("Senden fehlgeschlagen: \(error.localizedDescription)", error: true)
            return false
        }
    }

    /// Sitzung am Rechner archivieren (Prozess endet, Gespräch bleibt im Archiv des Cockpits).
    func archive(_ s: Session) async -> Bool {
        await order(["type": "archive", "sessionId": s.id], label: "Archivieren: \(s.title)")
    }

    func markDone(_ t: CockpitTask) async -> Bool {
        await order(["type": "taskDone", "taskId": t.id], label: "Erledigt: \(t.title)")
    }

    /// Rückfrage beantworten: je Frage die gewählten Options-Indizes (Reihenfolge wie im Stand).
    func answer(_ s: Session, _ answers: [[Int]]) async -> Bool {
        await order(["type": "answer", "sessionId": s.id, "questions": s.questions.map(\.question), "answers": answers],
                    label: "Antwort: \(s.title)")
    }

    func createTask(projectId: String, title: String, description: String, start: Bool) async -> Bool {
        guard let pc = current else { return false }
        do {
            try await sendOrder(to: pc, ["type": "task", "projectId": projectId, "title": String(title.prefix(20_000)),
                                         "description": String(description.prefix(20_000)), "start": start],
                                label: title)
            show("Verschlüsselt verschickt.")
            return true
        } catch {
            show("Senden fehlgeschlagen: \(error.localizedDescription)", error: true)
            return false
        }
    }

    func createSession(projectId: String, text: String) async -> Bool {
        guard let pc = current else { return false }
        do {
            try await sendOrder(to: pc, ["type": "session", "projectId": projectId, "text": String(text.prefix(20_000))],
                                label: "Neue Sitzung")
            show("Verschlüsselt verschickt.")
            return true
        } catch {
            show("Senden fehlgeschlagen: \(error.localizedDescription)", error: true)
            return false
        }
    }

    // MARK: - Stand abfragen

    func startPolling() {
        pollTask?.cancel()
        pollTask = Task { [weak self] in
            while !Task.isCancelled {
                await self?.fetchStatus()
                try? await Task.sleep(nanoseconds: self?.pollInterval ?? 4_000_000_000)
            }
        }
    }

    func stopPolling() {
        pollTask?.cancel()
        pollTask = nil
    }

    func fetchStatus() async {
        guard let pc = current, let key, let dev = deviceId else { return }
        do {
            let env = try await RelayClient.status(relay: pc.relay, box: pc.box, dev: dev)
            let peer = try CockpitCrypto.publicKey(from: pc.macPub)
            let obj = try CockpitCrypto.openJSON(env, priv: key, peer: peer, box: pc.box, dir: .toPhone)
            guard currentBox == pc.box else { return } // inzwischen anderer Rechner gewählt
            let s = CockpitStatus(json: obj)
            status = s
            statusError = nil
            if !pc.confirmed {
                update(pc.box) { $0.confirmed = true }
                await syncPush()
            }
            reportResults(s, box: pc.box)
            pruneDismissed(s, box: pc.box)
        } catch let e as RelayError {
            guard currentBox == pc.box else { return }
            if e.status == 404 {
                statusError = pc.confirmed
                    ? "Kein Stand vom Rechner – wurde das Gerät dort entfernt?"
                    : "Warte auf den Rechner … (AI-Cockpit muss laufen)"
            } else if let code = e.status {
                statusError = "Relay: \(e.message) (\(code))"
            } else {
                statusError = e.message
            }
        } catch {
            guard currentBox == pc.box else { return }
            statusError = "Stand lässt sich nicht entschlüsseln – bitte neu koppeln."
        }
    }

    /// Erledigte Aufträge aus der Warteliste nehmen und melden.
    private func reportResults(_ s: CockpitStatus, box: String) {
        let done = Dictionary(s.results.map { ($0.id, $0) }, uniquingKeysWith: { a, _ in a })
        let now = Date().timeIntervalSince1970
        var still: [PendingOrder] = []
        for p in pending {
            if p.box == box, let r = done[p.id] {
                show((r.ok ? "✓ " : "✗ ") + r.text, error: !r.ok)
            } else if now - p.at < 7 * 86_400 {
                still.append(p)
            }
        }
        if still != pending {
            pending = still
            persist()
        }
    }

    // MARK: - Rechner

    func select(_ box: String) {
        guard box != currentBox, computers.contains(where: { $0.box == box }) else { return }
        currentBox = box
        status = nil
        statusError = nil
        // Ziele des anderen Rechners gelten hier nicht
        nowPath = []
        projectsPath = []
        tasksPath = []
        persist()
        Task { await fetchStatus() }
    }

    func pair(_ link: PairLink, deviceName: String) async -> Bool {
        let name = deviceName.trimmingCharacters(in: .whitespacesAndNewlines)
        let pc = Computer(relay: link.relay, box: link.box, macPub: link.macPub, name: link.name,
                          deviceName: name.isEmpty ? "iPhone" : name)
        do {
            try await sendOrder(to: pc, ["type": "pair", "token": link.token, "name": pc.deviceName],
                                label: "Kopplung", withPub: true)
            computers.removeAll { $0.box == pc.box }
            computers.insert(pc, at: 0)
            currentBox = pc.box
            status = nil
            statusError = nil
            persist()
            show("Kopplung geschickt – der Rechner bestätigt gleich.")
            requestNotificationPermission()
            Task { await fetchStatus() }
            return true
        } catch {
            show("Koppeln fehlgeschlagen: \(error.localizedDescription)", error: true)
            return false
        }
    }

    func remove(_ pc: Computer) {
        // Mitteilungen für diesen Rechner abschalten (leeres Token), Fehler egal
        if !pc.pushToken.isEmpty {
            Task { try? await sendOrder(to: pc, ["type": "push", "platform": "ios", "token": "", "sandbox": Self.isSandbox],
                                        label: "Mitteilungen aus", track: false) }
        }
        computers.removeAll { $0.box == pc.box }
        pending.removeAll { $0.box == pc.box }
        dismissedByBox[pc.box] = nil
        persistDismissed()
        if currentBox == pc.box {
            currentBox = computers.first?.box
            status = nil
            statusError = nil
            if currentBox != nil { Task { await fetchStatus() } }
        }
        persist()
    }

    /// Link aus Universal Link, QR-Code oder Zwischenablage. Gibt false zurück, wenn es kein Kopplungs-Link ist.
    @discardableResult
    func handle(link: String) -> Bool {
        guard let l = PairLink.parse(link) else { return false }
        sheet = .pair(l)
        return true
    }

    /// Tippen auf eine Mitteilung: Rechner wählen und Sitzung zeigen.
    func openFromNotification(box: String?, sessionId: String?) {
        if let box { select(box) }
        sheet = nil
        tab = .now
        nowPath = sessionId.map { [.session($0)] } ?? []
    }

    /// Zu einer Sitzung springen (aus Aufgaben, Projekten …), im aktuellen Tab.
    func open(_ route: Route) {
        switch tab {
        case .now: nowPath.append(route)
        case .projects: projectsPath.append(route)
        case .tasks: tasksPath.append(route)
        case .more: tab = .now; nowPath = [route]
        }
    }

    // MARK: - Push

    static var isSandbox: Bool {
        #if DEBUG
        return true
        #else
        return false
        #endif
    }

    func requestNotificationPermission() {
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge]) { _, _ in }
        UIApplication.shared.registerForRemoteNotifications()
    }

    func setPushToken(_ token: Data) {
        pushToken = token.map { String(format: "%02x", $0) }.joined()
        Task { await syncPush() }
    }

    /// Push-Token an jeden bestätigten Rechner schicken, der es noch nicht hat.
    func syncPush() async {
        guard let token = pushToken else { return }
        for pc in computers where pc.confirmed && pc.pushToken != token {
            do {
                try await sendOrder(to: pc, ["type": "push", "platform": "ios", "token": token, "sandbox": Self.isSandbox],
                                    label: "Mitteilungen", track: false)
                update(pc.box) { $0.pushToken = token }
            } catch {
                // Nächster Versuch beim nächsten Start oder Token-Wechsel
            }
        }
    }
}
