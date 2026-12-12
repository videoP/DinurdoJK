//! The two interactive consoles share submissions, not their editing state.
use std::{collections::VecDeque, sync::{Arc, Mutex}};

const LIMIT: usize = 512;

#[derive(Clone, Default)]
pub(crate) struct CommandHistory(Arc<Mutex<Entries>>);

#[derive(Default)]
struct Entries {
    commands: VecDeque<String>,
    // Absolute IDs keep each console's cursor valid when the other appends
    // a command and the oldest entry is evicted.
    first: u64,
}

impl CommandHistory {
    pub(crate) fn record(&self, command: &str) {
        let mut entries = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if command.is_empty() || entries.commands.back().is_some_and(|last| last == command) {
            return;
        }
        entries.commands.push_back(command.to_owned());
        if entries.commands.len() > LIMIT {
            entries.commands.pop_front();
            entries.first += 1;
        }
    }

    /// None means the live input slot (or empty history). No snapshot or lock
    /// is held while either console waits for input or executes commands.
    pub(crate) fn browse(&self, cursor: &mut Option<u64>, direction: i32) -> Option<String> {
        let entries = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if entries.commands.is_empty() {
            *cursor = None;
            return None;
        }
        let first = entries.first;
        let end = first + entries.commands.len() as u64;
        *cursor = match (*cursor, direction.signum()) {
            (None, -1) => Some(end - 1),
            (Some(id), -1) => Some(id.saturating_sub(1).max(first)),
            (Some(id), 1) if id < first => Some(first),
            (Some(id), 1) if id + 1 < end => Some(id + 1),
            (Some(_), 1) => None,
            (id, _) => id,
        };
        (*cursor).and_then(|id| entries.commands.get(id.saturating_sub(first) as usize).cloned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_submissions_independent_cursors_and_duplicates() {
        let game = CommandHistory::default();
        let terminal = game.clone();
        let (mut g, mut t) = (None, None);
        game.record("one");
        terminal.record("two");
        game.record("two");
        assert_eq!(game.browse(&mut g, -1).as_deref(), Some("two"));
        assert_eq!(terminal.browse(&mut t, -1).as_deref(), Some("two"));
        assert_eq!(terminal.browse(&mut t, -1).as_deref(), Some("one"));
        game.record("three");
        assert_eq!(game.browse(&mut g, 1).as_deref(), Some("three"));
        assert_eq!(terminal.browse(&mut t, 1).as_deref(), Some("two"));
        assert_eq!(game.browse(&mut g, 1), None);
    }

    #[test]
    fn eviction_does_not_shift_other_console_cursor() {
        let history = CommandHistory::default();
        for n in 0..LIMIT { history.record(&n.to_string()); }
        let mut cursor = None;
        assert_eq!(history.browse(&mut cursor, -1).as_deref(), Some("511"));
        history.record("512");
        assert_eq!(history.browse(&mut cursor, -1).as_deref(), Some("510"));
        for _ in 0..LIMIT { history.browse(&mut cursor, -1); }
        assert_eq!(history.browse(&mut cursor, -1).as_deref(), Some("1"));
        history.record("513");
        assert_eq!(history.browse(&mut cursor, 1).as_deref(), Some("2"));
    }
}
