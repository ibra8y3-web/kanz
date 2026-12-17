package com.nayr.app

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Bundle
import android.widget.Toast
import com.nayr.ui.Screens

/** The developer section: the format, the two calls, the types, the limits. */
class DeveloperActivity : NayrActivity() {
    private var tab = 0
    private var copied: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        render()
    }

    private fun render() {
        val view = Screens.developer(
            this,
            Screens.Developer(tab = tab, copied = copied),
            Screens.DeveloperActions(
                onTab = { i -> tab = i; render() },
                onCopy = { code ->
                    val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                    cm.setPrimaryClip(ClipData.newPlainText("NAYR", code))
                    copied = listOf("Kotlin", "Rust", "C", "JS")[tab]
                    Toast.makeText(this, "نُسخ الكود", Toast.LENGTH_SHORT).show()
                    render()
                },
                onBack = { finish() },
            ),
        )
        setContentView(view)
    }
}
