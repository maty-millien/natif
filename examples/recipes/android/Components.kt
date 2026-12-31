package dev.natif

import android.R
import android.widget.VideoView
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.viewinterop.AndroidView

val components: Map<String, @Composable (value: String, send: (String) -> Unit, modifier: Modifier) -> Unit> =
    mapOf("Video" to { value, send, modifier -> Video(value, send, modifier) })

@Composable
private fun Video(url: String, send: (String) -> Unit, modifier: Modifier) {
    var player by remember { mutableStateOf<VideoView?>(null) }
    var playing by remember { mutableStateOf(false) }
    Box(modifier, Alignment.Center, propagateMinConstraints = true) {
        AndroidView(
            factory = { context ->
                VideoView(context).apply {
                    setOnPreparedListener { seekTo(1) }
                    setOnCompletionListener {
                        playing = false
                        send("ended")
                    }
                    setVideoPath(url)
                    player = this
                }
            },
            modifier = Modifier.clickable(playing) {
                player?.pause()
                playing = false
            },
            onRelease = { it.stopPlayback() },
        )
        if (!playing) Box(contentAlignment = Alignment.Center) {
            FilledIconButton({
                player?.start()
                playing = true
            }) { Icon(painterResource(R.drawable.ic_media_play), "Play") }
        }
    }
}
