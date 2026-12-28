//! Ordered, cancellable PDF search. No MuPDF handle is shared across threads.
use super::{path, Document};
use bpdf_core::{cancelled, search::Query, Cancel};
use std::{
    ffi::{c_char, c_void, CStr},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc,
    },
    thread,
};

unsafe extern "C" {
    fn bpdf_scan_text(
        path: *const c_char,
        password: *const c_char,
        start: i32,
        stride: i32,
        limit: i32,
        stop: *const AtomicBool,
        data: *mut c_void,
        visit: unsafe extern "C" fn(*mut c_void, i32, *const u8, usize) -> i32,
    ) -> i32;
}

type Hit = Option<(u32, String)>;

struct Scan<'a> {
    document: &'a Document,
    file: &'a CStr,
    revision: u64,
    query: &'a Query,
    cancel: &'a Cancel,
    first: AtomicU32,
    start: u32,
    backward: bool,
    pages: u32,
    lanes: u32,
}

struct Cursor<'a> {
    scan: &'a Scan<'a>,
    offset: u32,
    hit: Hit,
}

impl Document {
    pub fn find(
        &self,
        revision: u64,
        page: u32,
        backward: bool,
        query: &str,
        cancel: &Cancel,
    ) -> Result<Hit, String> {
        self.search(revision, page, backward, &Query::new(query, false)?, cancel)
    }

    pub fn search(
        &self,
        revision: u64,
        start: u32,
        backward: bool,
        query: &Query,
        cancel: &Cancel,
    ) -> Result<Hit, String> {
        cancelled(cancel)?;
        let pinned = self.pin(revision, start)?;
        let file = path(&pinned)?;
        let pages = self.info().1;
        let mut scan = Scan {
            document: self,
            file: &file,
            revision,
            query,
            cancel,
            first: AtomicU32::new(pages),
            start,
            backward,
            pages,
            lanes: 1,
        };
        for offset in 0..pages {
            cancelled(cancel)?;
            let index = scan.page(offset);
            let cached = {
                let state = self.state.lock();
                if state.revision != revision {
                    return Err("Document changed".into());
                }
                state.text.get(&index)
            };
            if let Some(text) = cached {
                if let Some(line) = query.first_line(&text) {
                    self.pin(revision, start)?;
                    return Ok(Some((index, line)));
                }
                continue;
            }
            // Avoid multiplying parser memory on large documents.
            if pages - offset >= 64
                && std::fs::metadata(&*pinned).is_ok_and(|m| m.len() <= 32 << 20)
            {
                scan.lanes = thread::available_parallelism().map_or(1, |n| n.get().min(4) as u32);
            }
            let hit = scan.run(offset)?;
            cancelled(cancel)?;
            self.pin(revision, start)?;
            return Ok(hit);
        }
        self.pin(revision, start)?;
        Ok(None)
    }
}
impl Scan<'_> {
    fn page(&self, offset: u32) -> u32 {
        if self.backward {
            (self.start + self.pages - offset) % self.pages
        } else {
            (self.start + offset) % self.pages
        }
    }

    fn run(&self, offset: u32) -> Result<Hit, String> {
        if self.lanes == 1 {
            return self.lane(offset);
        }
        thread::scope(|scope| {
            let mut jobs = Vec::new();
            for extra in 1..self.lanes {
                jobs.push(
                    thread::Builder::new()
                        .spawn_scoped(scope, move || self.lane(offset + extra))
                        .map_err(|_| "Insufficient search resources")?,
                );
            }
            let mut results = vec![self.lane(offset)];
            for job in jobs {
                results.push(job.join().map_err(|_| "Search interrupted")?);
            }
            let first = self.first.load(Ordering::Relaxed);
            let mut answer = None;
            for result in results {
                if let Some((index, line)) = result? {
                    if self.page(first) == index {
                        answer = Some((index, line));
                    }
                }
            }
            Ok(answer)
        })
    }

    fn lane(&self, offset: u32) -> Result<Hit, String> {
        if offset >= self.first.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let mut cursor = Cursor {
            scan: self,
            offset,
            hit: None,
        };
        let stride = if self.backward {
            -(self.lanes as i32)
        } else {
            self.lanes as i32
        };
        // SAFETY: the caller pins this revision through all scoped joins. C
        // invokes visit synchronously, retaining neither pointer after return.
        let status = unsafe {
            bpdf_scan_text(
                self.file.as_ptr(),
                self.document.password.as_ptr(),
                self.page(offset) as i32,
                stride,
                (self.pages - offset).div_ceil(self.lanes) as i32,
                Arc::as_ptr(self.cancel),
                (&mut cursor as *mut Cursor<'_>).cast(),
                visit,
            )
        };
        cancelled(self.cancel)?;
        if status != 0 {
            return Err("Cannot read PDF text".into());
        }
        Ok(cursor.hit)
    }
}

unsafe extern "C" fn visit(data: *mut c_void, page: i32, bytes: *const u8, len: usize) -> i32 {
    if data.is_null() || page < 0 || len > 4 << 20 || (len != 0 && bytes.is_null()) {
        return -1;
    }
    // SAFETY: each scan owns a separate cursor. MuPDF lends the text buffer
    // for this call only. The bounded cache stores an owned copy.
    let cursor = unsafe { &mut *data.cast::<Cursor<'_>>() };
    let scan = cursor.scan;
    if cursor.offset >= scan.first.load(Ordering::Relaxed) {
        return 1;
    }
    let bytes = if len == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(bytes, len) }
    };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return -1;
    };
    let index = page as u32;
    if let Some(line) = scan.query.first_line(text) {
        scan.first.fetch_min(cursor.offset, Ordering::Relaxed);
        cursor.hit = Some((index, line));
    }
    let owned = Arc::from(text);
    let mut state = scan.document.state.lock();
    if state.revision != scan.revision {
        return -1;
    }
    state.text.put(index, owned);
    cursor.offset += scan.lanes;
    i32::from(cursor.offset >= scan.first.load(Ordering::Relaxed))
}

/// Sequential scans seldom benefit from promoting a hit. Fixed insertion order
/// keeps both reads and eviction constant-time, including empty scanned pages.
#[derive(Default)]
pub(super) struct PageText {
    pages: std::collections::HashMap<u32, Arc<str>>,
    order: std::collections::VecDeque<u32>,
    bytes: usize,
}

impl PageText {
    pub(super) fn bytes(&self) -> usize { self.bytes }
    pub(super) fn get(&self, page: &u32) -> Option<Arc<str>> {
        self.pages.get(page).cloned()
    }

    pub(super) fn put(&mut self, page: u32, text: Arc<str>) {
        const LIMIT: usize = 4 << 20;
        if text.len() > LIMIT || self.pages.contains_key(&page) {
            return;
        }
        while self.bytes > LIMIT - text.len() || self.order.len() >= 1024 {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            if let Some(removed) = self.pages.remove(&old) {
                self.bytes -= removed.len();
            }
        }
        self.bytes += text.len();
        self.pages.insert(page, text);
        self.order.push_back(page);
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

#[test]
fn page_cache_limits_and_revision() {
    let mut cache = PageText::default();
    for i in 0..1025 {
        cache.put(i, Arc::from(""));
    }
    assert!(cache.get(&0).is_none());
    cache.put(1025, Arc::from("a".repeat(4 << 20)));
    cache.put(1026, Arc::from("b"));
    assert!(cache.get(&1025).is_none());
    assert_eq!(cache.bytes, 1);
    cache.clear();
    assert!(cache.get(&1026).is_none());
}
