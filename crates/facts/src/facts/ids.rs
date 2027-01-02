//! Ids. A device does a list of deeds itself and sends it on, and the account does it again: with [`naming`] both give
//! the same things the same ids, so what a device showed is still found after it takes the account's copy.

use std::cell::RefCell;
use std::collections::HashSet;

use sha2::{Digest as _, Sha256};

struct Naming {
    seed: String,
    given: HashSet<String>,
}

thread_local! {
    static NAMING: RefCell<Option<Naming>> = const { RefCell::new(None) };
}

/// Does `work`, with every id in it made from `seed` and what it is for.
pub fn naming<T>(seed: &str, work: impl FnOnce() -> T) -> T {
    struct Back(Option<Naming>);
    impl Drop for Back {
        fn drop(&mut self) {
            NAMING.set(self.0.take());
        }
    }
    let _back = Back(NAMING.replace(Some(Naming {
        seed: seed.to_owned(),
        given: HashSet::new(),
    })));
    work()
}

/// An id for what `parts` tell.
pub(crate) fn id(parts: &[&str]) -> String {
    NAMING.with_borrow_mut(|naming| {
        let Some(Naming { seed, given }) = naming else {
            return uuid::Uuid::new_v4().to_string();
        };
        let mut nth = 0;
        loop {
            let mut told = Sha256::new();
            for part in [seed.as_str(), &nth.to_string()].iter().chain(parts) {
                told.update(part.len().to_le_bytes());
                told.update(part.as_bytes());
            }
            let mut bytes = [0; 16];
            bytes.copy_from_slice(&told.finalize()[..16]);
            let id = uuid::Builder::from_random_bytes(bytes)
                .into_uuid()
                .to_string();
            if given.insert(id.clone()) {
                return id;
            }
            nth += 1;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_deed_gives_the_same_ids_and_no_two_alike() {
        let made = || {
            naming("list-1/0", || {
                [id(&["a", "b"]), id(&["a", "b"]), id(&["ab", ""])]
            })
        };
        let [one, two, three] = made();
        assert_eq!([one.clone(), two.clone(), three.clone()], made());
        assert!(one != two && two != three && one != three);
        assert_ne!(id(&["a", "b"]), id(&["a", "b"]));
    }
}
