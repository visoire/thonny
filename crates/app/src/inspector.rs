//! Which object the object inspector shows, and where its back and forward lead.

/// Object ids as Python writes addresses.
pub fn format_id(id: u64) -> String {
    format!("0x{id:x}")
}

/// The objects looked at, as Thonny's object inspector keeps them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct History {
    current: Option<u64>,
    back: Vec<u64>,
    forward: Vec<u64>,
}

impl History {
    pub fn current(&self) -> Option<u64> {
        self.current
    }

    pub fn can_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    /// A newly chosen object. What lay ahead is forgotten.
    pub fn open(&mut self, id: u64) {
        if self.current == Some(id) {
            return;
        }
        if let Some(old) = self.current.replace(id) {
            self.back.retain(|&seen| seen != old);
            self.back.push(old);
            self.forward.clear();
        }
    }

    pub fn back(&mut self) {
        if let Some(id) = self.back.pop() {
            self.forward.extend(self.current.replace(id));
        }
    }

    pub fn forward(&mut self) {
        if let Some(id) = self.forward.pop() {
            self.back.extend(self.current.replace(id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_and_forward_walk_the_objects_looked_at() {
        let mut history = History::default();
        history.back();
        assert_eq!(history.current(), None);
        for id in [1, 2, 3, 3] {
            history.open(id);
        }
        assert!(history.can_back() && !history.can_forward());
        history.back();
        history.back();
        assert_eq!((history.current(), history.can_back()), (Some(1), false));
        history.forward();
        assert_eq!(history.current(), Some(2));
        // Choosing another object here drops the way forward.
        history.open(9);
        assert!(!history.can_forward());
        history.back();
        assert_eq!(history.current(), Some(2));
    }

    #[test]
    fn ids_look_like_addresses() {
        assert_eq!(format_id(255), "0xff");
    }
}
