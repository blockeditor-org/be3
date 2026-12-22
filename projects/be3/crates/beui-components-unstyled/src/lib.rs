pub mod accessibility;
pub mod action_bar;
pub mod actions;
pub mod anchored;
pub mod back_slide;
pub mod banner;
pub mod bar_chart;
pub mod button;
pub mod calendar;
pub mod choice;
pub mod color_area;
pub mod color_input;
pub mod color_picker;
pub mod color_wheel;
pub mod combo_box_trigger;
pub mod command_palette;
pub mod container;
pub mod context_menu;
pub mod date_time_field;
pub mod date_time_picker;
pub mod dialog;
pub mod disclosure;
pub mod drag;
mod drag_board;
pub mod drag_source;
pub mod drop_site;
pub mod first_fit;
pub mod fling;
pub mod floating;
pub mod form;
pub mod gestures;
pub mod glide;
pub mod layer_policy;
pub mod layer_stack;
pub mod link;
pub mod list_row;
pub mod menu;
pub mod menu_popup;
pub mod menu_trigger;
pub mod modal;
pub mod number_input;
pub mod on_paste;
pub mod pan_zoom;
pub mod parting;
pub mod pointer_lock;
pub mod popover;
pub mod popup_trigger;
pub mod presence;
pub mod press;
pub mod progress;
pub(crate) mod registered;
pub mod reorder;
pub mod roving;
pub mod scroll;
pub mod scrollbar;
pub mod search_list;
pub mod select;
pub mod selectable;
pub mod settle;
pub mod sheet;
pub mod slider;
pub mod table;
pub mod text_area;
pub mod text_input;
pub mod text_menu;
pub mod tile_grid;
pub mod time_list;
pub mod toast;
pub mod toggle;
pub mod toolbar;
pub mod tooltip;
pub mod tree;
pub mod treemap;
pub mod typeahead;
pub mod value_drag;
mod watched;
mod wheel_latch;
pub mod window;

