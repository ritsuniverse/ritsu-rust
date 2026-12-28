use super::SavedSearches;
impl crate::Client {
    pub fn set_searches(&mut self, searches: SavedSearches) {
        self.search_index.saved = searches;
    }
    pub fn take_search_changes(&mut self) -> Option<&SavedSearches> {
        let saved = &mut self.search_index.saved;
        std::mem::take(&mut saved.dirty).then_some(saved)
    }
    /// Newest first: what was chosen in the search (Ctrl+K).
    pub fn found_before(&self) -> &[String] {
        &self.search_index.saved.found
    }
    pub fn keep_found(&mut self, found: Vec<String>) {
        let saved = &mut self.search_index.saved;
        saved.dirty |= saved.found != found;
        saved.found = found;
    }
}
