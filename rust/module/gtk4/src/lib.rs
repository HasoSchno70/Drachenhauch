//! GTK 4 fuer Drachenhauch -- ein eigenes Modul (Schnittstelle 3,
//! docs/eigene-module.md). Entwurf, Messungen und was noch fehlt:
//! `docs/intern/entwurf-modul-gtk4.md`; die Befehle: `README.md`. Das Modul
//! fuer GTK 3 ist `../gtk`; wo das Verhalten gleich ist, heissen die Befehle
//! gleich (`GTK_` -> `GTK4_`).
//!
//! ```basic
//! IMPORT "gtk4"
//! IF NOT GTK4_INIT() THEN END
//! DIM f AS GTK4WIDGET = GTK4_WINDOW("Hallo", 320, 120)
//! DIM k AS GTK4WIDGET = GTK4_BUTTON("Klick")
//! GTK4_ADD(f, k)
//! GTK4_CONNECT(k, "clicked", "knopf")      ' Kennwort: an beiSignal
//! GTK4_CONNECT(k, "clicked", geklickt)     ' Funktion: ruft geklickt(k)
//! GTK4_SHOW(f)
//! FUNCTION geklickt(w AS GTK4WIDGET) AS BOOLEAN
//!     PRINT GTK4_GET_TEXT$(w)
//!     RETURN FALSE
//! END FUNCTION
//! FUNCTION beiSignal(tag AS STRING, signal AS STRING) AS BOOLEAN
//!     PRINT tag; " "; signal
//!     RETURN FALSE
//! END FUNCTION
//! GTK4_MAIN(beiSignal)
//! ```
//!
//! **GTK wird erst zur Laufzeit geladen** (`libloading` und die Tafel unten):
//! das Modul baut auf jedem Laeufer ohne GTK. Funktionen ab GTK 4.10 (die
//! Dialoge) sind freiwillig: fehlen sie, laeuft alles andere, und nur der
//! Dialog sagt, welche Fassung er braucht.
//!
//! Anders als in GTK 3:
//! - keine `gtk_main`: `GTK4_MAIN` laeuft in einer `GMainLoop`,
//!   `GTK4_ITERATE` in `g_main_context_iteration`;
//! - Dialoge warten nicht: `GTK4_MESSAGE`, `GTK4_FILE_OPEN`, `GTK4_FILE_SAVE`
//!   melden ihre Antwort als Signal "response" mit dem Kennwort, die Antwort
//!   liest `GTK4_RESULT$(tag)`; die Formen mit `$` warten (eine eigene
//!   Schleife, bis die Antwort da ist, auf Wunsch mit Frist);
//! - Menues sind ein Modell (`GMenu`) mit Aktionen (`GSimpleAction`), Kuerzel
//!   ein `GtkShortcutController`; ein Menuepunkt ist seine Aktion;
//! - eine Oberflaeche mit `<signal>` laedt GTK 4 nur mit einem Scope -- das
//!   Modul nimmt die Signale vorher heraus und verbindet sie selbst;
//! - GDK 4 laesst seinen OpenGL-Kontext aktuell: die `GlWache` stellt den
//!   des Programms (raylib) nach jedem Befehl wieder her.
//!
//! Wie in `../gtk`: `GTK4_CONNECT` und `GTK4_TIMEOUT` nehmen statt des
//! Kennworts auch eine Funktion, die das Modul haelt (Schnittstelle 3) und
//! im Signal mit dem Widget als Handle ruft -- in jedem Befehl aus
//! `ruft_code!`. Ein Objekt hat genau ein Handle (`NUMMERN`).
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
mod kleine;
mod einfach;
mod fenster;
mod reiter;
mod bilder;
mod zeichnen;
mod tabelle;
mod kalender;
mod dialog;
mod vorschlag;
mod wahl;
mod kontext;
mod puffer;
mod blattbild;
mod ziehen;
mod portal;

type P = *mut c_void;
type GBool = c_int;
type GType = usize;

// ------------------------------------------------------------ die Bibliothek

/// Die Bibliotheken; sie bleiben bis zum Ende des Prozesses geladen (GTK
/// laesst sich nicht entladen). GDK steckt in GTK 4 mit in der Bibliothek.
struct Bibs {
    gtk: Library, gobject: Library, glib: Library, gio: Library,
    pixbuf: Library, cairo: Library, pango: Library, pangocairo: Library,
}

macro_rules! tafel {
    (pflicht { $($lib:ident $name:ident : $t:ty;)* } frei { $($flib:ident $fname:ident : $ft:ty;)* }) => {
        /// Die Funktionen von GTK, GObject, GLib und GIO, die das Modul ruft.
        /// Die Signaturen stehen von Hand da; ein Tippfehler im Namen faellt
        /// beim Laden auf. Die freiwilligen (ab GTK 4.10) sind `Option`.
        #[allow(non_snake_case)]
        struct Gtk { $($name: $t,)* $($fname: Option<$ft>,)* }
        impl Gtk {
            unsafe fn aus(b: &Bibs) -> Result<Gtk, String> {
                Ok(Gtk {
                    $($name: *b.$lib.get::<$t>(concat!(stringify!($name), "\0").as_bytes())
                        .map_err(|e| format!("{} fehlt in der GTK-Bibliothek ({})", stringify!($name), e))?,)*
                    $($fname: b.$flib.get::<$ft>(concat!(stringify!($fname), "\0").as_bytes()).ok().map(|s| *s),)*
                })
            }
        }
    };
}

type F0 = unsafe extern "C" fn() -> P;
type FP = unsafe extern "C" fn(P);
type FPP = unsafe extern "C" fn(P) -> P;
type FPPv = unsafe extern "C" fn(P, P);
type FPs = unsafe extern "C" fn(P, *const c_char);
type FPg = unsafe extern "C" fn(P) -> *const c_char;
type FPb = unsafe extern "C" fn(P) -> GBool;
type FPsetb = unsafe extern "C" fn(P, GBool);
type FPi = unsafe extern "C" fn(P) -> c_int;
type FPseti = unsafe extern "C" fn(P, c_int);
type FPd = unsafe extern "C" fn(P) -> f64;
type FPsetd = unsafe extern "C" fn(P, f64);
type FT = unsafe extern "C" fn() -> GType;
type FS = unsafe extern "C" fn(*const c_char) -> P;
/// Ein Dialog ohne Warten: (dialog, eltern, abbruch, rueckruf, daten).
type FAsync = unsafe extern "C" fn(P, P, P, P, P);
type FFinish = unsafe extern "C" fn(P, P, *mut P) -> P;

tafel! {
pflicht {
    gtk gtk_init_check: unsafe extern "C" fn() -> GBool;
    gtk gtk_get_major_version: unsafe extern "C" fn() -> c_uint;
    gtk gtk_get_minor_version: unsafe extern "C" fn() -> c_uint;
    gtk gtk_get_micro_version: unsafe extern "C" fn() -> c_uint;
    // Typen
    gtk gtk_widget_get_type: FT;
    gtk gtk_window_get_type: FT;
    gtk gtk_dialog_get_type: FT;
    gtk gtk_dialog_new: F0;
    gtk gtk_color_chooser_get_type: FT;
    gtk gtk_font_chooser_get_type: FT;
    gtk gtk_color_chooser_set_rgba: FPPv;
    gtk gtk_color_chooser_get_rgba: FPPv;
    gtk gtk_color_chooser_set_use_alpha: FPsetb;
    gtk gtk_font_chooser_set_font: FPs;
    gtk gtk_font_chooser_get_font: unsafe extern "C" fn(P) -> *mut c_char;
    gtk gtk_color_button_new: F0;
    gtk gtk_font_button_new_with_font: FS;
    gtk gtk_color_chooser_dialog_new: unsafe extern "C" fn(*const c_char, P) -> P;
    gtk gtk_font_chooser_dialog_new: unsafe extern "C" fn(*const c_char, P) -> P;
    gtk gtk_combo_box_get_type: FT;
    gtk gtk_combo_box_text_get_type: FT;
    gtk gtk_combo_box_text_new_with_entry: F0;
    gtk gtk_combo_box_text_append_text: FPs;
    gtk gtk_combo_box_text_remove_all: FP;
    gtk gtk_combo_box_get_child: FPP;
    gtk gtk_combo_box_text_get_active_text: unsafe extern "C" fn(P) -> *mut c_char;
    gtk gtk_combo_box_get_has_entry: FPb;
    gtk gtk_combo_box_set_active: FPseti;
    gtk gtk_combo_box_get_active: FPi;
    gtk gtk_entry_set_completion: FPPv;
    gtk gtk_entry_get_completion: FPP;
    gtk gtk_entry_completion_new: F0;
    gtk gtk_entry_completion_set_model: FPPv;
    gtk gtk_entry_completion_get_model: FPP;
    gtk gtk_entry_completion_set_text_column: FPseti;
    gtk gtk_entry_completion_set_match_func: unsafe extern "C" fn(P, P, P, P);
    gtk gtk_list_store_newv: unsafe extern "C" fn(c_int, *mut GType) -> P;
    gtk gtk_list_store_append: FPPv;
    gtk gtk_list_store_set_value: unsafe extern "C" fn(P, P, c_int, P);
    gtk gtk_tree_model_get_iter_first: unsafe extern "C" fn(P, P) -> GBool;
    glib g_utf8_normalize: unsafe extern "C" fn(*const c_char, isize, c_int) -> *mut c_char;
    gtk gtk_window_set_hide_on_close: FPsetb;
    gtk gtk_dialog_add_button: unsafe extern "C" fn(P, *const c_char, c_int) -> P;
    gtk gtk_dialog_set_default_response: FPseti;
    gtk gtk_dialog_get_content_area: FPP;
    gtk gtk_dialog_response: FPseti;
    gtk gtk_entry_get_type: FT;
    gtk gtk_entry_set_activates_default: FPsetb;
    gtk gtk_box_set_spacing: FPseti;
    gtk gtk_label_set_xalign: unsafe extern "C" fn(P, f32);
    glib g_dgettext: unsafe extern "C" fn(*const c_char, *const c_char) -> *const c_char;
    gtk gtk_spin_button_get_type: FT;
    gtk gtk_editable_get_type: FT;
    gtk gtk_text_view_get_type: FT;
    gtk gtk_drop_down_get_type: FT;
    gtk gtk_check_button_get_type: FT;
    gtk gtk_button_get_type: FT;
    gtk gtk_label_get_type: FT;
    gtk gtk_range_get_type: FT;
    gtk gtk_progress_bar_get_type: FT;
    gtk gtk_box_get_type: FT;
    gtk gtk_grid_get_type: FT;
    gtk gtk_notebook_get_type: FT;
    gtk gtk_scrolled_window_get_type: FT;
    gtk gtk_viewport_get_type: FT;
    gtk gtk_frame_get_type: FT;
    gtk gtk_popover_menu_bar_get_type: FT;
    gtk gtk_picture_get_type: FT;
    gtk gtk_image_get_type: FT;
    gtk gtk_separator_get_type: FT;
    gtk gtk_string_list_get_type: FT;
    gtk gtk_string_object_get_type: FT;
    gtk gtk_file_filter_get_type: FT;
    // Fenster und Behaelter
    gtk gtk_window_new: F0;
    gtk gtk_window_set_title: FPs;
    gtk gtk_window_get_title: FPg;
    gtk gtk_window_set_default_size: unsafe extern "C" fn(P, c_int, c_int);
    gtk gtk_window_set_child: FPPv;
    gtk gtk_window_get_child: FPP;
    gtk gtk_window_present: FP;
    gtk gtk_window_destroy: FP;
    gtk gtk_box_new: unsafe extern "C" fn(c_int, c_int) -> P;
    gtk gtk_box_append: FPPv;
    gtk gtk_box_remove: FPPv;
    gtk gtk_orientable_get_orientation: FPi;
    gtk gtk_grid_new: F0;
    gtk gtk_grid_attach: unsafe extern "C" fn(P, P, c_int, c_int, c_int, c_int);
    gtk gtk_grid_remove: FPPv;
    gtk gtk_grid_set_row_spacing: unsafe extern "C" fn(P, c_uint);
    gtk gtk_grid_set_column_spacing: unsafe extern "C" fn(P, c_uint);
    gtk gtk_notebook_new: F0;
    gtk gtk_notebook_append_page: unsafe extern "C" fn(P, P, P) -> c_int;
    gtk gtk_notebook_get_current_page: FPi;
    gtk gtk_notebook_set_current_page: FPseti;
    gtk gtk_notebook_page_num: unsafe extern "C" fn(P, P) -> c_int;
    gtk gtk_notebook_remove_page: FPseti;
    gtk gtk_scrolled_window_new: F0;
    gtk gtk_scrolled_window_set_child: FPPv;
    gtk gtk_scrolled_window_get_child: FPP;
    gtk gtk_frame_new: FS;
    gtk gtk_frame_set_child: FPPv;
    gtk gtk_frame_get_child: FPP;
    gtk gtk_frame_set_label: FPs;
    gtk gtk_frame_get_label: FPg;
    gtk gtk_separator_new: unsafe extern "C" fn(c_int) -> P;
    // Widgets
    gtk gtk_button_new_with_mnemonic: FS;
    gtk gtk_button_set_label: FPs;
    gtk gtk_button_get_label: FPg;
    gtk gtk_check_button_new_with_mnemonic: FS;
    gtk gtk_check_button_get_active: FPb;
    gtk gtk_check_button_set_active: FPsetb;
    gtk gtk_check_button_set_label: FPs;
    gtk gtk_check_button_get_label: FPg;
    // Radioknoepfe und kleine Widgets (kleine.rs)
    gtk gtk_check_button_set_group: FPPv;
    gobject g_object_weak_ref: unsafe extern "C" fn(P, P, P);
    gtk gtk_widget_set_valign: FPseti;
    gtk gtk_widget_get_first_child: FPP;
    gtk gtk_widget_get_next_sibling: FPP;
    gtk gtk_expander_get_type: FT;
    gtk gtk_expander_new_with_mnemonic: FS;
    gtk gtk_expander_set_expanded: FPsetb;
    gtk gtk_expander_get_expanded: FPb;
    gtk gtk_expander_set_label: FPs;
    gtk gtk_expander_get_label: FPg;
    gtk gtk_expander_set_child: FPPv;
    gtk gtk_expander_get_child: FPP;
    gtk gtk_switch_get_type: FT;
    gtk gtk_switch_new: F0;
    gtk gtk_switch_set_active: FPsetb;
    gtk gtk_switch_get_active: FPb;
    gtk gtk_spinner_get_type: FT;
    gtk gtk_spinner_new: F0;
    gtk gtk_spinner_set_spinning: FPsetb;
    gtk gtk_spinner_get_spinning: FPb;
    gtk gtk_progress_bar_pulse: FP;
    gtk gtk_progress_bar_set_pulse_step: FPsetd;
    gtk gtk_stack_get_type: FT;
    gtk gtk_stack_new: F0;
    gtk gtk_stack_add_titled: unsafe extern "C" fn(P, P, *const c_char, *const c_char) -> P;
    gtk gtk_stack_set_visible_child: FPPv;
    gtk gtk_stack_get_visible_child: FPP;
    gtk gtk_stack_get_visible_child_name: FPg;
    gtk gtk_stack_get_child_by_name: unsafe extern "C" fn(P, *const c_char) -> P;
    gtk gtk_stack_set_transition_type: FPseti;
    gtk gtk_stack_switcher_new: F0;
    gtk gtk_stack_switcher_set_stack: FPPv;
    // Bausteine (einfach.rs), Fenster (fenster.rs), Reiter (reiter.rs)
    gtk gtk_toggle_button_get_type: FT;
    gtk gtk_toggle_button_new_with_mnemonic: FS;
    gtk gtk_toggle_button_set_active: FPsetb;
    gtk gtk_toggle_button_get_active: FPb;
    gtk gtk_button_set_icon_name: FPs;
    gtk gtk_button_set_child: FPPv;
    gtk gtk_button_get_child: FPP;
    gtk gtk_button_set_has_frame: FPsetb;
    gtk gtk_button_new_from_icon_name: FS;
    gtk gtk_label_new_with_mnemonic: FS;
    gtk gtk_label_set_mnemonic_widget: FPPv;
    gtk gtk_label_set_text_with_mnemonic: FPs;
    gtk gtk_label_get_label: FPg;
    gtk gtk_image_new_from_icon_name: FS;
    gtk gtk_image_set_pixel_size: FPseti;
    gtk gtk_icon_theme_get_for_display: FPP;
    gtk gtk_icon_theme_add_search_path: FPs;
    gtk gtk_list_box_get_type: FT;
    gtk gtk_list_box_row_get_type: FT;
    gtk gtk_list_box_new: F0;
    gtk gtk_list_box_append: FPPv;
    gtk gtk_list_box_remove: FPPv;
    gtk gtk_list_box_get_row_at_index: unsafe extern "C" fn(P, c_int) -> P;
    gtk gtk_list_box_get_selected_row: FPP;
    gtk gtk_list_box_select_row: FPPv;
    gtk gtk_list_box_unselect_all: FP;
    gtk gtk_list_box_row_get_index: FPi;
    gtk gtk_header_bar_get_type: FT;
    gtk gtk_header_bar_new: F0;
    gtk gtk_header_bar_set_title_widget: FPPv;
    gtk gtk_header_bar_pack_start: FPPv;
    gtk gtk_header_bar_pack_end: FPPv;
    gtk gtk_header_bar_remove: FPPv;
    gtk gtk_window_set_titlebar: FPPv;
    gtk gtk_menu_button_get_type: FT;
    gtk gtk_menu_button_new: F0;
    gtk gtk_menu_button_set_icon_name: FPs;
    gtk gtk_menu_button_set_menu_model: FPPv;
    gtk gtk_paned_get_type: FT;
    gtk gtk_paned_new: unsafe extern "C" fn(c_int) -> P;
    gtk gtk_paned_set_start_child: FPPv;
    gtk gtk_paned_set_end_child: FPPv;
    gtk gtk_paned_get_start_child: FPP;
    gtk gtk_paned_get_end_child: FPP;
    gtk gtk_revealer_get_type: FT;
    gtk gtk_revealer_new: F0;
    gtk gtk_revealer_set_child: FPPv;
    gtk gtk_revealer_get_child: FPP;
    gtk gtk_stack_remove: FPPv;
    gtk gtk_settings_get_default: F0;
    gtk gtk_window_fullscreen: FP;
    gtk gtk_window_unfullscreen: FP;
    gtk gtk_window_set_transient_for: FPPv;
    gtk gtk_window_get_transient_for: FPP;
    gtk gtk_window_set_modal: FPsetb;
    gtk gtk_window_set_destroy_with_parent: FPsetb;
    gtk gtk_window_get_default_size: unsafe extern "C" fn(P, *mut c_int, *mut c_int);
    gtk gtk_window_maximize: FP;
    gtk gtk_window_unmaximize: FP;
    gtk gtk_window_is_maximized: FPb;
    gtk gtk_window_set_icon_name: FPs;
    gtk gtk_notebook_get_n_pages: FPi;
    gtk gtk_notebook_get_nth_page: unsafe extern "C" fn(P, c_int) -> P;
    gtk gtk_notebook_get_tab_label: unsafe extern "C" fn(P, P) -> P;
    gtk gtk_notebook_set_tab_label: unsafe extern "C" fn(P, P, P);
    gtk gtk_notebook_set_tab_reorderable: unsafe extern "C" fn(P, P, GBool);
    gtk gtk_notebook_get_tab_reorderable: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_notebook_reorder_child: unsafe extern "C" fn(P, P, c_int);
    gtk gtk_widget_set_focus_on_click: FPsetb;
    gtk gtk_style_context_remove_provider_for_display: FPPv;
    gtk gtk_label_new: FS;
    gtk gtk_label_set_text: FPs;
    gtk gtk_label_get_text: FPg;
    gtk gtk_entry_new: F0;
    gtk gtk_editable_set_text: FPs;
    gtk gtk_editable_get_text: FPg;
    gtk gtk_spin_button_new_with_range: unsafe extern "C" fn(f64, f64, f64) -> P;
    gtk gtk_spin_button_get_value: FPd;
    gtk gtk_spin_button_update: FP;
    gtk gtk_spin_button_set_value: FPsetd;
    gtk gtk_drop_down_new_from_strings: unsafe extern "C" fn(*const *const c_char) -> P;
    gtk gtk_drop_down_get_selected: unsafe extern "C" fn(P) -> c_uint;
    gtk gtk_drop_down_set_selected: unsafe extern "C" fn(P, c_uint);
    gtk gtk_drop_down_get_selected_item: FPP;
    gtk gtk_drop_down_get_model: FPP;
    gtk gtk_string_list_append: FPs;
    gtk gtk_string_list_splice: unsafe extern "C" fn(P, c_uint, c_uint, *const *const c_char);
    gtk gtk_string_object_get_string: FPg;
    gtk gtk_text_view_new: F0;
    gtk gtk_text_view_get_buffer: FPP;
    gtk gtk_text_buffer_set_text: unsafe extern "C" fn(P, *const c_char, c_int);
    gtk gtk_text_buffer_get_bounds: unsafe extern "C" fn(P, P, P);
    gtk gtk_text_buffer_get_text: unsafe extern "C" fn(P, P, P, GBool) -> *mut c_char;
    gtk gtk_text_buffer_get_char_count: FPi;
    gtk gtk_text_buffer_get_insert: FPP;
    gtk gtk_text_buffer_get_iter_at_mark: unsafe extern "C" fn(P, P, P);
    gtk gtk_text_buffer_get_iter_at_offset: unsafe extern "C" fn(P, P, c_int);
    gtk gtk_text_buffer_get_selection_bounds: unsafe extern "C" fn(P, P, P) -> GBool;
    gtk gtk_text_buffer_place_cursor: FPPv;
    gtk gtk_text_buffer_select_range: unsafe extern "C" fn(P, P, P);
    gtk gtk_text_buffer_insert: unsafe extern "C" fn(P, P, *const c_char, c_int);
    gtk gtk_text_buffer_delete: unsafe extern "C" fn(P, P, P);
    gtk gtk_text_buffer_begin_user_action: FP;
    gtk gtk_text_buffer_end_user_action: FP;
    gtk gtk_text_buffer_begin_irreversible_action: FP;
    gtk gtk_text_buffer_end_irreversible_action: FP;
    gtk gtk_text_buffer_get_can_undo: FPb;
    gtk gtk_text_buffer_get_can_redo: FPb;
    gtk gtk_text_buffer_undo: FP;
    gtk gtk_text_buffer_redo: FP;
    gtk gtk_text_buffer_create_mark: unsafe extern "C" fn(P, *const c_char, P, GBool) -> P;
    gtk gtk_text_buffer_delete_mark: FPPv;
    gtk gtk_text_buffer_get_tag_table: FPP;
    gtk gtk_text_buffer_apply_tag: unsafe extern "C" fn(P, P, P, P);
    gtk gtk_text_buffer_remove_tag: unsafe extern "C" fn(P, P, P, P);
    gtk gtk_text_buffer_remove_all_tags: unsafe extern "C" fn(P, P, P);
    gtk gtk_text_tag_new: FS;
    gtk gtk_text_tag_table_add: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_text_tag_table_lookup: unsafe extern "C" fn(P, *const c_char) -> P;
    gtk gtk_text_iter_get_offset: FPi;
    gtk gtk_text_iter_has_tag: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_text_view_scroll_mark_onscreen: FPPv;
    gtk gtk_text_view_add_overlay: unsafe extern "C" fn(P, P, c_int, c_int);
    gtk gtk_text_view_move_overlay: unsafe extern "C" fn(P, P, c_int, c_int);
    gtk gtk_text_view_get_line_yrange: unsafe extern "C" fn(P, P, *mut c_int, *mut c_int);
    gtk gtk_text_view_get_left_margin: FPi;
    gtk gtk_text_view_get_right_margin: FPi;
    gtk gtk_text_iter_set_line_offset: FPseti;
    gtk gtk_text_iter_forward_line: FPb;
    gtk gtk_text_tag_set_priority: FPseti;
    gtk gtk_text_tag_table_get_size: FPi;
    gtk gtk_text_tag_table_remove: FPPv;
    gtk gtk_drawing_area_set_content_width: FPseti;
    gtk gtk_drawing_area_set_content_height: FPseti;
    gtk gtk_widget_set_can_target: FPsetb;
    gtk gtk_widget_get_scale_factor: FPi;
    gtk gtk_widget_allocate: unsafe extern "C" fn(P, c_int, c_int, c_int, P);
    gtk gtk_drag_source_new: F0;
    gtk gtk_drag_source_set_actions: FPseti;
    gtk gtk_drag_source_set_icon: unsafe extern "C" fn(P, P, c_int, c_int);
    gtk gtk_drag_source_set_content: FPPv;
    gtk gtk_drag_source_get_content: FPP;
    gtk gdk_content_provider_new_for_bytes: unsafe extern "C" fn(*const c_char, P) -> P;
    gtk gtk_drop_target_async_new: unsafe extern "C" fn(P, c_int) -> P;
    gtk gdk_content_formats_new: unsafe extern "C" fn(*const *const c_char, c_uint) -> P;
    gtk gdk_drop_finish: FPseti;
    gtk gtk_drop_target_new: unsafe extern "C" fn(GType, c_int) -> P;
    gtk gdk_file_list_get_type: unsafe extern "C" fn() -> GType;
    gtk gdk_file_list_get_files: FPP;
    gtk gtk_drop_controller_motion_new: F0;
    gtk gtk_widget_remove_controller: FPPv;
    gtk gtk_scrolled_window_get_hadjustment: FPP;
    gtk gtk_scrolled_window_get_vadjustment: FPP;
    gtk gtk_adjustment_set_value: unsafe extern "C" fn(P, f64);
    gtk gtk_adjustment_get_value: unsafe extern "C" fn(P) -> f64;
    gtk gtk_adjustment_clamp_page: unsafe extern "C" fn(P, f64, f64);
    gtk gtk_viewport_get_child: FPP;
    glib g_bytes_new: unsafe extern "C" fn(P, usize) -> P;
    glib g_bytes_unref: FP;
    glib g_slist_free: FP;
    glib g_idle_add: unsafe extern "C" fn(P, P) -> c_uint;
    glib g_filename_to_uri: unsafe extern "C" fn(*const c_char, *const c_char, *mut P) -> *mut c_char;
    glib g_filename_from_uri: unsafe extern "C" fn(*const c_char, *mut P, *mut P) -> *mut c_char;
    gtk gtk_widget_add_tick_callback: unsafe extern "C" fn(P, P, P, P) -> c_uint;
    gtk gtk_scrollable_get_hadjustment: FPP;
    gtk gtk_scrollable_get_vadjustment: FPP;
    gtk gtk_text_view_window_to_buffer_coords: unsafe extern "C" fn(P, c_int, c_int, c_int, *mut c_int, *mut c_int);
    gtk gtk_text_view_get_iter_at_location: unsafe extern "C" fn(P, P, c_int, c_int) -> GBool;
    gtk gtk_text_view_set_extra_menu: FPPv;
    gtk gtk_text_view_scroll_to_mark: unsafe extern "C" fn(P, P, f64, GBool, f64, f64);
    gtk gdk_rgba_to_string: unsafe extern "C" fn(P) -> *mut c_char;
    gtk gtk_scale_new_with_range: unsafe extern "C" fn(c_int, f64, f64, f64) -> P;
    gtk gtk_range_get_value: FPd;
    gtk gtk_range_set_value: FPsetd;
    gtk gtk_progress_bar_new: F0;
    gtk gtk_progress_bar_get_fraction: FPd;
    gtk gtk_progress_bar_set_fraction: FPsetd;
    gtk gtk_progress_bar_set_text: FPs;
    gtk gtk_progress_bar_get_text: FPg;
    gtk gtk_progress_bar_set_show_text: FPsetb;
    gtk gtk_picture_new_for_paintable: FPP;
    gtk gdk_texture_new_from_file: unsafe extern "C" fn(P, *mut P) -> P;
    // Bilder (gdk-pixbuf; GDK selbst liest kein EXIF)
    pixbuf gdk_pixbuf_new_from_file: unsafe extern "C" fn(*const c_char, *mut P) -> P;
    pixbuf gdk_pixbuf_new_from_file_at_scale: unsafe extern "C" fn(*const c_char, c_int, c_int, GBool, *mut P) -> P;
    pixbuf gdk_pixbuf_get_file_info: unsafe extern "C" fn(*const c_char, *mut c_int, *mut c_int) -> P;
    pixbuf gdk_pixbuf_apply_embedded_orientation: FPP;
    pixbuf gdk_pixbuf_get_width: FPi;
    pixbuf gdk_pixbuf_get_height: FPi;
    pixbuf gdk_pixbuf_scale_simple: unsafe extern "C" fn(P, c_int, c_int, c_int) -> P;
    pixbuf gdk_pixbuf_new: unsafe extern "C" fn(c_int, GBool, c_int, c_int, c_int) -> P;
    pixbuf gdk_pixbuf_get_pixels: unsafe extern "C" fn(P) -> *mut u8;
    pixbuf gdk_pixbuf_get_rowstride: FPi;
    gtk gdk_texture_new_for_pixbuf: FPP;
    gtk gdk_paintable_get_intrinsic_width: FPi;
    gtk gdk_paintable_get_intrinsic_height: FPi;
    gtk gdk_cairo_set_source_pixbuf: unsafe extern "C" fn(P, P, f64, f64);
    gobject g_value_set_boxed: FPPv;
    gobject g_value_get_boxed: FPP;
    gobject g_value_set_object: FPPv;
    gtk gdk_rgba_parse: unsafe extern "C" fn(P, *const c_char) -> GBool;
    gtk gtk_picture_set_paintable: FPPv;
    gtk gtk_picture_get_paintable: FPP;
    gtk gtk_image_set_from_paintable: FPPv;
    gtk gtk_image_get_paintable: FPP;
    gtk gtk_image_get_pixel_size: FPi;
    gtk gtk_image_get_storage_type: FPi;
    // die Zeichenflaeche und ihre Ereignisse
    gtk gtk_drawing_area_new: F0;
    gtk gtk_drawing_area_get_type: FT;
    gtk gtk_drawing_area_set_draw_func: unsafe extern "C" fn(P, P, P, P);
    gtk gtk_widget_queue_draw: FP;
    gtk gtk_widget_set_cursor_from_name: FPs;
    gtk gtk_widget_get_cursor: FPP;
    gtk gdk_cursor_get_name: FPg;
    gtk gtk_widget_set_focusable: FPsetb;
    gtk gtk_widget_grab_focus: FPb;
    gtk gtk_widget_get_mapped: FPb;
    gtk gtk_widget_get_native: FPP;
    gtk gtk_native_get_surface_transform: unsafe extern "C" fn(P, *mut f64, *mut f64);
    gtk gtk_widget_translate_coordinates: unsafe extern "C" fn(P, P, f64, f64, *mut f64, *mut f64) -> GBool;
    gtk gtk_gesture_click_new: F0;
    gtk gtk_gesture_single_set_button: FPseti;
    gtk gtk_gesture_single_get_current_button: FPi;
    gtk gtk_gesture_set_state: unsafe extern "C" fn(P, c_int) -> GBool;
    gtk gtk_event_controller_motion_new: F0;
    gtk gtk_event_controller_scroll_new: unsafe extern "C" fn(c_int) -> P;
    gtk gtk_event_controller_key_new: F0;
    gtk gtk_event_controller_get_widget: FPP;
    gtk gtk_event_controller_get_current_event: FPP;
    gtk gtk_event_controller_get_current_event_state: FPi;
    gtk gdk_event_get_position: unsafe extern "C" fn(P, *mut f64, *mut f64) -> GBool;
    gtk gdk_keyval_name: unsafe extern "C" fn(c_uint) -> *const c_char;
    gtk gtk_accelerator_parse: unsafe extern "C" fn(*const c_char, *mut c_uint, *mut c_uint) -> GBool;
    gtk gtk_widget_paintable_new: FPP;
    gtk gtk_snapshot_new: F0;
    gtk gdk_paintable_snapshot: unsafe extern "C" fn(P, P, f64, f64);
    gtk gtk_snapshot_free_to_node: FPP;
    gtk gtk_widget_snapshot_child: unsafe extern "C" fn(P, P, P);
    gtk gtk_snapshot_translate: unsafe extern "C" fn(P, *const [f32; 2]);
    gtk gsk_render_node_draw: FPPv;
    gtk gsk_render_node_unref: FP;
    // cairo
    cairo cairo_image_surface_create: unsafe extern "C" fn(c_int, c_int, c_int) -> P;
    cairo cairo_pdf_surface_create_for_stream: unsafe extern "C" fn(P, P, f64, f64) -> P;
    cairo cairo_svg_surface_create_for_stream: unsafe extern "C" fn(P, P, f64, f64) -> P;
    cairo cairo_surface_write_to_png_stream: unsafe extern "C" fn(P, P, P) -> c_int;
    cairo cairo_status_to_string: unsafe extern "C" fn(c_int) -> *const c_char;
    cairo cairo_create: FPP;
    cairo cairo_destroy: FP;
    cairo cairo_surface_finish: FP;
    cairo cairo_surface_destroy: FP;
    cairo cairo_surface_get_device_scale: unsafe extern "C" fn(P, *mut f64, *mut f64);
    cairo cairo_surface_get_type: FPi;
    cairo cairo_get_target: FPP;
    cairo cairo_user_to_device_distance: unsafe extern "C" fn(P, *mut f64, *mut f64);
    cairo cairo_scale: unsafe extern "C" fn(P, f64, f64);
    cairo cairo_translate: unsafe extern "C" fn(P, f64, f64);
    cairo cairo_rotate: FPsetd;
    cairo cairo_save: FP;
    cairo cairo_restore: FP;
    cairo cairo_clip: FP;
    cairo cairo_new_path: FP;
    cairo cairo_close_path: FP;
    cairo cairo_move_to: unsafe extern "C" fn(P, f64, f64);
    cairo cairo_line_to: unsafe extern "C" fn(P, f64, f64);
    cairo cairo_curve_to: unsafe extern "C" fn(P, f64, f64, f64, f64, f64, f64);
    cairo cairo_arc: unsafe extern "C" fn(P, f64, f64, f64, f64, f64);
    cairo cairo_rectangle: unsafe extern "C" fn(P, f64, f64, f64, f64);
    cairo cairo_set_source_rgba: unsafe extern "C" fn(P, f64, f64, f64, f64);
    cairo cairo_set_line_width: FPsetd;
    cairo cairo_set_dash: unsafe extern "C" fn(P, *const f64, c_int, f64);
    cairo cairo_set_line_cap: FPseti;
    cairo cairo_set_line_join: FPseti;
    cairo cairo_stroke: FP;
    cairo cairo_fill: FP;
    cairo cairo_paint: FP;
    cairo cairo_paint_with_alpha: FPsetd;
    cairo cairo_get_source: FPP;
    cairo cairo_pattern_set_filter: FPseti;
    // pango
    pango pango_font_map_create_context: FPP;
    pango pango_layout_new: FPP;
    pango pango_layout_set_text: unsafe extern "C" fn(P, *const c_char, c_int);
    pango pango_layout_set_font_description: FPPv;
    pango pango_font_description_from_string: FS;
    pango pango_font_description_free: FP;
    pango pango_layout_set_width: FPseti;
    pango pango_layout_set_height: FPseti;
    pango pango_layout_set_wrap: FPseti;
    pango pango_layout_set_ellipsize: FPseti;
    pango pango_layout_set_alignment: FPseti;
    pango pango_layout_get_size: unsafe extern "C" fn(P, *mut c_int, *mut c_int);
    pangocairo pango_cairo_font_map_get_default: F0;
    pangocairo pango_cairo_update_layout: FPPv;
    pangocairo pango_cairo_show_layout: FPPv;
    // Tabelle, Kalender
    gtk gtk_tree_view_get_type: FT;
    gtk gtk_tree_store_newv: unsafe extern "C" fn(c_int, *mut GType) -> P;
    gtk gtk_tree_view_new_with_model: FPP;
    gtk gtk_cell_renderer_text_new: F0;
    gtk gtk_tree_view_column_new: F0;
    gtk gtk_tree_view_column_set_title: FPs;
    gtk gtk_tree_view_column_pack_start: unsafe extern "C" fn(P, P, GBool);
    gtk gtk_tree_view_column_add_attribute: unsafe extern "C" fn(P, P, *const c_char, c_int);
    gtk gtk_tree_view_column_set_resizable: FPsetb;
    gtk gtk_tree_view_column_set_sort_column_id: FPseti;
    gtk gtk_tree_sortable_set_sort_func: unsafe extern "C" fn(P, c_int, P, P, P);
    gtk gtk_tree_sortable_set_sort_column_id: unsafe extern "C" fn(P, c_int, c_int);
    gtk gtk_tree_view_append_column: unsafe extern "C" fn(P, P) -> c_int;
    gtk gtk_tree_view_set_show_expanders: FPsetb;
    gtk gtk_tree_view_get_selection: FPP;
    gtk gtk_tree_view_expand_all: FP;
    gtk gtk_tree_view_collapse_all: FP;
    gtk gtk_tree_view_expand_to_path: FPPv;
    gtk gtk_tree_view_collapse_row: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_tree_view_row_expanded: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_tree_view_scroll_to_cell: unsafe extern "C" fn(P, P, P, GBool, f32, f32);
    gtk gtk_tree_selection_set_mode: FPseti;
    gtk gtk_tree_selection_get_mode: FPi;
    gtk gtk_tree_selection_selected_foreach: unsafe extern "C" fn(P, P, P);
    gtk gtk_tree_selection_unselect_all: FP;
    gtk gtk_tree_selection_select_iter: FPPv;
    gtk gtk_tree_selection_unselect_iter: FPPv;
    gtk gtk_tree_store_append: unsafe extern "C" fn(P, P, P);
    gtk gtk_tree_store_set_value: unsafe extern "C" fn(P, P, c_int, P);
    gtk gtk_tree_store_remove: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_tree_store_clear: FP;
    gtk gtk_tree_model_get_value: unsafe extern "C" fn(P, P, c_int, P);
    gtk gtk_tree_model_iter_children: unsafe extern "C" fn(P, P, P) -> GBool;
    gtk gtk_tree_model_iter_next: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_tree_model_iter_parent: unsafe extern "C" fn(P, P, P) -> GBool;
    gtk gtk_tree_model_get_path: unsafe extern "C" fn(P, P) -> P;
    gtk gtk_tree_model_get_iter_from_string: unsafe extern "C" fn(P, P, *const c_char) -> GBool;
    gtk gtk_tree_path_free: FP;
    gtk gtk_tree_path_up: FPb;
    gtk gtk_tree_path_get_depth: FPi;
    gtk gtk_tree_path_to_string: unsafe extern "C" fn(P) -> *mut c_char;
    gtk gtk_calendar_get_type: FT;
    gtk gtk_calendar_new: F0;
    gtk gtk_calendar_select_day: FPPv;
    gtk gtk_calendar_get_date: FPP;
    gtk gtk_calendar_mark_day: unsafe extern "C" fn(P, c_uint);
    gtk gtk_calendar_unmark_day: unsafe extern "C" fn(P, c_uint);
    gtk gtk_calendar_clear_marks: FP;
    gtk gtk_calendar_get_day_is_marked: unsafe extern "C" fn(P, c_uint) -> GBool;
    glib g_date_time_new_local: unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_int, f64) -> P;
    glib g_date_time_get_year: FPi;
    glib g_date_time_get_month: FPi;
    glib g_date_time_get_day_of_month: FPi;
    glib g_date_time_unref: FP;
    glib g_utf8_casefold: unsafe extern "C" fn(*const c_char, isize) -> *mut c_char;
    glib g_utf8_collate_key_for_filename: unsafe extern "C" fn(*const c_char, isize) -> *mut c_char;
    gobject g_signal_lookup: unsafe extern "C" fn(*const c_char, GType) -> c_uint;
    gobject g_signal_handlers_block_matched: unsafe extern "C" fn(P, c_int, c_uint, u32, P, P, P) -> c_uint;
    gobject g_signal_handlers_unblock_matched: unsafe extern "C" fn(P, c_int, c_uint, u32, P, P, P) -> c_uint;
    // allgemein
    gtk gtk_widget_set_visible: FPsetb;
    gtk gtk_widget_get_parent: FPP;
    gtk gtk_widget_get_ancestor: unsafe extern "C" fn(P, GType) -> P;
    gtk gtk_widget_get_root: FPP;
    gtk gtk_widget_get_width: FPi;
    gtk gtk_widget_get_height: FPi;
    gtk gtk_widget_set_hexpand: FPsetb;
    gtk gtk_widget_set_vexpand: FPsetb;
    gtk gtk_widget_set_margin_start: FPseti;
    gtk gtk_widget_set_margin_end: FPseti;
    gtk gtk_widget_set_margin_top: FPseti;
    gtk gtk_widget_set_margin_bottom: FPseti;
    gtk gtk_widget_add_css_class: FPs;
    gtk gtk_widget_remove_css_class: FPs;
    gtk gtk_widget_insert_action_group: unsafe extern "C" fn(P, *const c_char, P);
    gtk gtk_widget_add_controller: FPPv;
    gtk gtk_native_get_renderer: FPP;
    gtk gtk_css_provider_new: F0;
    gtk gtk_css_provider_load_from_data: unsafe extern "C" fn(P, *const c_char, isize);
    gtk gtk_style_context_add_provider_for_display: unsafe extern "C" fn(P, P, c_uint);
    gtk gdk_display_get_default: F0;
    gtk gdk_gl_context_clear_current: unsafe extern "C" fn();
    // Menues
    gtk gtk_popover_menu_bar_new_from_model: FPP;
    gtk gtk_shortcut_controller_new: F0;
    gtk gtk_shortcut_controller_set_scope: FPseti;
    gtk gtk_shortcut_controller_add_shortcut: FPPv;
    gtk gtk_shortcut_new: unsafe extern "C" fn(P, P) -> P;
    gtk gtk_shortcut_trigger_parse_string: FS;
    gtk gtk_named_action_new: FS;
    gtk gtk_shortcut_controller_new_for_model: FPP;
    gtk gtk_shortcut_get_type: FT;
    gtk gtk_shortcut_get_trigger: FPP;
    gtk gtk_shortcut_get_action: FPP;
    gtk gtk_shortcut_trigger_equal: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_shortcut_action_activate: unsafe extern "C" fn(P, c_uint, P, P) -> GBool;
    gtk gtk_callback_action_new: unsafe extern "C" fn(P, P, P) -> P;
    gtk gtk_event_controller_set_propagation_phase: FPseti;
    gtk gtk_widget_insert_after: unsafe extern "C" fn(P, P, P);
    gtk gtk_widget_unparent: FP;
    gtk gtk_widget_pick: unsafe extern "C" fn(P, f64, f64, c_int) -> P;
    gtk gtk_root_get_focus: FPP;
    gtk gtk_popover_get_type: FT;
    gtk gtk_popover_menu_get_type: FT;
    gtk gtk_popover_new: F0;
    gtk gtk_popover_menu_new_from_model: FPP;
    gtk gtk_popover_set_child: FPPv;
    gtk gtk_popover_get_child: FPP;
    gtk gtk_popover_popup: FP;
    gtk gtk_popover_set_pointing_to: FPPv;
    gtk gtk_popover_set_has_arrow: FPsetb;
    gtk gtk_widget_set_halign: FPseti;
    gtk gtk_tree_view_get_path_at_pos: unsafe extern "C" fn(P, c_int, c_int, *mut P, P, P, P) -> GBool;
    gtk gtk_tree_view_convert_widget_to_bin_window_coords: unsafe extern "C" fn(P, c_int, c_int, *mut c_int, *mut c_int);
    gtk gtk_tree_selection_path_is_selected: unsafe extern "C" fn(P, P) -> GBool;
    gtk gtk_tree_selection_select_path: FPPv;
    // Oberflaechen
    gtk gtk_builder_new: F0;
    gtk gtk_builder_add_from_string: unsafe extern "C" fn(P, *const c_char, isize, *mut P) -> GBool;
    gtk gtk_builder_get_object: unsafe extern "C" fn(P, *const c_char) -> P;
    gtk gtk_file_filter_new: F0;
    gtk gtk_file_filter_set_name: FPs;
    gtk gtk_file_filter_add_pattern: FPs;
    // GObject
    gobject g_signal_connect_data: unsafe extern "C" fn(P, *const c_char, P, P, P, c_int) -> c_ulong;
    gobject g_signal_parse_name: unsafe extern "C" fn(*const c_char, GType, *mut c_uint, *mut u32, GBool) -> GBool;
    gobject g_signal_emit_by_name: unsafe extern "C" fn(P, *const c_char, ...);
    gobject g_object_ref_sink: FPP;
    gobject g_object_ref: FPP;
    gobject g_object_unref: FP;
    gobject g_object_get_data: unsafe extern "C" fn(P, *const c_char) -> P;
    gobject g_object_set_data: unsafe extern "C" fn(P, *const c_char, P);
    gobject g_object_set_data_full: unsafe extern "C" fn(P, *const c_char, P, P);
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
    glib g_main_loop_new: unsafe extern "C" fn(P, GBool) -> P;
    glib g_main_loop_run: FP;
    glib g_main_loop_quit: FP;
    glib g_main_loop_unref: FP;
    glib g_main_context_pending: unsafe extern "C" fn(P) -> GBool;
    glib g_main_context_iteration: unsafe extern "C" fn(P, GBool) -> GBool;
    glib g_timeout_add: unsafe extern "C" fn(c_uint, P, P) -> c_uint;
    gtk gtk_window_get_toplevels: F0;
    gtk gtk_widget_get_visible: FPb;
    // fuer den Wecker (wecker.rs)
    glib g_main_context_default: F0;
    glib g_main_context_acquire: FPb;
    glib g_main_context_release: FP;
    glib g_main_context_prepare: unsafe extern "C" fn(P, *mut c_int) -> GBool;
    glib g_main_context_query: unsafe extern "C" fn(P, c_int, *mut c_int, *mut wecker::GPollFD, c_int) -> c_int;
    glib g_main_context_check: unsafe extern "C" fn(P, c_int, *mut wecker::GPollFD, c_int) -> GBool;
    glib g_main_context_dispatch: FP;
    glib g_free: FP;
    glib g_strdup: unsafe extern "C" fn(*const c_char) -> *mut c_char;
    glib g_variant_new_boolean: unsafe extern "C" fn(GBool) -> P;
    glib g_variant_get_boolean: FPb;
    glib g_variant_unref: FP;
    glib g_variant_new_string: FS;
    glib g_variant_get_string: unsafe extern "C" fn(P, *mut usize) -> *const c_char;
    glib g_error_free: FP;
    // GIO
    gio g_menu_get_type: FT;
    gio g_simple_action_get_type: FT;
    gio g_menu_new: F0;
    gio g_menu_append: unsafe extern "C" fn(P, *const c_char, *const c_char);
    gio g_menu_insert: unsafe extern "C" fn(P, c_int, *const c_char, *const c_char);
    gio g_menu_remove: FPseti;
    gio g_menu_append_submenu: unsafe extern "C" fn(P, *const c_char, P);
    gio g_menu_append_section: unsafe extern "C" fn(P, *const c_char, P);
    gio g_menu_model_get_n_items: FPi;
    gio g_menu_model_get_item_attribute: unsafe extern "C" fn(P, c_int, *const c_char, *const c_char, ...) -> GBool;
    gio g_simple_action_group_new: F0;
    gio g_simple_action_new: unsafe extern "C" fn(*const c_char, P) -> P;
    gio g_simple_action_new_stateful: unsafe extern "C" fn(*const c_char, P, P) -> P;
    gio g_action_get_state: FPP;
    gio g_action_change_state: FPPv;
    gio g_action_map_add_action: FPPv;
    gio g_action_map_remove_action: FPs;
    gio g_action_activate: FPPv;
    gio g_action_get_name: FPg;
    gio g_list_model_get_n_items: unsafe extern "C" fn(P) -> c_uint;
    gio g_list_model_get_item: unsafe extern "C" fn(P, c_uint) -> P;
    gio g_list_store_new: unsafe extern "C" fn(GType) -> P;
    gio g_list_store_append: FPPv;
    gio g_list_store_remove: unsafe extern "C" fn(P, c_uint);
    gio g_action_map_lookup_action: unsafe extern "C" fn(P, *const c_char) -> P;
    gio g_file_new_for_path: FS;
    gio g_file_get_path: unsafe extern "C" fn(P) -> *mut c_char;
    gio g_cancellable_new: F0;
    gio g_cancellable_cancel: FP;
}
frei {
    gtk gtk_viewport_scroll_to: unsafe extern "C" fn(P, P, P);
    // Mithoeren auf dem Session-Bus (portal.rs)
    gio g_bus_get_sync: unsafe extern "C" fn(c_int, P, *mut P) -> P;
    gio g_dbus_connection_add_filter: unsafe extern "C" fn(P, P, P, P) -> c_uint;
    gio g_dbus_message_get_message_type: unsafe extern "C" fn(P) -> c_int;
    gio g_dbus_message_get_interface: unsafe extern "C" fn(P) -> *const c_char;
    gio g_dbus_message_get_serial: unsafe extern "C" fn(P) -> u32;
    gio g_dbus_message_get_reply_serial: unsafe extern "C" fn(P) -> u32;
    // ab GTK 4.10
    gtk gtk_alert_dialog_new: unsafe extern "C" fn(*const c_char, ...) -> P;
    gtk gtk_alert_dialog_set_buttons: unsafe extern "C" fn(P, *const *const c_char);
    gtk gtk_alert_dialog_set_cancel_button: FPseti;
    gtk gtk_alert_dialog_choose: FAsync;
    gtk gtk_alert_dialog_choose_finish: unsafe extern "C" fn(P, P, *mut P) -> c_int;
    gtk gtk_file_dialog_new: F0;
    gtk gtk_file_dialog_set_title: FPs;
    gtk gtk_file_dialog_set_filters: FPPv;
    gtk gtk_file_dialog_set_initial_name: FPs;
    gtk gtk_file_dialog_open: FAsync;
    gtk gtk_file_dialog_open_finish: FFinish;
    gtk gtk_file_dialog_save: FAsync;
    gtk gtk_file_dialog_save_finish: FFinish;
    gtk gtk_file_dialog_open_multiple: FAsync;
    gtk gtk_file_dialog_open_multiple_finish: FFinish;
    gtk gtk_file_dialog_select_folder: FAsync;
    gtk gtk_file_dialog_select_folder_finish: FFinish;
    gtk gtk_file_dialog_set_initial_folder: FPPv;
}
}

