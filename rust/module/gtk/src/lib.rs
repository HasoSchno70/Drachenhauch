//! GTK 3 fuer Drachenhauch -- ein eigenes Modul (Schnittstelle 3,
//! docs/eigene-module.md). Entwurf, Messungen und was noch fehlt:
//! `docs/intern/entwurf-modul-gtk.md`; die Befehle: `README.md`.
//!
//! ```basic
//! IMPORT "gtk"
//! IF NOT GTK_INIT() THEN END
//! DIM f AS GTKWIDGET = GTK_WINDOW("Hallo", 320, 120)
//! DIM k AS GTKWIDGET = GTK_BUTTON("Klick")
//! GTK_ADD(f, k)
//! GTK_CONNECT(k, "clicked", "knopf")      ' Kennwort: an beiSignal
//! GTK_CONNECT(k, "clicked", geklickt)     ' Funktion: ruft geklickt(k)
//! GTK_SHOW(f)
//! FUNCTION geklickt(w AS GTKWIDGET) AS BOOLEAN
//!     PRINT GTK_GET_TEXT$(w)
//!     RETURN FALSE
//! END FUNCTION
//! FUNCTION beiSignal(tag AS STRING, signal AS STRING) AS BOOLEAN
//!     PRINT tag; " "; signal
//!     RETURN FALSE
//! END FUNCTION
//! GTK_MAIN(beiSignal)
//! ```
//!
//! **GTK wird erst zur Laufzeit geladen** (`libloading` und die Tafel unten),
//! nicht beim Bau gebunden: das Modul baut auf jedem Laeufer ohne GTK,
//! pkg-config oder Importbibliotheken, und fehlt GTK, sagt `GTK_INIT` das mit
//! einem Satz statt eines Ladefehlers des Betriebssystems.
//!
//! **Zwei Schleifen:**
//! - `GTK_MAIN(handler)` blockiert in `gtk_main`; jedes Signal ruft `handler`
//!   (tag$, signal$) ueber `DhApi::rufen` -- waehrend der Befehl laeuft.
//! - `GTK_ITERATE()` arbeitet ab, was ansteht, und kehrt zurueck; Signale
//!   werden Ereignisse (`MODULE_EVENT_NEXT("gtk")`, Art = Signal, Daten = tag).
//!   So laeuft GTK neben einer Schleife des Programms (auch neben SCREEN).
//!
//! **Kennwort oder Funktion:** `GTK_CONNECT` und `GTK_TIMEOUT` nehmen statt
//! des Kennworts auch eine Funktion. Das Modul haelt sie (Schnittstelle 3)
//! und ruft sie im Signal mit dem Widget als Handle -- in jeder der beiden
//! Schleifen und in jedem Befehl, in dem GTK ein Signal ausloest
//! (`GTK_SET_TEXT` -> "changed"). Darum stehen diese Befehle in `ruft_code!`.
//! Ein Widget hat genau ein Handle (`NUMMERN`): GTK_BUILDER_GET zweimal
//! liefert dasselbe, und der Rueckruf bekommt das Handle des Programms.
//!
//! Alles hier laeuft im Faden des Programms; GTK ist nicht fadenfest.

use drachenhauch_modul::{art, befehl, doku, modul, mit_ruf, ruft_code, typ, Fehler, Funktion, Melder, Ruf, Wert};
use libloading::Library;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

mod wecker;
mod puffer;
mod blattbild;
mod zeichnen;
mod ziehen;
mod kalender;
mod vorschlag;
mod dialog;
mod tabelle;
mod wahl;
mod kontext;
mod reiter;
mod fenster;
mod kleine;
mod leisten;
mod bilder;

type P = *mut c_void;
type GBool = c_int;
type GType = usize;

// ------------------------------------------------------------ die Bibliothek

/// Die Bibliotheken; sie bleiben bis zum Ende des Prozesses geladen (GTK
/// laesst sich nicht entladen).
struct Bibs {
    gtk: Library,
    gdk: Library,
    pixbuf: Library,
    gobject: Library,
    glib: Library,
    cairo: Library,
    pango: Library,
    pangocairo: Library,
}

macro_rules! tafel {
    ($($lib:ident $name:ident : $t:ty;)*) => {
        /// Die Funktionen von GTK, GDK, GObject und GLib, die das Modul ruft.
        /// Die Signaturen stehen von Hand da (die C-Schnittstelle von GTK 3
        /// aendert sich nicht mehr); ein Tippfehler im Namen faellt beim
        /// Laden auf.
        #[allow(non_snake_case)]
        struct Gtk { $($name: $t,)* }
        impl Gtk {
            unsafe fn aus(b: &Bibs) -> Result<Gtk, String> {
                Ok(Gtk { $($name: *b.$lib.get::<$t>(concat!(stringify!($name), "\0").as_bytes())
                    .map_err(|e| format!("{} fehlt in der GTK-Bibliothek ({})", stringify!($name), e))?,)* })
            }
        }
    };
}

type F0 = unsafe extern "C" fn() -> P;
type FP = unsafe extern "C" fn(P);
type FPP = unsafe extern "C" fn(P) -> P;
type FPs = unsafe extern "C" fn(P, *const c_char);
type FPg = unsafe extern "C" fn(P) -> *const c_char;
type FPb = unsafe extern "C" fn(P) -> GBool;
type FPsetb = unsafe extern "C" fn(P, GBool);
type FPi = unsafe extern "C" fn(P) -> c_int;
type FPseti = unsafe extern "C" fn(P, c_int);
type FPd = unsafe extern "C" fn(P) -> f64;
type FPsetd = unsafe extern "C" fn(P, f64);
type FT = unsafe extern "C" fn() -> GType;

tafel! {
    gtk gtk_init_check: unsafe extern "C" fn(*mut c_int, *mut c_void) -> GBool;
    gtk gtk_get_minor_version: unsafe extern "C" fn() -> c_uint;
    gtk gtk_get_micro_version: unsafe extern "C" fn() -> c_uint;
    // Typen
    gtk gtk_widget_get_type: FT;
    gtk gtk_container_get_type: FT;
    gtk gtk_bin_get_type: FT;
    gtk gtk_window_get_type: FT;
    gtk gtk_dialog_get_type: FT;
    gtk gtk_spin_button_get_type: FT;
    gtk gtk_entry_get_type: FT;
    gtk gtk_text_view_get_type: FT;
    gtk gtk_combo_box_text_get_type: FT;
    gtk gtk_toggle_button_get_type: FT;
    gtk gtk_button_get_type: FT;
    gtk gtk_label_get_type: FT;
    gtk gtk_range_get_type: FT;
    gtk gtk_progress_bar_get_type: FT;
    gtk gtk_box_get_type: FT;
    gtk gtk_grid_get_type: FT;
    gtk gtk_notebook_get_type: FT;
    gtk gtk_scrolled_window_get_type: FT;
    gtk gtk_frame_get_type: FT;
    gtk gtk_menu_bar_get_type: FT;
    gtk gtk_menu_get_type: FT;
    gtk gtk_menu_item_get_type: FT;
    gtk gtk_image_get_type: FT;
    gtk gtk_separator_get_type: FT;
    gtk gtk_check_menu_item_get_type: FT;
    gtk gtk_list_box_get_type: FT;
    gtk gtk_header_bar_get_type: FT;
    gtk gtk_menu_button_get_type: FT;
    gtk gtk_radio_button_get_type: FT;
    gtk gtk_calendar_get_type: FT;
    // Fenster und Behaelter
    gtk gtk_window_new: unsafe extern "C" fn(c_int) -> P;
    gtk gtk_window_set_title: FPs;
    gtk gtk_window_get_title: FPg;
    gtk gtk_window_set_default_size: unsafe extern "C" fn(P, c_int, c_int);
    gtk gtk_window_add_accel_group: unsafe extern "C" fn(P, P);
    gtk gtk_container_set_border_width: unsafe extern "C" fn(P, c_uint);
    gtk gtk_container_add: unsafe extern "C" fn(P, P);
    gtk gtk_bin_get_child: FPP;
    gtk gtk_box_new: unsafe extern "C" fn(c_int, c_int) -> P;
    gtk gtk_box_pack_start: unsafe extern "C" fn(P, P, GBool, GBool, c_uint);
    gtk gtk_grid_new: F0;
    gtk gtk_grid_attach: unsafe extern "C" fn(P, P, c_int, c_int, c_int, c_int);
    gtk gtk_grid_set_row_spacing: unsafe extern "C" fn(P, c_uint);
    gtk gtk_grid_set_column_spacing: unsafe extern "C" fn(P, c_uint);
    gtk gtk_notebook_new: F0;
    gtk gtk_notebook_append_page: unsafe extern "C" fn(P, P, P) -> c_int;
    gtk gtk_notebook_get_current_page: FPi;
    gtk gtk_notebook_set_current_page: FPseti;
    // Reiterwerk (reiter.rs)
    gtk gtk_notebook_get_n_pages: FPi;
    // kleine Widgets (kleine.rs)
    gtk gtk_expander_get_type: FT;
    gtk gtk_expander_new_with_mnemonic: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_expander_set_expanded: FPsetb;
    gtk gtk_expander_get_expanded: FPb;
    gtk gtk_expander_set_label: FPs;
    gtk gtk_expander_get_label: FPg;
    gtk gtk_switch_get_type: FT;
    gtk gtk_widget_set_valign: FPseti;
    gtk gtk_switch_new: F0;
    gtk gtk_switch_set_active: FPsetb;
    gtk gtk_switch_get_active: FPb;
    gtk gtk_spinner_get_type: FT;
    gtk gtk_spinner_new: F0;
    gtk gtk_spinner_start: FP;
    gtk gtk_spinner_stop: FP;
    gtk gtk_progress_bar_pulse: FP;
    gtk gtk_progress_bar_set_pulse_step: unsafe extern "C" fn(P, f64);
    gtk gtk_stack_get_type: FT;
    gtk gtk_stack_new: F0;
    gtk gtk_stack_add_titled: unsafe extern "C" fn(P, P, *const c_char, *const c_char);
    gtk gtk_stack_set_visible_child: unsafe extern "C" fn(P, P);
    gtk gtk_stack_get_visible_child: FPP;
    gtk gtk_stack_get_visible_child_name: FPg;
    gtk gtk_stack_get_child_by_name: unsafe extern "C" fn(P, *const c_char) -> P;
    gtk gtk_stack_set_transition_type: FPseti;
    gtk gtk_stack_switcher_new: F0;
    gtk gtk_stack_switcher_set_stack: unsafe extern "C" fn(P, P);
    // Werkzeug- und Statusleiste (leisten.rs)
    gtk gtk_toolbar_get_type: FT;
    gtk gtk_toolbar_new: F0;
    gtk gtk_toolbar_insert: unsafe extern "C" fn(P, P, c_int);
    gtk gtk_tool_item_get_type: FT;
    gtk gtk_tool_item_new: F0;
    gtk gtk_tool_item_set_expand: FPsetb;
    gtk gtk_widget_set_tooltip_text: FPs;
    gtk gtk_toolbar_get_n_items: FPi;
    gtk gtk_toolbar_get_item_index: unsafe extern "C" fn(P, P) -> c_int;
    gtk gtk_tool_button_get_type: FT;
    gtk gtk_tool_button_new: unsafe extern "C" fn(P, *const c_char) -> P;
    gtk gtk_tool_button_set_use_underline: FPsetb;
    gtk gtk_tool_button_set_icon_name: FPs;
    gtk gtk_tool_button_set_label: FPs;
    gtk gtk_tool_button_get_label: FPg;
    gtk gtk_separator_tool_item_new: F0;
    gtk gtk_statusbar_get_type: FT;
    gtk gtk_statusbar_new: F0;
    gtk gtk_statusbar_get_context_id: unsafe extern "C" fn(P, *const c_char) -> c_uint;
    gtk gtk_statusbar_push: unsafe extern "C" fn(P, c_uint, *const c_char) -> c_uint;
    gtk gtk_statusbar_pop: unsafe extern "C" fn(P, c_uint);
    gtk gtk_statusbar_remove_all: unsafe extern "C" fn(P, c_uint);
    gtk gtk_statusbar_get_message_area: FPP;
    // Bilder (bilder.rs)
    pixbuf gdk_pixbuf_new: unsafe extern "C" fn(c_int, GBool, c_int, c_int, c_int) -> P;
    pixbuf gdk_pixbuf_get_pixels: unsafe extern "C" fn(P) -> *mut u8;
    pixbuf gdk_pixbuf_get_rowstride: FPi;
    pixbuf gdk_pixbuf_scale_simple: unsafe extern "C" fn(P, c_int, c_int, c_int) -> P;
    gtk gtk_image_set_from_pixbuf: unsafe extern "C" fn(P, P);
    gtk gtk_image_get_pixbuf: FPP;
    gtk gtk_image_get_storage_type: FPi;
    gtk gtk_image_get_pixel_size: FPi;
    // Fenster (fenster.rs)
    gtk gtk_window_get_transient_for: FPP;
    gtk gtk_window_resize: unsafe extern "C" fn(P, c_int, c_int);
    gtk gtk_window_get_size: unsafe extern "C" fn(P, *mut c_int, *mut c_int);
    gtk gtk_window_move: unsafe extern "C" fn(P, c_int, c_int);
    gtk gtk_window_get_position: unsafe extern "C" fn(P, *mut c_int, *mut c_int);
    gtk gtk_window_maximize: FP;
    gtk gtk_window_unmaximize: FP;
    gtk gtk_window_is_maximized: FPb;
    gtk gtk_window_set_position: FPseti;
    gtk gtk_window_set_icon_from_file: unsafe extern "C" fn(P, *const c_char, *mut P) -> GBool;
    gtk gtk_window_set_icon_name: FPs;
    gtk gtk_window_set_icon: unsafe extern "C" fn(P, P);
    glib g_strdup: unsafe extern "C" fn(*const c_char) -> *mut c_char;
    gobject g_object_set_data_full: unsafe extern "C" fn(P, *const c_char, P, P);
    gtk gtk_notebook_get_nth_page: unsafe extern "C" fn(P, c_int) -> P;
    gtk gtk_notebook_remove_page: FPseti;
    gtk gtk_notebook_page_num: unsafe extern "C" fn(P, P) -> c_int;
    gtk gtk_notebook_get_tab_label: unsafe extern "C" fn(P, P) -> P;
    gtk gtk_notebook_set_tab_label: unsafe extern "C" fn(P, P, P);
    gtk gtk_notebook_set_tab_reorderable: unsafe extern "C" fn(P, P, GBool);
    gtk gtk_notebook_get_tab_reorderable: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_notebook_reorder_child: unsafe extern "C" fn(P, P, c_int);
    gtk gtk_button_new_from_icon_name: unsafe extern "C" fn(*const c_char, c_int) -> P;
    gtk gtk_button_set_relief: FPseti;
    gtk gtk_widget_set_focus_on_click: FPsetb;
    gtk gtk_scrolled_window_new: unsafe extern "C" fn(P, P) -> P;
    gtk gtk_frame_new: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_frame_set_label: FPs;
    gtk gtk_frame_get_label: FPg;
    gtk gtk_separator_new: unsafe extern "C" fn(c_int) -> P;
    // Widgets
    gtk gtk_button_new_with_mnemonic: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_button_set_label: FPs;
    gtk gtk_button_get_label: FPg;
    gtk gtk_button_clicked: FP;
    gtk gtk_check_button_new_with_mnemonic: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_radio_button_new_with_mnemonic: unsafe extern "C" fn(P, *const c_char) -> P;
    gtk gtk_radio_button_new_with_mnemonic_from_widget: unsafe extern "C" fn(P, *const c_char) -> P;
    gtk gtk_radio_button_get_group: FPP;
    // Kalender
    gtk gtk_calendar_new: F0;
    gtk gtk_calendar_get_date: unsafe extern "C" fn(P, *mut c_uint, *mut c_uint, *mut c_uint);
    gtk gtk_calendar_select_month: unsafe extern "C" fn(P, c_uint, c_uint);
    gtk gtk_calendar_select_day: unsafe extern "C" fn(P, c_uint);
    gtk gtk_calendar_mark_day: unsafe extern "C" fn(P, c_uint);
    gtk gtk_calendar_unmark_day: unsafe extern "C" fn(P, c_uint);
    gtk gtk_calendar_clear_marks: FP;
    gtk gtk_calendar_get_day_is_marked: unsafe extern "C" fn(P, c_uint) -> GBool;
    // Klappliste mit Eingabe, Vorschlaege (vorschlag.rs)
    gtk gtk_combo_box_text_new_with_entry: F0;
    gtk gtk_combo_box_get_has_entry: FPb;
    gtk gtk_entry_completion_new: F0;
    gtk gtk_entry_completion_set_model: unsafe extern "C" fn(P, P);
    gtk gtk_entry_completion_get_model: FPP;
    gtk gtk_entry_completion_set_text_column: FPseti;
    gtk gtk_entry_completion_set_match_func: unsafe extern "C" fn(P, P, P, P);
    gtk gtk_entry_set_completion: unsafe extern "C" fn(P, P);
    gtk gtk_entry_get_completion: FPP;
    gtk gtk_list_store_newv: unsafe extern "C" fn(c_int, *mut GType) -> P;
    gtk gtk_list_store_append: unsafe extern "C" fn(P, P);
    gtk gtk_list_store_set_value: unsafe extern "C" fn(P, P, c_int, P);
    gtk gtk_tree_model_get_value: unsafe extern "C" fn(P, P, c_int, P);
    gtk gtk_tree_model_get_iter_first: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_tree_model_iter_next: unsafe extern "C" fn(P, P) -> GBool;
    // Tabellen und Baeume (tabelle.rs)
    gtk gtk_tree_view_get_type: FT;
    // Farb- und Schriftwahl (wahl.rs)
    gtk gtk_color_chooser_get_type: FT;
    // Kontextmenue, Radio-Menuepunkte, Popover (kontext.rs)
    gtk gtk_menu_popup_at_pointer: unsafe extern "C" fn(P, P);
    gtk gtk_menu_popup_at_widget: unsafe extern "C" fn(P, P, c_int, c_int, P);
    gtk gtk_menu_attach_to_widget: unsafe extern "C" fn(P, P, P);
    gtk gtk_tree_view_get_bin_window: FPP;
    gtk gtk_tree_view_convert_widget_to_bin_window_coords: unsafe extern "C" fn(P, c_int, c_int, *mut c_int, *mut c_int);
    gtk gtk_tree_view_get_path_at_pos: unsafe extern "C" fn(P, c_int, c_int, *mut P, *mut P, *mut c_int, *mut c_int) -> GBool;
    gtk gtk_tree_selection_path_is_selected: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_tree_selection_select_path: unsafe extern "C" fn(P, P);
    gtk gtk_radio_menu_item_get_type: FT;
    gtk gtk_radio_menu_item_new_with_mnemonic_from_widget: unsafe extern "C" fn(P, *const c_char) -> P;
    gtk gtk_radio_menu_item_get_group: FPP;
    gtk gtk_popover_new: FPP;
    gtk gtk_font_chooser_get_type: FT;
    gtk gtk_color_button_new: F0;
    gtk gtk_font_button_new_with_font: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_color_chooser_get_rgba: unsafe extern "C" fn(P, P);
    gtk gtk_color_chooser_set_rgba: unsafe extern "C" fn(P, P);
    gtk gtk_color_chooser_set_use_alpha: FPsetb;
    gtk gtk_font_chooser_get_font: unsafe extern "C" fn(P) -> *mut c_char;
    gtk gtk_font_chooser_set_font: FPs;
    gtk gtk_color_chooser_dialog_new: unsafe extern "C" fn(*const c_char, P) -> P;
    gtk gtk_font_chooser_dialog_new: unsafe extern "C" fn(*const c_char, P) -> P;
    gtk gtk_tree_view_new_with_model: FPP;
    gtk gtk_tree_view_append_column: unsafe extern "C" fn(P, P) -> c_int;
    gtk gtk_tree_view_get_selection: FPP;
    gtk gtk_tree_view_set_show_expanders: FPsetb;
    gtk gtk_tree_view_expand_all: FP;
    gtk gtk_tree_view_collapse_all: FP;
    gtk gtk_tree_view_expand_to_path: unsafe extern "C" fn(P, P);
    gtk gtk_tree_view_collapse_row: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_tree_view_row_expanded: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_tree_view_scroll_to_cell: unsafe extern "C" fn(P, P, P, GBool, f32, f32);
    gtk gtk_tree_view_column_new: F0;
    gtk gtk_tree_view_column_set_title: FPs;
    gtk gtk_tree_view_column_pack_start: unsafe extern "C" fn(P, P, GBool);
    gtk gtk_tree_view_column_add_attribute: unsafe extern "C" fn(P, P, *const c_char, c_int);
    gtk gtk_tree_view_column_set_resizable: FPsetb;
    gtk gtk_tree_view_column_set_sort_column_id: FPseti;
    gtk gtk_cell_renderer_text_new: F0;
    gtk gtk_tree_store_newv: unsafe extern "C" fn(c_int, *mut GType) -> P;
    gtk gtk_tree_store_append: unsafe extern "C" fn(P, P, P);
    gtk gtk_tree_store_set_value: unsafe extern "C" fn(P, P, c_int, P);
    gtk gtk_tree_store_remove: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_tree_store_clear: FP;
    gtk gtk_tree_model_iter_children: unsafe extern "C" fn(P, P, P) -> GBool;
    gtk gtk_tree_model_iter_parent: unsafe extern "C" fn(P, P, P) -> GBool;
    gtk gtk_tree_model_get_path: unsafe extern "C" fn(P, P) -> P;
    gtk gtk_tree_model_get_iter_from_string: unsafe extern "C" fn(P, P, *const c_char) -> GBool;
    gtk gtk_tree_path_free: FP;
    gtk gtk_tree_path_up: FPb;
    gtk gtk_tree_path_get_depth: FPi;
    gtk gtk_tree_path_to_string: unsafe extern "C" fn(P) -> *mut c_char;
    gtk gtk_tree_selection_set_mode: FPseti;
    gtk gtk_tree_selection_get_mode: FPi;
    gtk gtk_tree_selection_select_iter: unsafe extern "C" fn(P, P);
    gtk gtk_tree_selection_unselect_iter: unsafe extern "C" fn(P, P);
    gtk gtk_tree_selection_unselect_all: FP;
    gtk gtk_tree_selection_selected_foreach: unsafe extern "C" fn(P, P, P);
    gtk gtk_tree_sortable_set_sort_func: unsafe extern "C" fn(P, c_int, P, P, P);
    gtk gtk_tree_sortable_set_sort_column_id: unsafe extern "C" fn(P, c_int, c_int);
    glib g_utf8_collate_key_for_filename: unsafe extern "C" fn(*const c_char, isize) -> *mut c_char;
    glib g_utf8_normalize: unsafe extern "C" fn(*const c_char, isize, c_int) -> *mut c_char;
    glib g_utf8_casefold: unsafe extern "C" fn(*const c_char, isize) -> *mut c_char;
    gobject g_signal_lookup: unsafe extern "C" fn(*const c_char, GType) -> c_uint;
    gobject g_signal_handlers_block_matched: unsafe extern "C" fn(P, c_int, c_uint, u32, P, P, P) -> c_uint;
    gobject g_signal_handlers_unblock_matched: unsafe extern "C" fn(P, c_int, c_uint, u32, P, P, P) -> c_uint;
    gtk gtk_toggle_button_get_active: FPb;
    gtk gtk_toggle_button_set_active: FPsetb;
    gtk gtk_entry_new: F0;
    gtk gtk_entry_set_text: FPs;
    gtk gtk_entry_get_text: FPg;
    gtk gtk_spin_button_new_with_range: unsafe extern "C" fn(f64, f64, f64) -> P;
    gtk gtk_spin_button_get_value: FPd;
    gtk gtk_spin_button_update: FP;
    gtk gtk_spin_button_set_value: FPsetd;
    gtk gtk_label_new: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_label_set_text: FPs;
    gtk gtk_label_get_text: FPg;
    gtk gtk_combo_box_text_new: F0;
    gtk gtk_combo_box_text_append_text: FPs;
    gtk gtk_combo_box_text_remove_all: FP;
    gtk gtk_combo_box_text_get_active_text: unsafe extern "C" fn(P) -> *mut c_char;
    gtk gtk_combo_box_get_active: FPi;
    gtk gtk_combo_box_set_active: FPseti;
    gtk gtk_text_view_new: F0;
    gtk gtk_text_view_get_buffer: FPP;
    gtk gtk_text_view_get_window_type: unsafe extern "C" fn(P, P) -> c_int;
    gtk gtk_text_view_window_to_buffer_coords: unsafe extern "C" fn(P, c_int, c_int, c_int, *mut c_int, *mut c_int);
    gtk gtk_text_view_get_iter_at_location: unsafe extern "C" fn(P, P, c_int, c_int) -> GBool;
    gtk gtk_get_current_event: F0;
    gdk gdk_event_get_coords: unsafe extern "C" fn(P, *mut f64, *mut f64) -> GBool;
    gdk gdk_event_get_window: FPP;
    gdk gdk_event_free: FP;
    gdk gdk_rgba_parse: unsafe extern "C" fn(P, *const c_char) -> GBool;
    gdk gdk_rgba_to_string: unsafe extern "C" fn(P) -> *mut c_char;
    gtk gtk_text_buffer_set_text: unsafe extern "C" fn(P, *const c_char, c_int);
    gtk gtk_text_buffer_get_bounds: unsafe extern "C" fn(P, P, P);
    gtk gtk_text_buffer_get_text: unsafe extern "C" fn(P, P, P, GBool) -> *mut c_char;
    gtk gtk_scale_new_with_range: unsafe extern "C" fn(c_int, f64, f64, f64) -> P;
    gtk gtk_range_get_value: FPd;
    gtk gtk_range_set_value: FPsetd;
    gtk gtk_progress_bar_new: F0;
    gtk gtk_progress_bar_get_fraction: FPd;
    gtk gtk_progress_bar_set_fraction: FPsetd;
    gtk gtk_progress_bar_set_text: FPs;
    gtk gtk_progress_bar_get_text: FPg;
    gtk gtk_progress_bar_set_show_text: FPsetb;
    gtk gtk_image_new_from_pixbuf: FPP;
    gtk gtk_image_new_from_icon_name: unsafe extern "C" fn(*const c_char, c_int) -> P;
    gtk gtk_button_set_image: unsafe extern "C" fn(P, P);
    gtk gtk_button_set_always_show_image: FPsetb;
    gtk gtk_toggle_button_new_with_mnemonic: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_icon_theme_get_default: F0;
    gtk gtk_icon_theme_append_search_path: FPs;
    // Textpuffer
    gtk gtk_text_buffer_get_iter_at_offset: unsafe extern "C" fn(P, P, c_int);
    gtk gtk_text_iter_get_offset: FPi;
    gtk gtk_text_iter_has_tag: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_text_buffer_get_insert: FPP;
    gtk gtk_text_buffer_get_iter_at_mark: unsafe extern "C" fn(P, P, P);
    gtk gtk_text_buffer_place_cursor: unsafe extern "C" fn(P, P);
    gtk gtk_text_buffer_select_range: unsafe extern "C" fn(P, P, P);
    gtk gtk_text_buffer_get_selection_bounds: unsafe extern "C" fn(P, P, P) -> GBool;
    gtk gtk_text_buffer_insert: unsafe extern "C" fn(P, P, *const c_char, c_int);
    gtk gtk_text_buffer_delete: unsafe extern "C" fn(P, P, P);
    gtk gtk_text_buffer_begin_user_action: FP;
    gtk gtk_text_buffer_end_user_action: FP;
    gtk gtk_text_buffer_get_char_count: FPi;
    gtk gtk_text_buffer_get_tag_table: FPP;
    gtk gtk_text_buffer_create_mark: unsafe extern "C" fn(P, *const c_char, P, GBool) -> P;
    gtk gtk_text_buffer_delete_mark: unsafe extern "C" fn(P, P);
    gtk gtk_text_tag_table_lookup: unsafe extern "C" fn(P, *const c_char) -> P;
    gtk gtk_text_tag_table_add: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_text_tag_new: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_text_buffer_apply_tag: unsafe extern "C" fn(P, P, P, P);
    gtk gtk_text_buffer_remove_tag: unsafe extern "C" fn(P, P, P, P);
    gtk gtk_text_buffer_remove_all_tags: unsafe extern "C" fn(P, P, P);
    gtk gtk_text_view_scroll_to_mark: unsafe extern "C" fn(P, P, f64, GBool, f64, f64);
    gtk gtk_text_view_scroll_mark_onscreen: unsafe extern "C" fn(P, P);
    // Bilder im Text (blattbild.rs)
    gtk gtk_text_view_get_line_yrange: unsafe extern "C" fn(P, P, *mut c_int, *mut c_int);
    gtk gtk_text_view_buffer_to_window_coords: unsafe extern "C" fn(P, c_int, c_int, c_int, *mut c_int, *mut c_int);
    gtk gtk_text_view_get_left_margin: FPi;
    gtk gtk_text_view_get_right_margin: FPi;
    gtk gtk_text_iter_set_line_offset: FPseti;
    gtk gtk_text_iter_forward_line: FPb;
    gtk gtk_text_tag_set_priority: FPseti;
    gtk gtk_text_tag_table_get_size: FPi;
    gtk gtk_text_tag_table_remove: unsafe extern "C" fn(P, P);
    gtk gtk_widget_get_scale_factor: FPi;
    gtk gtk_widget_get_mapped: FPb;
    gtk gtk_widget_queue_draw: FP;
    gtk gtk_container_check_resize: FP;
    gtk gtk_widget_draw: unsafe extern "C" fn(P, P);
    gdk gdk_window_create_similar_surface: unsafe extern "C" fn(P, c_int, c_int, c_int) -> P;
    gdk gdk_cairo_set_source_pixbuf: unsafe extern "C" fn(P, P, f64, f64);
    gdk gdk_pixbuf_get_from_surface: unsafe extern "C" fn(P, c_int, c_int, c_int, c_int) -> P;
    pixbuf gdk_pixbuf_new_from_file_at_scale: unsafe extern "C" fn(*const c_char, c_int, c_int, GBool, *mut P) -> P;
    pixbuf gdk_pixbuf_get_width: FPi;
    pixbuf gdk_pixbuf_savev: unsafe extern "C" fn(P, *const c_char, *const c_char, P, P, *mut P) -> GBool;
    cairo cairo_save: FP;
    cairo cairo_restore: FP;
    cairo cairo_translate: unsafe extern "C" fn(P, f64, f64);
    cairo cairo_scale: unsafe extern "C" fn(P, f64, f64);
    cairo cairo_rotate: unsafe extern "C" fn(P, f64);
    cairo cairo_paint: FP;
    cairo cairo_image_surface_create: unsafe extern "C" fn(c_int, c_int, c_int) -> P;
    cairo cairo_create: FPP;
    cairo cairo_destroy: FP;
    cairo cairo_surface_destroy: FP;
    // die Zeichenflaeche (zeichnen.rs)
    cairo cairo_clip: FP;
    cairo cairo_get_source: FPP;
    cairo cairo_pattern_set_filter: FPseti;
    cairo cairo_paint_with_alpha: FPsetd;
    cairo cairo_get_target: FPP;
    cairo cairo_surface_get_type: FPi;
    cairo cairo_surface_get_device_scale: unsafe extern "C" fn(P, *mut f64, *mut f64);
    cairo cairo_user_to_device_distance: unsafe extern "C" fn(P, *mut f64, *mut f64);
    pixbuf gdk_pixbuf_get_height: FPi;
    pixbuf gdk_pixbuf_get_file_info: unsafe extern "C" fn(*const c_char, *mut c_int, *mut c_int) -> P;
    pixbuf gdk_pixbuf_apply_embedded_orientation: FPP;
    gtk gtk_drawing_area_new: F0;
    gtk gtk_drawing_area_get_type: FT;
    gtk gtk_widget_add_events: FPseti;
    gtk gtk_widget_set_can_focus: FPsetb;
    gtk gtk_widget_grab_focus: FP;
    gtk gtk_widget_get_has_window: FPb;
    gtk gtk_widget_event: unsafe extern "C" fn(P, P) -> GBool;
    gdk gdk_pango_context_get: F0;
    gdk gdk_display_get_default: F0;
    gdk gdk_display_get_default_seat: FPP;
    gdk gdk_seat_get_pointer: FPP;
    gdk gdk_seat_get_keyboard: FPP;
    gdk gdk_keymap_get_for_display: FPP;
    gdk gdk_keymap_get_entries_for_keyval: unsafe extern "C" fn(P, c_uint, *mut P, *mut c_int) -> GBool;
    gdk gdk_cursor_new_from_name: unsafe extern "C" fn(P, *const c_char) -> P;
    gdk gdk_window_set_cursor: unsafe extern "C" fn(P, P);
    gdk gdk_window_get_position: unsafe extern "C" fn(P, *mut c_int, *mut c_int);
    gdk gdk_window_get_parent: FPP;
    gdk gdk_event_new: unsafe extern "C" fn(c_int) -> P;
    gdk gdk_event_set_device: unsafe extern "C" fn(P, P);
    gdk gdk_event_get_button: unsafe extern "C" fn(P, *mut c_uint) -> GBool;
    gdk gdk_event_get_click_count: unsafe extern "C" fn(P, *mut c_uint) -> GBool;
    gdk gdk_event_get_state: unsafe extern "C" fn(P, *mut c_uint) -> GBool;
    gdk gdk_event_get_keyval: unsafe extern "C" fn(P, *mut c_uint) -> GBool;
    gdk gdk_event_get_scroll_direction: unsafe extern "C" fn(P, *mut c_int) -> GBool;
    gdk gdk_event_get_scroll_deltas: unsafe extern "C" fn(P, *mut f64, *mut f64) -> GBool;
    gdk gdk_keyval_name: unsafe extern "C" fn(c_uint) -> *const c_char;
    gobject g_signal_emit_by_name: unsafe extern "C" fn(P, *const c_char, ...);
    cairo cairo_new_path: FP;
    cairo cairo_close_path: FP;
    cairo cairo_move_to: unsafe extern "C" fn(P, f64, f64);
    cairo cairo_line_to: unsafe extern "C" fn(P, f64, f64);
    cairo cairo_curve_to: unsafe extern "C" fn(P, f64, f64, f64, f64, f64, f64);
    cairo cairo_arc: unsafe extern "C" fn(P, f64, f64, f64, f64, f64);
    cairo cairo_rectangle: unsafe extern "C" fn(P, f64, f64, f64, f64);
    cairo cairo_stroke: FP;
    cairo cairo_fill: FP;
    cairo cairo_set_source_rgba: unsafe extern "C" fn(P, f64, f64, f64, f64);
    cairo cairo_set_line_width: FPsetd;
    cairo cairo_set_line_cap: FPseti;
    cairo cairo_set_line_join: FPseti;
    cairo cairo_set_dash: unsafe extern "C" fn(P, *const f64, c_int, f64);
    cairo cairo_surface_finish: FP;
    cairo cairo_pdf_surface_create_for_stream: unsafe extern "C" fn(P, P, f64, f64) -> P;
    cairo cairo_svg_surface_create_for_stream: unsafe extern "C" fn(P, P, f64, f64) -> P;
    pango pango_layout_new: FPP;
    pango pango_layout_set_text: unsafe extern "C" fn(P, *const c_char, c_int);
    pango pango_layout_set_font_description: unsafe extern "C" fn(P, P);
    pango pango_layout_set_width: FPseti;
    pango pango_layout_set_height: FPseti;
    pango pango_layout_set_wrap: FPseti;
    pango pango_layout_set_ellipsize: FPseti;
    pango pango_layout_set_alignment: FPseti;
    pango pango_layout_get_size: unsafe extern "C" fn(P, *mut c_int, *mut c_int);
    pango pango_font_description_from_string: unsafe extern "C" fn(*const c_char) -> P;
    pango pango_font_description_free: FP;
    pangocairo pango_cairo_update_layout: unsafe extern "C" fn(P, P);
    pangocairo pango_cairo_show_layout: unsafe extern "C" fn(P, P);
    // Liste, Kopfleiste, Menueknopf, Teiler, Aufklapper
    gtk gtk_list_box_new: F0;
    gtk gtk_list_box_get_selected_row: FPP;
    gtk gtk_list_box_row_get_index: FPi;
    gtk gtk_list_box_get_row_at_index: unsafe extern "C" fn(P, c_int) -> P;
    gtk gtk_list_box_select_row: unsafe extern "C" fn(P, P);
    gtk gtk_list_box_unselect_all: FP;
    gtk gtk_list_box_get_row_at_y: unsafe extern "C" fn(P, c_int) -> P;
    gtk gtk_list_box_row_is_selected: FPb;
    gtk gtk_container_get_children: FPP;
    gtk gtk_header_bar_new: F0;
    gtk gtk_header_bar_set_title: FPs;
    gtk gtk_header_bar_get_title: FPg;
    gtk gtk_header_bar_set_subtitle: FPs;
    gtk gtk_header_bar_set_show_close_button: FPsetb;
    gtk gtk_header_bar_pack_start: unsafe extern "C" fn(P, P);
    gtk gtk_header_bar_pack_end: unsafe extern "C" fn(P, P);
    gtk gtk_window_set_titlebar: unsafe extern "C" fn(P, P);
    gtk gtk_window_fullscreen: FP;
    gtk gtk_window_unfullscreen: FP;
    gtk gtk_menu_button_new: F0;
    gtk gtk_menu_button_set_popup: unsafe extern "C" fn(P, P);
    gtk gtk_paned_new: unsafe extern "C" fn(c_int) -> P;
    gtk gtk_revealer_new: F0;
    gtk gtk_settings_get_default: F0;
    // Menues
    gtk gtk_menu_bar_new: F0;
    gtk gtk_menu_new: F0;
    gtk gtk_menu_item_new_with_mnemonic: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_menu_item_set_submenu: unsafe extern "C" fn(P, P);
    gtk gtk_menu_item_set_label: FPs;
    gtk gtk_menu_item_get_label: FPg;
    gtk gtk_separator_menu_item_new: F0;
    gtk gtk_check_menu_item_new_with_mnemonic: unsafe extern "C" fn(*const c_char) -> P;
    gtk gtk_check_menu_item_get_active: FPb;
    gtk gtk_check_menu_item_set_active: FPsetb;
    gtk gtk_menu_shell_append: unsafe extern "C" fn(P, P);
    gtk gtk_menu_shell_insert: unsafe extern "C" fn(P, P, c_int);
    gtk gtk_accel_group_new: F0;
    gtk gtk_accel_group_connect: unsafe extern "C" fn(P, c_uint, c_uint, c_uint, P);
    gtk gtk_accel_group_disconnect: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_accel_groups_activate: unsafe extern "C" fn(P, c_uint, c_uint) -> GBool;
    gobject g_cclosure_new: unsafe extern "C" fn(P, P, P) -> P;
    gtk gtk_accelerator_parse: unsafe extern "C" fn(*const c_char, *mut c_uint, *mut c_uint);
    gtk gtk_widget_add_accelerator: unsafe extern "C" fn(P, *const c_char, P, c_uint, c_uint, c_int);
    gtk gtk_widget_is_sensitive: unsafe extern "C" fn(P) -> GBool;
    // allgemein
    gtk gtk_widget_show_all: FP;
    gtk gtk_widget_destroy: FP;
    gtk gtk_widget_get_allocated_width: FPi;
    gtk gtk_widget_get_allocated_height: FPi;
    gtk gtk_widget_get_style_context: FPP;
    gtk gtk_style_context_add_class: FPs;
    gtk gtk_style_context_remove_class: FPs;
    gtk gtk_style_context_add_provider_for_screen: unsafe extern "C" fn(P, P, c_uint);
    gtk gtk_css_provider_new: F0;
    gtk gtk_css_provider_load_from_data: unsafe extern "C" fn(P, *const c_char, isize, *mut P) -> GBool;
    gtk gtk_style_context_remove_provider_for_screen: unsafe extern "C" fn(P, P);
    // Schleife
    gtk gtk_main: unsafe extern "C" fn();
    gtk gtk_main_quit: unsafe extern "C" fn();
    gtk gtk_main_level: unsafe extern "C" fn() -> c_uint;
    gtk gtk_events_pending: unsafe extern "C" fn() -> GBool;
    gtk gtk_main_iteration_do: unsafe extern "C" fn(GBool) -> GBool;
    // Dialoge
    gtk gtk_message_dialog_new: unsafe extern "C" fn(P, c_int, c_int, c_int, *const c_char, ...) -> P;
    gtk gtk_dialog_run: FPi;
    // eigene Dialoge (dialog.rs)
    gtk gtk_dialog_new: F0;
    gtk gtk_dialog_get_content_area: FPP;
    gtk gtk_dialog_add_button: unsafe extern "C" fn(P, *const c_char, c_int) -> P;
    gtk gtk_dialog_set_default_response: FPseti;
    gtk gtk_dialog_response: FPseti;
    gtk gtk_window_set_transient_for: unsafe extern "C" fn(P, P);
    gtk gtk_window_set_modal: FPsetb;
    gtk gtk_window_set_destroy_with_parent: FPsetb;
    gtk gtk_box_set_spacing: FPseti;
    gtk gtk_widget_hide: FP;
    gtk gtk_entry_set_activates_default: FPsetb;
    gtk gtk_label_set_xalign: unsafe extern "C" fn(P, f32);
    glib g_dgettext: unsafe extern "C" fn(*const c_char, *const c_char) -> *const c_char;
    gtk gtk_file_chooser_native_new: unsafe extern "C" fn(*const c_char, P, c_int, *const c_char, *const c_char) -> P;
    gtk gtk_native_dialog_run: FPi;
    gtk gtk_file_chooser_set_current_name: FPs;
    gtk gtk_file_chooser_set_current_folder: unsafe extern "C" fn(P, *const c_char) -> GBool;
    gtk gtk_file_chooser_set_do_overwrite_confirmation: FPsetb;
    gtk gtk_file_chooser_add_filter: unsafe extern "C" fn(P, P);
    gtk gtk_file_filter_new: F0;
    gtk gtk_file_chooser_set_select_multiple: FPsetb;
    gtk gtk_file_chooser_get_filenames: FPP;
    glib g_slist_free: FP;
    gtk gtk_file_filter_set_name: FPs;
    gtk gtk_file_filter_add_pattern: FPs;
    // Builder
    gtk gtk_builder_new: F0;
    gtk gtk_builder_add_from_string: unsafe extern "C" fn(P, *const c_char, isize, *mut P) -> c_uint;
    gtk gtk_builder_add_from_file: unsafe extern "C" fn(P, *const c_char, *mut P) -> c_uint;
    gtk gtk_builder_get_object: unsafe extern "C" fn(P, *const c_char) -> P;
    gtk gtk_builder_connect_signals_full: unsafe extern "C" fn(P, P, P);
    gdk gdk_screen_get_default: F0;
    pixbuf gdk_pixbuf_new_from_file: unsafe extern "C" fn(*const c_char, *mut P) -> P;
    // GObject
    gobject g_signal_connect_data: unsafe extern "C" fn(P, *const c_char, P, P, P, c_int) -> c_ulong;
    gobject g_signal_parse_name: unsafe extern "C" fn(*const c_char, GType, *mut c_uint, *mut u32, GBool) -> GBool;
    gobject g_object_ref_sink: FPP;
    gobject g_value_set_object: unsafe extern "C" fn(P, P);
    gobject g_value_set_boxed: unsafe extern "C" fn(P, P);
    gobject g_value_get_boxed: FPP;
    gobject g_object_unref: FP;
    gobject g_object_get_data: unsafe extern "C" fn(P, *const c_char) -> P;
    gobject g_object_set_data: unsafe extern "C" fn(P, *const c_char, P);
    gobject g_object_class_find_property: unsafe extern "C" fn(P, *const c_char) -> P;
    gobject g_object_set_property: unsafe extern "C" fn(P, *const c_char, P);
    gobject g_object_get_property: unsafe extern "C" fn(P, *const c_char, P);
    gobject g_type_is_a: unsafe extern "C" fn(GType, GType) -> GBool;
    gobject g_type_fundamental: unsafe extern "C" fn(GType) -> GType;
    gobject g_type_name: unsafe extern "C" fn(GType) -> *const c_char;
    gobject g_type_class_ref: unsafe extern "C" fn(GType) -> P;
    gobject g_type_class_unref: FP;
    gobject g_enum_get_value: unsafe extern "C" fn(P, c_int) -> P;
    gobject g_enum_get_value_by_nick: unsafe extern "C" fn(P, *const c_char) -> P;
    gobject g_enum_get_value_by_name: unsafe extern "C" fn(P, *const c_char) -> P;
    gobject g_flags_get_value_by_nick: unsafe extern "C" fn(P, *const c_char) -> P;
    gobject g_value_init: unsafe extern "C" fn(P, GType) -> P;
    gobject g_value_unset: FP;
    gobject g_value_set_boolean: FPsetb;
    gobject g_value_get_boolean: FPb;
    gobject g_value_set_int: FPseti;
    gobject g_value_get_int: FPi;
    gobject g_value_set_uint: unsafe extern "C" fn(P, c_uint);
    gobject g_value_get_uint: unsafe extern "C" fn(P) -> c_uint;
    gobject g_value_set_long: unsafe extern "C" fn(P, c_long);
    gobject g_value_get_long: unsafe extern "C" fn(P) -> c_long;
    gobject g_value_set_ulong: unsafe extern "C" fn(P, c_ulong);
    gobject g_value_get_ulong: unsafe extern "C" fn(P) -> c_ulong;
    gobject g_value_set_int64: unsafe extern "C" fn(P, i64);
    gobject g_value_get_int64: unsafe extern "C" fn(P) -> i64;
    gobject g_value_set_uint64: unsafe extern "C" fn(P, u64);
    gobject g_value_get_uint64: unsafe extern "C" fn(P) -> u64;
    gobject g_value_set_float: unsafe extern "C" fn(P, f32);
    gobject g_value_get_float: unsafe extern "C" fn(P) -> f32;
    gobject g_value_set_double: FPsetd;
    gobject g_value_get_double: FPd;
    gobject g_value_set_string: FPs;
    gobject g_value_get_string: FPg;
    gobject g_value_set_enum: FPseti;
    gobject g_value_get_enum: FPi;
    gobject g_value_set_flags: unsafe extern "C" fn(P, c_uint);
    gobject g_value_get_flags: unsafe extern "C" fn(P) -> c_uint;
    // GLib
    glib g_timeout_add: unsafe extern "C" fn(c_uint, P, P) -> c_uint;
    glib g_idle_add: unsafe extern "C" fn(P, P) -> c_uint;
    // Ziehen und Ablegen, Rollen (ziehen.rs)
    gobject g_object_ref: FPP;
    gtk gtk_drag_source_set: unsafe extern "C" fn(P, c_uint, P, c_int, c_int);
    gtk gtk_drag_source_unset: FP;
    gtk gtk_drag_dest_set: unsafe extern "C" fn(P, c_int, P, c_int, c_int);
    gtk gtk_drag_dest_unset: FP;
    gtk gtk_drag_finish: unsafe extern "C" fn(P, GBool, GBool, c_uint);
    gtk gtk_drag_set_icon_pixbuf: unsafe extern "C" fn(P, P, c_int, c_int);
    gtk gtk_widget_get_window: FPP;
    gtk gtk_widget_get_parent: FPP;
    gtk gtk_widget_get_allocation: unsafe extern "C" fn(P, P);
    gtk gtk_widget_get_pointer: unsafe extern "C" fn(P, *mut c_int, *mut c_int);
    gtk gtk_widget_get_ancestor: unsafe extern "C" fn(P, GType) -> P;
    gtk gtk_widget_translate_coordinates: unsafe extern "C" fn(P, P, c_int, c_int, *mut c_int, *mut c_int) -> GBool;
    gdk gdk_pixbuf_get_from_window: unsafe extern "C" fn(P, c_int, c_int, c_int, c_int) -> P;
    gtk gtk_scrolled_window_get_hadjustment: FPP;
    gtk gtk_scrolled_window_get_vadjustment: FPP;
    gtk gtk_adjustment_get_value: FPd;
    gtk gtk_adjustment_set_value: FPsetd;
    gtk gtk_adjustment_clamp_page: unsafe extern "C" fn(P, f64, f64);
    gtk gtk_container_remove: unsafe extern "C" fn(P, P);
    // Dateien von aussen ablegen (ziehen.rs)
    gdk gdk_atom_intern: unsafe extern "C" fn(*const c_char, GBool) -> P;
    gdk gdk_drag_status: unsafe extern "C" fn(P, c_int, c_uint);
    gtk gtk_drag_dest_find_target: unsafe extern "C" fn(P, P, P) -> P;
    gtk gtk_drag_get_data: unsafe extern "C" fn(P, P, P, c_uint);
    gtk gtk_drag_dest_get_target_list: FPP;
    gtk gtk_drag_get_source_widget: FPP;
    gdk gdk_keymap_get_modifier_state: FPi;
    gtk gtk_text_buffer_insert_range: unsafe extern "C" fn(P, P, P, P);
    gtk gtk_target_list_find: unsafe extern "C" fn(P, P, *mut c_uint) -> GBool;
    gtk gtk_target_list_add: unsafe extern "C" fn(P, P, c_uint, c_uint);
    gtk gtk_target_list_remove: unsafe extern "C" fn(P, P);
    gobject g_signal_stop_emission_by_name: FPs;
    gtk gtk_selection_data_get_uris: unsafe extern "C" fn(P) -> *mut *mut c_char;
    glib g_strfreev: unsafe extern "C" fn(*mut *mut c_char);
    glib g_filename_from_uri: unsafe extern "C" fn(*const c_char, *mut *mut c_char, *mut P) -> *mut c_char;
    glib g_filename_to_uri: unsafe extern "C" fn(*const c_char, *const c_char, *mut P) -> *mut c_char;
    // fuer den Wecker (wecker.rs)
    glib g_main_context_default: F0;
    glib g_main_context_acquire: FPb;
    glib g_main_context_release: FP;
    glib g_main_context_prepare: unsafe extern "C" fn(P, *mut c_int) -> GBool;
    glib g_main_context_query: unsafe extern "C" fn(P, c_int, *mut c_int, *mut wecker::GPollFD, c_int) -> c_int;
    glib g_main_context_check: unsafe extern "C" fn(P, c_int, *mut wecker::GPollFD, c_int) -> GBool;
    glib g_main_context_dispatch: FP;
    glib g_free: FP;
    glib g_list_free: FP;
    glib g_error_free: FP;
}

