use std::sync::{Condvar, Mutex, PoisonError};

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
        let mut signaled = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if !*signaled {
            *signaled = true;
            self.cv.notify_one();
        }
    }

    pub fn wait(&self) {
        let mut signaled = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        while !*signaled {
            signaled = self
                .cv
                .wait(signaled)
                .unwrap_or_else(PoisonError::into_inner);
        }
        *signaled = false;
    }

    pub fn _try_wait(&self) -> bool {
        let mut signaled = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if *signaled {
            *signaled = false;
            true
        } else {
            false
        }
    }
}
