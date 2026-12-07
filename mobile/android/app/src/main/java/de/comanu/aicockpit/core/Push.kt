package de.comanu.aicockpit.core

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import com.google.firebase.FirebaseApp
import com.google.firebase.FirebaseOptions
import com.google.firebase.messaging.FirebaseMessaging
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import de.comanu.aicockpit.BuildConfig
import de.comanu.aicockpit.MainActivity
import de.comanu.aicockpit.R
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.tasks.await

/**
 * Push-Mitteilungen über Firebase Cloud Messaging, ohne google-services-Plugin: Die Projektwerte kommen
 * aus BuildConfig (Gradle-Eigenschaften aicFcm…). Fehlen sie, bleibt Push aus – die App funktioniert sonst normal.
 *
 * Das Relay sieht nur Chiffretext: Es stellt eine reine Daten-Nachricht `{box, env}` zu; die App entschlüsselt
 * sie hier mit dem Schlüssel des passenden Rechners und zeigt die Mitteilung selbst an.
 */
object Push {
    const val CHANNEL = "sitzungen"
    const val EXTRA_BOX = "box"
    const val EXTRA_SESSION = "sessionId"
    private const val TAG = "AiCockpitPush"

    val isConfigured get() =
        BuildConfig.FCM_PROJECT_ID.isNotBlank() && BuildConfig.FCM_APP_ID.isNotBlank() &&
            BuildConfig.FCM_API_KEY.isNotBlank() && BuildConfig.FCM_SENDER_ID.isNotBlank()

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val lock = Mutex()

    fun init(context: Context) {
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, "Sitzungen", NotificationManager.IMPORTANCE_HIGH).apply {
                description = "Rückfragen und fertige Sitzungen deiner Rechner"
            },
        )
        if (!isConfigured) return
        if (FirebaseApp.getApps(context).isEmpty()) {
            FirebaseApp.initializeApp(
                context,
                FirebaseOptions.Builder()
                    .setProjectId(BuildConfig.FCM_PROJECT_ID)
                    .setApplicationId(BuildConfig.FCM_APP_ID)
                    .setApiKey(BuildConfig.FCM_API_KEY)
                    .setGcmSenderId(BuildConfig.FCM_SENDER_ID)
                    .build(),
            )
        }
    }

    fun notificationsEnabled(context: Context) = NotificationManagerCompat.from(context).areNotificationsEnabled()

    /** Token holen und jedem Rechner melden, der es noch nicht kennt (Auftrag `push`). */
    fun syncAsync(context: Context, newToken: String? = null) {
        if (!isConfigured) return
        val app = context.applicationContext
        scope.launch { runCatching { sync(app, newToken) }.onFailure { Log.w(TAG, "Push-Anmeldung: ${it.message}") } }
    }

    private suspend fun sync(context: Context, newToken: String?) = lock.withLock {
        val store = Store(context)
        val token = newToken ?: FirebaseMessaging.getInstance().token.await()
        store.fcmToken = token
        val relay = Relay(context)
        for (c in store.computers) {
            if (c.pushToken == token) continue
            runCatching {
                relay.send(c, Logic.order("push", mapOf("platform" to "android", "token" to token)), "Mitteilungen", remember = false)
                store.computers.find { it.key == c.key }?.let { store.update(it.copy(pushToken = token)) }
            }
        }
    }

    /** Beim Entfernen eines Rechners Mitteilungen dort abschalten (leeres Token), so gut es geht. */
    fun unregisterAsync(context: Context, c: Computer) {
        if (c.pushToken.isEmpty()) return
        val app = context.applicationContext
        scope.launch { runCatching { Relay(app).send(c, Logic.order("push", mapOf("platform" to "android", "token" to "")), "", remember = false) } }
    }

    /** Daten-Nachricht entschlüsseln. `null`, wenn kein passender Rechner oder der Inhalt nicht lesbar ist. */
    fun decrypt(context: Context, data: Map<String, String>): Pair<Computer, PushMessage>? {
        val box = data["box"] ?: return null
        val envText = data["env"] ?: return null
        val c = Store(context).computers.firstOrNull { it.box == box } ?: return null
        val keys = DeviceKey.get(context)
        return runCatching {
            val plain = Crypto.open(keys.priv, Crypto.unb64u(c.macPub), c.box, Crypto.TO_PHONE, Crypto.envelopeFromJson(envText))
            c to lenientJson.decodeFromString(PushMessage.serializer(), plain)
        }.getOrNull()
    }

    fun show(context: Context, c: Computer, m: PushMessage) {
        if (!notificationsEnabled(context)) return
        val intent = Intent(context, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            .putExtra(EXTRA_BOX, c.box)
            .putExtra(EXTRA_SESSION, m.sessionId)
        val id = (c.box + (m.sessionId ?: m.kind)).hashCode()
        val pending = PendingIntent.getActivity(context, id, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val n = NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(m.title.ifBlank { c.macName })
            .setContentText(m.body)
            .setSubText(c.macName)
            .setStyle(NotificationCompat.BigTextStyle().bigText(m.body))
            .setColor(0xFFF0B328.toInt())
            .setAutoCancel(true)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setContentIntent(pending)
            .build()
        // Je Sitzung eine Mitteilung: Neue ersetzen ältere derselben Sitzung.
        runCatching { context.getSystemService(NotificationManager::class.java).notify(id, n) }
    }
}

class CockpitMessagingService : FirebaseMessagingService() {
    override fun onNewToken(token: String) {
        Push.syncAsync(this, token)
    }

    override fun onMessageReceived(message: RemoteMessage) {
        val (c, m) = Push.decrypt(this, message.data) ?: return
        // Älter als einen Tag: vermutlich erneut eingespielt, nicht anzeigen
        if (m.ts > 0 && System.currentTimeMillis() / 1000 - m.ts > 24 * 3600) return
        Push.show(this, c, m)
    }
}
