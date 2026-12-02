//! Verhaltensbaeume fuer Drachenhauch -- ein eigenes Modul
//! (docs/eigene-module.md): Folgen, Auswahlen, Dekoratoren, Bedingungen
//! und Aktionen aus einer kleinen Textdatei, Tick fuer Tick gerechnet.
//! Die Baeume liest `sprache.rs`, Ausdruecke rechnet `ausdruck.rs`, die
//! Ticks `lauf.rs` (alle ohne Laufzeit pruefbar), hier nur die Anbindung.
//!
//! ```basic
//! IMPORT "behavior"
//! DIM w AS BEHAVIOR = BEHAVIOR_LOAD("wache.behavior")
//! DO
//!     BEHAVIOR_SET(w, "sieht", sieht)
//!     BEHAVIOR_TICK(w, DELTA())
//!     IF BEHAVIOR_ACTION$(w) = "schlagen" AND BEHAVIOR_ACTION_TIME(w) > 0.4 THEN BEHAVIOR_SUCCEED(w)
//! LOOP
//! ```
//!
//! Entwurf: docs/intern/entwurf-modul-behavior.md.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use drachenhauch_modul::{art, befehl, doku, modul, typ, Fehler, Ruf, Wert};

mod ausdruck;
mod lauf;
mod sprache;

use ausdruck::W;
use lauf::Instanz;

const BEHAVIOR: u32 = 0;
const MAX_GROESSE: usize = 4 * 1024 * 1024;

/// Jede neue Instanz bekommt ihren eigenen Keim: 0, 1, 2 ... -- gezaehlt,
/// damit derselbe Ablauf auf jedem System gleich wuerfelt.
static NAECHSTER_KEIM: AtomicU64 = AtomicU64::new(0);

fn neuer_keim() -> u64 { NAECHSTER_KEIM.fetch_add(1, Ordering::Relaxed) }

// ---------------------------------------------------------------- Helfer

fn texte(r: &Ruf, t: &[String]) -> Result<(), Fehler> {
    r.gib_feld(typ::STRING, &t.iter().map(|s| Wert::Text(s.clone())).collect::<Vec<_>>())
}

fn laden(r: &mut Ruf, quelle: &str, name: &str, baum: &str) -> Result<(), Fehler> {
    if quelle.len() > MAX_GROESSE {
        return Err(r.fehler(&format!("{} ist groesser als 4 MB", name)));
    }
    let prog = sprache::lesen(quelle, name).map_err(|m| r.fehler(&m))?;
    let mut i = Instanz::neu(Arc::new(prog), 0, neuer_keim());
    let b = i.baum_von(baum).map_err(|m| r.fehler(&m))?;
    if b != 0 { i.zuruecksetzen(b); }
    r.gib_handle(BEHAVIOR, Box::new(i));
    Ok(())
}

fn text_oder(r: &Ruf, i: usize, vorgabe: &str) -> Result<String, Fehler> {
    if r.anzahl() > i { Ok(r.text(i)?.to_string()) } else { Ok(vorgabe.to_string()) }
}

// --------------------------------------------------------------- Befehle

fn load(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = r.text(0)?.to_string();
    let baum = text_oder(r, 1, "")?;
    let bytes = std::fs::read(&pfad).map_err(|e| r.fehler(&format!("kann {} nicht lesen: {}", pfad, e)))?;
    let quelle = String::from_utf8(bytes).map_err(|_| r.fehler(&format!("{} ist kein UTF-8", pfad)))?;
    laden(r, &quelle, &pfad, &baum)
}

fn new(r: &mut Ruf) -> Result<(), Fehler> {
    let quelle = r.text(0)?.to_string();
    let baum = text_oder(r, 1, "")?;
    let name = text_oder(r, 2, "behavior")?;
    laden(r, &quelle, &name, &baum)
}

fn copy(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    let k = i.kopie(neuer_keim());
    r.gib_handle(BEHAVIOR, Box::new(k));
    Ok(())
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    r.handle_frei(0, BEHAVIOR)?;
    Ok(())
}

fn trees(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    let t: Vec<String> = i.prog.baeume.iter().map(|b| b.name.clone()).collect();
    texte(r, &t)
}

fn tree(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    r.gib_text(&i.prog.baeume[i.baum].name);
    Ok(())
}

fn reset(r: &mut Ruf) -> Result<(), Fehler> {
    let baum = text_oder(r, 1, "")?;
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    let b = i.baum_von(&baum).map_err(|m| r.fehler(&m))?;
    i.zuruecksetzen(b);
    Ok(())
}

