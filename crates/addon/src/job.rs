//! Work that reads or writes the disk, done off the drawing thread: JavaScript gets a promise of its text.

use napi::bindgen_prelude::AsyncTask;
use napi::{Env, Result, Task};

type Work = Box<dyn FnOnce() -> Result<String> + Send>;

pub struct Job(Option<Work>);

impl std::fmt::Debug for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Job").finish_non_exhaustive()
    }
}

impl Job {
    pub(crate) fn task(work: impl FnOnce() -> Result<String> + Send + 'static) -> AsyncTask<Job> {
        AsyncTask::new(Job(Some(Box::new(work))))
    }
}

impl Task for Job {
    type Output = String;
    type JsValue = String;

    fn compute(&mut self) -> Result<String> {
        self.0
            .take()
            .map_or_else(|| Ok(String::new()), |work| work())
    }

    fn resolve(&mut self, _: Env, output: String) -> Result<String> {
        Ok(output)
    }
}
