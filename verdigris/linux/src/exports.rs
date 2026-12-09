//! Export listing compatibility wrapper backed by `translate::registry()`.

use crate::translate;

/// `(dll, function, address)`.
pub fn all() -> Vec<(String, String, usize)> {
    translate::registry().read().unwrap().all_exports()
}
