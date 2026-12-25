package dev.freeton.vpn.vpn

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class FreetonVpnServiceTest {
    private val sampleSpecJson = """
        {
          "server_name": "SG-FREE#1",
          "country": "SG",
          "domain": "sg-01.protonvpn.net",
          "entry_ip": "198.51.100.10",
          "server_pubkey": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
          "private_key": "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB=",
          "address": "10.2.0.2/32",
          "dns": "10.2.0.1, 1.1.1.1",
          "port": 51820,
          "allowed_ips": "0.0.0.0/0",
          "mtu": 1380
        }
    """.trimIndent()

    @Test
    fun parsesAllValidatedTunnelSpecFieldsAndBuildsWgQuickConfig() {
        val spec = WireGuardSpecMapper.parseSpecJson(sampleSpecJson)
        assertEquals("SG-FREE#1", spec.serverName)
        assertEquals("SG", spec.country)
        assertEquals("198.51.100.10", spec.entryIp)
        assertEquals(51820, spec.port)
        assertEquals("0.0.0.0/0", spec.allowedIps)
        assertEquals(1380, spec.mtu)

        val text = WireGuardSpecMapper.toWgQuickConfigText(spec)
        assertTrue(text.contains("MTU = 1380"))
        assertTrue(text.contains("Endpoint = 198.51.100.10:51820"))
        assertTrue(text.contains("AllowedIPs = 0.0.0.0/0"))
        assertTrue(text.contains("DNS = 10.2.0.1, 1.1.1.1"))
    }

    @Test(expected = IllegalArgumentException::class)
    fun rejectsOutOfRangePort() {
        WireGuardSpecMapper.parseSpecJson(sampleSpecJson.replace("51820", "70000"))
    }

    @Test
    fun handshakeVerifierChecksFreshnessAndEmitsExpectedStateJson() {
        assertFalse(HandshakeVerifier.isFreshHandshake(0L, 1_000L))
        assertFalse(HandshakeVerifier.isFreshHandshake(999L, 1_000L))
        assertTrue(HandshakeVerifier.isFreshHandshake(1_000L, 1_000L))
        assertTrue(HandshakeVerifier.isFreshHandshake(1_500L, 1_000L))

        val spec = WireGuardSpecMapper.parseSpecJson(sampleSpecJson)
        val verifying = HandshakeVerifier.verifyingJson(spec, 1_700_000_000L)
        assertTrue(verifying.contains("\"Verifying\""))
        assertTrue(verifying.contains("SG-FREE#1"))

        val unverified = HandshakeVerifier.unverifiedJson(spec, 1_700_000_000L, "DNS timeout")
        assertTrue(unverified.contains("\"Unverified\""))
        assertTrue(unverified.contains("DNS timeout"))
        assertEquals("\"Disconnected\"", HandshakeVerifier.disconnectedJson())
    }

    @Test
    fun connectGenerationTrackerInvalidatesStaleAttemptsOnSwitchAndCancel() {
        val tracker = ConnectGenerationTracker()
        val first = tracker.next()
        assertTrue(tracker.isCurrent(first))

        // Rapid server switch invalidates the first generation.
        val second = tracker.next()
        assertFalse(tracker.isCurrent(first))
        assertTrue(tracker.isCurrent(second))

        // Disconnect / revoke cancels all active attempts.
        tracker.cancelAll()
        assertFalse(tracker.isCurrent(second))
    }
}
