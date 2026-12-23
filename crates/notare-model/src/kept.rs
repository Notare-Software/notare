//! Small values that also keep the fields this version does not know.

use std::ops::{Deref, DerefMut};

use serde::{Deserialize, Serialize};

use crate::score::Extra;

/// A small value (a pitch, a time signature, an offset or an interval) as the
/// file holds it: the value, which can be read straight through this type, and
/// any unknown fields beside it.
///
/// The value itself stays easy to copy and compare, and the unknown fields are
/// written back on save.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept<T> {
    /// The value.
    #[serde(flatten)]
    pub value: T,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

impl<T> From<T> for Kept<T> {
    fn from(value: T) -> Self {
        Kept {
            value,
            extra: Extra::new(),
        }
    }
}

impl<T> Deref for Kept<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> DerefMut for Kept<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

impl<T: PartialEq> PartialEq<T> for Kept<T> {
    fn eq(&self, other: &T) -> bool {
        self.value == *other
    }
}
