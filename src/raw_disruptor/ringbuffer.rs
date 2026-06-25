use super::types::Sequence;
use std::alloc::{alloc, dealloc, Layout};
use std::cell::UnsafeCell;
use std::ptr::NonNull;

unsafe impl<E> Sync for RingBuffer<E> {}

pub struct RingBuffer<E> {
    slots: Box<[UnsafeCell<E>]>,
    index_mask: i64,
}

impl<E> RingBuffer<E> {
    pub fn new<F>(size: usize, mut event_factory: F) -> Self
    where
        F: FnMut() -> E,
    {
        if !size.is_power_of_two() {
            panic!("Size must be power of two")
        };

        let slots: Box<[UnsafeCell<E>]> = (0..size)
            .map(|_i| UnsafeCell::new(event_factory()))
            .collect();

        let index_mask = (size - 1) as i64;
        RingBuffer { slots, index_mask }
    }

    #[inline]
    pub fn size(&self) -> i64 {
        self.slots.len() as i64
    }

    #[inline]
    fn wrap_point(&self, sequence: Sequence) -> Sequence {
        sequence - self.size()
    }

    #[inline]
    pub fn free_slots(&self, producer: Sequence, highest_read_by_consumers: Sequence) -> i64 {
        let wrap_point = self.wrap_point(producer);
        highest_read_by_consumers - wrap_point
    }

    #[inline]
    pub fn get(&self, sequence: Sequence) -> *mut E {
        let index = (sequence & self.index_mask) as usize;
        let slot = unsafe { self.slots.get_unchecked(index) };
        slot.get()
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn free_slots() {
        let init_event = || 0;
        let rb = RingBuffer::new(8, init_event);

        assert_eq!(rb.free_slots(7, 0), 1);
    }
}
