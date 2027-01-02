package com.motionstudio.ui.editor

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import com.motionstudio.core.EditorSession
import com.motionstudio.core.EditorState

/** Keeps the open sessions and the editor position across configuration changes. */
class EditorViewModel : ViewModel() {
    private var demoSession: EditorSession? = null

    /** The user's project; kept in memory only for now. */
    var project by mutableStateOf<EditorSession?>(null)
        private set

    var session by mutableStateOf<EditorSession?>(null)
        private set
    var state by mutableStateOf<EditorState?>(null)
        private set

    /** Bumped after every edit so the preview redraws. */
    var revision by mutableIntStateOf(0)
        private set

    var selected by mutableStateOf<ULong?>(null)
    var timeMs by mutableLongStateOf(0L)
    var playing by mutableStateOf(false)
    var message by mutableStateOf<String?>(null)

    fun openDemo() {
        open(demoSession ?: EditorSession.demo().also { demoSession = it })
        playing = true
    }

    /** Returns whether the project was created and opened. */
    fun create(make: () -> EditorSession): Boolean =
        runCatching(make).fold(
            onSuccess = {
                project?.close()
                project = it
                open(it)
                true
            },
            onFailure = {
                message = it.message
                false
            },
        )

    fun resume() {
        project?.let(::open)
    }

    private fun open(next: EditorSession) {
        session = next
        state = next.state()
        selected = null
        timeMs = 0L
        playing = false
        message = null
        revision++
    }

    /** Runs an edit; [action] returns the layer to select, or `null` to keep the selection. */
    fun edit(action: (EditorSession) -> ULong?) {
        val current = session ?: return
        runCatching { action(current) }.fold(
            onSuccess = { id -> if (id != null) selected = id },
            onFailure = { message = it.message },
        )
        val next = current.state()
        state = next
        if (next.layers.none { it.id == selected }) selected = null
        revision++
    }

    override fun onCleared() {
        demoSession?.close()
        project?.close()
    }
}
