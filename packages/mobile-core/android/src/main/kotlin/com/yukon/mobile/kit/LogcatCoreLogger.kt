package com.yukon.mobile.kit

import android.util.Log
import com.yukon.mobile.CoreLogger
import com.yukon.mobile.LogLevel

class LogcatCoreLogger(private val tag: String = "YukonCore") : CoreLogger {
    override fun log(level: LogLevel, code: String, count: Long?) {
        val message = if (count == null) code else "$code count=$count"
        when (level) {
            LogLevel.ERROR -> Log.e(tag, message)
            LogLevel.WARN -> Log.w(tag, message)
            LogLevel.INFO -> Log.i(tag, message)
            LogLevel.DEBUG -> Log.d(tag, message)
        }
    }
}
