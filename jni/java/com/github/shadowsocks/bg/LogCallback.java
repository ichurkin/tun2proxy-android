package com.github.shadowsocks.bg;

/**
 * Receives log records emitted by the native tun2proxy library.
 *
 * <p>Invoked from native worker threads, so implementations must be thread-safe and must not
 * block. Exceptions thrown from {@link #onLog} are swallowed by the native side.
 * Records are additionally written to logcat under the tag {@code tun2proxy}.
 */
public interface LogCallback {
    int LEVEL_ERROR = 1;
    int LEVEL_WARN = 2;
    int LEVEL_INFO = 3;
    int LEVEL_DEBUG = 4;
    int LEVEL_TRACE = 5;

    /**
     * @param level   one of the {@code LEVEL_*} constants
     * @param message the formatted log message
     */
    void onLog(int level, String message);
}
