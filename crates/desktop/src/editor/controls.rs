//! Does what the screen of the editor asks.
use super::*;
use egui::Context;
use ritsu_client::editor::{Around, Do};
use ritsu_framework::Entrance;
use ritsu_lang::tr;

impl Editor {
    /// `selected` is the beatmap that can be copied.
    pub fn ui(
        &mut self,
        ctx: &Context,
        audio: &mut Audio,
        selected: Option<String>,
    ) -> Option<Action> {
        self.mapper.poll(ctx);
        if let Some(session) = &mut self.session {
            session.follow(ctx);
        }
        self.screen.message = std::mem::take(&mut self.message);
        let playing = self.session.as_ref().is_some_and(|s| s.player.is_some());
        let asked = self.screen.show(
            ctx,
            Around {
                drafts: &self.rows,
                sheet: self.session.as_mut().map(|session| &mut session.sheet),
                playing,
                selected,
                mapper: self.mapper.open.then_some(&mut self.mapper.view),
            },
        );
        self.obey(asked, audio).unwrap_or_else(|why| {
            self.message = why;
            None
        })
    }

    fn obey(&mut self, asked: Do, audio: &mut Audio) -> Result<Option<Action>, String> {
        let mapper = self
            .root
            .parent()
            .ok_or("Missing folder")?
            .join("mapperatorinator");
        match asked {
            Do::None => {}
            Do::Back => return Ok(Some(Action::Back)),
            Do::New => return Ok(Some(Action::New)),
            Do::Fork => return Ok(Some(Action::Fork)),
            Do::Open(index) => {
                let path = self.drafts.get(index).ok_or("Missing draft")?.clone();
                let doc = read(&path.join("draft.osu"))?;
                self.load(path, doc, None)?;
            }
            Do::Save => {
                self.session()?.save()?;
                self.message = tr("editor.saved").into();
            }
            Do::SaveAndClose => {
                self.session()?.save()?;
                self.close();
            }
            Do::Close => self.close(),
            Do::Export => {
                self.session()?.player = None;
                return Ok(Some(Action::Export));
            }
            Do::Test => {
                let session = self.session()?;
                session.player = None;
                session.playtest()?;
                let file = session.preview.as_ref().map(|file| file.to_path_buf());
                return Ok(file.map(Action::Test));
            }
            Do::Play => self.session()?.play(audio)?,
            Do::Stop => self.session()?.player = None,
            Do::OpenMapper => {
                self.mapper.open = true;
                self.mapper.look(&mapper);
            }
            Do::CloseMapper => self.mapper.close(),
            Do::ChooseSong => {
                if let Some(path) = ritsu_client::editor_audio_source() {
                    self.mapper.view.audio = Some(path);
                }
            }
            Do::Install => self.mapper.install(mapper),
            Do::Generate => self.mapper.generate(mapper),
            Do::Cancel => self.mapper.cancel(),
            Do::Import => {
                return Ok(self.mapper.view.output.clone().map(Action::ImportGenerated));
            }
        }
        Ok(None)
    }
    fn session(&mut self) -> Result<&mut Session, String> {
        self.session.as_mut().ok_or_else(|| "Open a draft".into())
    }
}

impl Session {
    /// The time of the music, while it plays.
    fn follow(&mut self, ctx: &Context) {
        let Some(player) = &self.player else { return };
        let (now, duration, _) = player.position();
        self.sheet.cursor = (now * 1000.) as i32;
        self.sheet.duration = (duration * 1000.).max(1.) as i32;
        if player.finished() {
            self.player = None;
        }
        ctx.request_repaint();
    }
    fn play(&mut self, audio: &mut Audio) -> Result<(), String> {
        if self.player.take().is_some() {
            return Ok(());
        }
        let player = audio.preview_music(&self.music, 0., Entrance::Seek)?;
        let sheet = &mut self.sheet;
        sheet.duration = (player.position().1 * 1000.).max(1.) as i32;
        if sheet.cursor >= sheet.duration {
            sheet.cursor = 0;
        }
        self.player = Some(if sheet.cursor == 0 {
            player
        } else {
            audio.preview_music(&self.music, f64::from(sheet.cursor), Entrance::Seek)?
        });
        Ok(())
    }
}
