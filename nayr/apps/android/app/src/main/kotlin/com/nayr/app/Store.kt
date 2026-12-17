package com.nayr.app

import android.content.Context
import android.util.Base64
import java.io.File
import nayr.sdk.Nayr
import java.security.SecureRandom

/** One message the user created or received on this device. */
data class Entry(
    val timestamp: Long,
    val direction: String, // "sent" or "received"
    val frames: Int,
    val text: String,
)

/**
 * Local storage: history, the device identity and small settings. Plain files in
 * the app's private directory, no cloud, nothing leaves the phone.
 */
object Store {
    private fun historyFile(ctx: Context) = File(ctx.filesDir, "history.txt")

    fun history(ctx: Context): List<Entry> {
        val f = historyFile(ctx)
        if (!f.exists()) return emptyList()
        return f.readLines().mapNotNull { line ->
            val parts = line.split('|')
            if (parts.size < 4) return@mapNotNull null
            val text = try {
                String(Base64.decode(parts[3], Base64.NO_WRAP), Charsets.UTF_8)
            } catch (e: Exception) {
                return@mapNotNull null
            }
            Entry(parts[0].toLongOrNull() ?: 0L, parts[1], parts[2].toIntOrNull() ?: 1, text)
        }.sortedByDescending { it.timestamp }
    }

    fun add(ctx: Context, entry: Entry) {
        val encoded = Base64.encodeToString(entry.text.toByteArray(Charsets.UTF_8), Base64.NO_WRAP)
        historyFile(ctx).appendText("${entry.timestamp}|${entry.direction}|${entry.frames}|$encoded\n")
    }

    fun clearHistory(ctx: Context) {
        historyFile(ctx).delete()
    }

    /** This device's long-term identity secret (32 random bytes, created once). */
    fun identitySecret(ctx: Context): ByteArray {
        val prefs = ctx.getSharedPreferences("nayr", Context.MODE_PRIVATE)
        val stored = prefs.getString("identity", null)
        if (stored != null) return Base64.decode(stored, Base64.NO_WRAP)
        val secret = ByteArray(32)
        SecureRandom().nextBytes(secret)
        prefs.edit().putString("identity", Base64.encodeToString(secret, Base64.NO_WRAP)).apply()
        return secret
    }

    fun peerKey(ctx: Context): ByteArray? {
        val s = ctx.getSharedPreferences("nayr", Context.MODE_PRIVATE).getString("peer", null)
        return s?.let { Base64.decode(it, Base64.NO_WRAP) }
    }

    fun setPeerKey(ctx: Context, key: ByteArray) {
        ctx.getSharedPreferences("nayr", Context.MODE_PRIVATE).edit()
            .putString("peer", Base64.encodeToString(key, Base64.NO_WRAP)).apply()
    }

    fun fingerprint(ctx: Context): String = Nayr.fingerprint(Nayr.identityPublic(identitySecret(ctx)))
}
