package com.pedro.routine.android.notifications

import android.content.Context
import androidx.work.CoroutineWorker
import androidx.work.WorkerParameters

class NotificationSyncWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {

    override suspend fun doWork(): Result {
        // Always return Result.success() so transient offline states wait cleanly for the next 30-min cycle
        LocalNotificationScheduler.syncNow(applicationContext)
        return Result.success()
    }
}
