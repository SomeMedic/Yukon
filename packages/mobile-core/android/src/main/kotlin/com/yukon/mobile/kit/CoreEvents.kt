package com.yukon.mobile.kit

import com.yukon.mobile.CoreEvent
import com.yukon.mobile.EventStream
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow

fun EventStream.asFlow(): Flow<CoreEvent> = flow {
    try {
        while (true) {
            emit(next() ?: break)
        }
    } catch (cancelled: CancellationException) {
        stop()
        throw cancelled
    }
}
