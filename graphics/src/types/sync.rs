use crate::types::*;
use crate::vulkan::semaphore::{BinarySemaphore, TimelineSemaphore};

pub enum WaitSemaphore<'a> {
    Binary(&'a BinarySemaphore, PipelineStages),
    Timeline(&'a TimelineSemaphore, u64, PipelineStages),
}

pub enum SignalSemaphore<'a> {
    Binary(&'a BinarySemaphore, PipelineStages),
    Timeline(&'a TimelineSemaphore, u64, PipelineStages),
}

