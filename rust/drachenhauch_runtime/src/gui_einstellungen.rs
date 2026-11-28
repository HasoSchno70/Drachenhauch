//! Die Einstellungen der Widgets: `GUI_<W>_SET(w, key$, value)` und
//! `GUI_<W>_GET(w, key$)` nach EINER Regel (Bericht A18).
//!
//! Bis 2026.53 hatte jede der 21 Arten ihre eigene: Mehrfachauswahl hiess
//! „multi“ oder „multi_select“, Akkordeon und Assistent unterschieden
//! Gross/klein, mal nahm der Wert eine Zahl, mal ein BOOLEAN, und nur drei
//! liessen sich abfragen -- mit drei Rueckgabetypen. Jetzt:
//!
//! * Schluessel in jeder Schreibweise, deutsch oder englisch (die Tafeln
//!   hier); ein unbekannter nennt alle in derselben Form.
//! * Der Wert ist eine Zahl oder ein BOOLEAN (`vm_gui::gwert`).
//! * Jede Art hat ihre Abfrage; sie liefert eine Zahl (ein Schalter 1/0).
//!
//! Die Setter selbst stehen bei ihren Widgets, die Abfragen hier (bis auf
//! die der Bauzusaetze, deren Felder `gui_bausteine.rs` gehoeren).

use super::*;

/// (deutsch, englisch). Ein deutscher Schluessel darf mehrere englische
/// Zweitnamen haben -- dann steht er mehrmals da.
pub(super) type Tafel = &'static [(&'static str, &'static str)];

pub(super) const LISTBOX: Tafel = &[("mehrfachauswahl", "multi_select"), ("mehrfachauswahl", "multi"),
    ("kaestchen", "checkboxes"), ("bearbeitbar", "editable")];
pub(super) const TREE: Tafel = LISTBOX;
pub(super) const FILETREE: Tafel = &[("ordner_zuerst", "dirs_first"), ("verborgene", "hidden"),
    ("nur_ordner", "dirs_only"), ("klick_klappt", "click_expands"), ("nach_art", "by_type"),
    ("mehrfachauswahl", "multi_select"), ("mehrfachauswahl", "multi"), ("kaestchen", "checkboxes"),
    ("auffrischen", "refresh")];
pub(super) const ACCORDION: Tafel = &[("mehrere", "multiple")];
pub(super) const WIZARD: Tafel = &[("pruefen", "validate")];
pub(super) const TABCONTROL: Tafel = &[("schliessbar", "closable")];
pub(super) const TIMEPICKER: Tafel = &[("sekunden", "seconds"), ("schritt", "step")];
pub(super) const SLIDER: Tafel = &[("marken", "ticks"), ("wert_zeigen", "draw_value"), ("einrasten", "snap"),
    ("stellen", "digits")];
pub(super) const DROPDOWN: Tafel = &[("bearbeitbar", "editable")];
pub(super) const PROGRESS: Tafel = &[("unbestimmt", "indeterminate"), ("kreis", "circle")];
pub(super) const LAYOUT: Tafel = &[("abstand", "gap"), ("abstand", "spacing"), ("rand", "padding"),
    ("ausrichtung", "align"), ("dehnen", "stretch"), ("rahmen", "frame"), ("auswahl", "selection")];
pub(super) const TEXTINPUT: Tafel = &[("passwort", "password"), ("nur_lesen", "readonly"),
    ("maxlaenge", "maxlen"), ("zahlen", "numeric"), ("suche", "search")];
pub(super) const RICHTEXT: Tafel = &[("groesse", "size"), ("codeschrift", "code_font"),
    ("farbe_kommentar", "color_comment"), ("farbe_text", "color_text"), ("farbe_zahl", "color_number"),
    ("farbe_schluessel", "color_keyword"), ("farbe_name", "color_name"), ("farbe_operator", "color_operator")];
pub(super) const TOOLBAR: Tafel = &[("beschriftung", "text"), ("symbolgroesse", "symbol")];
pub(super) const COLORPICKER: Tafel = &[("deckkraft", "alpha")];
pub(super) const DATEPICKER: Tafel = &[("wochenbeginn", "week_start")];
pub(super) const LABEL: Tafel = &[("kuerzen", "ellipsize"), ("auswaehlbar", "selectable")];
pub(super) const TEXTAREA: Tafel = &[("zeilennummern", "line_numbers"), ("aktive_zeile", "active_line"),
    ("tab_fuegt_ein", "tab_inserts"), ("tabbreite", "tab_width"), ("umbruch", "wrap"),
    ("formatiert", "formatted"), ("auto_einzug", "auto_indent"), ("einzugslinien", "indent_guides"),
    ("tab_meldet", "tab_reports"), ("kopfzeilen", "sticky_headers"), ("hinweise_klickbar", "hints_clickable")];
