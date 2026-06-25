use std::alloc::{self, Layout};
use std::cell::UnsafeCell;
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use crate::thread_pinning::pin_thread;
use crossbeam::utils::CachePadded;

type Sequence = CachePadded<AtomicUsize>;

#[repr(C)]
pub struct RingBuffer<T> {
    pub buffer: *mut UnsafeCell<T>, // Public for Producer/Consumer
    capacity: usize,
    mask: usize,
    layout: Layout,
}

unsafe impl<T: Send> Send for RingBuffer<T> {}
unsafe impl<T: Send> Sync for RingBuffer<T> {}

impl<T> RingBuffer<T> {
    pub fn new(capacity: usize, builder: impl Fn() -> T) -> Self {
        assert!(
            capacity > 0 && capacity.is_power_of_two(),
            "Capacity must be a power of 2"
        );

        let layout = Layout::array::<UnsafeCell<T>>(capacity)
            .unwrap()
            .align_to(128)
            .unwrap();

        let ptr = unsafe { alloc::alloc(layout) } as *mut UnsafeCell<T>;
        if ptr.is_null() {
            alloc::handle_alloc_error(layout);
        }

        for i in 0..capacity {
            unsafe {
                ptr.add(i).write(UnsafeCell::new(builder()));
            }
        }

        Self {
            buffer: ptr,
            capacity,
            mask: capacity - 1,
            layout,
        }
    }
}

impl<T> Drop for RingBuffer<T> {
    fn drop(&mut self) {
        for i in 0..self.capacity {
            unsafe {
                ptr::drop_in_place(self.buffer.add(i));
            }
        }
        unsafe {
            alloc::dealloc(self.buffer as *mut u8, self.layout);
        }
    }
}

pub struct Producer<T> {
    // Local copy of constants for indirection removal
    buffer: *mut UnsafeCell<T>,
    mask: usize,
    capacity: usize,

    // Authorization: Write to head, Read tail
    head: Arc<Sequence>,
    tail: Arc<Sequence>,

    // Local sequence caching
    head_cache: usize, // Local copy of head
    tail_cache: usize, // Cached value of tail (consumer position)

    // Keep RingBuffer alive
    _ring: Arc<RingBuffer<T>>,
}

// Producer is Send if T is Send.
unsafe impl<T: Send> Send for Producer<T> {}

impl<T> Producer<T> {
    pub fn new(ring: Arc<RingBuffer<T>>, head: Arc<Sequence>, tail: Arc<Sequence>) -> Self {
        let buffer = ring.buffer;
        let mask = ring.mask;
        let capacity = ring.capacity;

        Self {
            buffer,
            mask,
            capacity,
            head,
            tail,
            head_cache: 0,
            tail_cache: 0,
            _ring: ring,
        }
    }

    #[inline(always)]
    pub fn publish<F>(&mut self, update: F)
    where
        F: FnOnce(&mut T),
    {
        // Use local head cache instead of loading from atomic
        let head = self.head_cache;
        let wrap_point = head.wrapping_sub(self.capacity);

        // If the cached tail indicates we are full...
        if self.tail_cache.wrapping_sub(wrap_point) == 0 {
            // wrapping_sub makes comparison simpler? No, strict comparison
            // Check if we actually have space by reloading tail
            let tail_load = self.tail.load(Ordering::Acquire);
            self.tail_cache = tail_load;

            if self.tail_cache.wrapping_sub(wrap_point) == 0 {
                // Still full, busy spin
                loop {
                    let tail = self.tail.load(Ordering::Acquire);
                    if tail.wrapping_sub(wrap_point) != 0 {
                        self.tail_cache = tail;
                        break;
                    }
                    std::hint::spin_loop();
                }
            }
        }

        let index = head & self.mask;
        let slot_ptr = unsafe { (*self.buffer.add(index)).get() };

        unsafe {
            update(&mut *slot_ptr);
        }

        // Commit
        let next_head = head.wrapping_add(1);
        self.head.store(next_head, Ordering::Release);
        self.head_cache = next_head;
    }
}

pub struct Consumer<T> {
    // Local copy of constants
    buffer: *mut UnsafeCell<T>,
    mask: usize,

    // Authorization: Write to tail, Read head
    tail: Arc<Sequence>,
    head: Arc<Sequence>,

    // Local sequence caching
    tail_cache: usize, // Local copy of tail
    head_cache: usize, // Cached value of head (producer position)

