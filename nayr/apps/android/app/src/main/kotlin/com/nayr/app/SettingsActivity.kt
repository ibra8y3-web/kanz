package com.nayr.app

import android.os.Bundle
import com.nayr.ui.Screens
import nayr.sdk.Nayr

/** What this build contains, measured on the device. */
class SettingsActivity : NayrActivity() {
    private var selftest = "لم يُشغَّل بعد"

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        render()
    }

    private fun render() {
        val dark = (resources.configuration.uiMode and
            android.content.res.Configuration.UI_MODE_NIGHT_MASK) ==
            android.content.res.Configuration.UI_MODE_NIGHT_YES
        setContentView(
            Screens.settings(
                this,
                Screens.Settings(
                    version = Nayr.version().substringBefore(" ffi"),
                    abi = Nayr.abiVersion(),
                    maxTextBytes = Nayr.maxTextBytes(),
                    engines = Nayr.engines(),
                    selftest = selftest,
                    dark = dark,
                ),
                Screens.SettingsActions(
                    onSelftest = {
                        val t0 = System.nanoTime()
                        selftest = runCatching { Nayr.selftest() }.fold(
                            onSuccess = { "نجح: ${Nayr.selftestChecks()} فحوص في ${(System.nanoTime() - t0) / 1_000_000} مللي ثانية" },
                            onFailure = { "فشل: ${it.message}" },
                        )
                        render()
                    },
                    onClearHistory = {
                        Store.clearHistory(this)
                        selftest = "مُسح السجل"
                        render()
                    },
                ),
                onBack = { finish() },
            ),
        )
    }
}
