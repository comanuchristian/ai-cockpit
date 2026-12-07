package de.comanu.aicockpit.core

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.net.URI
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Inhalt eines Kopplungs-Links `<relay>/pair#pair=<base64url(JSON)>`. */
data class PairLink(val relay: String, val box: String, val macPub: String, val token: String, val macName: String)

/** Reine Logik ohne Android-Abhängigkeiten (in den Unit-Tests geprüft). */
object Logic {
    private val boxPattern = Regex("^[A-Za-z0-9_-]{43}$")

    /**
     * Kopplungs-Link lesen. Relay-Adresse = alles vor `/pair` bzw. vor `/#`.
     * [allowLocalHttp]: http nur für localhost/10.0.2.2 (Debug-Build).
     */
    fun parsePairLink(link: String, allowLocalHttp: Boolean = false): PairLink? {
        val text = link.trim()
        val hash = text.indexOf("#")
        if (hash < 0) return null
        val data = Regex("(?:^|[#&])pair=([A-Za-z0-9_-]+)").find(text.substring(hash))?.groupValues?.get(1) ?: return null
        val before = text.substring(0, hash).trimEnd('/')
        val relay = (if (before.endsWith("/pair")) before.removeSuffix("/pair") else before).trimEnd('/')
        if (!isAllowedRelay(relay, allowLocalHttp)) return null
        return try {
            val obj = lenientJson.parseToJsonElement(String(Crypto.unb64u(data), Charsets.UTF_8)).jsonObject
            val box = obj["m"]?.jsonPrimitive?.content ?: return null
            val pub = obj["k"]?.jsonPrimitive?.content ?: return null
            val token = obj["t"]?.jsonPrimitive?.content ?: return null
            val name = obj["n"]?.jsonPrimitive?.content?.takeIf { it.isNotBlank() } ?: "Rechner"
            if (!boxPattern.matches(box) || token.isBlank()) return null
            val raw = Crypto.unb64u(pub)
            if (raw.size != 65 || raw[0] != 4.toByte()) return null
            PairLink(relay, box, pub, token, name)
        } catch (_: Exception) {
            null
        }
    }

    /** Relay muss https sein (ohne Pfad-Tricks); http nur lokal im Debug-Build. */
    fun isAllowedRelay(relay: String, allowLocalHttp: Boolean): Boolean = try {
        val uri = URI(relay)
        val host = uri.host ?: ""
        val okScheme = uri.scheme == "https" || (allowLocalHttp && uri.scheme == "http" && host in setOf("localhost", "127.0.0.1", "10.0.2.2"))
        okScheme && host.isNotBlank() && uri.userInfo == null && uri.query == null
    } catch (_: Exception) {
        false
    }

    // ---------- Aufträge ----------

    fun newOrderId(): String = Crypto.b64u(Crypto.randomBytes(12))

    /** Klartext eines Auftrags: `{"id", "ts", "type", …}`. Texte werden auf 20 000 Zeichen gekürzt. */
    fun order(type: String, fields: Map<String, Any?>, id: String = newOrderId(), ts: Long = nowSeconds()): JsonObject = buildJsonObject {
        put("id", JsonPrimitive(id))
        put("ts", JsonPrimitive(ts))
        put("type", JsonPrimitive(type))
        for ((k, v) in fields) when (v) {
            null -> {}
            is String -> put(k, JsonPrimitive(v.take(20_000)))
            is Boolean -> put(k, JsonPrimitive(v))
            is Number -> put(k, JsonPrimitive(v))
            else -> put(k, JsonPrimitive(v.toString()))
        }
    }

    fun nowSeconds() = System.currentTimeMillis() / 1000

    // ---------- Anzeige ----------

    private val statusLabels = mapOf(
        "needs_input" to "Rückfrage",
        "waiting" to "fertig",
        "working" to "arbeitet",
        "starting" to "startet",
        "exited" to "beendet",
    )
    private val statusOrder = mapOf("needs_input" to 0, "waiting" to 1, "working" to 2, "starting" to 3, "exited" to 4)

    /** Unbekannte Status werden neutral mit ihrem Rohwert angezeigt. */
    fun statusLabel(s: SessionInfo): String =
        if (s.agent == "shell" && s.status != "exited") "Terminal" else statusLabels[s.status] ?: s.status.ifBlank { "unbekannt" }

    fun sortSessions(list: List<SessionInfo>): List<SessionInfo> =
        list.sortedWith(compareBy<SessionInfo> { statusOrder[it.status] ?: 9 }.thenByDescending { it.lastActivity })

    fun canSend(s: SessionInfo) = s.agent == "claude" && s.status != "exited" && s.status != "needs_input"

    fun attentionCount(st: Status) = st.sessions.count { it.status == "needs_input" || it.status == "waiting" }

    val taskColumns = listOf("Rückfrage", "Prüfen", "In Arbeit", "Offen", "Erledigt")

    fun taskColumn(t: TaskInfo, sessions: List<SessionInfo>): String {
        if (t.state == "done" || t.merged) return "Erledigt"
        if (t.state == "open") return "Offen"
        val s = sessions.find { it.id == t.sessionId } ?: return "In Arbeit"
        return when (s.status) {
            "needs_input" -> "Rückfrage"
            "waiting", "exited" -> "Prüfen"
            else -> "In Arbeit"
        }
    }

    fun projectPath(st: Status?, id: String?): String =
        st?.projects?.find { it.id == id }?.path ?: "(Projekt gelöscht)"

    /** Lange Antworten eingeklappt: das Ende zeigen, dort steht meist das Ergebnis oder die Frage. */
    fun shortReply(reply: String, max: Int = 320): String {
        if (reply.length <= max) return reply
        val tail = reply.takeLast(max)
        return "… " + tail.replaceFirst(Regex("^\\S*\\s"), "")
    }

    fun ago(ts: Long, now: Long = nowSeconds()): String {
        val s = maxOf(0, now - ts)
        return when {
            s < 60 -> "gerade eben"
            s < 3600 -> "vor ${Math.round(s / 60.0)} min"
            s < 86400 -> "vor ${Math.round(s / 3600.0)} h"
            else -> SimpleDateFormat("dd.MM.yyyy", Locale.GERMANY).format(Date(ts * 1000))
        }
    }
}