pub(super) const TABLE: Tafel = &[("zeilenhoehe", "row_height"), ("kopfhoehe", "header_height"),
    ("zebra", "zebra"), ("gitter", "grid"), ("filterzeile", "filter_row"), ("sortierbar", "sortable"),
    ("spalten_ziehbar", "resizable_cols"), ("feste_spalten", "frozen"),
    ("spalten_verschiebbar", "reorderable"), ("baum", "tree"), ("zellmodus", "cells"),
    ("zeilen_anhaengen", "append_rows"), ("mehrfachauswahl", "multi_select"), ("mehrfachauswahl", "multi"),
    ("spalten", "columns")];

/// Ein Schluessel: Gross/klein egal, deutsch oder englisch; geliefert wird
/// der deutsche. Unbekannt: eine Meldung, die alle nennt (deutsch/englisch).
pub(super) fn schluessel(fn_: &str, key: &str, tafel: Tafel) -> Result<&'static str, String> {
    let k = key.trim().to_lowercase();
    if let Some((de, _)) = tafel.iter().find(|(de, en)| *de == k || *en == k) { return Ok(de); }
    let mut liste: Vec<String> = Vec::new();
    for (de, en) in tafel {
        if liste.iter().any(|x| x == de || x.starts_with(&format!("{}/", de))) { continue; }
        liste.push(if de == en { de.to_string() } else { format!("{}/{}", de, en) });
    }
    Err(format!("{}: unbekannter Schluessel '{}' -- moeglich sind {}", fn_, key, liste.join(", ")))
}

fn b(x: bool) -> f64 { if x { 1.0 } else { 0.0 } }

