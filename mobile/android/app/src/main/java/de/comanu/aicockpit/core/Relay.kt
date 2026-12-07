package de.comanu.aicockpit.core

import android.content.Context
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.util.concurrent.TimeUnit
import javax.crypto.AEADBadTagException

/** Fehler beim Relay mit HTTP-Status (0 = keine Verbindung). */
class RelayException(val status: Int, message: String) : Exception(message)

/**
 * Verbindung zum Relay: Aufträge ablegen (`POST /api/inbox/<box>`) und den Stand lesen
 * (`GET /api/status/<box>/<dev>`). Alles, was hinausgeht, ist vorher verschlüsselt.
 */
class Relay(private val context: Context) {
    private val store = Store(context)

    private val keys get() = DeviceKey.get(context)

    private suspend fun call(request: Request): String = withContext(Dispatchers.IO) {
        try {
            http.newCall(request).execute().use { res ->
                val body = res.body?.string().orEmpty()
                if (!res.isSuccessful) {
                    val msg = runCatching { lenientJson.parseToJsonElement(body).jsonObject["error"]?.jsonPrimitive?.content }.getOrNull()
                    throw RelayException(res.code, msg ?: "HTTP ${res.code}")
                }
                body
            }
        } catch (e: java.io.IOException) {
            throw RelayException(0, "Keine Verbindung zum Relay")
        }
    }

    /** Auftrag verschlüsseln und ins Postfach legen. Liefert die Auftrags-id. */
    suspend fun send(c: Computer, payload: JsonObject, label: String, withPub: Boolean = false, remember: Boolean = true): String {
        val k = keys
        val env = Crypto.seal(k.priv, k.pub, Crypto.unb64u(c.macPub), c.box, Crypto.TO_MAC, payload, withPub)
        val body = Crypto.envelopeToJson(env).toRequestBody("application/json".toMediaType())
        call(Request.Builder().url("${c.relay}/api/inbox/${c.box}").post(body).build())
        val id = payload["id"]?.jsonPrimitive?.content.orEmpty()
        if (remember) store.pending = store.pending + PendingOrder(id, c.box, label, Logic.nowSeconds())
        return id
    }

    /** Stand lesen und entschlüsseln. 404 = noch kein Stand. */
    suspend fun status(c: Computer): Status {
        val k = keys
        val text = call(Request.Builder().url("${c.relay}/api/status/${c.box}/${k.dev}").get().build())
        val plain = try {
            Crypto.open(k.priv, Crypto.unb64u(c.macPub), c.box, Crypto.TO_PHONE, Crypto.envelopeFromJson(text))
        } catch (e: AEADBadTagException) {
            throw RelayException(-1, "Stand lässt sich nicht entschlüsseln – bitte neu koppeln.")
        }
        return lenientJson.decodeFromString(Status.serializer(), plain)
    }

    companion object {
        val http: OkHttpClient by lazy {
            OkHttpClient.Builder()
                .connectTimeout(10, TimeUnit.SECONDS)
                .readTimeout(15, TimeUnit.SECONDS)
                .followRedirects(false) // Aufträge nie still an eine andere Adresse umleiten
                .build()
        }
    }
}
