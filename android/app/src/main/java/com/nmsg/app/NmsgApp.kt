package com.nmsg.app

import android.app.Application
import android.content.Context
import com.nmsg.app.core.NativeCore
import com.nmsg.app.core.EncryptedTokenStore

class NmsgApp : Application() {
    override fun attachBaseContext(base: Context) {
        super.attachBaseContext(AppLanguage.wrap(base))
    }

    override fun onCreate() {
        super.onCreate()
        NativeCore.nativeInit(this)
        // Токены сессии живут в EncryptedSharedPreferences, а не в SQLite.
        NativeCore.nativeSetTokenStore(EncryptedTokenStore(this))
    }
}