impl Gui {
    /// `GUI_<ART>_GET(w, key$)`: `art` ist der Teil des Befehlsnamens
    /// (`listbox`, `tree` ...).
    pub fn einstellung_get(&self, art: &str, h: i64, key: &str) -> Result<f64, String> {
        let f = format!("GUI_{}_GET", art.to_uppercase());
        let f = f.as_str();
        Ok(match art {
            "listbox" => {
                let k = schluessel(f, key, LISTBOX)?;
                let w = self.list_ref(h, f)?;
                let l = w.list.as_deref();
                match k {
                    "mehrfachauswahl" => b(l.map(|l| l.multi).unwrap_or(false)),
                    "kaestchen" => b(l.map(|l| l.kaestchen).unwrap_or(false)),
                    _ => b(l.map(|l| l.bearbeitbar).unwrap_or(false)),
                }
            }
            "tree" | "filetree" => {
                if art == "filetree" {
                    let k = schluessel(f, key, FILETREE)?;
                    let (t, d) = self.ft_ref(h, f)?;
                    return Ok(match k {
                        "ordner_zuerst" => b(d.ordner_zuerst),
                        "verborgene" => b(d.verborgene),
                        "nur_ordner" => b(d.nur_ordner),
                        "klick_klappt" => b(d.klick_klappt),
                        "nach_art" => b(d.nach_art),
                        "mehrfachauswahl" => b(t.multi),
                        "kaestchen" => b(t.kaestchen),
                        _ => (d.auffrischen * 1000.0).round(),
                    });
                }
                let k = schluessel(f, key, TREE)?;
                let t = self.tree_ref(h, f)?;
                match k { "mehrfachauswahl" => b(t.multi), "kaestchen" => b(t.kaestchen), _ => b(t.bearbeitbar) }
            }
            "accordion" => {
                schluessel(f, key, ACCORDION)?;
                b(self.akk_ref(h, f)?.akk.as_ref().map(|a| a.mehrere).unwrap_or(false))
            }
            "wizard" => {
                schluessel(f, key, WIZARD)?;
                b(self.wz_ref(h, f)?.wz.as_ref().map(|z| z.pruefen).unwrap_or(false))
            }
            "tabcontrol" => {
                schluessel(f, key, TABCONTROL)?;
                b(self.tc_ref(h, f)?.tabctl.as_ref().map(|s| s.schliessbar).unwrap_or(false))
            }
            "timepicker" => {
                let k = schluessel(f, key, TIMEPICKER)?;
                let w = self.wdg(h, f)?;
                if w.kind != Kind::TimePicker { return Err(format!("{}: das Widget ist kein GUI_TIMEPICKER", f)); }
                if k == "sekunden" { b(w.zeit_sek) } else { w.step }
            }
            "dropdown" => {
                schluessel(f, key, DROPDOWN)?;
                let w = self.wdg(h, f)?;
                if w.kind != Kind::Dropdown { return Err(format!("{}: das Widget ist kein GUI_DROPDOWN", f)); }
                b(w.frei)
            }
            "layout" => {
                let k = schluessel(f, key, LAYOUT)?;
                let w = self.wdg(h, f)?;
                let l = w.layout.as_deref().filter(|_| w.kind == Kind::Layout)
                    .ok_or_else(|| format!("{}: das Widget ist kein GUI_LAYOUT", f))?;
                match k {
                    "abstand" => l.abstand as f64,
                    "rand" => l.rand as f64,
                    "ausrichtung" => l.ausrichtung as f64,
                    "dehnen" => b(l.dehnen),
                    "rahmen" => b(l.rahmen),
                    _ => b(l.auswahl),
                }
            }
            "richtext" => {
                let k = schluessel(f, key, RICHTEXT)?;
                let r = self.rt_ref(h, f)?;
                match k {
                    "groesse" => r.basis as f64,
                    "codeschrift" => r.code_font as f64,
                    _ => {
                        let n = RICHTEXT.iter().skip(2).position(|(de, _)| *de == k).unwrap_or(0);
                        r.code_farben[n].map(|c| c as f64).unwrap_or(-1.0)
                    }
                }
            }
            "colorpicker" => {
                schluessel(f, key, COLORPICKER)?;
                let w = self.wdg(h, f)?;
                if w.kind != Kind::ColorPicker { return Err(format!("{}: das Widget ist kein GUI_COLORPICKER", f)); }
                b(w.alpha_an)
            }
            "datepicker" => {
                schluessel(f, key, DATEPICKER)?;
                let w = self.wdg(h, f)?;
                if w.kind != Kind::DatePicker { return Err(format!("{}: das Widget ist kein GUI_DATEPICKER", f)); }
                w.wochenbeginn as f64
            }
            "textarea" => {
                let k = schluessel(f, key, TEXTAREA)?;
                let w = self.wdg(h, f)?;
                if w.kind != Kind::TextArea { return Err(format!("{}: das Widget ist kein GUI_TEXTAREA", f)); }
                match k {
                    "zeilennummern" => b(w.zeilennummern),
                    "aktive_zeile" => b(w.aktive_zeile),
                    "tab_fuegt_ein" => b(w.tab_fuegt_ein),
                    "tabbreite" => w.tabbreite as f64,
                    "umbruch" => b(w.umbruch),
                    "formatiert" => b(w.formatiert),
                    "auto_einzug" => b(w.auto_einzug),
                    "einzugslinien" => b(w.einzugslinien),
                    "tab_meldet" => b(w.tab_meldet),
                    "kopfzeilen" => w.kopfzeilen as f64,
                    _ => b(w.hinweise_klickbar),
                }
            }
            "slider" | "label" | "progress" => return self.bau_einstellung(art, h, key),
            "toolbar" => return self.toolbar_get(h, key),
            "textinput" => return self.textinput_get(h, key),
            "table" => return self.table_get_opt(h, key),
            _ => return Err(format!("{}: unbekannte Art", f)),
        })
    }
}

