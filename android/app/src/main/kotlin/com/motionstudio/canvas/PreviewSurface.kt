package com.motionstudio.canvas

import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import com.motionstudio.core.PreviewRenderer
import java.util.concurrent.CountDownLatch

/** Owns the renderer on its own thread; only the newest requested time is drawn. */
private class PreviewHost(private val onError: (String) -> Unit) : SurfaceHolder.Callback {
    private val thread = HandlerThread("motion-preview").apply { start() }
    private val handler = Handler(thread.looper)

    // Touched only on the render thread.
    private var renderer: PreviewRenderer? = null

    @Volatile
    private var timeMs = 0L

    private val draw = Runnable {
        guard { renderer?.render(timeMs.toULong()) }
    }

    private fun guard(block: () -> Unit) {
        runCatching(block).onFailure {
            Log.e("MotionPreview", "render failed", it)
            onError(it.message ?: it.javaClass.simpleName)
        }
    }

    fun show(time: Long) {
        timeMs = time
        handler.removeCallbacks(draw)
        handler.post(draw)
    }

    override fun surfaceCreated(holder: SurfaceHolder) = Unit

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        val surface = holder.surface
        handler.post {
            guard {
                val current = renderer
                if (current == null) {
                    renderer = PreviewRenderer.demo(
                        NativeWindow.acquire(surface).toULong(),
                        width.toUInt(),
                        height.toUInt(),
                    )
                } else {
                    current.resize(width.toUInt(), height.toUInt())
                }
            }
            draw.run()
        }
    }

    // The surface must not be used after this returns, so wait for the release.
    override fun surfaceDestroyed(holder: SurfaceHolder) {
        val done = CountDownLatch(1)
        val posted = handler.post {
            close()
            done.countDown()
        }
        if (posted) done.await()
    }

    private fun close() {
        renderer?.close()
        renderer = null
    }

    fun release() {
        handler.post { close() }
        thread.quitSafely()
    }
}

/** GPU preview of the demo scene at [timeMs]. Colors come only from the project. */
@Composable
fun PreviewSurface(timeMs: Long, onError: (String) -> Unit, modifier: Modifier = Modifier) {
    val currentOnError by rememberUpdatedState(onError)
    val host = remember { PreviewHost { currentOnError(it) } }
    DisposableEffect(host) {
        onDispose { host.release() }
    }
    LaunchedEffect(host, timeMs) { host.show(timeMs) }
    AndroidView(
        factory = { context -> SurfaceView(context).apply { holder.addCallback(host) } },
        modifier = modifier,
    )
}
