//! Backend limits apply even when callers bypass the WebView's queue.
use crate::engine::{cancelled, Cancel};
use parking_lot::{Condvar, Mutex};
use std::{collections::VecDeque, sync::Arc, time::Duration};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lane { Render, Text }
struct Waiting { id: u64, lane: Lane, thumbnail: bool }
#[derive(Default)]
struct State { next: u64, render: usize, text: usize, waiting: VecDeque<Waiting> }
#[derive(Default, Clone)]
pub struct Scheduler(Arc<(Mutex<State>, Condvar)>);
pub struct Permit { scheduler: Scheduler, lane: Lane }
impl Scheduler {
 pub fn acquire(&self, lane: Lane, thumbnail: bool, cancel: &Cancel) -> Result<Permit, String> {
  let (mutex, changed) = &*self.0;
  let mut state = mutex.lock();
  cancelled(cancel)?;
  if state.waiting.len() >= 128 { return Err("Request queue is full".into()); }
  let id = state.next; state.next = state.next.wrapping_add(1);
  state.waiting.push_back(Waiting { id, lane, thumbnail });
  loop {
   if let Err(error) = cancelled(cancel) {
    state.waiting.retain(|entry| entry.id != id); changed.notify_all(); return Err(error);
   }
   let available = match lane { Lane::Render => state.render < 2, Lane::Text => state.text < 1 };
   let next = state.waiting.iter().filter(|entry| entry.lane == lane)
    .min_by_key(|entry| entry.thumbnail).map(|entry| entry.id);
   if available && next == Some(id) {
    state.waiting.retain(|entry| entry.id != id);
    match lane { Lane::Render => state.render += 1, Lane::Text => state.text += 1 }
    changed.notify_all(); return Ok(Permit { scheduler: self.clone(), lane });
   }
   changed.wait_for(&mut state, Duration::from_millis(25));
  }
 }
}
impl Drop for Permit {
 fn drop(&mut self) {
  let (mutex, changed) = &*self.scheduler.0;
  let mut state = mutex.lock();
  match self.lane { Lane::Render => state.render -= 1, Lane::Text => state.text -= 1 }
  changed.notify_all();
 }
}
#[cfg(test)] mod tests {
 use super::*;
 use crate::engine::fresh_cancel;
 use std::{sync::{mpsc, atomic::Ordering}, thread, time::Instant};
 fn wait_for_queue(s: &Scheduler, count: usize) {
  let deadline = Instant::now() + Duration::from_secs(2);
  while s.0.0.lock().waiting.len() != count { assert!(Instant::now() < deadline); thread::yield_now(); }
 }
 #[test] fn foreground_precedes_thumbnails_and_slots_are_released() {
  let scheduler = Scheduler::default(); let cancel = fresh_cancel();
  let first = scheduler.acquire(Lane::Render, false, &cancel).unwrap();
  let second = scheduler.acquire(Lane::Render, false, &cancel).unwrap();
  let (tx, rx) = mpsc::channel();
  let s = scheduler.clone(); let t = tx.clone();
  let background = thread::spawn(move || { let permit = s.acquire(Lane::Render, true, &fresh_cancel()).unwrap(); t.send(("thumbnail", permit)).unwrap(); });
  wait_for_queue(&scheduler, 1);
  let s = scheduler.clone();
  let foreground = thread::spawn(move || { let permit = s.acquire(Lane::Render, false, &fresh_cancel()).unwrap(); tx.send(("page", permit)).unwrap(); });
  wait_for_queue(&scheduler, 2); drop(first);
  let (kind, permit) = rx.recv_timeout(Duration::from_secs(2)).unwrap(); assert_eq!(kind, "page");
  assert!(rx.try_recv().is_err()); drop(permit);
  let (kind, permit) = rx.recv_timeout(Duration::from_secs(2)).unwrap(); assert_eq!(kind, "thumbnail");
  drop(permit); drop(second); background.join().unwrap(); foreground.join().unwrap();
 }
 #[test] fn cancelled_text_request_never_acquires_a_slot() {
  let scheduler = Scheduler::default(); let cancel = fresh_cancel();
  let active = scheduler.acquire(Lane::Text, false, &cancel).unwrap();
  let s = scheduler.clone(); let c = cancel.clone();
  let pending = thread::spawn(move || s.acquire(Lane::Text, false, &c).is_err());
  wait_for_queue(&scheduler, 1); cancel.store(true, Ordering::Release);
  assert!(pending.join().unwrap()); drop(active);
  assert!(scheduler.acquire(Lane::Text, false, &fresh_cancel()).is_ok());
 }
}
