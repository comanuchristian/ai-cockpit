package de.comanu.aicockpit.core

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** Tolerantes JSON: unbekannte Felder ignorieren, falsche Typen auf Standardwerte setzen. */
val lenientJson = Json {
    ignoreUnknownKeys = true
    coerceInputValues = true
    isLenient = true
    explicitNulls = false
    encodeDefaults = true
}

/** Ein gekoppelter Rechner (AI-Cockpit). Nicht geheim: Der private Schlüssel liegt getrennt in [DeviceKey]. */
@Serializable
data class Computer(
    val relay: String,          // z. B. https://relay.comanu.de
    val box: String,            // Postfach (43 Zeichen)
    val macPub: String,         // öffentlicher Schlüssel des Cockpits, base64url (65 Byte)
    val macName: String,        // Rechnername aus dem QR-Code
    val name: String,           // Name dieses Handys beim Koppeln
    val confirmed: Boolean = false,
    val pushToken: String = "", // zuletzt an diesen Rechner gemeldetes FCM-Token
) {
    val key: String get() = "$relay|$box"
}

/** Abgeschickter Auftrag, für den noch keine Rückmeldung in `results` steht. */
@Serializable
data class PendingOrder(val id: String, val box: String, val label: String, val at: Long)

// ---------- Stand vom Rechner (Klartext, siehe PROTOKOLL.md) ----------

@Serializable
data class Status(
    val ts: Long = 0,
    val computer: String? = null,
    val projects: List<Project> = emptyList(),
    val sessions: List<SessionInfo> = emptyList(),
    val tasks: List<TaskInfo> = emptyList(),
    val results: List<OrderResult> = emptyList(),
    val push: PushState? = null,
)

@Serializable
data class Project(val id: String = "", val path: String = "")

@Serializable
data class SessionInfo(
    val id: String = "",
    val projectId: String? = null,
    val title: String = "",
    val agent: String = "",
    val status: String = "",
    val lastActivity: Long = 0,
    val questions: List<Question> = emptyList(),
    val reply: String? = null,
)

@Serializable
data class Question(
    val question: String = "",
    val header: String? = null,
    val multiSelect: Boolean = false,
    val options: List<QuestionOption> = emptyList(),
)

@Serializable
data class QuestionOption(val label: String = "", val description: String? = null)

@Serializable
data class TaskInfo(
    val id: String = "",
    val projectId: String? = null,
    val title: String = "",
    val state: String = "",
    val sessionId: String? = null,
    val merged: Boolean = false,
    /** Im Kanban weggeräumt (nur erledigte): in der App nicht anzeigen. */
    val archived: Boolean = false,
)

@Serializable
data class OrderResult(val id: String = "", val ok: Boolean = false, val text: String = "", val at: Long = 0)

@Serializable
data class PushState(val enabled: Boolean = false, val allowed: Boolean = true)

/** Klartext einer Push-Mitteilung. */
@Serializable
data class PushMessage(
    val kind: String = "",
    val title: String = "",
    val body: String = "",
    val sessionId: String? = null,
    val ts: Long = 0,
)
