package com.motionstudio.ui.editor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateRotation
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import com.motionstudio.core.EditorSession

/** Even-odd test; [corners] is `x, y` per corner. */
private fun contains(corners: List<Double>, x: Double, y: Double): Boolean {
    var inside = false
    var previous = corners.size - 2
    for (i in corners.indices step 2) {
        val (x0, y0) = corners[i] to corners[i + 1]
        val (x1, y1) = corners[previous] to corners[previous + 1]
        if ((y0 > y) != (y1 > y) && x < (x1 - x0) * (y - y0) / (y1 - y0) + x0) inside = !inside
        previous = i
    }
    return inside
}

/**
 * Direct manipulation over the preview: tap selects, drag moves, two fingers
 * scale and rotate. Also outlines the selected layer.
 */
@Composable
internal fun CanvasOverlay(
    editor: EditorViewModel,
    session: EditorSession,
    projectWidth: Int,
    modifier: Modifier = Modifier,
) {
    val outline = remember(session, editor.selected, editor.timeMs, editor.revision) {
        editor.selected?.let { session.outline(it, editor.timeMs.toULong()) }.orEmpty()
    }
    val ink = MaterialTheme.colorScheme.tertiary
    Canvas(
        modifier.pointerInput(session, projectWidth) {
            awaitEachGesture {
                val down = awaitFirstDown(requireUnconsumed = false)
                // Project pixels per screen pixel.
                val scale = projectWidth.toDouble() / size.width
                val x = down.position.x * scale
                val y = down.position.y * scale
                val time = editor.timeMs.toULong()
                var travelled = Offset.Zero
                var fingers = 1
                var target: ULong? = null
                var started = false
                do {
                    val event = awaitPointerEvent()
                    val pressed = event.changes.count { it.pressed }
                    fingers = maxOf(fingers, pressed)
                    var pan = event.calculatePan()
                    travelled += pan
                    if (!started && pressed > 0 &&
                        (pressed > 1 || travelled.getDistance() > viewConfiguration.touchSlop)
                    ) {
                        started = true
                        pan = travelled
                        val selected = editor.selected
                        val keep = selected != null &&
                            (pressed > 1 || contains(session.outline(selected, time), x, y))
                        target = if (keep) selected else session.pick(time, x, y)
                        if (target != null) {
                            editor.playing = false
                            editor.selected = target
                        }
                    }
                    val id = target
                    if (started && id != null && pressed > 0) {
                        val zoom = event.calculateZoom()
                        val rotation = event.calculateRotation()
                        editor.live(id) {
                            it.transformBy(
                                id,
                                pan.x * scale,
                                pan.y * scale,
                                zoom.toDouble(),
                                rotation.toDouble(),
                                time,
                            )
                        }
                        event.changes.forEach { it.consume() }
                    }
                } while (event.changes.any { it.pressed })

                if (started) {
                    editor.endGesture()
                } else if (fingers == 1) {
                    editor.selected = session.pick(time, x, y)
                }
            }
        },
    ) {
        if (outline.size != 8) return@Canvas
        val scale = size.width / projectWidth
        val corners = outline.chunked(2).map { (x, y) ->
            Offset(x.toFloat() * scale, y.toFloat() * scale)
        }
        val path = Path().apply {
            moveTo(corners[0].x, corners[0].y)
            corners.drop(1).forEach { lineTo(it.x, it.y) }
            close()
        }
        drawPath(path, ink, style = Stroke(width = 2.dp.toPx()))
        corners.forEach { drawCircle(ink, radius = 4.dp.toPx(), center = it) }
    }
}
