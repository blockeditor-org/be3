/// Why a `Ready` value is not there yet. Data that may not have arrived is a `Ready<T>`, so
/// what derives from it does with `?` and no `Option` or `loaded` flag sits beside it
/// (projects/be3/decisions/loading_state_is_ready_and_waits_at_a_boundary.md).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pending {
    Loading,
    Failed(String),
}

pub type Ready<T> = Result<T, Pending>;