/// Die Art eines Widgets fuer die Tafeln (`GUI_<ART>_GET/SET`), None = es
/// hat keine. Ein Dateibaum ist ein Baum mit `datei`.
pub(super) fn einstellungs_art(w: &Widget) -> Option<(&'static str, Tafel)> {
    Some(match w.kind {
        Kind::ListBox => ("listbox", LISTBOX),
        Kind::Tree => if w.tree.as_ref().is_some_and(|t| t.datei.is_some()) { ("filetree", FILETREE) } else { ("tree", TREE) },
        Kind::Accordion => ("accordion", ACCORDION),
        Kind::Wizard => ("wizard", WIZARD),
        Kind::TabControl => ("tabcontrol", TABCONTROL),
        Kind::TimePicker => ("timepicker", TIMEPICKER),
        Kind::Slider => ("slider", SLIDER),
        Kind::Dropdown => ("dropdown", DROPDOWN),
        Kind::Progress => ("progress", PROGRESS),
        Kind::Layout => ("layout", LAYOUT),
        Kind::TextInput => ("textinput", TEXTINPUT),
        Kind::RichText => ("richtext", RICHTEXT),
        Kind::Toolbar => ("toolbar", TOOLBAR),
        Kind::ColorPicker => ("colorpicker", COLORPICKER),
        Kind::DatePicker => ("datepicker", DATEPICKER),
        Kind::Label => ("label", LABEL),
        Kind::TextArea => ("textarea", TEXTAREA),
        Kind::Table => ("table", TABLE),
        _ => return None,
    })
}

/// Die Schluessel einer Tafel, jeder einmal (deutsch, wie sie gespeichert werden).
pub(super) fn tafel_schluessel(t: Tafel) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for (de, _) in t { if !v.contains(de) { v.push(de); } }
    v
}

/// GUI_DOCK_SET/GET (Bericht 2, F7: bis 2026.54 eine eigene Liste mit
/// eigener Meldung).
pub(super) const DOCK: Tafel = &[("kopf", "header"), ("rand", "margin"), ("abstand", "gap"), ("fuge", "seam")];
/// GUI_WINDOW_GLOW_SET/GET.
pub(super) const GLANZ: Tafel = &[("farbe", "color"), ("dauer", "duration"), ("pause", "repeat"),
    ("pause", "wiederholen"), ("breite", "width"), ("staerke", "strength"), ("staerke", "intensity"),
    ("rand", "border"), ("art", "kind"), ("art", "style"), ("richtung", "direction")];

/// Schluessel, die sich nur abfragen lassen -- sie stehen nicht in der Form.
const NUR_ABFRAGE: &[(&str, &str)] = &[("table", "spalten")];

thread_local! {
    /// Vorgaben je (Art, Schluessel): was ein frisch geladenes Widget dieser
    /// Art liefert -- einmal gemessen, an einer leeren gui.
    static VORGABEN: std::cell::RefCell<HashMap<(String, String), f64>> = std::cell::RefCell::new(HashMap::new());
}

impl Gui {
    /// `GUI_<ART>_SET(w, key$, wert)` fuer jede Art -- der Weg der `.dhform`
    /// zurueck (Bericht 2, F1).
    pub(super) fn einstellung_set(&mut self, art: &str, h: i64, key: &str, v: f64) -> Result<(), String> {
        match art {
            "listbox" => self.list_set(h, key, v),
            "tree" => self.tree_set(h, key, v),
            "filetree" => self.filetree_set(h, key, v),
            "accordion" => self.accordion_set(h, key, v),
            "wizard" => self.wizard_set(h, key, v),
            "tabcontrol" => self.tabcontrol_set(h, key, v != 0.0),
            "timepicker" => self.timepicker_set(h, key, v),
            "slider" => self.slider_set(h, key, v),
            "dropdown" => self.dropdown_set(h, key, v),
            "progress" => self.progress_set(h, key, v),
            "layout" => self.layout_set(h, key, v),
            "textinput" => self.textinput_set(h, key, v),
            "richtext" => self.richtext_set(h, key, v),
            "toolbar" => self.toolbar_set(h, key, v),
            "colorpicker" => self.colorpicker_set(h, key, v),
            "datepicker" => self.datepicker_set(h, key, v),
            "label" => self.label_set(h, key, &v.to_string()),
            "textarea" => self.textarea_set(h, key, v),
            "table" => self.table_set_opt(h, key, v),
            _ => Err(format!("GUI_LOAD: unbekannte Art '{}'", art)),
        }
    }

