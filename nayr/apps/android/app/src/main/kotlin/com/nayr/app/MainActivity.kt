package com.nayr.app

import android.os.Bundle
import com.nayr.ui.Screens
import nayr.sdk.Nayr

/** Home: engine status, fingerprint, the two main actions, the rest as rows. */
class MainActivity : NayrActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val ready = Nayr.isLoaded
        val selftest = if (ready) {
            runCatching { Nayr.selftest() }
                .fold(
                    onSuccess = { "الاختبار الذاتي: نجح (${Nayr.selftestChecks()} فحوص)" },
                    onFailure = { "الاختبار الذاتي: لم يكتمل (${it.message})" },
                )
        } else {
            "المحرك غير محمّل على هذا الجهاز"
        }
        val state = Screens.Home(
            fingerprint = if (ready) Store.fingerprint(this) else "—",
            engineCount = if (ready) Nayr.engines().size else 0,
            version = if (ready) Nayr.version() else "—",
            maxTextBytes = if (ready) Nayr.maxTextBytes() else 0,
            selftest = selftest,
            ready = ready,
        )
        setContentView(
            Screens.home(
                this,
                state,
                Screens.HomeActions(
                    onCreate = { open(CreateActivity::class.java) },
                    onOptical = { open(OpticalActivity::class.java) },
                    onReceive = { open(ReceiveActivity::class.java) },
                    onDeveloper = { open(DeveloperActivity::class.java) },
                    onMotionReceive = {
                        startActivity(
                            android.content.Intent(this, ReceiveActivity::class.java).putExtra("motion", true),
                        )
                    },
                    onSession = { open(SessionActivity::class.java) },
                    onHistory = { open(HistoryActivity::class.java) },
                    onSettings = { open(SettingsActivity::class.java) },
                    onCopyFingerprint = { copy(state.fingerprint, "بصمة ناير") },
                ),
            ),
        )
    }
}
