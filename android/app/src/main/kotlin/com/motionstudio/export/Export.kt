package com.motionstudio.export

import android.graphics.Bitmap
import android.media.Image
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.MediaMuxer
import android.util.Log
import android.view.Surface
import androidx.annotation.StringRes
import com.motionstudio.R
import com.motionstudio.canvas.NativeWindow
import com.motionstudio.core.Exporter
import com.motionstudio.core.PreviewRenderer
import java.io.File
import java.nio.ByteBuffer
import java.util.Locale
import java.util.zip.Deflater
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** [fpsLimit] of 0 keeps the project's frame rate. */
enum class ExportFormat(
    val mime: String,
    val fileName: String,
    val fpsLimit: Int,
    @param:StringRes val label: Int,
) {
    MP4("video/mp4", "motionstudio.mp4", 0, R.string.format_mp4),

    // Many viewers slow down GIFs that run faster than this.
    GIF("image/gif", "motionstudio.gif", 25, R.string.format_gif),
    PNG("application/zip", "motionstudio-frames.zip", 0, R.string.format_png),
}

class ExportCancelled : Exception()

private const val TIMEOUT_US = 10_000L

/**
 * Writes the whole export into [target]. Call from a worker thread; [step]
 * receives the progress and throws [ExportCancelled] to stop.
 */
fun export(exporter: Exporter, format: ExportFormat, target: File, step: (Float) -> Unit): Boolean {
    var direct = false
    val frames = exporter.frames().toInt()
    val report = { frame: Int -> step(frame.toFloat() / frames) }
    when (format) {
        ExportFormat.MP4 -> direct = mp4(exporter, target, report)
        ExportFormat.GIF -> {
            repeat(frames) {
                report(it)
                exporter.addGifFrame(it.toUInt())
            }
            target.writeBytes(exporter.finishGif())
        }
        ExportFormat.PNG -> images(exporter, target, report)
    }
    return direct
}

/**
 * Lets the GPU draw straight into the encoder, which is much faster. Not every
 * device supports that, so a failure falls back to copying the pixels over.
 * Returns whether the direct path was used.
 */
private fun mp4(exporter: Exporter, target: File, report: (Int) -> Unit): Boolean {
    try {
        video(exporter, target, report, direct = true)
        return true
    } catch (cancelled: ExportCancelled) {
        throw cancelled
    } catch (error: Exception) {
        Log.w("MotionExport", "direct encoding failed, copying frames instead", error)
    }
    target.delete()
    video(exporter, target, report, direct = false)
    return false
}

private fun images(exporter: Exporter, target: File, report: (Int) -> Unit) {
    val bitmap = Bitmap.createBitmap(
        exporter.width().toInt(),
        exporter.height().toInt(),
        Bitmap.Config.ARGB_8888,
    )
    ZipOutputStream(target.outputStream().buffered()).use { zip ->
        // PNG data is already compressed.
        zip.setLevel(Deflater.NO_COMPRESSION)
        repeat(exporter.frames().toInt()) {
            report(it)
            bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(exporter.renderRgba(it.toUInt())))
            zip.putNextEntry(ZipEntry(String.format(Locale.ROOT, "frame_%05d.png", it)))
            check(bitmap.compress(Bitmap.CompressFormat.PNG, 100, zip))
            zip.closeEntry()
        }
    }
    bitmap.recycle()
}

