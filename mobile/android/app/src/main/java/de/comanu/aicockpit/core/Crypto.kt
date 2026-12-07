package de.comanu.aicockpit.core

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import java.math.BigInteger
import java.security.AlgorithmParameters
import java.security.KeyFactory
import java.security.KeyPairGenerator
import java.security.MessageDigest
import java.security.SecureRandom
import java.security.interfaces.ECPrivateKey
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec
import java.security.spec.ECParameterSpec
import java.security.spec.ECPoint
import java.security.spec.ECPrivateKeySpec
import java.security.spec.ECPublicKeySpec
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.KeyAgreement
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * Ende-zu-Ende-Verschlüsselung nach mobile/PROTOKOLL.md (Gegenstück: relay/public/crypto.js, remote.rs).
 * Nur die Java-Kryptografie der Plattform (JCA), keine Fremdbibliothek:
 *   ECDH auf P-256 → x-Koordinate → HKDF-SHA256 (salt je Paket, info "ai-cockpit/v1/<dir>") → AES-256-GCM.
 * Läuft auf Android und in der JVM (Unit-Tests).
 */
object Crypto {
    const val TO_MAC = "to-mac"
    const val TO_PHONE = "to-phone"

    private val random = SecureRandom()
    val json = Json { ignoreUnknownKeys = true; explicitNulls = false; encodeDefaults = true }

    // ---------- base64url ohne Auffüllung ----------

