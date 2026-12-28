pub(crate) mod collections;
mod settings;

impl super::App {
    pub(super) fn client_command(
        &mut self,
        _ask: ritsu_contracts::clients::Ask,
        _audio: &mut super::Audio,
    ) -> Result<(), String> {
        Ok(())
    }
}