/** H.264 in MP4 through the device's encoder. */
private fun video(exporter: Exporter, target: File, report: (Int) -> Unit, direct: Boolean) {
    val width = exporter.width().toInt()
    val height = exporter.height().toInt()
    val fps = exporter.fps().toInt()
    val frames = exporter.frames().toInt()
    val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, width, height).apply {
        setInteger(
            MediaFormat.KEY_COLOR_FORMAT,
            if (direct) {
                MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface
            } else {
                MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible
            },
        )
        val bitRate = (width.toLong() * height * fps * 15 / 100).coerceIn(2_000_000L, 40_000_000L)
        setInteger(MediaFormat.KEY_BIT_RATE, bitRate.toInt())
        setInteger(MediaFormat.KEY_FRAME_RATE, fps)
        setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1)
        // Matches the conversion done by the engine.
        setInteger(MediaFormat.KEY_COLOR_STANDARD, MediaFormat.COLOR_STANDARD_BT709)
        setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_LIMITED)
        setInteger(MediaFormat.KEY_COLOR_TRANSFER, MediaFormat.COLOR_TRANSFER_SDR_VIDEO)
    }
    val codec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
    var surface: Surface? = null
    var renderer: PreviewRenderer? = null
    var muxer: MediaMuxer? = null
    try {
        codec.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
        if (direct) {
            val input = codec.createInputSurface()
            surface = input
            renderer = PreviewRenderer(
                NativeWindow.acquire(input).toULong(),
                width.toUInt(),
                height.toUInt(),
            )
        }
        codec.start()
        val output = MediaMuxer(target.path, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
        muxer = output
        val info = MediaCodec.BufferInfo()
        var track = -1
        var written = 0
        var finished = false

        /** Moves one encoded buffer to the file; returns whether there was one. */
        fun drain(timeoutUs: Long): Boolean {
            val index = codec.dequeueOutputBuffer(info, timeoutUs)
            if (index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                track = output.addTrack(codec.outputFormat)
                output.start()
                return true
            }
            if (index < 0) return false
            val config = info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0
            if (!config && info.size > 0) {
                // Surface input is stamped with the wall clock. Frames come out
                // in order, so their real times follow from the count.
                info.presentationTimeUs = written * 1_000_000L / fps
                output.writeSampleData(track, checkNotNull(codec.getOutputBuffer(index)), info)
                written++
            }
            codec.releaseOutputBuffer(index, false)
            if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) finished = true
            return true
        }

        var next = 0
        var inputDone = false
        while (!finished) {
            // Also while draining, so that a slow encoder can be cancelled.
            report(next)
            val gpu = renderer
            if (gpu != null) {
                if (next < frames) {
                    gpu.renderExport(exporter, next.toUInt())
                    next++
                    while (drain(0)) Unit
                } else {
                    if (!inputDone) codec.signalEndOfInputStream()
                    inputDone = true
                    drain(TIMEOUT_US)
                }
            } else {
                if (!inputDone) {
                    val index = codec.dequeueInputBuffer(TIMEOUT_US)
                    if (index >= 0) {
                        val time = next * 1_000_000L / fps
                        if (next < frames) {
                            val image = checkNotNull(codec.getInputImage(index))
                            fill(image, exporter.renderI420(next.toUInt()), width, height)
                            codec.queueInputBuffer(index, 0, width * height * 3 / 2, time, 0)
                            next++
                        } else {
                            codec.queueInputBuffer(index, 0, 0, time, MediaCodec.BUFFER_FLAG_END_OF_STREAM)
                            inputDone = true
                        }
                    }
                }
                drain(TIMEOUT_US)
            }
        }
        check(written == frames) { "the encoder kept $written of $frames frames" }
        output.stop()
    } finally {
        // The renderer draws into the surface, so it goes first.
        renderer?.close()
        surface?.release()
        codec.release()
        // Releasing an unfinished muxer can throw, which would hide the real error.
        runCatching { muxer?.release() }
    }
}

/** Copies planar [yuv] into the encoder's image, whatever its strides are. */
private fun fill(image: Image, yuv: ByteArray, width: Int, height: Int) {
    var offset = 0
    image.planes.forEachIndexed { index, plane ->
        val planeWidth = if (index == 0) width else width / 2
        val planeHeight = if (index == 0) height else height / 2
        val buffer = plane.buffer
        val start = buffer.position()
        val step = plane.pixelStride
        // Interleaved planes share memory, so a row is read, changed and written
        // back as a whole. That is far faster than one buffer call per byte.
        val row = ByteArray((planeWidth - 1) * step + 1)
        repeat(planeHeight) { line ->
            buffer.position(start + line * plane.rowStride)
            if (step == 1) {
                buffer.put(yuv, offset, planeWidth)
            } else {
                buffer.get(row)
                for (column in 0 until planeWidth) row[column * step] = yuv[offset + column]
                buffer.position(start + line * plane.rowStride)
                buffer.put(row)
            }
            offset += planeWidth
        }
    }
}
