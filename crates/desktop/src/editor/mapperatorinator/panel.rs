//! The work that goes on behind the page of the generator.
use super::*;
use ritsu_client::editor::{Mapper, State};
use ritsu_lang::tr;

struct Worker {
    cancel: Arc<AtomicBool>,
    progress: mpsc::Receiver<&'static str>,
    job: thread::JoinHandle<Result<Option<PathBuf>>>,
}
impl Drop for Panel {
    fn drop(&mut self) {
        self.cancel();
    }
}
#[derive(Default)]
pub(in crate::editor) struct Panel {
    pub(in crate::editor) open: bool,
    pub(in crate::editor) view: Mapper,
    root: PathBuf,
    worker: Option<Worker>,
}
impl Panel {
    pub(in crate::editor) fn close(&mut self) {
        if self.worker.is_none() {
            self.open = false;
        } else {
            self.view.status = tr("mapper.wait").into();
        }
    }
    pub(in crate::editor) fn cancel(&mut self) {
        if let Some(worker) = &self.worker {
            worker.cancel.store(true, Ordering::Relaxed);
            self.view.status = tr("mapper.cancelling").into();
        }
    }
    /// Whether it is there. Read once, not at every frame.
    pub(in crate::editor) fn look(&mut self, root: &Path) {
        self.root = root.to_owned();
        if self.worker.is_none() {
            self.view.state = if installed(root).is_some() {
                State::Ready
            } else {
                State::Missing
            };
        }
    }
    pub(in crate::editor) fn install(&mut self, root: PathBuf) {
        self.start(move |task| setup::install(&root, task).map(|()| None));
    }
    pub(in crate::editor) fn generate(&mut self, root: PathBuf) {
        let Some(song) = self.view.audio.clone() else {
            return;
        };
        let params = self.view.params.clone();
        let models = std::mem::take(&mut self.view.models);
        self.start(move |task| generate(&root, &song, params, models, task).map(Some));
    }
    fn start(&mut self, work: impl FnOnce(&Task) -> Result<Option<PathBuf>> + Send + 'static) {
        if self.worker.is_some() {
            return;
        }
        let (progress, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let task = Task {
            progress,
            cancel: cancel.clone(),
        };
        self.view.status = tr("mapper.starting").into();
        self.view.state = State::Working;
        self.worker = Some(Worker {
            cancel,
            progress: rx,
            job: thread::spawn(move || work(&task)),
        });
    }
    pub(in crate::editor) fn poll(&mut self, ctx: &egui::Context) {
        let Some(worker) = &self.worker else { return };
        ctx.request_repaint_after(Duration::from_millis(200));
        if let Some(step) = worker.progress.try_iter().last() {
            self.view.status = tr(step).into();
        }
        if worker.job.is_finished() {
            self.view.status = match self.worker.take().unwrap().job.join() {
                Ok(Ok(Some(path))) => {
                    self.view.output = Some(path);
                    String::new()
                }
                Ok(Ok(None)) => tr("mapper.installed").into(),
                Ok(Err(why)) => why,
                Err(_) => tr("mapper.interrupted").into(),
            };
            let root = std::mem::take(&mut self.root);
            self.look(&root);
        }
    }
}
