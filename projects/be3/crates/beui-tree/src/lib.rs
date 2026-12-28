pub mod binding;
pub mod callback;
pub mod child_list;
pub mod children;
pub mod component;
pub mod control;
mod errored;
pub mod keep;
pub mod prop;
pub mod prop_value;

pub mod reactive {
    pub use crate::binding::Binding;
    pub use crate::callback::Callback;
    pub use crate::child_list::{ChildList, SlotId};
    pub use crate::children::{
        AtMostOneChild, Branch, ChildSegment, ChildSlot, Children, ChildrenSlot, ComponentOutput,
        Count, CountMany, CountOne, Counted, DynamicSegment, Fallback, FixedChild, FormOf,
        IntoChild, IntoSegment, IntoSegments, IntoSlotHost, LazyChild, OneChild, OneOf, Or, Run,
        SingleChild, SlotChild, SlotHost, Unwrapped, ValueFallback, into_child, into_segment,
    };
    pub use crate::component::{
        Build, BuildFn, ChildValue, ComponentBuilder, ComponentContext, ComponentInfo,
        ComponentRecord, Render, RenderFn, component, current_component, try_current_component,
    };
    pub use crate::control::{
        Case, CaseIs, CaseOf, CaseWhen, Dynamic, ForEach, ForEachFill, ForEachRef, Keyed, Loading,
        Match, Matched, RowArgs, RowKey, Show, ShowValue, ShownRow,
    };
    pub use crate::errored::Errored;
    pub use crate::into_prop_via;
    pub use crate::keep::{AnyKey, KeepSet, KeptKey};
    pub use crate::keep::{
        KeepAlive, KeepAliveHandle, keep_alive, kept_shown, kept_within, provide_kept_shown,
    };
    pub use crate::one_child_slot;
    pub use crate::prop::{Func, IntoLiftedProp, IntoProp, IntoPropFrom, IntoReadProp, Prop};
    pub use crate::prop_value::{
        AbsentProp, IntoPropValue, MarkedRequired, Takes, TakesBlock, TakesOptionalBlock,
    };
    pub use beui_macros::{component, sample, view};
    pub use beui_reactive::{
        AsyncMemo, Boundary, Effect, ErrorBoundary, Get, HandedOn, KeyedItems, KeyedStore, Memo,
        OwnedKeyedStore, OwnedSignal, OwnedSource, OwnedStored, OwnedTrigger, Pending, ReadSignal,
        Reader, Ready, RootScope, Scope, ScopeContext, Selection, Selector, Set, SharedScope,
        Signal, SortedItem, Source, Store, Stored, StoredCell, Trackable, Trigger,
        before_handed_on, child_scope, create_async_memo, create_binding, create_effect,
        create_effect_on, create_effect_on_change, create_linked_signal, create_memo,
        create_selector, create_set_selector, create_signal, create_source, create_trigger,
        current_scope, flush, hold, live_values, on_cleanup, on_handed_on, owner_scope,
        provide_context, spawn_with, store, tracking, untrack, use_context, zone_pending,
    };

    /// What the `#[component]` and `view!` macros name by absolute path: a module, so that
    /// `reactive::*` does not bring these names in, and not hidden, so that messages name them
    /// short.
    pub mod macro_support {
        pub use crate::component::MissingProp;
        pub use crate::prop::{ByClosure, ByClosureLifted, ByLift, ByValue, Given};
        pub use crate::prop_value::{
            ByExact, ByInto, ByProp, BySignal, BySome, ByTakes, ByUnitClosure, ChildBlock,
            ChildClosure, ChildUnitClosure, ChildWith, Exact, ExactTakes, ExactWithin,
            ExactWithinTakes, FnOnceSlot, FnSlot, HandsAValue, IntoExactProp, Is, Itself,
            NoHandedSlot, OptionalPropTakes, OptionalTakes, PropOr, PropTakes, ReadProp,
            ReadPropTakes, SameType, SetProp, Slot, TakesBlock, TakesClosure, TakesNoChildren,
            TakesUnitClosure, TakesWith,
        };
    }
}

#[cfg(test)]
mod tests;
