use futures::channel::oneshot;
use gpui::{Context, Task};
use vibesert_core::{Result, Trouble};

pub fn fetch<V: 'static, T: Send + 'static>(
    cx: &mut Context<V>,
    work: impl FnOnce() -> Result<T> + Send + 'static,
    done: impl FnOnce(&mut V, Result<T>, &mut Context<V>) + 'static,
) -> Task<()> {
    let (tell, hear) = oneshot::channel();
    std::thread::spawn(move || tell.send(work()));
    cx.spawn(async move |this, cx| {
        let result = hear.await.unwrap_or_else(|_| Err(Trouble::odd()));
        let _ = this.update(cx, |view, cx| {
            done(view, result, cx);
            cx.notify();
        });
    })
}

pub struct Load<T> {
    pub data: Option<T>,
    pub trouble: Option<Trouble>,
    pub task: Option<Task<()>>,
}

impl<T> Default for Load<T> {
    fn default() -> Self {
        Self { data: None, trouble: None, task: None }
    }
}

impl<T> Load<T> {
    pub fn is_busy(&self) -> bool {
        self.task.is_some()
    }

    pub fn end(&mut self, result: Result<T>) {
        self.task = None;
        match result {
            Ok(data) => (self.data, self.trouble) = (Some(data), None),
            Err(trouble) => self.trouble = Some(trouble),
        }
    }
}
