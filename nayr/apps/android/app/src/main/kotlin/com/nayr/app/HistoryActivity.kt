package com.nayr.app

import android.content.Intent
import android.os.Bundle
import com.nayr.ui.Screens
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Everything this device created or received, with an empty state. */
class HistoryActivity : NayrActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val entries = Store.history(this)
        val fmt = SimpleDateFormat("d MMM · h:mm a", Locale("ar"))
        val items = entries.map {
            Screens.HistoryItem(
                time = fmt.format(Date(it.timestamp)),
                sent = it.direction == "sent",
                frames = it.frames,
                preview = it.text.replace("\n", " ").take(140),
            )
        }
        setContentView(
            Screens.history(
                this,
                items,
                onOpen = { i ->
                    startActivity(
                        Intent(this, DisplayActivity::class.java).putExtra("text", entries[i].text),
                    )
                },
                onBack = { finish() },
            ),
        )
    }
}
