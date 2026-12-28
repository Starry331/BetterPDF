//! Small, revision-scoped LRU. Charge retained payload plus a separate entry cap.
use std::collections::VecDeque;
pub struct Recent<K, V> {
    items: VecDeque<(K, V, usize)>,
    bytes: usize,
    limit: usize,
    entries: usize,
}
impl<K: Eq, V: Clone> Recent<K, V> {
    pub fn new(limit: usize, entries: usize) -> Self {
        Self {
            items: VecDeque::new(),
            bytes: 0,
            limit,
            entries,
        }
    }
    pub fn get(&mut self, key: &K) -> Option<V> {
        let i = self.items.iter().position(|(k, _, _)| k == key)?;
        let item = self.items.remove(i)?;
        self.items.push_front(item);
        Some(self.items.front()?.1.clone())
    }
    pub fn put(&mut self, key: K, value: V, size: usize) {
        if size > self.limit || self.entries == 0 {
            return;
        }
        if let Some(i) = self.items.iter().position(|(k, _, _)| k == &key) {
            self.bytes -= self.items.remove(i).unwrap().2;
        }
        while self.items.len() >= self.entries || self.bytes > self.limit - size {
            self.bytes -= self.items.pop_back().unwrap().2;
        }
        self.items.push_front((key, value, size));
        self.bytes += size;
    }
    pub fn bytes(&self) -> usize { self.bytes }
    pub fn clear(&mut self) {
        self.items.clear();
        self.bytes = 0;
    }
}
#[test]
fn bounded_by_size_and_count() {
    let mut c = Recent::new(5, 2);
    c.put(1, 1, 2);
    c.put(2, 2, 2);
    assert_eq!(c.get(&1), Some(1));
    c.put(3, 3, 1);
    assert_eq!(c.get(&2), None);
    c.put(3, 33, 4);
    assert_eq!(c.get(&1), None);
    c.put(4, 4, 6);
    assert_eq!(c.get(&3), Some(33));
    c.clear();
    assert_eq!(c.get(&3), None);
}
