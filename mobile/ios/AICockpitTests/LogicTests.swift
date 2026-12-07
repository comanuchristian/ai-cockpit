// Kopplungs-Link und nachsichtiges Lesen des Stands.

import XCTest
@testable import AICockpit

final class LogicTests: XCTestCase {
    private let box = "jJNSesrxZCB8hCkiVvk3IHbCpfJTrGrxTKxPrsoW58g"
    private let macPub = "BK2-SejNFT_7Q_2LxEJueB_Tz3psDmoNS5CHNgMVoAgsizVzZgPRjFewSkdpjvvd4SNmagzldD7C2yHe4lkBfIc"

    private func link(_ base: String, _ payload: [String: Any]? = nil) -> String {
        let p = payload ?? ["m": box, "k": macPub, "t": "einmal123", "n": "Büro-Mac"]
        let data = try! JSONSerialization.data(withJSONObject: p)
        return base + "#pair=" + Base64URL.encode(data)
    }

    func testPairLinkStandardRelay() throws {
        let l = try XCTUnwrap(PairLink.parse(link("https://relay.comanu.de/pair")))
        XCTAssertEqual(l.relay, "https://relay.comanu.de")
        XCTAssertEqual(l.box, box)
        XCTAssertEqual(l.macPub, macPub)
        XCTAssertEqual(l.token, "einmal123")
        XCTAssertEqual(l.name, "Büro-Mac")
    }

    func testPairLinkVariants() throws {
        // Selbst betriebenes Relay mit Pfad, Link mit "/#"
        XCTAssertEqual(PairLink.parse(link("https://example.org/relay/pair"))?.relay, "https://example.org/relay")
        XCTAssertEqual(PairLink.parse(link("https://example.org/relay/"))?.relay, "https://example.org/relay")
        XCTAssertEqual(PairLink.parse(link("https://example.org:8443/pair/"))?.relay, "https://example.org:8443")
        XCTAssertEqual(PairLink.parse("  " + link("https://relay.comanu.de/pair") + "\n")?.relay, "https://relay.comanu.de")
        // http nur für localhost
        XCTAssertEqual(PairLink.parse(link("http://localhost:8787/pair"))?.relay, "http://localhost:8787")
        XCTAssertNil(PairLink.parse(link("http://example.org/pair")))
        XCTAssertNil(PairLink.parse(link("ftp://example.org/pair")))
        // Fehlender Name → „Rechner“
        XCTAssertEqual(PairLink.parse(link("https://relay.comanu.de/pair", ["m": box, "k": macPub, "t": "x"]))?.name, "Rechner")
    }

    func testPairLinkRejectsGarbage() {
        XCTAssertNil(PairLink.parse("https://relay.comanu.de/pair"))
        XCTAssertNil(PairLink.parse("https://relay.comanu.de/pair#pair=%%%"))
        XCTAssertNil(PairLink.parse("Hallo Welt"))
        XCTAssertNil(PairLink.parse(link("https://relay.comanu.de/pair", ["m": "kurz", "k": macPub, "t": "x"])))
        XCTAssertNil(PairLink.parse(link("https://relay.comanu.de/pair", ["m": box, "k": "AAAA", "t": "x"])))
        XCTAssertNil(PairLink.parse(link("https://relay.comanu.de/pair", ["m": box, "k": macPub, "t": ""])))
    }

    func testStatusParsingIsLenient() throws {
        let json = """
        {"ts": 1765000000, "computer": "Büro", "neuesFeld": {"a": 1},
         "projects": [{"id": "p1", "path": "Kunde A / Webshop"}, {"id": 7, "path": "Zahl als id"}, "Unsinn"],
         "sessions": [
           {"id": "s1", "projectId": "p1", "title": "Login", "agent": "claude", "status": "needs_input",
            "lastActivity": 1765000000,
            "questions": [{"question": "Welche Datenbank?", "header": "DB", "multiSelect": false,
                           "options": [{"label": "PostgreSQL", "description": "empfohlen"}, {"label": "SQLite"}]}],
            "reply": null},
           {"id": "s2", "projectId": "p1", "title": "Neu", "agent": "claude", "status": "zukunftsstatus",
            "lastActivity": "kaputt", "reply": "Fertig."},
           {"id": "s3", "projectId": "weg", "title": "Shell", "agent": "shell", "status": "working", "lastActivity": 1},
           {"keineId": true}
         ],
         "tasks": [{"id": "t1", "projectId": "p1", "title": "A", "state": "started", "sessionId": "s1", "merged": false},
                   {"id": "t2", "projectId": "p1", "title": "B", "state": "open", "sessionId": null},
                   {"id": "t3", "projectId": "p1", "title": "C", "state": "started", "sessionId": null, "merged": true}],
         "results": [{"id": "r1", "ok": true, "text": "Aufgabe angelegt", "at": 1765000000}],
         "push": {"enabled": true, "allowed": false}}
        """
        let obj = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any])
        let s = CockpitStatus(json: obj)
        XCTAssertEqual(s.computer, "Büro")
        XCTAssertEqual(s.projects.map(\.id), ["p1", "7"])
        XCTAssertEqual(s.sessions.count, 3)
        XCTAssertEqual(s.sortedSessions.first?.id, "s1")
        XCTAssertEqual(s.sortedSessions.last?.id, "s2") // unbekannter Status ans Ende
        XCTAssertEqual(SessionStatus.label(s.sessions[1]), "zukunftsstatus")
        XCTAssertEqual(SessionStatus.label(s.sessions[2]), "Terminal")
        XCTAssertFalse(s.sessions[0].canSend) // Rückfrage: nur am Rechner
        XCTAssertTrue(s.sessions[1].canSend)
        XCTAssertFalse(s.sessions[2].canSend)
        XCTAssertEqual(s.sessions[0].questions.first?.options.count, 2)
        XCTAssertNil(s.sessions[0].reply)
        XCTAssertEqual(s.projectPath("weg"), "(Projekt gelöscht)")
        XCTAssertEqual(s.tasks.map { s.column(of: $0) }, ["Rückfrage", "Offen", "Erledigt"])
        XCTAssertEqual(s.results.first?.ok, true)
        XCTAssertEqual(s.pushAllowed, false)
        XCTAssertEqual(s.pushEnabled, true)
    }

    func testEmptyStatus() {
        let s = CockpitStatus(json: [:])
        XCTAssertTrue(s.sessions.isEmpty && s.tasks.isEmpty && s.projects.isEmpty && s.results.isEmpty)
        XCTAssertNil(s.pushAllowed)
    }

    func testComputerDecodingTolerant() throws {
        let json = #"[{"relay":"https://relay.comanu.de","box":"b","macPub":"k","zukunft":1}]"#
        let list = try JSONDecoder().decode([Computer].self, from: Data(json.utf8))
        XCTAssertEqual(list.first?.name, "Rechner")
        XCTAssertEqual(list.first?.confirmed, false)
    }
}
