use super::*;
struct Worker {
    cancel: Arc<AtomicBool>,
    progress: mpsc::Receiver<&'static str>,
    job: thread::JoinHandle<Result<Option<PathBuf>>>,
}
impl Drop for Panel {
    fn drop(&mut self) {
        if let Some(w) = &self.worker {
            w.cancel.store(true, Ordering::Relaxed)
        }
    }
}
#[derive(Default)]
pub(in crate::editor) struct Panel {
    pub(in crate::editor) open: bool,
    params: Parameters,
    audio: Option<PathBuf>,
    models: bool,
    output: Option<PathBuf>,
    pub(in crate::editor) status: String,
    worker: Option<Worker>,
}
impl Panel {
    pub(in crate::editor) fn back(&mut self) {
        if self.worker.is_none() {
            self.open = false;
        } else {
            self.status = "Wait for completion or cancel first.".into()
        }
    }
    fn start(&mut self, work: impl FnOnce(&Task) -> Result<Option<PathBuf>> + Send + 'static) {
        let (progress, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let task = Task {
            progress,
            cancel: cancel.clone(),
        };
        self.status = "Starting…".into();
        self.worker = Some(Worker {
            cancel,
            progress: rx,
            job: thread::spawn(move || work(&task)),
        });
    }
    fn poll(&mut self) {
        let Some(w) = &self.worker else { return };
        if let Some(label) = w.progress.try_iter().last() {
            self.status = label.into()
        }
        if w.job.is_finished() {
            self.status = match self.worker.take().unwrap().job.join() {
                Ok(Ok(Some(path))) => {
                    self.output = Some(path);
                    "Beatmap ready for import".into()
                }
                Ok(Ok(None)) => "Installed · allow model downloads for the first run.".into(),
                Ok(Err(e)) => e,
                Err(_) => "Mapperatorinator interrupted".into(),
            }
        }
    }
    pub(in crate::editor) fn ui(&mut self, ui: &mut egui::Ui, root: PathBuf) -> Option<Action> {
        self.poll();
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.back();
            return None;
        }
        egui::ScrollArea::vertical()
            .show(ui, |ui| self.contents(ui, root))
            .inner
    }
    fn contents(&mut self, ui: &mut egui::Ui, root: PathBuf) -> Option<Action> {
        ui.heading("Mapperatorinator");
        ui.label("Generate a local beatmap with OliBomby's Mapperatorinator · CPU");
        if !self.status.is_empty() {
            ui.label(&self.status);
        }
        if let Some(w) = &self.worker {
            ui.spinner();
            ui.ctx().request_repaint_after(Duration::from_millis(200));
            if ui.button("Cancel").clicked() {
                w.cancel.store(true, Ordering::Relaxed);
                self.status = "Cancelling…".into();
            }
            return None;
        }
        if installed(&root).is_none() {
            ui.label("Requires Python 3.10, the Windows Python launcher and 15 GB free. Setup downloads and runs Mapperatorinator, slider and ffmpeg from GitHub and packages from PyPI and PyTorch in this profile.");
            if ui.button("Download and install").clicked() {
                self.start(move |t| setup::install(&root, t).map(|_| None))
            }
            return None;
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Choose audio…").clicked() {
                if let Some(path) = ritsu_client::editor_audio_source() {
                    self.audio = Some(path)
                }
            }
            if let Some(path) = &self.audio {
                ui.label(path.file_name().unwrap_or_default().to_string_lossy());
            }
        });
        let p = &mut self.params;
        ui.horizontal_wrapped(|ui| {
            for (i, name) in MODES.iter().enumerate() {
                ui.selectable_value(&mut p.mode, i, *name);
            }
            if p.mode == 3 {
                ui.add(egui::Slider::new(&mut p.keys, 1..=10).text("Keys"));
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (i, name) in MODELS.iter().enumerate() {
                ui.selectable_value(&mut p.model, i, *name);
            }
        });
        ui.add(
            egui::Slider::new(&mut p.stars, 0.5..=12.)
                .step_by(0.1)
                .text("Target stars"),
        );
        ui.horizontal_wrapped(|ui| {
            ritsu_client::controls::checkbox(ui, &mut p.hitsounds, "Hitsounds");
            ritsu_client::controls::checkbox(ui, &mut p.timing, "Variable BPM · slower");
        });
        ui.horizontal_wrapped(|ui| {
            let mut fixed = p.seed.is_some();
            if ritsu_client::controls::checkbox(ui, &mut fixed, "Fixed seed").changed() {
                p.seed = fixed.then_some(0)
            }
            if let Some(seed) = &mut p.seed {
                ui.add(egui::DragValue::new(seed));
            }
            let mut year = p.year.is_some();
            if ritsu_client::controls::checkbox(ui, &mut year, "Style year").changed() {
                p.year = year.then_some(2023)
            }
            if let Some(year) = &mut p.year {
                let max = if p.model == 2 { 2023 } else { 2024 };
                *year = (*year).min(max);
                ui.add(egui::DragValue::new(year).range(2007..=max));
            }
        });
        ritsu_client::controls::checkbox(
            ui,
            &mut self.models,
            "Allow Hugging Face model downloads for this run · several GB",
        );
        if ui
            .add_enabled(
                self.audio.is_some(),
                egui::Button::new(if self.models {
                    "Download models and generate"
                } else {
                    "Generate offline"
                }),
            )
            .clicked()
        {
            let src = self.audio.clone().unwrap();
            let params = p.clone();
            let models = std::mem::take(&mut self.models);
            let dir = root.clone();
            self.start(move |t| generate(&dir, &src, params, models, t).map(Some));
        }
        ui.separator();
        ui.strong("Latest archive");
        if let Some(path) = &self.output {
            ui.label(path.display().to_string());
            if ui.button("Import into this profile").clicked() {
                return Some(Action::ImportGenerated(path.clone()));
            }
        } else {
            ui.label(format!("Archives stay in {}", root.display()));
        }
        None
    }
}