pub use accessibility::labelled_node;
pub use action_bar::{ActionBar, ActionBarHandle, ActionLabels, title_action};
pub use actions::{
    Action, ActionBuilder, ActionScope, Chord, MenuNode, Pin, Submenu, action_checked,
    action_disabled, action_glyph, action_label, action_scope, action_tooltip, active_actions,
    active_actions_from, add_to_menu, menu_action, menu_scope, tidy_menu,
};
pub use anchored::{Anchored, PopupContent, PopupHandle, SheetWhen};
pub use back_slide::BackSlide;
pub use banner::Banner;
pub use bar_chart::{BarChart, BarChartHandle, ChartBar, bar_slot};
pub use be_lib_rank::rank;
pub use beui_view::drag::DragPoint;
pub use button::{Button, ButtonApi, ButtonHandle};
pub use calendar::{
    Calendar, CalendarApi, CalendarCell, CalendarCellHandle, CalendarGrid, CalendarHandle,
    CalendarMode, CalendarRow, CalendarWeekday,
};
pub use choice::{Choice, ChoiceApi, ChoiceButton, ChoiceButtonHandle, ChoiceKind, ChoiceOption};
pub use color_area::{ColorArea, ColorAreaApi, ColorAreaHandle};
pub use color_input::{
    ColorInput, ColorInputFieldHandle, ColorInputHandle, ColorInputPickerHandle,
    ColorInputSwatchHandle,
};
pub use color_picker::{
    AlphaSlider, ColorModel, ColorPickerArea, ColorPickerState, HexText, HueSlider, Swatches,
    alpha_image, hue_image, plane_image, texel_centres,
};
pub use color_wheel::{
    ColorWheel, ColorWheelApi, ColorWheelHandle, OKLCH_TIP_CHROMA, OklchTriangle, WheelGeometry,
    WheelPoint,
};
pub use combo_box_trigger::{ComboBoxTrigger, ComboBoxTriggerApi, ComboBoxTriggerHandle};
pub use command_palette::{
    CommandPalette, CommandPaletteApi, PaletteItem, PaletteItems, PaletteList, PaletteRow,
    PaletteRowHandle,
};
pub use container::{Container, ContainerSize, container_size, narrower_than, shorter_than};
pub use context_menu::{
    ContextMenu, ContextMenuApi, MenuToolbar, MenuToolbarItems, MenuToolbarMore,
};
pub use date_time_field::{
    DateDraft, DateSegment, DateSegmentHandle, DateTimeField, DateTimeFieldApi, DateTimeParts,
};
pub use date_time_picker::{
    DateTimeBoxHandle, DateTimeCalendarHandle, DateTimePage, DateTimePanelHandle,
    DateTimePanelLayout, DateTimePicker, DateTimeTimesHandle, DateTimeTriggerHandle,
};
pub use dialog::{
    ActionRole, Dialog, DialogAction, DialogAnchor, DialogDescription, DialogDismissal,
    DialogHandle, DialogKind, DialogLayout, DialogPanel, DialogPanelHandle, DialogSize,
    DialogTitle, FooterOrder, FrameAnchor, footer_order, provide_frame_anchor, use_frame_anchor,
};
pub use disclosure::{
    Disclosure, DisclosureApi, DisclosureHandle, DisclosurePanel, DisclosureTrigger,
};
pub use drag::{Drag, DragEnd};
pub use drag_board::{Board, drag_board};
pub use drag_source::{Carried, CarryFace, DragSource};
pub use drop_site::{DropSiteHandle, carrying, is_carried, place_on, slots_in, use_drop_site};
pub use first_fit::FirstFit;
pub use floating::{Edge, Floating};
pub use form::Form;
pub use glide::{Glide, GlideApi, GlideHold, drawn_child};
pub use layer_policy::LayerPolicy;
pub use layer_stack::{
    Beak, LayerReports, LayerSpec, Overlay, dismiss_layer, escape_layer, on_back, use_layer,
};
pub use link::{Link, LinkApi, LinkHandle};
pub use list_row::ListRow;
pub use menu::{
    GRID_COLUMNS, MenuBack, MenuCaption, MenuEntry, MenuGrid, MenuItem, MenuItems, MenuMark,
    MenuNodes, MenuPanel, MenuPanelApi, MenuRowHandle, MenuRowKind, MenuThen, MenuTiles,
    SUBMENU_DELAY, SUBMENU_GRACE,
};
pub use menu_popup::{Menu, MenuPopup};
pub use menu_trigger::MenuTrigger;
pub use modal::Modal;
pub use number_input::{
    NumberDrag, NumberFaceHandle, NumberFieldHandle, NumberInput, NumberInputApi,
};
pub use on_paste::OnPaste;
pub use pan_zoom::{
    MAX_SCALE, MIN_SCALE, PanZoom, PanZoomApi, PanZoomHandle, PanZoomView, ZOOM_STEP,
};
pub use parting::{Parting, PartingGap, PartingItem};
pub use pointer_lock::{PointerLock, PointerLockHandle};
pub use popover::{Popover, PopoverApi, PopoverPanel, PopoverPopup, PopoverTrigger};
pub use popup_trigger::{PopupTrigger, PopupTriggerHandle};
pub use presence::{Modality, OverlayPresence, OverlaysWithin, use_modal, use_overlay_presence};
pub use press::Press;
pub use progress::{Progress, ProgressHandle};
pub use reorder::{Reorder, ReorderHandle, ReorderItem, ReorderItemHandle, ReorderMove};
pub use roving::{
    CompositeItem, CompositeItemApi, CompositeItemHandle, ItemContextMenu, ItemMenu, ItemMenus,
    Navigation, Roving, RovingFocus, RovingLayout, RovingOptions,
};
pub use scroll::{
    OverscrollHandle, Scroll, ScrollApi, ScrollHandle, ScrollMarker, ScrollOverscroll,
    ScrollViewport,
};
pub use scrollbar::{
    SCROLLBAR_FADE_OUT, SCROLLBAR_LINGER, ScrollThumb, Scrollbar, ScrollbarHandle,
};
pub use search_list::{SearchField, SearchList, SearchListApi, SearchRow, SearchRowHandle};
pub use select::{
    Select, SelectApi, SelectOption, SelectOptionHandle, SelectOptions, SelectPopup, SelectTrigger,
    SelectTriggerHandle,
};
pub use selectable::{
    COPY_KEY, SELECT_ALL_KEY, Selectable, SelectableState, SelectionMark, copy_selection,
};
pub use settle::{Settle, provide_settle, use_settle};
pub use sheet::{
    ModalSheet, ModalSheetBody, ModalSheetHandle, Sheet, SheetContent, SheetGrip, SheetGripHandle,
    SheetHandle, SheetPanel, SheetRoom,
};
pub use slider::{Slider, SliderApi, SliderHandle, SliderScale};
pub use table::{Table, TableCell, TableColumnHeader, TableRow, TableRowHeader};
pub use text_area::{
    CaretKind, Completion, CompletionMenu, CompletionRowHandle, Cursors, DocumentGeometry,
    LeafStyle, Margin, MarkerColumn, MarkerKind, PlainLine, Prose, ProseLine, QuoteBar,
    RemoteTextCursor, RowCaret, RowTable, ScrollAnchor, TextArea, TextAreaApi, TextAreaGeometry,
    TextAreaLayout, TextAreaScroll, TextAreaState, TextFold, TextGutter, TextInline, TextInvisible,
    TextLeaf, TextLine, TextMarker, TextRow, TextRuns, TextSelection, TextTone, TextWidget,
    WidgetHandle, search_emoji,
};
pub use text_input::{InputKind, TextInput, TextInputApi, TextInputHandle};
pub use text_menu::TextContextMenu;
pub use tile_grid::{TileDragOver, TileDrop, TileGrid, TileGridApi, TileHandle, TileItem};
pub use time_list::{
    TimeList, TimeListApi, TimeListHandle, TimeOption, TimeOptionHandle, grid_columns,
};
pub use toast::{
    TOAST_DURATION, TOAST_LIMIT, Toast, ToastAction, ToastHandle, ToastItem, ToastLog, Toasts,
    ToastsHandle,
};
pub use toggle::{Toggle, ToggleApi, ToggleHandle};
pub use toolbar::Toolbar;
pub use tooltip::{TOOLTIP_COOL_DOWN, TOOLTIP_DELAY, Tooltip, TooltipHandle};
pub use tree::{
    Tree, TreeApi, TreeDragOver, TreeDrop, TreeItem, TreeReveal, TreeRevealHandle, TreeRowArea,
    TreeRowEdit, TreeRowEditor, TreeRowHandle, TreeRowMenuButton, TreeRowTarget, TreeToggle,
    TreeToggleHandle,
};
pub use treemap::{
    TREEMAP_MOST_TILES, Treemap, TreemapHandle, TreemapItem, TreemapTile, TreemapTileHandle,
    TreemapTileKey,
};
pub use value_drag::{HeldValue, ValueDrag};
pub use window::{Window, WindowAnchor};

/// The wall clock now, read from the frame clock so tests can pin it.
pub(crate) fn now() -> be_lib_datetime::DateTime {
    be_lib_datetime::DateTime::from_unix(beui_view::reactive::wall_clock().as_secs() as i64)
}

/// Today's date on the wall clock.
pub(crate) fn today() -> be_lib_datetime::Date {
    now().date
}
