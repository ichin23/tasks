package com.pedro.routine.ui

import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.window.ComposeUIViewController
import com.pedro.routine.state.InMemoryConfigStorage
import com.pedro.routine.state.RoutineStore
import platform.UIKit.UIViewController

fun MainViewController(): UIViewController = ComposeUIViewController {
    val scope = rememberCoroutineScope()
    val store = remember { RoutineStore(InMemoryConfigStorage(), scope) }
    RoutineApp(
        store = store,
        onRequestPdfPick = { _, _ ->
            // iOS UIDocumentPickerViewController hook
        },
    )
}