/// Die GTypes, nach denen das Modul die Art eines Widgets bestimmt.
struct Typen {
    widget: GType, container: GType, bin: GType, window: GType, dialog: GType,
    spin: GType, entry: GType, textview: GType, combo: GType, toggle: GType,
    button: GType, label: GType, range: GType, progress: GType, kiste: GType,
    grid: GType, notebook: GType, scrolled: GType, frame: GType, menubar: GType,
    menu: GType, menuitem: GType, image: GType, separator: GType,
    checkmenuitem: GType, liste: GType, kopfleiste: GType, menueknopf: GType,
    radio: GType, kalender: GType, tabelle: GType,
}

static GTK: OnceLock<Gtk> = OnceLock::new();
static TYPEN: OnceLock<Typen> = OnceLock::new();
static BIBS: OnceLock<Bibs> = OnceLock::new();
static MELDER: OnceLock<Melder> = OnceLock::new();
/// Die Kuerzelgruppe aller Fenster (`GTK_MENU_ITEM(..., shortcut)`), als Zahl
/// gehalten, damit sie in ein `static` passt.
static KUERZEL: OnceLock<usize> = OnceLock::new();

/// Die Namen der Bibliotheken auf diesem System, in der Reihenfolge von
/// `Bibs`.
fn namen() -> [&'static str; 8] {
    if cfg!(windows) {
        ["libgtk-3-0.dll", "libgdk-3-0.dll", "libgdk_pixbuf-2.0-0.dll", "libgobject-2.0-0.dll", "libglib-2.0-0.dll", "libcairo-2.dll",
         "libpango-1.0-0.dll", "libpangocairo-1.0-0.dll"]
    } else if cfg!(target_os = "macos") {
        ["libgtk-3.0.dylib", "libgdk-3.0.dylib", "libgdk_pixbuf-2.0.0.dylib", "libgobject-2.0.0.dylib", "libglib-2.0.0.dylib", "libcairo.2.dylib",
         "libpango-1.0.0.dylib", "libpangocairo-1.0.0.dylib"]
    } else {
        ["libgtk-3.so.0", "libgdk-3.so.0", "libgdk_pixbuf-2.0.so.0", "libgobject-2.0.so.0", "libglib-2.0.so.0", "libcairo.so.2",
         "libpango-1.0.so.0", "libpangocairo-1.0.so.0"]
    }
}

/// Ein Pfad ohne das `\\?\` davor, mit dem die Laufzeit das Modul laedt.
/// Dahinter nimmt Windows einen Pfad woertlich, auch den Schraegstrich -- und
/// GTK 3 setzt seine Pfade gemischt zusammen (`Adwaita\symbolic/actions`):
/// aus einem so geladenen GTK findet es kein einziges Sinnbild.
#[cfg(windows)]
fn ohne_langform(p: PathBuf) -> PathBuf {
    let t = p.to_string_lossy();
    if let Some(netz) = t.strip_prefix(r"\\?\UNC\") { return format!(r"\\{netz}").into(); }
    match t.strip_prefix(r"\\?\") {
        Some(kurz) => kurz.into(),
        None => p,
    }
}

/// Der Ordner, in dem diese Bibliothek (das Modul) liegt.
#[cfg(windows)]
fn eigener_ordner() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleExW(flags: u32, adresse: *const u16, modul: *mut P) -> i32;
        fn GetModuleFileNameW(modul: P, puffer: *mut u16, n: u32) -> u32;
    }
    const AUS_ADRESSE: u32 = 0x4;
    const OHNE_ZAEHLER: u32 = 0x2;
    let mut h: P = std::ptr::null_mut();
    unsafe {
        if GetModuleHandleExW(AUS_ADRESSE | OHNE_ZAEHLER, eigener_ordner as *const () as *const u16, &mut h) == 0 {
            return None;
        }
        let mut puffer = vec![0u16; 32768];
        let n = GetModuleFileNameW(h, puffer.as_mut_ptr(), puffer.len() as u32) as usize;
        if n == 0 { return None; }
        ohne_langform(PathBuf::from(std::ffi::OsString::from_wide(&puffer[..n]))).parent().map(Path::to_path_buf)
    }
}

#[cfg(unix)]
fn eigener_ordner() -> Option<PathBuf> {
    #[repr(C)]
    struct DlInfo { fname: *const c_char, fbase: P, sname: *const c_char, saddr: P }
    extern "C" { fn dladdr(adresse: *const c_void, info: *mut DlInfo) -> c_int; }
    let mut i = DlInfo { fname: std::ptr::null(), fbase: std::ptr::null_mut(), sname: std::ptr::null(), saddr: std::ptr::null_mut() };
    unsafe {
        if dladdr(eigener_ordner as *const () as *const c_void, &mut i) == 0 || i.fname.is_null() { return None; }
        let p = PathBuf::from(CStr::from_ptr(i.fname).to_string_lossy().into_owned());
        p.parent().map(Path::to_path_buf)
    }
}

/// Wo GTK gesucht wird. Nennt das Programm einen Ordner (`GTK_INIT(pfad)`)
/// oder die Umgebung (`DHRT_GTK_PATH`), nur dort. Sonst neben dem Modul
/// (`gtk3/bin`, `gtk3` -- dort liegt eine mitgegebene Laufzeit, die
/// Beilage aus `paket.json`; liegt das Modul im Unterordner seines Systems,
/// auch eine Stufe hoeher, neben der paket.json), dann im Suchweg des
/// Systems, unter macOS zuletzt in Homebrew.
fn ordner(pfad: &str) -> Vec<Option<PathBuf>> {
    if !pfad.is_empty() { return vec![Some(pfad.into())]; }
    if let Ok(p) = std::env::var("DHRT_GTK_PATH") {
        if !p.is_empty() { return vec![Some(p.into())]; }
    }
    let mut v = Vec::new();
    if let Some(d) = eigener_ordner() {
        let system = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
        let oben = d.parent().filter(|_| d.file_name().map(|n| n.to_string_lossy() == system).unwrap_or(false))
            .map(Path::to_path_buf);
        for o in std::iter::once(d).chain(oben) {
            v.push(Some(o.join("gtk3").join("bin")));
            v.push(Some(o.join("gtk3")));
        }
    }
    v.push(None);
    if cfg!(target_os = "macos") {
        v.push(Some("/opt/homebrew/lib".into()));
        v.push(Some("/usr/local/lib".into()));
    }
    v
}

unsafe fn eine_laden(o: &Option<PathBuf>, name: &str) -> Result<Library, libloading::Error> {
    match o {
        None => Library::new(name),
        Some(d) => {
            let p = d.join(name);
            #[cfg(windows)]
            {
                // Die DLLs, von denen GTK abhaengt, liegen daneben -- mit
                // diesem Schalter sucht Windows sie im Ordner der Datei.
                // Spaeter laedt GTK selbst nach (die Bildlader aus
                // lib/gdk-pixbuf-2.0, etwa fuer die SVG-Sinnbilder), und
                // deren DLLs liegen wieder hier: ohne den Ordner im Suchweg
                // bricht GTK beim ersten Kaestchen den Prozess ab.
                use libloading::os::windows::{Library as W, LOAD_WITH_ALTERED_SEARCH_PATH};
                #[link(name = "kernel32")]
                extern "system" { fn SetDllDirectoryW(ordner: *const u16) -> i32; }
                use std::os::windows::ffi::OsStrExt;
                let breit: Vec<u16> = d.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
                SetDllDirectoryW(breit.as_ptr());
                W::load_with_flags(&p, LOAD_WITH_ALTERED_SEARCH_PATH).map(Library::from)
            }
            #[cfg(not(windows))]
            { Library::new(&p) }
        }
    }
}

fn bibs_laden(pfad: &str) -> Result<Bibs, String> {
    let n = namen();
    let mut versucht = Vec::new();
    for ort in ordner(pfad) {
        if let Some(d) = &ort { if !d.join(n[0]).is_file() { versucht.push(d.display().to_string()); continue; } }
        unsafe {
            match eine_laden(&ort, n[0]) {
                Ok(gtk) => {
                    let mut rest = Vec::new();
                    for name in &n[1..] {
                        rest.push(eine_laden(&ort, name).map_err(|e| format!("{} ({})", name, e))?);
                    }
                    let mut r = rest.into_iter();
                    let mut n = || r.next().unwrap();
                    return Ok(Bibs { gtk, gdk: n(), pixbuf: n(), gobject: n(), glib: n(), cairo: n(), pango: n(), pangocairo: n() });
                }
                Err(_) => versucht.push(match &ort { Some(d) => d.display().to_string(), None => "Suchweg des Systems".into() }),
            }
        }
    }
    Err(format!("GTK 3 nicht gefunden ({} in: {}) -- unter Linux das Paket libgtk-3-0, unter macOS brew install gtk+3, \
                 unter Windows ein Ordner mit {} und ihren DLLs als GTK_INIT(pfad) oder DHRT_GTK_PATH",
                n[0], versucht.join(", "), n[0]))
}

fn gtk(r: &Ruf) -> Result<&'static Gtk, Fehler> {
    GTK.get().ok_or_else(|| r.fehler("GTK ist nicht bereit -- erst GTK_INIT() rufen"))
}

fn typen() -> &'static Typen { TYPEN.get().expect("GTK_INIT vor jedem Widget") }

// ------------------------------------------------------------ Hilfen

fn c_text(r: &Ruf, t: &str) -> Result<CString, Fehler> {
    CString::new(t).map_err(|_| r.fehler("der Text enthaelt ein Nullzeichen"))
}

unsafe fn aus_c(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
}

/// Ein Text, den GTK neu angelegt hat: lesen und mit `g_free` freigeben.
unsafe fn aus_c_frei(g: &Gtk, p: *mut c_char) -> String {
    let t = aus_c(p);
    if !p.is_null() { (g.g_free)(p as P) }
    t
}

/// Die Meldung eines `GError` (und ihn freigeben).
unsafe fn gerror(g: &Gtk, e: P) -> String {
    if e.is_null() { return "unbekannter Fehler".into(); }
    // struct GError { GQuark domain; gint code; gchar *message; }
    let t = aus_c(*((e as *const u8).add(8) as *const *const c_char));
    (g.g_error_free)(e);
    t
}

/// Der GType eines Objekts (`G_OBJECT_TYPE`: das erste Feld der Klasse, auf
/// die das erste Feld des Objekts zeigt).
unsafe fn typ_von(p: P) -> GType { **(p as *const *const GType) }

unsafe fn ist(g: &Gtk, p: P, t: GType) -> bool { (g.g_type_is_a)(typ_von(p), t) != 0 }

unsafe fn typname(g: &Gtk, t: GType) -> String { aus_c((g.g_type_name)(t)) }

// ------------------------------------------------------------ Widgets

/// Was das Modul mit einem Widget anfangen kann -- bestimmt aus seinem
/// GType, damit Widgets aus einer Oberflaechendatei genauso gehen wie
/// selbst angelegte.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Art {
    Fenster, Drehfeld, Feld, Textbereich, Klappliste, Kaestchen, Knopf, Beschriftung,
    Regler, Fortschritt, Kiste, Raster, Reiter, Rollbar, Rahmen, Menueleiste, Menue,
    Menuepunkt, Bild, Trenner, Liste, Kopfleiste, Kalender, Tabelle, Behaelter, Widget,
}

impl Art {
    /// Der Name fuer Meldungen.
    fn name(self) -> &'static str {
        match self {
            Art::Fenster => "ein Fenster", Art::Drehfeld => "ein Drehfeld", Art::Feld => "ein Eingabefeld",
            Art::Textbereich => "ein Textbereich", Art::Klappliste => "eine Klappliste",
            Art::Kaestchen => "ein Kaestchen", Art::Knopf => "ein Knopf", Art::Beschriftung => "eine Beschriftung",
            Art::Regler => "ein Regler", Art::Fortschritt => "ein Fortschrittsbalken", Art::Kiste => "eine Kiste",
            Art::Raster => "ein Raster", Art::Reiter => "ein Reiterwerk", Art::Rollbar => "ein Rollbereich",
            Art::Rahmen => "ein Rahmen", Art::Menueleiste => "eine Menueleiste", Art::Menue => "ein Menue",
            Art::Menuepunkt => "ein Menuepunkt", Art::Bild => "ein Bild", Art::Trenner => "ein Trenner",
            Art::Liste => "eine Liste", Art::Kopfleiste => "eine Kopfleiste", Art::Kalender => "ein Kalender",
            Art::Tabelle => "eine Tabelle",
            Art::Behaelter => "ein Behaelter", Art::Widget => "ein Widget",
        }
    }
}

unsafe fn art_von(g: &Gtk, p: P) -> Art {
    let t = typen();
    let ty = typ_von(p);
    let a = |x: GType| (g.g_type_is_a)(ty, x) != 0;
    // Unterarten vor ihren Eltern: Drehfeld ist ein Eingabefeld, Kaestchen
    // ein Knopf, Knopf, Fenster, Rahmen ... sind Behaelter.
    if a(t.window) { Art::Fenster }
    else if a(t.spin) { Art::Drehfeld }
    else if a(t.entry) { Art::Feld }
    else if a(t.textview) { Art::Textbereich }
    else if a(t.combo) { Art::Klappliste }
    else if a(t.toggle) { Art::Kaestchen }
    else if a(t.button) { Art::Knopf }
    else if a(t.label) { Art::Beschriftung }
    else if a(t.range) { Art::Regler }
    else if a(t.progress) { Art::Fortschritt }
    else if a(t.kiste) { Art::Kiste }
    else if a(t.grid) { Art::Raster }
    else if a(t.notebook) { Art::Reiter }
    else if a(t.scrolled) { Art::Rollbar }
    else if a(t.frame) { Art::Rahmen }
    else if a(t.menubar) { Art::Menueleiste }
    else if a(t.menu) { Art::Menue }
    else if a(t.menuitem) { Art::Menuepunkt }
    else if a(t.image) { Art::Bild }
    else if a(t.separator) { Art::Trenner }
    else if a(t.liste) { Art::Liste }
    else if a(t.kopfleiste) { Art::Kopfleiste }
    else if a(t.kalender) { Art::Kalender }
    else if a(t.tabelle) { Art::Tabelle }
    else if a(t.container) { Art::Behaelter }
    else { Art::Widget }
}