fn tick(r: &mut Ruf) -> Result<(), Fehler> {
    let dt = r.zahl(1)?;
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    let st = i.ticken(dt).map_err(|m| r.fehler(&m))?;
    r.gib_text(st.wort());
    Ok(())
}

fn status(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    r.gib_text(i.status.map_or("", |s| s.wort()));
    Ok(())
}

fn action(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    r.gib_text(i.aktion.as_ref().map_or("", |a| a.name.as_str()));
    Ok(())
}

fn action_args(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    let a: &[String] = i.aktion.as_ref().map_or(&[], |a| &a.args);
    texte(r, a)
}

fn action_started(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    r.gib_bool(i.begonnen());
    Ok(())
}

fn action_time(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    r.gib_zahl(i.aktion.as_ref().map_or(0.0, |a| a.zeit));
    Ok(())
}

fn aborted(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    r.gib_text(&i.abgebrochen);
    Ok(())
}

fn succeed(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    i.melden(true).map_err(|m| r.fehler(&m))
}

fn fail(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    i.melden(false).map_err(|m| r.fehler(&m))
}

fn wert_lesen(r: &Ruf, i: usize) -> Result<W, Fehler> {
    match r.arg(i).map(|a| a.typ) {
        Some(typ::BOOLEAN) => Ok(W::Bool(r.schalter(i)?)),
        Some(typ::INTEGER) => Ok(W::Ganz(r.ganz(i)?)),
        Some(typ::FLOAT) => Ok(W::Zahl(r.zahl(i)?)),
        Some(typ::STRING) => Ok(W::Text(r.text(i)?.to_string())),
        _ => Err(r.fehler(&format!("value muss BOOLEAN, INTEGER, FLOAT oder STRING sein (Arg {})", i + 1))),
    }
}

fn set(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?.to_string();
    if !ausdruck::ist_name(&name) {
        return Err(r.fehler(&format!("'{}' ist kein Name einer Variable", name)));
    }
    let w = wert_lesen(r, 2)?;
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    i.setzen(&name, w).map_err(|m| r.fehler(&m))
}

fn get(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?.to_string();
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    match i.lesen(&name) {
        Some(W::Bool(b)) => r.gib_bool(*b),
        Some(W::Ganz(n)) => r.gib_ganz(*n),
        Some(W::Zahl(x)) => r.gib_zahl(*x),
        Some(W::Text(t)) => r.gib_text(t),
        None => return Err(r.fehler(&format!("die Variable {} gibt es nicht", name))),
    }
    Ok(())
}

fn has(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?.to_string();
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    r.gib_bool(i.lesen(&name).is_some());
    Ok(())
}

fn variables(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    let v = i.variablen();
    texte(r, &v)
}

fn nodes(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    let t: Vec<String> = i.prog.baeume[i.baum].knoten.iter().map(|k| k.text.clone()).collect();
    texte(r, &t)
}

fn node_depths(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    let t: Vec<Wert> = i.prog.baeume[i.baum].knoten.iter().map(|k| Wert::Ganz(k.tiefe as i64)).collect();
    r.gib_feld(typ::INTEGER, &t)
}

fn node_status(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    let t: Vec<String> = i.knoten_status().into_iter().map(String::from).collect();
    texte(r, &t)
}

fn line(r: &mut Ruf) -> Result<(), Fehler> {
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    r.gib_ganz(i.zeile_jetzt() as i64);
    Ok(())
}

fn set_seed(r: &mut Ruf) -> Result<(), Fehler> {
    let k = r.ganz(1)?;
    let i: &mut Instanz = r.handle(0, BEHAVIOR)?;
    i.keim(k as u64);
    Ok(())
}

