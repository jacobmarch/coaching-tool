//! The database worker owns the only `Store`. Requests arrive on a bounded channel and each
//! one runs on a blocking thread, so SQLite never blocks the UI or the async executor.

use std::sync::mpsc::{self, SyncSender};
use std::thread;

use coach_core::{CoreError, Store};

type Job = Box<dyn FnOnce(&mut Store) + Send + 'static>;

/// Cloneable handle. Dropping every clone stops the worker thread.
#[derive(Clone)]
pub struct DbWorker {
    tx: SyncSender<Job>,
}

const QUEUE_DEPTH: usize = 32;

impl DbWorker {
    pub fn spawn(mut store: Store) -> std::io::Result<Self> {
        let (tx, rx) = mpsc::sync_channel::<Job>(QUEUE_DEPTH);
        thread::Builder::new()
            .name("coach-db".into())
            .spawn(move || {
                // The loop ends when every sender is dropped, which closes the connection cleanly.
                while let Ok(job) = rx.recv() {
                    job(&mut store);
                }
            })?;
        Ok(Self { tx })
    }

    /// Runs `f` on the worker and waits for its result without blocking the async runtime.
    pub async fn run<T, F>(&self, f: F) -> Result<T, CoreError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Store) -> Result<T, CoreError> + Send + 'static,
    {
        let tx = self.tx.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let (reply_tx, reply_rx) = mpsc::sync_channel::<Result<T, CoreError>>(1);
            let job: Job = Box::new(move |store| {
                // If the caller went away, dropping the reply is the correct outcome.
                let _ = reply_tx.send(f(store));
            });
            tx.send(job).map_err(|_| CoreError::Unavailable)?;
            reply_rx.recv().map_err(|_| CoreError::Unavailable)?
        })
        .await
        .map_err(|_| CoreError::Unavailable)?
    }
}
