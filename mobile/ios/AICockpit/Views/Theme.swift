import SwiftUI

/// Farben wie in der Web-App (relay/public/style.css).
enum Theme {
    static let accent = Color("AccentColor")
    static let onAccent = Color(red: 0x1C / 255, green: 0x1C / 255, blue: 0x1A / 255)
    static let green = Color(light: 0x3D8B37, dark: 0x5DB257)
    static let orange = Color(light: 0xE0621B, dark: 0xF08040)
    static let blue = Color(light: 0x2F6FD0, dark: 0x6A9FF0)
    static let red = Color(red: 0xC0 / 255, green: 0x39 / 255, blue: 0x2B / 255)

    static func pillColor(_ status: String) -> Color? {
        switch status {
        case "needs_input": return orange
        case "waiting": return green
        case "working": return blue
        default: return nil
        }
    }

    static func bucketColor(_ b: Bucket) -> Color {
        switch b {
        case .question: return orange
        case .review: return green
        case .working: return blue
        case .idle, .done: return Color.secondary
        }
    }

    static func columnColor(_ column: String) -> Color {
        switch column {
        case "Rückfrage": return orange
        case "Prüfen": return green
        case "In Arbeit": return blue
        default: return Color.secondary
        }
    }

    static func bucketSymbol(_ b: Bucket, session: Session) -> String {
        switch b {
        case .question: return "questionmark.bubble.fill"
        case .review: return "checkmark.bubble.fill"
        case .working: return "ellipsis.bubble.fill"
        case .idle: return session.agent == "shell" ? "terminal" : "moon.zzz"
        case .done: return "checkmark.circle"
        }
    }
}

extension Color {
    init(light: UInt32, dark: UInt32) {
        func ui(_ v: UInt32) -> UIColor {
            UIColor(red: CGFloat((v >> 16) & 0xFF) / 255, green: CGFloat((v >> 8) & 0xFF) / 255,
                    blue: CGFloat(v & 0xFF) / 255, alpha: 1)
        }
        self.init(UIColor { $0.userInterfaceStyle == .dark ? ui(dark) : ui(light) })
    }
}

/// Hauptknopf: gelb mit dunkler Schrift (gut lesbar, wie in der Web-App).
struct PrimaryButtonStyle: ButtonStyle {
    @Environment(\.isEnabled) private var enabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.body.weight(.semibold))
            .foregroundStyle(Theme.onAccent)
            .padding(.vertical, 10)
            .padding(.horizontal, 16)
            .frame(maxWidth: .infinity)
            .background(Theme.accent.opacity(configuration.isPressed ? 0.8 : 1), in: Capsule())
            .opacity(enabled ? 1 : 0.5)
    }
}

/// Status-Pille einer Sitzung; unbekannte Werte neutral grau.
struct StatusPill: View {
    let session: Session

    var body: some View {
        let color = session.agent == "shell" && session.status != "exited" ? nil : Theme.pillColor(session.status)
        Text(SessionStatus.label(session))
            .font(.caption.weight(.medium))
            .lineLimit(1)
            .padding(.horizontal, 8)
            .padding(.vertical, 2)
            .foregroundStyle(color == nil ? Color.primary : Color.white)
            .background(color ?? Color.primary.opacity(0.1), in: Capsule())
    }
}

enum TimeText {
    /// „gerade eben“, „vor 5 min“, „vor 2 h“, sonst Datum.
    static func ago(_ ts: Double) -> String {
        guard ts > 0 else { return "" }
        let s = max(0, Int((Date().timeIntervalSince1970 - ts).rounded()))
        if s < 60 { return "gerade eben" }
        if s < 3600 { return "vor \(Int((Double(s) / 60).rounded())) min" }
        if s < 86_400 { return "vor \(Int((Double(s) / 3600).rounded())) h" }
        return Date(timeIntervalSince1970: ts).formatted(date: .numeric, time: .omitted)
    }

    /// Kurz für Listen: „jetzt“, „5 min“, „2 h“, „3 T“, sonst Datum.
    static func short(_ ts: Double) -> String {
        guard ts > 0 else { return "" }
        let s = max(0, Int((Date().timeIntervalSince1970 - ts).rounded()))
        if s < 60 { return "jetzt" }
        if s < 3600 { return "\(s / 60) min" }
        if s < 86_400 { return "\(s / 3600) h" }
        if s < 7 * 86_400 { return "\(s / 86_400) T" }
        return Date(timeIntervalSince1970: ts).formatted(.dateTime.day().month(.twoDigits))
    }
}
