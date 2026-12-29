//! Undo and redo using complete snapshots.

use crate::Character;

const LIMIT: usize = 200;

#[derive(Default)]
pub struct History {
    current: Character,
    undo: Vec<Character>,
    redo: Vec<Character>,
}

impl History {
    /// The most recently recorded state.
    pub fn current(&self) -> &Character {
        &self.current
    }

    /// Records the state after a finished change.
    pub fn commit(&mut self, character: &Character) {
        if *character == self.current {
            return;
        }
        if self.undo.len() == LIMIT {
            self.undo.remove(0);
        }
        self.undo
            .push(std::mem::replace(&mut self.current, character.clone()));
        self.redo.clear();
    }

    pub fn undo(&mut self) -> Option<&Character> {
        let previous = self.undo.pop()?;
        self.redo
            .push(std::mem::replace(&mut self.current, previous));
        Some(&self.current)
    }

    pub fn redo(&mut self) -> Option<&Character> {
        let next = self.redo.pop()?;
        self.undo.push(std::mem::replace(&mut self.current, next));
        Some(&self.current)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Param;

    fn weight(value: f32) -> Character {
        let mut c = Character::default();
        c.set(Param::Weight, value);
        c
    }

    #[test]
    fn steps_back_and_forth() {
        let mut h = History::default();
        h.commit(&weight(0.1));
        h.commit(&weight(0.1)); // no change, no step
        h.commit(&weight(0.2));
        assert_eq!(h.undo(), Some(&weight(0.1)));
        assert_eq!(h.undo(), Some(&weight(0.0)));
        assert_eq!(h.undo(), None);
        assert_eq!(h.redo(), Some(&weight(0.1)));
        h.commit(&weight(0.5));
        assert!(!h.can_redo());
        assert_eq!(h.undo(), Some(&weight(0.1)));
    }

    #[test]
    fn keeps_a_limited_number_of_steps() {
        let mut h = History::default();
        for i in 1..=LIMIT + 50 {
            h.commit(&weight(i as f32 / 1000.0));
        }
        assert_eq!(std::iter::from_fn(|| h.undo().cloned()).count(), LIMIT);
    }
}