/// Was hinter einem GTKWIDGET-Handle steht. Das Modul haelt eine eigene
/// Referenz (`g_object_ref_sink`), damit der Zeiger auch nach dem Schliessen
/// des Fensters gueltig bleibt -- ein geschlossenes Widget laesst sich noch
/// fragen, nur nicht mehr zeigen.
struct Widget { p: P, art: Art, nr: Cell<i64> }

impl Drop for Widget {
    fn drop(&mut self) {
        // Nur den eigenen Eintrag: nach GTK_FREE kann der Zeiger schon ein
        // neues Handle haben, wenn GTK denselben Speicher wieder vergibt.
        let _ = NUMMERN.try_with(|n| {
            if let Ok(mut n) = n.try_borrow_mut() {
                if n.get(&(self.p as usize)) == Some(&self.nr.get()) { n.remove(&(self.p as usize)); }
            }
        });
        if let Some(g) = GTK.get() { unsafe { (g.g_object_unref)(self.p) } }
    }
}

/// Eine geladene Oberflaeche (`GTK_BUILDER`).
struct Builder { p: P }

impl Drop for Builder {
    fn drop(&mut self) {
        if let Some(g) = GTK.get() { unsafe { (g.g_object_unref)(self.p) } }
    }
}

const WIDGET: u32 = 0;
const BUILDER: u32 = 1;

/// Das Handle fuer `p` zurueckgeben: das bestehende, sonst ein neues.
fn neues(r: &Ruf, g: &Gtk, p: P) -> Result<(), Fehler> {
    if p.is_null() { return Err(r.fehler("GTK hat das Widget nicht angelegt")); }
    let nr = widget_nummer(r, g, p)?;
    r.gib_handle_nr(WIDGET, nr)
}

/// Die Nummer des Handles fuer `p`; gibt es keins, ein neues (das Modul
/// haelt dann eine eigene Referenz, ein Fenster zaehlt ab jetzt mit).
fn widget_nummer(r: &Ruf, g: &Gtk, p: P) -> Result<i64, Fehler> {
    if let Some(nr) = NUMMERN.with(|n| n.borrow().get(&(p as usize)).copied()) { return Ok(nr); }
    let art = unsafe {
        (g.g_object_ref_sink)(p);
        art_von(g, p)
    };
    if art == Art::Fenster { unsafe { fenster_zaehlen(g, p) } }
    if art == Art::Textbereich { unsafe {
        puffer::verlauf_anbinden(g, (g.gtk_text_view_get_buffer)(p));
        ziehen::verschieben_anbinden(g, p);
    } }
    let w = Box::new(Widget { p, art, nr: Cell::new(-1) });
    let zeiger: *const Widget = &*w;
    let nr = r.handle_anlegen(WIDGET, w)?;
    // Die Laufzeit haelt den Kasten jetzt; der Zeiger bleibt gueltig.
    unsafe { (*zeiger).nr.set(nr) };
    NUMMERN.with(|n| n.borrow_mut().insert(p as usize, nr));
    Ok(nr)
}

/// Zeiger und Art des Widgets am Argument `i`.
fn widget(r: &Ruf, i: usize) -> Result<(P, Art), Fehler> {
    let w: &mut Widget = r.handle(i, WIDGET)?;
    Ok((w.p, w.art))
}

fn falsche_art(r: &Ruf, art: Art, was: &str) -> Fehler {
    r.fehler(&format!("{} {}", art.name(), was))
}

// ------------------------------------------------------------ Signale

/// Wohin ein Signal geht: ein Kennwort (an GTK_MAIN oder als Ereignis)
/// oder eine gehaltene Funktion des Programms.
enum Ziel { Kennwort(String), Funktion(Funktion) }

impl Drop for Ziel {
    /// GTK gibt eine Verbindung frei (Widget zerstoert, Zeitgeber gelaufen):
    /// die Funktion loslassen -- auch aus einem fremden Faden erlaubt.
    fn drop(&mut self) {
        if let Ziel::Funktion(f) = self { f.loslassen() }
    }
}

/// Was an einem verbundenen Signal haengt (Daten des Rueckrufs von GTK).
/// `objekt` ist das Widget (null beim Zeitgeber); die Verbindung lebt nicht
/// laenger als es.
struct Verbindung { signal: String, ziel: Ziel, objekt: P }

/// Das Kennwort oder die Funktion am Argument `i`; eine Funktion haelt das
/// Modul ab jetzt.
fn ziel(r: &Ruf, i: usize) -> Result<Ziel, Fehler> {
    match r.arg(i).map(|a| a.typ) {
        Some(typ::FUNKTION) => Ok(Ziel::Funktion(r.halte(i)?)),
        Some(typ::STRING) => Ok(Ziel::Kennwort(r.text(i)?.to_string())),
        _ => Err(r.fehler(&format!("Argument {}: erwartet ein Kennwort (STRING) oder eine Funktion", i + 1))),
    }
}

thread_local! {
    /// Der Aufruf von `GTK_MAIN`, solange er laeuft: Signale rufen dessen
    /// FUNCREF. Ein roher Zeiger, weil GTK den Rueckruf ohne Rust-Lebenszeit
    /// gibt; gueltig genau zwischen Setzen und Loeschen in `main`.
    static LAUFENDER: Cell<*const c_void> = const { Cell::new(std::ptr::null()) };
    /// Laeuft gerade ein Rueckruf? Dann wird ein Signal, das er ausloest
    /// (GTK_SET_TEXT -> "changed"), hinten angestellt statt verschachtelt.
    static IM_RUECKRUF: Cell<bool> = const { Cell::new(false) };
    static ANGESTELLT: RefCell<VecDeque<(String, String)>> = const { RefCell::new(VecDeque::new()) };
    static GESCHEITERT: Cell<bool> = const { Cell::new(false) };
    /// Gezaehlte Fenster (GTK_WINDOW_COUNT); bei 0 endet GTK_MAIN von selbst.
    static FENSTER: Cell<i64> = const { Cell::new(0) };
    /// Ein Signal einer Oberflaechendatei, das sich nicht verbinden liess.
    static BUILDER_FEHLER: RefCell<Option<String>> = const { RefCell::new(None) };
    /// Das Handle zu jedem Widget, das eins hat (GObject -> Nummer).
    static NUMMERN: RefCell<HashMap<usize, i64>> = RefCell::new(HashMap::new());
    /// Wie viele Rueckrufe gerade ineinander laufen. GTK_MAIN und
    /// GTK_ITERATE merken sich ihre Tiefe: scheitert ein Rueckruf auf
    /// dieser Tiefe, liegt der Fehler bei ihnen (und nicht bei einem Befehl,
    /// den ein Rueckruf rief).
    static TIEFE: Cell<u32> = const { Cell::new(0) };
    static MAIN_TIEFE: Cell<u32> = const { Cell::new(0) };
    static FEHLER_TIEFE: Cell<Option<u32>> = const { Cell::new(None) };
    /// Die CSS mit Namen (GTK_CSS(css, name)), damit eine neue sie ersetzt.
    static CSS_NAMEN: RefCell<HashMap<String, usize>> = RefCell::new(HashMap::new());
    /// Das Rechtsklick-Menue eines Textbereichs, solange sein Signal
    /// "populate-popup" laeuft: (Textbereich, Menue) -- GTK_TEXT_GET_MENU.
    static RECHTSKLICK: Cell<(P, P)> = const { Cell::new((std::ptr::null_mut(), std::ptr::null_mut())) };
}

/// Ein Rueckruf auf Tiefe `tiefe` ist gescheitert (der Fehler steht schon im
/// innersten Befehl). War das GTK_MAIN selbst, endet die Schleife.
fn gescheitert(tiefe: u32) {
    FEHLER_TIEFE.with(|f| f.set(Some(tiefe)));
    if !LAUFENDER.with(|l| l.get()).is_null() && tiefe == MAIN_TIEFE.with(|m| m.get()) {
        GESCHEITERT.with(|g| g.set(true));
        if let Some(g) = GTK.get() { unsafe { (g.gtk_main_quit)() } }
    }
}

/// Ein Signal ist da.
fn ausliefern(v: &Verbindung) -> GBool {
    match &v.ziel {
        Ziel::Kennwort(tag) => kennwort_ausliefern(tag, &v.signal),
        Ziel::Funktion(f) => funktion_ausliefern(*f, v.objekt),
    }
}

/// Eine gehaltene Funktion rufen, mit dem Widget als Handle -- ueber den
/// innersten laufenden Befehl (GTK_MAIN, GTK_ITERATE, GTK_SET_TEXT ...).
fn funktion_ausliefern(f: Funktion, objekt: P) -> GBool {
    let tiefe = TIEFE.with(|t| t.get());
    let vorher = IM_RUECKRUF.with(|i| i.replace(true));
    TIEFE.with(|t| t.set(tiefe + 1));
    let erg = mit_ruf(|r| {
        let args = if objekt.is_null() { Vec::new() } else {
            let g = gtk(r)?;
            vec![Wert::Handle(WIDGET, widget_nummer(r, g, objekt)?)]
        };
        r.rufe_gehalten(f, &args)
    });
    TIEFE.with(|t| t.set(tiefe));
    IM_RUECKRUF.with(|i| i.set(vorher));
    let antwort = match erg {
        Some(Ok(Wert::Bool(true))) => 1,
        Some(Ok(_)) | None => 0,
        Some(Err(Fehler)) => { gescheitert(tiefe); 0 }
    };
    // Unmittelbar in GTK_MAIN: was die Funktion an Kennwort-Signalen
    // ausgeloest hat, kommt jetzt.
    if !vorher {
        let laufend = LAUFENDER.with(|l| l.get());
        if !laufend.is_null() { angestelltes_abarbeiten(unsafe { &*(laufend as *const Ruf) }) }
    }
    antwort
}

/// Ein Signal mit Kennwort: in GTK_MAIN dessen FUNCREF rufen, sonst ein
/// Ereignis. Das Ergebnis ist die Antwort an GTK (bei "delete-event": TRUE =
/// nicht schliessen).
fn kennwort_ausliefern(tag: &str, signal: &str) -> GBool {
    let laufend = LAUFENDER.with(|l| l.get());
    if laufend.is_null() {
        if let Some(m) = MELDER.get() { m.melden(signal, tag); }
        return 0;
    }
    if IM_RUECKRUF.with(|i| i.get()) {
        // Ob ein Rueckruf verschachtelt rufen darf, legt Schnittstelle 2
        // nicht fest -- darum hinten anstellen. Die Antwort an GTK ist
        // dann FALSE (docs/intern/entwurf-modul-gtk.md).
        ANGESTELLT.with(|a| a.borrow_mut().push_back((tag.to_string(), signal.to_string())));
        return 0;
    }
    let r: &Ruf = unsafe { &*(laufend as *const Ruf) };
    let antwort = rufen_jetzt(r, tag, signal);
    angestelltes_abarbeiten(r);
    antwort
}

/// Die hinten angestellten Kennwort-Signale an den Handler von GTK_MAIN.
fn angestelltes_abarbeiten(r: &Ruf) {
    loop {
        if GESCHEITERT.with(|g| g.get()) { return; }
        let naechstes = ANGESTELLT.with(|a| a.borrow_mut().pop_front());
        match naechstes {
            Some((t, s)) => { rufen_jetzt(r, &t, &s); }
            None => break,
        }
    }
}

fn rufen_jetzt(r: &Ruf, tag: &str, signal: &str) -> GBool {
    if GESCHEITERT.with(|g| g.get()) { return 0; }
    IM_RUECKRUF.with(|i| i.set(true));
    let tiefe = TIEFE.with(|t| t.get());
    TIEFE.with(|t| t.set(tiefe + 1));
    let erg = r.rufe(0, &[Wert::Text(tag.to_string()), Wert::Text(signal.to_string())]);
    TIEFE.with(|t| t.set(tiefe));
    IM_RUECKRUF.with(|i| i.set(false));
    match erg {
        Ok(Wert::Bool(true)) => 1,
        Ok(_) => 0,
        Err(Fehler) => {
            // Der Fehler steht schon im Aufruf von GTK_MAIN; die Schleife endet.
            GESCHEITERT.with(|g| g.set(true));
            if let Some(g) = GTK.get() { unsafe { (g.gtk_main_quit)() } }
            0
        }
    }
}

/// Der Rueckruf an GTK, mit G_CONNECT_SWAPPED verbunden: die Daten kommen
/// ZUERST, das Objekt zuletzt -- so passt EINE Form auf Signale mit null,
/// einem oder zwei weiteren Argumenten ("clicked", "delete-event" ...).
unsafe extern "C" fn signal_kam(daten: P, a: P, _b: P) -> GBool {
    let v = &*(daten as *const Verbindung);
    let vorher = (v.signal == "populate-popup").then(|| RECHTSKLICK.with(|m| m.replace((v.objekt, a))));
    let gezeichnet = zeichnen::betreten(&v.signal, v.objekt, a);
    let antwort = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ausliefern(v))).unwrap_or(0);
    zeichnen::verlassen(gezeichnet);
    if let Some(m) = vorher { RECHTSKLICK.with(|r| r.set(m)) }
    antwort
}

unsafe extern "C" fn verbindung_frei(daten: P, _closure: P) {
    if !daten.is_null() { drop(Box::from_raw(daten as *mut Verbindung)); }
}

unsafe extern "C" fn zeit_kam(daten: P) -> GBool {
    let v = Box::from_raw(daten as *mut Verbindung);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ausliefern(&v)));
    0 // einmal (die Verbindung faellt hier, eine Funktion wird losgelassen)
}

unsafe extern "C" fn fenster_weg(_w: P, _d: P) {
    let n = FENSTER.with(|f| { let n = f.get() - 1; f.set(n.max(0)); n });
    if n <= 0 {
        if let Some(g) = GTK.get() {
            if (g.gtk_main_level)() > 0 { (g.gtk_main_quit)() }
        }
    }
}

/// Ein Fenster zaehlt mit (einmal): GTK_WINDOW_COUNT, Ende von GTK_MAIN,
/// Tastenkuerzel der Menues. Dialoge zaehlen nicht -- ein verborgener Dialog
/// aus einer Oberflaechendatei hielte GTK_MAIN sonst ewig offen.
unsafe fn fenster_zaehlen(g: &Gtk, p: P) {
    let schluessel = c"dh-fenster";
    if ist(g, p, typen().dialog) || !(g.g_object_get_data)(p, schluessel.as_ptr()).is_null() { return; }
    (g.g_object_set_data)(p, schluessel.as_ptr(), 1 as P);
    (g.g_signal_connect_data)(p, c"destroy".as_ptr(), fenster_weg as *const () as P,
                              std::ptr::null_mut(), std::ptr::null_mut(), 0);
    if let Some(k) = KUERZEL.get() { (g.gtk_window_add_accel_group)(p, *k as P) }
    FENSTER.with(|f| f.set(f.get() + 1));
}

unsafe fn verbinden_roh(g: &Gtk, p: P, signal: &str, ziel: Ziel) -> bool {
    let Ok(name) = CString::new(signal) else { return false };
    // Erst fragen: ein unbekanntes Signal meldete g_signal_connect sonst
    // zusaetzlich als CRITICAL auf stderr.
    let (mut id, mut detail) = (0 as c_uint, 0u32);
    let mut traeger = p;
    // "notify::cursor-position" versteht jedes GObject -- gemeint ist die
    // Eigenschaft des Puffers, wenn der Textbereich selbst keine solche hat.
    let fremde_eigenschaft = signal.strip_prefix("notify::").is_some_and(|e| {
        CString::new(e).is_ok_and(|c| (g.g_object_class_find_property)(*(p as *const P), c.as_ptr()).is_null())
    });
    if fremde_eigenschaft || (g.g_signal_parse_name)(name.as_ptr(), typ_von(p), &mut id, &mut detail, 1) == 0 {
        // Ein Textbereich nimmt auch die Signale seines Puffers ("changed",
        // "notify::cursor-position", "modified-changed" ...); der Rueckruf
        // bekommt trotzdem den Textbereich.
        // Ebenso eine Tabelle die ihrer Auswahl ("changed").
        if ist(g, p, typen().tabelle) && !fremde_eigenschaft { traeger = (g.gtk_tree_view_get_selection)(p) }
        else if !ist(g, p, typen().textview) { return false; }
        else { traeger = (g.gtk_text_view_get_buffer)(p) }
        if (g.g_signal_parse_name)(name.as_ptr(), typ_von(traeger), &mut id, &mut detail, 1) == 0 { return false; }
    }
    let v = Box::into_raw(Box::new(Verbindung { signal: signal.to_string(), ziel, objekt: p }));
    let id = (g.g_signal_connect_data)(traeger, name.as_ptr(), signal_kam as *const () as P, v as P,
                                       verbindung_frei as *const () as P, 2 /* G_CONNECT_SWAPPED */);
    if id == 0 { drop(Box::from_raw(v)); }
    id != 0
}

fn verbinden(r: &Ruf, g: &Gtk, p: P, signal: &str, ziel: Ziel) -> Result<(), Fehler> {
    if unsafe { verbinden_roh(g, p, signal, ziel) } { Ok(()) } else {
        Err(r.fehler(&format!("{} hat kein Signal '{}'", unsafe { typname(g, typ_von(p)) }, signal)))
    }
}

/// `gtk_builder_connect_signals_full`: jedes `<signal name="clicked"
/// handler="speichern"/>` der Oberflaeche wird ein Signal mit dem Kennwort
/// "speichern".
unsafe extern "C" fn builder_verbinden(_b: P, objekt: P, signal: *const c_char, handler: *const c_char,
                                        _anderes: P, _flags: c_int, _d: P) {
    let Some(g) = GTK.get() else { return };
    let (s, h) = (aus_c(signal), aus_c(handler));
    if !verbinden_roh(g, objekt, &s, Ziel::Kennwort(h.clone())) {
        BUILDER_FEHLER.with(|f| { f.borrow_mut().get_or_insert(format!("das Signal '{}' (handler '{}') laesst sich nicht verbinden", s, h)); });
    }
}

// ------------------------------------------------------------ Grundlage

fn init(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = if r.anzahl() > 0 { r.text(0)? } else { "" };
    if GTK.get().is_some() { r.gib_bool(true); return Ok(()); }
    let melder = r.melder("gtk")?;
    let bibs = bibs_laden(pfad).map_err(|e| r.fehler(&e))?;
    let tafel = unsafe { Gtk::aus(&bibs) }.map_err(|e| r.fehler(&e))?;
    let bereit = unsafe { (tafel.gtk_init_check)(std::ptr::null_mut(), std::ptr::null_mut()) } != 0;
    let _ = BIBS.set(bibs);
    if !bereit {
        // Kein Bildschirm: die Bibliothek bleibt geladen, GTK aber unbenutzbar.
        r.gib_bool(false);
        return Ok(());
    }
    let g = &tafel;
    let t = unsafe {
        Typen {
            widget: (g.gtk_widget_get_type)(), container: (g.gtk_container_get_type)(), bin: (g.gtk_bin_get_type)(),
            window: (g.gtk_window_get_type)(), dialog: (g.gtk_dialog_get_type)(), spin: (g.gtk_spin_button_get_type)(),
            entry: (g.gtk_entry_get_type)(), textview: (g.gtk_text_view_get_type)(),
            combo: (g.gtk_combo_box_text_get_type)(), toggle: (g.gtk_toggle_button_get_type)(),
            button: (g.gtk_button_get_type)(), label: (g.gtk_label_get_type)(), range: (g.gtk_range_get_type)(),
            progress: (g.gtk_progress_bar_get_type)(), kiste: (g.gtk_box_get_type)(), grid: (g.gtk_grid_get_type)(),
            notebook: (g.gtk_notebook_get_type)(), scrolled: (g.gtk_scrolled_window_get_type)(),
            frame: (g.gtk_frame_get_type)(), menubar: (g.gtk_menu_bar_get_type)(), menu: (g.gtk_menu_get_type)(),
            menuitem: (g.gtk_menu_item_get_type)(), image: (g.gtk_image_get_type)(),
            separator: (g.gtk_separator_get_type)(),
            checkmenuitem: (g.gtk_check_menu_item_get_type)(), liste: (g.gtk_list_box_get_type)(),
            kopfleiste: (g.gtk_header_bar_get_type)(), menueknopf: (g.gtk_menu_button_get_type)(),
            radio: (g.gtk_radio_button_get_type)(), kalender: (g.gtk_calendar_get_type)(), tabelle: (g.gtk_tree_view_get_type)(),
        }
    };
    let kuerzel = unsafe { (g.gtk_accel_group_new)() };
    let _ = TYPEN.set(t);
    let _ = KUERZEL.set(kuerzel as usize);
    let _ = GTK.set(tafel);
    let _ = MELDER.set(melder);
    r.gib_bool(true);
    Ok(())
}

fn version(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (mi, mu) = unsafe { ((g.gtk_get_minor_version)(), (g.gtk_get_micro_version)()) };
    r.gib_text(&format!("3.{}.{}", mi, mu));
    Ok(())
}

fn main(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    if !LAUFENDER.with(|l| l.get()).is_null() {
        return Err(r.fehler("GTK_MAIN laeuft schon"));
    }
    if FENSTER.with(|f| f.get()) <= 0 {
        return Err(r.fehler("kein offenes Fenster -- GTK_MAIN kaeme nie zurueck"));
    }
    GESCHEITERT.with(|x| x.set(false));
    let vorher_tiefe = MAIN_TIEFE.with(|m| m.replace(TIEFE.with(|t| t.get())));
    LAUFENDER.with(|l| l.set(r as *const Ruf as *const c_void));
    unsafe { (g.gtk_main)() };
    LAUFENDER.with(|l| l.set(std::ptr::null()));
    MAIN_TIEFE.with(|m| m.set(vorher_tiefe));
    ANGESTELLT.with(|a| a.borrow_mut().clear());
    if GESCHEITERT.with(|x| x.replace(false)) { return Err(Fehler); }
    Ok(())
}

fn quit(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    unsafe { if (g.gtk_main_level)() > 0 { (g.gtk_main_quit)() } }
    Ok(())
}

fn iterate(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let mut n = 0i64;
    let tiefe = TIEFE.with(|t| t.get());
    let gescheitert = || FEHLER_TIEFE.with(|f| f.get()) == Some(tiefe);
    FEHLER_TIEFE.with(|f| f.set(None));
    // Hoechstens 1000 auf einmal -- ein Zeitgeber mit 0 ms hielte sonst
    // die Schleife des Programms an.
    unsafe {
        while n < 1000 && !gescheitert() && (g.gtk_events_pending)() != 0 {
            (g.gtk_main_iteration_do)(0);
            n += 1;
        }
        // Wartet das Programm danach in FLIP, weckt es der Wecker, sobald
        // GTK wieder etwas zu tun hat (in GTK_MAIN wartet GLib selbst).
        if (g.gtk_main_level)() == 0 { wecker::nachstellen(&wecker_glib(g), wecken); }
    }
    // Eine gescheiterte Funktion: ihr Fehler steht schon in diesem Befehl.
    if gescheitert() { FEHLER_TIEFE.with(|f| f.set(None)); return Err(Fehler); }
    r.gib_ganz(n);
    Ok(())
}

fn wecker_glib(g: &Gtk) -> wecker::GLib {
    wecker::GLib {
        default: g.g_main_context_default,
        acquire: g.g_main_context_acquire,
        release: g.g_main_context_release,
        prepare: g.g_main_context_prepare,
        query: g.g_main_context_query,
        check: g.g_main_context_check,
        dispatch: g.g_main_context_dispatch,
    }
}

/// Aus dem Faden des Weckers: die Laufzeit wecken (eine Meldung ohne Art).
fn wecken() { if let Some(m) = MELDER.get() { m.wecken(); } }

fn window_count(r: &mut Ruf) -> Result<(), Fehler> {
    r.gib_ganz(FENSTER.with(|f| f.get()));
    Ok(())
}

fn timeout(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let ms = r.ganz(0)?;
    if !(0..=u32::MAX as i64).contains(&ms) { return Err(r.fehler(&format!("ms muss zwischen 0 und {} liegen, nicht {}", u32::MAX, ms))); }
    let ziel = ziel(r, 1)?;
    let v = Box::into_raw(Box::new(Verbindung { signal: "timeout".into(), ziel, objekt: std::ptr::null_mut() }));
    unsafe { (g.g_timeout_add)(ms as c_uint, zeit_kam as *const () as P, v as P) };
    Ok(())
}

fn connect(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let signal = r.text(1)?;
    let (p, _) = widget(r, 0)?;
    let ziel = ziel(r, 2)?;
    verbinden(r, g, p, signal, ziel)
}

fn show(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    unsafe { (g.gtk_widget_show_all)(p) };
    Ok(())
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    // Zerstoeren (schliesst ein Fenster, nimmt ein Kind aus dem Behaelter),
    // dann die eigene Referenz abgeben (Drop).
    unsafe { (g.gtk_widget_destroy)(p) };
    // Nach "destroy" (ein Rueckruf darauf bekam noch dieses Handle): das
    // Widget hat kein Handle mehr.
    NUMMERN.with(|n| n.borrow_mut().remove(&(p as usize)));
    r.handle_frei(0, WIDGET)?;
    Ok(())
}

fn get_type(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    r.gib_text(&unsafe { typname(g, typ_von(p)) });
    Ok(())
}

fn get_width(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    r.gib_ganz(unsafe { (g.gtk_widget_get_allocated_width)(p) } as i64);
    Ok(())
}

fn get_height(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    r.gib_ganz(unsafe { (g.gtk_widget_get_allocated_height)(p) } as i64);
    Ok(())
}

// ------------------------------------------------------------ Fenster, Behaelter

fn window(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let titel = c_text(r, r.text(0)?)?;
    let b = r.ganz_oder(1, 400)? as c_int;
    let h = r.ganz_oder(2, 300)? as c_int;
    let p = unsafe { (g.gtk_window_new)(0) };
    if p.is_null() { return Err(r.fehler("GTK hat das Fenster nicht angelegt")); }
    unsafe {
        (g.gtk_window_set_title)(p, titel.as_ptr());
        (g.gtk_window_set_default_size)(p, b, h);
        (g.gtk_container_set_border_width)(p, 10);
    }
    neues(r, g, p)
}

fn kiste(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let senkrecht = if r.anzahl() > 0 { r.schalter(0)? } else { true };
    let abstand = r.ganz_oder(1, 6)? as c_int;
    let p = unsafe { (g.gtk_box_new)(senkrecht as c_int, abstand) };
    neues(r, g, p)
}

fn raster(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let abstand = r.ganz_oder(0, 6)?.max(0) as c_uint;
    let p = unsafe { (g.gtk_grid_new)() };
    if !p.is_null() {
        unsafe { (g.gtk_grid_set_row_spacing)(p, abstand); (g.gtk_grid_set_column_spacing)(p, abstand); }
    }
    neues(r, g, p)
}

fn notebook(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = unsafe { (g.gtk_notebook_new)() };
    neues(r, g, p)
}

fn notebook_add(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(2)?)?;
    let (nb, art) = widget(r, 0)?;
    if art != Art::Reiter { return Err(falsche_art(r, art, "ist kein Reiterwerk (GTK_NOTEBOOK)")); }
    let (kind, _) = widget(r, 1)?;
    let n = unsafe {
        let n = (g.gtk_notebook_append_page)(nb, kind, (g.gtk_label_new)(t.as_ptr()));
        reiter::neue_seite(g, nb, kind);
        n
    };
    r.gib_ganz(n as i64);
    Ok(())
}

fn scrolled(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = unsafe { (g.gtk_scrolled_window_new)(std::ptr::null_mut(), std::ptr::null_mut()) };
    neues(r, g, p)
}

fn frame(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, if r.anzahl() > 0 { r.text(0)? } else { "" })?;
    let p = unsafe { (g.gtk_frame_new)(if t.as_bytes().is_empty() { std::ptr::null() } else { t.as_ptr() }) };
    neues(r, g, p)
}

fn add(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let dehnen = if r.anzahl() > 2 { r.schalter(2)? } else { false };
    let (ep, eart) = widget(r, 0)?;
    let (kp, _) = widget(r, 1)?;
    let t = typen();
    unsafe {
        match eart {
            Art::Kiste => (g.gtk_box_pack_start)(ep, kp, dehnen as GBool, 1, 0),
            Art::Raster => return Err(r.fehler("in ein Raster mit GTK_ATTACH (Spalte, Zeile)")),
            Art::Reiter => return Err(r.fehler("in ein Reiterwerk mit GTK_NOTEBOOK_ADD (Beschriftung)")),
            Art::Menue | Art::Menueleiste => return Err(r.fehler("in ein Menue mit GTK_MENU oder GTK_MENU_ITEM")),
            Art::Fenster if ist(g, ep, t.dialog) => dialog::hinein(g, ep, kp, dehnen),
            _ if kleine::ist_stapel(g, ep) => return Err(r.fehler("in einen Stapel mit GTK_STACK_ADD (Name)")),
            _ if leisten::ist_werkzeugleiste(g, ep) => leisten::hinein(g, ep, kp, dehnen),
            _ if ist(g, ep, t.bin) => {
                // GTK_BUTTON("") hat eine leere Beschriftung: an ihre Stelle
                // tritt das Kind.
                let da = (g.gtk_bin_get_child)(ep);
                if !da.is_null() && ist(g, ep, t.button) && ist(g, da, t.label) && aus_c((g.gtk_label_get_text)(da)).is_empty() {
                    (g.gtk_container_remove)(ep, da);
                }
                if !(g.gtk_bin_get_child)(ep).is_null() {
                    return Err(r.fehler(&format!("{} hat schon ein Kind -- erst eine Kiste oder ein Raster hinein", eart.name())));
                }
                (g.gtk_container_add)(ep, kp)
            }
            _ if ist(g, ep, t.container) => (g.gtk_container_add)(ep, kp),
            andere => return Err(falsche_art(r, andere, "nimmt keine Kinder auf")),
        }
    }
    Ok(())
}

fn attach(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (sp, ze) = (r.ganz(2)? as c_int, r.ganz(3)? as c_int);
    let (b, h) = (r.ganz_oder(4, 1)? as c_int, r.ganz_oder(5, 1)? as c_int);
    let (rp, art) = widget(r, 0)?;
    if art != Art::Raster { return Err(falsche_art(r, art, "ist kein Raster (GTK_GRID)")); }
    let (kp, _) = widget(r, 1)?;
    unsafe { (g.gtk_grid_attach)(rp, kp, sp, ze, b.max(1), h.max(1)) };
    Ok(())
}

// ------------------------------------------------------------ Widgets

fn knopf(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(0)?)?;
    let sinnbild = if r.anzahl() > 1 { r.text(1)? } else { "" };
    let p = unsafe { (g.gtk_button_new_with_mnemonic)(t.as_ptr()) };
    if !p.is_null() { sinnbild_dran(r, g, p, sinnbild, t.as_bytes().is_empty())?; }
    neues(r, g, p)
}

/// Ein Sinnbild aus dem Thema (oder GTK_ICON_PATH_ADD) an einen Knopf; ohne
/// Beschriftung ist der Knopf nur das Sinnbild.
fn sinnbild_dran(r: &Ruf, g: &Gtk, knopf: P, name: &str, ohne_text: bool) -> Result<(), Fehler> {
    if name.is_empty() { return Ok(()); }
    let c = c_text(r, name)?;
    unsafe {
        let bild = (g.gtk_image_new_from_icon_name)(c.as_ptr(), 2 /* GTK_ICON_SIZE_SMALL_TOOLBAR */);
        (g.gtk_button_set_image)(knopf, bild);
        (g.gtk_button_set_always_show_image)(knopf, 1);
        if ohne_text { (g.gtk_button_set_label)(knopf, std::ptr::null()) }
    }
    Ok(())
}

