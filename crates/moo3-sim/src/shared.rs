//! A list that copies of the game share until one of them changes it.
//!
//! The computer players each carry out some of their orders on a copy of the
//! game before they give the rest ([`crate::ai::orders`]), up to 17 of them at
//! once, and the screens keep copies too. Nearly all of such a copy is the
//! star systems and the ships, which it hardly ever changes.

use moo3_core::{StableHash, StateHasher};
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

/// A `T` that is cloned only when a clone of it is about to change. It reads,
/// changes, saves and hashes as the `T` itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct Shared<T>(Arc<T>);

impl<T> Shared<T> {
    /// Whether two are still one and the same in memory.
    pub fn same(a: &Self, b: &Self) -> bool {
        Arc::ptr_eq(&a.0, &b.0)
    }
}

impl<T> From<T> for Shared<T> {
    fn from(v: T) -> Self {
        Self(Arc::new(v))
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: Clone> DerefMut for Shared<T> {
    fn deref_mut(&mut self) -> &mut T {
        Arc::make_mut(&mut self.0)
    }
}

impl<T: StableHash> StableHash for Shared<T> {
    fn stable_hash(&self, h: &mut StateHasher) {
        self.0.stable_hash(h);
    }
}

impl<T> FromIterator<T> for Shared<Vec<T>> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        iter.into_iter().collect::<Vec<T>>().into()
    }
}

impl<'a, T> IntoIterator for &'a Shared<Vec<T>> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a, T: Clone> IntoIterator for &'a mut Shared<Vec<T>> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.deref_mut().iter_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::Shared;

    #[test]
    fn a_copy_is_made_when_one_of_two_changes() {
        let a: Shared<Vec<u32>> = vec![1, 2].into();
        let mut b = a.clone();
        assert!(Shared::same(&a, &b));
        b.push(3);
        assert!(!Shared::same(&a, &b));
        assert_eq!((a.as_slice(), b.as_slice()), (&[1, 2][..], &[1, 2, 3][..]));
        // Alone, it changes in place.
        let at = b.as_ptr();
        b[0] = 9;
        assert_eq!((b[0], b.as_ptr()), (9, at));
    }

    #[test]
    fn it_hashes_as_what_it_holds() {
        let v = vec![moo3_core::StarId(5), moo3_core::StarId(6)];
        let shared: Shared<Vec<moo3_core::StarId>> = v.clone().into();
        assert_eq!(moo3_core::stable_hash(&shared), moo3_core::stable_hash(&v));
    }
}