    // Keep RingBuffer alive
    _ring: Arc<RingBuffer<T>>,
}

unsafe impl<T: Send> Send for Consumer<T> {}

impl<T> Consumer<T> {
    pub fn new(ring: Arc<RingBuffer<T>>, head: Arc<Sequence>, tail: Arc<Sequence>) -> Self {
        let buffer = ring.buffer;
        let mask = ring.mask;

        Self {
            buffer,
            mask,
            tail,
            head,
            tail_cache: 0,
            head_cache: 0,
            _ring: ring,
        }
    }

    #[inline(always)]
    pub fn receive<F>(&mut self, mut callback: F)
    where
        F: FnMut(&T),
    {
        let tail = self.tail_cache;
        let mut head = self.head_cache;

        // processing logic: process until head
        // If empty, reload head
        if tail == head {
            let loaded_head = self.head.load(Ordering::Acquire);
            head = loaded_head;
            self.head_cache = loaded_head;

            if tail == head {
                // Still empty, spin
                loop {
                    let h = self.head.load(Ordering::Acquire);
                    if h != tail {
                        self.head_cache = h;
                        head = h;
                        break;
                    }
                    std::hint::spin_loop();
                }
            }
        }

        // Batch processing: Consume ALL available events from tail to head
        // Note: In a true batch consumer, we might limit the batch size.
        // Here we just consume everything available.

        while self.tail_cache != head {
            let current_tail = self.tail_cache;
            let index = current_tail & self.mask;
            let slot_ptr = unsafe { (*self.buffer.add(index)).get() };

            unsafe {
                callback(&*slot_ptr);
            }

            self.tail_cache = current_tail.wrapping_add(1);
        }

        // Commit the batch
        self.tail.store(self.tail_cache, Ordering::Release);
    }
}

#[repr(C)]
struct BenchmarkEvent {
    sent_at: CachePadded<Instant>,
}

impl Default for BenchmarkEvent {
    fn default() -> Self {
        Self {
            sent_at: CachePadded::new(Instant::now()),
        }
    }
}

pub fn run_benchmark() {
    println!("--- Running Prototype SPSC Disruptor Benchmark (Optimized: Batching+Caching) ---");

    let ring = Arc::new(RingBuffer::new(1024, BenchmarkEvent::default));
    let head = Arc::new(CachePadded::new(AtomicUsize::new(0)));
    let tail = Arc::new(CachePadded::new(AtomicUsize::new(0)));

    let mut producer = Producer::new(ring.clone(), head.clone(), tail.clone());
    let mut consumer = Consumer::new(ring, head, tail);

    // Spawn Producer on Core 0
    thread::spawn(move || {
        pin_thread(0);
        loop {
            producer.publish(|e| {
                e.sent_at = CachePadded::new(Instant::now());
            });
        }
    });

    pin_thread(1);
    let mut counter: u64 = 0;

    loop {
        consumer.receive(|e| {
            counter += 1;
            if counter % 100 == 0 {
                let duration = e.sent_at.elapsed();
                crate::metrics::LATENCY_HISTOGRAM.observe(duration.as_secs_f64());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_disruptor_correctness() {
        let capacity = 128; // Small capacity to force wrap-around
        let iterations = 100_000;

        // 1. Setup the RingBuffer and Sequences
        let ring = Arc::new(RingBuffer::new(capacity, || 0usize));
        let head = Arc::new(CachePadded::new(AtomicUsize::new(0)));
        let tail = Arc::new(CachePadded::new(AtomicUsize::new(0)));

        let mut producer = Producer::new(ring.clone(), head.clone(), tail.clone());
        let mut consumer = Consumer::new(ring, head, tail);

        // 2. Spawn Producer
        let producer_handle = thread::spawn(move || {
            for i in 0..iterations {
                producer.publish(|slot| {
                    *slot = i;
                });
            }
        });

        // 3. Run Consumer in main thread
        let mut expected = 0;
        while expected < iterations {
            consumer.receive(|data| {
                assert_eq!(*data, expected, "Data mismatch at index {}", expected);
                expected += 1;
            });
            // Yield to let the producer run if we are blocked (optional for correctness but good for tests)
            std::thread::yield_now();
        }

        producer_handle.join().expect("Producer thread panicked");
        assert_eq!(expected, iterations, "Did not receive all messages");
    }
}