fn toggle_button(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(0)?)?;
    let sinnbild = if r.anzahl() > 1 { r.text(1)? } else { "" };
    let an = if r.anzahl() > 2 { r.schalter(2)? } else { false };
    let p = unsafe { (g.gtk_toggle_button_new_with_mnemonic)(t.as_ptr()) };
    if !p.is_null() {
        sinnbild_dran(r, g, p, sinnbild, t.as_bytes().is_empty())?;
        unsafe { (g.gtk_toggle_button_set_active)(p, an as GBool) }
    }
    neues(r, g, p)
}

fn icon(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let c = c_text(r, r.text(0)?)?;
    let groesse = r.ganz_oder(1, 16)?;
    if !(1..=512).contains(&groesse) { return Err(r.fehler(&format!("size muss zwischen 1 und 512 liegen, nicht {}", groesse))); }
    let p = unsafe { (g.gtk_image_new_from_icon_name)(c.as_ptr(), 2) };
    if !p.is_null() {
        let n = c"pixel-size";
        unsafe {
            let mut v = GValue { typ: 0, daten: [0; 2] };
            let pv = &mut v as *mut GValue as P;
            (g.g_value_init)(pv, T_INT);
            (g.g_value_set_int)(pv, groesse as c_int);
            (g.g_object_set_property)(p, n.as_ptr(), pv);
            (g.g_value_unset)(pv);
        }
    }
    neues(r, g, p)
}

fn icon_path_add(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let pfad = r.text(0)?;
    if !Path::new(pfad).is_dir() { return Err(r.fehler(&format!("'{}' ist kein Ordner", pfad))); }
    let c = c_text(r, pfad)?;
    unsafe { (g.gtk_icon_theme_append_search_path)((g.gtk_icon_theme_get_default)(), c.as_ptr()) };
    Ok(())
}

fn listbox(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = unsafe { (g.gtk_list_box_new)() };
    neues(r, g, p)
}

fn listbox_clear(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    if art != Art::Liste { return Err(falsche_art(r, art, "ist keine Liste (GTK_LISTBOX)")); }
    unsafe {
        // GList { data, next, prev }
        let liste = (g.gtk_container_get_children)(p);
        let mut l = liste;
        while !l.is_null() {
            let zeile = *(l as *const P);
            NUMMERN.with(|n| n.borrow_mut().remove(&(zeile as usize)));
            (g.gtk_widget_destroy)(zeile);
            l = *((l as *const P).add(1));
        }
        if !liste.is_null() { (g.g_list_free)(liste) }
    }
    Ok(())
}

fn headerbar(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let titel = c_text(r, if r.anzahl() > 1 { r.text(1)? } else { "" })?;
    let unter = if r.anzahl() > 2 { r.text(2)? } else { "" };
    let unter = c_text(r, unter)?;
    let (fenster, art) = widget(r, 0)?;
    if art != Art::Fenster { return Err(falsche_art(r, art, "ist kein Fenster (GTK_WINDOW)")); }
    let p = unsafe {
        let p = (g.gtk_header_bar_new)();
        if !p.is_null() {
            (g.gtk_header_bar_set_title)(p, titel.as_ptr());
            if !unter.as_bytes().is_empty() { (g.gtk_header_bar_set_subtitle)(p, unter.as_ptr()) }
            (g.gtk_header_bar_set_show_close_button)(p, 1);
            (g.gtk_window_set_titlebar)(fenster, p);
        }
        p
    };
    neues(r, g, p)
}

fn headerbar_add(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let ende = if r.anzahl() > 2 { r.schalter(2)? } else { false };
    let (bar, art) = widget(r, 0)?;
    if art != Art::Kopfleiste { return Err(falsche_art(r, art, "ist keine Kopfleiste (GTK_HEADERBAR)")); }
    let (kind, _) = widget(r, 1)?;
    unsafe { if ende { (g.gtk_header_bar_pack_end)(bar, kind) } else { (g.gtk_header_bar_pack_start)(bar, kind) } }
    Ok(())
}

fn menu_button(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let sinnbild = if r.anzahl() > 0 { r.text(0)? } else { "open-menu-symbolic" };
    let p = unsafe { (g.gtk_menu_button_new)() };
    if !p.is_null() && !sinnbild.is_empty() {
        let c = c_text(r, sinnbild)?;
        unsafe { (g.gtk_button_set_image)(p, (g.gtk_image_new_from_icon_name)(c.as_ptr(), 2)) }
    }
    neues(r, g, p)
}

fn paned(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let senkrecht = if r.anzahl() > 0 { r.schalter(0)? } else { false };
    let p = unsafe { (g.gtk_paned_new)(senkrecht as c_int) };
    neues(r, g, p)
}

fn revealer(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = unsafe { (g.gtk_revealer_new)() };
    neues(r, g, p)
}

fn window_set_fullscreen(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let an = r.schalter(1)?;
    let (p, art) = widget(r, 0)?;
    if art != Art::Fenster { return Err(falsche_art(r, art, "ist kein Fenster (GTK_WINDOW)")); }
    unsafe { if an { (g.gtk_window_fullscreen)(p) } else { (g.gtk_window_unfullscreen)(p) } }
    Ok(())
}

fn einstellungen(r: &Ruf, g: &Gtk) -> Result<P, Fehler> {
    let p = unsafe { (g.gtk_settings_get_default)() };
    if p.is_null() { return Err(r.fehler("GTK hat keine Einstellungen (kein Bildschirm)")); }
    Ok(p)
}

fn set_setting(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let name = r.text(0)?;
    let p = einstellungen(r, g)?;
    objekt_setzen(r, g, p, name, 1)
}

fn get_setting(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let name = r.text(0)?;
    let p = einstellungen(r, g)?;
    let t = objekt_lesen(r, g, p, name)?.als_text();
    r.gib_text(&t);
    Ok(())
}

fn button_click(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    let p = if leisten::ist_werkzeugknopf(g, p) { unsafe { leisten::knopf_darin(g, p) } }
            else if matches!(art, Art::Knopf | Art::Kaestchen) { p }
            else { return Err(falsche_art(r, art, "ist kein Knopf")) };
    unsafe { (g.gtk_button_clicked)(p) };
    Ok(())
}

fn beschriftung(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(0)?)?;
    let p = unsafe { (g.gtk_label_new)(t.as_ptr()) };
    neues(r, g, p)
}

fn feld(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, if r.anzahl() > 0 { r.text(0)? } else { "" })?;
    let p = unsafe { (g.gtk_entry_new)() };
    if !p.is_null() { unsafe { (g.gtk_entry_set_text)(p, t.as_ptr()) } }
    neues(r, g, p)
}

fn checkbox(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(0)?)?;
    let an = if r.anzahl() > 1 { r.schalter(1)? } else { false };
    let p = unsafe { (g.gtk_check_button_new_with_mnemonic)(t.as_ptr()) };
    if !p.is_null() { unsafe { (g.gtk_toggle_button_set_active)(p, an as GBool) } }
    neues(r, g, p)
}

/// Ein Radioknopf. Seine Gruppe nennt ein Knopf, der schon darin ist; ohne
/// ihn (oder mit NIL) beginnt eine neue. Eine 0 ist kein "ohne": ein Handle
/// kommt als INTEGER an, und das erste Widget eines Programms hat die 0. GTK waehlt den ersten einer Gruppe
/// von selbst, `checked` waehlt diesen -- dann meldet der bisher gewaehlte
/// "toggled", darum steht der Befehl in `ruft_code!`.
fn radio(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(0)?)?;
    let an = if r.anzahl() > 2 { r.schalter(2)? } else { false };
    let mitglied = match r.arg(1) {
        None => std::ptr::null_mut(),
        Some(a) if a.typ == typ::NIL => std::ptr::null_mut(),
        Some(_) => {
            let (p, art) = widget(r, 1)?;
            if !ist_radio(g, p) { return Err(falsche_art(r, art, "ist kein Radioknopf (GTK_RADIO)")); }
            p
        }
    };
    let p = unsafe {
        if mitglied.is_null() { (g.gtk_radio_button_new_with_mnemonic)(std::ptr::null_mut(), t.as_ptr()) }
        else { (g.gtk_radio_button_new_with_mnemonic_from_widget)(mitglied, t.as_ptr()) }
    };
    if !p.is_null() && an { unsafe { (g.gtk_toggle_button_set_active)(p, 1) } }
    neues(r, g, p)
}

fn ist_radio(g: &Gtk, p: P) -> bool { unsafe { ist(g, p, typen().radio) } }

/// Die Knoepfe der Gruppe von `p` in der Reihenfolge, in der sie dazukamen
/// (GTK stellt jeden neuen vorn an). Die Liste gehoert GTK.
fn gruppe(g: &Gtk, p: P) -> Vec<P> {
    let mut v = Vec::new();
    unsafe {
        // GSList { data, next }
        let mut l = (g.gtk_radio_button_get_group)(p);
        while !l.is_null() {
            v.push(*(l as *const P));
            l = *((l as *const P).add(1));
        }
    }
    v.reverse();
    v
}

fn dropdown(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let texte = vorschlag::texte_aus(r, 0, "items")?;
    let p = unsafe { (g.gtk_combo_box_text_new)() };
    if !p.is_null() {
        for t in &texte { unsafe { (g.gtk_combo_box_text_append_text)(p, t.as_ptr()) } }
        if !texte.is_empty() { unsafe { (g.gtk_combo_box_set_active)(p, 0) } }
    }
    neues(r, g, p)
}

fn dropdown_add(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(1)?)?;
    let (p, art) = widget(r, 0)?;
    if art != Art::Klappliste { return Err(falsche_art(r, art, "ist keine Klappliste (GTK_DROPDOWN)")); }
    unsafe { (g.gtk_combo_box_text_append_text)(p, t.as_ptr()) };
    Ok(())
}

fn dropdown_clear(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    if art != Art::Klappliste { return Err(falsche_art(r, art, "ist keine Klappliste (GTK_DROPDOWN)")); }
    unsafe { (g.gtk_combo_box_text_remove_all)(p) };
    Ok(())
}

fn textarea(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = unsafe { (g.gtk_text_view_new)() };
    neues(r, g, p)
}

fn slider(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (von, bis) = (r.zahl(0)?, r.zahl(1)?);
    let schritt = if r.anzahl() > 2 { r.zahl(2)? } else { 1.0 };
    let senkrecht = if r.anzahl() > 3 { r.schalter(3)? } else { false };
    if bis <= von || schritt <= 0.0 { return Err(r.fehler(&format!("braucht min < max und step > 0, nicht {} .. {} in {}", von, bis, schritt))); }
    let p = unsafe { (g.gtk_scale_new_with_range)(senkrecht as c_int, von, bis, schritt) };
    neues(r, g, p)
}

fn spinbutton(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (von, bis) = (r.zahl(0)?, r.zahl(1)?);
    let schritt = if r.anzahl() > 2 { r.zahl(2)? } else { 1.0 };
    if bis <= von || schritt <= 0.0 { return Err(r.fehler(&format!("braucht min < max und step > 0, nicht {} .. {} in {}", von, bis, schritt))); }
    let p = unsafe { (g.gtk_spin_button_new_with_range)(von, bis, schritt) };
    neues(r, g, p)
}

fn progress(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = unsafe { (g.gtk_progress_bar_new)() };
    neues(r, g, p)
}

fn separator(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let senkrecht = if r.anzahl() > 0 { r.schalter(0)? } else { false };
    let p = unsafe { (g.gtk_separator_new)(senkrecht as c_int) };
    neues(r, g, p)
}

// ------------------------------------------------------------ Menues

fn menubar(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = unsafe { (g.gtk_menu_bar_new)() };
    neues(r, g, p)
}

fn menue_eltern(r: &Ruf) -> Result<P, Fehler> {
    let (p, art) = widget(r, 0)?;
    if !matches!(art, Art::Menue | Art::Menueleiste) {
        return Err(falsche_art(r, art, "ist kein Menue (GTK_MENUBAR, GTK_MENU_BUTTON oder GTK_MENU)"));
    }
    Ok(p)
}

fn menu(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(1)?)?;
    // Ein Menueknopf bekommt das Menue als Aufklapper; die Beschriftung
    // braucht er nicht.
    let (ep, _) = widget(r, 0)?;
    if unsafe { ist(g, ep, typen().menueknopf) } {
        let p = unsafe {
            let unter = (g.gtk_menu_new)();
            (g.gtk_menu_button_set_popup)(ep, unter);
            unter
        };
        return neues(r, g, p);
    }
    let eltern = menue_eltern(r)?;
    let p = unsafe {
        let punkt = (g.gtk_menu_item_new_with_mnemonic)(t.as_ptr());
        let unter = (g.gtk_menu_new)();
        (g.gtk_menu_item_set_submenu)(punkt, unter);
        (g.gtk_menu_shell_append)(eltern, punkt);
        (g.gtk_widget_show_all)(punkt);
        unter
    };
    neues(r, g, p)
}

fn menu_item(r: &mut Ruf) -> Result<(), Fehler> { menue_punkt(r, false) }

thread_local! {
    /// Die Kuerzel von GTK_SHORTCUT: Taste und Umschalter -> ihre Closure.
    static EIGENE_KUERZEL: RefCell<HashMap<(c_uint, c_uint), usize>> = RefCell::new(HashMap::new());
}

/// Taste und Umschalter aus "<Control>s", "F5" ...
fn kuerzel_lesen(r: &Ruf, g: &Gtk, text: &str) -> Result<(c_uint, c_uint), Fehler> {
    let k = c_text(r, text)?;
    let (mut taste, mut mods) = (0 as c_uint, 0 as c_uint);
    unsafe { (g.gtk_accelerator_parse)(k.as_ptr(), &mut taste, &mut mods) };
    if taste == 0 {
        return Err(r.fehler(&format!("das Kuerzel '{}' versteht GTK nicht (etwa \"<Control>s\" oder \"F5\")", text)));
    }
    Ok((taste, mods))
}

/// Ein Kuerzel kam: die Verbindung liefert aus, eine Funktion bekommt das
/// Fenster. Das Kuerzel ist damit verbraucht.
unsafe extern "C" fn kuerzel_kam(_gruppe: P, fenster: P, _taste: c_uint, _mods: c_uint, daten: P) -> GBool {
    let v = &*(daten as *const Verbindung);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match &v.ziel {
        Ziel::Kennwort(tag) => kennwort_ausliefern(tag, &v.signal),
        Ziel::Funktion(f) => funktion_ausliefern(*f, fenster),
    }));
    1
}

unsafe extern "C" fn kuerzel_frei(daten: P, _closure: P) {
    if !daten.is_null() { drop(Box::from_raw(daten as *mut Verbindung)); }
}

/// Wie ein Tastendruck im Fenster: die Kuerzel-Gruppen des Fensters, so wie
/// GTK sie beim Druecken fragt (fuer Tests). TRUE = jemand hat es genommen.
fn shortcut_send(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (taste, mods) = kuerzel_lesen(r, g, r.text(1)?)?;
    let (p, art) = widget(r, 0)?;
    if art != Art::Fenster { return Err(falsche_art(r, art, "ist kein Fenster (GTK_WINDOW)")); }
    let ja = unsafe { (g.gtk_accel_groups_activate)(p, taste, mods) } != 0;
    r.gib_bool(ja);
    Ok(())
}

/// GTK_SHORTCUT: ein Kuerzel in jedem Fenster des Programms, ohne
/// Menuepunkt. Ein zweites fuer dieselbe Taste ersetzt das erste, "" nimmt
/// es weg.
fn shortcut(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let text = r.text(0)?.to_string();
    let (taste, mods) = kuerzel_lesen(r, g, &text)?;
    let ziel = ziel(r, 1)?;
    let Some(gruppe) = KUERZEL.get().map(|k| *k as P) else { return Ok(()) };
    unsafe {
        if let Some(alt) = EIGENE_KUERZEL.with(|k| k.borrow_mut().remove(&(taste, mods))) {
            (g.gtk_accel_group_disconnect)(gruppe, alt as P);
        }
        if matches!(&ziel, Ziel::Kennwort(t) if t.is_empty()) { return Ok(()); }
        let v = Box::into_raw(Box::new(Verbindung { signal: "shortcut".into(), ziel, objekt: std::ptr::null_mut() }));
        let c = (g.g_cclosure_new)(kuerzel_kam as *const () as P, v as P, kuerzel_frei as *const () as P);
        (g.gtk_accel_group_connect)(gruppe, taste, mods, 1 /* VISIBLE */, c);
        EIGENE_KUERZEL.with(|k| k.borrow_mut().insert((taste, mods), c as usize));
    }
    Ok(())
}

unsafe extern "C" fn kuerzel_erlaubt(punkt: P, _signal: c_uint, _d: P) -> GBool {
    match GTK.get() {
        Some(g) => (g.gtk_widget_is_sensitive)(punkt),
        None => 0,
    }
}

/// Ein Menuepunkt mit Haekchen: "toggled" und "activate" kommen bei jedem
/// Wechsel, auch wenn das Programm ihn setzt -- der Rueckruf liest den Stand
/// mit GTK_GET_CHECKED, statt umzuschalten.
fn menu_check(r: &mut Ruf) -> Result<(), Fehler> { menue_punkt(r, true) }

fn menue_punkt(r: &mut Ruf, haken: bool) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let text = r.text(1)?;
    let tag = if r.anzahl() > 2 { r.text(2)? } else { "" };
    let kuerzel = if r.anzahl() > 3 { r.text(3)? } else { "" };
    let an = if haken && r.anzahl() > 4 { r.schalter(4)? } else { false };
    let platz = if !haken && r.anzahl() > 4 { r.ganz(4)? } else { -1 };
    if !(-1..=10_000).contains(&platz) { return Err(r.fehler(&format!("position muss zwischen -1 (ans Ende) und 10000 liegen, nicht {}", platz))); }
    if haken && text == "-" { return Err(r.fehler("ein Trenner hat kein Haekchen -- GTK_MENU_ITEM(menu, \"-\")")); }
    let eltern = menue_eltern(r)?;
    let punkt = unsafe {
        if text == "-" { (g.gtk_separator_menu_item_new)() } else if haken {
            let t = c_text(r, text)?;
            let p = (g.gtk_check_menu_item_new_with_mnemonic)(t.as_ptr());
            // vor dem Verbinden: der Anfangsstand ist keine Bedienung
            if !p.is_null() { (g.gtk_check_menu_item_set_active)(p, an as GBool) }
            p
        } else {
            let t = c_text(r, text)?;
            (g.gtk_menu_item_new_with_mnemonic)(t.as_ptr())
        }
    };
    if punkt.is_null() { return Err(r.fehler("GTK hat den Menuepunkt nicht angelegt")); }
    if text != "-" {
        if !tag.is_empty() { verbinden(r, g, punkt, "activate", Ziel::Kennwort(tag.to_string()))?; }
        if !kuerzel.is_empty() {
            let (taste, mods) = match kuerzel_lesen(r, g, kuerzel) {
                Ok(k) => k,
                Err(e) => { unsafe { (g.gtk_widget_destroy)(punkt) }; return Err(e); }
            };
            if let Some(gruppe) = KUERZEL.get() {
                unsafe {
                    (g.gtk_widget_add_accelerator)(punkt, c"activate".as_ptr(), *gruppe as P, taste, mods, 1 /* VISIBLE */);
                    // GTK laesst ein Kuerzel nur gelten, wenn das Menue bis
                    // hinauf zu seinem Knopf gezeichnet ist: in einem Menue
                    // hinter GTK_MENU_BUTTON nie, in der Menueleiste nicht im
                    // Vollbild ohne Kopfleiste. Hier gilt es, solange der
                    // Punkt selbst bedienbar ist.
                    (g.g_signal_connect_data)(punkt, c"can-activate-accel".as_ptr(), kuerzel_erlaubt as *const () as P, std::ptr::null_mut(), std::ptr::null_mut(), 0);
                }
            }
        }
    }
    unsafe {
        (g.gtk_menu_shell_insert)(eltern, punkt, platz as c_int);
        // Gleich sichtbar: GTK_SHOW(Fenster) kommt nur in eine Menueleiste.
        // Das Menue hinter einem Menueknopf ist kein Kind des Fensters, und
        // das der rechten Maustaste zeigt GTK gleich nach dem Signal.
        (g.gtk_widget_show_all)(punkt);
    }
    neues(r, g, punkt)
}

// ------------------------------------------------------------ Text und Werte

/// Ein GtkTextIter ist eine Struktur auf dem Stapel des Rufers (80 Bytes
/// unter 64 Bit); mit Reserve.
#[repr(C, align(8))]
struct TextIter([u8; 256]);

fn set_text(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(1)?)?;
    let (p, art) = widget(r, 0)?;
    unsafe {
        match art {
            Art::Feld | Art::Drehfeld => (g.gtk_entry_set_text)(p, t.as_ptr()),
            Art::Beschriftung => (g.gtk_label_set_text)(p, t.as_ptr()),
            Art::Knopf if wahl::setzen(r, g, p, t.to_str().unwrap_or(""))? => {}
            Art::Knopf | Art::Kaestchen => (g.gtk_button_set_label)(p, t.as_ptr()),
            Art::Fenster => (g.gtk_window_set_title)(p, t.as_ptr()),
            Art::Rahmen => (g.gtk_frame_set_label)(p, t.as_ptr()),
            Art::Menuepunkt => (g.gtk_menu_item_set_label)(p, t.as_ptr()),
            // Ein neuer Text ist ein neues Dokument: kein Rueckgaengig dorthin.
            Art::Textbereich => puffer::text_setzen(g, (g.gtk_text_view_get_buffer)(p), &t),
            Art::Kopfleiste => (g.gtk_header_bar_set_title)(p, t.as_ptr()),
            Art::Kalender => kalender::setzen(r, g, p, t.to_str().unwrap_or(""))?,
            _ if kleine::ist_expander(g, p) => (g.gtk_expander_set_label)(p, t.as_ptr()),
            _ if kleine::ist_stapel(g, p) => kleine::name_setzen(r, g, p, &t)?,
            _ if leisten::ist_werkzeugknopf(g, p) => (g.gtk_tool_button_set_label)(p, t.as_ptr()),
            _ if leisten::ist_statusleiste(g, p) => leisten::text_setzen(g, p, &t),
            Art::Fortschritt => {
                (g.gtk_progress_bar_set_text)(p, t.as_ptr());
                (g.gtk_progress_bar_set_show_text)(p, 1);
            }
            Art::Klappliste => match vorschlag::feld_der_klappliste(g, p) {
                Some(feld) => (g.gtk_entry_set_text)(feld, t.as_ptr()),
                None => return Err(r.fehler("eine Klappliste waehlt man mit GTK_SET_SELECTED (Stelle) -- schreiben laesst sich in GTK_DROPDOWN_ENTRY")),
            },
            andere => return Err(falsche_art(r, andere, "hat keinen Text")),
        }
    }
    Ok(())
}

fn get_text(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    let t = unsafe {
        match art {
            Art::Feld | Art::Drehfeld => aus_c((g.gtk_entry_get_text)(p)),
            Art::Beschriftung => aus_c((g.gtk_label_get_text)(p)),
            Art::Knopf if wahl::ist_farbwahl(g, p) || wahl::ist_schriftwahl(g, p) => wahl::lesen(g, p).unwrap_or_default(),
            Art::Knopf | Art::Kaestchen => aus_c((g.gtk_button_get_label)(p)),
            Art::Fenster => aus_c((g.gtk_window_get_title)(p)),
            Art::Rahmen => aus_c((g.gtk_frame_get_label)(p)),
            Art::Menuepunkt => aus_c((g.gtk_menu_item_get_label)(p)),
            Art::Fortschritt => aus_c((g.gtk_progress_bar_get_text)(p)),
            Art::Kopfleiste => aus_c((g.gtk_header_bar_get_title)(p)),
            Art::Kalender => kalender::lesen(g, p),
            _ if kleine::ist_expander(g, p) => aus_c((g.gtk_expander_get_label)(p)),
            _ if kleine::ist_stapel(g, p) => kleine::name_lesen(g, p),
            _ if leisten::ist_werkzeugknopf(g, p) => aus_c((g.gtk_tool_button_get_label)(p)),
            _ if leisten::ist_statusleiste(g, p) => leisten::text_lesen(g, p),
            Art::Klappliste => aus_c_frei(g, (g.gtk_combo_box_text_get_active_text)(p)),
            Art::Textbereich => {
                let puffer = (g.gtk_text_view_get_buffer)(p);
                let (mut a, mut e) = (TextIter([0; 256]), TextIter([0; 256]));
                let (pa, pe) = (&mut a as *mut TextIter as P, &mut e as *mut TextIter as P);
                (g.gtk_text_buffer_get_bounds)(puffer, pa, pe);
                aus_c_frei(g, (g.gtk_text_buffer_get_text)(puffer, pa, pe, 0))
            }
            andere => return Err(falsche_art(r, andere, "hat keinen Text")),
        }
    };
    r.gib_text(&t);
    Ok(())
}

fn set_value(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let x = r.zahl(1)?;
    let (p, art) = widget(r, 0)?;
    unsafe {
        match art {
            Art::Regler => (g.gtk_range_set_value)(p, x),
            Art::Drehfeld => (g.gtk_spin_button_set_value)(p, x),
            Art::Fortschritt => {
                kleine::wert_gesetzt(g, p);
                (g.gtk_progress_bar_set_fraction)(p, x.clamp(0.0, 1.0))
            }
            andere => return Err(falsche_art(r, andere, "hat keinen Zahlenwert (Regler, Drehfeld, Fortschritt)")),
        }
    }
    Ok(())
}

fn get_value(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    let x = unsafe {
        match art {
            Art::Regler => (g.gtk_range_get_value)(p),
            // was getippt, aber noch nicht mit Eingabe oder Fokuswechsel
            // uebernommen ist, gilt schon (ein Knopf ohne Fokus nimmt ihn nicht)
            Art::Drehfeld => {
                (g.gtk_spin_button_update)(p);
                (g.gtk_spin_button_get_value)(p)
            }
            // pulsierend: kein Anteil
            Art::Fortschritt if kleine::pulsiert(g, p) => -1.0,
            Art::Fortschritt => (g.gtk_progress_bar_get_fraction)(p),
            andere => return Err(falsche_art(r, andere, "hat keinen Zahlenwert (Regler, Drehfeld, Fortschritt)")),
        }
    };
    r.gib_zahl(x);
    Ok(())
}

/// Kaestchen und Umschaltknoepfe sind GtkToggleButton, ein Menuepunkt mit
/// Haekchen ein GtkCheckMenuItem.
fn ist_haken_punkt(g: &Gtk, p: P) -> bool { unsafe { ist(g, p, typen().checkmenuitem) } }

const HAKEN: &str = "hat kein Haekchen (GTK_CHECKBOX, GTK_TOGGLE_BUTTON, GTK_MENU_CHECK, GTK_SWITCH, GTK_EXPANDER, GTK_SPINNER)";

fn set_checked(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let an = r.schalter(1)?;
    let (p, art) = widget(r, 0)?;
    match art {
        Art::Kaestchen => unsafe { (g.gtk_toggle_button_set_active)(p, an as GBool) },
        Art::Menuepunkt if ist_haken_punkt(g, p) => unsafe { (g.gtk_check_menu_item_set_active)(p, an as GBool) },
        _ if unsafe { kleine::haken_setzen(g, p, an) } => {}
        _ => return Err(falsche_art(r, art, HAKEN)),
    }
    Ok(())
}

fn get_checked(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    let an = match art {
        Art::Kaestchen => unsafe { (g.gtk_toggle_button_get_active)(p) },
        Art::Menuepunkt if ist_haken_punkt(g, p) => unsafe { (g.gtk_check_menu_item_get_active)(p) },
        _ => match kleine::haken_lesen(r, g, p)? {
            Some(b) => b as GBool,
            None => return Err(falsche_art(r, art, HAKEN)),
        },
    };
    r.gib_bool(an != 0);
    Ok(())
}

fn set_selected(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let i = r.ganz(1)?;
    let (p, art) = widget(r, 0)?;
    if art == Art::Tabelle && tabelle::ist_tabelle(p) { return tabelle::auswahl_setzen(r, g, p, i); }
    if kleine::ist_stapel(g, p) { return kleine::stelle_setzen(r, g, p, i); }
    let i = i.clamp(-1, c_int::MAX as i64) as c_int;
    unsafe {
        match art {
            Art::Klappliste => (g.gtk_combo_box_set_active)(p, i),
            Art::Reiter => (g.gtk_notebook_set_current_page)(p, i),
            Art::Liste => {
                let zeile = if i < 0 { std::ptr::null_mut() } else { (g.gtk_list_box_get_row_at_index)(p, i) };
                if zeile.is_null() { (g.gtk_list_box_unselect_all)(p) } else { (g.gtk_list_box_select_row)(p, zeile) }
            }
            // Eine Gruppe hat immer einen gewaehlten Knopf: -1 gibt es nicht.
            Art::Kaestchen if ist_radio(g, p) => {
                let knoepfe = gruppe(g, p);
                match usize::try_from(i).ok().and_then(|i| knoepfe.get(i)) {
                    Some(&k) => (g.gtk_toggle_button_set_active)(k, 1),
                    None => return Err(r.fehler(&format!("index {} liegt nicht in der Gruppe (0 bis {})", i, knoepfe.len() as i64 - 1))),
                }
            }
            Art::Menuepunkt if kontext::ist_radiopunkt(g, p) => {
                let punkte = kontext::gruppe(g, p);
                match usize::try_from(i).ok().and_then(|i| punkte.get(i)) {
                    Some(&k) => (g.gtk_check_menu_item_set_active)(k, 1),
                    None => return Err(r.fehler(&format!("index {} liegt nicht in der Gruppe (0 bis {})", i, punkte.len() as i64 - 1))),
                }
            }
            andere => return Err(falsche_art(r, andere, "hat keine Auswahl (Klappliste, Reiterwerk, Liste, Radioknopf, Tabelle, Stapel)")),
        }
    }
    Ok(())
}

fn get_selected(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    let i = unsafe {
        match art {
            Art::Klappliste => (g.gtk_combo_box_get_active)(p),
            Art::Reiter => (g.gtk_notebook_get_current_page)(p),
            Art::Liste => {
                let zeile = (g.gtk_list_box_get_selected_row)(p);
                if zeile.is_null() { -1 } else { (g.gtk_list_box_row_get_index)(zeile) }
            }
            Art::Kaestchen if ist_radio(g, p) => {
                gruppe(g, p).iter().position(|&k| (g.gtk_toggle_button_get_active)(k) != 0).map_or(-1, |i| i as c_int)
            }
            Art::Tabelle if tabelle::ist_tabelle(p) => {
                r.gib_ganz(tabelle::auswahl(g, p).first().copied().unwrap_or(-1));
                return Ok(());
            }
            _ if kleine::ist_stapel(g, p) => {
                r.gib_ganz(kleine::stelle_lesen(g, p));
                return Ok(());
            }
            Art::Menuepunkt if kontext::ist_radiopunkt(g, p) => {
                kontext::gruppe(g, p).iter().position(|&k| (g.gtk_check_menu_item_get_active)(k) != 0).map_or(-1, |i| i as c_int)
            }
            andere => return Err(falsche_art(r, andere, "hat keine Auswahl (Klappliste, Reiterwerk, Liste, Radioknopf, Tabelle, Stapel)")),
        }
    };
    r.gib_ganz(i as i64);
    Ok(())
}

// ------------------------------------------------------------ Eigenschaften

/// Ein GValue: der Typ und zwei Datenfelder (24 Bytes).
#[repr(C)]
struct GValue { typ: GType, daten: [u64; 2] }

const T_BOOLEAN: GType = 5 << 2;
const T_INT: GType = 6 << 2;
const T_UINT: GType = 7 << 2;
const T_LONG: GType = 8 << 2;
const T_ULONG: GType = 9 << 2;
const T_INT64: GType = 10 << 2;
const T_UINT64: GType = 11 << 2;
const T_ENUM: GType = 12 << 2;
const T_FLAGS: GType = 13 << 2;
const T_FLOAT: GType = 14 << 2;
const T_DOUBLE: GType = 15 << 2;
const T_STRING: GType = 16 << 2;
const T_OBJECT: GType = 20 << 2;

