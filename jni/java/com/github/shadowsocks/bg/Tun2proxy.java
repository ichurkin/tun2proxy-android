package com.github.shadowsocks.bg;

/** JNI entry points of the native {@code tun2proxy} library (reference declaration). */
public final class Tun2proxy {
    static {
        System.loadLibrary("tun2proxy");
    }

    private Tun2proxy() {}

    /**
     * Runs tun2proxy and blocks the calling thread until {@link #stop()} is called or a fatal
     * error occurs. Call it from a dedicated background thread.
     *
     * @param cliArgs e.g. {@code "tun2proxy-bin --tun-fd 43 --close-fd-on-drop false
     *                --proxy socks5://127.0.0.1:1080 --dns over-tcp --verbosity trace"}
     * @param tunMtu  MTU of the TUN device, e.g. 1500
     */
    public static native int run(String cliArgs, char tunMtu);

    /** Requests a running {@link #run} to shut down. */
    public static native int stop();

    /**
     * Registers the callback that receives native log records, or clears it when {@code null}.
     * May be called before or while {@link #run} is active.
     */
    public static native void setLogCallback(LogCallback callback);
}
