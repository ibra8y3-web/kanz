package com.nayr.app

import android.os.Bundle
import com.nayr.ui.Screens
import nayr.sdk.Nayr

/** Identity, peer key, and a full handshake + encrypted exchange in one process. */
class SessionActivity : NayrActivity() {
    private var peer: String? = null
    private var report: String? = null
    private var state = "لا جلسة"
    private var encrypted = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        peer = Store.peerKey(this)?.let { runCatching { Nayr.fingerprint(it) }.getOrNull() }
        render()
    }

    private fun render() {
        val fingerprint = runCatching { Store.fingerprint(this) }.getOrDefault("—")
        setContentView(
            Screens.session(
                this,
                Screens.Session(fingerprint, peer, state, report, encrypted),
                Screens.SessionActions(
                    onRunLocalSession = {
                        runCatching { Nayr.sessionLocalTest() }
                            .onSuccess {
                                report = it
                                encrypted = it.contains("aead=true") && it.contains("replay_refused=true")
                                state = if (encrypted) "جلسة مفتوحة" else "فشل"
                                render()
                            }
                            .onFailure {
                                report = it.message
                                state = "فشل"
                                render()
                            }
                    },
                    onPeerKey = { hex ->
                        val clean = hex.trim().replace(" ", "")
                        if (clean.length != 64) {
                            peer = "المفتاح يجب أن يكون ٦٤ حرفًا سداسيًا"
                        } else {
                            runCatching {
                                val key = ByteArray(32) { clean.substring(it * 2, it * 2 + 2).toInt(16).toByte() }
                                Store.setPeerKey(this, key)
                                Nayr.fingerprint(key)
                            }.onSuccess { peer = it }.onFailure { peer = "مفتاح غير صالح" }
                        }
                        render()
                    },
                    onCopyFingerprint = { copy(fingerprint, "بصمة ناير") },
                ),
                onBack = { finish() },
            ),
        )
    }
}
