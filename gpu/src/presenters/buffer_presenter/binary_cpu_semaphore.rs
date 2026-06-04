use std::sync::{Condvar, Mutex};

#[derive(Debug, Default)]
pub struct BinarySemaphore {
    state: Mutex<bool>,
    cv: Condvar,
}

impl Drop for BinarySemaphore {
    fn drop(&mut self) {}
}

impl BinarySemaphore {
    pub fn new(initially_signaled: bool) -> Self {
        Self {
            state: Mutex::new(initially_signaled),
            cv: Condvar::new(),
        }
    }

    pub fn signal(&self) {
        let mut signaled = self.state.lock().expect("Mutex to lock!");
        if !*signaled {
            *signaled = true;
            self.cv.notify_one();
        }
    }

    pub fn wait(&self) {
        let mut signaled = self.state.lock().expect("Mutex to lock!");
        while !*signaled {
            signaled = self
                .cv
                .wait(signaled)
                .expect("Condvar to wait!");
        }
        *signaled = false;
    }

    pub fn _try_wait(&self) -> bool {
        let mut signaled = self.state.lock().expect("Mutex to lock!");
        if *signaled {
            *signaled = false;
            true
        } else {
            false
        }
    }
}