/// Die GTypes, nach denen das Modul die Art eines Objekts bestimmt.
struct Typen {
    widget: GType, window: GType, dialog: GType, spin: GType, editable: GType, textview: GType,
    drop: GType, check: GType, button: GType, label: GType, range: GType, progress: GType,
    kiste: GType, grid: GType, notebook: GType, scrolled: GType, viewport: GType, frame: GType,
    menubar: GType, picture: GType, image: GType, separator: GType, stringlist: GType,
    stringobject: GType, menu: GType, action: GType,
}

static GTK: OnceLock<Gtk> = OnceLock::new();
static TYPEN: OnceLock<Typen> = OnceLock::new();
static BIBS: OnceLock<Bibs> = OnceLock::new();
static MELDER: OnceLock<Melder> = OnceLock::new();

/// Je Bibliothek die Namen auf diesem System; unter Windows zuerst der
/// MSVC-Bau (gvsbuild: `gtk-4-1.dll`), dann MSYS2 (`libgtk-4-1.dll`).
fn namen() -> [&'static [&'static str]; 8] {
    if cfg!(windows) {
        [&["gtk-4-1.dll", "libgtk-4-1.dll"], &["gobject-2.0-0.dll", "libgobject-2.0-0.dll"],
         &["glib-2.0-0.dll", "libglib-2.0-0.dll"], &["gio-2.0-0.dll", "libgio-2.0-0.dll"],
         &["gdk_pixbuf-2.0-0.dll", "libgdk_pixbuf-2.0-0.dll"], &["cairo-2.dll", "libcairo-2.dll"],
         &["pango-1.0-0.dll", "libpango-1.0-0.dll"], &["pangocairo-1.0-0.dll", "libpangocairo-1.0-0.dll"]]
    } else if cfg!(target_os = "macos") {
        [&["libgtk-4.1.dylib"], &["libgobject-2.0.0.dylib"], &["libglib-2.0.0.dylib"], &["libgio-2.0.0.dylib"],
         &["libgdk_pixbuf-2.0.0.dylib"], &["libcairo.2.dylib"], &["libpango-1.0.0.dylib"], &["libpangocairo-1.0.0.dylib"]]
    } else {
        [&["libgtk-4.so.1"], &["libgobject-2.0.so.0"], &["libglib-2.0.so.0"], &["libgio-2.0.so.0"],
         &["libgdk_pixbuf-2.0.so.0"], &["libcairo.so.2"], &["libpango-1.0.so.0"], &["libpangocairo-1.0.so.0"]]
    }
}

/// Ein Pfad ohne das `\\?\` davor, mit dem die Laufzeit das Modul laedt.
/// Dahinter nimmt Windows einen Pfad woertlich, auch den Schraegstrich -- und
/// GTK setzt seine Pfade gemischt zusammen (`Adwaita\symbolic/actions`):
/// ein so geladenes GTK 3 fand kein einziges Sinnbild (Modul gtk).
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

/// Wo GTK gesucht wird. Nennt das Programm einen Ordner (`GTK4_INIT(pfad)`)
/// oder die Umgebung (`DHRT_GTK4_PATH`), nur dort. Sonst neben dem Modul
/// (`gtk4/bin`, `gtk4` -- dort liegt eine mitgegebene Laufzeit, die
/// Beilage aus `paket.json`; liegt das Modul im Unterordner seines Systems,
/// auch eine Stufe hoeher, neben der paket.json), dann im Suchweg des
/// Systems, unter macOS zuletzt in Homebrew.
fn ordner(pfad: &str) -> Vec<Option<PathBuf>> {
    if !pfad.is_empty() { return vec![Some(pfad.into())]; }
    if let Ok(p) = std::env::var("DHRT_GTK4_PATH") {
        if !p.is_empty() { return vec![Some(p.into())]; }
    }
    let mut v = Vec::new();
    if let Some(d) = eigener_ordner() {
        let system = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
        let oben = d.parent().filter(|_| d.file_name().map(|n| n.to_string_lossy() == system).unwrap_or(false))
            .map(Path::to_path_buf);
        for o in std::iter::once(d).chain(oben) {
            v.push(Some(o.join("gtk4").join("bin")));
            v.push(Some(o.join("gtk4")));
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
                // Wie im Modul gtk: GTK laedt selbst nach (Bildlader,
                // Medien), und das sucht nur im Suchweg -- ohne den Ordner
                // dort bricht GTK beim ersten Sinnbild den Prozess ab.
                use libloading::os::windows::{Library as W, LOAD_WITH_ALTERED_SEARCH_PATH};
                use std::os::windows::ffi::OsStrExt;
                #[link(name = "kernel32")]
                extern "system" { fn SetDllDirectoryW(ordner: *const u16) -> i32; }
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
        let ortname = match &ort { Some(d) => d.display().to_string(), None => "Suchweg des Systems".into() };
        for (i, gtkname) in n[0].iter().enumerate() {
            if let Some(d) = &ort { if !d.join(gtkname).is_file() { continue; } }
            if let Ok(gtk) = unsafe { eine_laden(&ort, gtkname) } {
                let rest = |k: usize| -> Result<Library, String> {
                    let name = n[k].get(i).or(n[k].first()).copied().unwrap_or("");
                    unsafe { eine_laden(&ort, name) }.map_err(|e| format!("{} ({})", name, e))
                };
                return Ok(Bibs {
                    gtk, gobject: rest(1)?, glib: rest(2)?, gio: rest(3)?,
                    pixbuf: rest(4)?, cairo: rest(5)?, pango: rest(6)?, pangocairo: rest(7)?,
                });
            }
        }
        versucht.push(ortname);
    }
    Err(format!("GTK 4 nicht gefunden ({} in: {}) -- unter Linux das Paket libgtk-4-1, unter macOS brew install gtk4, \
                 unter Windows den Ordner bin eines GTK-4-Baus (gvsbuild) als GTK4_INIT(pfad) oder DHRT_GTK4_PATH",
                n[0].join(" / "), versucht.join(", ")))
}

fn gtk(r: &Ruf) -> Result<&'static Gtk, Fehler> {
    GTK.get().ok_or_else(|| r.fehler("GTK 4 ist nicht bereit -- erst GTK4_INIT() rufen"))
}

fn typen() -> &'static Typen { TYPEN.get().expect("GTK4_INIT vor jedem Widget") }

/// Eine Funktion ab GTK 4.10 -- oder der Satz, welche Fassung es braucht.
fn ab_4_10<T: Copy>(r: &Ruf, g: &Gtk, f: Option<T>) -> Result<T, Fehler> {
    f.ok_or_else(|| r.fehler(&format!("braucht GTK 4.10 oder neuer (hier {})", unsafe { fassung(g) })))
}

unsafe fn fassung(g: &Gtk) -> String {
    format!("{}.{}.{}", (g.gtk_get_major_version)(), (g.gtk_get_minor_version)(), (g.gtk_get_micro_version)())
}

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

/// Die Meldung eines `GError` (ohne ihn freizugeben).
unsafe fn gerror_text(e: P) -> String {
    if e.is_null() { return "unbekannter Fehler".into(); }
    // struct GError { GQuark domain; gint code; gchar *message; }
    aus_c(*((e as *const u8).add(8) as *const *const c_char))
}

/// Die Meldung eines `GError` (und ihn freigeben).
unsafe fn gerror(g: &Gtk, e: P) -> String {
    let t = gerror_text(e);
    if !e.is_null() { (g.g_error_free)(e) }
    t
}

/// Der GType eines Objekts (`G_OBJECT_TYPE`).
unsafe fn typ_von(p: P) -> GType { **(p as *const *const GType) }

unsafe fn ist(g: &Gtk, p: P, t: GType) -> bool { (g.g_type_is_a)(typ_von(p), t) != 0 }

unsafe fn typname(g: &Gtk, t: GType) -> String { aus_c((g.g_type_name)(t)) }

// ------------------------------------------------------------ OpenGL

/// GDK 4 macht beim Start und beim Zeichnen seinen eigenen OpenGL-Kontext
/// aktuell (unter Windows auch, wenn es mit Cairo zeichnet) und laesst ihn
/// so -- danach zeichnet raylib im selben Faden in fremdes Land, ihr Fenster
/// bleibt schwarz. Die Wache merkt sich den Kontext, der vor dem Befehl
/// aktuell war, und stellt ihn danach wieder her. Vorher sagt sie GDK, dass
/// sein Kontext nicht mehr aktuell ist (`gdk_gl_context_clear_current`) --
/// GDK merkt sich das selbst und machte ihn sonst beim naechsten Zeichnen
/// nicht wieder aktuell. Aus mit `DHRT_GTK4_GL_LASSEN=1`.
#[derive(Clone, Copy)]
struct GlStand {
    #[cfg(windows)] dc: P,
    #[cfg(windows)] rc: P,
    #[cfg(all(unix, not(target_os = "macos")))] glx: [usize; 4],
    #[cfg(all(unix, not(target_os = "macos")))] egl: [usize; 4],
}

#[cfg(windows)]
#[link(name = "opengl32")]
extern "system" {
    fn wglGetCurrentContext() -> P;
    fn wglGetCurrentDC() -> P;
    fn wglMakeCurrent(dc: P, rc: P) -> i32;
}

/// GLX und EGL unter Linux: nur, wenn das Programm sie schon geladen hat
/// (raylib ueber GLFW). Die Wache laedt nichts selbst nach.
#[cfg(all(unix, not(target_os = "macos")))]
mod linux_gl {
    use super::P;
    use std::ffi::{c_int, c_ulong};
    use std::sync::OnceLock;

    pub struct Glx {
        _bib: libloading::Library,
        pub ctx: unsafe extern "C" fn() -> P,
        pub dpy: unsafe extern "C" fn() -> P,
        pub draw: unsafe extern "C" fn() -> c_ulong,
        pub read: unsafe extern "C" fn() -> c_ulong,
        pub make: unsafe extern "C" fn(P, c_ulong, c_ulong, P) -> c_int,
    }
    pub struct Egl {
        _bib: libloading::Library,
        pub ctx: unsafe extern "C" fn() -> P,
        pub dpy: unsafe extern "C" fn() -> P,
        pub surf: unsafe extern "C" fn(c_int) -> P,
        pub make: unsafe extern "C" fn(P, P, P, P) -> c_int,
    }
    unsafe impl Send for Glx {}
    unsafe impl Sync for Glx {}
    unsafe impl Send for Egl {}
    unsafe impl Sync for Egl {}

    static GLX: OnceLock<Glx> = OnceLock::new();
    static EGL: OnceLock<Egl> = OnceLock::new();

    unsafe fn hol<T: Copy>(b: &libloading::Library, n: &[u8]) -> Option<T> {
        b.get::<T>(n).ok().map(|s| *s)
    }

    /// Nur eine Bibliothek, die schon im Prozess ist (RTLD_NOLOAD).
    unsafe fn schon_da(name: &str) -> Option<libloading::Library> {
        const RTLD_NOLOAD: c_int = 4;
        libloading::os::unix::Library::open(Some(name), libloading::os::unix::RTLD_LAZY | RTLD_NOLOAD).ok().map(Into::into)
    }

    pub fn glx() -> Option<&'static Glx> {
        if let Some(g) = GLX.get() { return Some(g); }
        unsafe {
            let b = schon_da("libGL.so.1").or_else(|| schon_da("libGLX.so.0"))?;
            let g = Glx {
                ctx: hol(&b, b"glXGetCurrentContext\0")?,
                dpy: hol(&b, b"glXGetCurrentDisplay\0")?,
                draw: hol(&b, b"glXGetCurrentDrawable\0")?,
                read: hol(&b, b"glXGetCurrentReadDrawable\0")?,
                make: hol(&b, b"glXMakeContextCurrent\0")?,
                _bib: b,
            };
            let _ = GLX.set(g);
        }
        GLX.get()
    }

    pub fn egl() -> Option<&'static Egl> {
        if let Some(e) = EGL.get() { return Some(e); }
        unsafe {
            let b = schon_da("libEGL.so.1")?;
            let e = Egl {
                ctx: hol(&b, b"eglGetCurrentContext\0")?,
                dpy: hol(&b, b"eglGetCurrentDisplay\0")?,
                surf: hol(&b, b"eglGetCurrentSurface\0")?,
                make: hol(&b, b"eglMakeCurrent\0")?,
                _bib: b,
            };
            let _ = EGL.set(e);
        }
        EGL.get()
    }
}

impl GlStand {
    #[cfg(windows)]
    fn jetzt() -> GlStand {
        unsafe { GlStand { dc: wglGetCurrentDC(), rc: wglGetCurrentContext() } }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    fn jetzt() -> GlStand {
        unsafe {
            let glx = linux_gl::glx().map(|x| [(x.ctx)() as usize, (x.dpy)() as usize, (x.draw)() as usize, (x.read)() as usize]).unwrap_or([0; 4]);
            // EGL_DRAW 0x3059, EGL_READ 0x305A
            let egl = linux_gl::egl().map(|x| [(x.ctx)() as usize, (x.dpy)() as usize, (x.surf)(0x3059) as usize, (x.surf)(0x305A) as usize]).unwrap_or([0; 4]);
            GlStand { glx, egl }
        }
    }

    /// macOS: nicht gemessen, keine Wache.
    #[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
    fn jetzt() -> GlStand { GlStand {} }

    /// War vorher ein Kontext aktuell und ist es jetzt ein anderer: GDK
    /// loslassen lassen und den alten wieder aktuell machen.
    fn wiederherstellen(&self) {
        if std::env::var_os("DHRT_GTK4_GL_LASSEN").is_some_and(|v| !v.is_empty()) { return; }
        #[cfg(windows)]
        unsafe {
            if self.rc.is_null() || wglGetCurrentContext() == self.rc { return; }
            if let Some(g) = GTK.get() { (g.gdk_gl_context_clear_current)() }
            wglMakeCurrent(self.dc, self.rc);
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        unsafe {
            if self.glx[0] == 0 && self.egl[0] == 0 { return; }
            let jetzt = GlStand::jetzt();
            if jetzt.glx[0] == self.glx[0] && jetzt.egl[0] == self.egl[0] { return; }
            if let Some(g) = GTK.get() { (g.gdk_gl_context_clear_current)() }
            if self.glx[0] != 0 {
                if let Some(x) = linux_gl::glx() {
                    (x.make)(self.glx[1] as P, self.glx[2] as c_ulong, self.glx[3] as c_ulong, self.glx[0] as P);
                }
            }
            if self.egl[0] != 0 {
                if let Some(x) = linux_gl::egl() {
                    (x.make)(self.egl[1] as P, self.egl[2] as P, self.egl[3] as P, self.egl[0] as P);
                }
            }
        }
    }
}

/// Der Stand vor dem Befehl; beim Verlassen wird er wiederhergestellt.
struct GlWache(GlStand);

impl GlWache {
    fn neu() -> GlWache {
        let s = GlStand::jetzt();
        WACHEN.with(|w| w.borrow_mut().push(s));
        GlWache(s)
    }
}

impl Drop for GlWache {
    fn drop(&mut self) {
        WACHEN.with(|w| { w.borrow_mut().pop(); });
        self.0.wiederherstellen()
    }
}

thread_local! {
    /// Die Staende der laufenden Wachen, innerste zuletzt: eine gehaltene
    /// Funktion, die mitten in einem Befehl laeuft, bekommt den Kontext des
    /// Programms (sie darf mit raylib zeichnen).
    static WACHEN: RefCell<Vec<GlStand>> = const { RefCell::new(Vec::new()) };
}

// ------------------------------------------------------------ Widgets

/// Was das Modul mit einem Objekt anfangen kann -- bestimmt aus seinem
/// GType, damit Widgets aus einer Oberflaechendatei genauso gehen wie
/// selbst angelegte.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Art {
    Fenster, Drehfeld, Feld, Textbereich, Klappliste, Kaestchen, Knopf, Beschriftung,
    Regler, Fortschritt, Kiste, Raster, Reiter, Rollbar, Rahmen, Menueleiste, Menue,
    Menuepunkt, Bild, Trenner, Liste, Kopfleiste, Menueknopf, Kalender, Tabelle, Eingabeliste, Widget, Objekt,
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
            Art::Liste => "eine Liste", Art::Kopfleiste => "eine Kopfleiste", Art::Menueknopf => "ein Menueknopf",
            Art::Kalender => "ein Kalender", Art::Tabelle => "eine Tabelle", Art::Eingabeliste => "eine Klappliste mit Eingabe",
            Art::Widget => "ein Widget", Art::Objekt => "ein Objekt",
        }
    }
}