/// Die Eigenschaft `name` des Objekts: ihr GType und ob sie sich lesen und
/// schreiben laesst.
unsafe fn eigenschaft(r: &Ruf, g: &Gtk, p: P, name: &str) -> Result<(GType, bool, bool), Fehler> {
    let c = c_text(r, name)?;
    let klasse = *(p as *const P);
    let spec = (g.g_object_class_find_property)(klasse, c.as_ptr());
    if spec.is_null() {
        return Err(r.fehler(&format!("{} hat keine Eigenschaft '{}'", typname(g, typ_von(p)), name)));
    }
    // struct GParamSpec { GTypeInstance (1 Zeiger); const gchar *name;
    // GParamFlags flags; GType value_type; ... }
    let flags = *((spec as *const u8).add(16) as *const c_uint);
    let typ = *((spec as *const u8).add(24) as *const GType);
    Ok((typ, flags & 1 != 0, flags & 2 != 0))
}

fn set_property(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let name = r.text(1)?;
    let (p, _) = widget(r, 0)?;
    objekt_setzen(r, g, p, name, 2)
}

/// Die Eigenschaft `name` des Objekts `p` auf das Argument `i` setzen --
/// fuer Widgets, Auszeichnungen (GTK_TEXT_TAG_SET) und die Einstellungen von
/// GTK (GTK_SET_SETTING).
pub(crate) fn objekt_setzen(r: &Ruf, g: &Gtk, p: P, name: &str, i: usize) -> Result<(), Fehler> {
    let wert = *r.arg(i).ok_or_else(|| r.fehler("value fehlt"))?;
    unsafe {
        let (typ, _, schreibbar) = eigenschaft(r, g, p, name)?;
        if !schreibbar { return Err(r.fehler(&format!("die Eigenschaft '{}' laesst sich nur lesen", name))); }
        let grund = (g.g_type_fundamental)(typ);
        let mut v = GValue { typ: 0, daten: [0; 2] };
        let pv = &mut v as *mut GValue as P;
        (g.g_value_init)(pv, typ);
        // Ein Widget als Wert (die Eigenschaft "image" eines Knopfs ...); ein
        // Handle kommt beim Modul als INTEGER an.
        let ergebnis = if grund == T_OBJECT && matches!(wert.typ, typ::INTEGER | typ::HANDLE) {
            match r.handle::<Widget>(i, WIDGET) {
                Ok(w) if (g.g_type_is_a)(typ_von(w.p), typ) != 0 => { (g.g_value_set_object)(pv, w.p); Ok(()) }
                Ok(w) => Err(r.fehler(&format!("die Eigenschaft '{}' erwartet {}, nicht {}", name, typname(g, typ), typname(g, typ_von(w.p))))),
                Err(e) => Err(e),
            }
        } else {
            wert_setzen(r, g, pv, typ, grund, name, &wert)
        };
        if ergebnis.is_ok() {
            let c = c_text(r, name)?;
            (g.g_object_set_property)(p, c.as_ptr(), pv);
        }
        (g.g_value_unset)(pv);
        ergebnis
    }
}

/// Den Wert des Programms in den GValue, nach dem Grundtyp der Eigenschaft.
unsafe fn wert_setzen(r: &Ruf, g: &Gtk, pv: P, typ: GType, grund: GType, name: &str,
                      w: &drachenhauch_modul::DhArg) -> Result<(), Fehler> {
    let ganz = || -> Option<i64> {
        match w.typ { typ::INTEGER | typ::BOOLEAN => Some(w.ganz), typ::FLOAT if w.zahl.fract() == 0.0 => Some(w.zahl as i64), _ => None }
    };
    let zahl = || -> Option<f64> {
        match w.typ { typ::INTEGER => Some(w.ganz as f64), typ::FLOAT => Some(w.zahl), _ => None }
    };
    let text = || -> Option<String> {
        if w.typ == typ::STRING {
            let b = if w.laenge == 0 { &[][..] } else { std::slice::from_raw_parts(w.text, w.laenge) };
            Some(String::from_utf8_lossy(b).into_owned())
        } else { None }
    };
    let falsch = |was: &str| r.fehler(&format!("die Eigenschaft '{}' erwartet {}", name, was));
    let im = |n: i64, lo: i64, hi: i64| -> Result<i64, Fehler> {
        if n < lo || n > hi { Err(r.fehler(&format!("der Wert {} passt nicht in die Eigenschaft '{}'", n, name))) } else { Ok(n) }
    };
    match grund {
        T_BOOLEAN => match w.typ {
            typ::BOOLEAN => (g.g_value_set_boolean)(pv, (w.ganz != 0) as GBool),
            _ => return Err(falsch("BOOLEAN")),
        },
        T_INT => (g.g_value_set_int)(pv, im(ganz().ok_or_else(|| falsch("INTEGER"))?, i32::MIN as i64, i32::MAX as i64)? as c_int),
        T_UINT => (g.g_value_set_uint)(pv, im(ganz().ok_or_else(|| falsch("INTEGER"))?, 0, u32::MAX as i64)? as c_uint),
        T_LONG => (g.g_value_set_long)(pv, im(ganz().ok_or_else(|| falsch("INTEGER"))?, c_long::MIN as i64, c_long::MAX as i64)? as c_long),
        T_ULONG => (g.g_value_set_ulong)(pv, im(ganz().ok_or_else(|| falsch("INTEGER"))?, 0, if c_ulong::MAX as u64 > i64::MAX as u64 { i64::MAX } else { c_ulong::MAX as i64 })? as c_ulong),
        T_INT64 => (g.g_value_set_int64)(pv, ganz().ok_or_else(|| falsch("INTEGER"))?),
        T_UINT64 => (g.g_value_set_uint64)(pv, im(ganz().ok_or_else(|| falsch("INTEGER"))?, 0, i64::MAX)? as u64),
        T_FLOAT => (g.g_value_set_float)(pv, zahl().ok_or_else(|| falsch("eine Zahl"))? as f32),
        T_DOUBLE => (g.g_value_set_double)(pv, zahl().ok_or_else(|| falsch("eine Zahl"))?),
        T_STRING => {
            let t = text().ok_or_else(|| falsch("STRING"))?;
            let c = c_text(r, &t)?;
            (g.g_value_set_string)(pv, c.as_ptr())
        }
        T_ENUM => {
            let n = if let Some(t) = text() {
                let klasse = (g.g_type_class_ref)(typ);
                let c = c_text(r, &t)?;
                let mut e = (g.g_enum_get_value_by_nick)(klasse, c.as_ptr());
                if e.is_null() { e = (g.g_enum_get_value_by_name)(klasse, c.as_ptr()); }
                // struct GEnumValue { gint value; const gchar *value_name; const gchar *value_nick; }
                let n = if e.is_null() { None } else { Some(*(e as *const c_int)) };
                (g.g_type_class_unref)(klasse);
                n.ok_or_else(|| r.fehler(&format!("'{}' ist kein Wert von {} (Eigenschaft '{}')", t, typname(g, typ), name)))?
            } else {
                im(ganz().ok_or_else(|| falsch("einen Namen oder eine Zahl"))?, i32::MIN as i64, i32::MAX as i64)? as c_int
            };
            (g.g_value_set_enum)(pv, n)
        }
        T_FLAGS => {
            let n = if let Some(t) = text() {
                let klasse = (g.g_type_class_ref)(typ);
                let mut summe: c_uint = 0;
                let mut fehlt = None;
                for teil in t.split('|').map(str::trim).filter(|s| !s.is_empty()) {
                    let c = c_text(r, teil)?;
                    let f = (g.g_flags_get_value_by_nick)(klasse, c.as_ptr());
                    if f.is_null() { fehlt = Some(teil.to_string()); break; }
                    summe |= *(f as *const c_uint);
                }
                (g.g_type_class_unref)(klasse);
                if let Some(f) = fehlt {
                    return Err(r.fehler(&format!("'{}' ist kein Wert von {} (Eigenschaft '{}')", f, typname(g, typ), name)));
                }
                summe
            } else {
                im(ganz().ok_or_else(|| falsch("Namen mit | oder eine Zahl"))?, 0, u32::MAX as i64)? as c_uint
            };
            (g.g_value_set_flags)(pv, n)
        }
        // Eine Farbe ("underline-rgba" ...) wie in der CSS: "#b3541e",
        // "rgba(0,0,0,0.5)", "red". struct GdkRGBA sind vier gdouble.
        _ if typname(g, typ) == "GdkRGBA" => {
            let t = text().ok_or_else(|| falsch("STRING"))?;
            let c = c_text(r, &t)?;
            let mut farbe = [0.0f64; 4];
            if (g.gdk_rgba_parse)(farbe.as_mut_ptr() as P, c.as_ptr()) == 0 {
                return Err(r.fehler(&format!("'{}' ist kein Wert von {} (Eigenschaft '{}')", t, typname(g, typ), name)));
            }
            (g.g_value_set_boxed)(pv, farbe.as_mut_ptr() as P)
        }
        _ => return Err(r.fehler(&format!("die Eigenschaft '{}' hat den Typ {}, den GTK_SET_PROPERTY nicht setzt", name, typname(g, typ)))),
    }
    Ok(())
}

/// Was eine gelesene Eigenschaft ist.
pub(crate) enum Gelesen { Bool(bool), Ganz(i64), Zahl(f64), Text(String) }

impl Gelesen {
    fn als_text(self) -> String {
        match self {
            Gelesen::Bool(b) => if b { "TRUE".into() } else { "FALSE".into() },
            Gelesen::Ganz(n) => n.to_string(),
            Gelesen::Zahl(x) => x.to_string(),
            Gelesen::Text(t) => t,
        }
    }
}

fn eigenschaft_lesen(r: &Ruf) -> Result<Gelesen, Fehler> {
    let g = gtk(r)?;
    let name = r.text(1)?;
    let (p, _) = widget(r, 0)?;
    objekt_lesen(r, g, p, name)
}

pub(crate) fn objekt_lesen(r: &Ruf, g: &Gtk, p: P, name: &str) -> Result<Gelesen, Fehler> {
    unsafe {
        let (typ, lesbar, _) = eigenschaft(r, g, p, name)?;
        if !lesbar { return Err(r.fehler(&format!("die Eigenschaft '{}' laesst sich nicht lesen", name))); }
        let grund = (g.g_type_fundamental)(typ);
        let mut v = GValue { typ: 0, daten: [0; 2] };
        let pv = &mut v as *mut GValue as P;
        (g.g_value_init)(pv, typ);
        let c = c_text(r, name)?;
        (g.g_object_get_property)(p, c.as_ptr(), pv);
        let aus = match grund {
            T_BOOLEAN => Ok(Gelesen::Bool((g.g_value_get_boolean)(pv) != 0)),
            T_INT => Ok(Gelesen::Ganz((g.g_value_get_int)(pv) as i64)),
            T_UINT => Ok(Gelesen::Ganz((g.g_value_get_uint)(pv) as i64)),
            T_LONG => Ok(Gelesen::Ganz((g.g_value_get_long)(pv) as i64)),
            T_ULONG => Ok(Gelesen::Ganz((g.g_value_get_ulong)(pv) as i64)),
            T_INT64 => Ok(Gelesen::Ganz((g.g_value_get_int64)(pv))),
            T_UINT64 => Ok(Gelesen::Ganz((g.g_value_get_uint64)(pv) as i64)),
            T_FLOAT => Ok(Gelesen::Zahl((g.g_value_get_float)(pv) as f64)),
            T_DOUBLE => Ok(Gelesen::Zahl((g.g_value_get_double)(pv))),
            T_STRING => Ok(Gelesen::Text(aus_c((g.g_value_get_string)(pv)))),
            T_ENUM => {
                let n = (g.g_value_get_enum)(pv);
                let klasse = (g.g_type_class_ref)(typ);
                let e = (g.g_enum_get_value)(klasse, n);
                // der Spitzname (value_nick) steht an dritter Stelle
                let t = if e.is_null() { n.to_string() } else { aus_c(*((e as *const u8).add(16) as *const *const c_char)) };
                (g.g_type_class_unref)(klasse);
                Ok(Gelesen::Text(t))
            }
            T_FLAGS => Ok(Gelesen::Ganz((g.g_value_get_flags)(pv) as i64)),
            _ if typname(g, typ) == "GdkRGBA" => {
                let farbe = (g.g_value_get_boxed)(pv);
                Ok(Gelesen::Text(if farbe.is_null() { String::new() } else { aus_c_frei(g, (g.gdk_rgba_to_string)(farbe)) }))
            }
            _ => Err(r.fehler(&format!("die Eigenschaft '{}' hat den Typ {}, den GTK_GET_PROPERTY nicht liest", name, typname(g, typ)))),
        };
        (g.g_value_unset)(pv);
        aus
    }
}

fn get_property_text(r: &mut Ruf) -> Result<(), Fehler> {
    let t = eigenschaft_lesen(r)?.als_text();
    r.gib_text(&t);
    Ok(())
}

fn get_property_int(r: &mut Ruf) -> Result<(), Fehler> {
    match eigenschaft_lesen(r)? {
        Gelesen::Bool(b) => r.gib_ganz(b as i64),
        Gelesen::Ganz(n) => r.gib_ganz(n),
        Gelesen::Zahl(_) => return Err(r.fehler("die Eigenschaft ist eine Zahl mit Komma -- GTK_GET_PROPERTY_FLOAT")),
        Gelesen::Text(_) => return Err(r.fehler("die Eigenschaft ist ein Text oder Name -- GTK_GET_PROPERTY$")),
    }
    Ok(())
}

fn get_property_float(r: &mut Ruf) -> Result<(), Fehler> {
    match eigenschaft_lesen(r)? {
        Gelesen::Ganz(n) => r.gib_zahl(n as f64),
        Gelesen::Zahl(x) => r.gib_zahl(x),
        Gelesen::Bool(_) => return Err(r.fehler("die Eigenschaft ist ein Schalter -- GTK_GET_PROPERTY_BOOL")),
        Gelesen::Text(_) => return Err(r.fehler("die Eigenschaft ist ein Text oder Name -- GTK_GET_PROPERTY$")),
    }
    Ok(())
}

fn get_property_bool(r: &mut Ruf) -> Result<(), Fehler> {
    match eigenschaft_lesen(r)? {
        Gelesen::Bool(b) => r.gib_bool(b),
        _ => return Err(r.fehler("die Eigenschaft ist kein Schalter")),
    }
    Ok(())
}

// ------------------------------------------------------------ Aussehen

fn css(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let text = r.text(0)?;
    let name = if r.anzahl() > 1 { r.text(1)? } else { "" };
    unsafe {
        let anbieter = (g.gtk_css_provider_new)();
        let mut fehler: P = std::ptr::null_mut();
        let ok = (g.gtk_css_provider_load_from_data)(anbieter, text.as_ptr() as *const c_char, text.len() as isize, &mut fehler);
        if ok == 0 {
            (g.g_object_unref)(anbieter);
            return Err(r.fehler(&format!("CSS: {}", gerror(g, fehler))));
        }
        let schirm = (g.gdk_screen_get_default)();
        if schirm.is_null() {
            (g.g_object_unref)(anbieter);
            return Err(r.fehler("kein Bildschirm fuer CSS"));
        }
        // Mit Namen ersetzt die CSS die vorige dieses Namens (sie haengt dann
        // hinten an und gewinnt bei gleichem Vorrang wie jede neue).
        if !name.is_empty() {
            if let Some(alt) = CSS_NAMEN.with(|c| c.borrow_mut().remove(name)) {
                (g.gtk_style_context_remove_provider_for_screen)(schirm, alt as P);
                (g.g_object_unref)(alt as P);
            }
        }
        // 800 = GTK_STYLE_PROVIDER_PRIORITY_USER: vor dem Thema
        (g.gtk_style_context_add_provider_for_screen)(schirm, anbieter, 800);
        if name.is_empty() {
            (g.g_object_unref)(anbieter);
        } else {
            CSS_NAMEN.with(|c| c.borrow_mut().insert(name.to_string(), anbieter as usize));
        }
    }
    Ok(())
}

fn add_class(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let k = c_text(r, r.text(1)?)?;
    let (p, _) = widget(r, 0)?;
    unsafe { (g.gtk_style_context_add_class)((g.gtk_widget_get_style_context)(p), k.as_ptr()) };
    Ok(())
}

fn remove_class(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let k = c_text(r, r.text(1)?)?;
    let (p, _) = widget(r, 0)?;
    unsafe { (g.gtk_style_context_remove_class)((g.gtk_widget_get_style_context)(p), k.as_ptr()) };
    Ok(())
}

// ------------------------------------------------------------ Oberflaechen

fn builder(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let quelle = r.text(0)?;
    unsafe {
        let b = (g.gtk_builder_new)();
        let mut fehler: P = std::ptr::null_mut();
        let ok = if quelle.trim_start().starts_with('<') {
            (g.gtk_builder_add_from_string)(b, quelle.as_ptr() as *const c_char, quelle.len() as isize, &mut fehler)
        } else {
            let c = c_text(r, quelle)?;
            (g.gtk_builder_add_from_file)(b, c.as_ptr(), &mut fehler)
        };
        if ok == 0 {
            (g.g_object_unref)(b);
            return Err(r.fehler(&format!("die Oberflaeche laesst sich nicht laden: {}", gerror(g, fehler))));
        }
        BUILDER_FEHLER.with(|f| f.borrow_mut().take());
        (g.gtk_builder_connect_signals_full)(b, builder_verbinden as *const () as P, std::ptr::null_mut());
        if let Some(e) = BUILDER_FEHLER.with(|f| f.borrow_mut().take()) {
            (g.g_object_unref)(b);
            return Err(r.fehler(&e));
        }
        r.gib_handle(BUILDER, Box::new(Builder { p: b }));
    }
    Ok(())
}

fn builder_get(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let id = r.text(1)?;
    let c = c_text(r, id)?;
    let b: &mut Builder = r.handle(0, BUILDER)?;
    let bp = b.p;
    let p = unsafe { (g.gtk_builder_get_object)(bp, c.as_ptr()) };
    if p.is_null() { return Err(r.fehler(&format!("kein Objekt '{}' in der Oberflaeche", id))); }
    if !unsafe { ist(g, p, typen().widget) } {
        return Err(r.fehler(&format!("'{}' ist kein Widget, sondern {}", id, unsafe { typname(g, typ_von(p)) })));
    }
    neues(r, g, p)
}

fn builder_free(r: &mut Ruf) -> Result<(), Fehler> {
    r.handle_frei(0, BUILDER)?;
    Ok(())
}

// ------------------------------------------------------------ Dialoge

fn message(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(1)?)?;
    let art = if r.anzahl() > 2 { r.text(2)?.to_ascii_lowercase() } else { "info".into() };
    let (typ, knoepfe) = match art.as_str() {
        "info" => (0, 1),       // GTK_MESSAGE_INFO, GTK_BUTTONS_OK
        "warning" => (1, 1),
        "question" => (2, 4),   // GTK_BUTTONS_YES_NO
        "error" => (3, 1),
        andere => return Err(r.fehler(&format!("kind '{}' -- erwartet info, warning, question oder error", andere))),
    };
    let (ep, _) = widget(r, 0)?;
    let antwort = unsafe {
        // "%s": ein % im Text bleibt Text
        let d = (g.gtk_message_dialog_new)(ep, 1 | 2, typ, knoepfe, c"%s".as_ptr(), t.as_ptr());
        if d.is_null() { return Err(r.fehler("GTK hat den Dialog nicht angelegt")); }
        let a = (g.gtk_dialog_run)(d);
        (g.gtk_widget_destroy)(d);
        a
    };
    r.gib_text(match antwort { -5 => "ok", -6 => "cancel", -8 => "yes", -9 => "no", _ => "" });
    Ok(())
}

/// Ein Filter "Bilder|*.png;*.jpg" (Name vorn freiwillig) an die Dateiwahl.
unsafe fn filter_dran(r: &Ruf, g: &Gtk, wahl: P, filter: &str) -> Result<(), Fehler> {
    if filter.trim().is_empty() { return Ok(()); }
    let (name, muster) = match filter.split_once('|') { Some((n, m)) => (n, m), None => (filter, filter) };
    let f = (g.gtk_file_filter_new)();
    let n = c_text(r, name.trim())?;
    (g.gtk_file_filter_set_name)(f, n.as_ptr());
    for m in muster.split(';').map(str::trim).filter(|m| !m.is_empty()) {
        let c = c_text(r, m)?;
        (g.gtk_file_filter_add_pattern)(f, c.as_ptr());
    }
    (g.gtk_file_chooser_add_filter)(wahl, f);
    Ok(())
}

/// Wo die Dateiwahl aufgeht: GTK will einen vollen Pfad. Ein Ordner, den es
/// nicht (mehr) gibt, ist nur ein Wunsch -- dann entscheidet das System.
fn start_ordner(ordner: &str) -> Option<String> {
    if ordner.is_empty() { return None; }
    let voll = std::path::absolute(ordner).ok()?;
    if !voll.is_dir() { return None; }
    voll.to_str().map(str::to_string)
}

/// Was die Dateiwahl tut; die Zahl ist die GtkFileChooserAction.
#[derive(Clone, Copy, PartialEq)]
enum Wahl { Oeffnen = 0, Speichern = 1, Ordner = 2, Mehrere = 3 }

/// Die Dateiwahl des Systems; "" bzw. ein leeres Feld = abgebrochen.
/// Argumente: parent, title, dann je nach Art name (Speichern), filter
/// (nicht beim Ordner) und folder.
fn datei_waehlen(r: &mut Ruf, wahl: Wahl) -> Result<Vec<String>, Fehler> {
    let g = gtk(r)?;
    let text_oder = |i: usize| -> Result<&str, Fehler> { if r.anzahl() > i { r.text(i) } else { Ok("") } };
    let titel = text_oder(1)?;
    let titel = c_text(r, if !titel.is_empty() { titel } else {
        match wahl { Wahl::Speichern => "Speichern", Wahl::Ordner => "Ordner wählen", _ => "Öffnen" }
    })?;
    let (name, filter, ordner) = match wahl {
        Wahl::Speichern => (text_oder(2)?, text_oder(3)?, text_oder(4)?),
        Wahl::Ordner => ("", "", text_oder(2)?),
        _ => ("", text_oder(2)?, text_oder(3)?),
    };
    let ordner = match start_ordner(ordner) { Some(o) => Some(c_text(r, &o)?), None => None };
    let (ep, _) = widget(r, 0)?;
    let aktion = if wahl == Wahl::Mehrere { Wahl::Oeffnen } else { wahl } as c_int;
    let pfade = unsafe {
        let d = (g.gtk_file_chooser_native_new)(titel.as_ptr(), ep, aktion, std::ptr::null(), std::ptr::null());
        if d.is_null() { return Err(r.fehler("GTK hat die Dateiwahl nicht angelegt")); }
        if wahl == Wahl::Speichern {
            (g.gtk_file_chooser_set_do_overwrite_confirmation)(d, 1);
            if !name.is_empty() {
                let c = c_text(r, name)?;
                (g.gtk_file_chooser_set_current_name)(d, c.as_ptr());
            }
        }
        if wahl == Wahl::Mehrere { (g.gtk_file_chooser_set_select_multiple)(d, 1) }
        if let Some(o) = &ordner { (g.gtk_file_chooser_set_current_folder)(d, o.as_ptr()); }
        if let Err(e) = filter_dran(r, g, d, filter) { (g.g_object_unref)(d); return Err(e); }
        let antwort = (g.gtk_native_dialog_run)(d);
        let mut pfade = Vec::new();
        if antwort == -3 /* ACCEPT */ {
            // GSList { data, next } mit Texten, die der Rufer freigibt
            let liste = (g.gtk_file_chooser_get_filenames)(d);
            let mut l = liste;
            while !l.is_null() {
                pfade.push(aus_c_frei(g, *(l as *const *mut c_char)));
                l = *((l as *const P).add(1));
            }
            if !liste.is_null() { (g.g_slist_free)(liste) }
        }
        (g.g_object_unref)(d);
        pfade
    };
    Ok(pfade)
}

fn file_open(r: &mut Ruf) -> Result<(), Fehler> {
    let p = datei_waehlen(r, Wahl::Oeffnen)?;
    r.gib_text(p.first().map_or("", |s| s.as_str()));
    Ok(())
}

fn file_save(r: &mut Ruf) -> Result<(), Fehler> {
    let p = datei_waehlen(r, Wahl::Speichern)?;
    r.gib_text(p.first().map_or("", |s| s.as_str()));
    Ok(())
}

fn folder_open(r: &mut Ruf) -> Result<(), Fehler> {
    let p = datei_waehlen(r, Wahl::Ordner)?;
    r.gib_text(p.first().map_or("", |s| s.as_str()));
    Ok(())
}

fn files_open(r: &mut Ruf) -> Result<(), Fehler> {
    let p = datei_waehlen(r, Wahl::Mehrere)?;
    let werte: Vec<Wert> = p.into_iter().map(Wert::Text).collect();
    r.gib_feld(typ::STRING, &werte)
}

