//! Trabalho bloqueante fora do ciclo principal GTK.
use fedplay_core::{Database, LibraryManager};
use gtk4::glib;
use std::sync::{OnceLock, mpsc};
use std::time::Duration;

type Job = Box<dyn FnOnce() + Send>;

/// Executa uma operação de biblioteca de cada vez, com ligação própria.
pub fn library<T: Send + 'static>(
    task: impl FnOnce(&LibraryManager) -> Result<T, String> + Send + 'static,
    done: impl FnOnce(Result<T, String>) + 'static,
) {
    static WORKER: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
    let worker = WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        std::thread::spawn(move || {
            while let Ok(job) = rx.recv() {
                job();
            }
        });
        tx
    });
    let (tx, rx) = mpsc::channel();
    let job = Box::new(move || {
        let result = (|| {
            let path = crate::app::database_path()?;
            let db = Database::new(path).map_err(|e| e.to_string())?;
            task(&LibraryManager::new(db))
        })();
        let _ = tx.send(result);
    });
    let _ = worker.send(job);
    complete(rx, done);
}

/// Executa I/O de ficheiros fora da thread GTK.
pub fn run<T: Send + 'static>(
    task: impl FnOnce() -> T + Send + 'static,
    done: impl FnOnce(T) + 'static,
) {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(task());
    });
    complete(rx, done);
}

fn complete<T: 'static>(rx: mpsc::Receiver<T>, done: impl FnOnce(T) + 'static) {
    let mut done = Some(done);
    glib::timeout_add_local(Duration::from_millis(25), move || match rx.try_recv() {
        Ok(value) => {
            if let Some(done) = done.take() {
                done(value);
            }
            glib::ControlFlow::Break
        }
        Err(mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
        Err(mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
    });
}