    /// Die Vorgabe eines Schluessels: gemessen an einem Widget, das aus dem
    /// kleinsten JSON seiner Art geladen ist (so wie GUI_LOAD es baut).
    fn einstellung_vorgabe(art: &str, kind: &str, key: &str) -> f64 {
        let k = (art.to_string(), key.to_string());
        if let Some(v) = VORGABEN.with(|m| m.borrow().get(&k).copied()) { return v; }
        let mut g = Gui::new();
        let win = g.new_window(String::new(), 0, 0, 400, 300);
        let mut j = serde_json::json!({ "kind": kind, "w": 100, "h": 100 });
        if art == "filetree" { j["filetree"] = serde_json::json!({}); }
        let v = match Self::widget_from_json(&j) {
            Ok(w) => {
                g.windows[win as usize].widgets.push(w);
                g.einstellung_get(art, Self::enc_widget(win as usize, 0), key).unwrap_or(f64::NAN)
            }
            Err(_) => f64::NAN,
        };
        VORGABEN.with(|m| m.borrow_mut().insert(k, v));
        v
    }

    /// Die Einstellungen eines Widgets, die von der Vorgabe abweichen, fuer
    /// die `.dhform` -- aus DERSELBEN Tafel wie `GUI_<W>_GET`. Bis 2026.54
    /// schrieb die Form sie nur fuer einen Teil der Arten (9 von 11 des
    /// Textbereichs fehlten, Deckkraft, Wochenbeginn, Schritt, Codefarben).
    pub(super) fn einstellungen_json(&self, wi: usize, idx: usize) -> Option<serde_json::Value> {
        let w = &self.windows[wi].widgets[idx];
        let (art, tafel) = einstellungs_art(w)?;
        let h = Self::enc_widget(wi, idx);
        let mut o = serde_json::Map::new();
        for key in tafel_schluessel(tafel) {
            // Nur zum Abfragen: die Spalten setzt GUI_TABLE_HEADERS.
            if NUR_ABFRAGE.contains(&(art, key)) { continue; }
            let Ok(v) = self.einstellung_get(art, h, key) else { continue };
            let vorgabe = Self::einstellung_vorgabe(art, w.kind.as_str(), key);
            if v != vorgabe { o.insert(key.to_string(), serde_json::json!(v)); }
        }
        if o.is_empty() { None } else { Some(serde_json::Value::Object(o)) }
    }

    /// Die Einstellungen aus der `.dhform` setzen -- nach dem Laden aller
    /// Widgets, ueber dieselben Setter wie das Programm.
    pub(super) fn einstellungen_laden(&mut self, wi: usize, idx: usize, e: &serde_json::Value) -> Result<(), String> {
        let Some(art) = einstellungs_art(&self.windows[wi].widgets[idx]).map(|(a, _)| a) else { return Ok(()) };
        let Some(m) = e.as_object() else { return Ok(()) };
        let h = Self::enc_widget(wi, idx);
        for (k, v) in m {
            if let Some(x) = v.as_f64() {
                // Was der Lader schon gesetzt hat (Textbereich `formatiert`
                // samt Stilen), nicht noch einmal -- ein zweites Setzen baute
                // die Stile neu und verlor die Formate.
                if self.einstellung_get(art, h, k).is_ok_and(|ist| ist == x) { continue; }
                self.einstellung_set(art, h, k, x).map_err(|e| format!("GUI_LOAD: {}", e))?;
            }
        }
        Ok(())
    }
}

impl Gui {
    /// `GUI_<ART>_PLACEHOLDER(w, text$)`: der Hinweis, solange das Widget leer
    /// ist -- fuer jede Art, die einen hat, mit seiner Abfrage
    /// `GUI_<ART>_PLACEHOLDER$` (Bericht A18; bis 2026.53 liess sich der
    /// Hinweis mal nur setzen, mal nur lesen, beim Textfeld nur beim Anlegen).
    pub fn platzhalter_set(&mut self, art: &str, h: i64, text: String) -> Result<(), String> {
        let f = format!("GUI_{}_PLACEHOLDER", art.to_uppercase());
        match art {
            "listbox" => self.list_mut(h, &f)?.leer_text = text,
            "tree" => self.tree_mut(h, &f)?.leer_text = text,
            "table" => self.tbl_mut(h, &f)?.leer_text = text,
            _ => { self.platzhalter_widget(art, h, &f)?; self.wdg_mut(h, &f)?.placeholder = text; }
        }
        Ok(())
    }
    pub fn platzhalter_get(&self, art: &str, h: i64) -> Result<String, String> {
        let f = format!("GUI_{}_PLACEHOLDER$", art.to_uppercase());
        Ok(match art {
            "listbox" => self.list_ref(h, &f)?.list.as_ref().map(|l| l.leer_text.clone()).unwrap_or_default(),
            "tree" => self.tree_ref(h, &f)?.leer_text.clone(),
            "table" => self.tbl_ref(h, &f)?.leer_text.clone(),
            _ => { self.platzhalter_widget(art, h, &f)?; self.wdg(h, &f)?.placeholder.clone() }
        })
    }
    /// Textfeld, Textbereich, Klappliste: der Hinweis steht am Widget.
    fn platzhalter_widget(&self, art: &str, h: i64, f: &str) -> Result<(), String> {
        let w = self.wdg(h, f)?;
        let soll = match art { "textinput" => Kind::TextInput, "textarea" => Kind::TextArea, _ => Kind::Dropdown };
        // Das Textfeld nimmt auch einen Textbereich (wie bisher GUI_TEXTINPUT_PLACEHOLDER$).
        if w.kind == soll || (art == "textinput" && w.kind == Kind::TextArea) { return Ok(()); }
        Err(format!("{}: das Widget ist kein GUI_{}", f, art.to_uppercase()))
    }
}