modul!("gtk",
    befehle: [
        befehl!("GTK_INIT", "GTK_INIT(path: STRING = \"\") AS BOOLEAN", init),
        befehl!("GTK_VERSION$", "GTK_VERSION$() AS STRING", version),
        befehl!("GTK_MAIN", "GTK_MAIN(handler: FUNCREF)", main),
        befehl!("GTK_QUIT", "GTK_QUIT()", quit),
        befehl!("GTK_ITERATE", "GTK_ITERATE() AS INTEGER", iterate),
        befehl!("GTK_WINDOW_COUNT", "GTK_WINDOW_COUNT() AS INTEGER", window_count),
        befehl!("GTK_TIMEOUT", "GTK_TIMEOUT(ms: INTEGER, tag)", timeout),
        befehl!("GTK_CONNECT", "GTK_CONNECT(widget: GTKWIDGET, signal: STRING, tag)", connect),
        befehl!("GTK_SHOW", "GTK_SHOW(widget: GTKWIDGET)", show),
        befehl!("GTK_FREE", "GTK_FREE(widget: GTKWIDGET)", free),
        befehl!("GTK_GET_TYPE$", "GTK_GET_TYPE$(widget: GTKWIDGET) AS STRING", get_type),
        befehl!("GTK_GET_WIDTH", "GTK_GET_WIDTH(widget: GTKWIDGET) AS INTEGER", get_width),
        befehl!("GTK_GET_HEIGHT", "GTK_GET_HEIGHT(widget: GTKWIDGET) AS INTEGER", get_height),
        befehl!("GTK_WINDOW", "GTK_WINDOW(title: STRING, width: INTEGER = 400, height: INTEGER = 300) AS GTKWIDGET", window),
        befehl!("GTK_BOX", "GTK_BOX(vertical: BOOLEAN = TRUE, spacing: INTEGER = 6) AS GTKWIDGET", kiste),
        befehl!("GTK_GRID", "GTK_GRID(spacing: INTEGER = 6) AS GTKWIDGET", raster),
        befehl!("GTK_NOTEBOOK", "GTK_NOTEBOOK() AS GTKWIDGET", notebook),
        befehl!("GTK_NOTEBOOK_ADD", "GTK_NOTEBOOK_ADD(notebook: GTKWIDGET, child: GTKWIDGET, label: STRING) AS INTEGER", notebook_add),
        befehl!("GTK_NOTEBOOK_REMOVE", "GTK_NOTEBOOK_REMOVE(notebook: GTKWIDGET, page: INTEGER)", reiter::remove),
        befehl!("GTK_NOTEBOOK_COUNT", "GTK_NOTEBOOK_COUNT(notebook: GTKWIDGET) AS INTEGER", reiter::count),
        befehl!("GTK_NOTEBOOK_INDEX", "GTK_NOTEBOOK_INDEX(notebook: GTKWIDGET, child: GTKWIDGET) AS INTEGER", reiter::index),
        befehl!("GTK_NOTEBOOK_GET_PAGE", "GTK_NOTEBOOK_GET_PAGE(notebook: GTKWIDGET, page: INTEGER) AS GTKWIDGET", reiter::get_page),
        befehl!("GTK_NOTEBOOK_SET_LABEL", "GTK_NOTEBOOK_SET_LABEL(notebook: GTKWIDGET, page: INTEGER, label: STRING)", reiter::set_label),
        befehl!("GTK_NOTEBOOK_GET_LABEL$", "GTK_NOTEBOOK_GET_LABEL$(notebook: GTKWIDGET, page: INTEGER) AS STRING", reiter::get_label),
        befehl!("GTK_NOTEBOOK_SET_CLOSABLE", "GTK_NOTEBOOK_SET_CLOSABLE(notebook: GTKWIDGET, page: INTEGER, tag)", reiter::set_closable),
        befehl!("GTK_NOTEBOOK_CLOSE_SEND", "GTK_NOTEBOOK_CLOSE_SEND(notebook: GTKWIDGET, page: INTEGER)", reiter::close_send),
        befehl!("GTK_NOTEBOOK_GET_CLOSING", "GTK_NOTEBOOK_GET_CLOSING() AS GTKWIDGET", reiter::get_closing),
        befehl!("GTK_NOTEBOOK_SET_REORDERABLE", "GTK_NOTEBOOK_SET_REORDERABLE(notebook: GTKWIDGET, on: BOOLEAN)", reiter::set_reorderable),
        befehl!("GTK_NOTEBOOK_GET_REORDERABLE", "GTK_NOTEBOOK_GET_REORDERABLE(notebook: GTKWIDGET, page: INTEGER) AS BOOLEAN", reiter::get_reorderable),
        befehl!("GTK_NOTEBOOK_MOVE", "GTK_NOTEBOOK_MOVE(notebook: GTKWIDGET, page: INTEGER, to: INTEGER)", reiter::move_page),
        befehl!("GTK_SCROLLED", "GTK_SCROLLED() AS GTKWIDGET", scrolled),
        befehl!("GTK_SCROLL_TO", "GTK_SCROLL_TO(widget: GTKWIDGET)", ziehen::scroll_to),
        befehl!("GTK_DRAG_SOURCE", "GTK_DRAG_SOURCE(widget: GTKWIDGET, text: STRING)", ziehen::drag_source),
        befehl!("GTK_DROP_TARGET", "GTK_DROP_TARGET(widget: GTKWIDGET, tag)", ziehen::drop_target),
        befehl!("GTK_DROP_SEND", "GTK_DROP_SEND(widget: GTKWIDGET, text: STRING, x: INTEGER = 0, y: INTEGER = 0)", ziehen::drop_send),
        befehl!("GTK_DROP_FILES", "GTK_DROP_FILES(widget: GTKWIDGET, tag)", ziehen::drop_files),
        befehl!("GTK_DROP_FILES_SEND", "GTK_DROP_FILES_SEND(widget: GTKWIDGET, files: ARRAY, x: INTEGER = 0, y: INTEGER = 0)", ziehen::drop_files_send),
        befehl!("GTK_DROP_ACCEPTS", "GTK_DROP_ACCEPTS(widget: GTKWIDGET, kind: STRING) AS BOOLEAN", ziehen::drop_accepts),
        befehl!("GTK_DRAG_GET_FILES", "GTK_DRAG_GET_FILES() AS ARRAY OF STRING", ziehen::drag_get_files),
        befehl!("GTK_DRAG_GET_TEXT$", "GTK_DRAG_GET_TEXT$() AS STRING", ziehen::drag_get_text),
        befehl!("GTK_DRAG_GET_X", "GTK_DRAG_GET_X() AS INTEGER", ziehen::drag_get_x),
        befehl!("GTK_DRAG_GET_Y", "GTK_DRAG_GET_Y() AS INTEGER", ziehen::drag_get_y),
        befehl!("GTK_FRAME", "GTK_FRAME(label: STRING = \"\") AS GTKWIDGET", frame),
        befehl!("GTK_ADD", "GTK_ADD(parent: GTKWIDGET, child: GTKWIDGET, expand: BOOLEAN = FALSE)", add),
        befehl!("GTK_ATTACH", "GTK_ATTACH(grid: GTKWIDGET, child: GTKWIDGET, column: INTEGER, row: INTEGER, width: INTEGER = 1, height: INTEGER = 1)", attach),
        befehl!("GTK_BUTTON", "GTK_BUTTON(label: STRING, icon: STRING = \"\") AS GTKWIDGET", knopf),
        befehl!("GTK_TOGGLE_BUTTON", "GTK_TOGGLE_BUTTON(label: STRING, icon: STRING = \"\", checked: BOOLEAN = FALSE) AS GTKWIDGET", toggle_button),
        befehl!("GTK_ICON", "GTK_ICON(name: STRING, size: INTEGER = 16) AS GTKWIDGET", icon),
        befehl!("GTK_ICON_PATH_ADD", "GTK_ICON_PATH_ADD(path: STRING)", icon_path_add),
        befehl!("GTK_LISTBOX", "GTK_LISTBOX() AS GTKWIDGET", listbox),
        befehl!("GTK_LISTBOX_CLEAR", "GTK_LISTBOX_CLEAR(listbox: GTKWIDGET)", listbox_clear),
        befehl!("GTK_HEADERBAR", "GTK_HEADERBAR(window: GTKWIDGET, title: STRING = \"\", subtitle: STRING = \"\") AS GTKWIDGET", headerbar),
        befehl!("GTK_HEADERBAR_ADD", "GTK_HEADERBAR_ADD(headerbar: GTKWIDGET, child: GTKWIDGET, end: BOOLEAN = FALSE)", headerbar_add),
        befehl!("GTK_MENU_BUTTON", "GTK_MENU_BUTTON(icon: STRING = \"open-menu-symbolic\") AS GTKWIDGET", menu_button),
        befehl!("GTK_PANED", "GTK_PANED(vertical: BOOLEAN = FALSE) AS GTKWIDGET", paned),
        befehl!("GTK_EXPANDER", "GTK_EXPANDER(label: STRING, expanded: BOOLEAN = FALSE) AS GTKWIDGET", kleine::expander),
        befehl!("GTK_SWITCH", "GTK_SWITCH(on: BOOLEAN = FALSE) AS GTKWIDGET", kleine::switch),
        befehl!("GTK_SPINNER", "GTK_SPINNER(on: BOOLEAN = FALSE) AS GTKWIDGET", kleine::spinner),
        befehl!("GTK_PROGRESS_PULSE", "GTK_PROGRESS_PULSE(progress: GTKWIDGET, step: FLOAT = 0.1)", kleine::progress_pulse),
        befehl!("GTK_STACK", "GTK_STACK() AS GTKWIDGET", kleine::stack),
        befehl!("GTK_STACK_ADD", "GTK_STACK_ADD(stack: GTKWIDGET, child: GTKWIDGET, name: STRING, title: STRING = \"\") AS INTEGER", kleine::stack_add),
        befehl!("GTK_STACK_SWITCHER", "GTK_STACK_SWITCHER(stack: GTKWIDGET) AS GTKWIDGET", kleine::stack_switcher),
        befehl!("GTK_TOOLBAR", "GTK_TOOLBAR() AS GTKWIDGET", leisten::toolbar),
        befehl!("GTK_TOOLBAR_ADD", "GTK_TOOLBAR_ADD(toolbar: GTKWIDGET, label: STRING, icon: STRING = \"\", tag = \"\", position: INTEGER = -1) AS GTKWIDGET", leisten::toolbar_add),
        befehl!("GTK_TOOLBAR_COUNT", "GTK_TOOLBAR_COUNT(toolbar: GTKWIDGET) AS INTEGER", leisten::toolbar_count),
        befehl!("GTK_TOOLBAR_INDEX", "GTK_TOOLBAR_INDEX(toolbar: GTKWIDGET, item: GTKWIDGET) AS INTEGER", leisten::toolbar_index),
        befehl!("GTK_STATUSBAR", "GTK_STATUSBAR() AS GTKWIDGET", leisten::statusbar),
        befehl!("GTK_STATUSBAR_PUSH", "GTK_STATUSBAR_PUSH(statusbar: GTKWIDGET, text: STRING)", leisten::statusbar_push),
        befehl!("GTK_STATUSBAR_POP", "GTK_STATUSBAR_POP(statusbar: GTKWIDGET)", leisten::statusbar_pop),
        befehl!("GTK_REVEALER", "GTK_REVEALER() AS GTKWIDGET", revealer),
        befehl!("GTK_WINDOW_SET_PARENT", "GTK_WINDOW_SET_PARENT(window: GTKWIDGET, parent = NIL, modal: BOOLEAN = FALSE)", fenster::set_parent),
        befehl!("GTK_WINDOW_GET_PARENT", "GTK_WINDOW_GET_PARENT(window: GTKWIDGET) AS GTKWIDGET", fenster::get_parent),
        befehl!("GTK_WINDOW_SET_SIZE", "GTK_WINDOW_SET_SIZE(window: GTKWIDGET, width: INTEGER, height: INTEGER)", fenster::set_size),
        befehl!("GTK_WINDOW_GET_WIDTH", "GTK_WINDOW_GET_WIDTH(window: GTKWIDGET) AS INTEGER", fenster::get_width),
        befehl!("GTK_WINDOW_GET_HEIGHT", "GTK_WINDOW_GET_HEIGHT(window: GTKWIDGET) AS INTEGER", fenster::get_height),
        befehl!("GTK_WINDOW_SET_POSITION", "GTK_WINDOW_SET_POSITION(window: GTKWIDGET, x: INTEGER, y: INTEGER)", fenster::set_position),
        befehl!("GTK_WINDOW_GET_X", "GTK_WINDOW_GET_X(window: GTKWIDGET) AS INTEGER", fenster::get_x),
        befehl!("GTK_WINDOW_GET_Y", "GTK_WINDOW_GET_Y(window: GTKWIDGET) AS INTEGER", fenster::get_y),
        befehl!("GTK_WINDOW_SET_MAXIMIZED", "GTK_WINDOW_SET_MAXIMIZED(window: GTKWIDGET, on: BOOLEAN)", fenster::set_maximized),
        befehl!("GTK_WINDOW_GET_MAXIMIZED", "GTK_WINDOW_GET_MAXIMIZED(window: GTKWIDGET) AS BOOLEAN", fenster::get_maximized),
        befehl!("GTK_WINDOW_SET_ICON", "GTK_WINDOW_SET_ICON(window: GTKWIDGET, icon: STRING)", fenster::set_icon),
        befehl!("GTK_WINDOW_GET_ICON$", "GTK_WINDOW_GET_ICON$(window: GTKWIDGET) AS STRING", fenster::get_icon),
        befehl!("GTK_WINDOW_SET_FULLSCREEN", "GTK_WINDOW_SET_FULLSCREEN(window: GTKWIDGET, on: BOOLEAN)", window_set_fullscreen),
        befehl!("GTK_SET_SETTING", "GTK_SET_SETTING(name: STRING, value)", set_setting),
        befehl!("GTK_GET_SETTING$", "GTK_GET_SETTING$(name: STRING) AS STRING", get_setting),
        befehl!("GTK_BUTTON_CLICK", "GTK_BUTTON_CLICK(button: GTKWIDGET)", button_click),
        befehl!("GTK_LABEL", "GTK_LABEL(text: STRING) AS GTKWIDGET", beschriftung),
        befehl!("GTK_ENTRY", "GTK_ENTRY(text: STRING = \"\") AS GTKWIDGET", feld),
        befehl!("GTK_TABLE", "GTK_TABLE(columns: ARRAY, multiple: BOOLEAN = FALSE) AS GTKWIDGET", tabelle::table),
        befehl!("GTK_TABLE_ADD", "GTK_TABLE_ADD(table: GTKWIDGET, cells: ARRAY, parent: INTEGER = -1, id: INTEGER = -1) AS INTEGER", tabelle::add),
        befehl!("GTK_TABLE_SET", "GTK_TABLE_SET(table: GTKWIDGET, row: INTEGER, column: INTEGER, text: STRING)", tabelle::set),
        befehl!("GTK_TABLE_GET$", "GTK_TABLE_GET$(table: GTKWIDGET, row: INTEGER, column: INTEGER) AS STRING", tabelle::get),
        befehl!("GTK_TABLE_REMOVE", "GTK_TABLE_REMOVE(table: GTKWIDGET, row: INTEGER)", tabelle::remove),
        befehl!("GTK_TABLE_CLEAR", "GTK_TABLE_CLEAR(table: GTKWIDGET)", tabelle::clear),
        befehl!("GTK_TABLE_ROWS", "GTK_TABLE_ROWS(table: GTKWIDGET, parent: INTEGER = -1) AS ARRAY OF INTEGER", tabelle::rows),
        befehl!("GTK_TABLE_PARENT", "GTK_TABLE_PARENT(table: GTKWIDGET, row: INTEGER) AS INTEGER", tabelle::parent),
        befehl!("GTK_TABLE_EXPAND", "GTK_TABLE_EXPAND(table: GTKWIDGET, row: INTEGER = -1, on: BOOLEAN = TRUE)", tabelle::expand),
        befehl!("GTK_TABLE_IS_EXPANDED", "GTK_TABLE_IS_EXPANDED(table: GTKWIDGET, row: INTEGER) AS BOOLEAN", tabelle::is_expanded),
        befehl!("GTK_TABLE_SELECT", "GTK_TABLE_SELECT(table: GTKWIDGET, row: INTEGER, on: BOOLEAN = TRUE)", tabelle::select),
        befehl!("GTK_TABLE_SELECTION", "GTK_TABLE_SELECTION(table: GTKWIDGET) AS ARRAY OF INTEGER", tabelle::selection),
        befehl!("GTK_TABLE_SORT", "GTK_TABLE_SORT(table: GTKWIDGET, column: INTEGER, descending: BOOLEAN = FALSE)", tabelle::sort),
        befehl!("GTK_TABLE_EDITABLE", "GTK_TABLE_EDITABLE(table: GTKWIDGET, column: INTEGER, tag)", tabelle::editable),
        befehl!("GTK_TABLE_EDIT_SEND", "GTK_TABLE_EDIT_SEND(table: GTKWIDGET, row: INTEGER, column: INTEGER, text: STRING)", tabelle::edit_send),
        befehl!("GTK_TABLE_EDITED_ROW", "GTK_TABLE_EDITED_ROW() AS INTEGER", tabelle::edited_row),
        befehl!("GTK_TABLE_EDITED_COLUMN", "GTK_TABLE_EDITED_COLUMN() AS INTEGER", tabelle::edited_column),
        befehl!("GTK_CALENDAR", "GTK_CALENDAR(date: STRING = \"\") AS GTKWIDGET", kalender::calendar),
        befehl!("GTK_CALENDAR_MARK", "GTK_CALENDAR_MARK(calendar: GTKWIDGET, day: INTEGER, on: BOOLEAN = TRUE)", kalender::mark),
        befehl!("GTK_CALENDAR_IS_MARKED", "GTK_CALENDAR_IS_MARKED(calendar: GTKWIDGET, day: INTEGER) AS BOOLEAN", kalender::is_marked),
        befehl!("GTK_CHECKBOX", "GTK_CHECKBOX(label: STRING, checked: BOOLEAN = FALSE) AS GTKWIDGET", checkbox),
        befehl!("GTK_RADIO", "GTK_RADIO(label: STRING, group = NIL, checked: BOOLEAN = FALSE) AS GTKWIDGET", radio),
        befehl!("GTK_DROPDOWN", "GTK_DROPDOWN(items: ARRAY) AS GTKWIDGET", dropdown),
        befehl!("GTK_DROPDOWN_ENTRY", "GTK_DROPDOWN_ENTRY(items: ARRAY, text: STRING = \"\") AS GTKWIDGET", vorschlag::dropdown_entry),
        befehl!("GTK_ENTRY_COMPLETION", "GTK_ENTRY_COMPLETION(entry: GTKWIDGET, items: ARRAY, anywhere: BOOLEAN = FALSE)", vorschlag::completion),
        befehl!("GTK_ENTRY_SUGGESTIONS", "GTK_ENTRY_SUGGESTIONS(entry: GTKWIDGET) AS ARRAY OF STRING", vorschlag::suggestions),
        befehl!("GTK_DROPDOWN_ADD", "GTK_DROPDOWN_ADD(dropdown: GTKWIDGET, text: STRING)", dropdown_add),
        befehl!("GTK_DROPDOWN_CLEAR", "GTK_DROPDOWN_CLEAR(dropdown: GTKWIDGET)", dropdown_clear),
        befehl!("GTK_TEXTAREA", "GTK_TEXTAREA() AS GTKWIDGET", textarea),
        befehl!("GTK_TEXT_GET_CURSOR", "GTK_TEXT_GET_CURSOR(widget: GTKWIDGET) AS INTEGER", puffer::get_cursor),
        befehl!("GTK_TEXT_SET_CURSOR", "GTK_TEXT_SET_CURSOR(widget: GTKWIDGET, pos: INTEGER)", puffer::set_cursor),
        befehl!("GTK_TEXT_GET_SELECTION_START", "GTK_TEXT_GET_SELECTION_START(widget: GTKWIDGET) AS INTEGER", puffer::selection_start),
        befehl!("GTK_TEXT_GET_SELECTION_END", "GTK_TEXT_GET_SELECTION_END(widget: GTKWIDGET) AS INTEGER", puffer::selection_end),
        befehl!("GTK_TEXT_SELECT", "GTK_TEXT_SELECT(widget: GTKWIDGET, start: INTEGER, end: INTEGER)", puffer::select),
        befehl!("GTK_TEXT_INSERT", "GTK_TEXT_INSERT(widget: GTKWIDGET, text: STRING)", puffer::insert),
        befehl!("GTK_TEXT_MOVE_SELECTION", "GTK_TEXT_MOVE_SELECTION(widget: GTKWIDGET, pos: INTEGER)", puffer::move_selection),
        befehl!("GTK_TEXT_REPLACE", "GTK_TEXT_REPLACE(widget: GTKWIDGET, start: INTEGER, end: INTEGER, text: STRING)", puffer::replace),
        befehl!("GTK_TEXT_POS_AT", "GTK_TEXT_POS_AT(widget: GTKWIDGET, x: INTEGER = -1, y: INTEGER = -1) AS INTEGER", puffer::pos_at),
        befehl!("GTK_TEXT_GET_MENU", "GTK_TEXT_GET_MENU(widget: GTKWIDGET) AS GTKWIDGET", puffer::get_menu),
        befehl!("GTK_TEXT_SCROLL_TO", "GTK_TEXT_SCROLL_TO(widget: GTKWIDGET, pos: INTEGER, align: FLOAT = -1)", puffer::scroll_to),
        befehl!("GTK_TEXT_TAG_SET", "GTK_TEXT_TAG_SET(widget: GTKWIDGET, name: STRING, property: STRING, value)", puffer::tag_set),
        befehl!("GTK_TEXT_TAG_APPLY", "GTK_TEXT_TAG_APPLY(widget: GTKWIDGET, name: STRING, start: INTEGER, end: INTEGER)", puffer::tag_apply),
        befehl!("GTK_TEXT_TAG_REMOVE", "GTK_TEXT_TAG_REMOVE(widget: GTKWIDGET, name: STRING = \"\", start: INTEGER = 0, end: INTEGER = -1)", puffer::tag_remove),
        befehl!("GTK_TEXT_HAS_TAG", "GTK_TEXT_HAS_TAG(widget: GTKWIDGET, name: STRING, pos: INTEGER) AS BOOLEAN", puffer::has_tag),
        befehl!("GTK_TEXT_IMAGE_SET", "GTK_TEXT_IMAGE_SET(widget: GTKWIDGET, pos: INTEGER, path: STRING, width: INTEGER, height: INTEGER)", blattbild::set),
        befehl!("GTK_TEXT_IMAGE_CLEAR", "GTK_TEXT_IMAGE_CLEAR(widget: GTKWIDGET)", blattbild::clear),
        befehl!("GTK_TEXT_IMAGE_AT", "GTK_TEXT_IMAGE_AT(widget: GTKWIDGET, x: INTEGER = -1, y: INTEGER = -1) AS INTEGER", blattbild::at),
        befehl!("GTK_SNAPSHOT", "GTK_SNAPSHOT(widget: GTKWIDGET, path: STRING)", blattbild::snapshot),
        befehl!("GTK_CANVAS", "GTK_CANVAS() AS GTKWIDGET", zeichnen::canvas),
        befehl!("GTK_CANVAS_SAVE", "GTK_CANVAS_SAVE(canvas: GTKWIDGET, path: STRING, width: FLOAT, height: FLOAT, scale: FLOAT = 1.0)", zeichnen::save),
        befehl!("GTK_REDRAW", "GTK_REDRAW(widget: GTKWIDGET)", zeichnen::redraw),
        befehl!("GTK_SET_CURSOR", "GTK_SET_CURSOR(widget: GTKWIDGET, name: STRING)", zeichnen::set_cursor),
        befehl!("GTK_DRAW_SCALE", "GTK_DRAW_SCALE(scale: FLOAT, x: FLOAT = 0.0, y: FLOAT = 0.0)", zeichnen::scale),
        befehl!("GTK_DRAW_ROTATE", "GTK_DRAW_ROTATE(degrees: FLOAT, x: FLOAT = 0.0, y: FLOAT = 0.0)", zeichnen::rotate),
        befehl!("GTK_DRAW_LINE", "GTK_DRAW_LINE(x1: FLOAT, y1: FLOAT, x2: FLOAT, y2: FLOAT, color: STRING, width: FLOAT = 1.0, dash: FLOAT = 0.0)", zeichnen::line),
        befehl!("GTK_DRAW_CURVE", "GTK_DRAW_CURVE(x1: FLOAT, y1: FLOAT, x2: FLOAT, y2: FLOAT, x3: FLOAT, y3: FLOAT, x4: FLOAT, y4: FLOAT, color: STRING, width: FLOAT = 1.0, dash: FLOAT = 0.0)", zeichnen::curve),
        befehl!("GTK_DRAW_RECT", "GTK_DRAW_RECT(x: FLOAT, y: FLOAT, width: FLOAT, height: FLOAT, color: STRING, radius: FLOAT = 0.0, line: FLOAT = 0.0)", zeichnen::rect),
        befehl!("GTK_DRAW_CIRCLE", "GTK_DRAW_CIRCLE(x: FLOAT, y: FLOAT, r: FLOAT, color: STRING, line: FLOAT = 0.0)", zeichnen::circle),
        befehl!("GTK_DRAW_POLYGON", "GTK_DRAW_POLYGON(points: ARRAY OF FLOAT, color: STRING, line: FLOAT = 0.0)", zeichnen::polygon),
        befehl!("GTK_DRAW_TEXT", "GTK_DRAW_TEXT(text: STRING, x: FLOAT, y: FLOAT, color: STRING, font: STRING = \"\", width: FLOAT = 0.0, align: STRING = \"left\", lines: INTEGER = 1)", zeichnen::text),
        befehl!("GTK_DRAW_IMAGE", "GTK_DRAW_IMAGE(path: STRING, x: FLOAT, y: FLOAT, width: FLOAT, height: FLOAT, radius: FLOAT = 0.0, opacity: FLOAT = 1.0)", zeichnen::image),
        befehl!("GTK_DRAW_TEXT_WIDTH", "GTK_DRAW_TEXT_WIDTH(text: STRING, font: STRING = \"\") AS FLOAT", zeichnen::text_width),
        befehl!("GTK_EVENT_GET_X", "GTK_EVENT_GET_X() AS FLOAT", zeichnen::event_x),
        befehl!("GTK_EVENT_GET_Y", "GTK_EVENT_GET_Y() AS FLOAT", zeichnen::event_y),
        befehl!("GTK_EVENT_GET_BUTTON", "GTK_EVENT_GET_BUTTON() AS INTEGER", zeichnen::event_button),
        befehl!("GTK_EVENT_GET_CLICKS", "GTK_EVENT_GET_CLICKS() AS INTEGER", zeichnen::event_clicks),
        befehl!("GTK_EVENT_GET_SCROLL", "GTK_EVENT_GET_SCROLL() AS FLOAT", zeichnen::event_scroll),
        befehl!("GTK_EVENT_GET_KEY$", "GTK_EVENT_GET_KEY$() AS STRING", zeichnen::event_key),
        befehl!("GTK_EVENT_HAS", "GTK_EVENT_HAS(key: STRING) AS BOOLEAN", zeichnen::event_has),
        befehl!("GTK_EVENT_SEND", "GTK_EVENT_SEND(widget: GTKWIDGET, signal: STRING, x: FLOAT = 0.0, y: FLOAT = 0.0, button: INTEGER = 1, clicks: INTEGER = 1, keys: STRING = \"\") AS BOOLEAN", zeichnen::event_send),
        befehl!("GTK_TEXT_UNDO", "GTK_TEXT_UNDO(widget: GTKWIDGET) AS BOOLEAN", puffer::undo),
        befehl!("GTK_TEXT_REDO", "GTK_TEXT_REDO(widget: GTKWIDGET) AS BOOLEAN", puffer::redo),
        befehl!("GTK_TEXT_CAN_UNDO", "GTK_TEXT_CAN_UNDO(widget: GTKWIDGET) AS BOOLEAN", puffer::can_undo),
        befehl!("GTK_TEXT_CAN_REDO", "GTK_TEXT_CAN_REDO(widget: GTKWIDGET) AS BOOLEAN", puffer::can_redo),
        befehl!("GTK_TEXT_UNDO_CLEAR", "GTK_TEXT_UNDO_CLEAR(widget: GTKWIDGET)", puffer::undo_clear),
        befehl!("GTK_SLIDER", "GTK_SLIDER(min: FLOAT, max: FLOAT, step: FLOAT = 1, vertical: BOOLEAN = FALSE) AS GTKWIDGET", slider),
        befehl!("GTK_SPINBUTTON", "GTK_SPINBUTTON(min: FLOAT, max: FLOAT, step: FLOAT = 1) AS GTKWIDGET", spinbutton),
        befehl!("GTK_PROGRESS", "GTK_PROGRESS() AS GTKWIDGET", progress),
        befehl!("GTK_IMAGE", "GTK_IMAGE(path, width: INTEGER = -1, height: INTEGER = -1) AS GTKWIDGET", bilder::image),
        befehl!("GTK_IMAGE_SET", "GTK_IMAGE_SET(image: GTKWIDGET, path, width: INTEGER = -1, height: INTEGER = -1)", bilder::image_set),
        befehl!("GTK_IMAGE_GET_WIDTH", "GTK_IMAGE_GET_WIDTH(image: GTKWIDGET) AS INTEGER", bilder::get_width),
        befehl!("GTK_IMAGE_GET_HEIGHT", "GTK_IMAGE_GET_HEIGHT(image: GTKWIDGET) AS INTEGER", bilder::get_height),
        befehl!("GTK_SEPARATOR", "GTK_SEPARATOR(vertical: BOOLEAN = FALSE) AS GTKWIDGET", separator),
        befehl!("GTK_MENUBAR", "GTK_MENUBAR() AS GTKWIDGET", menubar),
        befehl!("GTK_SHORTCUT", "GTK_SHORTCUT(keys: STRING, tag)", shortcut),
        befehl!("GTK_CONTEXT_MENU", "GTK_CONTEXT_MENU(widget: GTKWIDGET) AS GTKWIDGET", kontext::context_menu),
        befehl!("GTK_MENU_RADIO", "GTK_MENU_RADIO(menu: GTKWIDGET, label: STRING, group = NIL, tag: STRING = \"\", checked: BOOLEAN = FALSE) AS GTKWIDGET", kontext::menu_radio),
        befehl!("GTK_POPOVER", "GTK_POPOVER(widget: GTKWIDGET) AS GTKWIDGET", kontext::popover),
        befehl!("GTK_SHORTCUT_SEND", "GTK_SHORTCUT_SEND(window: GTKWIDGET, keys: STRING) AS BOOLEAN", shortcut_send),
        befehl!("GTK_MENU", "GTK_MENU(parent: GTKWIDGET, label: STRING) AS GTKWIDGET", menu),
        befehl!("GTK_MENU_ITEM", "GTK_MENU_ITEM(menu: GTKWIDGET, label: STRING, tag: STRING = \"\", shortcut: STRING = \"\", position: INTEGER = -1) AS GTKWIDGET", menu_item),
        befehl!("GTK_MENU_CHECK", "GTK_MENU_CHECK(menu: GTKWIDGET, label: STRING, tag: STRING = \"\", shortcut: STRING = \"\", checked: BOOLEAN = FALSE) AS GTKWIDGET", menu_check),
        befehl!("GTK_SET_TEXT", "GTK_SET_TEXT(widget: GTKWIDGET, text: STRING)", set_text),
        befehl!("GTK_GET_TEXT$", "GTK_GET_TEXT$(widget: GTKWIDGET) AS STRING", get_text),
        befehl!("GTK_SET_VALUE", "GTK_SET_VALUE(widget: GTKWIDGET, value: FLOAT)", set_value),
        befehl!("GTK_GET_VALUE", "GTK_GET_VALUE(widget: GTKWIDGET) AS FLOAT", get_value),
        befehl!("GTK_SET_CHECKED", "GTK_SET_CHECKED(widget: GTKWIDGET, checked: BOOLEAN)", set_checked),
        befehl!("GTK_GET_CHECKED", "GTK_GET_CHECKED(widget: GTKWIDGET) AS BOOLEAN", get_checked),
        befehl!("GTK_SET_SELECTED", "GTK_SET_SELECTED(widget: GTKWIDGET, index: INTEGER)", set_selected),
        befehl!("GTK_GET_SELECTED", "GTK_GET_SELECTED(widget: GTKWIDGET) AS INTEGER", get_selected),
        befehl!("GTK_SET_PROPERTY", "GTK_SET_PROPERTY(widget: GTKWIDGET, name: STRING, value)", set_property),
        befehl!("GTK_GET_PROPERTY$", "GTK_GET_PROPERTY$(widget: GTKWIDGET, name: STRING) AS STRING", get_property_text),
        befehl!("GTK_GET_PROPERTY_INT", "GTK_GET_PROPERTY_INT(widget: GTKWIDGET, name: STRING) AS INTEGER", get_property_int),
        befehl!("GTK_GET_PROPERTY_FLOAT", "GTK_GET_PROPERTY_FLOAT(widget: GTKWIDGET, name: STRING) AS FLOAT", get_property_float),
        befehl!("GTK_GET_PROPERTY_BOOL", "GTK_GET_PROPERTY_BOOL(widget: GTKWIDGET, name: STRING) AS BOOLEAN", get_property_bool),
        befehl!("GTK_CSS", "GTK_CSS(css: STRING, name: STRING = \"\")", css),
        befehl!("GTK_ADD_CLASS", "GTK_ADD_CLASS(widget: GTKWIDGET, class: STRING)", add_class),
        befehl!("GTK_REMOVE_CLASS", "GTK_REMOVE_CLASS(widget: GTKWIDGET, class: STRING)", remove_class),
        befehl!("GTK_BUILDER", "GTK_BUILDER(source: STRING) AS GTKBUILDER", builder),
        befehl!("GTK_BUILDER_GET", "GTK_BUILDER_GET(builder: GTKBUILDER, id: STRING) AS GTKWIDGET", builder_get),
        befehl!("GTK_BUILDER_FREE", "GTK_BUILDER_FREE(builder: GTKBUILDER)", builder_free),
        befehl!("GTK_DIALOG", "GTK_DIALOG(parent: GTKWIDGET, title: STRING, buttons: ARRAY, width: INTEGER = -1, height: INTEGER = -1) AS GTKWIDGET", dialog::dialog),
        befehl!("GTK_DIALOG_RUN", "GTK_DIALOG_RUN(dialog: GTKWIDGET) AS INTEGER", dialog::run),
        befehl!("GTK_DIALOG_RESPOND", "GTK_DIALOG_RESPOND(dialog: GTKWIDGET, index: INTEGER)", dialog::respond),
        befehl!("GTK_DIALOG_RUNNING", "GTK_DIALOG_RUNNING() AS GTKWIDGET", dialog::running),
        befehl!("GTK_INPUT$", "GTK_INPUT$(parent: GTKWIDGET, text: STRING, value: STRING = \"\", title: STRING = \"\") AS STRING", dialog::input),
        befehl!("GTK_COLOR_BUTTON", "GTK_COLOR_BUTTON(color: STRING = \"#000000\") AS GTKWIDGET", wahl::color_button),
        befehl!("GTK_FONT_BUTTON", "GTK_FONT_BUTTON(font: STRING = \"Sans 12\") AS GTKWIDGET", wahl::font_button),
        befehl!("GTK_COLOR_CHOOSE$", "GTK_COLOR_CHOOSE$(parent: GTKWIDGET, color: STRING = \"\", title: STRING = \"\") AS STRING", wahl::color_choose),
        befehl!("GTK_FONT_CHOOSE$", "GTK_FONT_CHOOSE$(parent: GTKWIDGET, font: STRING = \"\", title: STRING = \"\") AS STRING", wahl::font_choose),
        befehl!("GTK_MESSAGE$", "GTK_MESSAGE$(parent: GTKWIDGET, text: STRING, kind: STRING = \"info\") AS STRING", message),
        befehl!("GTK_FILE_OPEN$", "GTK_FILE_OPEN$(parent: GTKWIDGET, title: STRING = \"\", filter: STRING = \"\", folder: STRING = \"\") AS STRING", file_open),
        befehl!("GTK_FILES_OPEN", "GTK_FILES_OPEN(parent: GTKWIDGET, title: STRING = \"\", filter: STRING = \"\", folder: STRING = \"\") AS ARRAY OF STRING", files_open),
        befehl!("GTK_FOLDER_OPEN$", "GTK_FOLDER_OPEN$(parent: GTKWIDGET, title: STRING = \"\", folder: STRING = \"\") AS STRING", folder_open),
        befehl!("GTK_FILE_SAVE$", "GTK_FILE_SAVE$(parent: GTKWIDGET, title: STRING = \"\", name: STRING = \"\", filter: STRING = \"\", folder: STRING = \"\") AS STRING", file_save),
    ],
    arten: [art!("GTKWIDGET", "GTK_FREE", Widget), art!("GTKBUILDER", "GTK_BUILDER_FREE", Builder)],
    abi: 3);

// Befehle, in denen GTK ein Signal ausloesen kann -- und damit eine Funktion
// rufen, die GTK_CONNECT/GTK_TIMEOUT haelt (docs/intern/entwurf-module-3.md).
// Fehlt hier einer, meldet die Laufzeit es beim ersten Signal mit Namen.
ruft_code![
    "GTK_MAIN", "GTK_QUIT", "GTK_ITERATE", "GTK_SHOW", "GTK_FREE", "GTK_NOTEBOOK_ADD", "GTK_ADD", "GTK_ATTACH",
    "GTK_BUTTON_CLICK", "GTK_DROPDOWN_ADD", "GTK_DROPDOWN_CLEAR", "GTK_MENU", "GTK_MENU_ITEM", "GTK_SET_TEXT",
    "GTK_SET_VALUE", "GTK_SET_CHECKED", "GTK_SET_SELECTED", "GTK_SET_PROPERTY", "GTK_CSS", "GTK_ADD_CLASS",
    "GTK_REMOVE_CLASS", "GTK_BUILDER_FREE", "GTK_MESSAGE$", "GTK_FILE_OPEN$", "GTK_FILE_SAVE$",
    "GTK_MENU_CHECK", "GTK_LISTBOX_CLEAR", "GTK_HEADERBAR", "GTK_HEADERBAR_ADD", "GTK_WINDOW_SET_FULLSCREEN",
    "GTK_SET_SETTING", "GTK_TEXT_SET_CURSOR", "GTK_TEXT_SELECT", "GTK_TEXT_INSERT", "GTK_TEXT_REPLACE", "GTK_TEXT_MOVE_SELECTION",
    "GTK_TEXT_SCROLL_TO", "GTK_TEXT_TAG_SET", "GTK_TEXT_TAG_APPLY", "GTK_TEXT_TAG_REMOVE", "GTK_TEXT_UNDO",
    "GTK_TEXT_IMAGE_SET", "GTK_TEXT_IMAGE_CLEAR", "GTK_SNAPSHOT", "GTK_CANVAS_SAVE", "GTK_EVENT_SEND",
    "GTK_TEXT_REDO", "GTK_DRAG_SOURCE", "GTK_DROP_TARGET", "GTK_RADIO", "GTK_FILES_OPEN", "GTK_FOLDER_OPEN$", "GTK_DROP_FILES", "GTK_CALENDAR",
    "GTK_DIALOG_RUN", "GTK_DIALOG_RESPOND", "GTK_INPUT$", "GTK_TABLE_ADD", "GTK_TABLE_SET", "GTK_TABLE_REMOVE",
    "GTK_TABLE_CLEAR", "GTK_TABLE_EXPAND", "GTK_TABLE_SELECT", "GTK_TABLE_SORT", "GTK_TABLE_EDIT_SEND",
    "GTK_COLOR_CHOOSE$", "GTK_FONT_CHOOSE$", "GTK_SHORTCUT", "GTK_SHORTCUT_SEND", "GTK_MENU_RADIO", "GTK_TOOLBAR_ADD",
    "GTK_NOTEBOOK_REMOVE", "GTK_NOTEBOOK_SET_CLOSABLE", "GTK_NOTEBOOK_CLOSE_SEND", "GTK_NOTEBOOK_MOVE",
    "GTK_WINDOW_SET_SIZE", "GTK_WINDOW_SET_POSITION", "GTK_WINDOW_SET_MAXIMIZED", "GTK_WINDOW_SET_PARENT",
];

