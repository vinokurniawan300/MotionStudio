package com.motionstudio.canvas

import android.view.Surface

/** JNI bridge: UniFFI cannot pass a Java object such as [Surface]. */
internal object NativeWindow {
    init {
        System.loadLibrary("motion_ffi")
    }

    /** Returns an owned `ANativeWindow*`, to be handed to the `PreviewRenderer` constructor. */
    @JvmStatic
    external fun acquire(surface: Surface): Long
}
