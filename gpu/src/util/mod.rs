pub(crate) mod logging;

#[cfg(feature = "deadlock-detection")]
pub(crate) fn spawn_deadlock_watchdog() {
    use std::{sync::Once, thread, time::Duration};
    use logging::gfx_error;

    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let spawned = thread::Builder::new()
            .name("deadlock-watchdog".into())
            .spawn(|| loop {
                thread::sleep(Duration::from_secs(1));
                for (i, threads) in parking_lot::deadlock::check_deadlock().iter().enumerate() {
                    gfx_error!("Deadlock #{i}: {} threads", threads.len());
                    for t in threads {
                        gfx_error!("Thread {:?}:\n{:?}", t.thread_id(), t.backtrace());
                    }
                }
            });
        if let Err(e) = spawned {
            gfx_error!("Failed to spawn deadlock watchdog: {e}");
        }
    });
}