doku!(
    befehle: [
        ("GTK_INIT", "laedt GTK 3; FALSE, wenn es keinen Bildschirm gibt", "loads GTK 3; FALSE if there is no display"),
        ("GTK_VERSION$", "die Fassung von GTK, etwa \"3.24.41\"", "the GTK version, such as \"3.24.41\""),
        ("GTK_MAIN", "die Schleife von GTK; jedes Signal ruft handler(tag$, signal$), das letzte Fenster beendet sie", "GTK's main loop; each signal calls handler(tag$, signal$), closing the last window ends it"),
        ("GTK_QUIT", "beendet GTK_MAIN", "ends GTK_MAIN"),
        ("GTK_ITERATE", "arbeitet ab, was ansteht; Signale werden Ereignisse (MODULE_EVENT_NEXT(\"gtk\"))", "processes what is pending; signals become events (MODULE_EVENT_NEXT(\"gtk\"))"),
        ("GTK_WINDOW_COUNT", "wie viele Fenster offen sind", "how many windows are open"),
        ("GTK_TIMEOUT", "nach ms Millisekunden einmal das Signal \"timeout\" mit dem Kennwort -- oder ruft die Funktion tag()", "after ms milliseconds, the signal \"timeout\" with the tag, once -- or calls the function tag()"),
        ("GTK_CONNECT", "verbindet ein Signal (\"clicked\", \"changed\", \"notify::label\" ...) mit einem Kennwort oder einer Funktion tag(widget), die das Signal ruft; TRUE aus ihr ist die Antwort an GTK", "connects a signal (\"clicked\", \"changed\", \"notify::label\" ...) to a tag or to a function tag(widget) that the signal calls; TRUE from it is the answer to GTK"),
        ("GTK_SHOW", "zeigt das Widget samt Kindern", "shows the widget and its children"),
        ("GTK_FREE", "zerstoert das Widget und gibt das Handle frei", "destroys the widget and frees the handle"),
        ("GTK_GET_TYPE$", "der GTK-Typ, etwa \"GtkButton\"", "the GTK type, such as \"GtkButton\""),
        ("GTK_GET_WIDTH", "die Breite, die GTK dem Widget gegeben hat", "the width GTK allocated to the widget"),
        ("GTK_GET_HEIGHT", "die Hoehe, die GTK dem Widget gegeben hat", "the height GTK allocated to the widget"),
        ("GTK_WINDOW", "ein Fenster (mit 10 Punkten Rand)", "a window (with a 10 pixel border)"),
        ("GTK_BOX", "eine Kiste: Kinder unter- oder nebeneinander", "a box: children stacked or side by side"),
        ("GTK_GRID", "ein Raster: Kinder nach Spalte und Zeile (GTK_ATTACH)", "a grid: children by column and row (GTK_ATTACH)"),
        ("GTK_NOTEBOOK", "ein Reiterwerk (GTK_NOTEBOOK_ADD)", "a notebook with tabs (GTK_NOTEBOOK_ADD)"),
        ("GTK_NOTEBOOK_ADD", "eine Seite mit Beschriftung; liefert ihre Stelle", "adds a page with a label; returns its index"),
        ("GTK_NOTEBOOK_REMOVE", "nimmt eine Seite weg (das Kind bleibt als Handle erhalten); die folgenden ruecken nach", "removes a page (the child stays a valid handle); the following pages move up"),
        ("GTK_NOTEBOOK_COUNT", "wie viele Seiten es gibt", "how many pages there are"),
        ("GTK_NOTEBOOK_INDEX", "wo das Kind gerade steht (ab 0), -1 = nicht in diesem Reiterwerk", "where the child is now (from 0), -1 = not in this notebook"),
        ("GTK_NOTEBOOK_GET_PAGE", "das Kind der Seite", "the child of the page"),
        ("GTK_NOTEBOOK_SET_LABEL", "benennt den Reiter einer Seite um", "renames the tab of a page"),
        ("GTK_NOTEBOOK_GET_LABEL$", "die Beschriftung des Reiters", "the label of the tab"),
        ("GTK_NOTEBOOK_SET_CLOSABLE", "ein Knopf zum Schliessen im Reiter: er meldet \"close\" mit dem Kennwort oder ruft tag(kind) -- weg nimmt die Seite erst GTK_NOTEBOOK_REMOVE; \"\" = kein Knopf mehr", "a close button in the tab: it reports \"close\" with the tag or calls tag(child) -- the page goes only with GTK_NOTEBOOK_REMOVE; \"\" = no button any more"),
        ("GTK_NOTEBOOK_CLOSE_SEND", "drueckt den Knopf zum Schliessen (fuer Tests)", "presses the close button (for tests)"),
        ("GTK_NOTEBOOK_GET_CLOSING", "das Kind der Seite, deren Knopf zum Schliessen zuletzt gedrueckt wurde, sonst NIL", "the child of the page whose close button was pressed last, otherwise NIL"),
        ("GTK_NOTEBOOK_SET_REORDERABLE", "laesst die Reiter mit der Maus umordnen (alle, auch spaetere); Signal \"page-reordered\"", "lets the user reorder the tabs with the mouse (all, later ones too); signal \"page-reordered\""),
        ("GTK_NOTEBOOK_GET_REORDERABLE", "laesst sich der Reiter dieser Seite mit der Maus verschieben?", "can the tab of this page be moved with the mouse?"),
        ("GTK_NOTEBOOK_MOVE", "stellt eine Seite an die Stelle to (-1 = ans Ende)", "moves a page to position to (-1 = to the end)"),
        ("GTK_SCROLLED", "ein Rollbereich fuer ein grosses Kind", "a scrolled area for a large child"),
        ("GTK_SCROLL_TO", "rollt das Widget in Sicht, in jedem Rollbereich um es herum", "scrolls the widget into view, in every scrolled area around it"),
        ("GTK_DRAG_SOURCE", "das Widget laesst sich mit der Maus ziehen und nimmt text mit; ein Bild von ihm haengt am Zeiger; \"\" = nicht mehr", "the widget can be dragged with the mouse and carries text; a picture of it follows the pointer; \"\" = no longer"),
        ("GTK_DROP_TARGET", "hier laesst sich ablegen, was aus GTK_DRAG_SOURCE kommt: danach das Signal \"drop\" mit dem Kennwort -- oder ruft die Funktion tag(widget); \"\" = nicht mehr. Unterwegs: GTK_CONNECT mit \"drag-motion\", \"drag-leave\"", "takes what comes from GTK_DRAG_SOURCE: then the signal \"drop\" with the tag -- or calls the function tag(widget); \"\" = no longer. On the way: GTK_CONNECT with \"drag-motion\", \"drag-leave\""),
        ("GTK_DROP_SEND", "legt text an x, y auf dem Ziel ab, als haette es die Maus getan", "drops text at x, y on the target, as if the mouse had done it"),
        ("GTK_DRAG_GET_TEXT$", "was gezogen wird oder zuletzt wurde", "what is being dragged, or was last"),
        ("GTK_DROP_FILES", "hier lassen sich Dateien aus dem Dateimanager ablegen (kopiert, nie verschoben): danach das Signal \"drop-files\" mit dem Kennwort -- oder ruft die Funktion tag(widget); die Pfade liefert GTK_DRAG_GET_FILES. \"\" = nicht mehr; geht zusammen mit GTK_DROP_TARGET", "files from the file manager can be dropped here (copied, never moved): then the signal \"drop-files\" with the tag -- or calls the function tag(widget); GTK_DRAG_GET_FILES returns the paths. \"\" = no longer; works together with GTK_DROP_TARGET"),
        ("GTK_DROP_FILES_SEND", "legt Dateien ab, als kaemen sie aus dem Dateimanager (fuer Tests, wie GTK_DROP_SEND)", "drops files as if they came from the file manager (for tests, like GTK_DROP_SEND)"),
        ("GTK_DROP_ACCEPTS", "nimmt das Widget kind an: \"text\" (aus GTK_DRAG_SOURCE), \"files\" (aus dem Dateimanager) oder \"plain\" (einfacher Text aus jedem Programm, wie ihn ein Textbereich annimmt)? Gefragt wird GTK selbst", "does the widget take kind: \"text\" (from GTK_DRAG_SOURCE), \"files\" (from the file manager) or \"plain\" (plain text from any program, as a text area takes it)? GTK itself is asked"),
        ("GTK_DRAG_GET_FILES", "die zuletzt abgelegten Dateien, mit vollem Pfad", "the files dropped last, with full paths"),
        ("GTK_DRAG_GET_X", "wo im Ziel der Zeiger beim Ziehen steht oder abgelegt hat, von links", "where in the target the pointer is while dragging, or dropped, from the left"),
        ("GTK_DRAG_GET_Y", "dasselbe von oben", "the same from the top"),
        ("GTK_FRAME", "ein Rahmen mit Beschriftung", "a frame with a label"),
        ("GTK_ADD", "ein Kind in eine Kiste oder einen Behaelter; expand: es waechst mit", "adds a child to a box or container; expand: it grows"),
        ("GTK_ATTACH", "ein Kind ins Raster an Spalte, Zeile", "attaches a child to the grid at column, row"),
        ("GTK_BUTTON", "ein Knopf (\"_Speichern\": Alt+S), wahlweise mit Sinnbild (\"document-save-symbolic\"); ohne Beschriftung nur das Sinnbild", "a button (\"_Save\": Alt+S), optionally with an icon (\"document-save-symbolic\"); without a label just the icon"),
        ("GTK_TOGGLE_BUTTON", "ein Umschaltknopf (\"toggled\"), mit Sinnbild wie GTK_BUTTON; GTK_GET_CHECKED/GTK_SET_CHECKED", "a toggle button (\"toggled\"), with an icon like GTK_BUTTON; GTK_GET_CHECKED/GTK_SET_CHECKED"),
        ("GTK_ICON", "ein Sinnbild aus dem Thema in size Punkten", "an icon from the theme, size pixels"),
        ("GTK_ICON_PATH_ADD", "ein Ordner mit eigenen Sinnbildern (Aufbau wie hicolor/scalable/actions)", "a folder with icons of your own (laid out like hicolor/scalable/actions)"),
        ("GTK_LISTBOX", "eine Liste: Kinder mit GTK_ADD, Auswahl mit GTK_GET_SELECTED (\"row-selected\", \"row-activated\")", "a list: children with GTK_ADD, selection with GTK_GET_SELECTED (\"row-selected\", \"row-activated\")"),
        ("GTK_LISTBOX_CLEAR", "leert die Liste", "removes all rows"),
        ("GTK_HEADERBAR", "eine Kopfleiste statt der Titelleiste des Fensters, mit Titel und Untertitel (GTK_SET_PROPERTY \"subtitle\")", "a header bar in place of the window's title bar, with title and subtitle (GTK_SET_PROPERTY \"subtitle\")"),
        ("GTK_HEADERBAR_ADD", "ein Kind in die Kopfleiste, links oder mit end rechts", "adds a child to the header bar, on the left or with end on the right"),
        ("GTK_MENU_BUTTON", "ein Knopf mit Sinnbild, der ein Menue aufklappt (GTK_MENU(knopf, \"\"))", "a button with an icon that pops up a menu (GTK_MENU(button, \"\"))"),
        ("GTK_PANED", "zwei Flaechen mit verschiebbarem Teiler (zwei GTK_ADD, Eigenschaft \"position\")", "two panes with a movable divider (two GTK_ADD, property \"position\")"),
        ("GTK_EXPANDER", "ein Behaelter mit Kopfzeile, der sein Kind auf- und zuklappt; offen = GTK_SET_CHECKED/GET_CHECKED, die Kopfzeile GTK_SET_TEXT; Signal \"notify::expanded\"", "a container with a heading that folds its child open and shut; open = GTK_SET_CHECKED/GET_CHECKED, the heading GTK_SET_TEXT; signal \"notify::expanded\""),
        ("GTK_SWITCH", "ein Schalter an/aus (GTK_SET_CHECKED/GET_CHECKED); Signal \"notify::active\"", "an on/off switch (GTK_SET_CHECKED/GET_CHECKED); signal \"notify::active\""),
        ("GTK_SPINNER", "ein Ladekringel; GTK_SET_CHECKED laesst ihn drehen oder anhalten", "a busy spinner; GTK_SET_CHECKED starts or stops it"),
        ("GTK_PROGRESS_PULSE", "laesst einen Fortschrittsbalken einen Schritt pulsieren -- wenn unbekannt ist, wie lange es dauert; GTK_GET_VALUE liefert dann -1, bis GTK_SET_VALUE wieder einen Anteil setzt", "moves a progress bar one pulse step -- when nobody knows how long it takes; GTK_GET_VALUE gives -1 until GTK_SET_VALUE sets a fraction again"),
        ("GTK_STACK", "ein Stapel: immer nur eine Seite sichtbar, gewechselt mit GTK_SET_TEXT (Name), GTK_SET_SELECTED (Stelle) oder einem GTK_STACK_SWITCHER", "a stack: one page visible at a time, switched with GTK_SET_TEXT (name), GTK_SET_SELECTED (position) or a GTK_STACK_SWITCHER"),
        ("GTK_STACK_ADD", "legt eine Seite in den Stapel; title steht auf dem Umschalter (sonst der Name); liefert ihre Stelle", "puts a page into the stack; title shows on the switcher (otherwise the name); returns its position"),
        ("GTK_STACK_SWITCHER", "eine Knopfreihe, die die Seiten eines Stapels umschaltet", "a row of buttons that switches the pages of a stack"),
        ("GTK_TOOLBAR", "eine Werkzeugleiste; Knoepfe mit GTK_TOOLBAR_ADD, andere Widgets mit GTK_ADD (expand dehnt sie)", "a toolbar; buttons with GTK_TOOLBAR_ADD, other widgets with GTK_ADD (expand stretches them)"),
        ("GTK_TOOLBAR_ADD", "ein Knopf in der Werkzeugleiste mit Sinnbild (Name aus dem Thema), Tooltip = label; tag ist ein Kennwort oder eine Funktion fuer \"clicked\"; \"-\" = Trenner; GTK_SET_TEXT aendert die Beschriftung, GTK_BUTTON_CLICK drueckt ihn", "a toolbar button with an icon (name from the theme), tooltip = label; tag is a tag or a function for \"clicked\"; \"-\" = separator; GTK_SET_TEXT changes the label, GTK_BUTTON_CLICK presses it"),
        ("GTK_TOOLBAR_COUNT", "wie viele Teile (Knoepfe, Trenner, Widgets) die Werkzeugleiste hat", "how many items (buttons, separators, widgets) the toolbar has"),
        ("GTK_TOOLBAR_INDEX", "wo ein Teil steht (ab 0), auch ein mit GTK_ADD hineingelegtes Widget; -1 = nicht in dieser Leiste", "where an item is (from 0), also a widget added with GTK_ADD; -1 = not in this toolbar"),
        ("GTK_STATUSBAR", "eine Statusleiste; GTK_SET_TEXT ersetzt alle Meldungen, GTK_GET_TEXT$ liefert die gezeigte", "a status bar; GTK_SET_TEXT replaces all messages, GTK_GET_TEXT$ gives the one shown"),
        ("GTK_STATUSBAR_PUSH", "legt eine voruebergehende Meldung ueber die gezeigte", "puts a temporary message over the one shown"),
        ("GTK_STATUSBAR_POP", "nimmt die oberste Meldung weg; darunter erscheint wieder die vorige", "removes the top message; the previous one shows again"),
        ("GTK_REVEALER", "blendet sein Kind ein und aus (Eigenschaft \"reveal-child\", \"transition-type\")", "shows and hides its child with a transition (property \"reveal-child\", \"transition-type\")"),
        ("GTK_WINDOW_SET_PARENT", "stellt das Fenster ueber parent (immer davor, beim ersten Zeigen mittig darueber, geht mit ihm zu); modal sperrt parent solange; NIL = frei", "puts the window above parent (always in front, centred on it when first shown, closes with it); modal blocks parent meanwhile; NIL = free again"),
        ("GTK_WINDOW_GET_PARENT", "das Fenster darunter, sonst NIL", "the window below, otherwise NIL"),
        ("GTK_WINDOW_SET_SIZE", "die Groesse des Fensters (ohne Rand und Schatten der Fensterverwaltung)", "the size of the window (without the border and shadow of the window manager)"),
        ("GTK_WINDOW_GET_WIDTH", "die Breite, wie GTK_WINDOW_SET_SIZE sie nimmt -- zum Merken bis zum naechsten Start", "the width as GTK_WINDOW_SET_SIZE takes it -- to remember until the next start"),
        ("GTK_WINDOW_GET_HEIGHT", "die Hoehe, wie GTK_WINDOW_SET_SIZE sie nimmt", "the height as GTK_WINDOW_SET_SIZE takes it"),
        ("GTK_WINDOW_SET_POSITION", "wohin das Fenster auf dem Schirm kommt (links oben)", "where the window goes on the screen (top left)"),
        ("GTK_WINDOW_GET_X", "wo das Fenster steht, waagerecht", "where the window is, horizontally"),
        ("GTK_WINDOW_GET_Y", "wo das Fenster steht, senkrecht", "where the window is, vertically"),
        ("GTK_WINDOW_SET_MAXIMIZED", "maximiert das Fenster oder stellt es wieder her (die Fensterverwaltung tut es, nicht sofort)", "maximizes or restores the window (the window manager does it, not at once)"),
        ("GTK_WINDOW_GET_MAXIMIZED", "ist das Fenster maximiert?", "is the window maximized?"),
        ("GTK_WINDOW_SET_ICON", "das Symbol des Fensters: eine Bilddatei oder der Name eines Sinnbilds (\"text-editor\"); \"\" = keins", "the window icon: an image file or the name of an icon (\"text-editor\"); \"\" = none"),
        ("GTK_WINDOW_GET_ICON$", "was GTK_WINDOW_SET_ICON gesetzt hat; \"\" = keins", "what GTK_WINDOW_SET_ICON set; \"\" = none"),
        ("GTK_WINDOW_SET_FULLSCREEN", "Vollbild an oder aus", "turns full screen on or off"),
        ("GTK_SET_SETTING", "setzt eine Einstellung von GTK (\"gtk-application-prefer-dark-theme\", \"gtk-theme-name\" ...)", "sets a GTK setting (\"gtk-application-prefer-dark-theme\", \"gtk-theme-name\" ...)"),
        ("GTK_GET_SETTING$", "eine Einstellung von GTK als Text", "a GTK setting as text"),
        ("GTK_BUTTON_CLICK", "drueckt den Knopf (Signal \"clicked\")", "clicks the button (signal \"clicked\")"),
        ("GTK_LABEL", "eine Beschriftung", "a label"),
        ("GTK_ENTRY", "ein Eingabefeld (\"changed\", \"activate\")", "a text entry (\"changed\", \"activate\")"),
        ("GTK_TABLE", "eine Tabelle mit den Spaltenkoepfen columns, auch ein Baum (GtkTreeView); Zeilen tragen eine feste Nummer. Klick auf einen Kopf sortiert, natuerlich (2 vor 10). Signale \"changed\" (Auswahl), \"row-activated\" (Doppelklick, Enter)", "a table with the column headers columns, also a tree (GtkTreeView); rows carry a fixed number. Clicking a header sorts, naturally (2 before 10). Signals \"changed\" (selection), \"row-activated\" (double click, Enter)"),
        ("GTK_TABLE_ADD", "haengt eine Zeile an (unter parent, -1 = oben) und liefert ihre Nummer: id oder, bei -1, die naechste freie; Zahlen werden Text", "appends a row (below parent, -1 = top level) and returns its number: id or, with -1, the next free one; numbers become text"),
        ("GTK_TABLE_SET", "setzt den Text einer Zelle", "sets the text of a cell"),
        ("GTK_TABLE_GET$", "der Text einer Zelle", "the text of a cell"),
        ("GTK_TABLE_REMOVE", "entfernt die Zeile samt allem darunter", "removes the row and everything below it"),
        ("GTK_TABLE_CLEAR", "leert die Tabelle; Nummern zaehlen wieder ab 1", "empties the table; numbers count from 1 again"),
        ("GTK_TABLE_ROWS", "die Nummern der Zeilen unter parent (-1 = oben), wie sie gerade angezeigt sind", "the numbers of the rows below parent (-1 = top level), in the order shown"),
        ("GTK_TABLE_PARENT", "die Nummer der Zeile darueber, -1 = oben", "the number of the row above, -1 = top level"),
        ("GTK_TABLE_EXPAND", "klappt eine Zeile auf oder zu; -1 = alle", "expands or collapses a row; -1 = all"),
        ("GTK_TABLE_IS_EXPANDED", "ist die Zeile aufgeklappt?", "is the row expanded?"),
        ("GTK_TABLE_SELECT", "waehlt eine Zeile dazu oder ab (bei multiple); GTK_SET_SELECTED waehlt sie allein, -1 = keine", "adds a row to the selection or removes it (with multiple); GTK_SET_SELECTED selects it alone, -1 = none"),
        ("GTK_TABLE_SELECTION", "die Nummern aller gewaehlten Zeilen, in der Reihenfolge der Anzeige", "the numbers of all selected rows, in the order shown"),
        ("GTK_TABLE_SORT", "sortiert nach einer Spalte wie ein Klick auf ihren Kopf; -1 = nicht mehr (die Reihenfolge bleibt)", "sorts by a column like a click on its header; -1 = no longer (the order stays)"),
        ("GTK_TABLE_EDITABLE", "macht eine Spalte bearbeitbar: nach einer Eingabe steht der Text in der Zelle, dann das Signal \"edited\" mit dem Kennwort -- oder ruft die Funktion tag(table); \"\" = nicht mehr", "makes a column editable: after an edit the text is in the cell, then the signal \"edited\" with the tag -- or calls the function tag(table); \"\" = no longer"),
        ("GTK_TABLE_EDIT_SEND", "bearbeitet eine Zelle wie eine Eingabe (fuer Tests)", "edits a cell like typing would (for tests)"),
        ("GTK_TABLE_EDITED_ROW", "die Zeile der letzten Bearbeitung", "the row of the last edit"),
        ("GTK_TABLE_EDITED_COLUMN", "die Spalte der letzten Bearbeitung", "the column of the last edit"),
        ("GTK_CALENDAR", "ein Kalender, ohne date auf heute; GTK_GET_TEXT$/GTK_SET_TEXT lesen und setzen den Tag als \"JJJJ-MM-TT\" (\"day-selected\", \"day-selected-double-click\", \"month-changed\")", "a calendar, without date on today; GTK_GET_TEXT$/GTK_SET_TEXT read and set the day as \"YYYY-MM-DD\" (\"day-selected\", \"day-selected-double-click\", \"month-changed\")"),
        ("GTK_CALENDAR_MARK", "hebt einen Tag des gezeigten Monats hervor (on = FALSE nimmt es ab, day 0 alle); die Marken bleiben beim Blaettern stehen -- neu setzen in \"month-changed\"", "highlights a day of the month shown (on = FALSE removes it, day 0 all); marks stay when the month changes -- set them again on \"month-changed\""),
        ("GTK_CALENDAR_IS_MARKED", "ist der Tag hervorgehoben?", "is the day highlighted?"),
        ("GTK_CHECKBOX", "ein Kaestchen (\"toggled\")", "a check box (\"toggled\")"),
        ("GTK_RADIO", "ein Radioknopf; group = ein Knopf der Gruppe, ohne ihn beginnt eine neue, deren erster gewaehlt ist. \"toggled\" kommt beim alten und beim neuen; welcher gewaehlt ist, sagt GTK_GET_SELECTED (ab 0, in der Reihenfolge des Anlegens)", "a radio button; group = a button of the group, without it a new group starts whose first is selected. \"toggled\" comes for the old and the new one; GTK_GET_SELECTED tells which is selected (from 0, in the order they were made)"),
        ("GTK_DROPDOWN", "eine Klappliste mit den Eintraegen (\"changed\")", "a drop-down with the items (\"changed\")"),
        ("GTK_DROPDOWN_ENTRY", "eine Klappliste, in die man auch schreiben kann (\"changed\" auch beim Tippen); GTK_GET_TEXT$/GTK_SET_TEXT = der Text, GTK_GET_SELECTED = -1, wenn er in keinem Eintrag steht", "a drop-down one can also type into (\"changed\" also while typing); GTK_GET_TEXT$/GTK_SET_TEXT = the text, GTK_GET_SELECTED = -1 if it is not one of the items"),
        ("GTK_ENTRY_COMPLETION", "schlaegt beim Tippen in einem Feld (oder GTK_DROPDOWN_ENTRY) passende Eintraege vor, ohne Gross/klein; anywhere = auch mitten im Eintrag statt nur am Anfang; leeres items nimmt die Vorschlaege ab", "suggests matching items while typing in an entry (or GTK_DROPDOWN_ENTRY), ignoring case; anywhere = also inside an item instead of only at its start; empty items removes the suggestions"),
        ("GTK_ENTRY_SUGGESTIONS", "was GTK_ENTRY_COMPLETION zum Text im Feld gerade vorschlaegt, in der Reihenfolge von items", "what GTK_ENTRY_COMPLETION currently suggests for the text in the entry, in the order of items"),
        ("GTK_DROPDOWN_ADD", "haengt einen Eintrag an", "appends an item"),
        ("GTK_DROPDOWN_CLEAR", "leert die Klappliste", "removes all items"),
        ("GTK_TEXTAREA", "ein Textbereich mit mehreren Zeilen; nimmt auch die Signale seines Puffers (\"changed\", \"notify::cursor-position\")", "a multi-line text area; also takes the signals of its buffer (\"changed\", \"notify::cursor-position\")"),
        ("GTK_TEXT_GET_CURSOR", "wo die Schreibmarke steht (Zeichen ab 0, wie MID$)", "where the cursor is (characters from 0, like MID$)"),
        ("GTK_TEXT_SET_CURSOR", "setzt die Schreibmarke und rollt sie in Sicht; -1 = ans Ende", "places the cursor and scrolls it into view; -1 = at the end"),
        ("GTK_TEXT_GET_SELECTION_START", "Anfang der Auswahl (ohne Auswahl die Schreibmarke)", "start of the selection (the cursor if nothing is selected)"),
        ("GTK_TEXT_GET_SELECTION_END", "Ende der Auswahl (ohne Auswahl die Schreibmarke)", "end of the selection (the cursor if nothing is selected)"),
        ("GTK_TEXT_SELECT", "waehlt von start bis end aus, die Schreibmarke ans Ende", "selects from start to end, the cursor goes to the end"),
        ("GTK_TEXT_INSERT", "fuegt an der Schreibmarke ein (ersetzt die Auswahl), ein Schritt fuer Rueckgaengig", "inserts at the cursor (replacing the selection), one step for undo"),
        ("GTK_TEXT_MOVE_SELECTION", "verschiebt die Auswahl an die Stelle pos, wie mit der Maus gezogen; die Schreibmarke steht danach dahinter, ein Schritt fuer Rueckgaengig", "moves the selection to pos, as if dragged with the mouse; the cursor ends up behind it, one step for undo"),
        ("GTK_TEXT_REPLACE", "ersetzt start bis end durch den Text, ein Schritt fuer Rueckgaengig", "replaces start to end with the text, one step for undo"),
        ("GTK_TEXT_POS_AT", "das Zeichen an einem Punkt des Textbereichs, ohne x, y unter dem Mausereignis, das gerade laeuft (\"button-press-event\"); -1 = dort steht keins", "the character at a point of the text area, without x, y under the mouse event being handled (\"button-press-event\"); -1 = none there"),
        ("GTK_TEXT_IMAGE_SET", "zeichnet ein Bild ueber die Zeile mit der Stelle pos, der Text bleibt, wie er ist; je Zeile eines, bis ihre Auszeichnungen abgenommen werden", "draws a picture above the line containing pos, the text stays as it is; one per line, until its tags are removed"),
        ("GTK_TEXT_IMAGE_CLEAR", "nimmt alle Bilder aus dem Textbereich", "removes all pictures from the text area"),
        ("GTK_TEXT_IMAGE_AT", "der Anfang der Zeile, zu der das Bild an einem Punkt gehoert, ohne x, y unter dem laufenden Mausereignis; -1 = dort ist keins", "the start of the line whose picture is at a point, without x, y under the mouse event being handled; -1 = none there"),
        ("GTK_SNAPSHOT", "speichert, was ein Widget gerade zeigt, als PNG", "saves what a widget currently shows as a PNG"),
        ("GTK_CANVAS", "eine Flaeche, die das Programm selbst zeichnet: GTK_CONNECT(canvas, \"draw\", funktion), darin GTK_DRAW_...; sie meldet auch Maus, Rad und Tasten", "an area the program draws itself: GTK_CONNECT(canvas, \"draw\", function), in it GTK_DRAW_...; it also reports mouse, wheel and keys"),
        ("GTK_CANVAS_SAVE", "laesst die Funktion an \"draw\" in eine Datei zeichnen (.png, .pdf, .svg), width x height gross und scale mal so fein", "lets the \"draw\" function draw into a file (.png, .pdf, .svg), width x height in size, scale times as fine"),
        ("GTK_REDRAW", "laesst das Widget neu zeichnen, sobald GTK dazu kommt", "has the widget drawn again as soon as GTK gets to it"),
        ("GTK_SET_CURSOR", "der Mauszeiger ueber dem Widget (\"pointer\", \"grab\", \"crosshair\" ...); \"\" = der uebliche", "the mouse pointer over the widget (\"pointer\", \"grab\", \"crosshair\" ...); \"\" = the usual one"),
        ("GTK_DRAW_SCALE", "ab hier liegt der Nullpunkt bei x, y, und alles ist scale mal so gross, bis die Funktion fertig ist", "from here the origin is at x, y and everything is scale times as large, until the function is done"),
        ("GTK_DRAW_ROTATE", "ab hier ist alles um degrees Grad im Uhrzeigersinn gedreht, um den Punkt x, y; ein zweites Mal dreht weiter, mit -degrees wieder zurueck", "from here everything is turned degrees clockwise around the point x, y; a second call turns further, -degrees turns back"),
        ("GTK_DRAW_LINE", "eine Linie; dash > 0 strichelt sie", "a line; dash > 0 dashes it"),
        ("GTK_DRAW_CURVE", "eine Bezierkurve von x1, y1 nach x4, y4; die beiden Punkte dazwischen ziehen an ihr", "a Bezier curve from x1, y1 to x4, y4; the two points between pull at it"),
        ("GTK_DRAW_RECT", "ein Rechteck, mit radius rund an den Ecken; line > 0 = nur der Rand, so breit", "a rectangle, rounded with radius; line > 0 = only the outline, that wide"),
        ("GTK_DRAW_CIRCLE", "ein Kreis; line > 0 = nur der Rand", "a circle; line > 0 = only the outline"),
        ("GTK_DRAW_POLYGON", "ein Vieleck aus points = x, y, x, y ...; line > 0 = nur der Rand", "a polygon from points = x, y, x, y ...; line > 0 = only the outline"),
        ("GTK_DRAW_TEXT", "ein Text, x, y = oben links; font wie \"Sans Bold 12px\". Mit width steht er darin links, mittig oder rechts und endet nach lines Zeilen mit drei Punkten; ohne liegt x an seiner Kante oder Mitte", "a text, x, y = top left; font such as \"Sans Bold 12px\". With width it is placed in it left, center or right and ends in an ellipsis after lines lines; without, x is its edge or centre"),
        ("GTK_DRAW_IMAGE", "ein Bild aus einer Datei, so vergroessert, dass es das Rechteck fuellt (was uebersteht, faellt weg); radius rundet die Ecken -- die halbe Breite macht einen Kreis --, opacity < 1 laesst den Grund durchscheinen", "a picture from a file, scaled to fill the rectangle (what sticks out is cut off); radius rounds the corners -- half the width makes a circle --, opacity < 1 lets the background show through"),
        ("GTK_DRAW_TEXT_WIDTH", "wie breit ein Text in dieser Schrift wird, auch ausserhalb von \"draw\"", "how wide a text gets in that font, also outside \"draw\""),
        ("GTK_EVENT_GET_X", "wo im Widget das Ereignis geschah, von links; nur in einer Funktion an \"button-press-event\", \"motion-notify-event\" ...", "where in the widget the event happened, from the left; only in a function on \"button-press-event\", \"motion-notify-event\" ..."),
        ("GTK_EVENT_GET_Y", "dasselbe von oben", "the same from the top"),
        ("GTK_EVENT_GET_BUTTON", "der Mausknopf: 1 links, 2 Mitte, 3 rechts; beim Bewegen der gehaltene, 0 = keiner", "the mouse button: 1 left, 2 middle, 3 right; while moving the one held, 0 = none"),
        ("GTK_EVENT_GET_CLICKS", "1 = ein Klick, 2 = der zweite eines Doppelklicks, 3 = der dritte", "1 = a click, 2 = the second of a double click, 3 = the third"),
        ("GTK_EVENT_GET_SCROLL", "wie weit das Rad drehte: 1 = ein Schritt nach unten, -1 nach oben", "how far the wheel turned: 1 = one step down, -1 up"),
        ("GTK_EVENT_GET_KEY$", "die Taste mit ihrem GDK-Namen (\"a\", \"Delete\", \"Left\", \"plus\" ...)", "the key by its GDK name (\"a\", \"Delete\", \"Left\", \"plus\" ...)"),
        ("GTK_EVENT_HAS", "ob beim Ereignis \"ctrl\", \"shift\" oder \"alt\" gehalten war", "whether \"ctrl\", \"shift\" or \"alt\" was held during the event"),
        ("GTK_EVENT_SEND", "schickt dem Widget ein Ereignis, als kaeme es von Maus oder Tastatur; TRUE, wenn es jemand nahm. keys wie \"<Control>z\"; beim Rad ist button 1 = nach unten, -1 = nach oben, beim Bewegen der gehaltene Knopf", "sends the widget an event as if it came from mouse or keyboard; TRUE if something took it. keys such as \"<Control>z\"; for the wheel button 1 = down, -1 = up, for moving it is the button held"),
        ("GTK_TEXT_GET_MENU", "das Rechtsklick-Menue, waehrend das Signal \"populate-popup\" laeuft -- fuer GTK_MENU_ITEM(menu, label, tag, \"\", 0)", "the right-click menu while the signal \"populate-popup\" runs -- for GTK_MENU_ITEM(menu, label, tag, \"\", 0)"),
        ("GTK_TEXT_SCROLL_TO", "rollt die Stelle in Sicht; align 0..1 legt sie an diese Hoehe (0 = oben)", "scrolls the position into view; align 0..1 puts it at that height (0 = top)"),
        ("GTK_TEXT_TAG_SET", "legt eine Auszeichnung an oder setzt ihre Eigenschaft (\"weight\", \"style\", \"scale\", \"foreground\" ...)", "creates a text tag or sets its property (\"weight\", \"style\", \"scale\", \"foreground\" ...)"),
        ("GTK_TEXT_TAG_APPLY", "zeichnet start bis end aus", "applies the tag from start to end"),
        ("GTK_TEXT_TAG_REMOVE", "nimmt die Auszeichnung ab (name \"\" = alle), vorgegeben im ganzen Text", "removes the tag (name \"\" = all), by default from the whole text"),
        ("GTK_TEXT_HAS_TAG", "traegt das Zeichen an pos die Auszeichnung?", "does the character at pos carry the tag?"),
        ("GTK_TEXT_UNDO", "nimmt den letzten Schritt zurueck; FALSE, wenn es keinen gibt", "undoes the last step; FALSE if there is none"),
        ("GTK_TEXT_REDO", "wiederholt den zurueckgenommenen Schritt; FALSE, wenn es keinen gibt", "redoes the undone step; FALSE if there is none"),
        ("GTK_TEXT_CAN_UNDO", "gibt es etwas zurueckzunehmen?", "is there anything to undo?"),
        ("GTK_TEXT_CAN_REDO", "gibt es etwas zu wiederholen?", "is there anything to redo?"),
        ("GTK_TEXT_UNDO_CLEAR", "vergisst den Verlauf fuer Rueckgaengig", "forgets the undo history"),
        ("GTK_SLIDER", "ein Regler (\"value-changed\")", "a slider (\"value-changed\")"),
        ("GTK_SPINBUTTON", "ein Drehfeld fuer Zahlen (\"value-changed\")", "a spin button for numbers (\"value-changed\")"),
        ("GTK_PROGRESS", "ein Fortschrittsbalken (GTK_SET_VALUE 0..1)", "a progress bar (GTK_SET_VALUE 0..1)"),
        ("GTK_IMAGE", "ein Bild aus einer Datei oder einem IMAGE des Programms; width/height -1 = nach dem Seitenverhaeltnis (beide -1: eigene Groesse)", "an image from a file or from an IMAGE of the program; width/height -1 = by the aspect ratio (both -1: its own size)"),
        ("GTK_IMAGE_SET", "zeigt im Bild ein anderes (Datei oder IMAGE), in der Groesse wie bei GTK_IMAGE", "shows another picture in the image (file or IMAGE), sized as with GTK_IMAGE"),
        ("GTK_IMAGE_GET_WIDTH", "wie breit das gezeigte Bild ist (bei einem Sinnbild seine Punktgroesse)", "how wide the shown picture is (for an icon its pixel size)"),
        ("GTK_IMAGE_GET_HEIGHT", "wie hoch das gezeigte Bild ist (bei einem Sinnbild seine Punktgroesse)", "how high the shown picture is (for an icon its pixel size)"),
        ("GTK_SEPARATOR", "eine Trennlinie", "a separator line"),
        ("GTK_MENUBAR", "eine Menueleiste", "a menu bar"),
        ("GTK_CONTEXT_MENU", "das Kontextmenue des Widgets (rechte Maustaste, Menuetaste, Umschalt+F10) -- fuer GTK_MENU_ITEM & Co.; ein zweiter Ruf liefert dasselbe. Ersetzt ein eingebautes Menue; in einer Tabelle waehlt der Klick erst die Zeile darunter", "the widget's context menu (right mouse button, Menu key, Shift+F10) -- for GTK_MENU_ITEM and friends; a second call returns the same one. Replaces a built-in menu; in a table the click first selects the row under it"),
        ("GTK_MENU_RADIO", "ein Menuepunkt einer Radiogruppe: ohne group eine neue Gruppe, sonst die von group. Das Kennwort kommt (\"activate\") nur beim neu gewaehlten Punkt; GTK_GET_SELECTED/GTK_SET_SELECTED an einem Punkt meint die ganze Gruppe", "a menu item of a radio group: without group a new group, otherwise group's. The tag comes (\"activate\") only for the newly chosen item; GTK_GET_SELECTED/GTK_SET_SELECTED on any item means the whole group"),
        ("GTK_POPOVER", "eine Sprechblase an widget, ein Behaelter fuer GTK_ADD; GTK_SHOW zeigt sie, ein Klick daneben schliesst sie", "a popover at widget, a container for GTK_ADD; GTK_SHOW shows it, a click outside closes it"),
        ("GTK_SHORTCUT_SEND", "drueckt ein Kuerzel im Fenster, wie GTK es beim Tastendruck fragt (fuer Tests; auch die Kuerzel der Menues); TRUE = es hat gegriffen", "presses a shortcut in the window the way GTK asks on a key press (for tests; menu shortcuts too); TRUE = it took effect"),
        ("GTK_SHORTCUT", "ein Tastenkuerzel in jedem Fenster des Programms, ohne Menuepunkt (\"<Control>k\", \"F5\"): danach das Signal \"shortcut\" mit dem Kennwort -- oder ruft die Funktion tag(fenster). Dieselbe Taste noch einmal ersetzt es, \"\" nimmt es weg", "a keyboard shortcut in every window of the program, without a menu item (\"<Control>k\", \"F5\"): then the signal \"shortcut\" with the tag -- or calls the function tag(window). The same keys again replace it, \"\" removes it"),
        ("GTK_MENU", "ein Menue in einer Leiste oder einem Menue; liefert das Menue", "a menu in a bar or menu; returns the menu"),
        ("GTK_MENU_ITEM", "ein Menuepunkt mit Kennwort und Kuerzel (\"<Control>s\"); \"-\" = Trenner; position = der wievielte Platz ab 0, -1 = ans Ende", "a menu item with tag and shortcut (\"<Control>s\"); \"-\" = separator; position = its place from 0, -1 = at the end"),
        ("GTK_MENU_CHECK", "ein Menuepunkt mit Haekchen; jeder Wechsel meldet \"activate\", der Stand kommt aus GTK_GET_CHECKED", "a menu item with a check mark; every change raises \"activate\", read the state with GTK_GET_CHECKED"),
        ("GTK_SET_TEXT", "setzt den Text (Feld, Beschriftung, Knopf, Fenstertitel, Textbereich, Tag im Kalender ...)", "sets the text (entry, label, button, window title, text area, calendar day ...)"),
        ("GTK_GET_TEXT$", "der Text (Feld, Beschriftung, Knopf, Klappliste, Textbereich ...)", "the text (entry, label, button, drop-down, text area ...)"),
        ("GTK_SET_VALUE", "setzt die Zahl (Regler, Drehfeld, Fortschritt)", "sets the number (slider, spin button, progress)"),
        ("GTK_GET_VALUE", "die Zahl (Regler, Drehfeld, Fortschritt)", "the number (slider, spin button, progress)"),
        ("GTK_SET_CHECKED", "setzt das Haekchen", "sets the check mark"),
        ("GTK_GET_CHECKED", "ist das Kaestchen angehakt?", "is the check box checked?"),
        ("GTK_SET_SELECTED", "waehlt Eintrag, Seite oder den Knopf einer Radiogruppe (ab 0, -1 = keiner; eine Radiogruppe hat immer einen); in einer Tabelle die Zeile mit der Nummer index allein", "selects the item, page or button of a radio group (from 0, -1 = none; a radio group always has one); in a table the row numbered index, alone"),
        ("GTK_GET_SELECTED", "der gewaehlte Eintrag, die Seite oder der Knopf der Radiogruppe (ab 0, -1 = keiner); in einer Tabelle die Nummer der (ersten) gewaehlten Zeile", "the selected item, page or button of the radio group (from 0, -1 = none); in a table the number of the (first) selected row"),
        ("GTK_SET_PROPERTY", "setzt eine Eigenschaft von GTK (\"sensitive\", \"tooltip-text\", \"halign\" ...)", "sets a GTK property (\"sensitive\", \"tooltip-text\", \"halign\" ...)"),
        ("GTK_GET_PROPERTY$", "eine Eigenschaft als Text", "a property as text"),
        ("GTK_GET_PROPERTY_INT", "eine Eigenschaft als ganze Zahl", "a property as an integer"),
        ("GTK_GET_PROPERTY_FLOAT", "eine Eigenschaft als Zahl", "a property as a number"),
        ("GTK_GET_PROPERTY_BOOL", "eine Eigenschaft als Schalter", "a property as a boolean"),
        ("GTK_CSS", "Aussehen ueber CSS fuer alle Fenster; mit name ersetzt sie die vorige dieses Namens", "styling through CSS for all windows; with a name it replaces the previous one of that name"),
        ("GTK_ADD_CLASS", "haengt eine CSS-Klasse an", "adds a CSS class"),
        ("GTK_REMOVE_CLASS", "nimmt eine CSS-Klasse ab", "removes a CSS class"),
        ("GTK_BUILDER", "laedt eine Oberflaeche (Glade/Cambalache) aus Datei oder Text; ihre Signale tragen den Namen des Handlers als Kennwort", "loads a UI (Glade/Cambalache) from a file or text; its signals carry the handler name as tag"),
        ("GTK_BUILDER_GET", "ein Widget der Oberflaeche nach seiner id", "a widget of the UI by its id"),
        ("GTK_BUILDER_FREE", "gibt die Oberflaeche frei (ihre Widgets bleiben)", "frees the UI (its widgets stay)"),
        ("GTK_DIALOG", "ein eigener Dialog, modal ueber parent, mit den Knoepfen buttons; GTK_ADD legt Widgets hinein (ein Eingabefeld drueckt mit Enter den letzten Knopf)", "a dialog of your own, modal above parent, with the buttons; GTK_ADD puts widgets into it (an entry presses the last button with Enter)"),
        ("GTK_DIALOG_RUN", "zeigt den Dialog und wartet: die Stelle des gedrueckten Knopfs ab 0, -1 = geschlossen oder ESC; danach ist er verborgen und laesst sich wieder zeigen, bis GTK_FREE", "shows the dialog and waits: the index of the button pressed from 0, -1 = closed or Escape; afterwards it is hidden and can be shown again until GTK_FREE"),
        ("GTK_DIALOG_RESPOND", "beendet den laufenden Dialog, als waere der Knopf index gedrueckt (-1 = geschlossen) -- aus einem Rueckruf im Dialog", "ends the running dialog as if button index had been pressed (-1 = closed) -- from a callback in the dialog"),
        ("GTK_DIALOG_RUNNING", "der innerste Dialog, der gerade laeuft (GTK_DIALOG_RUN, GTK_INPUT$), sonst NIL", "the innermost dialog running now (GTK_DIALOG_RUN, GTK_INPUT$), otherwise NIL"),
        ("GTK_INPUT$", "fragt nach einer Zeile Text, mit value vorgegeben; \"\" = abgebrochen", "asks for a line of text, value given in advance; \"\" = cancelled"),
        ("GTK_COLOR_BUTTON", "ein Knopf, der eine Farbe zeigt und waehlen laesst; GTK_GET_TEXT$/GTK_SET_TEXT = die Farbe (\"#rrggbb\", mit Deckkraft \"#rrggbbaa\"), Signal \"color-set\"", "a button that shows a colour and lets the user choose one; GTK_GET_TEXT$/GTK_SET_TEXT = the colour (\"#rrggbb\", with opacity \"#rrggbbaa\"), signal \"color-set\""),
        ("GTK_FONT_BUTTON", "ein Knopf fuer eine Schrift wie \"Sans Bold 12\"; GTK_GET_TEXT$/GTK_SET_TEXT = die Schrift, Signal \"font-set\"", "a button for a font such as \"Sans Bold 12\"; GTK_GET_TEXT$/GTK_SET_TEXT = the font, signal \"font-set\""),
        ("GTK_COLOR_CHOOSE$", "der Dialog zur Farbwahl, mit color vorgegeben; \"\" = abgebrochen. Laeuft wie GTK_DIALOG_RUN (0 = Abbrechen, 1 = OK)", "the colour chooser dialog, color given in advance; \"\" = cancelled. Runs like GTK_DIALOG_RUN (0 = cancel, 1 = OK)"),
        ("GTK_FONT_CHOOSE$", "der Dialog zur Schriftwahl, mit font vorgegeben; \"\" = abgebrochen", "the font chooser dialog, font given in advance; \"\" = cancelled"),
        ("GTK_MESSAGE$", "ein Meldungsdialog; liefert \"ok\", \"yes\", \"no\" oder \"\"", "a message dialog; returns \"ok\", \"yes\", \"no\" or \"\""),
        ("GTK_FILE_OPEN$", "die Dateiwahl des Systems zum Oeffnen, auf Wunsch in einem Ordner; \"\" = abgebrochen", "the system file chooser for opening, starting in a folder if given; \"\" = cancelled"),
        ("GTK_FILES_OPEN", "die Dateiwahl des Systems fuer mehrere Dateien auf einmal; ein leeres Feld = abgebrochen", "the system file chooser for several files at once; an empty array = cancelled"),
        ("GTK_FOLDER_OPEN$", "die Wahl eines Ordners, auf Wunsch ab einem Ordner; \"\" = abgebrochen", "chooses a folder, starting in a folder if given; \"\" = cancelled"),
        ("GTK_FILE_SAVE$", "die Dateiwahl des Systems zum Speichern, auf Wunsch in einem Ordner; \"\" = abgebrochen", "the system file chooser for saving, starting in a folder if given; \"\" = cancelled"),
    ],
    meldungen: [
        ("GTK ist nicht bereit -- erst GTK_INIT() rufen", "GTK is not ready -- call GTK_INIT() first"),
        ("GTK 3 nicht gefunden ({} in: {}) -- unter Linux das Paket libgtk-3-0, unter macOS brew install gtk+3, unter Windows ein Ordner mit {} und ihren DLLs als GTK_INIT(pfad) oder DHRT_GTK_PATH",
         "GTK 3 not found ({} in: {}) -- on Linux the package libgtk-3-0, on macOS brew install gtk+3, on Windows a folder with {} and its DLLs as GTK_INIT(path) or DHRT_GTK_PATH"),
        ("GTK_MAIN laeuft schon", "GTK_MAIN is already running"),
        ("kein offenes Fenster -- GTK_MAIN kaeme nie zurueck", "no open window -- GTK_MAIN would never return"),
        ("{} hat kein Signal '{}'", "{} has no signal '{}'"),
        ("Argument {}: erwartet ein Kennwort (STRING) oder eine Funktion", "argument {}: expected a tag (STRING) or a function"),
        ("{} hat keine Eigenschaft '{}'", "{} has no property '{}'"),
        ("{} hat keinen Text", "{} has no text"),
        ("{} nimmt keine Kinder auf", "{} takes no children"),
        ("hier laesst sich nichts ablegen -- erst GTK_DROP_TARGET", "nothing can be dropped here -- call GTK_DROP_TARGET first"),
        ("{} hat schon ein Kind -- erst eine Kiste oder ein Raster hinein", "{} already has a child -- put a box or grid in first"),
        ("die Eigenschaft '{}' erwartet {}", "the property '{}' expects {}"),
        ("die Eigenschaft '{}' laesst sich nur lesen", "the property '{}' is read-only"),
        ("'{}' ist kein Wert von {} (Eigenschaft '{}')", "'{}' is not a value of {} (property '{}')"),
        ("die Oberflaeche laesst sich nicht laden: {}", "the UI cannot be loaded: {}"),
        ("kein Objekt '{}' in der Oberflaeche", "no object '{}' in the UI"),
        ("'{}' laesst sich nicht als Bild laden ({})", "'{}' cannot be loaded as an image ({})"),
        ("das Kuerzel '{}' versteht GTK nicht (etwa \"<Control>s\" oder \"F5\")", "GTK does not understand the shortcut '{}' (such as \"<Control>s\" or \"F5\")"),
        ("kind '{}' -- erwartet info, warning, question oder error", "kind '{}' -- expected info, warning, question or error"),
        ("CSS: {}", "CSS: {}"),
        ("{} ist kein Textbereich (GTK_TEXTAREA)", "{} is not a text area (GTK_TEXTAREA)"),
        ("Stelle {} liegt nicht im Text (0 bis {})", "position {} is not in the text (0 to {})"),
        ("das Ende {} liegt vor dem Anfang {}", "the end {} is before the start {}"),
        ("keine Auszeichnung '{}' -- erst GTK_TEXT_TAG_SET", "no tag '{}' -- use GTK_TEXT_TAG_SET first"),
        ("eine Auszeichnung braucht einen Namen", "a tag needs a name"),
        ("{} muss zwischen 1 und 8192 liegen, nicht {}", "{} must be between 1 and 8192, not {}"),
        ("{} ist nicht zu sehen", "{} is not visible"),
        ("{} ist keine Zeichenflaeche (GTK_CANVAS)", "{} is not a drawing area (GTK_CANVAS)"),
        ("gezeichnet wird in der Funktion an \"draw\" -- GTK_CONNECT(canvas, \"draw\", funktion)", "drawing happens in the function on \"draw\" -- GTK_CONNECT(canvas, \"draw\", function)"),
        ("'{}' ist keine Farbe (etwa \"#b3541e\" oder \"rgba(0,0,0,0.5)\")", "'{}' is not a colour (such as \"#b3541e\" or \"rgba(0,0,0,0.5)\")"),
        ("einen Mauszeiger '{}' gibt es nicht (etwa \"pointer\", \"grab\", \"crosshair\")", "there is no mouse pointer '{}' (such as \"pointer\", \"grab\", \"crosshair\")"),
        ("{} mal scale muss zwischen 1 und 16384 liegen, nicht {}", "{} times scale must be between 1 and 16384, not {}"),
        ("'{}': erwartet eine Datei .png, .pdf oder .svg", "'{}': expected a .png, .pdf or .svg file"),
        ("scale muss zwischen 0.001 und 1000 liegen, nicht {}", "scale must be between 0.001 and 1000, not {}"),
        ("points erwartet Zahlen: x, y, x, y ...", "points expects numbers: x, y, x, y ..."),
        ("points braucht mindestens drei Punkte, je x und y, nicht {} Zahlen", "points needs at least three points, x and y each, not {} numbers"),
        ("align '{}' -- erwartet left, center oder right", "align '{}' -- expected left, center or right"),
        ("lines muss zwischen 1 und 1000 liegen, nicht {}", "lines must be between 1 and 1000, not {}"),
        ("kein Ereignis -- das gibt es nur in einer Funktion an \"button-press-event\", \"motion-notify-event\", \"scroll-event\", \"key-press-event\" ...", "no event -- it exists only in a function on \"button-press-event\", \"motion-notify-event\", \"scroll-event\", \"key-press-event\" ..."),
        ("key '{}' -- erwartet ctrl, shift oder alt", "key '{}' -- expected ctrl, shift or alt"),
        ("button oder clicks liegt zu weit weg", "button or clicks is out of range"),
        ("'{}' laesst sich nicht senden (button-press-event, button-release-event, motion-notify-event, scroll-event, key-press-event, key-release-event)", "'{}' cannot be sent (button-press-event, button-release-event, motion-notify-event, scroll-event, key-press-event, key-release-event)"),
        ("keys '{}' nennt keine Taste (etwa \"Delete\" oder \"<Control>z\")", "keys '{}' names no key (such as \"Delete\" or \"<Control>z\")"),
        ("'{}' laesst sich nicht schreiben ({})", "'{}' cannot be written ({})"),
        ("{} hat kein Haekchen (GTK_CHECKBOX, GTK_TOGGLE_BUTTON, GTK_MENU_CHECK, GTK_SWITCH, GTK_EXPANDER, GTK_SPINNER)", "{} has no check mark (GTK_CHECKBOX, GTK_TOGGLE_BUTTON, GTK_MENU_CHECK, GTK_SWITCH, GTK_EXPANDER, GTK_SPINNER)"),
        ("ein Trenner hat kein Haekchen -- GTK_MENU_ITEM(menu, \"-\")", "a separator has no check mark -- GTK_MENU_ITEM(menu, \"-\")"),
        ("das Rechtsklick-Menue gibt es nur, waehrend das Signal \"populate-popup\" dieses Textbereichs laeuft -- GTK_CONNECT(widget, \"populate-popup\", funktion)", "the right-click menu exists only while the signal \"populate-popup\" of this text area runs -- GTK_CONNECT(widget, \"populate-popup\", function)"),
        ("position muss zwischen -1 (ans Ende) und 10000 liegen, nicht {}", "position must be between -1 (at the end) and 10000, not {}"),
        ("{} ist keine Liste (GTK_LISTBOX)", "{} is not a list (GTK_LISTBOX)"),
        ("{} ist keine Kopfleiste (GTK_HEADERBAR)", "{} is not a header bar (GTK_HEADERBAR)"),
        ("{} ist kein Fenster (GTK_WINDOW)", "{} is not a window (GTK_WINDOW)"),
        ("{} ist kein Stapel (GTK_STACK)", "{} is not a stack (GTK_STACK)"),
        ("{} ist kein Fortschrittsbalken (GTK_PROGRESS)", "{} is not a progress bar (GTK_PROGRESS)"),
        ("{} ist keine Werkzeugleiste (GTK_TOOLBAR)", "{} is not a toolbar (GTK_TOOLBAR)"),
        ("{} ist keine Statusleiste (GTK_STATUSBAR)", "{} is not a status bar (GTK_STATUSBAR)"),
        ("{} ist kein Reiterwerk (GTK_NOTEBOOK)", "{} is not a notebook (GTK_NOTEBOOK)"),
        ("'{}' ist kein Ordner", "'{}' is not a folder"),
        ("size muss zwischen 1 und 512 liegen, nicht {}", "size must be between 1 and 512, not {}"),
        ("GTK hat keine Einstellungen (kein Bildschirm)", "GTK has no settings (no display)"),
        ("die Eigenschaft '{}' erwartet {}, nicht {}", "the property '{}' expects {}, not {}"),
        ("{} hat keine Auswahl (Klappliste, Reiterwerk, Liste, Radioknopf, Tabelle, Stapel)", "{} has no selection (drop-down, notebook, list, radio button, table, stack)"),
        ("'{}' ist keine Farbe (etwa \"#b3541e\" oder \"red\")", "'{}' is not a colour (such as \"#b3541e\" or \"red\")"),
        ("{} bekommt keine Mausklicks -- ein Kontextmenue braucht ein Widget, das sie nimmt (Eingabefeld, Textbereich, Tabelle, Liste, Zeichenflaeche, Knopf)", "{} gets no mouse clicks -- a context menu needs a widget that takes them (entry, text area, table, list, canvas, button)"),
        ("{} ist kein Radio-Menuepunkt (GTK_MENU_RADIO)", "{} is not a radio menu item (GTK_MENU_RADIO)"),
        ("ein Trenner hat kein Sinnbild und kein tag -- GTK_TOOLBAR_ADD(toolbar, \"-\")", "a separator has no icon and no tag -- GTK_TOOLBAR_ADD(toolbar, \"-\")"),
        ("{} x {} -- Breite und Hoehe von 1 bis 16384, -1 = nach dem Seitenverhaeltnis", "{} x {} -- width and height from 1 to 16384, -1 = by the aspect ratio"),
        ("das IMAGE ist leer", "the IMAGE is empty"),
        ("GTK hat kein Bild von {} x {} angelegt", "GTK did not create an image of {} x {}"),
        ("{} ist kein Bild (GTK_IMAGE, GTK_ICON)", "{} is not an image (GTK_IMAGE, GTK_ICON)"),
        ("step {} -- erwartet mehr als 0 bis 1", "step {} -- expected more than 0 up to 1"),
        ("eine Seite des Stapels braucht einen Namen", "a page of the stack needs a name"),
        ("der Stapel hat schon eine Seite '{}'", "the stack already has a page '{}'"),
        ("der Stapel hat keine Seite '{}'", "the stack has no page '{}'"),
        ("index {} -- der Stapel hat die Seiten 0 bis {}", "index {} -- the stack has the pages 0 to {}"),
        ("in einen Stapel mit GTK_STACK_ADD (Name)", "into a stack with GTK_STACK_ADD (name)"),
        ("ein Fenster kann nicht ueber sich selbst stehen", "a window cannot stand above itself"),
        ("{} x {} -- Breite und Hoehe von 1 bis 16384", "{} x {} -- width and height from 1 to 16384"),
        ("{}, {} liegt zu weit draussen", "{}, {} is too far out"),
        ("'{}' laesst sich nicht als Symbol laden: {}", "'{}' cannot be loaded as an icon: {}"),
        ("page {} -- erwartet 0 bis {}", "page {} -- expected 0 to {}"),
        ("to {} -- erwartet 0 bis {} (-1 = ans Ende)", "to {} -- expected 0 to {} (-1 = to the end)"),
        ("die Seite {} hat keinen Knopf zum Schliessen -- erst GTK_NOTEBOOK_SET_CLOSABLE", "page {} has no close button -- call GTK_NOTEBOOK_SET_CLOSABLE first"),
        ("{} ist keine Tabelle (GTK_TABLE)", "{} is not a table (GTK_TABLE)"),
        ("die Zeile {} gibt es nicht", "there is no row {}"),
        ("die Zeile {} gibt es schon", "row {} already exists"),
        ("column {} -- erwartet 0 bis {}", "column {} -- expected 0 to {}"),
        ("columns: mindestens eine Spalte", "columns: at least one column"),
        ("cells: {} Werte, die Tabelle hat {} Spalten", "cells: {} values, the table has {} columns"),
        ("cells: Eintrag {} ist kein Text und keine Zahl", "cells: item {} is neither text nor a number"),
        ("die Spalte {} ist nicht bearbeitbar -- erst GTK_TABLE_EDITABLE", "column {} is not editable -- call GTK_TABLE_EDITABLE first"),
        ("{} ist kein Dialog (GTK_DIALOG)", "{} is not a dialog (GTK_DIALOG)"),
        ("der Dialog laeuft schon", "the dialog is already running"),
        ("index {} -- erwartet -1 (wie Schliessen) oder einen Knopf von 0 bis {}", "index {} -- expected -1 (like closing) or a button from 0 to {}"),
        ("kind '{}' -- erwartet text, files oder plain", "kind '{}' -- expected text, files or plain"),
        ("hier lassen sich keine Dateien ablegen -- erst GTK_DROP_FILES", "no files can be dropped here -- call GTK_DROP_FILES first"),
        ("{} hat kein Eingabefeld (GTK_ENTRY, GTK_DROPDOWN_ENTRY)", "{} has no entry (GTK_ENTRY, GTK_DROPDOWN_ENTRY)"),
        ("{}: Eintrag {} ist kein Text", "{}: item {} is not text"),
        ("eine Klappliste waehlt man mit GTK_SET_SELECTED (Stelle) -- schreiben laesst sich in GTK_DROPDOWN_ENTRY", "a drop-down is selected with GTK_SET_SELECTED (index) -- GTK_DROPDOWN_ENTRY can be typed into"),
        ("'{}' ist kein Datum (JJJJ-MM-TT)", "'{}' is not a date (YYYY-MM-DD)"),
        ("{} ist kein Kalender (GTK_CALENDAR)", "{} is not a calendar (GTK_CALENDAR)"),
        ("day muss zwischen 0 und 31 liegen, nicht {}", "day must be between 0 and 31, not {}"),
        ("{} ist kein Radioknopf (GTK_RADIO)", "{} is not a radio button (GTK_RADIO)"),
        ("index {} liegt nicht in der Gruppe (0 bis {})", "index {} is not in the group (0 to {})"),
        ("{} ist kein Menue (GTK_MENUBAR, GTK_MENU_BUTTON oder GTK_MENU)", "{} is not a menu (GTK_MENUBAR, GTK_MENU_BUTTON or GTK_MENU)"),
    ]);

#[cfg(test)]
mod tests {
    use super::start_ordner;

    #[test]
    fn startordner() {
        assert_eq!(start_ordner(""), None);
        assert_eq!(start_ordner("gibt/es/nicht"), None);
        assert_eq!(start_ordner("Cargo.toml"), None);      // eine Datei ist kein Ordner
        let voll = std::env::current_dir().unwrap().join("src");
        assert_eq!(start_ordner("src").as_deref(), voll.to_str());
    }
}
