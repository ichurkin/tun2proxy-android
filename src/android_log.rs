//! Bridges tun2proxy's `log` records to logcat and to a Java
//! `com.github.shadowsocks.bg.LogCallback` registered via `Tun2proxy.setLogCallback`.
#![cfg(target_os = "android")]

use jni::{
    Env, JValue, JavaVM, jni_sig, jni_str,
    objects::{Global, JObject},
    sys::jint,
};
use std::{
    cell::Cell,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, Once},
};

/// A registered Java `com.github.shadowsocks.bg.LogCallback` together with the VM needed to call it
/// from any native thread.
struct JavaLogCallback {
    vm: JavaVM,
    listener: Global<JObject<'static>>,
}

static LOG_CALLBACK: Mutex<Option<Arc<JavaLogCallback>>> = Mutex::new(None);

thread_local! {
    /// Guards against re-entrancy if the Java callback itself triggers logging.
    static IN_CALLBACK: Cell<bool> = const { Cell::new(false) };
}

/// Forward one log line to the registered Java callback, if any.
fn dispatch_to_java(level: jint, message: &str) {
    // Clone the Arc out so the lock is not held while calling into Java.
    let cb = match LOG_CALLBACK.lock() {
        Ok(guard) => guard.clone(),
        Err(_) => return,
    };
    let Some(cb) = cb else {
        return;
    };
    if IN_CALLBACK.replace(true) {
        return;
    }
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            IN_CALLBACK.set(false);
        }
    }
    let _reset = Reset;

    // Never unwind across the JNI boundary; a misbehaving callback must not kill the tunnel.
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // Errors (including exceptions thrown by the Java callback) are deliberately ignored.
        let _ = cb.vm.attach_current_thread(|env| -> jni::errors::Result<()> {
            let text = env.new_string(message)?;
            env.call_method(
                &cb.listener,
                jni_str!("onLog"),
                jni_sig!((level: jint, message: JString) -> void),
                &[JValue::Int(level), JValue::Object(&text)],
            )?;
            Ok(())
        });
    }));
}

/// Logger that writes tun2proxy's own log records to logcat and to the Java `LogCallback`.
///
/// The effective verbosity is controlled by `log::max_level()`, which `general_run_for_api`
/// sets from `--verbosity`.
struct AndroidJniLogger {
    logcat: android_logger::AndroidLogger,
}

impl log::Log for AndroidJniLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Trace
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        if !record.module_path().unwrap_or("").starts_with(env!("CARGO_CRATE_NAME")) {
            return;
        }
        log::Log::log(&self.logcat, record);
        // `Level` numbering is the documented callback numbering (Error = 1 .. Trace = 5).
        dispatch_to_java(record.level() as jint, &record.args().to_string());
    }

    fn flush(&self) {}
}

/// Install the logger once per process (the `log` facade allows only one).
pub(crate) fn ensure_logger() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        let logcat = android_logger::AndroidLogger::new(
            android_logger::Config::default()
                .with_tag("tun2proxy")
                .with_max_level(log::LevelFilter::Trace),
        );
        if log::set_boxed_logger(Box::new(AndroidJniLogger { logcat })).is_ok() {
            // Until `general_run_for_api` applies `--verbosity`, let everything through.
            log::set_max_level(log::LevelFilter::Trace);
        }
    });
}

/// Registers (or, with a null `callback`, clears) the Java log callback and makes sure the
/// logger is installed.
pub(crate) fn set_callback(env: &mut Env, callback: &JObject) -> jni::errors::Result<()> {
    let new = if callback.is_null() {
        None
    } else {
        Some(Arc::new(JavaLogCallback {
            vm: env.get_java_vm()?,
            listener: env.new_global_ref(callback)?,
        }))
    };
    ensure_logger();
    let old = match LOG_CALLBACK.lock() {
        Ok(mut guard) => std::mem::replace(&mut *guard, new),
        Err(poisoned) => std::mem::replace(&mut *poisoned.into_inner(), new),
    };
    drop(old); // released outside the lock
    Ok(())
}
