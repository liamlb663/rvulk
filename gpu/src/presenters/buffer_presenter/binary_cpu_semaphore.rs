use parking_lot::{Condvar, Mutex};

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
        let mut signaled = self.state.lock();
        if !*signaled {
            *signaled = true;
            self.cv.notify_one();
        }
    }

    pub fn wait(&self) {
        let mut signaled = self.state.lock();
        while !*signaled {
            self.cv.wait(&mut signaled);
        }
        *signaled = false;
    }

    pub fn _try_wait(&self) -> bool {
        let mut signaled = self.state.lock();
        if *signaled {
            *signaled = false;
            true
        } else {
            false
        }
    }
}