unsafe fn art_von(g: &Gtk, p: P) -> Art {
    let t = typen();
    let ty = typ_von(p);
    let a = |x: GType| (g.g_type_is_a)(ty, x) != 0;
    // Unterarten vor ihren Eltern: ein Drehfeld ist auch editierbar. Ein
    // Kaestchen (GtkCheckButton) ist in GTK 4 KEIN Knopf mehr.
    if a(t.window) { Art::Fenster }
    else if a(t.spin) { Art::Drehfeld }
    else if a(t.editable) { Art::Feld }
    else if a(t.textview) { Art::Textbereich }
    else if a(t.drop) { Art::Klappliste }
    else if a(t.check) { Art::Kaestchen }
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
    else if a(t.picture) || a(t.image) { Art::Bild }
    else if a(t.separator) { Art::Trenner }
    else if a((g.gtk_list_box_get_type)()) { Art::Liste }
    else if a((g.gtk_header_bar_get_type)()) { Art::Kopfleiste }
    else if a((g.gtk_menu_button_get_type)()) { Art::Menueknopf }
    else if a((g.gtk_calendar_get_type)()) { Art::Kalender }
    else if a((g.gtk_tree_view_get_type)()) { Art::Tabelle }
    else if a((g.gtk_combo_box_get_type)()) { Art::Eingabeliste }
    else if a(t.widget) { Art::Widget }
    else if a(t.menu) { Art::Menue }
    else if a(t.action) { Art::Menuepunkt }
    else { Art::Objekt }
}

/// Was hinter einem GTK4WIDGET-Handle steht: ein Widget, ein Menue (das
/// `GMenu`) oder ein Menuepunkt (seine `GSimpleAction`). Das Modul haelt
/// eine eigene Referenz, damit der Zeiger nach dem Schliessen des Fensters
/// gueltig bleibt -- ein geschlossenes Widget laesst sich noch fragen.
struct Widget { p: P, art: Art, nr: Cell<i64> }

impl Drop for Widget {
    fn drop(&mut self) {
        // Nur den eigenen Eintrag (der Speicher kann neu vergeben sein).
        let _ = NUMMERN.try_with(|n| {
            if let Ok(mut n) = n.try_borrow_mut() {
                if n.get(&(self.p as usize)) == Some(&self.nr.get()) { n.remove(&(self.p as usize)); }
            }
        });
        if let Some(g) = GTK.get() { unsafe { (g.g_object_unref)(self.p) } }
    }
}

/// Eine geladene Oberflaeche (`GTK4_BUILDER`).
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

/// Die Nummer des Handles fuer `p`; gibt es keins, ein neues (eine eigene
/// Referenz; ein Fenster zaehlt ab jetzt mit).
fn widget_nummer(r: &Ruf, g: &Gtk, p: P) -> Result<i64, Fehler> {
    if let Some(nr) = NUMMERN.with(|n| n.borrow().get(&(p as usize)).copied()) { return Ok(nr); }
    let art = unsafe {
        (g.g_object_ref_sink)(p);
        art_von(g, p)
    };
    if art == Art::Fenster { unsafe { fenster_zaehlen(g, p) } }
    let w = Box::new(Widget { p, art, nr: Cell::new(-1) });
    let zeiger: *const Widget = &*w;
    let nr = r.handle_anlegen(WIDGET, w)?;
    // Die Laufzeit haelt den Kasten jetzt; der Zeiger bleibt gueltig.
    unsafe { (*zeiger).nr.set(nr) };
    NUMMERN.with(|n| n.borrow_mut().insert(p as usize, nr));
    Ok(nr)
}

/// Wie `neues`, und die Referenz des Anlegens abgeben (GMenu, Aktionen:
/// Objekte ohne schwebende Referenz, die ein anderer schon haelt).
fn neues_eigen(r: &Ruf, g: &Gtk, p: P) -> Result<(), Fehler> {
    let erg = neues(r, g, p);
    if !p.is_null() { unsafe { (g.g_object_unref)(p) } }
    erg
}

/// Zeiger und Art des Objekts am Argument `i`.
fn widget(r: &Ruf, i: usize) -> Result<(P, Art), Fehler> {
    let w: &mut Widget = r.handle(i, WIDGET)?;
    Ok((w.p, w.art))
}

fn falsche_art(r: &Ruf, art: Art, was: &str) -> Fehler {
    r.fehler(&format!("{} {}", art.name(), was))
}

// ------------------------------------------------------------ Signale

/// Wohin ein Signal geht: ein Kennwort (an GTK4_MAIN oder als Ereignis)
/// oder eine gehaltene Funktion des Programms.
enum Ziel { Kennwort(String), Funktion(Funktion) }

impl Drop for Ziel {
    /// GTK gibt eine Verbindung frei: die Funktion loslassen.
    fn drop(&mut self) {
        if let Ziel::Funktion(f) = self { f.loslassen() }
    }
}

/// Was an einem verbundenen Signal haengt (Daten des Rueckrufs von GTK).
/// `signal` ist der Name, den das Programm sieht; `objekt` das Objekt des
/// Programms (beim Textbereich nicht sein Puffer; null beim Zeitgeber).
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
    /// Der Aufruf von `GTK4_MAIN`, solange er laeuft: Signale rufen dessen
    /// FUNCREF. Gueltig genau zwischen Setzen und Loeschen in `main`.
    static LAUFENDER: Cell<*const c_void> = const { Cell::new(std::ptr::null()) };
    /// Die Schleife von `GTK4_MAIN`.
    static SCHLEIFE: Cell<P> = const { Cell::new(std::ptr::null_mut()) };
    /// Der OpenGL-Stand des Programms, waehrend GTK4_MAIN laeuft: vor jedem
    /// Rueckruf wiederhergestellt (der Rueckruf darf mit raylib zeichnen).
    static PROGRAMM_GL: Cell<Option<GlStand>> = const { Cell::new(None) };
    /// Laeuft gerade ein Rueckruf? Dann wird ein Signal, das er ausloest,
    /// hinten angestellt statt verschachtelt.
    static IM_RUECKRUF: Cell<bool> = const { Cell::new(false) };
    static ANGESTELLT: RefCell<VecDeque<(String, String)>> = const { RefCell::new(VecDeque::new()) };
    static GESCHEITERT: Cell<bool> = const { Cell::new(false) };
    /// Gezaehlte Fenster (GTK4_WINDOW_COUNT); bei 0 endet GTK4_MAIN.
    static FENSTER: Cell<i64> = const { Cell::new(0) };
    /// Antworten der Dialoge nach Kennwort (GTK4_RESULT$).
    static ANTWORTEN: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    /// Offene Dialoge nach Kennwort: ihr GCancellable (GTK4_DIALOG_CANCEL).
    static OFFEN: RefCell<HashMap<String, usize>> = RefCell::new(HashMap::new());
    /// Die erste Meldung von "parsing-error" beim Laden von CSS.
    static CSS_FEHLER: RefCell<Option<String>> = const { RefCell::new(None) };
    /// Das Handle zu jedem Objekt, das eins hat (GObject -> Nummer).
    static NUMMERN: RefCell<HashMap<usize, i64>> = RefCell::new(HashMap::new());
    /// Wie viele Rueckrufe gerade ineinander laufen; GTK4_MAIN und
    /// GTK4_ITERATE merken sich ihre Tiefe (wie in ../gtk).
    static TIEFE: Cell<u32> = const { Cell::new(0) };
    static MAIN_TIEFE: Cell<u32> = const { Cell::new(0) };
    static FEHLER_TIEFE: Cell<Option<u32>> = const { Cell::new(None) };
}

/// Ein Rueckruf auf Tiefe `tiefe` ist gescheitert (der Fehler steht schon im
/// innersten Befehl). War das GTK4_MAIN selbst, endet die Schleife.
fn gescheitert(tiefe: u32) {
    FEHLER_TIEFE.with(|f| f.set(Some(tiefe)));
    if !LAUFENDER.with(|l| l.get()).is_null() && tiefe == MAIN_TIEFE.with(|m| m.get()) {
        GESCHEITERT.with(|g| g.set(true));
        beenden();
    }
}

/// Ein Signal ist da.
fn ausliefern(v: &Verbindung) -> GBool {
    match &v.ziel {
        Ziel::Kennwort(tag) => kennwort_ausliefern(tag, &v.signal),
        Ziel::Funktion(f) => funktion_ausliefern(*f, v.objekt),
    }
}

/// Eine gehaltene Funktion rufen, mit dem Objekt als Handle -- ueber den
/// innersten laufenden Befehl.
fn funktion_ausliefern(f: Funktion, objekt: P) -> GBool {
    // Die Funktion darf mit raylib zeichnen: dessen Kontext gehoert davor.
    if let Some(s) = WACHEN.with(|w| w.borrow().last().copied()) { s.wiederherstellen() }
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
    // Unmittelbar in GTK4_MAIN: was die Funktion an Kennwort-Signalen
    // ausgeloest hat, kommt jetzt.
    if !vorher {
        let laufend = LAUFENDER.with(|l| l.get());
        if !laufend.is_null() { angestelltes_abarbeiten(unsafe { &*(laufend as *const Ruf) }) }
    }
    antwort
}

/// Ein Signal mit Kennwort: in GTK4_MAIN dessen FUNCREF rufen, sonst ein
/// Ereignis. Das Ergebnis ist die Antwort an GTK (bei "close-request": TRUE
/// = nicht schliessen).
fn kennwort_ausliefern(tag: &str, signal: &str) -> GBool {
    let laufend = LAUFENDER.with(|l| l.get());
    if laufend.is_null() {
        if let Some(m) = MELDER.get() { m.melden(signal, tag); }
        return 0;
    }
    if IM_RUECKRUF.with(|i| i.get()) {
        ANGESTELLT.with(|a| a.borrow_mut().push_back((tag.to_string(), signal.to_string())));
        return 0;
    }
    let r: &Ruf = unsafe { &*(laufend as *const Ruf) };
    let antwort = rufen_jetzt(r, tag, signal);
    angestelltes_abarbeiten(r);
    antwort
}

/// Die hinten angestellten Kennwort-Signale an den Handler von GTK4_MAIN.
fn angestelltes_abarbeiten(r: &Ruf) {
    loop {
        if GESCHEITERT.with(|g| g.get()) { return; }
        match ANGESTELLT.with(|a| a.borrow_mut().pop_front()) {
            Some((t, s)) => { rufen_jetzt(r, &t, &s); }
            None => break,
        }
    }
}

fn beenden() {
    let s = SCHLEIFE.with(|s| s.get());
    if let (Some(g), false) = (GTK.get(), s.is_null()) { unsafe { (g.g_main_loop_quit)(s) } }
}

fn rufen_jetzt(r: &Ruf, tag: &str, signal: &str) -> GBool {
    if GESCHEITERT.with(|g| g.get()) { return 0; }
    // Der Rueckruf darf mit raylib zeichnen: dessen Kontext gehoert davor.
    if let Some(s) = PROGRAMM_GL.with(|p| p.get()) { s.wiederherstellen() }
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
            // Der Fehler steht schon im Aufruf von GTK4_MAIN; die Schleife endet.
            GESCHEITERT.with(|g| g.set(true));
            beenden();
            0
        }
    }
}

/// Der Rueckruf an GTK, mit G_CONNECT_SWAPPED verbunden: die Daten kommen
/// ZUERST -- so passt EINE Form auf Signale mit null, einem oder zwei
/// weiteren Argumenten ("clicked", "close-request", "notify::selected" ...).
unsafe extern "C" fn signal_kam(daten: P, _a: P, _b: P) -> GBool {
    let v = &*(daten as *const Verbindung);
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ausliefern(v))).unwrap_or(0)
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
    if n <= 0 { beenden(); }
}

/// Ein Fenster zaehlt mit (einmal). Dialoge zaehlen nicht -- ein
/// verborgener Dialog aus einer Oberflaechendatei hielte GTK4_MAIN offen.
unsafe fn fenster_zaehlen(g: &Gtk, p: P) {
    let schluessel = c"dh-fenster";
    if ist(g, p, typen().dialog) || !(g.g_object_get_data)(p, schluessel.as_ptr()).is_null() { return; }
    (g.g_object_set_data)(p, schluessel.as_ptr(), 1 as P);
    (g.g_signal_connect_data)(p, c"destroy".as_ptr(), fenster_weg as *const () as P,
                              std::ptr::null_mut(), std::ptr::null_mut(), 0);
    kontext::fenster_dran(g, p);
    FENSTER.with(|f| f.set(f.get() + 1));
}

/// Signal `signal` von `p` mit dem Ziel verbinden; das Programm sieht es
/// unter dem Namen `gemeldet`, eine Funktion bekommt `objekt`.
unsafe fn verbinden_roh(g: &Gtk, p: P, signal: &str, gemeldet: &str, ziel: Ziel, objekt: P) -> bool {
    let Ok(name) = CString::new(signal) else { return false };
    // Erst fragen: ein unbekanntes Signal meldete GLib sonst als CRITICAL.
    let (mut id, mut detail) = (0 as c_uint, 0u32);
    if (g.g_signal_parse_name)(name.as_ptr(), typ_von(p), &mut id, &mut detail, 1) == 0 { return false; }
    let v = Box::into_raw(Box::new(Verbindung { signal: gemeldet.to_string(), ziel, objekt }));
    let id = (g.g_signal_connect_data)(p, name.as_ptr(), signal_kam as *const () as P, v as P,
                                       verbindung_frei as *const () as P, 2 /* G_CONNECT_SWAPPED */);
    if id == 0 { drop(Box::from_raw(v)); }
    id != 0
}

/// Hat der Textbereich das Signal (oder die Eigenschaft bei "notify::")
/// nicht, wohl aber sein Puffer?
unsafe fn puffer_signal(g: &Gtk, p: P, signal: &str) -> bool {
    let Ok(name) = CString::new(signal) else { return false };
    let hat = |o: P| {
        if let Some(e) = signal.strip_prefix("notify::") {
            CString::new(e).is_ok_and(|c| !(g.g_object_class_find_property)(*(o as *const P), c.as_ptr()).is_null())
        } else {
            let (mut id, mut detail) = (0 as c_uint, 0u32);
            (g.g_signal_parse_name)(name.as_ptr(), typ_von(o), &mut id, &mut detail, 1) != 0
        }
    };
    !hat(p) && hat((g.gtk_text_view_get_buffer)(p))
}

/// Die Namen aus GTK 3, die es in GTK 4 so nicht mehr gibt: wohin sie
/// gehoeren (Objekt und Signal).
unsafe fn uebersetzen<'s>(g: &Gtk, p: P, art: Art, signal: &'s str) -> (P, &'s str) {
    match (art, signal) {
        // GtkDropDown hat kein "changed": die Auswahl ist eine Eigenschaft.
        (Art::Klappliste, "changed") => (p, "notify::selected"),
        // Das Kreuz heisst in GTK 4 "close-request" (TRUE = offen lassen).
        (Art::Fenster, "delete-event") => (p, "close-request"),
        // Ein Textbereich nimmt die Signale seines Puffers ("changed",
        // "notify::cursor-position", "modified-changed" ...).
        (Art::Textbereich, _) if puffer_signal(g, p, signal) => ((g.gtk_text_view_get_buffer)(p), signal),
        // Eine Tabelle aendert sich in ihrer Auswahl.
        (Art::Tabelle, "changed") => ((g.gtk_tree_view_get_selection)(p), "changed"),
        // Ziehen haengt an Controllern ("drag-end", "drag-motion", "drag-leave")
        _ if ziehen::signal_ziel(g, p, signal).is_some() => ziehen::signal_ziel(g, p, signal).unwrap_or((p, signal)),
        _ => (p, signal),
    }
}

fn verbinden(r: &Ruf, g: &Gtk, p: P, art: Art, signal: &str, wohin: Ziel) -> Result<(), Fehler> {
    unsafe {
        // Was GTK 4 nicht mehr als Signal hat: Zeichenfunktion und Controller
        if !matches!(art, Art::Menue | Art::Menuepunkt | Art::Objekt) {
            if let Some(a) = zeichnen::Art4::von(signal) {
                zeichnen::ereignis_verbinden(g, p, a, signal, wohin);
                return Ok(());
            }
        }
        if art == Art::Kalender && signal == "month-changed" {
            kalender::monat_verbinden(g, p, wohin);
            return Ok(());
        }
        if signal == "draw" {
            return if zeichnen::draw_verbinden(g, p, wohin) { Ok(()) } else {
                Err(r.fehler(&format!("{} hat kein Signal 'draw' -- in GTK 4 zeichnet nur eine GTK4_CANVAS", typname(g, typ_von(p)))))
            };
        }
        let (ziel, echt) = uebersetzen(g, p, art, signal);
        if verbinden_roh(g, ziel, echt, signal, wohin, p) { Ok(()) } else {
            Err(r.fehler(&format!("{} hat kein Signal '{}'", typname(g, typ_von(p)), signal)))
        }
    }
}

// ------------------------------------------------------------ Grundlage

fn init(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let pfad = if r.anzahl() > 0 { r.text(0)? } else { "" };
    if GTK.get().is_some() { r.gib_bool(true); return Ok(()); }
    let melder = r.melder("gtk4")?;
    let bibs = bibs_laden(pfad).map_err(|e| r.fehler(&e))?;
    let tafel = unsafe { Gtk::aus(&bibs) }.map_err(|e| r.fehler(&e))?;
    let bereit = unsafe { (tafel.gtk_init_check)() } != 0;
    let _ = BIBS.set(bibs);
    if !bereit {
        // Kein Bildschirm: die Bibliothek bleibt geladen, GTK aber unbenutzbar.
        r.gib_bool(false);
        return Ok(());
    }
    let g = &tafel;
    let t = unsafe {
        Typen {
            widget: (g.gtk_widget_get_type)(), window: (g.gtk_window_get_type)(), dialog: (g.gtk_dialog_get_type)(),
            spin: (g.gtk_spin_button_get_type)(), editable: (g.gtk_editable_get_type)(),
            textview: (g.gtk_text_view_get_type)(), drop: (g.gtk_drop_down_get_type)(),
            check: (g.gtk_check_button_get_type)(), button: (g.gtk_button_get_type)(), label: (g.gtk_label_get_type)(),
            range: (g.gtk_range_get_type)(), progress: (g.gtk_progress_bar_get_type)(), kiste: (g.gtk_box_get_type)(),
            grid: (g.gtk_grid_get_type)(), notebook: (g.gtk_notebook_get_type)(),
            scrolled: (g.gtk_scrolled_window_get_type)(), viewport: (g.gtk_viewport_get_type)(),
            frame: (g.gtk_frame_get_type)(), menubar: (g.gtk_popover_menu_bar_get_type)(),
            picture: (g.gtk_picture_get_type)(), image: (g.gtk_image_get_type)(),
            separator: (g.gtk_separator_get_type)(), stringlist: (g.gtk_string_list_get_type)(),
            stringobject: (g.gtk_string_object_get_type)(), menu: (g.g_menu_get_type)(),
            action: (g.g_simple_action_get_type)(),
        }
    };
    let _ = TYPEN.set(t);
    let _ = GTK.set(tafel);
    let _ = MELDER.set(melder);
    r.gib_bool(true);
    Ok(())
}

fn version(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    r.gib_text(&unsafe { fassung(g) });
    Ok(())
}

fn main(r: &mut Ruf) -> Result<(), Fehler> {
    let wache = GlWache::neu();
    let g = gtk(r)?;
    if !LAUFENDER.with(|l| l.get()).is_null() { return Err(r.fehler("GTK4_MAIN laeuft schon")); }
    if FENSTER.with(|f| f.get()) <= 0 { return Err(r.fehler("kein offenes Fenster -- GTK4_MAIN kaeme nie zurueck")); }
    GESCHEITERT.with(|x| x.set(false));
    let vorher_tiefe = MAIN_TIEFE.with(|m| m.replace(TIEFE.with(|t| t.get())));
    let schleife = unsafe { (g.g_main_loop_new)(std::ptr::null_mut(), 0) };
    SCHLEIFE.with(|s| s.set(schleife));
    PROGRAMM_GL.with(|p| p.set(Some(wache.0)));
    LAUFENDER.with(|l| l.set(r as *const Ruf as *const c_void));
    unsafe { (g.g_main_loop_run)(schleife) };
    LAUFENDER.with(|l| l.set(std::ptr::null()));
    MAIN_TIEFE.with(|m| m.set(vorher_tiefe));
    PROGRAMM_GL.with(|p| p.set(None));
    SCHLEIFE.with(|s| s.set(std::ptr::null_mut()));
    unsafe { (g.g_main_loop_unref)(schleife) };
    ANGESTELLT.with(|a| a.borrow_mut().clear());
    if GESCHEITERT.with(|x| x.replace(false)) { return Err(Fehler); }
    Ok(())
}

fn quit(r: &mut Ruf) -> Result<(), Fehler> { gtk(r)?; beenden(); Ok(()) }

fn iterate(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let mut n = 0i64;
    let tiefe = TIEFE.with(|t| t.get());
    let gescheitert = || FEHLER_TIEFE.with(|f| f.get()) == Some(tiefe);
    FEHLER_TIEFE.with(|f| f.set(None));
    // Hoechstens 1000 auf einmal -- ein Zeitgeber mit 0 ms hielte sonst
    // die Schleife des Programms an.
    unsafe {
        while n < 1000 && !gescheitert() && (g.g_main_context_pending)(std::ptr::null_mut()) != 0 {
            (g.g_main_context_iteration)(std::ptr::null_mut(), 0);
            n += 1;
        }
        // Wartet das Programm danach in FLIP, weckt es der Wecker, sobald
        // GTK wieder etwas zu tun hat (in GTK4_MAIN wartet GLib selbst).
        if LAUFENDER.with(|l| l.get()).is_null() { wecker::nachstellen(&wecker_glib(g), wecken); }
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

fn window_count(r: &mut Ruf) -> Result<(), Fehler> { r.gib_ganz(FENSTER.with(|f| f.get())); Ok(()) }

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
    let (p, art) = widget(r, 0)?;
    let ziel = ziel(r, 2)?;
    verbinden(r, g, p, art, signal, ziel)
}

fn show(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    unsafe {
        match art {
            Art::Fenster => (g.gtk_window_present)(p),
            Art::Menue | Art::Menuepunkt | Art::Objekt => return Err(falsche_art(r, art, "ist kein Widget")),
            _ => (g.gtk_widget_set_visible)(p, 1),
        }
    }
    Ok(())
}

/// Ein Kind aus seinem Behaelter nehmen -- GTK 4 hat kein
/// `gtk_widget_destroy`, jeder Behaelter entfernt auf seine Art.
unsafe fn aus_behaelter(g: &Gtk, p: P) {
    let t = typen();
    let nb = (g.gtk_widget_get_ancestor)(p, t.notebook);
    if !nb.is_null() {
        let seite = (g.gtk_notebook_page_num)(nb, p);
        if seite >= 0 { (g.gtk_notebook_remove_page)(nb, seite); return; }
    }
    let e = (g.gtk_widget_get_parent)(p);
    if e.is_null() { return; }
    if kontext::ist_popover(g, p) {
        if (g.g_object_get_data)(e, c"dh-kontextmenue".as_ptr()) == p { (g.g_object_set_data)(e, c"dh-kontextmenue".as_ptr(), std::ptr::null_mut()) }
        (g.gtk_widget_unparent)(p);
        return;
    }
    if ist(g, e, (g.gtk_list_box_row_get_type)()) {
        // Ein Kind einer Liste steckt in einer Zeile: die Zeile geht.
        let l = (g.gtk_widget_get_parent)(e);
        if !l.is_null() && einfach::ist_liste(g, l) { (g.gtk_list_box_remove)(l, e) }
        return;
    }
    // In einer Kopfleiste steckt ein Kind in einer ihrer Kisten (Kopfleiste
    // > Griff > Mittelkiste > Kiste); herausnehmen muss die Kopfleiste selbst.
    let hoch = |w: P| if w.is_null() { w } else { (g.gtk_widget_get_parent)(w) };
    let k = hoch(hoch(hoch(e)));
    if !k.is_null() && einfach::ist_kopfleiste(g, k) { (g.gtk_header_bar_remove)(k, p); return; }
    if ist(g, e, t.kiste) { (g.gtk_box_remove)(e, p) }
    else if einfach::ist_teiler(g, e) {
        if (g.gtk_paned_get_start_child)(e) == p { (g.gtk_paned_set_start_child)(e, std::ptr::null_mut()) }
        else { (g.gtk_paned_set_end_child)(e, std::ptr::null_mut()) }
    }
    else if einfach::ist_aufdecker(g, e) { (g.gtk_revealer_set_child)(e, std::ptr::null_mut()) }
    else if kleine::ist_expander(g, e) { (g.gtk_expander_set_child)(e, std::ptr::null_mut()) }
    else if kleine::ist_stapel(g, e) { (g.gtk_stack_remove)(e, p) }
    else if ist(g, e, t.button) { (g.gtk_button_set_child)(e, std::ptr::null_mut()) }
    else if ist(g, e, t.grid) { (g.gtk_grid_remove)(e, p) }
    else if ist(g, e, t.window) { (g.gtk_window_set_child)(e, std::ptr::null_mut()) }
    else if ist(g, e, t.frame) { (g.gtk_frame_set_child)(e, std::ptr::null_mut()) }
    else if ist(g, e, t.scrolled) { (g.gtk_scrolled_window_set_child)(e, std::ptr::null_mut()) }
    else if ist(g, e, t.viewport) {
        // Ein Kind ohne eigenes Rollen steckt in einem GtkViewport.
        let rb = (g.gtk_widget_get_parent)(e);
        if !rb.is_null() && ist(g, rb, t.scrolled) { (g.gtk_scrolled_window_set_child)(rb, std::ptr::null_mut()) }
    }
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    unsafe {
        match art {
            Art::Fenster => (g.gtk_window_destroy)(p),
            Art::Menuepunkt => punkt_entfernen(g, p),
            Art::Menue | Art::Objekt => {}
            _ => aus_behaelter(g, p),
        }
    }
    // Das Objekt hat kein Handle mehr.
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

fn widget_noetig(r: &Ruf, art: Art) -> Result<(), Fehler> {
    if matches!(art, Art::Menue | Art::Menuepunkt | Art::Objekt) { Err(falsche_art(r, art, "ist kein Widget")) } else { Ok(()) }
}

fn get_width(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    widget_noetig(r, art)?;
    r.gib_ganz(unsafe { (g.gtk_widget_get_width)(p) } as i64);
    Ok(())
}

fn get_height(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    widget_noetig(r, art)?;
    r.gib_ganz(unsafe { (g.gtk_widget_get_height)(p) } as i64);
    Ok(())
}

/// Der Renderer eines gezeigten Fensters (GskGLRenderer, GskVulkanRenderer,
/// GskCairoRenderer ...), umschaltbar ueber GSK_RENDERER.
fn renderer(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    if art != Art::Fenster { return Err(falsche_art(r, art, "ist kein Fenster")); }
    let re = unsafe { (g.gtk_native_get_renderer)(p) };
    r.gib_text(&if re.is_null() { String::new() } else { unsafe { typname(g, typ_von(re)) } });
    Ok(())
}

// ------------------------------------------------------------ Fenster, Behaelter

fn window(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let titel = c_text(r, r.text(0)?)?;
    let (b, h) = (r.ganz_oder(1, 400)? as c_int, r.ganz_oder(2, 300)? as c_int);
    let p = unsafe { (g.gtk_window_new)() };
    if p.is_null() { return Err(r.fehler("GTK hat das Fenster nicht angelegt")); }
    unsafe { (g.gtk_window_set_title)(p, titel.as_ptr()); (g.gtk_window_set_default_size)(p, b, h); }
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
    if art != Art::Reiter { return Err(falsche_art(r, art, "ist kein Reiterwerk (GTK4_NOTEBOOK)")); }
    let kind = kind_pruefen(r, g, 1)?;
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
    let p = unsafe { (g.gtk_scrolled_window_new)() };
    neues(r, g, p)
}

fn frame(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, if r.anzahl() > 0 { r.text(0)? } else { "" })?;
    let p = unsafe { (g.gtk_frame_new)(if t.as_bytes().is_empty() { std::ptr::null() } else { t.as_ptr() }) };
    neues(r, g, p)
}

/// Das Kind am Argument `i`: ein Widget, das noch in keinem Behaelter steckt
/// (sonst meldete GTK es als CRITICAL und taete nichts).
fn kind_pruefen(r: &Ruf, g: &Gtk, i: usize) -> Result<P, Fehler> {
    let (kp, kart) = widget(r, i)?;
    if matches!(kart, Art::Fenster | Art::Menue | Art::Menuepunkt | Art::Objekt) {
        return Err(falsche_art(r, kart, "laesst sich nicht hineinsetzen"));
    }
    if !unsafe { (g.gtk_widget_get_parent)(kp) }.is_null() {
        return Err(falsche_art(r, kart, "steckt schon in einem Behaelter -- erst GTK4_FREE oder ein neues Widget"));
    }
    Ok(kp)
}

fn add(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let dehnen = if r.anzahl() > 2 { r.schalter(2)? } else { false };
    let (ep, eart) = widget(r, 0)?;
    let aufklapper = kleine::ist_expander(g, ep);
    match eart {
        _ if kleine::ist_stapel(g, ep) => return Err(r.fehler("in einen Stapel mit GTK4_STACK_ADD (Name)")),
        _ if unsafe { kontext::ist_kontextmenue(g, ep) } => return Err(r.fehler("in ein Menue mit GTK4_MENU oder GTK4_MENU_ITEM")),
        _ if unsafe { kontext::ist_popover(g, ep) } => {
            let kp = kind_pruefen(r, g, 1)?;
            return kontext::hinein(r, g, ep, kp);
        }
        _ if aufklapper => {}
        Art::Liste => {
            let kp = kind_pruefen(r, g, 1)?;
            unsafe { (g.gtk_list_box_append)(ep, kp) };
            return Ok(());
        }
        _ if unsafe { einfach::ist_teiler(g, ep) } => {
            let kp = kind_pruefen(r, g, 1)?;
            return einfach::teiler_hinein(r, g, ep, kp);
        }
        _ if unsafe { einfach::ist_aufdecker(g, ep) } => {
            let kp = kind_pruefen(r, g, 1)?;
            unsafe {
                if !(g.gtk_revealer_get_child)(ep).is_null() {
                    return Err(r.fehler(&format!("{} hat schon ein Kind -- erst eine Kiste oder ein Raster hinein", eart.name())));
                }
                (g.gtk_revealer_set_child)(ep, kp);
            }
            return Ok(());
        }
        Art::Kopfleiste => return Err(r.fehler("in eine Kopfleiste mit GTK4_HEADERBAR_ADD")),
        Art::Raster => return Err(r.fehler("in ein Raster mit GTK4_ATTACH (Spalte, Zeile)")),
        Art::Reiter => return Err(r.fehler("in ein Reiterwerk mit GTK4_NOTEBOOK_ADD (Beschriftung)")),
        Art::Menue | Art::Menueleiste | Art::Menuepunkt => return Err(r.fehler("in ein Menue mit GTK4_MENU oder GTK4_MENU_ITEM")),
        Art::Fenster if unsafe { ist(g, ep, typen().dialog) } => {
            let kp = kind_pruefen(r, g, 1)?;
            unsafe { dialog::hinein(g, ep, kp, dehnen) };
            return Ok(());
        }
        // GTK4_BUTTON("") hat eine leere Beschriftung: an ihre Stelle tritt
        // das Kind (wie im Modul gtk).
        Art::Knopf if unsafe { ist(g, ep, typen().button) } => {
            let kp = kind_pruefen(r, g, 1)?;
            unsafe {
                let da = (g.gtk_button_get_child)(ep);
                let leer = da.is_null() || (ist(g, da, typen().label) && aus_c((g.gtk_label_get_text)(da)).is_empty());
                if !leer {
                    return Err(r.fehler(&format!("{} hat schon ein Kind -- erst eine Kiste oder ein Raster hinein", eart.name())));
                }
                (g.gtk_button_set_child)(ep, kp);
            }
            return Ok(());
        }
        Art::Kiste | Art::Fenster | Art::Rahmen | Art::Rollbar => {}
        andere => return Err(falsche_art(r, andere, "nimmt keine Kinder auf")),
    }
    let kp = kind_pruefen(r, g, 1)?;
    unsafe {
        // Behaelter mit genau einem Kind
        let schon = match eart {
            _ if aufklapper => (g.gtk_expander_get_child)(ep),
            Art::Fenster => (g.gtk_window_get_child)(ep),
            Art::Rahmen => (g.gtk_frame_get_child)(ep),
            Art::Rollbar => (g.gtk_scrolled_window_get_child)(ep),
            _ => std::ptr::null_mut(),
        };
        if !schon.is_null() {
            return Err(r.fehler(&format!("{} hat schon ein Kind -- erst eine Kiste oder ein Raster hinein", eart.name())));
        }
        match eart {
            _ if aufklapper => (g.gtk_expander_set_child)(ep, kp),
            Art::Kiste => {
                (g.gtk_box_append)(ep, kp);
                // Dehnen in Richtung der Kiste (wie pack_start in GTK 3);
                // quer fuellt ein Kind sie ohnehin.
                if dehnen {
                    if (g.gtk_orientable_get_orientation)(ep) == 0 { (g.gtk_widget_set_hexpand)(kp, 1) } else { (g.gtk_widget_set_vexpand)(kp, 1) }
                }
            }
            Art::Fenster => {
                // Der Rand, den GTK 3 am Fenster hatte (border-width 10).
                for f in [g.gtk_widget_set_margin_start, g.gtk_widget_set_margin_end, g.gtk_widget_set_margin_top, g.gtk_widget_set_margin_bottom] { f(kp, 10) }
                (g.gtk_window_set_child)(ep, kp)
            }
            Art::Rahmen => (g.gtk_frame_set_child)(ep, kp),
            _ => (g.gtk_scrolled_window_set_child)(ep, kp),
        }
    }
    Ok(())
}

fn attach(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (sp, ze) = (r.ganz(2)? as c_int, r.ganz(3)? as c_int);
    let (b, h) = (r.ganz_oder(4, 1)? as c_int, r.ganz_oder(5, 1)? as c_int);
    let (rp, art) = widget(r, 0)?;
    if art != Art::Raster { return Err(falsche_art(r, art, "ist kein Raster (GTK4_GRID)")); }
    let kp = kind_pruefen(r, g, 1)?;
    unsafe { (g.gtk_grid_attach)(rp, kp, sp, ze, b.max(1), h.max(1)) };
    Ok(())
}

// ------------------------------------------------------------ Widgets

fn knopf(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(0)?)?;
    let sinnbild = if r.anzahl() > 1 { r.text(1)? } else { "" };
    let p = unsafe { (g.gtk_button_new_with_mnemonic)(t.as_ptr()) };
    if !p.is_null() { einfach::sinnbild_dran(r, g, p, sinnbild, &t)?; }
    neues(r, g, p)
}

