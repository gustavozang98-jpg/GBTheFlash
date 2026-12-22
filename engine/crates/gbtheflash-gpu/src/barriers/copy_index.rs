use std::{collections::HashMap, sync::Arc};

#[derive(Default)]
pub(super) struct Index(HashMap<usize, usize>);

impl Index {
    #[inline]
    pub(super) fn intern<T>(&mut self, items: &mut Vec<Arc<T>>, value: Arc<T>) -> usize {
        let n = items.len();
        // Each batch owns its Arcs for the entire lifetime of its indices.
        if n == 0 && !self.0.is_empty() { self.0.clear(); }
        if items.last().is_some_and(|last| Arc::ptr_eq(last, &value)) {
            return n - 1;
        }
        if n < 128 {
            if let Some(i) = items.iter().position(|a| Arc::ptr_eq(a, &value)) { return i; }
        } else {
            if self.0.is_empty() {
                self.0.extend(items.iter().enumerate().map(|(i,a)| (Arc::as_ptr(a) as usize,i)));
            }
            let i = *self.0.entry(Arc::as_ptr(&value) as usize).or_insert(n);
            if i != n { return i; }
        }
        items.push(value);
        n
    }
}
