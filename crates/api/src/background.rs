//! Work a request starts and doesn't wait for, such as the first sync of a new
//! connection.

use std::sync::Mutex;

use tokio::task::JoinSet;

#[derive(Default)]
pub(crate) struct Background(Mutex<JoinSet<()>>);

impl Background {
    /// Runs `task` in the background, for [`Self::settled`] to wait for.
    pub fn spawn(&self, task: impl Future<Output = ()> + Send + 'static) {
        let mut running = self.0.lock().expect("not poisoned");
        while running.try_join_next().is_some() {}
        running.spawn(task);
    }

    /// Waits until nothing runs in the background.
    pub async fn settled(&self) {
        loop {
            let mut running = std::mem::take(&mut *self.0.lock().expect("not poisoned"));
            if running.is_empty() {
                return;
            }
            while running.join_next().await.is_some() {}
        }
    }
}