fn button_click(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    unsafe {
        match art {
            // gtk_widget_activate drueckte den Knopf sichtbar und meldete
            // "clicked" erst nach einer Viertelsekunde -- darum das Signal.
            Art::Knopf => (g.g_signal_emit_by_name)(p, c"clicked".as_ptr()),
            // Ein Kaestchen schaltet um (meldet "toggled").
            Art::Kaestchen => (g.gtk_check_button_set_active)(p, ((g.gtk_check_button_get_active)(p) == 0) as GBool),
            // Ein Menuepunkt loest seine Aktion aus.
            Art::Menuepunkt => (g.g_action_activate)(p, std::ptr::null_mut()),
            andere => return Err(falsche_art(r, andere, "ist kein Knopf")),
        }
    }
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
    if !p.is_null() { unsafe { (g.gtk_editable_set_text)(p, t.as_ptr()) } }
    neues(r, g, p)
}

fn checkbox(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(0)?)?;
    let an = if r.anzahl() > 1 { r.schalter(1)? } else { false };
    let p = unsafe { (g.gtk_check_button_new_with_mnemonic)(t.as_ptr()) };
    if !p.is_null() { unsafe { (g.gtk_check_button_set_active)(p, an as GBool) } }
    neues(r, g, p)
}

fn texte_lesen(r: &Ruf, i: usize) -> Result<Vec<CString>, Fehler> {
    let mut texte = Vec::new();
    for (k, e) in r.feld(i)?.iter().enumerate() {
        match e {
            Wert::Text(t) => texte.push(c_text(r, t)?),
            _ => return Err(r.fehler(&format!("items: Eintrag {} ist kein Text", k))),
        }
    }
    Ok(texte)
}

fn dropdown(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let texte = texte_lesen(r, 0)?;
    let mut zeiger: Vec<*const c_char> = texte.iter().map(|t| t.as_ptr()).collect();
    zeiger.push(std::ptr::null());
    let p = unsafe { (g.gtk_drop_down_new_from_strings)(zeiger.as_ptr()) };
    neues(r, g, p)
}

/// Die Liste einer Klappliste, wenn sie eine `GtkStringList` ist (bei
/// selbst angelegten immer; in einer Oberflaechendatei vielleicht nicht).
fn textliste(r: &Ruf, g: &Gtk, i: usize) -> Result<P, Fehler> {
    let (p, art) = widget(r, i)?;
    if art != Art::Klappliste { return Err(falsche_art(r, art, "ist keine Klappliste (GTK4_DROPDOWN)")); }
    let m = unsafe { (g.gtk_drop_down_get_model)(p) };
    if m.is_null() || !unsafe { ist(g, m, typen().stringlist) } {
        return Err(r.fehler("die Klappliste hat keine Textliste (GtkStringList)"));
    }
    Ok(m)
}

fn dropdown_add(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(1)?)?;
    let (p, _) = widget(r, 0)?;
    if unsafe { vorschlag::ist_textliste(g, p) } {
        unsafe { (g.gtk_combo_box_text_append_text)(p, t.as_ptr()) };
        return Ok(());
    }
    let m = textliste(r, g, 0)?;
    unsafe { (g.gtk_string_list_append)(m, t.as_ptr()) };
    Ok(())
}

fn dropdown_clear(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, _) = widget(r, 0)?;
    if unsafe { vorschlag::ist_textliste(g, p) } {
        unsafe { (g.gtk_combo_box_text_remove_all)(p) };
        return Ok(());
    }
    let m = textliste(r, g, 0)?;
    unsafe {
        let n = (g.g_list_model_get_n_items)(m);
        (g.gtk_string_list_splice)(m, 0, n, std::ptr::null());
    }
    Ok(())
}

fn textarea(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let p = unsafe { (g.gtk_text_view_new)() };
    neues(r, g, p)
}

fn bereich(r: &Ruf, von: f64, bis: f64, schritt: f64) -> Result<(), Fehler> {
    if bis <= von || schritt <= 0.0 { return Err(r.fehler(&format!("braucht min < max und step > 0, nicht {} .. {} in {}", von, bis, schritt))); }
    Ok(())
}

fn slider(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (von, bis) = (r.zahl(0)?, r.zahl(1)?);
    let schritt = if r.anzahl() > 2 { r.zahl(2)? } else { 1.0 };
    let senkrecht = if r.anzahl() > 3 { r.schalter(3)? } else { false };
    bereich(r, von, bis, schritt)?;
    let p = unsafe { (g.gtk_scale_new_with_range)(senkrecht as c_int, von, bis, schritt) };
    neues(r, g, p)
}

fn spinbutton(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (von, bis) = (r.zahl(0)?, r.zahl(1)?);
    let schritt = if r.anzahl() > 2 { r.zahl(2)? } else { 1.0 };
    bereich(r, von, bis, schritt)?;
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

// ------------------------------------------------------------ Menues als Modell

/// Die Menueleiste eines Fensters: ein `GMenu` als Modell, eine
/// `GtkPopoverMenuBar` darueber (das Handle), eine Aktionsgruppe "dh" und
/// ein Kuerzel-Controller am Fenster. Modell, Gruppe und Controller haengen
/// als Daten an der Leiste und an jedem Menue darunter.
fn menubar(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (fenster, art) = widget(r, 0)?;
    if art != Art::Fenster { return Err(falsche_art(r, art, "ist kein Fenster -- GTK4_MENUBAR braucht das Fenster der Leiste")); }
    unsafe {
        let modell = (g.g_menu_new)();
        let leiste = (g.gtk_popover_menu_bar_new_from_model)(modell);
        let mut gruppe = (g.g_object_get_data)(fenster, c"dh-gruppe".as_ptr());
        let mut kuerzel = (g.g_object_get_data)(fenster, c"dh-kuerzel".as_ptr());
        if gruppe.is_null() {
            // Eine Gruppe je Fenster, auch bei zwei Leisten.
            gruppe = (g.g_simple_action_group_new)();
            (g.gtk_widget_insert_action_group)(fenster, c"dh".as_ptr(), gruppe);
            (g.g_object_unref)(gruppe);
            kuerzel = (g.gtk_shortcut_controller_new)();
            (g.gtk_shortcut_controller_set_scope)(kuerzel, 2 /* GTK_SHORTCUT_SCOPE_GLOBAL */);
            (g.gtk_widget_add_controller)(fenster, kuerzel);
            (g.g_object_set_data)(fenster, c"dh-gruppe".as_ptr(), gruppe);
            (g.g_object_set_data)(fenster, c"dh-kuerzel".as_ptr(), kuerzel);
        }
        (g.g_object_set_data)(leiste, c"dh-abschnitt".as_ptr(), modell);
        (g.g_object_set_data)(leiste, c"dh-gruppe".as_ptr(), gruppe);
        (g.g_object_set_data)(leiste, c"dh-kuerzel".as_ptr(), kuerzel);
        (g.g_object_set_data)(modell, c"dh-leiste".as_ptr(), 1 as P);
        (g.g_object_unref)(modell);
        neues(r, g, leiste)
    }
}

/// Wohin ein Menue oder Punkt kommt: das Modell (der laufende Abschnitt),
/// die Gruppe und die Kuerzel des Fensters.
unsafe fn menue_ziel(r: &Ruf, g: &Gtk) -> Result<(P, P, P), Fehler> {
    let (p, art) = widget(r, 0)?;
    if !matches!(art, Art::Menue | Art::Menueleiste) && !kontext::ist_kontextmenue(g, p) {
        return Err(falsche_art(r, art, "ist kein Menue (GTK4_MENUBAR oder GTK4_MENU)"));
    }
    let hole = |k: &CStr| (g.g_object_get_data)(p, k.as_ptr());
    let (ab, gr, ku) = (hole(c"dh-abschnitt"), hole(c"dh-gruppe"), hole(c"dh-kuerzel"));
    if ab.is_null() || gr.is_null() { return Err(r.fehler("das Menue gehoert zu keiner Leiste (GTK4_MENUBAR)")); }
    Ok((ab, gr, ku))
}

/// Ein neues `GMenu` mit erstem Abschnitt, das Gruppe und Kuerzel erbt.
unsafe fn menue_neu(g: &Gtk, gruppe: P, kuerzel: P) -> P {
    let m = (g.g_menu_new)();
    let ab = (g.g_menu_new)();
    (g.g_menu_append_section)(m, std::ptr::null(), ab);
    (g.g_object_unref)(ab);
    (g.g_object_set_data)(m, c"dh-abschnitt".as_ptr(), ab);
    (g.g_object_set_data)(m, c"dh-gruppe".as_ptr(), gruppe);
    (g.g_object_set_data)(m, c"dh-kuerzel".as_ptr(), kuerzel);
    m
}

fn menu(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(1)?)?;
    // Ein Menueknopf bekommt das Menue als Aufklapper; die Beschriftung
    // braucht er nicht.
    let (ep, art) = widget(r, 0)?;
    if art == Art::Menueknopf {
        let m = unsafe { einfach::knopfmenue(g, ep) };
        return neues(r, g, m);
    }
    unsafe {
        let (ziel, gruppe, kuerzel) = menue_ziel(r, g)?;
        let unter = menue_neu(g, gruppe, kuerzel);
        (g.g_menu_append_submenu)(ziel, t.as_ptr(), unter);
        neues_eigen(r, g, unter)
    }
}

static ZAEHLER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Ein Menuepunkt: eine Aktion "aN" in der Gruppe "dh" des Fensters, deren
/// "activate" das Kennwort meldet; das Kuerzel ruft dieselbe Aktion. "-"
/// beginnt einen neuen Abschnitt (GTK 4 zeichnet dazwischen eine Linie) und
/// liefert ihn als Menue.
fn menu_item(r: &mut Ruf) -> Result<(), Fehler> { menue_punkt(r, false) }
fn menu_check(r: &mut Ruf) -> Result<(), Fehler> { menue_punkt(r, true) }

/// Ein Punkt mit Haekchen: seine Aktion hat einen Stand (BOOLEAN); GIO
/// schaltet ihn beim Ausloesen selbst um, weil niemand an "activate"
/// haengt -- das Kennwort kommt als "activate", wenn der Stand wechselt
/// (wie in GTK 3, auch bei GTK4_SET_CHECKED).
unsafe fn punkt_haken(g: &Gtk, aktion: P) -> Option<bool> {
    if !ist(g, aktion, typen().action) { return None; }
    let v = (g.g_action_get_state)(aktion);
    if v.is_null() { return None; }
    if (g.g_object_get_data)(aktion, c"dh-haken".as_ptr()).is_null() { (g.g_variant_unref)(v); return None; }
    let an = (g.g_variant_get_boolean)(v) != 0;
    (g.g_variant_unref)(v);
    Some(an)
}

unsafe fn punkt_haken_setzen(g: &Gtk, aktion: P, an: bool) {
    (g.g_action_change_state)(aktion, (g.g_variant_new_boolean)(an as GBool));
}

fn menue_punkt(r: &mut Ruf, haken: bool) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let text = r.text(1)?;
    let tag = if r.anzahl() > 2 { r.text(2)? } else { "" };
    let kuerzel_text = if r.anzahl() > 3 { r.text(3)? } else { "" };
    let an = if haken && r.anzahl() > 4 { r.schalter(4)? } else { false };
    let platz = if !haken && r.anzahl() > 4 { r.ganz(4)? } else { -1 };
    if !(-1..=10_000).contains(&platz) { return Err(r.fehler(&format!("position muss zwischen -1 (ans Ende) und 10000 liegen, nicht {}", platz))); }
    if haken && text == "-" { return Err(r.fehler("ein Trenner hat kein Haekchen -- GTK4_MENU_ITEM(menu, \"-\")")); }
    unsafe {
        let (ziel, gruppe, kuerzel) = menue_ziel(r, g)?;
        let (p, art) = widget(r, 0)?;
        if text == "-" {
            if art == Art::Menueleiste { return Err(r.fehler("eine Menueleiste hat keine Trenner -- \"-\" gehoert in ein Menue")); }
            // Das Menue bekommt einen neuen Abschnitt, in den alles Weitere
            // kommt; das Handle zeigt auf den Abschnitt. War `p` selbst ein
            // Abschnitt, gehoert der neue in dessen Menue.
            let ab = (g.g_menu_new)();
            let m = (g.g_object_get_data)(p, c"dh-menue".as_ptr());
            let menue = if m.is_null() { p } else { m };
            (g.g_menu_append_section)(menue, std::ptr::null(), ab);
            (g.g_object_set_data)(menue, c"dh-abschnitt".as_ptr(), ab);
            (g.g_object_set_data)(ab, c"dh-menue".as_ptr(), menue);
            (g.g_object_set_data)(ab, c"dh-abschnitt".as_ptr(), ab);
            (g.g_object_set_data)(ab, c"dh-gruppe".as_ptr(), gruppe);
            (g.g_object_set_data)(ab, c"dh-kuerzel".as_ptr(), kuerzel);
            return neues_eigen(r, g, ab);
        }
        let ausloeser = if kuerzel_text.is_empty() { std::ptr::null_mut() } else {
            let k = c_text(r, kuerzel_text)?;
            let a = (g.gtk_shortcut_trigger_parse_string)(k.as_ptr());
            if a.is_null() {
                return Err(r.fehler(&format!("das Kuerzel '{}' versteht GTK nicht (etwa \"<Control>s\" oder \"F5\")", kuerzel_text)));
            }
            a
        };
        let name = format!("a{}", ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let voll = format!("dh.{}", name);
        let (cname, cvoll, ctext) = (c_text(r, &name)?, c_text(r, &voll)?, c_text(r, text)?);
        let aktion = if haken {
            let a = (g.g_simple_action_new_stateful)(cname.as_ptr(), std::ptr::null_mut(), (g.g_variant_new_boolean)(an as GBool));
            (g.g_object_set_data)(a, c"dh-haken".as_ptr(), 1 as P);
            if !tag.is_empty() { verbinden_roh(g, a, "notify::state", "activate", Ziel::Kennwort(tag.to_string()), a); }
            a
        } else {
            let a = (g.g_simple_action_new)(cname.as_ptr(), std::ptr::null_mut());
            if !tag.is_empty() { verbinden_roh(g, a, "activate", "activate", Ziel::Kennwort(tag.to_string()), a); }
            a
        };
        (g.g_action_map_add_action)(gruppe, aktion);
        let n = (g.g_menu_model_get_n_items)(ziel);
        if platz >= 0 && (platz as c_int) < n { (g.g_menu_insert)(ziel, platz as c_int, ctext.as_ptr(), cvoll.as_ptr()) }
        else { (g.g_menu_append)(ziel, ctext.as_ptr(), cvoll.as_ptr()) }
        (g.g_object_set_data)(aktion, c"dh-abschnitt".as_ptr(), ziel);
        (g.g_object_set_data)(aktion, c"dh-gruppe".as_ptr(), gruppe);
        if !ausloeser.is_null() && !kuerzel.is_null() {
            let tat = (g.gtk_named_action_new)(cvoll.as_ptr());
            (g.gtk_shortcut_controller_add_shortcut)(kuerzel, (g.gtk_shortcut_new)(ausloeser, tat));
        }
        neues_eigen(r, g, aktion)
    }
}

/// Die Stelle des Punkts zur Aktion `aktion` in seinem Abschnitt.
unsafe fn punkt_stelle(g: &Gtk, aktion: P) -> Option<(P, c_int)> {
    let ab = (g.g_object_get_data)(aktion, c"dh-abschnitt".as_ptr());
    if ab.is_null() { return None; }
    let (voll, ziel) = kontext::im_menue(g, aktion);
    let attribut = |i: c_int, name: &CStr| {
        let mut wert: *mut c_char = std::ptr::null_mut();
        if (g.g_menu_model_get_item_attribute)(ab, i, name.as_ptr(), c"s".as_ptr(), &mut wert as *mut *mut c_char) != 0 {
            Some(aus_c_frei(g, wert))
        } else { None }
    };
    (0..(g.g_menu_model_get_n_items)(ab)).find(|&i| {
        attribut(i, c"action").as_ref() == Some(&voll) && (ziel.is_none() || attribut(i, c"target") == ziel)
    }).map(|i| (ab, i))
}

unsafe fn punkt_text(g: &Gtk, aktion: P) -> String {
    let Some((ab, i)) = punkt_stelle(g, aktion) else { return String::new() };
    let mut wert: *mut c_char = std::ptr::null_mut();
    if (g.g_menu_model_get_item_attribute)(ab, i, c"label".as_ptr(), c"s".as_ptr(), &mut wert as *mut *mut c_char) != 0 {
        aus_c_frei(g, wert)
    } else { String::new() }
}

/// Ein `GMenu` aendert keinen Eintrag: herausnehmen und neu einsetzen.
unsafe fn punkt_umbenennen(g: &Gtk, aktion: P, text: &CStr) {
    if let Some((ab, i)) = punkt_stelle(g, aktion) {
        let voll = match kontext::im_menue(g, aktion) {
            (a, Some(z)) => format!("{}::{}", a, z),
            (a, None) => a,
        };
        let voll = CString::new(voll).unwrap_or_default();
        (g.g_menu_remove)(ab, i);
        (g.g_menu_insert)(ab, i, text.as_ptr(), voll.as_ptr());
    }
}

unsafe fn punkt_entfernen(g: &Gtk, aktion: P) {
    if let Some((ab, i)) = punkt_stelle(g, aktion) { (g.g_menu_remove)(ab, i) }
    let gruppe = (g.g_object_get_data)(aktion, c"dh-gruppe".as_ptr());
    if !gruppe.is_null() { (g.g_action_map_remove_action)(gruppe, (g.g_action_get_name)(aktion)) }
    (g.g_object_set_data)(aktion, c"dh-abschnitt".as_ptr(), std::ptr::null_mut());
}

// ------------------------------------------------------------ Text und Werte

/// Ein GtkTextIter ist eine Struktur auf dem Stapel des Rufers (80 Bytes
/// unter 64 Bit); mit Reserve.
#[repr(C, align(8))]
struct TextIter([u8; 256]);

/// Text in ein Feld setzen wie GTK 3 (und das Modul gtk): ein "changed",
/// keins bei gleichem Text. `gtk_editable_set_text` loescht und fuegt ein,
/// GTK 4 meldete zweimal (dazwischen mit leerem Feld), auch bei gleichem Text.
unsafe fn editable_setzen(g: &Gtk, f: P, t: &CStr) {
    if CStr::from_ptr((g.gtk_editable_get_text)(f)) == t { return; }
    let signal = (g.g_signal_lookup)(c"changed".as_ptr(), typ_von(f));
    let n = std::ptr::null_mut();
    (g.g_signal_handlers_block_matched)(f, 1 /* SIGNAL */, signal, 0, n, n, n);
    (g.gtk_editable_set_text)(f, t.as_ptr());
    (g.g_signal_handlers_unblock_matched)(f, 1, signal, 0, n, n, n);
    (g.g_signal_emit_by_name)(f, c"changed".as_ptr());
}