/// Die Abfragen zu den Settern, die bis 2026.54 keine hatten (Bericht 2,
/// F7; Regel: fehlt zu einem Setter die Abfrage, wird sie gebaut). Ein
/// freigegebenes Fenster ist ein Grabstein: Fragen geht.
impl Gui {
    fn win_ref(&self, h: i64, fn_: &str) -> Result<&Window, String> {
        if h < 0 { return Err(crate::handle::ungueltig(fn_, "GUI_WINDOW", h)); }
        self.windows.get(h as usize).ok_or_else(|| crate::handle::ungueltig(fn_, "GUI_WINDOW", h))
    }
    pub fn widget_font(&self, h: i64) -> Result<i64, String> { Ok(self.wdg(h, "GUI_GET_WIDGET_FONT")?.font) }
    pub fn get_image(&self, h: i64) -> Result<i64, String> {
        let w = self.wdg(h, "GUI_GET_IMAGE")?;
        if !matches!(w.kind, Kind::Image | Kind::Card) { return Err("GUI_GET_IMAGE: das Widget ist kein GUI_IMAGE oder GUI_CARD".into()); }
        Ok(w.sel as i64)
    }
    pub fn widget_tab(&self, h: i64) -> Result<i64, String> { Ok(self.wdg(h, "GUI_GET_TAB")?.tab_page as i64) }
    /// (Sinnbild englisch, Bild-Handle) eines Eintrags der Werkzeugleiste.
    pub fn toolbar_icon(&self, h: i64, i: i64) -> Result<(String, i64), String> {
        let f = "GUI_TOOLBAR_GET_ICON";
        let l = self.tb_ref(h, f)?;
        let n = l.map(|l| l.eintraege.len()).unwrap_or(0);
        let k = super::element(f, "Eintrag", i, n)?;
        let e = &l.unwrap().eintraege[k];
        Ok((if e.symbol.is_empty() { String::new() } else { super::gui_wort_englisch(&e.symbol) }, e.bild))
    }
    pub fn toolbar_text(&self, h: i64, i: i64, tip: bool) -> Result<String, String> {
        let f = if tip { "GUI_TOOLBAR_GET_TIP$" } else { "GUI_TOOLBAR_GET_TEXT$" };
        let l = self.tb_ref(h, f)?;
        let n = l.map(|l| l.eintraege.len()).unwrap_or(0);
        let k = super::element(f, "Eintrag", i, n)?;
        let e = &l.unwrap().eintraege[k];
        Ok(if tip { e.tip.clone() } else { e.text.clone() })
    }
    fn item_ref(&self, h: i64, fn_: &str) -> Result<&MenuItem, String> {
        if h & ITEM_FLAG == 0 { return Err(format!("{}: erwartet einen Menue-Eintrag", fn_)); }
        let (wi, mi, ii) = dec_item(h);
        self.windows.get(wi).and_then(|w| w.menus.get(mi)).and_then(|m| m.items.get(ii))
            .ok_or_else(|| crate::handle::ungueltig(fn_, "GUI_MENU_ITEM", h))
    }
    /// 0 Beschriftung, 1 Kuerzel, 2 Sinnbild (englisch).
    pub fn menu_feld(&self, h: i64, fn_: &str, was: u8) -> Result<String, String> {
        let it = self.item_ref(h, fn_)?;
        Ok(match was {
            0 => it.label.clone(),
            1 => it.kuerzel.clone(),
            _ => if it.sym.is_empty() { String::new() } else { super::gui_wort_englisch(&it.sym) },
        })
    }
    pub fn menu_bild(&self, h: i64) -> Result<i64, String> { Ok(self.item_ref(h, "GUI_MENU_GET_ICON")?.icon) }
    pub fn accordion_height(&self, h: i64, i: i64) -> Result<i64, String> {
        let f = "GUI_ACCORDION_GET_HEIGHT";
        let w = self.akk_ref(h, f)?;
        let k = Self::akk_nr(w, i, f)?;
        let px = w.akk.as_ref().and_then(|a| a.hoehen.get(k).copied()).unwrap_or(0);
        Ok(self.unsk(px) as i64)
    }
    pub fn is_draggable(&self, h: i64) -> Result<bool, String> { Ok(self.wdg(h, "GUI_IS_DRAGGABLE")?.ziehbar) }
    pub fn window_get_title(&self, h: i64) -> Result<String, String> { Ok(self.win_ref(h, "GUI_WINDOW_GET_TITLE$")?.title.clone()) }
    /// 0 verschiebbar, 1 schliessbar, 2 groesse ziehbar, 3 modal.
    pub fn window_flag(&self, h: i64, fn_: &str, was: u8) -> Result<bool, String> {
        let w = self.win_ref(h, fn_)?;
        Ok(match was { 0 => w.movable, 1 => w.closable, 2 => w.resizable, _ => self.modal == Some(h as usize) })
    }
    /// 0 min_w, 1 min_h, 2 max_w, 3 max_h -- logisch.
    pub fn window_masz(&self, h: i64, fn_: &str, was: u8) -> Result<i64, String> {
        let w = self.win_ref(h, fn_)?;
        let px = match was { 0 => w.min_w, 1 => w.min_h, 2 => w.max_w, _ => w.max_h };
        Ok(self.unsk(px) as i64)
    }
    pub fn window_knopf(&self, h: i64, fn_: &str, abbruch: bool) -> Result<i64, String> {
        let w = self.win_ref(h, fn_)?;
        let i = if abbruch { w.cancel_btn } else { w.default_btn };
        Ok(if i < 0 { -1 } else { Self::enc_widget(h as usize, i as usize) })
    }
    pub fn dock_get(&self, win: i64, key: &str) -> Result<i32, String> {
        let f = "GUI_DOCK_GET";
        let k = schluessel(f, key, DOCK)?;
        let d = self.dock_ref(win, f)?;
        let v = match k { "kopf" => d.kopf, "rand" => d.rand, "abstand" => d.abstand, _ => d.fuge };
        Ok(self.unsk(v))
    }
    pub fn window_glow_get(&self, h: i64, key: &str) -> Result<f64, String> {
        let f = "GUI_WINDOW_GLOW_GET";
        let k = schluessel(f, key, GLANZ)?;
        let g = &self.win_ref(h, f)?.glanz;
        Ok(match k {
            "farbe" => g.farbe as f64,
            "dauer" => (g.dauer as f64 * 1000.0).round(),
            "pause" => (g.pause as f64 * 1000.0).round(),
            "breite" => g.breite as f64,
            "staerke" => g.staerke as f64,
            "rand" => if g.rand { 1.0 } else { 0.0 },
            "art" => g.art as f64,
            _ => g.richtung as f64,
        })
    }
    pub fn contrast_mode(&self) -> &'static str {
        match self.kontrast_modus { 1 => "high", 2 => "normal", _ => "system" }
    }
    pub fn cursors_an(&self) -> bool { self.cursors }
    pub fn mnemonics_an(&self) -> bool { self.mnemonics }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schluessel_jede_schreibweise() {
        assert_eq!(schluessel("F", "Multi_Select", LISTBOX), Ok("mehrfachauswahl"));
        assert_eq!(schluessel("F", "MEHRERE", ACCORDION), Ok("mehrere"));
        let e = schluessel("GUI_LISTBOX_SET", "x", LISTBOX).unwrap_err();
        assert_eq!(e, "GUI_LISTBOX_SET: unbekannter Schluessel 'x' -- moeglich sind mehrfachauswahl/multi_select, kaestchen/checkboxes, bearbeitbar/editable");
        assert!(schluessel("F", "q", TABLE).unwrap_err().contains("zebra, gitter/grid"));
    }
}