    fun b64u(bytes: ByteArray): String = Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)

    /** Akzeptiert base64url mit und ohne `=`; wirft bei ungültigen Zeichen. */
    fun unb64u(text: String): ByteArray = Base64.getUrlDecoder().decode(text.trim().trimEnd('='))

    fun randomBytes(n: Int): ByteArray = ByteArray(n).also { random.nextBytes(it) }

    // ---------- Schlüssel ----------

    /** Parameter der Kurve P-256 (secp256r1), wie die Plattform sie kennt. */
    private val params: ECParameterSpec by lazy {
        AlgorithmParameters.getInstance("EC").run {
            init(ECGenParameterSpec("secp256r1"))
            getParameterSpec(ECParameterSpec::class.java)
        }
    }

    /** Schlüsselpaar des Geräts: privater Skalar (32 Byte) und öffentlicher Schlüssel roh (65 Byte). */
    class KeyPair(val priv: ByteArray, val pub: ByteArray) {
        val pubB64: String get() = b64u(pub)
        val dev: String get() = deviceId(pub)
    }

    fun generateKeyPair(): KeyPair {
        val gen = KeyPairGenerator.getInstance("EC")
        gen.initialize(ECGenParameterSpec("secp256r1"), random)
        val kp = gen.generateKeyPair()
        val priv = fixed32((kp.private as ECPrivateKey).s)
        return KeyPair(priv, rawPublic(kp.public as ECPublicKey))
    }

    /** Öffentlichen Schlüssel zum privaten Skalar berechnen (zum Prüfen gespeicherter Schlüssel nicht nötig). */
    fun rawPublic(key: ECPublicKey): ByteArray =
        byteArrayOf(4) + fixed32(key.w.affineX) + fixed32(key.w.affineY)

    /** Zahl als genau 32 Byte (vorne mit Nullen aufgefüllt bzw. führendes Vorzeichen-Byte entfernt). */
    private fun fixed32(n: BigInteger): ByteArray {
        val b = n.toByteArray()
        return when {
            b.size == 32 -> b
            b.size > 32 -> b.copyOfRange(b.size - 32, b.size)
            else -> ByteArray(32 - b.size) + b
        }
    }

    private fun privateKey(scalar: ByteArray) =
        KeyFactory.getInstance("EC").generatePrivate(ECPrivateKeySpec(BigInteger(1, scalar), params))

    private fun publicKey(raw: ByteArray): java.security.PublicKey {
        require(raw.size == 65 && raw[0] == 4.toByte()) { "Öffentlicher Schlüssel muss roh und unkomprimiert sein (65 Byte)" }
        val x = BigInteger(1, raw.copyOfRange(1, 33))
        val y = BigInteger(1, raw.copyOfRange(33, 65))
        return KeyFactory.getInstance("EC").generatePublic(ECPublicKeySpec(ECPoint(x, y), params))
    }

    /** Geräte-Kennung = base64url(erste 16 Byte von SHA-256(öffentlicher Schlüssel roh)). */
    fun deviceId(pubRaw: ByteArray): String = b64u(sha256(pubRaw).copyOf(16))

    /** Postfach = base64url(SHA-256(Token)); nur für Tests, das Handy kennt das Token nie. */
    fun mailboxOf(token: String): String = b64u(sha256(token.toByteArray(Charsets.UTF_8)))

    private fun sha256(b: ByteArray) = MessageDigest.getInstance("SHA-256").digest(b)

    // ---------- Ableitung ----------

    /** ECDH: gemeinsames Geheimnis = x-Koordinate (32 Byte). */
    fun sharedSecret(priv: ByteArray, peerPub: ByteArray): ByteArray =
        KeyAgreement.getInstance("ECDH").run {
            init(privateKey(priv))
            doPhase(publicKey(peerPub), true)
            generateSecret()
        }

    /** HKDF-SHA256 (RFC 5869) mit 32 Byte Ausgabe – ein Expand-Block genügt. */
    fun hkdf32(ikm: ByteArray, salt: ByteArray, info: ByteArray): ByteArray {
        val mac = Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(if (salt.isEmpty()) ByteArray(32) else salt, "HmacSHA256"))
        val prk = mac.doFinal(ikm)
        mac.init(SecretKeySpec(prk, "HmacSHA256"))
        mac.update(info)
        mac.update(1)
        return mac.doFinal()
    }

    private fun aad(box: String, dev: String, dir: String) = "1|$box|$dev|$dir".toByteArray(Charsets.UTF_8)

    private fun cipher(mode: Int, shared: ByteArray, salt: ByteArray, iv: ByteArray, box: String, dev: String, dir: String): Cipher {
        val key = hkdf32(shared, salt, "ai-cockpit/v1/$dir".toByteArray(Charsets.UTF_8))
        return Cipher.getInstance("AES/GCM/NoPadding").apply {
            init(mode, SecretKeySpec(key, "AES"), GCMParameterSpec(128, iv))
            updateAAD(aad(box, dev, dir))
        }
    }

    // ---------- Umschlag ----------

    @Serializable
    data class Envelope(
        val v: Int = 1,
        val dev: String,
        val salt: String,
        val iv: String,
        val ct: String,
        val pub: String? = null,
    )

    /**
     * Verschlüsselt den Klartext (UTF-8-JSON) für die Gegenseite.
     * [dev] ist in beiden Richtungen die Kennung des Handys. [withPub] nur beim Koppeln.
     */
    fun seal(
        priv: ByteArray, pub: ByteArray, peerPub: ByteArray, box: String, dir: String,
        plaintext: String, withPub: Boolean = false, dev: String = deviceId(pub),
    ): Envelope {
        val salt = randomBytes(16)
        val iv = randomBytes(12)
        val c = cipher(Cipher.ENCRYPT_MODE, sharedSecret(priv, peerPub), salt, iv, box, dev, dir)
        val ct = c.doFinal(plaintext.toByteArray(Charsets.UTF_8)) // Tag (16 Byte) hängt am Ende, wie WebCrypto
        return Envelope(1, dev, b64u(salt), b64u(iv), b64u(ct), if (withPub) b64u(pub) else null)
    }

    fun seal(priv: ByteArray, pub: ByteArray, peerPub: ByteArray, box: String, dir: String, payload: JsonObject, withPub: Boolean = false) =
        seal(priv, pub, peerPub, box, dir, payload.toString(), withPub)

    /** Entschlüsselt ein Paket der Gegenseite; wirft bei falschem Schlüssel oder veränderten Daten. */
    fun open(priv: ByteArray, peerPub: ByteArray, box: String, dir: String, env: Envelope): String {
        require(env.v == 1) { "Unbekannte Version ${env.v}" }
        val c = cipher(Cipher.DECRYPT_MODE, sharedSecret(priv, peerPub), unb64u(env.salt), unb64u(env.iv), box, env.dev, dir)
        return String(c.doFinal(unb64u(env.ct)), Charsets.UTF_8)
    }

    fun envelopeToJson(env: Envelope): String = json.encodeToString(Envelope.serializer(), env)
    fun envelopeFromJson(text: String): Envelope = json.decodeFromString(Envelope.serializer(), text)
}
