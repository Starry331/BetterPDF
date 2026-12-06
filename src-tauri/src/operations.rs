//! Cancellation belongs to a request and document, never to a UI component's lifetime alone.
use crate::engine::{cancelled, fresh_cancel, Cancel};
use parking_lot::Mutex;
use std::{collections::{HashMap, HashSet, VecDeque}, sync::{Arc, atomic::Ordering}, time::{Duration, Instant}};

#[derive(Default, Clone)]
pub struct Operations(Arc<Mutex<Inner>>);
#[derive(Default)]
struct Inner {
    documents: HashSet<String>,
    running: HashMap<String, (String, Cancel)>,
    cancelled: VecDeque<(String, Instant)>,
}
pub struct Operation { registry: Operations, pub id: String, pub cancel: Cancel }
impl Operations {
    pub fn open(&self, document: &str) { self.0.lock().documents.insert(document.into()); }
    pub fn begin(&self, document: &str, id: Option<String>) -> Result<Operation, String> {
        let id = id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        uuid::Uuid::parse_str(&id).map_err(|_| "Invalid request ID")?;
        let mut inner = self.0.lock();
        if !inner.documents.contains(document) { return Err("Document is closed".into()); }
        if inner.running.contains_key(&id) || inner.running.len() >= 128 { return Err("Request queue is full or request ID is already active".into()); }
        while inner.cancelled.front().is_some_and(|(_, at)| at.elapsed() > Duration::from_secs(60)) { inner.cancelled.pop_front(); }
        if inner.cancelled.iter().any(|(key, _)| key == &id) { return Err("CANCELLED".into()); }
        let cancel = fresh_cancel();
        inner.running.insert(id.clone(), (document.into(), cancel.clone()));
        Ok(Operation { registry: self.clone(), id, cancel })
    }
    pub fn cancel(&self, id: &str) {
        let mut inner = self.0.lock();
        if let Some((_, cancel)) = inner.running.get(id) { cancel.store(true, Ordering::Release); }
        // Cancellation can reach IPC before its queued request. Keep a bounded tombstone.
        if inner.cancelled.len() == 256 { inner.cancelled.pop_front(); }
        inner.cancelled.push_back((id.into(), Instant::now()));
    }
    pub fn close(&self, document: &str) {
        let mut inner = self.0.lock(); inner.documents.remove(document);
        for (owner, cancel) in inner.running.values() { if owner == document { cancel.store(true, Ordering::Release); } }
    }
    pub fn shutdown(&self) {
        let mut inner = self.0.lock(); inner.documents.clear();
        for (_, cancel) in inner.running.values() { cancel.store(true, Ordering::Release); }
    }
}
impl Operation { pub fn check(&self) -> Result<(), String> { cancelled(&self.cancel) } }
impl Drop for Operation { fn drop(&mut self) { self.registry.0.lock().running.remove(&self.id); } }

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn close_cancels_inflight_and_rejects_late_requests() {
        let registry = Operations::default(); registry.open("a"); registry.open("b");
        let a = registry.begin("a", None).unwrap(); let b = registry.begin("b", None).unwrap();
        registry.close("a"); assert!(a.check().is_err()); assert!(b.check().is_ok());
        assert!(registry.begin("a", None).is_err()); drop(a);
        assert_eq!(registry.0.lock().running.len(), 1);
    }
    #[test] fn early_cancel_is_not_lost_and_ids_cannot_replace_live_work() {
        let registry = Operations::default(); registry.open("a");
        let id = uuid::Uuid::new_v4().to_string(); registry.cancel(&id);
        assert!(registry.begin("a", Some(id)).is_err());
        let request = registry.begin("a", None).unwrap();
        assert!(registry.begin("a", Some(request.id.clone())).is_err());
        registry.shutdown(); assert!(request.check().is_err());
    }
}
