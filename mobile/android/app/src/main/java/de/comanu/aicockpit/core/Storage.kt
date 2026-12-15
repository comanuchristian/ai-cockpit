package de.comanu.aicockpit.core

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Schlüsselpaar des Handys – einmal je Installation, für alle Rechner gleich.
 * Der private Schlüssel liegt nur verschlüsselt auf dem Gerät: eingepackt mit einem AES-Schlüssel aus dem
 * AndroidKeyStore (verlässt die Hardware nie). Die Datei ist von Sicherungen ausgenommen
 * (res/xml/data_extraction_rules.xml); auf einem neuen Gerät wäre sie ohnehin unlesbar.
 */
object DeviceKey {
    private const val PREFS = "aic.secure"
    private const val ALIAS = "aic.devicekey.wrap"

    @Volatile private var cached: Crypto.KeyPair? = null

    /** Liefert das Schlüsselpaar; erzeugt es beim ersten Aufruf. */
    @Synchronized
    fun get(context: Context): Crypto.KeyPair {
        cached?.let { return it }
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val wrapped = prefs.getString("priv", null)
        val pub = prefs.getString("pub", null)
        if (wrapped != null && pub != null) {
            runCatching { Crypto.KeyPair(unwrap(wrapped), Crypto.unb64u(pub)) }.getOrNull()?.let {
                cached = it
                return it
            }
            // Nicht mehr lesbar (z. B. Keystore zurückgesetzt): Kopplungen sind damit wertlos.
            Store(context).clearComputers()
        }
        val kp = Crypto.generateKeyPair()
        prefs.edit().putString("priv", wrap(kp.priv)).putString("pub", kp.pubB64).apply()
        cached = kp
        return kp
    }

    private fun wrapKey(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        gen.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return gen.generateKey()
    }

    private fun wrap(plain: ByteArray): String {
        val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, wrapKey()) }
        return Crypto.b64u(c.iv) + "." + Crypto.b64u(c.doFinal(plain))
    }

    private fun unwrap(text: String): ByteArray {
        val (iv, ct) = text.split(".").also { require(it.size == 2) }
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.DECRYPT_MODE, wrapKey(), GCMParameterSpec(128, Crypto.unb64u(iv)))
        return c.doFinal(Crypto.unb64u(ct))
    }
}

/** Gekoppelte Rechner, Auswahl und offene Aufträge (nicht geheim, aber ebenfalls nicht gesichert). */
class Store(context: Context) {
    private val prefs = context.getSharedPreferences("aic.data", Context.MODE_PRIVATE)
    private val computerList = ListSerializer(Computer.serializer())
    private val pendingList = ListSerializer(PendingOrder.serializer())
    private val dismissedMap = MapSerializer(String.serializer(), MapSerializer(String.serializer(), Long.serializer()))

    var computers: List<Computer>
        get() = prefs.getString("computers", null)?.let { runCatching { lenientJson.decodeFromString(computerList, it) }.getOrNull() } ?: emptyList()
        set(v) = prefs.edit().putString("computers", lenientJson.encodeToString(computerList, v)).apply()

    var currentKey: String?
        get() = prefs.getString("current", null)
        set(v) = prefs.edit().putString("current", v).apply()

    var pending: List<PendingOrder>
        get() = prefs.getString("pending", null)?.let { runCatching { lenientJson.decodeFromString(pendingList, it) }.getOrNull() } ?: emptyList()
        set(v) = prefs.edit().putString("pending", lenientJson.encodeToString(pendingList, v.takeLast(20))).apply()

    /** Am Gerät ausgeblendete Sitzungen je Rechner: box → (Sitzungs-id → lastActivity beim Ausblenden). */
    var dismissed: Map<String, Map<String, Long>>
        get() = prefs.getString("dismissed", null)?.let { runCatching { lenientJson.decodeFromString(dismissedMap, it) }.getOrNull() } ?: emptyMap()
        set(v) = prefs.edit().putString("dismissed", lenientJson.encodeToString(dismissedMap, v)).apply()

    /** Projektfilter im Bereich „Aufgaben“ ("" = alle). */
    var taskFilter: String
        get() = prefs.getString("taskFilter", "") ?: ""
        set(v) = prefs.edit().putString("taskFilter", v).apply()

    var fcmToken: String
        get() = prefs.getString("fcmToken", "") ?: ""
        set(v) = prefs.edit().putString("fcmToken", v).apply()

    fun update(c: Computer) {
        computers = computers.map { if (it.key == c.key) c else it }
    }

    fun clearComputers() {
        prefs.edit().remove("computers").remove("current").remove("pending").remove("dismissed").apply()
    }
}
