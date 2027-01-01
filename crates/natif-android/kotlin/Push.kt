package dev.natif

import com.google.firebase.messaging.FirebaseMessaging
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import java.util.UUID
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.suspendCancellableCoroutine

internal fun startPush() {
    Notices.mainChannel()
    Notices.token = {
        suspendCancellableCoroutine { waiting ->
            FirebaseMessaging.getInstance().token
                .addOnSuccessListener { waiting.resume(it) }
                .addOnFailureListener { waiting.resumeWithException(it) }
        }
    }
}

class PushService : FirebaseMessagingService() {
    override fun onMessageReceived(message: RemoteMessage) {
        val shown = message.notification ?: return
        val id = shown.tag ?: message.messageId ?: "${UUID.randomUUID()}"
        Notices.show(id, shown.title.orEmpty(), shown.body.orEmpty(), message.data["page"], shown.channelId)
    }
}