fn set_text(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let t = c_text(r, r.text(1)?)?;
    let (p, art) = widget(r, 0)?;
    unsafe {
        // Farb- und Schriftknopf (in GTK 4 kein GtkButton); ein Wahldialog ist ein Fenster mit Titel.
        if art != Art::Fenster && wahl::setzen(r, g, p, t.to_str().unwrap_or(""))? { return Ok(()); }
        match art {
            Art::Feld | Art::Drehfeld => editable_setzen(g, p, &t),
            Art::Beschriftung => (g.gtk_label_set_text)(p, t.as_ptr()),
            Art::Knopf if !einfach::schild(g, p).is_null() => (g.gtk_label_set_text_with_mnemonic)(einfach::schild(g, p), t.as_ptr()),
            Art::Knopf => (g.gtk_button_set_label)(p, t.as_ptr()),
            Art::Kaestchen => (g.gtk_check_button_set_label)(p, t.as_ptr()),
            Art::Fenster => (g.gtk_window_set_title)(p, t.as_ptr()),
            Art::Kopfleiste => einfach::kopf_setzen(g, p, &t, false),
            Art::Kalender => kalender::setzen(r, g, p, t.to_str().unwrap_or(""))?,
            Art::Rahmen => (g.gtk_frame_set_label)(p, t.as_ptr()),
            Art::Menuepunkt => punkt_umbenennen(g, p, &t),
            Art::Textbereich => (g.gtk_text_buffer_set_text)((g.gtk_text_view_get_buffer)(p), t.as_ptr(), -1),
            Art::Fortschritt => {
                (g.gtk_progress_bar_set_text)(p, t.as_ptr());
                (g.gtk_progress_bar_set_show_text)(p, 1);
            }
            Art::Klappliste => return Err(r.fehler("eine Klappliste waehlt man mit GTK4_SET_SELECTED (Stelle) -- schreiben laesst sich in GTK4_DROPDOWN_ENTRY")),
            Art::Eingabeliste => match vorschlag::feld_der_klappliste(g, p) {
                Some(f) => editable_setzen(g, f, &t),
                None => return Err(r.fehler("eine Klappliste waehlt man mit GTK4_SET_SELECTED (Stelle) -- schreiben laesst sich in GTK4_DROPDOWN_ENTRY")),
            },
            _ if kleine::ist_expander(g, p) => (g.gtk_expander_set_label)(p, t.as_ptr()),
            _ if kleine::ist_stapel(g, p) => kleine::name_setzen(r, g, p, &t)?,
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
            _ if art != Art::Fenster && (wahl::ist_farbwahl(g, p) || wahl::ist_schriftwahl(g, p)) => wahl::lesen(g, p).unwrap_or_default(),
            Art::Feld | Art::Drehfeld => aus_c((g.gtk_editable_get_text)(p)),
            Art::Beschriftung => aus_c((g.gtk_label_get_text)(p)),
            Art::Knopf if !einfach::schild(g, p).is_null() => aus_c((g.gtk_label_get_label)(einfach::schild(g, p))),
            Art::Knopf => aus_c((g.gtk_button_get_label)(p)),
            Art::Kaestchen => aus_c((g.gtk_check_button_get_label)(p)),
            Art::Fenster => aus_c((g.gtk_window_get_title)(p)),
            Art::Kopfleiste => einfach::kopf_lesen(g, p, false),
            Art::Kalender => kalender::lesen(g, p),
            Art::Rahmen => aus_c((g.gtk_frame_get_label)(p)),
            Art::Menuepunkt => punkt_text(g, p),
            Art::Fortschritt => aus_c((g.gtk_progress_bar_get_text)(p)),
            _ if kleine::ist_expander(g, p) => aus_c((g.gtk_expander_get_label)(p)),
            _ if kleine::ist_stapel(g, p) => kleine::name_lesen(g, p),
            Art::Eingabeliste => match vorschlag::feld_der_klappliste(g, p) {
                Some(f) => aus_c((g.gtk_editable_get_text)(f)),
                None => {
                    let t = (g.gtk_combo_box_text_get_active_text)(p);
                    if t.is_null() { String::new() } else { aus_c_frei(g, t) }
                }
            },
            Art::Klappliste => {
                let o = (g.gtk_drop_down_get_selected_item)(p);
                if o.is_null() || !ist(g, o, typen().stringobject) { String::new() } else { aus_c((g.gtk_string_object_get_string)(o)) }
            }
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

const HAKEN: &str = "hat kein Haekchen (GTK4_CHECKBOX, GTK4_TOGGLE_BUTTON, GTK4_MENU_CHECK, GTK4_RADIO, GTK4_SWITCH, GTK4_EXPANDER, GTK4_SPINNER)";

fn set_checked(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let an = r.schalter(1)?;
    let (p, art) = widget(r, 0)?;
    if art == Art::Kaestchen { unsafe { (g.gtk_check_button_set_active)(p, an as GBool) } }
    else if art == Art::Knopf && unsafe { einfach::ist_umschalter(g, p) } { unsafe { (g.gtk_toggle_button_set_active)(p, an as GBool) } }
    else if art == Art::Menuepunkt && unsafe { punkt_haken(g, p) }.is_some() { unsafe { punkt_haken_setzen(g, p, an) } }
    else if art == Art::Menuepunkt && unsafe { !kontext::radiogruppe(g, p).is_null() } { unsafe { kontext::radio_setzen(g, p, an) } }
    else if !unsafe { kleine::haken_setzen(g, p, an) } { return Err(falsche_art(r, art, HAKEN)); }
    Ok(())
}

fn get_checked(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    let an = if art == Art::Kaestchen { unsafe { (g.gtk_check_button_get_active)(p) != 0 } }
             else if art == Art::Knopf && unsafe { einfach::ist_umschalter(g, p) } { unsafe { (g.gtk_toggle_button_get_active)(p) != 0 } }
             else if let Some(an) = if art == Art::Menuepunkt { unsafe { punkt_haken(g, p) } } else { None } { an }
             else if art == Art::Menuepunkt && unsafe { !kontext::radiogruppe(g, p).is_null() } { unsafe { kontext::radio_an(g, p) } }
             else { unsafe { kleine::haken_lesen(g, p) }.ok_or_else(|| falsche_art(r, art, HAKEN))? };
    r.gib_bool(an);
    Ok(())
}

const AUSWAHL: &str = "hat keine Auswahl (Klappliste, Reiterwerk, Liste, Radioknopf, Tabelle, Stapel)";

fn set_selected(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let i = r.ganz(1)?;
    let (p, art) = widget(r, 0)?;
    if kleine::ist_radio(p) { return kleine::auswahl_setzen(r, g, p, i); }
    if art == Art::Menuepunkt && unsafe { !kontext::radiogruppe(g, p).is_null() } { return kontext::radio_index_setzen(r, g, p, i); }
    if kleine::ist_stapel(g, p) { return kleine::stelle_setzen(r, g, p, i); }
    if art == Art::Tabelle && tabelle::ist_tabelle(p) { return tabelle::auswahl_setzen(r, g, p, i); }
    unsafe {
        match art {
            // -1 = keiner (GTK_INVALID_LIST_POSITION)
            Art::Klappliste => (g.gtk_drop_down_set_selected)(p, if i < 0 { c_uint::MAX } else { i.min(c_uint::MAX as i64 - 1) as c_uint }),
            Art::Reiter => (g.gtk_notebook_set_current_page)(p, i.clamp(-1, c_int::MAX as i64) as c_int),
            Art::Liste => einfach::liste_waehlen(g, p, i),
            Art::Eingabeliste => (g.gtk_combo_box_set_active)(p, i.clamp(-1, c_int::MAX as i64) as c_int),
            andere => return Err(falsche_art(r, andere, AUSWAHL)),
        }
    }
    Ok(())
}

fn get_selected(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let (p, art) = widget(r, 0)?;
    let i = unsafe {
        match art {
            Art::Klappliste => { let i = (g.gtk_drop_down_get_selected)(p); if i == c_uint::MAX { -1 } else { i as i64 } }
            Art::Reiter => (g.gtk_notebook_get_current_page)(p) as i64,
            Art::Liste => einfach::liste_auswahl(g, p),
            Art::Eingabeliste => (g.gtk_combo_box_get_active)(p) as i64,
            Art::Tabelle if tabelle::ist_tabelle(p) => tabelle::auswahl(g, p).first().copied().unwrap_or(-1),
            _ if kleine::ist_radio(p) => kleine::auswahl(g, p),
            Art::Menuepunkt if !kontext::radiogruppe(g, p).is_null() => kontext::radio_index(g, p),
            _ if kleine::ist_stapel(g, p) => kleine::stelle_lesen(g, p),
            andere => return Err(falsche_art(r, andere, AUSWAHL)),
        }
    };
    r.gib_ganz(i);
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
    // "visible" zeigt ein Fenster: GTK kann dabei zeichnen.
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let name = r.text(1)?;
    let (p, _) = widget(r, 0)?;
    objekt_setzen(r, g, p, name, 2)
}

/// Die Eigenschaft `name` eines Objekts auf den Wert am Argument `i`.
fn objekt_setzen(r: &Ruf, g: &Gtk, p: P, name: &str, i: usize) -> Result<(), Fehler> {
    let wert = *r.arg(i).ok_or_else(|| r.fehler("value fehlt"))?;
    unsafe {
        let (typ, _, schreibbar) = eigenschaft(r, g, p, name)?;
        if !schreibbar { return Err(r.fehler(&format!("die Eigenschaft '{}' laesst sich nur lesen", name))); }
        let grund = (g.g_type_fundamental)(typ);
        let mut v = GValue { typ: 0, daten: [0; 2] };
        let pv = &mut v as *mut GValue as P;
        (g.g_value_init)(pv, typ);
        // Ein Widget als Wert (das "popover" eines Menueknopfs ...); ein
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
        // "rgba(0,0,0,0.5)", "red". struct GdkRGBA sind in GTK 4 vier float.
        _ if typname(g, typ) == "GdkRGBA" => {
            let t = text().ok_or_else(|| falsch("STRING"))?;
            let c = c_text(r, &t)?;
            let mut farbe = [0.0f32; 4];
            if (g.gdk_rgba_parse)(farbe.as_mut_ptr() as P, c.as_ptr()) == 0 {
                return Err(r.fehler(&format!("'{}' ist kein Wert von {} (Eigenschaft '{}')", t, typname(g, typ), name)));
            }
            (g.g_value_set_boxed)(pv, farbe.as_mut_ptr() as P)
        }
        _ => return Err(r.fehler(&format!("die Eigenschaft '{}' hat den Typ {}, den GTK4_SET_PROPERTY nicht setzt", name, typname(g, typ)))),
    }
    Ok(())
}

/// Was eine gelesene Eigenschaft ist.
enum Gelesen { Bool(bool), Ganz(i64), Zahl(f64), Text(String) }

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

/// Die Eigenschaft `name` eines Objekts.
fn objekt_lesen(r: &Ruf, g: &Gtk, p: P, name: &str) -> Result<Gelesen, Fehler> {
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
            _ => Err(r.fehler(&format!("die Eigenschaft '{}' hat den Typ {}, den GTK4_GET_PROPERTY nicht liest", name, typname(g, typ)))),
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
        Gelesen::Zahl(_) => return Err(r.fehler("die Eigenschaft ist eine Zahl mit Komma -- GTK4_GET_PROPERTY_FLOAT")),
        Gelesen::Text(_) => return Err(r.fehler("die Eigenschaft ist ein Text oder Name -- GTK4_GET_PROPERTY$")),
    }
    Ok(())
}

fn get_property_float(r: &mut Ruf) -> Result<(), Fehler> {
    match eigenschaft_lesen(r)? {
        Gelesen::Ganz(n) => r.gib_zahl(n as f64),
        Gelesen::Zahl(x) => r.gib_zahl(x),
        Gelesen::Bool(_) => return Err(r.fehler("die Eigenschaft ist ein Schalter -- GTK4_GET_PROPERTY_BOOL")),
        Gelesen::Text(_) => return Err(r.fehler("die Eigenschaft ist ein Text oder Name -- GTK4_GET_PROPERTY$")),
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

/// GTK 4 meldet Fehler im CSS als Signal "parsing-error" (provider,
/// section, error) -- das erste merken.
unsafe extern "C" fn css_fehler(_anbieter: P, _abschnitt: P, fehler: P, _d: P) {
    let t = gerror_text(fehler);
    CSS_FEHLER.with(|f| { f.borrow_mut().get_or_insert(t); });
}

thread_local! {
    /// Die CSS-Anbieter nach Namen (GTK4_CSS mit name): ein neuer ersetzt den alten.
    static CSS_NAMEN: RefCell<HashMap<String, usize>> = RefCell::new(HashMap::new());
}

fn css(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let text = r.text(0)?;
    let name = if r.anzahl() > 1 { r.text(1)? } else { "" };
    unsafe {
        let anbieter = (g.gtk_css_provider_new)();
        CSS_FEHLER.with(|f| f.borrow_mut().take());
        (g.g_signal_connect_data)(anbieter, c"parsing-error".as_ptr(), css_fehler as *const () as P,
                                  std::ptr::null_mut(), std::ptr::null_mut(), 0);
        (g.gtk_css_provider_load_from_data)(anbieter, text.as_ptr() as *const c_char, text.len() as isize);
        if let Some(e) = CSS_FEHLER.with(|f| f.borrow_mut().take()) {
            (g.g_object_unref)(anbieter);
            return Err(r.fehler(&format!("CSS: {}", e)));
        }
        let schirm = (g.gdk_display_get_default)();
        if schirm.is_null() {
            (g.g_object_unref)(anbieter);
            return Err(r.fehler("kein Bildschirm fuer CSS"));
        }
        // 800 = GTK_STYLE_PROVIDER_PRIORITY_USER: vor dem Thema
        (g.gtk_style_context_add_provider_for_display)(schirm, anbieter, 800);
        if !name.is_empty() {
            if let Some(alt) = CSS_NAMEN.with(|n| n.borrow_mut().insert(name.to_string(), anbieter as usize)) {
                (g.gtk_style_context_remove_provider_for_display)(schirm, alt as P);
                (g.g_object_unref)(alt as P);
            }
            return Ok(());
        }
        (g.g_object_unref)(anbieter);
    }
    Ok(())
}

fn add_class(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let k = c_text(r, r.text(1)?)?;
    let (p, art) = widget(r, 0)?;
    widget_noetig(r, art)?;
    unsafe { (g.gtk_widget_add_css_class)(p, k.as_ptr()) };
    Ok(())
}

fn remove_class(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let k = c_text(r, r.text(1)?)?;
    let (p, art) = widget(r, 0)?;
    widget_noetig(r, art)?;
    unsafe { (g.gtk_widget_remove_css_class)(p, k.as_ptr()) };
    Ok(())
}

// ------------------------------------------------------------ Oberflaechen

/// Der Wert eines Attributs in einem Tag (`name="x"` oder `name='x'`).
fn attribut(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    while let Some(i) = rest.find(name) {
        let davor = rest[..i].chars().last();
        let nach = rest[i + name.len()..].trim_start();
        if davor.is_some_and(|c| c.is_whitespace()) && nach.starts_with('=') {
            let wert = nach[1..].trim_start();
            let q = wert.chars().next()?;
            if q == '"' || q == '\'' {
                let ende = wert[1..].find(q)?;
                return Some(wert[1..1 + ende].to_string());
            }
        }
        rest = &rest[i + name.len()..];
    }
    None
}

/// GTK 4 laedt keine Oberflaeche mit `<signal handler="x">`, solange kein
/// Scope eine Funktion `x` kennt -- und der C-Scope gibt dem Rueckruf den
/// Namen nicht mit. Darum: die Signale vor dem Laden herausnehmen und sich
/// merken (id des Objekts, Signal, Handler); ein Objekt ohne id bekommt
/// eine. Danach verbindet das Modul sie selbst, mit dem Handler als
/// Kennwort -- wie `GTK_BUILDER` im Modul fuer GTK 3. `object=` und
/// `swapped=` eines Signals werden uebergangen.
fn signale_herausnehmen(xml: &str) -> (String, Vec<(String, String, String)>) {
    let mut aus = String::with_capacity(xml.len());
    let mut signale = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    let mut rest = xml;
    let mut n = 0;
    while let Some(a) = rest.find('<') {
        aus.push_str(&rest[..a]);
        let Some(e) = rest[a..].find('>') else { aus.push_str(&rest[a..]); rest = ""; break };
        let tag = &rest[a..a + e + 1];
        rest = &rest[a + e + 1..];
        let leer = tag.ends_with("/>");
        if tag.starts_with("<!--") {
            // Ein Kommentar kann '>' enthalten: bis zu seinem Ende.
            let ganz_rest = &tag[4..];
            if ganz_rest.contains("-->") { aus.push_str(tag); } else if let Some(z) = rest.find("-->") {
                aus.push_str(tag);
                aus.push_str(&rest[..z + 3]);
                rest = &rest[z + 3..];
            } else { aus.push_str(tag); }
        } else if tag.starts_with("<object") && (tag.len() == 7 || tag[7..].starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/')) {
            let id = attribut(tag, "id").unwrap_or_else(|| { n += 1; format!("dh_objekt_{}", n) });
            if attribut(tag, "id").is_none() {
                aus.push_str(&format!("<object id=\"{}\"{}", id, &tag[7..]));
            } else {
                aus.push_str(tag);
            }
            if !leer { ids.push(id); }
        } else if tag.starts_with("</object") {
            ids.pop();
            aus.push_str(tag);
        } else if tag.starts_with("<signal") && tag[7..].starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/') {
            if let (Some(s), Some(h), Some(id)) = (attribut(tag, "name"), attribut(tag, "handler"), ids.last()) {
                signale.push((id.clone(), s, h));
            }
            if !leer {
                if let Some(z) = rest.find("</signal>") { rest = &rest[z + 9..]; }
            }
        } else {
            aus.push_str(tag);
        }
    }
    aus.push_str(rest);
    (aus, signale)
}

fn builder(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let quelle = r.text(0)?;
    let roh = if quelle.trim_start().starts_with('<') { quelle.to_string() } else {
        std::fs::read_to_string(quelle).map_err(|e| r.fehler(&format!("die Oberflaeche laesst sich nicht laden: {} ({})", quelle, e)))?
    };
    let (xml, signale) = signale_herausnehmen(&roh);
    unsafe {
        let b = (g.gtk_builder_new)();
        let mut fehler: P = std::ptr::null_mut();
        if (g.gtk_builder_add_from_string)(b, xml.as_ptr() as *const c_char, xml.len() as isize, &mut fehler) == 0 {
            (g.g_object_unref)(b);
            return Err(r.fehler(&format!("die Oberflaeche laesst sich nicht laden: {}", gerror(g, fehler))));
        }
        for (oid, s, h) in &signale {
            let c = c_text(r, oid)?;
            let o = (g.gtk_builder_get_object)(b, c.as_ptr());
            if o.is_null() || !verbinden_roh(g, o, s, s, Ziel::Kennwort(h.clone()), o) {
                (g.g_object_unref)(b);
                return Err(r.fehler(&format!("das Signal '{}' (handler '{}') laesst sich nicht verbinden", s, h)));
            }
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

// ------------------------------------------------------------ Dialoge ohne Warten

/// Was am Rueckruf eines Dialogs haengt.
enum Frage { Meldung(Vec<String>), Datei(Wahl) }

/// Was die Dateiwahl tut (wie im Modul gtk).
#[derive(Clone, Copy, PartialEq)]
enum Wahl { Oeffnen, Speichern, Ordner, Mehrere }

/// Mehrere Pfade in einer Antwort: getrennt durch NUL, das in keinem Pfad steht.
const PFADE_TRENNER: char = '\0';

/// Ein offener Dialog: sein Kennwort, was er fragt, und sein GCancellable
/// (eine Referenz, die dieser Eintrag haelt).
struct Offen { tag: String, frage: Frage, abbruch: usize }

/// Kennwoerter der wartenden Formen: ihre Antwort holt der Befehl selbst
/// ab, sie ist kein Signal des Programms.
const WARTEN: &str = "dh-warten-";

unsafe extern "C" fn antwort_kam(quelle: P, ergebnis: P, daten: P) {
    let f = Box::from_raw(daten as *mut Offen);
    let Some(g) = GTK.get() else { return };
    let mut fehler: P = std::ptr::null_mut();
    let datei = |fin: Option<FFinish>, fehler: &mut P| -> String {
        let Some(fin) = fin else { return String::new() };
        let d = fin(quelle, ergebnis, fehler);
        if d.is_null() { return String::new(); }
        let t = aus_c_frei(g, (g.g_file_get_path)(d));
        (g.g_object_unref)(d);
        t
    };
    let antwort = match &f.frage {
        Frage::Meldung(knoepfe) => match g.gtk_alert_dialog_choose_finish {
            Some(fin) => {
                let i = fin(quelle, ergebnis, &mut fehler);
                if i >= 0 { knoepfe.get(i as usize).cloned().unwrap_or_default() } else { String::new() }
            }
            None => String::new(),
        },
        Frage::Datei(Wahl::Oeffnen) => datei(g.gtk_file_dialog_open_finish, &mut fehler),
        Frage::Datei(Wahl::Speichern) => datei(g.gtk_file_dialog_save_finish, &mut fehler),
        Frage::Datei(Wahl::Ordner) => datei(g.gtk_file_dialog_select_folder_finish, &mut fehler),
        Frage::Datei(Wahl::Mehrere) => match g.gtk_file_dialog_open_multiple_finish {
            Some(fin) => {
                // eine GListModel von GFile
                let m = fin(quelle, ergebnis, &mut fehler);
                let mut pfade = Vec::new();
                if !m.is_null() {
                    for i in 0..(g.g_list_model_get_n_items)(m) {
                        let d = (g.g_list_model_get_item)(m, i);
                        if d.is_null() { continue; }
                        pfade.push(aus_c_frei(g, (g.g_file_get_path)(d)));
                        (g.g_object_unref)(d);
                    }
                    (g.g_object_unref)(m);
                }
                pfade.join(&PFADE_TRENNER.to_string())
            }
            None => String::new(),
        },
    };
    if !fehler.is_null() { (g.g_error_free)(fehler) }
    (g.g_object_unref)(quelle);
    // Ein neuer Dialog mit demselben Kennwort hat diesen abgebrochen: dann
    // gilt nur der neue.
    let aktuell = OFFEN.with(|o| {
        let mut o = o.borrow_mut();
        if o.get(&f.tag) == Some(&f.abbruch) { o.remove(&f.tag); true } else { false }
    });
    portal::fertig(f.abbruch as P);
    (g.g_object_unref)(f.abbruch as P);
    if !aktuell { return; }
    ANTWORTEN.with(|a| a.borrow_mut().insert(f.tag.clone(), antwort));
    if !f.tag.starts_with(WARTEN) {
        let _ = std::panic::catch_unwind(|| kennwort_ausliefern(&f.tag, "response"));
    }
}

/// Das Fenster zu einem Widget (ein Dialog braucht ein Fenster als Eltern).
unsafe fn eltern(r: &Ruf, g: &Gtk, i: usize) -> Result<P, Fehler> {
    let (p, art) = widget(r, i)?;
    widget_noetig(r, art)?;
    Ok(if art == Art::Fenster { p } else { (g.gtk_widget_get_root)(p) })
}

/// Den Dialog `d` mit dem Rueckruf losschicken; das Kennwort merkt sich
/// seinen GCancellable.
unsafe fn losschicken(g: &Gtk, start: FAsync, d: P, eltern: P, tag: &str, frage: Frage) {
    ANTWORTEN.with(|a| a.borrow_mut().remove(tag));
    // Ein offener Dialog mit demselben Kennwort wird abgebrochen.
    if let Some(alt) = OFFEN.with(|o| o.borrow().get(tag).copied()) { portal::abbrechen(g, alt as P) }
    let c = (g.g_cancellable_new)();
    let datei = matches!(frage, Frage::Datei(_));
    let f = Box::into_raw(Box::new(Offen { tag: tag.into(), frage, abbruch: c as usize }));
    OFFEN.with(|o| o.borrow_mut().insert(tag.into(), c as usize));
    let vorher = if datei { portal::vor_start(g) } else { None };
    start(d, eltern, c, antwort_kam as *const () as P, f as P);
    portal::nach_start(g, c, vorher);
}

/// Die Knoepfe "Ja|Nein" ("" = "OK").
fn knoepfe_lesen(t: &str) -> Vec<String> {
    let v: Vec<String> = t.split('|').map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect();
    if v.is_empty() { vec!["OK".into()] } else { v }
}

unsafe fn meldung_zeigen(r: &Ruf, g: &Gtk, eltern: P, text: &str, knoepfe: Vec<String>, tag: &str) -> Result<(), Fehler> {
    let neu = ab_4_10(r, g, g.gtk_alert_dialog_new)?;
    let (setzen, abbruch, waehlen) = (ab_4_10(r, g, g.gtk_alert_dialog_set_buttons)?,
                                      ab_4_10(r, g, g.gtk_alert_dialog_set_cancel_button)?,
                                      ab_4_10(r, g, g.gtk_alert_dialog_choose)?);
    let t = c_text(r, text)?;
    let ck = knoepfe.iter().map(|k| c_text(r, k)).collect::<Result<Vec<_>, _>>()?;
    let d = neu(c"%s".as_ptr(), t.as_ptr());
    let mut z: Vec<*const c_char> = ck.iter().map(|c| c.as_ptr()).collect();
    z.push(std::ptr::null());
    setzen(d, z.as_ptr());
    // ESC gilt als der letzte Knopf (bei "Ja|Nein" also "Nein").
    abbruch(d, (knoepfe.len() as c_int) - 1);
    losschicken(g, waehlen, d, eltern, tag, Frage::Meldung(knoepfe));
    Ok(())
}

/// Ein Filter "Bilder|*.png;*.jpg" (Name vorn freiwillig) als Liste fuer
/// den Dateidialog.
unsafe fn filter_liste(r: &Ruf, g: &Gtk, filter: &str) -> Result<P, Fehler> {
    if filter.trim().is_empty() { return Ok(std::ptr::null_mut()); }
    let (name, muster) = match filter.split_once('|') { Some((n, m)) => (n, m), None => (filter, filter) };
    let f = (g.gtk_file_filter_new)();
    let n = c_text(r, name.trim())?;
    (g.gtk_file_filter_set_name)(f, n.as_ptr());
    for m in muster.split(';').map(str::trim).filter(|m| !m.is_empty()) {
        let c = c_text(r, m)?;
        (g.gtk_file_filter_add_pattern)(f, c.as_ptr());
    }
    let liste = (g.g_list_store_new)((g.gtk_file_filter_get_type)());
    (g.g_list_store_append)(liste, f);
    (g.g_object_unref)(f);
    Ok(liste)
}

/// Wo die Dateiwahl aufgeht (wie im Modul gtk): ein voller Pfad. Ein
/// Ordner, den es nicht (mehr) gibt, ist nur ein Wunsch -- dann entscheidet
/// das System.
fn start_ordner(ordner: &str) -> Option<String> {
    if ordner.is_empty() { return None; }
    let voll = std::path::absolute(ordner).ok()?;
    if !voll.is_dir() { return None; }
    voll.to_str().map(str::to_string)
}

#[allow(clippy::too_many_arguments)]
unsafe fn datei_zeigen(r: &Ruf, g: &Gtk, eltern: P, wahl: Wahl, titel: &str, name: &str, filter: &str, ordner: &str, tag: &str) -> Result<(), Fehler> {
    let neu = ab_4_10(r, g, g.gtk_file_dialog_new)?;
    let start = ab_4_10(r, g, match wahl {
        Wahl::Oeffnen => g.gtk_file_dialog_open,
        Wahl::Speichern => g.gtk_file_dialog_save,
        Wahl::Ordner => g.gtk_file_dialog_select_folder,
        Wahl::Mehrere => g.gtk_file_dialog_open_multiple,
    })?;
    let speichern = wahl == Wahl::Speichern;
    let titel = c_text(r, if !titel.is_empty() { titel } else {
        match wahl { Wahl::Speichern => "Speichern", Wahl::Ordner => "Ordner wählen", _ => "Öffnen" }
    })?;
    let ordner = match start_ordner(ordner) { Some(o) => Some(c_text(r, &o)?), None => None };
    let liste = filter_liste(r, g, filter)?;
    let d = neu();
    if let (Some(o), Some(f)) = (&ordner, g.gtk_file_dialog_set_initial_folder) {
        let datei = (g.g_file_new_for_path)(o.as_ptr());
        f(d, datei);
        (g.g_object_unref)(datei);
    }
    if let Some(f) = g.gtk_file_dialog_set_title { f(d, titel.as_ptr()) }
    if !liste.is_null() {
        if let Some(f) = g.gtk_file_dialog_set_filters { f(d, liste) }
        (g.g_object_unref)(liste);
    }
    if speichern && !name.is_empty() {
        let c = c_text(r, name)?;
        if let Some(f) = g.gtk_file_dialog_set_initial_name { f(d, c.as_ptr()) }
    }
    losschicken(g, start, d, eltern, tag, Frage::Datei(wahl));
    Ok(())
}

/// Warten wie gtk_dialog_run in GTK 3: eine eigene Schleife, bis die
/// Antwort da ist; nach der Frist (ms, 0 = keine) wird abgebrochen ("").
/// Signale, die dabei kommen, laufen wie sonst (in GTK4_MAIN angestellt,
/// sonst Ereignisse).
unsafe fn warten(g: &Gtk, tag: &str, frist: i64) -> String {
    let start = std::time::Instant::now();
    let mut abgebrochen = false;
    loop {
        if let Some(a) = ANTWORTEN.with(|a| a.borrow_mut().remove(tag)) { return a; }
        // Mit Frist nicht blockieren (das hiesse, bis zum naechsten
        // Ereignis zu schlafen), sondern kurz schlafen.
        if frist > 0 && !abgebrochen && start.elapsed().as_millis() as i64 >= frist {
            abgebrochen = true;
            if let Some(c) = OFFEN.with(|o| o.borrow().get(tag).copied()) { portal::abbrechen(g, c as P) }
        }
        if (g.g_main_context_iteration)(std::ptr::null_mut(), (frist <= 0) as GBool) == 0 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}

fn warte_tag() -> String {
    format!("{}{}", WARTEN, ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

fn frist(r: &Ruf, i: usize) -> Result<i64, Fehler> {
    let n = r.ganz_oder(i, 0)?;
    if n < 0 { return Err(r.fehler(&format!("timeout_ms darf nicht negativ sein, nicht {}", n))); }
    Ok(n)
}

fn message(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let (text, tag) = (r.text(1)?, r.text(2)?);
    let knoepfe = knoepfe_lesen(if r.anzahl() > 3 { r.text(3)? } else { "" });
    unsafe { meldung_zeigen(r, g, eltern(r, g, 0)?, text, knoepfe, tag) }
}

fn message_wartend(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let text = r.text(1)?;
    let knoepfe = knoepfe_lesen(if r.anzahl() > 2 { r.text(2)? } else { "" });
    let frist = frist(r, 3)?;
    let tag = warte_tag();
    let a = unsafe {
        meldung_zeigen(r, g, eltern(r, g, 0)?, text, knoepfe, &tag)?;
        warten(g, &tag, frist)
    };
    r.gib_text(&a);
    Ok(())
}

fn opt_text<'a>(r: &Ruf<'a>, i: usize) -> Result<&'a str, Fehler> {
    if r.anzahl() > i { r.text(i) } else { Ok("") }
}

fn file_open(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let (tag, titel, filter, ordner) = (r.text(1)?, opt_text(r, 2)?, opt_text(r, 3)?, opt_text(r, 4)?);
    unsafe { datei_zeigen(r, g, eltern(r, g, 0)?, Wahl::Oeffnen, titel, "", filter, ordner, tag) }
}

fn file_save(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let (tag, titel, name, filter, ordner) = (r.text(1)?, opt_text(r, 2)?, opt_text(r, 3)?, opt_text(r, 4)?, opt_text(r, 5)?);
    unsafe { datei_zeigen(r, g, eltern(r, g, 0)?, Wahl::Speichern, titel, name, filter, ordner, tag) }
}

/// Eine Dateiwahl zeigen und warten; die Antwort ("" = abgebrochen,
/// mehrere Pfade durch PFADE_TRENNER getrennt).
#[allow(clippy::too_many_arguments)]
fn datei_warten(r: &Ruf, g: &Gtk, wahl: Wahl, titel: &str, name: &str, filter: &str, ordner: &str, frist: i64) -> Result<String, Fehler> {
    let tag = warte_tag();
    unsafe {
        datei_zeigen(r, g, eltern(r, g, 0)?, wahl, titel, name, filter, ordner, &tag)?;
        Ok(warten(g, &tag, frist))
    }
}

fn file_open_wartend(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let (titel, filter, frist, ordner) = (opt_text(r, 1)?, opt_text(r, 2)?, frist(r, 3)?, opt_text(r, 4)?);
    let a = datei_warten(r, g, Wahl::Oeffnen, titel, "", filter, ordner, frist)?;
    r.gib_text(&a);
    Ok(())
}

fn file_save_wartend(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let (titel, name, filter, frist, ordner) = (opt_text(r, 1)?, opt_text(r, 2)?, opt_text(r, 3)?, frist(r, 4)?, opt_text(r, 5)?);
    let a = datei_warten(r, g, Wahl::Speichern, titel, name, filter, ordner, frist)?;
    r.gib_text(&a);
    Ok(())
}

/// GTK4_FILES_OPEN: wie im Modul gtk (parent, title, filter, folder), die Frist hinten.
fn files_open(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let (titel, filter, ordner, frist) = (opt_text(r, 1)?, opt_text(r, 2)?, opt_text(r, 3)?, frist(r, 4)?);
    let a = datei_warten(r, g, Wahl::Mehrere, titel, "", filter, ordner, frist)?;
    let werte: Vec<Wert> = a.split(PFADE_TRENNER).filter(|p| !p.is_empty()).map(|p| Wert::Text(p.to_string())).collect();
    r.gib_feld(typ::STRING, &werte)
}

/// GTK4_FOLDER_OPEN$: wie im Modul gtk (parent, title, folder), die Frist hinten.
fn folder_open(r: &mut Ruf) -> Result<(), Fehler> {
    let _gl = GlWache::neu();
    let g = gtk(r)?;
    let (titel, ordner, frist) = (opt_text(r, 1)?, opt_text(r, 2)?, frist(r, 3)?);
    let a = datei_warten(r, g, Wahl::Ordner, titel, "", "", ordner, frist)?;
    r.gib_text(&a);
    Ok(())
}

/// Einen offenen Dialog abbrechen (wie ESC); "" = alle. Liefert, wie viele.
fn dialog_cancel(r: &mut Ruf) -> Result<(), Fehler> {
    let g = gtk(r)?;
    let tag = opt_text(r, 0)?;
    let offen: Vec<usize> = OFFEN.with(|o| o.borrow().iter()
        .filter(|(k, _)| if tag.is_empty() { !k.starts_with(WARTEN) } else { k.as_str() == tag })
        .map(|(_, c)| *c).collect());
    for c in &offen { unsafe { portal::abbrechen(g, *c as P) } }
    r.gib_ganz(offen.len() as i64);
    Ok(())
}

fn result(r: &mut Ruf) -> Result<(), Fehler> {
    let tag = r.text(0)?;
    let a = ANTWORTEN.with(|a| a.borrow().get(tag).cloned());
    r.gib_text(&a.unwrap_or_default());
    Ok(())
}

modul!("gtk4",
    befehle: [
        befehl!("GTK4_INIT", "GTK4_INIT(path: STRING = \"\") AS BOOLEAN", init),
        befehl!("GTK4_VERSION$", "GTK4_VERSION$() AS STRING", version),
        befehl!("GTK4_MAIN", "GTK4_MAIN(handler: FUNCREF)", main),
        befehl!("GTK4_QUIT", "GTK4_QUIT()", quit),
        befehl!("GTK4_ITERATE", "GTK4_ITERATE() AS INTEGER", iterate),
        befehl!("GTK4_WINDOW_COUNT", "GTK4_WINDOW_COUNT() AS INTEGER", window_count),
        befehl!("GTK4_TIMEOUT", "GTK4_TIMEOUT(ms: INTEGER, tag)", timeout),
        befehl!("GTK4_CONNECT", "GTK4_CONNECT(widget: GTK4WIDGET, signal: STRING, tag)", connect),
        befehl!("GTK4_SHOW", "GTK4_SHOW(widget: GTK4WIDGET)", show),
        befehl!("GTK4_FREE", "GTK4_FREE(widget: GTK4WIDGET)", free),
        befehl!("GTK4_GET_TYPE$", "GTK4_GET_TYPE$(widget: GTK4WIDGET) AS STRING", get_type),
        befehl!("GTK4_GET_WIDTH", "GTK4_GET_WIDTH(widget: GTK4WIDGET) AS INTEGER", get_width),
        befehl!("GTK4_GET_HEIGHT", "GTK4_GET_HEIGHT(widget: GTK4WIDGET) AS INTEGER", get_height),
        befehl!("GTK4_RENDERER$", "GTK4_RENDERER$(window: GTK4WIDGET) AS STRING", renderer),
        befehl!("GTK4_WINDOW", "GTK4_WINDOW(title: STRING, width: INTEGER = 400, height: INTEGER = 300) AS GTK4WIDGET", window),
        befehl!("GTK4_BOX", "GTK4_BOX(vertical: BOOLEAN = TRUE, spacing: INTEGER = 6) AS GTK4WIDGET", kiste),
        befehl!("GTK4_GRID", "GTK4_GRID(spacing: INTEGER = 6) AS GTK4WIDGET", raster),
        befehl!("GTK4_NOTEBOOK", "GTK4_NOTEBOOK() AS GTK4WIDGET", notebook),
        befehl!("GTK4_NOTEBOOK_ADD", "GTK4_NOTEBOOK_ADD(notebook: GTK4WIDGET, child: GTK4WIDGET, label: STRING) AS INTEGER", notebook_add),
        befehl!("GTK4_SCROLLED", "GTK4_SCROLLED() AS GTK4WIDGET", scrolled),
        befehl!("GTK4_FRAME", "GTK4_FRAME(label: STRING = \"\") AS GTK4WIDGET", frame),
        befehl!("GTK4_ADD", "GTK4_ADD(parent: GTK4WIDGET, child: GTK4WIDGET, expand: BOOLEAN = FALSE)", add),
        befehl!("GTK4_ATTACH", "GTK4_ATTACH(grid: GTK4WIDGET, child: GTK4WIDGET, column: INTEGER, row: INTEGER, width: INTEGER = 1, height: INTEGER = 1)", attach),
        befehl!("GTK4_BUTTON", "GTK4_BUTTON(label: STRING, icon: STRING = \"\") AS GTK4WIDGET", knopf),
        befehl!("GTK4_BUTTON_CLICK", "GTK4_BUTTON_CLICK(button: GTK4WIDGET)", button_click),
        befehl!("GTK4_LABEL", "GTK4_LABEL(text: STRING) AS GTK4WIDGET", beschriftung),
        befehl!("GTK4_ENTRY", "GTK4_ENTRY(text: STRING = \"\") AS GTK4WIDGET", feld),
        befehl!("GTK4_CHECKBOX", "GTK4_CHECKBOX(label: STRING, checked: BOOLEAN = FALSE) AS GTK4WIDGET", checkbox),
        befehl!("GTK4_RADIO", "GTK4_RADIO(label: STRING, group = NIL, checked: BOOLEAN = FALSE) AS GTK4WIDGET", kleine::radio),
        befehl!("GTK4_EXPANDER", "GTK4_EXPANDER(label: STRING, expanded: BOOLEAN = FALSE) AS GTK4WIDGET", kleine::expander),
        befehl!("GTK4_SWITCH", "GTK4_SWITCH(on: BOOLEAN = FALSE) AS GTK4WIDGET", kleine::switch),
        befehl!("GTK4_SPINNER", "GTK4_SPINNER(on: BOOLEAN = FALSE) AS GTK4WIDGET", kleine::spinner),
        befehl!("GTK4_PROGRESS_PULSE", "GTK4_PROGRESS_PULSE(progress: GTK4WIDGET, step: FLOAT = 0.1)", kleine::progress_pulse),
        befehl!("GTK4_STACK", "GTK4_STACK() AS GTK4WIDGET", kleine::stack),
        befehl!("GTK4_STACK_ADD", "GTK4_STACK_ADD(stack: GTK4WIDGET, child: GTK4WIDGET, name: STRING, title: STRING = \"\") AS INTEGER", kleine::stack_add),
        befehl!("GTK4_STACK_SWITCHER", "GTK4_STACK_SWITCHER(stack: GTK4WIDGET) AS GTK4WIDGET", kleine::stack_switcher),
        befehl!("GTK4_DROPDOWN", "GTK4_DROPDOWN(items: ARRAY) AS GTK4WIDGET", dropdown),
        befehl!("GTK4_DROPDOWN_ADD", "GTK4_DROPDOWN_ADD(dropdown: GTK4WIDGET, text: STRING)", dropdown_add),
        befehl!("GTK4_DROPDOWN_CLEAR", "GTK4_DROPDOWN_CLEAR(dropdown: GTK4WIDGET)", dropdown_clear),
        befehl!("GTK4_TEXTAREA", "GTK4_TEXTAREA() AS GTK4WIDGET", textarea),
        befehl!("GTK4_SLIDER", "GTK4_SLIDER(min: FLOAT, max: FLOAT, step: FLOAT = 1, vertical: BOOLEAN = FALSE) AS GTK4WIDGET", slider),
        befehl!("GTK4_SPINBUTTON", "GTK4_SPINBUTTON(min: FLOAT, max: FLOAT, step: FLOAT = 1) AS GTK4WIDGET", spinbutton),
        befehl!("GTK4_PROGRESS", "GTK4_PROGRESS() AS GTK4WIDGET", progress),
        befehl!("GTK4_IMAGE", "GTK4_IMAGE(path, width: INTEGER = -1, height: INTEGER = -1) AS GTK4WIDGET", bilder::image),
        befehl!("GTK4_SEPARATOR", "GTK4_SEPARATOR(vertical: BOOLEAN = FALSE) AS GTK4WIDGET", separator),
        befehl!("GTK4_TOGGLE_BUTTON", "GTK4_TOGGLE_BUTTON(label: STRING, icon: STRING = \"\", checked: BOOLEAN = FALSE) AS GTK4WIDGET", einfach::toggle_button),
        befehl!("GTK4_ICON", "GTK4_ICON(name: STRING, size: INTEGER = 16) AS GTK4WIDGET", einfach::icon),
        befehl!("GTK4_ICON_PATH_ADD", "GTK4_ICON_PATH_ADD(path: STRING)", einfach::icon_path_add),
        befehl!("GTK4_LISTBOX", "GTK4_LISTBOX() AS GTK4WIDGET", einfach::listbox),
        befehl!("GTK4_LISTBOX_CLEAR", "GTK4_LISTBOX_CLEAR(listbox: GTK4WIDGET)", einfach::listbox_clear),
        befehl!("GTK4_HEADERBAR", "GTK4_HEADERBAR(window: GTK4WIDGET, title: STRING = \"\", subtitle: STRING = \"\") AS GTK4WIDGET", einfach::headerbar),
        befehl!("GTK4_HEADERBAR_ADD", "GTK4_HEADERBAR_ADD(headerbar: GTK4WIDGET, child: GTK4WIDGET, end: BOOLEAN = FALSE)", einfach::headerbar_add),
        befehl!("GTK4_MENU_BUTTON", "GTK4_MENU_BUTTON(icon: STRING = \"open-menu-symbolic\") AS GTK4WIDGET", einfach::menu_button),
        befehl!("GTK4_PANED", "GTK4_PANED(vertical: BOOLEAN = FALSE) AS GTK4WIDGET", einfach::paned),
        befehl!("GTK4_REVEALER", "GTK4_REVEALER() AS GTK4WIDGET", einfach::revealer),
        befehl!("GTK4_WINDOW_SET_FULLSCREEN", "GTK4_WINDOW_SET_FULLSCREEN(window: GTK4WIDGET, on: BOOLEAN)", einfach::window_set_fullscreen),
        befehl!("GTK4_SET_SETTING", "GTK4_SET_SETTING(name: STRING, value)", einfach::set_setting),
        befehl!("GTK4_GET_SETTING$", "GTK4_GET_SETTING$(name: STRING) AS STRING", einfach::get_setting),
        befehl!("GTK4_SHORTCUT", "GTK4_SHORTCUT(keys: STRING, tag)", kontext::shortcut),
        befehl!("GTK4_CONTEXT_MENU", "GTK4_CONTEXT_MENU(widget: GTK4WIDGET) AS GTK4WIDGET", kontext::context_menu),
        befehl!("GTK4_MENU_RADIO", "GTK4_MENU_RADIO(menu: GTK4WIDGET, label: STRING, group = NIL, tag: STRING = \"\", checked: BOOLEAN = FALSE) AS GTK4WIDGET", kontext::menu_radio),
        befehl!("GTK4_POPOVER", "GTK4_POPOVER(widget: GTK4WIDGET) AS GTK4WIDGET", kontext::popover),
        befehl!("GTK4_SHORTCUT_SEND", "GTK4_SHORTCUT_SEND(window: GTK4WIDGET, keys: STRING) AS BOOLEAN", kontext::shortcut_send),
        befehl!("GTK4_TEXT_GET_CURSOR", "GTK4_TEXT_GET_CURSOR(widget: GTK4WIDGET) AS INTEGER", puffer::get_cursor),
        befehl!("GTK4_TEXT_SET_CURSOR", "GTK4_TEXT_SET_CURSOR(widget: GTK4WIDGET, pos: INTEGER)", puffer::set_cursor),
        befehl!("GTK4_TEXT_GET_SELECTION_START", "GTK4_TEXT_GET_SELECTION_START(widget: GTK4WIDGET) AS INTEGER", puffer::selection_start),
        befehl!("GTK4_TEXT_GET_SELECTION_END", "GTK4_TEXT_GET_SELECTION_END(widget: GTK4WIDGET) AS INTEGER", puffer::selection_end),
        befehl!("GTK4_TEXT_SELECT", "GTK4_TEXT_SELECT(widget: GTK4WIDGET, start: INTEGER, end: INTEGER)", puffer::select),
        befehl!("GTK4_TEXT_INSERT", "GTK4_TEXT_INSERT(widget: GTK4WIDGET, text: STRING)", puffer::insert),
        befehl!("GTK4_TEXT_REPLACE", "GTK4_TEXT_REPLACE(widget: GTK4WIDGET, start: INTEGER, end: INTEGER, text: STRING)", puffer::replace),
        befehl!("GTK4_TEXT_SCROLL_TO", "GTK4_TEXT_SCROLL_TO(widget: GTK4WIDGET, pos: INTEGER, align: FLOAT = -1)", puffer::scroll_to),
        befehl!("GTK4_TEXT_TAG_SET", "GTK4_TEXT_TAG_SET(widget: GTK4WIDGET, name: STRING, property: STRING, value)", puffer::tag_set),
        befehl!("GTK4_TEXT_TAG_APPLY", "GTK4_TEXT_TAG_APPLY(widget: GTK4WIDGET, name: STRING, start: INTEGER, end: INTEGER)", puffer::tag_apply),
        befehl!("GTK4_TEXT_TAG_REMOVE", "GTK4_TEXT_TAG_REMOVE(widget: GTK4WIDGET, name: STRING = \"\", start: INTEGER = 0, end: INTEGER = -1)", puffer::tag_remove),
        befehl!("GTK4_TEXT_HAS_TAG", "GTK4_TEXT_HAS_TAG(widget: GTK4WIDGET, name: STRING, pos: INTEGER) AS BOOLEAN", puffer::has_tag),
        befehl!("GTK4_TEXT_UNDO", "GTK4_TEXT_UNDO(widget: GTK4WIDGET) AS BOOLEAN", puffer::undo),
        befehl!("GTK4_TEXT_REDO", "GTK4_TEXT_REDO(widget: GTK4WIDGET) AS BOOLEAN", puffer::redo),
        befehl!("GTK4_TEXT_CAN_UNDO", "GTK4_TEXT_CAN_UNDO(widget: GTK4WIDGET) AS BOOLEAN", puffer::can_undo),
        befehl!("GTK4_TEXT_CAN_REDO", "GTK4_TEXT_CAN_REDO(widget: GTK4WIDGET) AS BOOLEAN", puffer::can_redo),
        befehl!("GTK4_TEXT_UNDO_CLEAR", "GTK4_TEXT_UNDO_CLEAR(widget: GTK4WIDGET)", puffer::undo_clear),
        befehl!("GTK4_TEXT_POS_AT", "GTK4_TEXT_POS_AT(widget: GTK4WIDGET, x: INTEGER = -1, y: INTEGER = -1) AS INTEGER", puffer::pos_at),
        befehl!("GTK4_TEXT_GET_MENU", "GTK4_TEXT_GET_MENU(widget: GTK4WIDGET) AS GTK4WIDGET", puffer::get_menu),
        befehl!("GTK4_TEXT_IMAGE_SET", "GTK4_TEXT_IMAGE_SET(widget: GTK4WIDGET, pos: INTEGER, path: STRING, width: INTEGER, height: INTEGER)", blattbild::set),
        befehl!("GTK4_TEXT_IMAGE_CLEAR", "GTK4_TEXT_IMAGE_CLEAR(widget: GTK4WIDGET)", blattbild::clear),
        befehl!("GTK4_TEXT_IMAGE_AT", "GTK4_TEXT_IMAGE_AT(widget: GTK4WIDGET, x: INTEGER = -1, y: INTEGER = -1) AS INTEGER", blattbild::at),
        befehl!("GTK4_SCROLL_TO", "GTK4_SCROLL_TO(widget: GTK4WIDGET)", ziehen::scroll_to),
        befehl!("GTK4_DRAG_SOURCE", "GTK4_DRAG_SOURCE(widget: GTK4WIDGET, text: STRING)", ziehen::drag_source),
        befehl!("GTK4_DROP_TARGET", "GTK4_DROP_TARGET(widget: GTK4WIDGET, tag)", ziehen::drop_target),
        befehl!("GTK4_DROP_SEND", "GTK4_DROP_SEND(widget: GTK4WIDGET, text: STRING, x: INTEGER = 0, y: INTEGER = 0)", ziehen::drop_send),
        befehl!("GTK4_DROP_FILES", "GTK4_DROP_FILES(widget: GTK4WIDGET, tag)", ziehen::drop_files),
        befehl!("GTK4_DROP_FILES_SEND", "GTK4_DROP_FILES_SEND(widget: GTK4WIDGET, files: ARRAY, x: INTEGER = 0, y: INTEGER = 0)", ziehen::drop_files_send),
        befehl!("GTK4_DROP_ACCEPTS", "GTK4_DROP_ACCEPTS(widget: GTK4WIDGET, kind: STRING) AS BOOLEAN", ziehen::drop_accepts),
        befehl!("GTK4_DRAG_GET_FILES", "GTK4_DRAG_GET_FILES() AS ARRAY OF STRING", ziehen::drag_get_files),
        befehl!("GTK4_DRAG_GET_TEXT$", "GTK4_DRAG_GET_TEXT$() AS STRING", ziehen::drag_get_text),
        befehl!("GTK4_DRAG_GET_X", "GTK4_DRAG_GET_X() AS INTEGER", ziehen::drag_get_x),
        befehl!("GTK4_DRAG_GET_Y", "GTK4_DRAG_GET_Y() AS INTEGER", ziehen::drag_get_y),
        befehl!("GTK4_MENU_CHECK", "GTK4_MENU_CHECK(menu: GTK4WIDGET, label: STRING, tag: STRING = \"\", shortcut: STRING = \"\", checked: BOOLEAN = FALSE) AS GTK4WIDGET", menu_check),
        befehl!("GTK4_WINDOW_SET_PARENT", "GTK4_WINDOW_SET_PARENT(window: GTK4WIDGET, parent = NIL, modal: BOOLEAN = FALSE)", fenster::set_parent),
        befehl!("GTK4_WINDOW_GET_PARENT", "GTK4_WINDOW_GET_PARENT(window: GTK4WIDGET) AS GTK4WIDGET", fenster::get_parent),
        befehl!("GTK4_WINDOW_SET_SIZE", "GTK4_WINDOW_SET_SIZE(window: GTK4WIDGET, width: INTEGER, height: INTEGER)", fenster::set_size),
        befehl!("GTK4_WINDOW_GET_WIDTH", "GTK4_WINDOW_GET_WIDTH(window: GTK4WIDGET) AS INTEGER", fenster::get_width),
        befehl!("GTK4_WINDOW_GET_HEIGHT", "GTK4_WINDOW_GET_HEIGHT(window: GTK4WIDGET) AS INTEGER", fenster::get_height),
        befehl!("GTK4_WINDOW_SET_MAXIMIZED", "GTK4_WINDOW_SET_MAXIMIZED(window: GTK4WIDGET, on: BOOLEAN)", fenster::set_maximized),
        befehl!("GTK4_WINDOW_GET_MAXIMIZED", "GTK4_WINDOW_GET_MAXIMIZED(window: GTK4WIDGET) AS BOOLEAN", fenster::get_maximized),
        befehl!("GTK4_WINDOW_SET_ICON", "GTK4_WINDOW_SET_ICON(window: GTK4WIDGET, icon: STRING)", fenster::set_icon),
        befehl!("GTK4_WINDOW_GET_ICON$", "GTK4_WINDOW_GET_ICON$(window: GTK4WIDGET) AS STRING", fenster::get_icon),
        befehl!("GTK4_NOTEBOOK_REMOVE", "GTK4_NOTEBOOK_REMOVE(notebook: GTK4WIDGET, page: INTEGER)", reiter::remove),
        befehl!("GTK4_NOTEBOOK_COUNT", "GTK4_NOTEBOOK_COUNT(notebook: GTK4WIDGET) AS INTEGER", reiter::count),
        befehl!("GTK4_NOTEBOOK_INDEX", "GTK4_NOTEBOOK_INDEX(notebook: GTK4WIDGET, child: GTK4WIDGET) AS INTEGER", reiter::index),
        befehl!("GTK4_NOTEBOOK_GET_PAGE", "GTK4_NOTEBOOK_GET_PAGE(notebook: GTK4WIDGET, page: INTEGER) AS GTK4WIDGET", reiter::get_page),
        befehl!("GTK4_NOTEBOOK_SET_LABEL", "GTK4_NOTEBOOK_SET_LABEL(notebook: GTK4WIDGET, page: INTEGER, label: STRING)", reiter::set_label),
        befehl!("GTK4_NOTEBOOK_GET_LABEL$", "GTK4_NOTEBOOK_GET_LABEL$(notebook: GTK4WIDGET, page: INTEGER) AS STRING", reiter::get_label),
        befehl!("GTK4_NOTEBOOK_SET_CLOSABLE", "GTK4_NOTEBOOK_SET_CLOSABLE(notebook: GTK4WIDGET, page: INTEGER, tag)", reiter::set_closable),
        befehl!("GTK4_NOTEBOOK_CLOSE_SEND", "GTK4_NOTEBOOK_CLOSE_SEND(notebook: GTK4WIDGET, page: INTEGER)", reiter::close_send),
        befehl!("GTK4_NOTEBOOK_GET_CLOSING", "GTK4_NOTEBOOK_GET_CLOSING() AS GTK4WIDGET", reiter::get_closing),
        befehl!("GTK4_NOTEBOOK_SET_REORDERABLE", "GTK4_NOTEBOOK_SET_REORDERABLE(notebook: GTK4WIDGET, on: BOOLEAN)", reiter::set_reorderable),
        befehl!("GTK4_NOTEBOOK_GET_REORDERABLE", "GTK4_NOTEBOOK_GET_REORDERABLE(notebook: GTK4WIDGET, page: INTEGER) AS BOOLEAN", reiter::get_reorderable),
        befehl!("GTK4_NOTEBOOK_MOVE", "GTK4_NOTEBOOK_MOVE(notebook: GTK4WIDGET, page: INTEGER, to: INTEGER)", reiter::move_page),
        befehl!("GTK4_SNAPSHOT", "GTK4_SNAPSHOT(widget: GTK4WIDGET, path: STRING)", zeichnen::snapshot),
        befehl!("GTK4_CANVAS", "GTK4_CANVAS() AS GTK4WIDGET", zeichnen::canvas),
        befehl!("GTK4_CANVAS_SAVE", "GTK4_CANVAS_SAVE(canvas: GTK4WIDGET, path: STRING, width: FLOAT, height: FLOAT, scale: FLOAT = 1.0)", zeichnen::save),
        befehl!("GTK4_REDRAW", "GTK4_REDRAW(widget: GTK4WIDGET)", zeichnen::redraw),
        befehl!("GTK4_SET_CURSOR", "GTK4_SET_CURSOR(widget: GTK4WIDGET, name: STRING)", zeichnen::set_cursor),
        befehl!("GTK4_GET_CURSOR$", "GTK4_GET_CURSOR$(widget: GTK4WIDGET) AS STRING", zeichnen::get_cursor),
        befehl!("GTK4_DRAW_SCALE", "GTK4_DRAW_SCALE(scale: FLOAT, x: FLOAT = 0.0, y: FLOAT = 0.0)", zeichnen::scale),
        befehl!("GTK4_DRAW_ROTATE", "GTK4_DRAW_ROTATE(degrees: FLOAT, x: FLOAT = 0.0, y: FLOAT = 0.0)", zeichnen::rotate),
        befehl!("GTK4_DRAW_LINE", "GTK4_DRAW_LINE(x1: FLOAT, y1: FLOAT, x2: FLOAT, y2: FLOAT, color: STRING, width: FLOAT = 1.0, dash: FLOAT = 0.0)", zeichnen::line),
        befehl!("GTK4_DRAW_CURVE", "GTK4_DRAW_CURVE(x1: FLOAT, y1: FLOAT, x2: FLOAT, y2: FLOAT, x3: FLOAT, y3: FLOAT, x4: FLOAT, y4: FLOAT, color: STRING, width: FLOAT = 1.0, dash: FLOAT = 0.0)", zeichnen::curve),
        befehl!("GTK4_DRAW_RECT", "GTK4_DRAW_RECT(x: FLOAT, y: FLOAT, width: FLOAT, height: FLOAT, color: STRING, radius: FLOAT = 0.0, line: FLOAT = 0.0)", zeichnen::rect),
        befehl!("GTK4_DRAW_CIRCLE", "GTK4_DRAW_CIRCLE(x: FLOAT, y: FLOAT, r: FLOAT, color: STRING, line: FLOAT = 0.0)", zeichnen::circle),
        befehl!("GTK4_DRAW_POLYGON", "GTK4_DRAW_POLYGON(points: ARRAY OF FLOAT, color: STRING, line: FLOAT = 0.0)", zeichnen::polygon),
        befehl!("GTK4_DRAW_TEXT", "GTK4_DRAW_TEXT(text: STRING, x: FLOAT, y: FLOAT, color: STRING, font: STRING = \"\", width: FLOAT = 0.0, align: STRING = \"left\", lines: INTEGER = 1)", zeichnen::text),
        befehl!("GTK4_DRAW_IMAGE", "GTK4_DRAW_IMAGE(path: STRING, x: FLOAT, y: FLOAT, width: FLOAT, height: FLOAT, radius: FLOAT = 0.0, opacity: FLOAT = 1.0)", zeichnen::image),
        befehl!("GTK4_DRAW_TEXT_WIDTH", "GTK4_DRAW_TEXT_WIDTH(text: STRING, font: STRING = \"\") AS FLOAT", zeichnen::text_width),
        befehl!("GTK4_EVENT_GET_X", "GTK4_EVENT_GET_X() AS FLOAT", zeichnen::event_x),
        befehl!("GTK4_EVENT_GET_Y", "GTK4_EVENT_GET_Y() AS FLOAT", zeichnen::event_y),
        befehl!("GTK4_EVENT_GET_BUTTON", "GTK4_EVENT_GET_BUTTON() AS INTEGER", zeichnen::event_button),
        befehl!("GTK4_EVENT_GET_CLICKS", "GTK4_EVENT_GET_CLICKS() AS INTEGER", zeichnen::event_clicks),
        befehl!("GTK4_EVENT_GET_SCROLL", "GTK4_EVENT_GET_SCROLL() AS FLOAT", zeichnen::event_scroll),
        befehl!("GTK4_EVENT_GET_KEY$", "GTK4_EVENT_GET_KEY$() AS STRING", zeichnen::event_key),
        befehl!("GTK4_EVENT_HAS", "GTK4_EVENT_HAS(key: STRING) AS BOOLEAN", zeichnen::event_has),
        befehl!("GTK4_EVENT_SEND", "GTK4_EVENT_SEND(widget: GTK4WIDGET, signal: STRING, x: FLOAT = 0.0, y: FLOAT = 0.0, button: INTEGER = 1, clicks: INTEGER = 1, keys: STRING = \"\") AS BOOLEAN", zeichnen::event_send),
        befehl!("GTK4_IMAGE_SET", "GTK4_IMAGE_SET(image: GTK4WIDGET, path, width: INTEGER = -1, height: INTEGER = -1)", bilder::image_set),
        befehl!("GTK4_IMAGE_GET_WIDTH", "GTK4_IMAGE_GET_WIDTH(image: GTK4WIDGET) AS INTEGER", bilder::get_width),
        befehl!("GTK4_IMAGE_GET_HEIGHT", "GTK4_IMAGE_GET_HEIGHT(image: GTK4WIDGET) AS INTEGER", bilder::get_height),
        befehl!("GTK4_TABLE", "GTK4_TABLE(columns: ARRAY, multiple: BOOLEAN = FALSE) AS GTK4WIDGET", tabelle::table),
        befehl!("GTK4_TABLE_ADD", "GTK4_TABLE_ADD(table: GTK4WIDGET, cells: ARRAY, parent: INTEGER = -1, id: INTEGER = -1) AS INTEGER", tabelle::add),
        befehl!("GTK4_TABLE_SET", "GTK4_TABLE_SET(table: GTK4WIDGET, row: INTEGER, column: INTEGER, text: STRING)", tabelle::set),
        befehl!("GTK4_TABLE_GET$", "GTK4_TABLE_GET$(table: GTK4WIDGET, row: INTEGER, column: INTEGER) AS STRING", tabelle::get),
        befehl!("GTK4_TABLE_REMOVE", "GTK4_TABLE_REMOVE(table: GTK4WIDGET, row: INTEGER)", tabelle::remove),
        befehl!("GTK4_TABLE_CLEAR", "GTK4_TABLE_CLEAR(table: GTK4WIDGET)", tabelle::clear),
        befehl!("GTK4_TABLE_ROWS", "GTK4_TABLE_ROWS(table: GTK4WIDGET, parent: INTEGER = -1) AS ARRAY OF INTEGER", tabelle::rows),
        befehl!("GTK4_TABLE_PARENT", "GTK4_TABLE_PARENT(table: GTK4WIDGET, row: INTEGER) AS INTEGER", tabelle::parent),
        befehl!("GTK4_TABLE_EXPAND", "GTK4_TABLE_EXPAND(table: GTK4WIDGET, row: INTEGER = -1, on: BOOLEAN = TRUE)", tabelle::expand),
        befehl!("GTK4_TABLE_IS_EXPANDED", "GTK4_TABLE_IS_EXPANDED(table: GTK4WIDGET, row: INTEGER) AS BOOLEAN", tabelle::is_expanded),
        befehl!("GTK4_TABLE_SELECT", "GTK4_TABLE_SELECT(table: GTK4WIDGET, row: INTEGER, on: BOOLEAN = TRUE)", tabelle::select),
        befehl!("GTK4_TABLE_SELECTION", "GTK4_TABLE_SELECTION(table: GTK4WIDGET) AS ARRAY OF INTEGER", tabelle::selection),
        befehl!("GTK4_TABLE_SORT", "GTK4_TABLE_SORT(table: GTK4WIDGET, column: INTEGER, descending: BOOLEAN = FALSE)", tabelle::sort),
        befehl!("GTK4_TABLE_EDITABLE", "GTK4_TABLE_EDITABLE(table: GTK4WIDGET, column: INTEGER, tag)", tabelle::editable),
        befehl!("GTK4_TABLE_EDIT_SEND", "GTK4_TABLE_EDIT_SEND(table: GTK4WIDGET, row: INTEGER, column: INTEGER, text: STRING)", tabelle::edit_send),
        befehl!("GTK4_TABLE_EDITED_ROW", "GTK4_TABLE_EDITED_ROW() AS INTEGER", tabelle::edited_row),
        befehl!("GTK4_TABLE_EDITED_COLUMN", "GTK4_TABLE_EDITED_COLUMN() AS INTEGER", tabelle::edited_column),
        befehl!("GTK4_CALENDAR", "GTK4_CALENDAR(date: STRING = \"\") AS GTK4WIDGET", kalender::calendar),
        befehl!("GTK4_CALENDAR_MARK", "GTK4_CALENDAR_MARK(calendar: GTK4WIDGET, day: INTEGER, on: BOOLEAN = TRUE)", kalender::mark),
        befehl!("GTK4_CALENDAR_IS_MARKED", "GTK4_CALENDAR_IS_MARKED(calendar: GTK4WIDGET, day: INTEGER) AS BOOLEAN", kalender::is_marked),
        befehl!("GTK4_DIALOG", "GTK4_DIALOG(parent: GTK4WIDGET, title: STRING, buttons: ARRAY, width: INTEGER = -1, height: INTEGER = -1) AS GTK4WIDGET", dialog::dialog),
        befehl!("GTK4_DIALOG_RUN", "GTK4_DIALOG_RUN(dialog: GTK4WIDGET) AS INTEGER", dialog::run),
        befehl!("GTK4_DIALOG_RESPOND", "GTK4_DIALOG_RESPOND(dialog: GTK4WIDGET, index: INTEGER)", dialog::respond),
        befehl!("GTK4_DIALOG_RUNNING", "GTK4_DIALOG_RUNNING() AS GTK4WIDGET", dialog::running),
        befehl!("GTK4_INPUT$", "GTK4_INPUT$(parent: GTK4WIDGET, text: STRING, value: STRING = \"\", title: STRING = \"\") AS STRING", dialog::input),
        befehl!("GTK4_DROPDOWN_ENTRY", "GTK4_DROPDOWN_ENTRY(items: ARRAY, text: STRING = \"\") AS GTK4WIDGET", vorschlag::dropdown_entry),
        befehl!("GTK4_ENTRY_COMPLETION", "GTK4_ENTRY_COMPLETION(entry: GTK4WIDGET, items: ARRAY, anywhere: BOOLEAN = FALSE)", vorschlag::completion),
        befehl!("GTK4_ENTRY_SUGGESTIONS", "GTK4_ENTRY_SUGGESTIONS(entry: GTK4WIDGET) AS ARRAY OF STRING", vorschlag::suggestions),
        befehl!("GTK4_COLOR_BUTTON", "GTK4_COLOR_BUTTON(color: STRING = \"#000000\") AS GTK4WIDGET", wahl::color_button),
        befehl!("GTK4_FONT_BUTTON", "GTK4_FONT_BUTTON(font: STRING = \"Sans 12\") AS GTK4WIDGET", wahl::font_button),
        befehl!("GTK4_COLOR_CHOOSE$", "GTK4_COLOR_CHOOSE$(parent: GTK4WIDGET, color: STRING = \"\", title: STRING = \"\") AS STRING", wahl::color_choose),
        befehl!("GTK4_FONT_CHOOSE$", "GTK4_FONT_CHOOSE$(parent: GTK4WIDGET, font: STRING = \"\", title: STRING = \"\") AS STRING", wahl::font_choose),
        befehl!("GTK4_MENUBAR", "GTK4_MENUBAR(window: GTK4WIDGET) AS GTK4WIDGET", menubar),
        befehl!("GTK4_MENU", "GTK4_MENU(parent: GTK4WIDGET, label: STRING) AS GTK4WIDGET", menu),
        befehl!("GTK4_MENU_ITEM", "GTK4_MENU_ITEM(menu: GTK4WIDGET, label: STRING, tag: STRING = \"\", shortcut: STRING = \"\", position: INTEGER = -1) AS GTK4WIDGET", menu_item),
        befehl!("GTK4_SET_TEXT", "GTK4_SET_TEXT(widget: GTK4WIDGET, text: STRING)", set_text),
        befehl!("GTK4_GET_TEXT$", "GTK4_GET_TEXT$(widget: GTK4WIDGET) AS STRING", get_text),
        befehl!("GTK4_SET_VALUE", "GTK4_SET_VALUE(widget: GTK4WIDGET, value: FLOAT)", set_value),
        befehl!("GTK4_GET_VALUE", "GTK4_GET_VALUE(widget: GTK4WIDGET) AS FLOAT", get_value),
        befehl!("GTK4_SET_CHECKED", "GTK4_SET_CHECKED(widget: GTK4WIDGET, checked: BOOLEAN)", set_checked),
        befehl!("GTK4_GET_CHECKED", "GTK4_GET_CHECKED(widget: GTK4WIDGET) AS BOOLEAN", get_checked),
        befehl!("GTK4_SET_SELECTED", "GTK4_SET_SELECTED(widget: GTK4WIDGET, index: INTEGER)", set_selected),
        befehl!("GTK4_GET_SELECTED", "GTK4_GET_SELECTED(widget: GTK4WIDGET) AS INTEGER", get_selected),
        befehl!("GTK4_SET_PROPERTY", "GTK4_SET_PROPERTY(widget: GTK4WIDGET, name: STRING, value)", set_property),
        befehl!("GTK4_GET_PROPERTY$", "GTK4_GET_PROPERTY$(widget: GTK4WIDGET, name: STRING) AS STRING", get_property_text),
        befehl!("GTK4_GET_PROPERTY_INT", "GTK4_GET_PROPERTY_INT(widget: GTK4WIDGET, name: STRING) AS INTEGER", get_property_int),
        befehl!("GTK4_GET_PROPERTY_FLOAT", "GTK4_GET_PROPERTY_FLOAT(widget: GTK4WIDGET, name: STRING) AS FLOAT", get_property_float),
        befehl!("GTK4_GET_PROPERTY_BOOL", "GTK4_GET_PROPERTY_BOOL(widget: GTK4WIDGET, name: STRING) AS BOOLEAN", get_property_bool),
        befehl!("GTK4_CSS", "GTK4_CSS(css: STRING, name: STRING = \"\")", css),
        befehl!("GTK4_ADD_CLASS", "GTK4_ADD_CLASS(widget: GTK4WIDGET, class: STRING)", add_class),
        befehl!("GTK4_REMOVE_CLASS", "GTK4_REMOVE_CLASS(widget: GTK4WIDGET, class: STRING)", remove_class),
        befehl!("GTK4_BUILDER", "GTK4_BUILDER(source: STRING) AS GTK4BUILDER", builder),
        befehl!("GTK4_BUILDER_GET", "GTK4_BUILDER_GET(builder: GTK4BUILDER, id: STRING) AS GTK4WIDGET", builder_get),
        befehl!("GTK4_BUILDER_FREE", "GTK4_BUILDER_FREE(builder: GTK4BUILDER)", builder_free),
        befehl!("GTK4_MESSAGE", "GTK4_MESSAGE(parent: GTK4WIDGET, text: STRING, tag: STRING, buttons: STRING = \"OK\")", message),
        befehl!("GTK4_MESSAGE$", "GTK4_MESSAGE$(parent: GTK4WIDGET, text: STRING, buttons: STRING = \"OK\", timeout_ms: INTEGER = 0) AS STRING", message_wartend),
        befehl!("GTK4_FILE_OPEN", "GTK4_FILE_OPEN(parent: GTK4WIDGET, tag: STRING, title: STRING = \"\", filter: STRING = \"\", folder: STRING = \"\")", file_open),
        befehl!("GTK4_FILE_OPEN$", "GTK4_FILE_OPEN$(parent: GTK4WIDGET, title: STRING = \"\", filter: STRING = \"\", timeout_ms: INTEGER = 0, folder: STRING = \"\") AS STRING", file_open_wartend),
        befehl!("GTK4_FILES_OPEN", "GTK4_FILES_OPEN(parent: GTK4WIDGET, title: STRING = \"\", filter: STRING = \"\", folder: STRING = \"\", timeout_ms: INTEGER = 0) AS ARRAY OF STRING", files_open),
        befehl!("GTK4_FOLDER_OPEN$", "GTK4_FOLDER_OPEN$(parent: GTK4WIDGET, title: STRING = \"\", folder: STRING = \"\", timeout_ms: INTEGER = 0) AS STRING", folder_open),
        befehl!("GTK4_FILE_SAVE", "GTK4_FILE_SAVE(parent: GTK4WIDGET, tag: STRING, title: STRING = \"\", name: STRING = \"\", filter: STRING = \"\", folder: STRING = \"\")", file_save),
        befehl!("GTK4_FILE_SAVE$", "GTK4_FILE_SAVE$(parent: GTK4WIDGET, title: STRING = \"\", name: STRING = \"\", filter: STRING = \"\", timeout_ms: INTEGER = 0, folder: STRING = \"\") AS STRING", file_save_wartend),
        befehl!("GTK4_RESULT$", "GTK4_RESULT$(tag: STRING) AS STRING", result),
        befehl!("GTK4_DIALOG_CANCEL", "GTK4_DIALOG_CANCEL(tag: STRING = \"\") AS INTEGER", dialog_cancel),
    ],
    arten: [art!("GTK4WIDGET", "GTK4_FREE", Widget), art!("GTK4BUILDER", "GTK4_BUILDER_FREE", Builder)],
    abi: 3);

// Befehle, in denen GTK ein Signal ausloesen kann -- und damit eine Funktion
// rufen, die GTK4_CONNECT/GTK4_TIMEOUT haelt (wie in ../gtk).
ruft_code![
    "GTK4_MAIN", "GTK4_QUIT", "GTK4_ITERATE", "GTK4_SHOW", "GTK4_FREE", "GTK4_NOTEBOOK_ADD", "GTK4_ADD", "GTK4_ATTACH",
    "GTK4_BUTTON_CLICK", "GTK4_DROPDOWN_ADD", "GTK4_DROPDOWN_CLEAR", "GTK4_MENU", "GTK4_MENU_ITEM", "GTK4_SET_TEXT",
    "GTK4_SET_VALUE", "GTK4_SET_CHECKED", "GTK4_SET_SELECTED", "GTK4_SET_PROPERTY", "GTK4_CSS", "GTK4_ADD_CLASS",
    "GTK4_REMOVE_CLASS", "GTK4_BUILDER_FREE", "GTK4_MESSAGE", "GTK4_MESSAGE$", "GTK4_FILE_OPEN", "GTK4_FILE_OPEN$", "GTK4_FILES_OPEN", "GTK4_FOLDER_OPEN$",
    "GTK4_FILE_SAVE", "GTK4_FILE_SAVE$", "GTK4_DIALOG_CANCEL", "GTK4_RADIO", "GTK4_STACK_ADD",
    "GTK4_LISTBOX_CLEAR", "GTK4_HEADERBAR_ADD", "GTK4_MENU_CHECK", "GTK4_SET_SETTING", "GTK4_WINDOW_SET_FULLSCREEN",
    "GTK4_WINDOW_SET_PARENT", "GTK4_WINDOW_SET_SIZE", "GTK4_WINDOW_SET_MAXIMIZED", "GTK4_WINDOW_SET_ICON",
    "GTK4_NOTEBOOK_REMOVE", "GTK4_NOTEBOOK_SET_LABEL", "GTK4_NOTEBOOK_SET_CLOSABLE", "GTK4_NOTEBOOK_CLOSE_SEND",
    "GTK4_NOTEBOOK_SET_REORDERABLE", "GTK4_NOTEBOOK_MOVE", "GTK4_SNAPSHOT", "GTK4_CANVAS_SAVE", "GTK4_EVENT_SEND", "GTK4_SHORTCUT_SEND",
    "GTK4_TEXT_IMAGE_SET", "GTK4_TEXT_IMAGE_CLEAR", "GTK4_DRAG_SOURCE", "GTK4_DROP_TARGET", "GTK4_DROP_FILES",
    "GTK4_TEXT_SET_CURSOR", "GTK4_TEXT_SELECT", "GTK4_TEXT_INSERT", "GTK4_TEXT_REPLACE", "GTK4_TEXT_SCROLL_TO",
    "GTK4_TEXT_TAG_SET", "GTK4_TEXT_TAG_APPLY", "GTK4_TEXT_TAG_REMOVE", "GTK4_TEXT_UNDO", "GTK4_TEXT_REDO",
    "GTK4_TABLE_ADD", "GTK4_TABLE_SET", "GTK4_TABLE_REMOVE", "GTK4_TABLE_CLEAR", "GTK4_TABLE_EXPAND", "GTK4_TABLE_SELECT",
    "GTK4_TABLE_SORT", "GTK4_TABLE_EDIT_SEND", "GTK4_CALENDAR", "GTK4_DIALOG_RUN", "GTK4_DIALOG_RESPOND", "GTK4_INPUT$", "GTK4_COLOR_CHOOSE$", "GTK4_FONT_CHOOSE$",
];

doku!(
    befehle: [
        ("GTK4_INIT", "laedt GTK 4; FALSE, wenn es keinen Bildschirm gibt", "loads GTK 4; FALSE if there is no display"),
        ("GTK4_VERSION$", "die Fassung von GTK, etwa \"4.14.5\"", "the GTK version, such as \"4.14.5\""),
        ("GTK4_MAIN", "die Schleife von GTK; jedes Signal ruft handler(tag$, signal$), das letzte Fenster beendet sie", "GTK's main loop; each signal calls handler(tag$, signal$), closing the last window ends it"),
        ("GTK4_QUIT", "beendet GTK4_MAIN", "ends GTK4_MAIN"),
        ("GTK4_ITERATE", "arbeitet ab, was ansteht; Signale werden Ereignisse (MODULE_EVENT_NEXT(\"gtk4\"))", "processes what is pending; signals become events (MODULE_EVENT_NEXT(\"gtk4\"))"),
        ("GTK4_WINDOW_COUNT", "wie viele Fenster offen sind", "how many windows are open"),
        ("GTK4_TIMEOUT", "nach ms Millisekunden einmal das Signal \"timeout\" mit dem Kennwort -- oder ruft die Funktion tag()", "after ms milliseconds, the signal \"timeout\" with the tag, once -- or calls the function tag()"),
        ("GTK4_CONNECT", "verbindet ein Signal (\"clicked\", \"changed\", \"notify::label\" ...) mit einem Kennwort oder einer Funktion tag(widget), die das Signal ruft; TRUE aus ihr ist die Antwort an GTK", "connects a signal (\"clicked\", \"changed\", \"notify::label\" ...) to a tag or to a function tag(widget) that the signal calls; TRUE from it is the answer to GTK"),
        ("GTK4_SHOW", "zeigt das Fenster (oder ein verborgenes Widget)", "shows the window (or a hidden widget)"),
        ("GTK4_FREE", "schliesst das Fenster oder nimmt das Widget aus seinem Behaelter und gibt das Handle frei", "closes the window or removes the widget from its container and frees the handle"),
        ("GTK4_GET_TYPE$", "der GTK-Typ, etwa \"GtkButton\"", "the GTK type, such as \"GtkButton\""),
        ("GTK4_GET_WIDTH", "die Breite, die GTK dem Widget gegeben hat", "the width GTK allocated to the widget"),
        ("GTK4_GET_HEIGHT", "die Hoehe, die GTK dem Widget gegeben hat", "the height GTK allocated to the widget"),
        ("GTK4_RENDERER$", "womit GTK das Fenster zeichnet (GskGLRenderer, GskCairoRenderer ...)", "what GTK draws the window with (GskGLRenderer, GskCairoRenderer ...)"),
        ("GTK4_WINDOW", "ein Fenster", "a window"),
        ("GTK4_BOX", "eine Kiste: Kinder unter- oder nebeneinander", "a box: children stacked or side by side"),
        ("GTK4_GRID", "ein Raster: Kinder nach Spalte und Zeile (GTK4_ATTACH)", "a grid: children by column and row (GTK4_ATTACH)"),
        ("GTK4_NOTEBOOK", "ein Reiterwerk (GTK4_NOTEBOOK_ADD)", "a notebook with tabs (GTK4_NOTEBOOK_ADD)"),
        ("GTK4_NOTEBOOK_ADD", "eine Seite mit Beschriftung; liefert ihre Stelle", "adds a page with a label; returns its index"),
        ("GTK4_SCROLLED", "ein Rollbereich fuer ein grosses Kind", "a scrolled area for a large child"),
        ("GTK4_FRAME", "ein Rahmen mit Beschriftung", "a frame with a label"),
        ("GTK4_ADD", "ein Kind in eine Kiste, ein Fenster (mit 10 Punkten Rand), einen Rahmen oder Rollbereich; expand: es waechst mit", "adds a child to a box, window (with a 10 pixel margin), frame or scrolled area; expand: it grows"),
        ("GTK4_ATTACH", "ein Kind ins Raster an Spalte, Zeile", "attaches a child to the grid at column, row"),
        ("GTK4_BUTTON", "ein Knopf (\"_Speichern\": Alt+S), wahlweise mit Sinnbild (\"document-save-symbolic\"); ohne Beschriftung nur das Sinnbild", "a button (\"_Save\": Alt+S), optionally with an icon (\"document-save-symbolic\"); without a label just the icon"),
        ("GTK4_BUTTON_CLICK", "drueckt den Knopf (\"clicked\"), schaltet ein Kaestchen um oder loest einen Menuepunkt aus", "clicks the button (\"clicked\"), toggles a check box or activates a menu item"),
        ("GTK4_LABEL", "eine Beschriftung", "a label"),
        ("GTK4_ENTRY", "ein Eingabefeld (\"changed\", \"activate\")", "a text entry (\"changed\", \"activate\")"),
        ("GTK4_CHECKBOX", "ein Kaestchen (\"toggled\")", "a check box (\"toggled\")"),
        ("GTK4_RADIO", "ein Radioknopf; ohne group der erste einer neuen Gruppe (gewaehlt), sonst kommt er in die Gruppe des Knopfs group. \"toggled\" kommt beim alten und beim neuen; GTK4_GET_SELECTED/GTK4_SET_SELECTED an irgendeinem Knopf meinen die Gruppe", "a radio button; without group the first of a new group (selected), otherwise it joins the group of the button group. \"toggled\" comes for the old and the new one; GTK4_GET_SELECTED/GTK4_SET_SELECTED on any button mean the group"),
        ("GTK4_EXPANDER", "ein Behaelter mit Kopfzeile, der sein Kind auf- und zuklappt; offen = GTK4_SET_CHECKED/GET_CHECKED, die Kopfzeile GTK4_SET_TEXT; Signal \"notify::expanded\"", "a container with a heading that folds its child open and shut; open = GTK4_SET_CHECKED/GET_CHECKED, the heading GTK4_SET_TEXT; signal \"notify::expanded\""),
        ("GTK4_SWITCH", "ein Schalter an/aus (GTK4_SET_CHECKED/GET_CHECKED); Signal \"notify::active\"", "an on/off switch (GTK4_SET_CHECKED/GET_CHECKED); signal \"notify::active\""),
        ("GTK4_SPINNER", "ein Ladekringel; GTK4_SET_CHECKED laesst ihn drehen oder anhalten", "a busy spinner; GTK4_SET_CHECKED starts or stops it"),
        ("GTK4_PROGRESS_PULSE", "laesst einen Fortschrittsbalken einen Schritt pulsieren -- wenn unbekannt ist, wie lange es dauert; GTK4_GET_VALUE liefert dann -1, bis GTK4_SET_VALUE wieder einen Anteil setzt", "moves a progress bar one pulse step -- when nobody knows how long it takes; GTK4_GET_VALUE gives -1 until GTK4_SET_VALUE sets a fraction again"),
        ("GTK4_STACK", "ein Stapel: immer nur eine Seite sichtbar, gewechselt mit GTK4_SET_TEXT (Name), GTK4_SET_SELECTED (Stelle) oder einem GTK4_STACK_SWITCHER", "a stack: one page visible at a time, switched with GTK4_SET_TEXT (name), GTK4_SET_SELECTED (position) or a GTK4_STACK_SWITCHER"),
        ("GTK4_STACK_ADD", "legt eine Seite in den Stapel; title steht auf dem Umschalter (sonst der Name); liefert ihre Stelle", "puts a page into the stack; title shows on the switcher (otherwise the name); returns its position"),
        ("GTK4_STACK_SWITCHER", "eine Knopfreihe, die die Seiten eines Stapels umschaltet", "a row of buttons that switches the pages of a stack"),
        ("GTK4_DROPDOWN", "eine Klappliste mit den Eintraegen (\"changed\")", "a drop-down with the items (\"changed\")"),
        ("GTK4_DROPDOWN_ADD", "haengt einen Eintrag an", "appends an item"),
        ("GTK4_DROPDOWN_CLEAR", "leert die Klappliste", "removes all items"),
        ("GTK4_TEXTAREA", "ein Textbereich mit mehreren Zeilen (\"changed\")", "a multi-line text area (\"changed\")"),
        ("GTK4_SLIDER", "ein Regler (\"value-changed\")", "a slider (\"value-changed\")"),
        ("GTK4_SPINBUTTON", "ein Drehfeld fuer Zahlen (\"value-changed\")", "a spin button for numbers (\"value-changed\")"),
        ("GTK4_PROGRESS", "ein Fortschrittsbalken (GTK4_SET_VALUE 0..1)", "a progress bar (GTK4_SET_VALUE 0..1)"),
        ("GTK4_IMAGE", "ein Bild aus einer Datei oder einem IMAGE des Programms; width/height -1 = nach dem Seitenverhaeltnis (beide -1: eigene Groesse)", "an image from a file or from an IMAGE of the program; width/height -1 = by the aspect ratio (both -1: its own size)"),
        ("GTK4_SEPARATOR", "eine Trennlinie", "a separator line"),
        ("GTK4_TOGGLE_BUTTON", "ein Umschaltknopf (\"toggled\"), mit Sinnbild wie GTK4_BUTTON; GTK4_GET_CHECKED/GTK4_SET_CHECKED", "a toggle button (\"toggled\"), with an icon like GTK4_BUTTON; GTK4_GET_CHECKED/GTK4_SET_CHECKED"),
        ("GTK4_ICON", "ein Sinnbild aus dem Thema in size Punkten", "an icon from the theme, size pixels"),
        ("GTK4_ICON_PATH_ADD", "ein Ordner mit eigenen Sinnbildern (Aufbau wie hicolor/scalable/actions)", "a folder with icons of your own (laid out like hicolor/scalable/actions)"),
        ("GTK4_LISTBOX", "eine Liste: Kinder mit GTK4_ADD, Auswahl mit GTK4_GET_SELECTED (\"row-selected\", \"row-activated\")", "a list: children with GTK4_ADD, selection with GTK4_GET_SELECTED (\"row-selected\", \"row-activated\")"),
        ("GTK4_LISTBOX_CLEAR", "leert die Liste", "removes all rows"),
        ("GTK4_HEADERBAR", "eine Kopfleiste statt der Titelleiste des Fensters, mit Titel und Untertitel (GTK4_SET_TEXT setzt den Titel)", "a header bar in place of the window's title bar, with title and subtitle (GTK4_SET_TEXT sets the title)"),
        ("GTK4_HEADERBAR_ADD", "ein Kind in die Kopfleiste, links oder mit end rechts", "adds a child to the header bar, on the left or with end on the right"),
        ("GTK4_MENU_BUTTON", "ein Knopf mit Sinnbild, der ein Menue aufklappt (GTK4_MENU(knopf, \"\"))", "a button with an icon that pops up a menu (GTK4_MENU(button, \"\"))"),
        ("GTK4_PANED", "zwei Flaechen mit verschiebbarem Teiler (zwei GTK4_ADD, Eigenschaft \"position\")", "two panes with a movable divider (two GTK4_ADD, property \"position\")"),
        ("GTK4_REVEALER", "blendet sein Kind ein und aus (Eigenschaft \"reveal-child\", \"transition-type\")", "shows and hides its child with a transition (property \"reveal-child\", \"transition-type\")"),
        ("GTK4_WINDOW_SET_FULLSCREEN", "Vollbild an oder aus", "turns full screen on or off"),
        ("GTK4_SET_SETTING", "setzt eine Einstellung von GTK (\"gtk-application-prefer-dark-theme\", \"gtk-theme-name\" ...)", "sets a GTK setting (\"gtk-application-prefer-dark-theme\", \"gtk-theme-name\" ...)"),
        ("GTK4_GET_SETTING$", "eine Einstellung von GTK als Text", "a GTK setting as text"),
        ("GTK4_MENU_CHECK", "ein Menuepunkt mit Haekchen; jeder Wechsel meldet \"activate\", der Stand kommt aus GTK4_GET_CHECKED", "a menu item with a check mark; every change raises \"activate\", read the state with GTK4_GET_CHECKED"),
        ("GTK4_WINDOW_SET_PARENT", "stellt das Fenster ueber parent (immer davor, geht mit ihm zu); modal sperrt parent solange; NIL = frei", "puts the window above parent (always in front, closes with it); modal blocks parent meanwhile; NIL = free again"),
        ("GTK4_WINDOW_GET_PARENT", "das Fenster darunter, sonst NIL", "the window below, otherwise NIL"),
        ("GTK4_WINDOW_SET_SIZE", "die Groesse des Fensters (seine Vorgabegroesse, die GTK 4 beim Ziehen nachfuehrt)", "the size of the window (its default size, which GTK 4 follows when the user resizes it)"),
        ("GTK4_WINDOW_GET_WIDTH", "die Breite, wie GTK4_WINDOW_SET_SIZE sie nimmt -- zum Merken bis zum naechsten Start", "the width as GTK4_WINDOW_SET_SIZE takes it -- to remember until the next start"),
        ("GTK4_WINDOW_GET_HEIGHT", "die Hoehe, wie GTK4_WINDOW_SET_SIZE sie nimmt", "the height as GTK4_WINDOW_SET_SIZE takes it"),
        ("GTK4_WINDOW_SET_MAXIMIZED", "maximiert das Fenster oder stellt es wieder her (die Fensterverwaltung tut es, nicht sofort)", "maximizes or restores the window (the window manager does it, not at once)"),
        ("GTK4_WINDOW_GET_MAXIMIZED", "ist das Fenster maximiert?", "is the window maximized?"),
        ("GTK4_WINDOW_SET_ICON", "das Symbol des Fensters: eine Bilddatei (ihr Ordner kommt in die Suche nach Sinnbildern) oder der Name eines Sinnbilds (\"text-editor\"); \"\" = keins", "the window icon: an image file (its folder joins the icon search path) or the name of an icon (\"text-editor\"); \"\" = none"),
        ("GTK4_WINDOW_GET_ICON$", "was GTK4_WINDOW_SET_ICON gesetzt hat; \"\" = keins", "what GTK4_WINDOW_SET_ICON set; \"\" = none"),
        ("GTK4_NOTEBOOK_REMOVE", "nimmt eine Seite weg (das Kind bleibt als Handle erhalten); die folgenden ruecken nach", "removes a page (the child stays a valid handle); the following pages move up"),
        ("GTK4_NOTEBOOK_COUNT", "wie viele Seiten es gibt", "how many pages there are"),
        ("GTK4_NOTEBOOK_INDEX", "wo das Kind gerade steht (ab 0), -1 = nicht in diesem Reiterwerk", "where the child is now (from 0), -1 = not in this notebook"),
        ("GTK4_NOTEBOOK_GET_PAGE", "das Kind der Seite", "the child of the page"),
        ("GTK4_NOTEBOOK_SET_LABEL", "benennt den Reiter einer Seite um", "renames the tab of a page"),
        ("GTK4_NOTEBOOK_GET_LABEL$", "die Beschriftung des Reiters", "the label of the tab"),
        ("GTK4_NOTEBOOK_SET_CLOSABLE", "ein Knopf zum Schliessen im Reiter: er meldet \"close\" mit dem Kennwort oder ruft tag(kind) -- weg nimmt die Seite erst GTK4_NOTEBOOK_REMOVE; \"\" = kein Knopf mehr", "a close button in the tab: it reports \"close\" with the tag or calls tag(child) -- the page goes only with GTK4_NOTEBOOK_REMOVE; \"\" = no button any more"),
        ("GTK4_NOTEBOOK_CLOSE_SEND", "drueckt den Knopf zum Schliessen (fuer Tests)", "presses the close button (for tests)"),
        ("GTK4_NOTEBOOK_GET_CLOSING", "das Kind der Seite, deren Knopf zum Schliessen zuletzt gedrueckt wurde, sonst NIL", "the child of the page whose close button was pressed last, otherwise NIL"),
        ("GTK4_NOTEBOOK_SET_REORDERABLE", "laesst die Reiter mit der Maus umordnen (alle, auch spaetere); Signal \"page-reordered\"", "lets the user reorder the tabs with the mouse (all, later ones too); signal \"page-reordered\""),
        ("GTK4_NOTEBOOK_GET_REORDERABLE", "laesst sich der Reiter dieser Seite mit der Maus verschieben?", "can the tab of this page be moved with the mouse?"),
        ("GTK4_NOTEBOOK_MOVE", "stellt eine Seite an die Stelle to (-1 = ans Ende)", "moves a page to position to (-1 = to the end)"),
        ("GTK4_SNAPSHOT", "speichert, was ein Widget gerade zeigt, als PNG", "saves what a widget currently shows as a PNG"),
        ("GTK4_CANVAS", "eine Flaeche, die das Programm selbst zeichnet: GTK4_CONNECT(canvas, \"draw\", funktion) -- in GTK 4 genau eine, eine zweite ersetzt sie --, darin GTK4_DRAW_...; sie meldet auch Maus, Rad und Tasten", "an area the program draws itself: GTK4_CONNECT(canvas, \"draw\", function) -- in GTK 4 exactly one, a second replaces it --, in it GTK4_DRAW_...; it also reports mouse, wheel and keys"),
        ("GTK4_CANVAS_SAVE", "laesst die Funktion an \"draw\" in eine Datei zeichnen (.png, .pdf, .svg), width x height gross und scale mal so fein", "lets the \"draw\" function draw into a file (.png, .pdf, .svg), width x height in size, scale times as fine"),
        ("GTK4_REDRAW", "laesst das Widget neu zeichnen, sobald GTK dazu kommt", "has the widget drawn again as soon as GTK gets to it"),
        ("GTK4_SET_CURSOR", "der Mauszeiger ueber dem Widget (\"pointer\", \"grab\", \"crosshair\" ...); \"\" = der uebliche", "the mouse pointer over the widget (\"pointer\", \"grab\", \"crosshair\" ...); \"\" = the usual one"),
        ("GTK4_GET_CURSOR$", "der Name des Mauszeigers ueber dem Widget, \"\" = der uebliche", "the name of the mouse pointer over the widget, \"\" = the usual one"),
        ("GTK4_DRAW_SCALE", "ab hier liegt der Nullpunkt bei x, y, und alles ist scale mal so gross, bis die Funktion fertig ist", "from here the origin is at x, y and everything is scale times as large, until the function is done"),
        ("GTK4_DRAW_ROTATE", "ab hier ist alles um degrees Grad im Uhrzeigersinn gedreht, um den Punkt x, y; ein zweites Mal dreht weiter, mit -degrees wieder zurueck", "from here everything is turned degrees clockwise around the point x, y; a second call turns further, -degrees turns back"),
        ("GTK4_DRAW_LINE", "eine Linie; dash > 0 strichelt sie", "a line; dash > 0 dashes it"),
        ("GTK4_DRAW_CURVE", "eine Bezierkurve von x1, y1 nach x4, y4; die beiden Punkte dazwischen ziehen an ihr", "a Bezier curve from x1, y1 to x4, y4; the two points between pull at it"),
        ("GTK4_DRAW_RECT", "ein Rechteck, mit radius rund an den Ecken; line > 0 = nur der Rand, so breit", "a rectangle, rounded with radius; line > 0 = only the outline, that wide"),
        ("GTK4_DRAW_CIRCLE", "ein Kreis; line > 0 = nur der Rand", "a circle; line > 0 = only the outline"),
        ("GTK4_DRAW_POLYGON", "ein Vieleck aus points = x, y, x, y ...; line > 0 = nur der Rand", "a polygon from points = x, y, x, y ...; line > 0 = only the outline"),
        ("GTK4_DRAW_TEXT", "ein Text, x, y = oben links; font wie \"Sans Bold 12px\". Mit width steht er darin links, mittig oder rechts und endet nach lines Zeilen mit drei Punkten; ohne liegt x an seiner Kante oder Mitte", "a text, x, y = top left; font such as \"Sans Bold 12px\". With width it is placed in it left, center or right and ends in an ellipsis after lines lines; without, x is its edge or centre"),
        ("GTK4_DRAW_IMAGE", "ein Bild aus einer Datei, so vergroessert, dass es das Rechteck fuellt (was uebersteht, faellt weg); radius rundet die Ecken -- die halbe Breite macht einen Kreis --, opacity < 1 laesst den Grund durchscheinen", "a picture from a file, scaled to fill the rectangle (what sticks out is cut off); radius rounds the corners -- half the width makes a circle --, opacity < 1 lets the background show through"),
        ("GTK4_DRAW_TEXT_WIDTH", "wie breit ein Text in dieser Schrift wird, auch ausserhalb von \"draw\"", "how wide a text gets in that font, also outside \"draw\""),
        ("GTK4_EVENT_GET_X", "wo im Widget das Ereignis geschah, von links; nur in einer Funktion an \"button-press-event\", \"motion-notify-event\" ...", "where in the widget the event happened, from the left; only in a function on \"button-press-event\", \"motion-notify-event\" ..."),
        ("GTK4_EVENT_GET_Y", "dasselbe von oben", "the same from the top"),
        ("GTK4_EVENT_GET_BUTTON", "der Mausknopf: 1 links, 2 Mitte, 3 rechts; beim Bewegen der gehaltene, 0 = keiner", "the mouse button: 1 left, 2 middle, 3 right; while moving the one held, 0 = none"),
        ("GTK4_EVENT_GET_CLICKS", "1 = ein Klick, 2 = der zweite eines Doppelklicks, 3 = der dritte", "1 = a click, 2 = the second of a double click, 3 = the third"),
        ("GTK4_EVENT_GET_SCROLL", "wie weit das Rad drehte: 1 = ein Schritt nach unten, -1 nach oben", "how far the wheel turned: 1 = one step down, -1 up"),
        ("GTK4_EVENT_GET_KEY$", "die Taste mit ihrem GDK-Namen (\"a\", \"Delete\", \"Left\", \"plus\" ...)", "the key by its GDK name (\"a\", \"Delete\", \"Left\", \"plus\" ...)"),
        ("GTK4_EVENT_HAS", "ob beim Ereignis \"ctrl\", \"shift\" oder \"alt\" gehalten war", "whether \"ctrl\", \"shift\" or \"alt\" was held during the event"),
        ("GTK4_EVENT_SEND", "schickt dem Widget ein Ereignis, als kaeme es von Maus oder Tastatur; TRUE, wenn es jemand nahm. keys wie \"<Control>z\"; beim Rad ist button 1 = nach unten, -1 = nach oben, beim Bewegen der gehaltene Knopf", "sends the widget an event as if it came from mouse or keyboard; TRUE if something took it. keys such as \"<Control>z\"; for the wheel button 1 = down, -1 = up, for moving it is the button held"),
        ("GTK4_IMAGE_SET", "zeigt im Bild ein anderes (Datei oder IMAGE), in der Groesse wie bei GTK4_IMAGE", "shows another picture in the image (file or IMAGE), sized as with GTK4_IMAGE"),
        ("GTK4_IMAGE_GET_WIDTH", "wie breit das gezeigte Bild ist (bei einem Sinnbild seine Punktgroesse)", "how wide the shown picture is (for an icon its pixel size)"),
        ("GTK4_IMAGE_GET_HEIGHT", "wie hoch das gezeigte Bild ist (bei einem Sinnbild seine Punktgroesse)", "how high the shown picture is (for an icon its pixel size)"),
        ("GTK4_TABLE", "eine Tabelle mit den Spaltenkoepfen columns, auch ein Baum (GtkTreeView); Zeilen tragen eine feste Nummer. Klick auf einen Kopf sortiert, natuerlich (2 vor 10). Signale \"changed\" (Auswahl), \"row-activated\" (Doppelklick, Enter)", "a table with the column headers columns, also a tree (GtkTreeView); rows carry a fixed number. Clicking a header sorts, naturally (2 before 10). Signals \"changed\" (selection), \"row-activated\" (double click, Enter)"),
        ("GTK4_TABLE_ADD", "haengt eine Zeile an (unter parent, -1 = oben) und liefert ihre Nummer: id oder, bei -1, die naechste freie; Zahlen werden Text", "appends a row (below parent, -1 = top level) and returns its number: id or, with -1, the next free one; numbers become text"),
        ("GTK4_TABLE_SET", "setzt den Text einer Zelle", "sets the text of a cell"),
        ("GTK4_TABLE_GET$", "der Text einer Zelle", "the text of a cell"),
        ("GTK4_TABLE_REMOVE", "entfernt die Zeile samt allem darunter", "removes the row and everything below it"),
        ("GTK4_TABLE_CLEAR", "leert die Tabelle; Nummern zaehlen wieder ab 1", "empties the table; numbers count from 1 again"),
        ("GTK4_TABLE_ROWS", "die Nummern der Zeilen unter parent (-1 = oben), wie sie gerade angezeigt sind", "the numbers of the rows below parent (-1 = top level), in the order shown"),
        ("GTK4_TABLE_PARENT", "die Nummer der Zeile darueber, -1 = oben", "the number of the row above, -1 = top level"),
        ("GTK4_TABLE_EXPAND", "klappt eine Zeile auf oder zu; -1 = alle", "expands or collapses a row; -1 = all"),
        ("GTK4_TABLE_IS_EXPANDED", "ist die Zeile aufgeklappt?", "is the row expanded?"),
        ("GTK4_TABLE_SELECT", "waehlt eine Zeile dazu oder ab (bei multiple); GTK4_SET_SELECTED waehlt sie allein, -1 = keine", "adds a row to the selection or removes it (with multiple); GTK4_SET_SELECTED selects it alone, -1 = none"),
        ("GTK4_TABLE_SELECTION", "die Nummern aller gewaehlten Zeilen, in der Reihenfolge der Anzeige", "the numbers of all selected rows, in the order shown"),
        ("GTK4_TABLE_SORT", "sortiert nach einer Spalte wie ein Klick auf ihren Kopf; -1 = nicht mehr (die Reihenfolge bleibt)", "sorts by a column like a click on its header; -1 = no longer (the order stays)"),
        ("GTK4_TABLE_EDITABLE", "macht eine Spalte bearbeitbar: nach einer Eingabe steht der Text in der Zelle, dann das Signal \"edited\" mit dem Kennwort -- oder ruft die Funktion tag(table); \"\" = nicht mehr", "makes a column editable: after an edit the text is in the cell, then the signal \"edited\" with the tag -- or calls the function tag(table); \"\" = no longer"),
        ("GTK4_TABLE_EDIT_SEND", "bearbeitet eine Zelle wie eine Eingabe (fuer Tests)", "edits a cell like typing would (for tests)"),
        ("GTK4_TABLE_EDITED_ROW", "die Zeile der letzten Bearbeitung", "the row of the last edit"),
        ("GTK4_TABLE_EDITED_COLUMN", "die Spalte der letzten Bearbeitung", "the column of the last edit"),
        ("GTK4_CALENDAR", "ein Kalender, ohne date auf heute; GTK4_GET_TEXT$/GTK4_SET_TEXT lesen und setzen den Tag als \"JJJJ-MM-TT\" (\"day-selected\", \"month-changed\"; einen Doppelklick meldet GTK 4 nicht)", "a calendar, without date on today; GTK4_GET_TEXT$/GTK4_SET_TEXT read and set the day as \"YYYY-MM-DD\" (\"day-selected\", \"month-changed\"; GTK 4 reports no double click)"),
        ("GTK4_CALENDAR_MARK", "hebt einen Tag des gezeigten Monats hervor (on = FALSE nimmt es ab, day 0 alle); die Marken bleiben beim Blaettern stehen -- neu setzen in \"month-changed\"", "highlights a day of the month shown (on = FALSE removes it, day 0 all); marks stay when the month changes -- set them again on \"month-changed\""),
        ("GTK4_CALENDAR_IS_MARKED", "ist der Tag hervorgehoben?", "is the day highlighted?"),
        ("GTK4_DIALOG", "ein eigener Dialog, modal ueber parent, mit den Knoepfen buttons; GTK4_ADD legt Widgets hinein (ein Eingabefeld drueckt mit Enter den letzten Knopf)", "a dialog of your own, modal above parent, with the buttons; GTK4_ADD puts widgets into it (an entry presses the last button with Enter)"),
        ("GTK4_DIALOG_RUN", "zeigt den Dialog und wartet: die Stelle des gedrueckten Knopfs ab 0, -1 = geschlossen oder ESC; danach ist er verborgen und laesst sich wieder zeigen, bis GTK4_FREE", "shows the dialog and waits: the index of the button pressed from 0, -1 = closed or Escape; afterwards it is hidden and can be shown again until GTK4_FREE"),
        ("GTK4_DIALOG_RESPOND", "beendet den laufenden Dialog, als waere der Knopf index gedrueckt (-1 = geschlossen) -- aus einem Rueckruf im Dialog", "ends the running dialog as if button index had been pressed (-1 = closed) -- from a callback in the dialog"),
        ("GTK4_DIALOG_RUNNING", "der innerste Dialog, der gerade laeuft (GTK4_DIALOG_RUN, GTK4_INPUT$), sonst NIL", "the innermost dialog running now (GTK4_DIALOG_RUN, GTK4_INPUT$), otherwise NIL"),
        ("GTK4_INPUT$", "fragt nach einer Zeile Text, mit value vorgegeben; \"\" = abgebrochen", "asks for a line of text, value given in advance; \"\" = cancelled"),
        ("GTK4_DROPDOWN_ENTRY", "eine Klappliste, in die man auch schreiben kann (\"changed\" auch beim Tippen); GTK4_GET_TEXT$/GTK4_SET_TEXT = der Text, GTK4_GET_SELECTED = -1, wenn er in keinem Eintrag steht", "a drop-down one can also type into (\"changed\" also while typing); GTK4_GET_TEXT$/GTK4_SET_TEXT = the text, GTK4_GET_SELECTED = -1 if it is not one of the items"),
        ("GTK4_ENTRY_COMPLETION", "schlaegt beim Tippen in einem Feld (oder GTK4_DROPDOWN_ENTRY) passende Eintraege vor, ohne Gross/klein; anywhere = auch mitten im Eintrag statt nur am Anfang; leeres items nimmt die Vorschlaege ab", "suggests matching items while typing in an entry (or GTK4_DROPDOWN_ENTRY), ignoring case; anywhere = also inside an item instead of only at its start; empty items removes the suggestions"),
        ("GTK4_ENTRY_SUGGESTIONS", "was GTK4_ENTRY_COMPLETION zum Text im Feld gerade vorschlaegt, in der Reihenfolge von items", "what GTK4_ENTRY_COMPLETION currently suggests for the text in the entry, in the order of items"),
        ("GTK4_COLOR_BUTTON", "ein Knopf, der eine Farbe zeigt und waehlen laesst; GTK4_GET_TEXT$/GTK4_SET_TEXT = die Farbe (\"#rrggbb\", mit Deckkraft \"#rrggbbaa\"), Signal \"color-set\"", "a button that shows a colour and lets the user choose one; GTK4_GET_TEXT$/GTK4_SET_TEXT = the colour (\"#rrggbb\", with opacity \"#rrggbbaa\"), signal \"color-set\""),
        ("GTK4_FONT_BUTTON", "ein Knopf fuer eine Schrift wie \"Sans Bold 12\"; GTK4_GET_TEXT$/GTK4_SET_TEXT = die Schrift, Signal \"font-set\"", "a button for a font such as \"Sans Bold 12\"; GTK4_GET_TEXT$/GTK4_SET_TEXT = the font, signal \"font-set\""),
        ("GTK4_COLOR_CHOOSE$", "der Dialog zur Farbwahl, mit color vorgegeben; \"\" = abgebrochen. Laeuft wie GTK4_DIALOG_RUN (0 = Abbrechen, 1 = OK)", "the colour chooser dialog, color given in advance; \"\" = cancelled. Runs like GTK4_DIALOG_RUN (0 = cancel, 1 = OK)"),
        ("GTK4_FONT_CHOOSE$", "der Dialog zur Schriftwahl, mit font vorgegeben; \"\" = abgebrochen", "the font chooser dialog, font given in advance; \"\" = cancelled"),
        ("GTK4_MENUBAR", "eine Menueleiste fuer das Fenster (ein Widget, das man hineinsetzt)", "a menu bar for the window (a widget to place in it)"),
        ("GTK4_MENU", "ein Menue in einer Leiste oder einem Menue; liefert das Menue", "a menu in a bar or menu; returns the menu"),
        ("GTK4_SHORTCUT", "ein Tastenkuerzel in jedem Fenster des Programms, ohne Menuepunkt (\"<Control>k\", \"F5\"): danach das Signal \"shortcut\" mit dem Kennwort -- oder ruft die Funktion tag(fenster). Dieselbe Taste noch einmal ersetzt es, \"\" nimmt es weg", "a keyboard shortcut in every window of the program, without a menu item (\"<Control>k\", \"F5\"): then the signal \"shortcut\" with the tag -- or calls the function tag(window). The same keys again replace it, \"\" removes it"),
        ("GTK4_CONTEXT_MENU", "das Kontextmenue des Widgets (rechte Maustaste, Menuetaste, Umschalt+F10) -- fuer GTK4_MENU_ITEM & Co.; ein zweiter Ruf liefert dasselbe. Ersetzt ein eingebautes Menue; in GTK 4 an jedem Widget im Fenster, ein Kind mit eigenem Kontextmenue geht vor; in einer Tabelle waehlt der Klick erst die Zeile darunter", "the widget's context menu (right mouse button, Menu key, Shift+F10) -- for GTK4_MENU_ITEM and friends; a second call returns the same one. Replaces a built-in menu; in GTK 4 on any widget in the window, a child with its own context menu comes first; in a table the click first selects the row under it"),
        ("GTK4_MENU_RADIO", "ein Menuepunkt einer Radiogruppe: ohne group eine neue Gruppe, sonst die von group. Das Kennwort kommt (\"activate\") nur beim neu gewaehlten Punkt; GTK4_GET_SELECTED/GTK4_SET_SELECTED an einem Punkt meint die ganze Gruppe", "a menu item of a radio group: without group a new group, otherwise group's. The tag comes (\"activate\") only for the newly chosen item; GTK4_GET_SELECTED/GTK4_SET_SELECTED on any item means the whole group"),
        ("GTK4_POPOVER", "eine Sprechblase an widget, ein Behaelter fuer GTK4_ADD; GTK4_SHOW zeigt sie, ein Klick daneben schliesst sie", "a popover at widget, a container for GTK4_ADD; GTK4_SHOW shows it, a click outside closes it"),
        ("GTK4_SHORTCUT_SEND", "drueckt ein Kuerzel im Fenster, wie GTK es beim Tastendruck fragt (fuer Tests; auch die Kuerzel der Menues); TRUE = es hat gegriffen", "presses a shortcut in the window the way GTK asks on a key press (for tests; menu shortcuts too); TRUE = it took effect"),
        ("GTK4_TEXT_GET_CURSOR", "wo die Schreibmarke steht (Zeichen ab 0, wie MID$)", "where the cursor is (characters from 0, like MID$)"),
        ("GTK4_TEXT_SET_CURSOR", "setzt die Schreibmarke und rollt sie in Sicht; -1 = ans Ende", "places the cursor and scrolls it into view; -1 = at the end"),
        ("GTK4_TEXT_GET_SELECTION_START", "Anfang der Auswahl (ohne Auswahl die Schreibmarke)", "start of the selection (the cursor if nothing is selected)"),
        ("GTK4_TEXT_GET_SELECTION_END", "Ende der Auswahl (ohne Auswahl die Schreibmarke)", "end of the selection (the cursor if nothing is selected)"),
        ("GTK4_TEXT_SELECT", "waehlt von start bis end aus, die Schreibmarke ans Ende", "selects from start to end, the cursor goes to the end"),
        ("GTK4_TEXT_INSERT", "fuegt an der Schreibmarke ein (ersetzt die Auswahl), ein Schritt fuer Rueckgaengig", "inserts at the cursor (replacing the selection), one step for undo"),
        ("GTK4_TEXT_REPLACE", "ersetzt start bis end durch den Text, ein Schritt fuer Rueckgaengig", "replaces start to end with the text, one step for undo"),
        ("GTK4_TEXT_SCROLL_TO", "rollt die Stelle in Sicht; align 0..1 legt sie an diese Hoehe (0 = oben)", "scrolls the position into view; align 0..1 puts it at that height (0 = top)"),
        ("GTK4_TEXT_TAG_SET", "legt eine Auszeichnung an oder setzt ihre Eigenschaft (\"weight\", \"style\", \"scale\", \"foreground\" ...)", "creates a text tag or sets its property (\"weight\", \"style\", \"scale\", \"foreground\" ...)"),
        ("GTK4_TEXT_TAG_APPLY", "zeichnet start bis end aus", "applies the tag from start to end"),
        ("GTK4_TEXT_TAG_REMOVE", "nimmt die Auszeichnung ab (name \"\" = alle), vorgegeben im ganzen Text", "removes the tag (name \"\" = all), by default from the whole text"),
        ("GTK4_TEXT_HAS_TAG", "traegt das Zeichen an pos die Auszeichnung?", "does the character at pos carry the tag?"),
        ("GTK4_TEXT_UNDO", "nimmt den letzten Schritt zurueck; FALSE, wenn es keinen gibt", "undoes the last step; FALSE if there is none"),
        ("GTK4_TEXT_REDO", "wiederholt den zurueckgenommenen Schritt; FALSE, wenn es keinen gibt", "redoes the undone step; FALSE if there is none"),
        ("GTK4_TEXT_CAN_UNDO", "gibt es etwas zurueckzunehmen?", "is there anything to undo?"),
        ("GTK4_TEXT_CAN_REDO", "gibt es etwas zu wiederholen?", "is there anything to redo?"),
        ("GTK4_TEXT_UNDO_CLEAR", "vergisst den Verlauf fuer Rueckgaengig", "forgets the undo history"),
        ("GTK4_TEXT_POS_AT", "das Zeichen an einem Punkt des Textbereichs, ohne x, y unter dem Mausereignis, das gerade laeuft (\"button-press-event\"); -1 = dort steht keins", "the character at a point of the text area, without x, y under the mouse event being handled (\"button-press-event\"); -1 = none there"),
        ("GTK4_TEXT_GET_MENU", "das Zusatzmenue des Textbereichs, das GTK 4 an sein Rechtsklick-Menue haengt -- fuer GTK4_MENU_ITEM(menu, label, tag); gilt jederzeit (\"populate-popup\" gibt es in GTK 4 nicht), ein zweiter Ruf liefert dasselbe", "the text area's extra menu that GTK 4 appends to its right-click menu -- for GTK4_MENU_ITEM(menu, label, tag); valid at any time (GTK 4 has no \"populate-popup\"), a second call returns the same"),
        ("GTK4_TEXT_IMAGE_SET", "zeichnet ein Bild ueber die Zeile mit der Stelle pos, der Text bleibt, wie er ist; je Zeile eines, bis ihre Auszeichnungen abgenommen werden", "draws a picture above the line containing pos, the text stays as it is; one per line, until its tags are removed"),
        ("GTK4_TEXT_IMAGE_CLEAR", "nimmt alle Bilder aus dem Textbereich", "removes all pictures from the text area"),
        ("GTK4_TEXT_IMAGE_AT", "der Anfang der Zeile, zu der das Bild an einem Punkt gehoert, ohne x, y unter dem laufenden Mausereignis; -1 = dort ist keins", "the start of the line whose picture is at a point, without x, y under the mouse event being handled; -1 = none there"),
        ("GTK4_SCROLL_TO", "rollt das Widget in Sicht, in jedem Rollbereich um es herum", "scrolls the widget into view, in every scrolled area around it"),
        ("GTK4_DRAG_SOURCE", "das Widget laesst sich mit der Maus ziehen und nimmt text mit; ein Bild von ihm haengt am Zeiger; \"\" = nicht mehr", "the widget can be dragged with the mouse and carries text; a picture of it follows the pointer; \"\" = no longer"),
        ("GTK4_DROP_TARGET", "hier laesst sich ablegen, was aus GTK4_DRAG_SOURCE kommt: danach das Signal \"drop\" mit dem Kennwort -- oder ruft die Funktion tag(widget); \"\" = nicht mehr. Unterwegs: GTK4_CONNECT mit \"drag-motion\", \"drag-leave\"", "takes what comes from GTK4_DRAG_SOURCE: then the signal \"drop\" with the tag -- or calls the function tag(widget); \"\" = no longer. On the way: GTK4_CONNECT with \"drag-motion\", \"drag-leave\""),
        ("GTK4_DROP_SEND", "legt text an x, y auf dem Ziel ab, als haette es die Maus getan", "drops text at x, y on the target, as if the mouse had done it"),
        ("GTK4_DROP_FILES", "hier lassen sich Dateien aus dem Dateimanager ablegen (kopiert, nie verschoben): danach das Signal \"drop-files\" mit dem Kennwort -- oder ruft die Funktion tag(widget); die Pfade liefert GTK4_DRAG_GET_FILES. \"\" = nicht mehr; geht zusammen mit GTK4_DROP_TARGET", "files from the file manager can be dropped here (copied, never moved): then the signal \"drop-files\" with the tag -- or calls the function tag(widget); GTK4_DRAG_GET_FILES returns the paths. \"\" = no longer; works together with GTK4_DROP_TARGET"),
        ("GTK4_DROP_FILES_SEND", "legt Dateien ab, als kaemen sie aus dem Dateimanager (fuer Tests, wie GTK4_DROP_SEND)", "drops files as if they came from the file manager (for tests, like GTK4_DROP_SEND)"),
        ("GTK4_DROP_ACCEPTS", "nimmt das Widget kind an: \"text\" (aus GTK4_DRAG_SOURCE) oder \"files\" (aus dem Dateimanager)? Gefragt wird, ob der Controller dafuer am Widget haengt", "does the widget take kind: \"text\" (from GTK4_DRAG_SOURCE) or \"files\" (from the file manager)? asks whether the controller for it is on the widget"),
        ("GTK4_DRAG_GET_FILES", "die zuletzt abgelegten Dateien, mit vollem Pfad", "the files dropped last, with full paths"),
        ("GTK4_DRAG_GET_TEXT$", "was gezogen wird oder zuletzt wurde", "what is being dragged, or was last"),
        ("GTK4_DRAG_GET_X", "wo im Ziel der Zeiger beim Ziehen steht oder abgelegt hat, von links", "where in the target the pointer is while dragging, or dropped, from the left"),
        ("GTK4_DRAG_GET_Y", "dasselbe von oben", "the same from the top"),
        ("GTK4_MENU_ITEM", "ein Menuepunkt mit Kennwort (\"activate\") und Kuerzel (\"<Control>s\"); \"-\" = Trenner; position = der wievielte Platz im Abschnitt ab 0, -1 = ans Ende", "a menu item with tag (\"activate\") and shortcut (\"<Control>s\"); \"-\" = separator; position = its place in the section from 0, -1 = at the end"),
        ("GTK4_SET_TEXT", "setzt den Text (Feld, Beschriftung, Knopf, Fenstertitel, Menuepunkt, Textbereich ...)", "sets the text (entry, label, button, window title, menu item, text area ...)"),
        ("GTK4_GET_TEXT$", "der Text (Feld, Beschriftung, Knopf, Klappliste, Menuepunkt, Textbereich ...)", "the text (entry, label, button, drop-down, menu item, text area ...)"),
        ("GTK4_SET_VALUE", "setzt die Zahl (Regler, Drehfeld, Fortschritt)", "sets the number (slider, spin button, progress)"),
        ("GTK4_GET_VALUE", "die Zahl (Regler, Drehfeld, Fortschritt)", "the number (slider, spin button, progress)"),
        ("GTK4_SET_CHECKED", "setzt das Haekchen (Kaestchen, Radioknopf, Schalter, Expander offen, Ladekringel dreht)", "sets the check mark (check box, radio button, switch, expander open, spinner spinning)"),
        ("GTK4_GET_CHECKED", "ist das Kaestchen angehakt? (ebenso Radioknopf, Schalter, Expander, Ladekringel)", "is the check box checked? (likewise radio button, switch, expander, spinner)"),
        ("GTK4_SET_SELECTED", "waehlt Eintrag oder Seite (ab 0, -1 = keiner)", "selects the item or page (from 0, -1 = none)"),
        ("GTK4_GET_SELECTED", "der gewaehlte Eintrag oder die Seite (ab 0, -1 = keiner)", "the selected item or page (from 0, -1 = none)"),
        ("GTK4_SET_PROPERTY", "setzt eine Eigenschaft von GTK (\"sensitive\", \"tooltip-text\", \"halign\", bei Menuepunkten \"enabled\" ...); ein Widget-Handle fuer eine Widget-Eigenschaft, eine Farbe wie in der CSS", "sets a GTK property (\"sensitive\", \"tooltip-text\", \"halign\", \"enabled\" for menu items ...); a widget handle for a widget property, a colour as in CSS"),
        ("GTK4_GET_PROPERTY$", "eine Eigenschaft als Text", "a property as text"),
        ("GTK4_GET_PROPERTY_INT", "eine Eigenschaft als ganze Zahl", "a property as an integer"),
        ("GTK4_GET_PROPERTY_FLOAT", "eine Eigenschaft als Zahl", "a property as a number"),
        ("GTK4_GET_PROPERTY_BOOL", "eine Eigenschaft als Schalter", "a property as a boolean"),
        ("GTK4_CSS", "Aussehen ueber CSS fuer alle Fenster; mit name ersetzt sie die vorige dieses Namens", "styling through CSS for all windows; with a name it replaces the previous one of that name"),
        ("GTK4_ADD_CLASS", "haengt eine CSS-Klasse an", "adds a CSS class"),
        ("GTK4_REMOVE_CLASS", "nimmt eine CSS-Klasse ab", "removes a CSS class"),
        ("GTK4_BUILDER", "laedt eine Oberflaeche (Cambalache) aus Datei oder Text; ihre Signale tragen den Namen des Handlers als Kennwort", "loads a UI (Cambalache) from a file or text; its signals carry the handler name as tag"),
        ("GTK4_BUILDER_GET", "ein Widget der Oberflaeche nach seiner id", "a widget of the UI by its id"),
        ("GTK4_BUILDER_FREE", "gibt die Oberflaeche frei (ihre Widgets bleiben)", "frees the UI (its widgets stay)"),
        ("GTK4_MESSAGE", "eine Meldung mit Knoepfen (\"Ja|Nein\"), die nicht wartet; die Antwort kommt als Signal \"response\" mit dem Kennwort (GTK4_RESULT$); ab GTK 4.10", "a message with buttons (\"Yes|No\") that does not wait; the answer comes as signal \"response\" with the tag (GTK4_RESULT$); GTK 4.10 or later"),
        ("GTK4_MESSAGE$", "dieselbe Meldung, wartend; liefert den Knopf (\"\" = abgebrochen oder Frist um)", "the same message, waiting; returns the button (\"\" = cancelled or timed out)"),
        ("GTK4_FILE_OPEN", "die Dateiwahl zum Oeffnen, ohne Warten (\"response\", GTK4_RESULT$ = Pfad); folder = wo sie aufgeht", "the file chooser for opening, without waiting (\"response\", GTK4_RESULT$ = path); folder = where it opens"),
        ("GTK4_FILE_OPEN$", "die Dateiwahl zum Oeffnen, wartend; \"\" = abgebrochen; folder = wo sie aufgeht (ein Ordner, den es nicht gibt, ist nur ein Wunsch)", "the file chooser for opening, waiting; \"\" = cancelled; folder = where it opens (a folder that does not exist is only a wish)"),
        ("GTK4_FILES_OPEN", "die Dateiwahl fuer mehrere Dateien, wartend: ihre Pfade, ein leeres Feld = abgebrochen", "the file chooser for several files, waiting: their paths, an empty array = cancelled"),
        ("GTK4_FOLDER_OPEN$", "die Wahl eines Ordners, wartend; \"\" = abgebrochen", "choosing a folder, waiting; \"\" = cancelled"),
        ("GTK4_FILE_SAVE", "die Dateiwahl zum Speichern, ohne Warten (\"response\", GTK4_RESULT$ = Pfad); folder = wo sie aufgeht", "the file chooser for saving, without waiting (\"response\", GTK4_RESULT$ = path); folder = where it opens"),
        ("GTK4_FILE_SAVE$", "die Dateiwahl zum Speichern, wartend; \"\" = abgebrochen; folder = wo sie aufgeht", "the file chooser for saving, waiting; \"\" = cancelled; folder = where it opens"),
        ("GTK4_RESULT$", "die Antwort des Dialogs mit dem Kennwort (\"\" = keine oder abgebrochen)", "the answer of the dialog with the tag (\"\" = none or cancelled)"),
        ("GTK4_DIALOG_CANCEL", "bricht den Dialog mit dem Kennwort ab (\"\" = alle); liefert, wie viele. Eine Dateiwahl ueber das Desktop-Portal (Linux) wird abgebrochen, sobald das Portal geantwortet hat (meist nach Millisekunden) -- frueher stuerzte GTK dabei ab", "cancels the dialog with the tag (\"\" = all); returns how many. A file dialog that goes through the desktop portal (Linux) is cancelled once the portal has answered (usually within milliseconds) -- GTK used to crash when it was cancelled earlier"),
    ],
    meldungen: [
        ("GTK 4 ist nicht bereit -- erst GTK4_INIT() rufen", "GTK 4 is not ready -- call GTK4_INIT() first"),
        ("GTK 4 nicht gefunden ({} in: {}) -- unter Linux das Paket libgtk-4-1, unter macOS brew install gtk4, unter Windows den Ordner bin eines GTK-4-Baus (gvsbuild) als GTK4_INIT(pfad) oder DHRT_GTK4_PATH",
         "GTK 4 not found ({} in: {}) -- on Linux the package libgtk-4-1, on macOS brew install gtk4, on Windows the bin folder of a GTK 4 build (gvsbuild) as GTK4_INIT(path) or DHRT_GTK4_PATH"),
        ("braucht GTK 4.10 oder neuer (hier {})", "needs GTK 4.10 or newer (here {})"),
        ("GTK4_MAIN laeuft schon", "GTK4_MAIN is already running"),
        ("kein offenes Fenster -- GTK4_MAIN kaeme nie zurueck", "no open window -- GTK4_MAIN would never return"),
        ("{} hat kein Signal '{}'", "{} has no signal '{}'"),
        ("Argument {}: erwartet ein Kennwort (STRING) oder eine Funktion", "argument {}: expected a tag (STRING) or a function"),
        ("{} hat keine Eigenschaft '{}'", "{} has no property '{}'"),
        ("{} hat keinen Text", "{} has no text"),
        ("{} nimmt keine Kinder auf", "{} takes no children"),
        ("{} ist kein Widget", "{} is not a widget"),
        ("{} laesst sich nicht hineinsetzen", "{} cannot be placed in a container"),
        ("{} steckt schon in einem Behaelter -- erst GTK4_FREE oder ein neues Widget", "{} is already in a container -- GTK4_FREE it first or use a new widget"),
        ("{} hat schon ein Kind -- erst eine Kiste oder ein Raster hinein", "{} already has a child -- put a box or grid in first"),
        ("die Eigenschaft '{}' erwartet {}", "the property '{}' expects {}"),
        ("die Eigenschaft '{}' laesst sich nur lesen", "the property '{}' is read-only"),
        ("'{}' ist kein Wert von {} (Eigenschaft '{}')", "'{}' is not a value of {} (property '{}')"),
        ("die Oberflaeche laesst sich nicht laden: {}", "the UI cannot be loaded: {}"),
        ("das Signal '{}' (handler '{}') laesst sich nicht verbinden", "the signal '{}' (handler '{}') cannot be connected"),
        ("kein Objekt '{}' in der Oberflaeche", "no object '{}' in the UI"),
        ("'{}' ist kein Widget, sondern {}", "'{}' is not a widget but {}"),
        ("'{}' laesst sich nicht als Bild laden ({})", "'{}' cannot be loaded as an image ({})"),
        ("{} muss zwischen 1 und 8192 liegen, nicht {}", "{} must be between 1 and 8192, not {}"),
        ("hier laesst sich nichts ablegen -- erst GTK4_DROP_TARGET", "nothing can be dropped here -- call GTK4_DROP_TARGET first"),
        ("hier lassen sich keine Dateien ablegen -- erst GTK4_DROP_FILES", "no files can be dropped here -- call GTK4_DROP_FILES first"),
        ("kind '{}' -- erwartet text oder files", "kind '{}' -- expected text or files"),
        ("'{}' ist keine Farbe (etwa \"#b3541e\" oder \"red\")", "'{}' is not a colour (such as \"#b3541e\" or \"red\")"),
        ("{} hat kein Eingabefeld (GTK4_ENTRY, GTK4_DROPDOWN_ENTRY)", "{} has no entry (GTK4_ENTRY, GTK4_DROPDOWN_ENTRY)"),
        ("eine Klappliste waehlt man mit GTK4_SET_SELECTED (Stelle) -- schreiben laesst sich in GTK4_DROPDOWN_ENTRY", "a drop-down is selected with GTK4_SET_SELECTED (index) -- GTK4_DROPDOWN_ENTRY can be typed into"),
        ("der Dialog laeuft schon", "the dialog is already running"),
        ("index {} -- erwartet -1 (wie Schliessen) oder einen Knopf von 0 bis {}", "index {} -- expected -1 (like closing) or a button from 0 to {}"),
        ("{} ist kein Dialog (GTK4_DIALOG)", "{} is not a dialog (GTK4_DIALOG)"),
        ("die Zeile {} gibt es nicht", "there is no row {}"),
        ("column {} -- erwartet 0 bis {}", "column {} -- expected 0 to {}"),
        ("cells: Eintrag {} ist kein Text und keine Zahl", "cells: item {} is neither text nor a number"),
        ("columns: mindestens eine Spalte", "columns: at least one column"),
        ("GTK hat die Tabelle nicht angelegt", "GTK did not create the table"),
        ("GTK hat den Dialog nicht angelegt", "GTK did not create the dialog"),
        ("{} bekommt kein Kontextmenue und kein Popover -- beides gehoert an ein Widget im Fenster", "{} gets no context menu and no popover -- both belong to a widget in the window"),
        ("{} ist kein Radio-Menuepunkt (GTK4_MENU_RADIO)", "{} is not a radio menu item (GTK4_MENU_RADIO)"),
        ("ein Trenner ist kein Radio-Menuepunkt -- GTK4_MENU_ITEM(menu, \"-\")", "a separator is not a radio menu item -- GTK4_MENU_ITEM(menu, \"-\")"),
        ("ein Popover hat schon ein Kind -- erst eine Kiste oder ein Raster hinein", "a popover already has a child -- put a box or a grid in first"),
        ("GTK hat das Menue nicht angelegt", "GTK did not create the menu"),
        ("GTK hat das Popover nicht angelegt", "GTK did not create the popover"),
        ("{} ist kein Textbereich (GTK4_TEXTAREA)", "{} is not a text area (GTK4_TEXTAREA)"),
        ("Stelle {} liegt nicht im Text (0 bis {})", "position {} is not in the text (0 to {})"),
        ("das Ende {} liegt vor dem Anfang {}", "the end {} is before the start {}"),
        ("keine Auszeichnung '{}' -- erst GTK4_TEXT_TAG_SET", "no tag '{}' -- use GTK4_TEXT_TAG_SET first"),
        ("eine Auszeichnung braucht einen Namen", "a tag needs a name"),
        ("die Eigenschaft '{}' erwartet {}, nicht {}", "the property '{}' expects {}, not {}"),
        ("cells: {} Werte, die Tabelle hat {} Spalten", "cells: {} values, the table has {} columns"),
        ("die Zeile {} gibt es schon", "row {} already exists"),
        ("die Spalte {} ist nicht bearbeitbar -- erst GTK4_TABLE_EDITABLE", "column {} is not editable -- call GTK4_TABLE_EDITABLE first"),
        ("{} ist keine Tabelle (GTK4_TABLE)", "{} is not a table (GTK4_TABLE)"),
        ("{}: Eintrag {} ist kein Text", "{}: item {} is not text"),
        ("'{}' ist kein Datum (JJJJ-MM-TT)", "'{}' is not a date (YYYY-MM-DD)"),
        ("day muss zwischen 0 und 31 liegen, nicht {}", "day must be between 0 and 31, not {}"),
        ("{} ist kein Kalender (GTK4_CALENDAR)", "{} is not a calendar (GTK4_CALENDAR)"),
        ("{} ist nicht zu sehen", "{} is not visible"),
        ("{} ist keine Zeichenflaeche (GTK4_CANVAS)", "{} is not a drawing area (GTK4_CANVAS)"),
        ("gezeichnet wird in der Funktion an \"draw\" -- GTK4_CONNECT(canvas, \"draw\", funktion)", "drawing happens in the function on \"draw\" -- GTK4_CONNECT(canvas, \"draw\", function)"),
        ("{} hat kein Signal 'draw' -- in GTK 4 zeichnet nur eine GTK4_CANVAS", "{} has no signal 'draw' -- in GTK 4 only a GTK4_CANVAS draws"),
        ("'{}' ist keine Farbe (etwa \"#b3541e\" oder \"rgba(0,0,0,0.5)\")", "'{}' is not a colour (such as \"#b3541e\" or \"rgba(0,0,0,0.5)\")"),
        ("einen Mauszeiger '{}' gibt es nicht (etwa \"pointer\", \"grab\", \"crosshair\")", "there is no mouse pointer '{}' (such as \"pointer\", \"grab\", \"crosshair\")"),
        ("{} mal scale muss zwischen 1 und 16384 liegen, nicht {}", "{} times scale must be between 1 and 16384, not {}"),
        ("'{}': erwartet eine Datei .png, .pdf oder .svg", "'{}': expected a .png, .pdf or .svg file"),
        ("scale muss zwischen 0.001 und 1000 liegen, nicht {}", "scale must be between 0.001 and 1000, not {}"),
        ("degrees muss eine endliche Zahl sein, nicht {}", "degrees must be a finite number, not {}"),
        ("points erwartet Zahlen: x, y, x, y ...", "points expects numbers: x, y, x, y ..."),
        ("points braucht mindestens drei Punkte, je x und y, nicht {} Zahlen", "points needs at least three points, x and y each, not {} numbers"),
        ("align '{}' -- erwartet left, center oder right", "align '{}' -- expected left, center or right"),
        ("lines muss zwischen 1 und 1000 liegen, nicht {}", "lines must be between 1 and 1000, not {}"),
        ("ein Bild '{}' gibt es nicht", "there is no image '{}'"),
        ("unbekanntes Format", "unknown format"),
        ("opacity muss zwischen 0 und 1 liegen, nicht {}", "opacity must be between 0 and 1, not {}"),
        ("kein Ereignis -- das gibt es nur in einer Funktion an \"button-press-event\", \"motion-notify-event\", \"scroll-event\", \"key-press-event\" ...", "no event -- it exists only in a function on \"button-press-event\", \"motion-notify-event\", \"scroll-event\", \"key-press-event\" ..."),
        ("key '{}' -- erwartet ctrl, shift oder alt", "key '{}' -- expected ctrl, shift or alt"),
        ("button oder clicks liegt zu weit weg", "button or clicks is out of range"),
        ("'{}' laesst sich nicht senden (button-press-event, button-release-event, motion-notify-event, scroll-event, key-press-event, key-release-event)", "'{}' cannot be sent (button-press-event, button-release-event, motion-notify-event, scroll-event, key-press-event, key-release-event)"),
        ("keys '{}' nennt keine Taste (etwa \"Delete\" oder \"<Control>z\")", "keys '{}' names no key (such as \"Delete\" or \"<Control>z\")"),
        ("'{}' laesst sich nicht schreiben ({})", "'{}' cannot be written ({})"),
        ("{} x {} -- Breite und Hoehe von 1 bis 16384, -1 = nach dem Seitenverhaeltnis", "{} x {} -- width and height from 1 to 16384, -1 = by the aspect ratio"),
        ("das IMAGE ist leer", "the IMAGE is empty"),
        ("GTK hat kein Bild von {} x {} angelegt", "GTK did not create an image of {} x {}"),
        ("{} ist kein Bild (GTK4_IMAGE, GTK4_ICON)", "{} is not an image (GTK4_IMAGE, GTK4_ICON)"),
        ("das Kuerzel '{}' versteht GTK nicht (etwa \"<Control>s\" oder \"F5\")", "GTK does not understand the shortcut '{}' (such as \"<Control>s\" or \"F5\")"),
        ("das Menue gehoert zu keiner Leiste (GTK4_MENUBAR)", "the menu belongs to no menu bar (GTK4_MENUBAR)"),
        ("eine Menueleiste hat keine Trenner -- \"-\" gehoert in ein Menue", "a menu bar has no separators -- \"-\" belongs in a menu"),
        ("die Klappliste hat keine Textliste (GtkStringList)", "the drop-down has no string list (GtkStringList)"),
        ("timeout_ms darf nicht negativ sein, nicht {}", "timeout_ms must not be negative, not {}"),
        ("CSS: {}", "CSS: {}"),
        ("GTK hat den Radioknopf nicht angelegt", "GTK did not create the radio button"),
        ("index {} liegt nicht in der Gruppe (0 bis {})", "index {} is not in the group (0 to {})"),
        ("step {} -- erwartet mehr als 0 bis 1", "step {} -- expected more than 0 up to 1"),
        ("eine Seite des Stapels braucht einen Namen", "a page of the stack needs a name"),
        ("der Stapel hat schon eine Seite '{}'", "the stack already has a page '{}'"),
        ("der Stapel hat keine Seite '{}'", "the stack has no page '{}'"),
        ("index {} -- der Stapel hat die Seiten 0 bis {}", "index {} -- the stack has the pages 0 to {}"),
        ("in einen Stapel mit GTK4_STACK_ADD (Name)", "into a stack with GTK4_STACK_ADD (name)"),
        ("{} hat kein Haekchen (GTK4_CHECKBOX, GTK4_TOGGLE_BUTTON, GTK4_MENU_CHECK, GTK4_RADIO, GTK4_SWITCH, GTK4_EXPANDER, GTK4_SPINNER)", "{} has no check mark (GTK4_CHECKBOX, GTK4_TOGGLE_BUTTON, GTK4_MENU_CHECK, GTK4_RADIO, GTK4_SWITCH, GTK4_EXPANDER, GTK4_SPINNER)"),
        ("{} hat keine Auswahl (Klappliste, Reiterwerk, Liste, Radioknopf, Tabelle, Stapel)", "{} has no selection (drop-down, notebook, list, radio button, table, stack)"),
        ("'{}' ist kein Ordner", "'{}' is not a folder"),
        ("'{}' laesst sich nicht als Symbol laden: {}", "'{}' cannot be loaded as an icon: {}"),
        ("size muss zwischen 1 und 512 liegen, nicht {}", "size must be between 1 and 512, not {}"),
        ("{} ist keine Liste (GTK4_LISTBOX)", "{} is not a list (GTK4_LISTBOX)"),
        ("{} ist kein Fenster (GTK4_WINDOW)", "{} is not a window (GTK4_WINDOW)"),
        ("{} ist keine Kopfleiste (GTK4_HEADERBAR)", "{} is not a header bar (GTK4_HEADERBAR)"),
        ("in eine Kopfleiste mit GTK4_HEADERBAR_ADD", "into a header bar with GTK4_HEADERBAR_ADD"),
        ("ein Teiler hat schon zwei Kinder", "a paned already has two children"),
        ("GTK hat keine Einstellungen (kein Bildschirm)", "GTK has no settings (no display)"),
        ("ein Fenster kann nicht ueber sich selbst stehen", "a window cannot stand above itself"),
        ("{} x {} -- Breite und Hoehe von 1 bis 16384", "{} x {} -- width and height from 1 to 16384"),
        ("{} ist kein Reiterwerk (GTK4_NOTEBOOK)", "{} is not a notebook (GTK4_NOTEBOOK)"),
        ("page {} -- erwartet 0 bis {}", "page {} -- expected 0 to {}"),
        ("die Seite {} hat keinen Knopf zum Schliessen -- erst GTK4_NOTEBOOK_SET_CLOSABLE", "page {} has no close button -- call GTK4_NOTEBOOK_SET_CLOSABLE first"),
        ("to {} -- erwartet 0 bis {} (-1 = ans Ende)", "to {} -- expected 0 to {} (-1 = to the end)"),
        ("position muss zwischen -1 (ans Ende) und 10000 liegen, nicht {}", "position must be between -1 (at the end) and 10000, not {}"),
        ("ein Trenner hat kein Haekchen -- GTK4_MENU_ITEM(menu, \"-\")", "a separator has no check mark -- GTK4_MENU_ITEM(menu, \"-\")"),
        ("{} ist kein Radioknopf (GTK4_RADIO)", "{} is not a radio button (GTK4_RADIO)"),
        ("{} ist kein Stapel (GTK4_STACK)", "{} is not a stack (GTK4_STACK)"),
        ("{} ist kein Fortschrittsbalken (GTK4_PROGRESS)", "{} is not a progress bar (GTK4_PROGRESS)"),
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