modul!("behavior",
    befehle: [
        befehl!("BEHAVIOR_LOAD", "BEHAVIOR_LOAD(path: STRING, tree: STRING = \"\") AS BEHAVIOR", load),
        befehl!("BEHAVIOR_NEW", "BEHAVIOR_NEW(source: STRING, tree: STRING = \"\", name: STRING = \"behavior\") AS BEHAVIOR", new),
        befehl!("BEHAVIOR_COPY", "BEHAVIOR_COPY(behavior: BEHAVIOR) AS BEHAVIOR", copy),
        befehl!("BEHAVIOR_FREE", "BEHAVIOR_FREE(behavior: BEHAVIOR)", free),
        befehl!("BEHAVIOR_TREES", "BEHAVIOR_TREES(behavior: BEHAVIOR) AS ARRAY OF STRING", trees),
        befehl!("BEHAVIOR_TREE$", "BEHAVIOR_TREE$(behavior: BEHAVIOR) AS STRING", tree),
        befehl!("BEHAVIOR_RESET", "BEHAVIOR_RESET(behavior: BEHAVIOR, tree: STRING = \"\")", reset),
        befehl!("BEHAVIOR_TICK", "BEHAVIOR_TICK(behavior: BEHAVIOR, dt: FLOAT) AS STRING", tick),
        befehl!("BEHAVIOR_STATUS$", "BEHAVIOR_STATUS$(behavior: BEHAVIOR) AS STRING", status),
        befehl!("BEHAVIOR_ACTION$", "BEHAVIOR_ACTION$(behavior: BEHAVIOR) AS STRING", action),
        befehl!("BEHAVIOR_ACTION_ARGS", "BEHAVIOR_ACTION_ARGS(behavior: BEHAVIOR) AS ARRAY OF STRING", action_args),
        befehl!("BEHAVIOR_ACTION_STARTED", "BEHAVIOR_ACTION_STARTED(behavior: BEHAVIOR) AS BOOLEAN", action_started),
        befehl!("BEHAVIOR_ACTION_TIME", "BEHAVIOR_ACTION_TIME(behavior: BEHAVIOR) AS FLOAT", action_time),
        befehl!("BEHAVIOR_ABORTED$", "BEHAVIOR_ABORTED$(behavior: BEHAVIOR) AS STRING", aborted),
        befehl!("BEHAVIOR_SUCCEED", "BEHAVIOR_SUCCEED(behavior: BEHAVIOR)", succeed),
        befehl!("BEHAVIOR_FAIL", "BEHAVIOR_FAIL(behavior: BEHAVIOR)", fail),
        befehl!("BEHAVIOR_SET", "BEHAVIOR_SET(behavior: BEHAVIOR, name: STRING, value)", set),
        befehl!("BEHAVIOR_GET", "BEHAVIOR_GET(behavior: BEHAVIOR, name: STRING)", get),
        befehl!("BEHAVIOR_HAS", "BEHAVIOR_HAS(behavior: BEHAVIOR, name: STRING) AS BOOLEAN", has),
        befehl!("BEHAVIOR_VARIABLES", "BEHAVIOR_VARIABLES(behavior: BEHAVIOR) AS ARRAY OF STRING", variables),
        befehl!("BEHAVIOR_NODES", "BEHAVIOR_NODES(behavior: BEHAVIOR) AS ARRAY OF STRING", nodes),
        befehl!("BEHAVIOR_NODE_DEPTHS", "BEHAVIOR_NODE_DEPTHS(behavior: BEHAVIOR) AS ARRAY OF INTEGER", node_depths),
        befehl!("BEHAVIOR_NODE_STATUS", "BEHAVIOR_NODE_STATUS(behavior: BEHAVIOR) AS ARRAY OF STRING", node_status),
        befehl!("BEHAVIOR_LINE", "BEHAVIOR_LINE(behavior: BEHAVIOR) AS INTEGER", line),
        befehl!("BEHAVIOR_SET_SEED", "BEHAVIOR_SET_SEED(behavior: BEHAVIOR, seed: INTEGER)", set_seed),
    ],
    arten: [art!("BEHAVIOR", "BEHAVIOR_FREE", Instanz)],
    abi: 2);

