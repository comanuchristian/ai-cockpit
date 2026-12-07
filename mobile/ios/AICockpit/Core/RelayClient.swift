// Zugriff auf das Relay (Briefkasten-Server). Es sieht nur Postfach, Geräte-Kennung und Chiffretext.

import Foundation

struct RelayError: LocalizedError {
    var status: Int?
    var message: String
    var errorDescription: String? { message }
}

enum RelayClient {
    private static let session: URLSession = {
        let c = URLSessionConfiguration.ephemeral // keine Caches, keine Cookies
        c.timeoutIntervalForRequest = 15
        c.requestCachePolicy = .reloadIgnoringLocalCacheData
        return URLSession(configuration: c)
    }()

    private static func url(_ relay: String, _ path: String) throws -> URL {
        guard let u = URL(string: relay + path) else { throw RelayError(message: "Ungültige Relay-Adresse") }
        return u
    }

    /// Auftrag ins Postfach legen: POST <relay>/api/inbox/<box>
    static func post(relay: String, box: String, envelope: Envelope) async throws {
        var req = URLRequest(url: try url(relay, "/api/inbox/\(box)"))
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try envelope.jsonData()
        let (data, resp) = try await send(req)
        try check(resp, data)
    }

    /// Stand abholen: GET <relay>/api/status/<box>/<dev>
    static func status(relay: String, box: String, dev: String) async throws -> Envelope {
        let req = URLRequest(url: try url(relay, "/api/status/\(box)/\(dev)"))
        let (data, resp) = try await send(req)
        try check(resp, data)
        guard let env = Envelope(json: try? JSONSerialization.jsonObject(with: data)) else {
            throw RelayError(message: "Unerwartete Antwort vom Relay")
        }
        return env
    }

    private static func send(_ req: URLRequest) async throws -> (Data, URLResponse) {
        do { return try await session.data(for: req) } catch {
            throw RelayError(message: "Keine Verbindung zum Relay")
        }
    }

    private static func check(_ resp: URLResponse, _ data: Data) throws {
        guard let http = resp as? HTTPURLResponse else { throw RelayError(message: "Keine Verbindung zum Relay") }
        guard (200..<300).contains(http.statusCode) else {
            let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any]
            let msg = (obj?["error"] as? String) ?? "HTTP \(http.statusCode)"
            throw RelayError(status: http.statusCode, message: msg)
        }
    }
}
