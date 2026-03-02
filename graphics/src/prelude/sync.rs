use crate::prelude::*;
use crate::core::semaphore::{BinarySemaphore, TimelineSemaphore};

pub enum WaitSemaphore<'a> {
    Binary(&'a BinarySemaphore, PipelineStages),
    Timeline(&'a TimelineSemaphore, u64, PipelineStages),
}

pub enum SignalSemaphore<'a> {
    Binary(&'a BinarySemaphore, PipelineStages),
    Timeline(&'a TimelineSemaphore, u64, PipelineStages),
}