doku!(
    befehle: [
        ("BEHAVIOR_LOAD", "liest Verhaltensbaeume aus einer Datei (UTF-8) und gibt eine Figur, die tree rechnet (\"\" = der erste Baum)",
                          "reads behavior trees from a file (UTF-8) and returns an agent running tree (\"\" = the first tree)"),
        ("BEHAVIOR_NEW", "wie BEHAVIOR_LOAD aus einem Text; name steht in Fehlern statt der Datei",
                         "like BEHAVIOR_LOAD from a text; name stands in errors instead of the file"),
        ("BEHAVIOR_COPY", "eine weitere Figur mit denselben Baeumen und einer Kopie der Variablen, frisch begonnen",
                          "another agent with the same trees and a copy of the variables, freshly started"),
        ("BEHAVIOR_FREE", "gibt die Figur frei", "frees the agent"),
        ("BEHAVIOR_TREES", "die Namen aller Baeume der Datei", "the names of all trees in the file"),
        ("BEHAVIOR_TREE$", "der Baum, den die Figur rechnet", "the tree the agent runs"),
        ("BEHAVIOR_RESET", "faengt von vorn an (im Baum tree, \"\" = demselben); Variablen bleiben",
                           "starts over (in tree, \"\" = the same); variables stay"),
        ("BEHAVIOR_TICK", "rechnet einen Tick (dt Sekunden seit dem letzten): running, success oder failure",
                          "computes one tick (dt seconds since the last): running, success or failure"),
        ("BEHAVIOR_STATUS$", "was der letzte Tick lieferte, \"\" vor dem ersten", "what the last tick returned, \"\" before the first"),
        ("BEHAVIOR_ACTION$", "die laufende Aktion (do name), \"\" ohne", "the running action (do name), \"\" without"),
        ("BEHAVIOR_ACTION_ARGS", "die Argumente der laufenden Aktion", "the arguments of the running action"),
        ("BEHAVIOR_ACTION_STARTED", "hat die laufende Aktion im letzten Tick begonnen?", "did the running action start in the last tick?"),
        ("BEHAVIOR_ACTION_TIME", "Sekunden, seit die laufende Aktion begann", "seconds since the running action started"),
        ("BEHAVIOR_ABORTED$", "die Aktion, die der letzte Tick abgebrochen hat, \"\" ohne", "the action the last tick aborted, \"\" without"),
        ("BEHAVIOR_SUCCEED", "die laufende Aktion ist gelungen (gilt im naechsten Tick)", "the running action succeeded (counts in the next tick)"),
        ("BEHAVIOR_FAIL", "die laufende Aktion ist gescheitert (gilt im naechsten Tick)", "the running action failed (counts in the next tick)"),
        ("BEHAVIOR_SET", "setzt eine Variable (BOOLEAN, INTEGER, FLOAT oder STRING)", "sets a variable (BOOLEAN, INTEGER, FLOAT or STRING)"),
        ("BEHAVIOR_GET", "der Wert einer Variable", "the value of a variable"),
        ("BEHAVIOR_HAS", "gibt es die Variable?", "does the variable exist?"),
        ("BEHAVIOR_VARIABLES", "die Namen aller Variablen", "the names of all variables"),
        ("BEHAVIOR_NODES", "die Knoten des Baums als Text, in Vorordnung", "the nodes of the tree as text, in preorder"),
        ("BEHAVIOR_NODE_DEPTHS", "die Tiefe jedes Knotens (0 = Wurzel)", "the depth of each node (0 = root)"),
        ("BEHAVIOR_NODE_STATUS", "was jeder Knoten im letzten Tick lieferte, \"\" = nicht dran",
                                 "what each node returned in the last tick, \"\" = not reached"),
        ("BEHAVIOR_LINE", "die Zeile der Quelle zur laufenden Aktion, 0 ohne", "the source line of the running action, 0 without"),
        ("BEHAVIOR_SET_SEED", "Keim fuer random und dice()", "seed for random and dice()"),
    ],
    meldungen: [
        // Laden und Anbindung
        ("{} ist groesser als 4 MB", "{} is larger than 4 MB"),
        ("kann {} nicht lesen: {}", "cannot read {}: {}"),
        ("{} ist kein UTF-8", "{} is not UTF-8"),
        ("value muss BOOLEAN, INTEGER, FLOAT oder STRING sein (Arg {})", "value must be BOOLEAN, INTEGER, FLOAT or STRING (arg {})"),
        ("'{}' ist kein Name einer Variable", "'{}' is not the name of a variable"),
        ("die Variable {} gibt es nicht", "there is no variable {}"),
        ("den Baum {} gibt es nicht", "there is no tree {}"),
        ("es laeuft keine Aktion", "no action is running"),
        // Lesen der Baeume
        ("{ ohne }", "{ without }"),
        ("} ohne {", "} without {"),
        ("{} name = wert -- es fehlt =", "{} name = value -- = is missing"),
        ("{}: '{}' ist kein Name", "{}: '{}' is not a name"),
        ("{} nimmt nichts dazu", "{} takes nothing more"),
        ("do braucht den Namen einer Aktion, nicht '{}'", "do needs the name of an action, not '{}'"),
        ("run braucht den Namen eines Baums, nicht '{}'", "run needs the name of a tree, not '{}'"),
        ("declare steht vor dem ersten Baum", "declare stands before the first tree"),
        ("'{}' kenne ich nicht -- es gibt sequence, select, random, invert, always, repeat, retry, cooldown, timeout, check, do, wait, set, succeed, fail und run",
         "'{}' is unknown -- there are sequence, select, random, invert, always, repeat, retry, cooldown, timeout, check, do, wait, set, succeed, fail and run"),
        ("diese Zeile ist anders eingerueckt als die Knoten ueber ihr", "this line is indented differently from the nodes above it"),
        ("{} braucht einen Knoten darunter (eingerueckt)", "{} needs a node below it (indented)"),
        ("unter {} steht nichts eingerueckt -- Kinder haben nur sequence, select, random und Dekoratoren",
         "nothing stands indented below {} -- only sequence, select, random and decorators have children"),
        ("{} braucht genau einen Knoten darunter, nicht {}", "{} needs exactly one node below it, not {}"),
        ("der Baum {} wird mit run zu gross (mehr als {} Knoten)", "the tree {} grows too large with run (more than {} nodes)"),
        ("der Baum {} enthaelt sich ueber run selbst", "the tree {} contains itself through run"),
        ("die Variable {} ist schon deklariert", "the variable {} is already declared"),
        ("vor dem ersten Baum (tree name) steht nur declare ...", "before the first tree (tree name) only declare ... stands"),
        ("tree braucht einen Namen aus Buchstaben, Ziffern und _: '{}'", "tree needs a name of letters, digits and _: '{}'"),
        ("den Baum {} gibt es schon (Zeile {})", "the tree {} already exists (line {})"),
        ("der Baum {} hat keinen Knoten (eingerueckt darunter)", "the tree {} has no node (indented below it)"),
        ("ein Baum hat genau eine Wurzel -- mehrere Knoten? sequence oder select darueber",
         "a tree has exactly one root -- several nodes? sequence or select above them"),
        ("diese Zeile gehoert zu keinem Baum -- eingerueckt unter tree name?", "this line belongs to no tree -- indented below tree name?"),
        ("die Datei hat keinen Baum (tree name)", "the file has no tree (tree name)"),
        // Ausdruecke
        ("dice braucht mindestens 1, nicht {}", "dice needs at least 1, not {}"),
        ("dice braucht INTEGER, nicht {}", "dice needs INTEGER, not {}"),
        ("abs braucht eine Zahl, nicht {}", "abs needs a number, not {}"),
        ("{} braucht Zahlen, nicht {} und {}", "{} needs numbers, not {} and {}"),
        ("Ueberlauf", "overflow"),
        ("- braucht eine Zahl, nicht {}", "- needs a number, not {}"),
        ("not braucht BOOLEAN, nicht {}", "not needs BOOLEAN, not {}"),
        ("{} braucht BOOLEAN, nicht {}", "{} needs BOOLEAN, not {}"),
        ("Division durch 0", "division by 0"),
        ("{} geht nicht mit {} und {}", "{} does not work with {} and {}"),
        ("{} ist keine Zahl", "{} is not a number"),
        ("{} ist zu gross", "{} is too large"),
        ("ein Text in \"...\" endet nicht", "a text in \"...\" does not end"),
        ("unerwartetes Zeichen '{}' im Ausdruck", "unexpected character '{}' in the expression"),
        ("es fehlt )", ") is missing"),
        ("der Ausdruck endet zu frueh", "the expression ends too early"),
        ("{} steht an der falschen Stelle", "{} stands in the wrong place"),
        ("die Funktion {} gibt es nicht -- es gibt dice, abs, min und max", "there is no function {} -- there are dice, abs, min and max"),
        ("{} braucht 1 Argument, nicht {}", "{} needs 1 argument, not {}"),
        ("{} braucht 2 Argumente, nicht {}", "{} needs 2 arguments, not {}"),
        ("hier fehlt ein Ausdruck", "an expression is missing here"),
        ("nach dem Ausdruck steht noch {}", "after the expression there is still {}"),
        // Ticks
        ("dt muss eine Zahl >= 0 sein, nicht {}", "dt must be a number >= 0, not {}"),
        ("check braucht BOOLEAN, nicht {}", "check needs BOOLEAN, not {}"),
        ("{} braucht eine Zahl (Sekunden), nicht {}", "{} needs a number (seconds), not {}"),
        ("{} braucht Sekunden >= 0, nicht {}", "{} needs seconds >= 0, not {}"),
        ("{} braucht mindestens 1, nicht {}", "{} needs at least 1, not {}"),
        ("{} braucht INTEGER, nicht {}", "{} needs INTEGER, not {}"),
        ("{} ist {}, nicht {}", "{} is {}, not {}"),
    ]);
