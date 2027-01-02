package com.motionstudio.data

import android.util.AtomicFile
import java.io.File
import java.io.IOException
import java.text.DateFormat
import java.util.Date

/** Project files, one JSON document each. Not thread safe: use from one thread. */
class ProjectStore(private val directory: File) {
    private fun file(id: String) = AtomicFile(File(directory, "$id.json"))

    /** Newest first. An id is the creation time in milliseconds. */
    fun ids(): List<String> =
        directory.list()
            .orEmpty()
            // AtomicFile may leave only a backup behind after a crash.
            .map { it.removeSuffix(".bak").removeSuffix(".new") }
            .filter { it.endsWith(".json") }
            .map { it.removeSuffix(".json") }
            .distinct()
            .sortedDescending()

    fun read(id: String): String = file(id).readFully().decodeToString()

    /** Keeps the previous content if writing fails. */
    fun write(id: String, json: String) {
        if (!directory.isDirectory && !directory.mkdirs()) throw IOException("cannot create $directory")
        val target = file(id)
        val stream = target.startWrite()
        try {
            stream.write(json.toByteArray())
            target.finishWrite(stream)
        } catch (error: IOException) {
            target.failWrite(stream)
            throw error
        }
    }

    fun delete(id: String) = file(id).delete()
}

/** Default project name, from its creation time. */
fun projectDate(id: String): String =
    id.toLongOrNull()
        ?.let { DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT).format(Date(it)) }
        ?: id
