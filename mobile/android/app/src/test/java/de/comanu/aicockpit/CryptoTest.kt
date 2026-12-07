package de.comanu.aicockpit

import de.comanu.aicockpit.core.Crypto
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.File

/**
 * Abgleich mit der Referenz-Umsetzung (relay/public/crypto.js): mobile/testvektoren.json enthält feste
 * Schlüssel und je einen Umschlag pro Richtung. Die App muss beide öffnen können.
 */
class CryptoTest {
    private val v: JsonObject by lazy {
        // Arbeitsverzeichnis der Unit-Tests ist mobile/android/app
        val file = listOf("../../testvektoren.json", "../testvektoren.json", "mobile/testvektoren.json")
            .map(::File).firstOrNull { it.exists() } ?: error("mobile/testvektoren.json nicht gefunden")
        Json.parseToJsonElement(file.readText()).jsonObject
    }

    private fun JsonObject.str(vararg path: String): String {
        var o: JsonObject = this
        for (p in path.dropLast(1)) o = o[p]!!.jsonObject
        return o[path.last()]!!.jsonPrimitive.content
    }

    private fun bytes(vararg path: String) = Crypto.unb64u(v.str(*path))
    private val box get() = v.str("box")

    @Test fun kennungenWieReferenz() {
        assertEquals(v.str("phone", "dev"), Crypto.deviceId(bytes("phone", "pub")))
        assertEquals(box, Crypto.mailboxOf(v.str("token")))
        assertEquals(32, bytes("phone", "priv").size)
        assertEquals(65, bytes("mac", "pub").size)
    }

    @Test fun ecdhIstSymmetrisch() {
        val a = Crypto.sharedSecret(bytes("phone", "priv"), bytes("mac", "pub"))
        val b = Crypto.sharedSecret(bytes("mac", "priv"), bytes("phone", "pub"))
        assertEquals(32, a.size)
        assertArrayEquals(a, b)
    }

    @Test fun oeffnetStandVomRechner() {
        val env = Crypto.envelopeFromJson(v["toPhone"]!!.jsonObject["env"].toString())
        val plain = Crypto.open(bytes("phone", "priv"), bytes("mac", "pub"), box, Crypto.TO_PHONE, env)
        assertEquals(v["toPhone"]!!.jsonObject["plain"], Json.parseToJsonElement(plain))
    }

    @Test fun oeffnetAuftragWieDasCockpit() {
        val env = Crypto.envelopeFromJson(v["toMac"]!!.jsonObject["env"].toString())
        assertEquals(v.str("phone", "pub"), env.pub)
        val expected = v["toMac"]!!.jsonObject["plain"]
        // So öffnet das Cockpit (eigener privater Schlüssel + pub aus dem Umschlag) …
        val asMac = Crypto.open(bytes("mac", "priv"), Crypto.unb64u(env.pub!!), box, Crypto.TO_MAC, env)
        assertEquals(expected, Json.parseToJsonElement(asMac))
        // … und mit dem Schlüssel des Handys geht es ebenso (ECDH ist symmetrisch)
        val asPhone = Crypto.open(bytes("phone", "priv"), bytes("mac", "pub"), box, Crypto.TO_MAC, env)
        assertEquals(expected, Json.parseToJsonElement(asPhone))
    }

    @Test fun falscheRichtungOderPostfachScheitert() {
        val env = Crypto.envelopeFromJson(v["toPhone"]!!.jsonObject["env"].toString())
        for ((b, dir) in listOf(box to Crypto.TO_MAC, box.reversed() to Crypto.TO_PHONE)) {
            try {
                Crypto.open(bytes("phone", "priv"), bytes("mac", "pub"), b, dir, env)
                fail("hätte scheitern müssen")
            } catch (_: javax.crypto.AEADBadTagException) {
            }
        }
    }

    @Test fun eigenerUmschlagIstFuerReferenzLesbar() {
        // Mit den Testschlüsseln verschlüsseln und so öffnen, wie es das Cockpit täte
        val plain = """{"id":"x1","ts":1765000000,"type":"send","sessionId":"s1","text":"Grüße ✓\nzweite Zeile"}"""
        val env = Crypto.seal(bytes("phone", "priv"), bytes("phone", "pub"), bytes("mac", "pub"), box, Crypto.TO_MAC, plain, withPub = true)
        assertEquals(v.str("phone", "dev"), env.dev)
        assertEquals(16, Crypto.unb64u(env.salt).size)
        assertEquals(12, Crypto.unb64u(env.iv).size)
        assertEquals(plain.toByteArray().size + 16, Crypto.unb64u(env.ct).size)
        val back = Crypto.envelopeFromJson(Crypto.envelopeToJson(env))
        assertEquals(plain, Crypto.open(bytes("mac", "priv"), Crypto.unb64u(back.pub!!), box, Crypto.TO_MAC, back))
    }

    @Test fun neuesSchluesselpaarRundlauf() {
        val phone = Crypto.generateKeyPair()
        val mac = Crypto.generateKeyPair()
        assertEquals(32, phone.priv.size)
        assertEquals(65, phone.pub.size)
        assertEquals(4.toByte(), phone.pub[0])
        assertEquals(22, phone.dev.length)
        val env = Crypto.seal(phone.priv, phone.pub, mac.pub, box, Crypto.TO_PHONE, """{"a":"ä"}""")
        assertNull(env.pub)
        assertEquals("""{"a":"ä"}""", Crypto.open(mac.priv, phone.pub, box, Crypto.TO_PHONE, env))
        assertArrayEquals(Crypto.sharedSecret(phone.priv, mac.pub), Crypto.sharedSecret(mac.priv, phone.pub))
    }

    @Test fun umschlagFormat() {
        val k = Crypto.generateKeyPair()
        val json = Crypto.envelopeToJson(Crypto.seal(k.priv, k.pub, k.pub, box, Crypto.TO_MAC, "{}"))
        assertTrue(json.startsWith("""{"v":1,"dev":""""))
        assertFalse("pub" in json)
        assertFalse("=" in json)
    }
}
