package com.motionstudio.ui.editor

import android.app.Application
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.DocumentsContract
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import com.motionstudio.R
import com.motionstudio.core.Curve
import com.motionstudio.core.EditorSession
import com.motionstudio.core.EditorState
import com.motionstudio.core.Exporter
import com.motionstudio.data.ProjectStore
import com.motionstudio.export.ExportCancelled
import com.motionstudio.export.ExportFormat
import com.motionstudio.export.export
import java.io.File
import java.io.IOException
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread

private const val MAX_IMPORT_BYTES = 10 * 1024 * 1024

data class SavedProject(val id: String, val state: EditorState)

/** Keeps the open session and the editor position across configuration changes. */
class EditorViewModel(application: Application) : AndroidViewModel(application) {
    private val store = ProjectStore(File(application.filesDir, "projects"))

    // One thread, so that file operations happen in the order they were asked for.
    private val io = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    var projects by mutableStateOf<List<SavedProject>>(emptyList())
        private set

    var session by mutableStateOf<EditorSession?>(null)
        private set
    var state by mutableStateOf<EditorState?>(null)
        private set

    /** `null` for the demo scene, which is never saved. */
    var projectId by mutableStateOf<String?>(null)
        private set

    /** Bumped after every edit so the preview redraws. */
    var revision by mutableIntStateOf(0)
        private set

    var selected by mutableStateOf<ULong?>(null)
    var timeMs by mutableLongStateOf(0L)
    var playing by mutableStateOf(false)
    var message by mutableStateOf<String?>(null)

    /** The easing copied in the graph editor. */
    var copiedCurve by mutableStateOf<Curve?>(null)

    /** Whether the inspector replaces the timeline. */
    var inspecting by mutableStateOf(false)
    private var gesturing: ULong? = null

    /** Timeline zoom. */
    var dpPerSecond by mutableFloatStateOf(80f)

    /** Runs [work] on the file thread and hands the result to the main thread. */
    private fun <T> background(work: () -> T, done: (T) -> Unit) {
        io.execute {
            val result = runCatching(work)
            main.post { result.fold(done) { message = it.message } }
        }
    }

    fun refresh() = background(
        work = {
            store.ids().mapNotNull { id ->
                // A damaged file is left on disk but not listed.
                runCatching {
                    SavedProject(id, EditorSession.load(store.read(id)).use { it.state() })
                }.getOrNull()
            }
        },
        done = { projects = it },
    )

    fun openDemo() {
        open(EditorSession.demo(), null)
        playing = true
    }

    /** Returns whether the project was created and opened. */
    fun create(make: () -> EditorSession): Boolean =
        runCatching(make).fold(
            onSuccess = {
                open(it, newId())
                save()
                true
            },
            onFailure = {
                message = it.message
                false
            },
        )

    fun openSaved(id: String, opened: () -> Unit) = background(
        work = { EditorSession.load(store.read(id)) },
        done = {
            open(it, id)
            opened()
        },
    )

    fun importFile(uri: Uri, opened: () -> Unit) = background(
        work = {
            val resolver = getApplication<Application>().contentResolver
            val bytes = checkNotNull(resolver.openInputStream(uri)).use { input ->
                val buffer = ByteArray(MAX_IMPORT_BYTES + 1)
                var length = 0
                while (length < buffer.size) {
                    val read = input.read(buffer, length, buffer.size - length)
                    if (read < 0) break
                    length += read
                }
                if (length > MAX_IMPORT_BYTES) throw IOException("project file is too large")
                buffer.copyOf(length)
            }
            EditorSession.load(bytes.decodeToString())
        },
        done = {
            open(it, newId())
            save()
            opened()
        },
    )

    fun delete(id: String) {
        background(work = { store.delete(id) }, done = { })
        refresh()
    }

    private fun newId() = System.currentTimeMillis().toString()

    private fun open(next: EditorSession, id: String?) {
        session?.close()
        session = next
        projectId = id
        state = next.state()
        selected = null
        inspecting = false
        gesturing = null
        timeMs = 0L
        playing = false
        message = null
        revision++
    }

    private fun save() {
        val id = projectId ?: return
        val current = session ?: return
        runCatching { current.toJson() }.fold(
            onSuccess = { json -> background(work = { store.write(id, json) }, done = { }) },
            onFailure = { message = it.message },
        )
    }

    /**
     * One step of a continuous edit such as a drag. The preview follows it, and
     * [endGesture] makes the whole run a single undo step.
     */
    fun live(id: ULong, action: (EditorSession) -> Unit) {
        val current = session ?: return
        runCatching {
            if (gesturing != id) {
                current.beginGesture(id)
                gesturing = id
            }
            action(current)
        }.onFailure { message = it.message }
        playing = false
        revision++
    }

    fun endGesture() {
        if (gesturing == null) return
        edit { it.endGesture(); null }
    }

    /** Runs an edit; [action] returns the layer to select, or `null` to keep the selection. */
    fun edit(action: (EditorSession) -> ULong?) {
        val current = session ?: return
        // Any other edit closes a running gesture in the engine.
        gesturing = null
        runCatching { action(current) }.fold(
            onSuccess = { id -> if (id != null) selected = id },
            onFailure = { message = it.message },
        )
        val next = current.state()
        state = next
        if (next.layers.none { it.id == selected }) selected = null
        revision++
        save()
    }

    /** 0..1 while an export runs, otherwise `null`. */
    var exportProgress by mutableStateOf<Float?>(null)
        private set
    private val exportCancelled = AtomicBoolean(false)

    fun cancelExport() = exportCancelled.set(true)

    /** Renders the project as it is now into the document at [uri]. */
    fun startExport(uri: Uri, format: ExportFormat, shortSide: Int) {
        val current = session ?: return
        if (exportProgress != null) return
        val app = getApplication<Application>()
        exportCancelled.set(false)
        exportProgress = 0f
        playing = false
        thread(name = "export") {
            // Encoders need a seekable file, which a document may not be.
            val temporary = File(app.cacheDir, "export.tmp")
            val began = SystemClock.elapsedRealtime()
            var direct = false
            val result = runCatching {
                Exporter(current, shortSide.toUInt(), format.fpsLimit.toUInt()).use { exporter ->
                    direct = export(exporter, format, temporary) { progress ->
                        if (exportCancelled.get()) throw ExportCancelled()
                        main.post { if (exportProgress != null) exportProgress = progress }
                    }
                }
                val output = checkNotNull(app.contentResolver.openOutputStream(uri, "wt"))
                output.use { out -> temporary.inputStream().use { it.copyTo(out) } }
            }
            temporary.delete()
            // Do not leave an empty or partial file behind.
            if (result.isFailure) {
                runCatching { DocumentsContract.deleteDocument(app.contentResolver, uri) }
            }
            main.post {
                exportProgress = null
                message = result.fold(
                    // The time and method help to judge the speed on a device.
                    onSuccess = {
                        val seconds = (SystemClock.elapsedRealtime() - began) / 1000f
                        val finished = if (direct) {
                            R.string.export_finished_direct
                        } else {
                            R.string.export_finished
                        }
                        app.getString(finished, seconds)
                    },
                    onFailure = {
                        if (it is ExportCancelled) {
                            app.getString(R.string.export_cancelled)
                        } else {
                            app.getString(R.string.export_failed, it.message ?: it.javaClass.simpleName)
                        }
                    },
                )
            }
        }
    }

    override fun onCleared() {
        cancelExport()
        session?.close()
        // Writes already queued still finish.
        io.shutdown()
    }
}
