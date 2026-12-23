//! Descodificação de capas fora da thread GTK.
use gtk4::{gdk_pixbuf::Pixbuf, glib, prelude::*};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

type Key = (PathBuf, i32);

#[derive(Clone)]
struct Pixels {
    bytes: glib::Bytes,
    width: i32,
    height: i32,
    stride: i32,
    alpha: bool,
}

impl Pixels {
    fn pixbuf(&self) -> Pixbuf {
        Pixbuf::from_bytes(
            &self.bytes,
            gtk4::gdk_pixbuf::Colorspace::Rgb,
            self.alpha,
            8,
            self.width,
            self.height,
            self.stride,
        )
    }
}

struct State {
    jobs: mpsc::Sender<Key>,
    priority: mpsc::Sender<Key>,
    results: mpsc::Receiver<(Key, Option<Pixels>)>,
    pending: HashMap<Key, Vec<glib::WeakRef<gtk4::Image>>>,
    assignments: HashMap<usize, Key>,
    cache: HashMap<Key, Option<Pixels>>,
    order: VecDeque<Key>,
    polling: bool,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::new());
}

impl State {
    fn new() -> Self {
        let (jobs, rx) = mpsc::channel::<Key>();
        let (priority, priority_rx) = mpsc::channel::<Key>();
        let (tx, results) = mpsc::channel();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..2 {
            let rx = Arc::clone(&rx);
            let tx = tx.clone();
            std::thread::spawn(move || {
                loop {
                    let job = match rx.lock() {
                        Ok(receiver) => receiver.recv(),
                        Err(_) => return,
                    };
                    let Ok(key) = job else { return };
                    let pixels = decode(&key.0, key.1);
                    if tx.send((key, pixels)).is_err() {
                        return;
                    }
                }
            });
        }
        std::thread::spawn(move || {
            while let Ok(key) = priority_rx.recv() {
                let pixels = decode(&key.0, key.1);
                if tx.send((key, pixels)).is_err() {
                    return;
                }
            }
        });
        Self {
            jobs,
            priority,
            results,
            pending: HashMap::new(),
            assignments: HashMap::new(),
            cache: HashMap::new(),
            order: VecDeque::new(),
            polling: false,
        }
    }
}

fn decode(path: &Path, size: i32) -> Option<Pixels> {
    let bytes = fedplay_core::cached_cover(path).ok().flatten()?;
    let loader = gtk4::gdk_pixbuf::PixbufLoader::new();
    loader.write(&bytes).ok()?;
    loader.close().ok()?;
    let pixbuf =
        loader
            .pixbuf()?
            .scale_simple(size, size, gtk4::gdk_pixbuf::InterpType::Bilinear)?;
    Some(Pixels {
        bytes: pixbuf.read_pixel_bytes(),
        width: pixbuf.width(),
        height: pixbuf.height(),
        stride: pixbuf.rowstride(),
        alpha: pixbuf.has_alpha(),
    })
}

pub fn request(image: &gtk4::Image, path: &Path, size: i32, priority: bool) {
    let key = (path.to_path_buf(), size);
    let start_polling = STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        let id = image.as_ptr() as usize;
        state.assignments.remove(&id);
        if let Some(pixels) = state.cache.get(&key) {
            if let Some(pixels) = pixels {
                image.set_from_pixbuf(Some(&pixels.pixbuf()));
            }
            return false;
        }
        state.assignments.insert(id, key.clone());
        let weak = image.downgrade();
        if let Some(waiters) = state.pending.get_mut(&key) {
            waiters.push(weak);
        } else {
            state.pending.insert(key.clone(), vec![weak]);
            let sender = if priority {
                &state.priority
            } else {
                &state.jobs
            };
            let _ = sender.send(key);
        }
        if state.polling {
            false
        } else {
            state.polling = true;
            true
        }
    });
    if start_polling {
        glib::timeout_add_local(Duration::from_millis(25), || {
            STATE.with(|cell| {
                let mut state = cell.borrow_mut();
                // Limita o trabalho GTK por ciclo do main loop.
                for _ in 0..8 {
                    let Ok((key, pixels)) = state.results.try_recv() else {
                        break;
                    };
                    if let Some(waiters) = state.pending.remove(&key) {
                        for weak in waiters {
                            if let Some(image) = weak.upgrade() {
                                let id = image.as_ptr() as usize;
                                if state.assignments.get(&id) == Some(&key) {
                                    state.assignments.remove(&id);
                                    if let Some(ref pixels) = pixels {
                                        image.set_from_pixbuf(Some(&pixels.pixbuf()));
                                    }
                                }
                            }
                        }
                    }
                    state.order.push_back(key.clone());
                    state.cache.insert(key, pixels);
                    while state.order.len() > 128 {
                        if let Some(old) = state.order.pop_front() {
                            state.cache.remove(&old);
                        }
                    }
                }
                if state.pending.is_empty() {
                    state.polling = false;
                    glib::ControlFlow::Break
                } else {
                    glib::ControlFlow::Continue
                }
            })
        });
    }
}

/// Invalida capas após uma alteração no ficheiro.
pub fn invalidate(path: &Path) {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        state.cache.retain(|(p, _), _| p != path);
        state.order.retain(|(p, _)| p != path);
    });
}
