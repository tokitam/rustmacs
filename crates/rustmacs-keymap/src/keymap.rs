//! Keymaps: trees mapping key sequences to command names.

use std::collections::HashMap;

use crate::key::{Key, ParseKeyError, parse_keys};

#[derive(Clone, Debug, Default)]
pub struct Keymap {
    bindings: HashMap<Key, Binding>,
}

#[derive(Clone, Debug)]
enum Binding {
    Command(String),
    Prefix(Keymap),
}

/// Result of looking up a key sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lookup<'a> {
    /// The sequence is bound to a command.
    Command(&'a str),
    /// The sequence is a prefix of longer bindings (e.g. `C-x`).
    Prefix,
    Undefined,
}

impl Keymap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds `keys` to `command`, creating prefix maps as needed.
    pub fn bind(&mut self, keys: &[Key], command: impl Into<String>) {
        let Some((last, prefix)) = keys.split_last() else {
            return;
        };
        let mut map = self;
        for key in prefix {
            let entry = map
                .bindings
                .entry(*key)
                .or_insert_with(|| Binding::Prefix(Keymap::new()));
            if let Binding::Command(_) = entry {
                *entry = Binding::Prefix(Keymap::new());
            }
            let Binding::Prefix(next) = entry else {
                return;
            };
            map = next;
        }
        map.bindings.insert(*last, Binding::Command(command.into()));
    }

    /// Binds a key sequence written in Emacs notation.
    pub fn bind_str(
        &mut self,
        notation: &str,
        command: impl Into<String>,
    ) -> Result<(), ParseKeyError> {
        let keys = parse_keys(notation)?;
        self.bind(&keys, command);
        Ok(())
    }

    /// Removes the binding for `keys`.
    pub fn unbind(&mut self, keys: &[Key]) {
        let Some((last, prefix)) = keys.split_last() else {
            return;
        };
        let mut map = self;
        for key in prefix {
            match map.bindings.get_mut(key) {
                Some(Binding::Prefix(next)) => map = next,
                _ => return,
            }
        }
        map.bindings.remove(last);
    }

    pub fn lookup(&self, keys: &[Key]) -> Lookup<'_> {
        if keys.is_empty() {
            return Lookup::Undefined;
        }
        let mut map = self;
        for (i, key) in keys.iter().enumerate() {
            match map.bindings.get(key) {
                None => return Lookup::Undefined,
                Some(Binding::Command(c)) if i + 1 == keys.len() => return Lookup::Command(c),
                Some(Binding::Command(_)) => return Lookup::Undefined,
                Some(Binding::Prefix(next)) => map = next,
            }
        }
        Lookup::Prefix
    }

    /// All bindings as `(key sequence, command)` pairs, in no particular order.
    pub fn bindings(&self) -> Vec<(Vec<Key>, &str)> {
        let mut out = Vec::new();
        self.collect(&mut Vec::new(), &mut out);
        out
    }

    fn collect<'a>(&'a self, prefix: &mut Vec<Key>, out: &mut Vec<(Vec<Key>, &'a str)>) {
        for (key, binding) in &self.bindings {
            prefix.push(*key);
            match binding {
                Binding::Command(c) => out.push((prefix.clone(), c)),
                Binding::Prefix(m) => m.collect(prefix, out),
            }
            prefix.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_lookup() {
        let mut map = Keymap::new();
        map.bind_str("C-x C-f", "find-file").unwrap();
        map.bind_str("C-f", "forward-char").unwrap();
        let k = |s| parse_keys(s).unwrap();
        assert_eq!(map.lookup(&k("C-x")), Lookup::Prefix);
        assert_eq!(map.lookup(&k("C-x C-f")), Lookup::Command("find-file"));
        assert_eq!(map.lookup(&k("C-f")), Lookup::Command("forward-char"));
        assert_eq!(map.lookup(&k("C-x C-q")), Lookup::Undefined);
        assert_eq!(map.lookup(&k("C-f C-f")), Lookup::Undefined);
        assert_eq!(map.bindings().len(), 2);
    }

    #[test]
    fn rebind_and_unbind() {
        let mut map = Keymap::new();
        map.bind_str("C-c", "a").unwrap();
        map.bind_str("C-c d", "b").unwrap();
        let k = |s| parse_keys(s).unwrap();
        assert_eq!(map.lookup(&k("C-c")), Lookup::Prefix);
        map.unbind(&k("C-c d"));
        assert_eq!(map.lookup(&k("C-c d")), Lookup::Undefined);
    }
}
