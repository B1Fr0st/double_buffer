use std::sync::atomic::{AtomicUsize, Ordering};

pub struct DoubleBuffer<T> {
    buffers: [Vec<T>; 2],
    active_buffer: AtomicUsize, // 0 or 1
    current_size: AtomicUsize,
    maximum_size: usize
}

impl<T: Clone + Default> DoubleBuffer<T> {
    pub fn new(capacity: usize) -> Self {
        Self {
            buffers: [
                vec![T::default(); capacity],
                vec![T::default(); capacity],
            ],
            active_buffer: AtomicUsize::new(0),
            current_size: capacity.into(),
            maximum_size: capacity
        }
    }
    
    /// Get a reference to the current active buffer for reading
    /// Multiple readers can call this concurrently
    pub fn read(&self) -> &[T] {
        let active_idx = self.active_buffer.load(Ordering::Acquire);
        let size = self.current_size.load(Ordering::Acquire);
        &self.buffers[active_idx][..size]
    }
    
    /// Write batch and potentially change the size
    pub fn write_batch_resize<F>(&mut self, new_size: usize, update_fn: F) 
    where 
        F: FnOnce(&mut [T])
    {
        if new_size > self.maximum_size {
            panic!("Requested size {} exceeds max capacity {}", new_size, self.maximum_size);
        }
        
        let active_idx = self.active_buffer.load(Ordering::Acquire);
        let inactive_idx = 1 - active_idx;
        
        // Update the inactive buffer with new size
        update_fn(&mut self.buffers[inactive_idx][..new_size]);
        
        // Atomically update size and swap buffers
        self.current_size.store(new_size, Ordering::Release);
        self.active_buffer.store(inactive_idx, Ordering::Release);
    }
}