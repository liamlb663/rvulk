use smallvec::SmallVec;

use crate::ResourceManager;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameSlot(pub usize);

impl std::fmt::Display for FrameSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

pub struct PerFrame<T> {
    items: SmallVec<[T; 3]>,
}

impl<T> PerFrame<T> {
    pub fn new(rm: &ResourceManager, make_slot: impl FnMut(FrameSlot) -> T) -> Self {
        Self { items: (0..rm.frames_in_flight() as usize).map(FrameSlot).map(make_slot).collect() }
    }

    pub fn try_new<E>(
        rm:            &ResourceManager,
        mut make_slot: impl FnMut(FrameSlot) -> Result<T, E>,
        mut cleanup:   impl FnMut(T),
    ) -> Result<Self, E> {
        let mut items = SmallVec::new();

        for i in 0..rm.frames_in_flight() as usize {
            match make_slot(FrameSlot(i)) {
                Ok(item) => items.push(item),
                Err(e) => {
                    items.into_iter().for_each(&mut cleanup);
                    return Err(e);
                }
            }
        }

        Ok(Self { items })
    }

    #[inline] #[must_use]
    pub fn get(&self, frame_index: usize) -> &T {
        &self.items[frame_index % self.items.len()]
    }

    #[inline] #[must_use]
    pub fn get_mut(&mut self, frame_index: usize) -> &mut T {
        let len = self.items.len();
        &mut self.items[frame_index % len]
    }

    #[inline] #[must_use]
    pub fn len(&self) -> usize { self.items.len() }

    #[inline] #[must_use]
    pub fn is_empty(&self) -> bool {
        debug_assert!(!self.items.is_empty());  // ResourceManager should always have atleast 1
                                                // frame in flight
        self.items.is_empty()
    }

    pub fn release(&mut self, cleanup: impl FnMut(T)) {
        self.items.drain(..).for_each(cleanup);
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> { self.items.iter() }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> { self.items.iter_mut() }
}

impl<T> IntoIterator for PerFrame<T> {
    type Item = T;
    type IntoIter = smallvec::IntoIter<[T; 3]>;

    fn into_iter(self) -> Self::IntoIter { self.items.into_iter() }
}

