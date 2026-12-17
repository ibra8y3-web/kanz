package com.nayr.app

import android.app.Application

class NayrApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Crash.install(this)
        // Every screen shows this, so a screenshot or a crash report says which
        // build the user is running.
        com.nayr.ui.Version.label = "v" + packageManager.getPackageInfo(packageName, 0).versionName
    }
}
