package dev.agentddp

/**
 * Whether the app runs under an instrumented test that did not ask for the history. History reads Compose semantics
 * on the main thread after each draw; a test reading them from its own thread at the same time crashes the app
 * (`Detected multithreaded access to SnapshotStateObserver`), so under a test the history stays off unless the run
 * passes `-e agentddp.history on` (`ddp test --env agentddp.history=on`).
 *
 * androidx.test's runner registers itself in InstrumentationRegistry; the library does not depend on androidx.test,
 * so the registry is looked up by name. Not there, or not registered: not a test, the history runs as before.
 */
internal object InstrumentedRun {
    const val HISTORY_ARGUMENT = "agentddp.history"

    // Read at the first screen, not at the provider's start: the runner registers itself after the app's providers.
    val historyOff: Boolean by lazy {
        val arguments = runCatching {
            val registry = Class.forName("androidx.test.platform.app.InstrumentationRegistry")
            registry.getMethod("getInstrumentation").invoke(null)
            registry.getMethod("getArguments").invoke(null) as android.os.Bundle
        }.getOrNull()
        arguments != null && arguments.getString(HISTORY_ARGUMENT) != "on"
    }
}
