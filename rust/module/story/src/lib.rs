//! Dialoge und Erzaehlung fuer Drachenhauch -- ein eigenes Modul
//! (docs/eigene-module.md): eine kleine Textdatei mit Knoten, Zeilen,
//! Antworten, Bedingungen und Variablen, Ereignis fuer Ereignis an das
//! Programm. Die Sprache liest `sprache.rs`, Ausdruecke rechnet
//! `ausdruck.rs`, abgespielt wird in `lauf.rs` (alle ohne Laufzeit
//! pruefbar), hier nur die Anbindung.
//!
//! ```basic
//! IMPORT "story"
//! DIM s AS STORY = STORY_LOAD("taverne.story")
//! STORY_START(s)
//! WHILE STORY_NEXT(s) <> "end"
//!     PRINT STORY_SPEAKER$(s); ": "; STORY_TEXT$(s)
//!     IF STORY_CHOICE_COUNT(s) > 0 THEN STORY_CHOOSE(s, 0)
//! WEND
//! ```
//!
//! Entwurf: docs/intern/entwurf-modul-story.md.

use drachenhauch_modul::{art, befehl, doku, modul, typ, Fehler, Ruf, Wert};

mod ausdruck;
mod lauf;
mod sprache;

use ausdruck::W;
use lauf::{Ereignis, Geschichte, Lage};

const STORY: u32 = 0;
const MAX_GROESSE: usize = 4 * 1024 * 1024;

// ---------------------------------------------------------------- Helfer

fn texte(r: &Ruf, t: &[String]) -> Result<(), Fehler> {
    r.gib_feld(typ::STRING, &t.iter().map(|s| Wert::Text(s.clone())).collect::<Vec<_>>())
}

fn laden(r: &mut Ruf, quelle: &str, name: &str) -> Result<(), Fehler> {
    if quelle.len() > MAX_GROESSE {
        return Err(r.fehler(&format!("{} ist groesser als 4 MB", name)));
    }
    let prog = sprache::lesen(quelle, name).map_err(|m| r.fehler(&m))?;
    r.gib_handle(STORY, Box::new(Geschichte::neu(prog)));
    Ok(())
}

// --------------------------------------------------------------- Befehle

fn load(r: &mut Ruf) -> Result<(), Fehler> {
    let pfad = r.text(0)?.to_string();
    let bytes = std::fs::read(&pfad).map_err(|e| r.fehler(&format!("kann {} nicht lesen: {}", pfad, e)))?;
    let quelle = String::from_utf8(bytes).map_err(|_| r.fehler(&format!("{} ist kein UTF-8", pfad)))?;
    laden(r, &quelle, &pfad)
}

fn new(r: &mut Ruf) -> Result<(), Fehler> {
    let quelle = r.text(0)?.to_string();
    let name = if r.anzahl() > 1 { r.text(1)?.to_string() } else { "story".to_string() };
    laden(r, &quelle, &name)
}

fn free(r: &mut Ruf) -> Result<(), Fehler> {
    r.handle_frei(0, STORY)?;
    Ok(())
}

fn start(r: &mut Ruf) -> Result<(), Fehler> {
    let knoten = if r.anzahl() > 1 { r.text(1)?.to_string() } else { "start".to_string() };
    let g: &mut Geschichte = r.handle(0, STORY)?;
    g.starten(&knoten).map_err(|m| r.fehler(&m))
}

fn next(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Geschichte = r.handle(0, STORY)?;
    let e = g.naechstes().map_err(|m| r.fehler(&m))?;
    r.gib_text(e.wort());
    Ok(())
}

fn speaker(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Geschichte = r.handle(0, STORY)?;
    r.gib_text(&g.sprecher);
    Ok(())
}

fn text(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Geschichte = r.handle(0, STORY)?;
    r.gib_text(&g.text);
    Ok(())
}

fn tags(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Geschichte = r.handle(0, STORY)?;
    texte(r, &g.marken)
}

fn has_tag(r: &mut Ruf) -> Result<(), Fehler> {
    let t = r.text(1)?.trim_start_matches('#').to_lowercase();
    let g: &mut Geschichte = r.handle(0, STORY)?;
    r.gib_bool(g.marken.iter().any(|m| m.to_lowercase() == t));
    Ok(())
}

fn choices(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Geschichte = r.handle(0, STORY)?;
    let t: Vec<String> = g.angebote.iter().map(|a| a.text.clone()).collect();
    texte(r, &t)
}

fn choice_count(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Geschichte = r.handle(0, STORY)?;
    r.gib_ganz(g.angebote.len() as i64);
    Ok(())
}

fn antwort_nr(r: &Ruf, g: &Geschichte, i: i64) -> Result<usize, Fehler> {
    if g.lage != Lage::Wahl {
        return Err(r.fehler("es wartet keine Auswahl"));
    }
    if i < 0 || i as usize >= g.angebote.len() {
        return Err(r.fehler(&format!("Antwort {} gibt es nicht (0 bis {})", i, g.angebote.len() - 1)));
    }
    Ok(i as usize)
}

fn choice_tags(r: &mut Ruf) -> Result<(), Fehler> {
    let i = r.ganz(1)?;
    let g: &mut Geschichte = r.handle(0, STORY)?;
    let i = antwort_nr(r, g, i)?;
    texte(r, &g.angebote[i].marken)
}

fn choose(r: &mut Ruf) -> Result<(), Fehler> {
    let i = r.ganz(1)?;
    let g: &mut Geschichte = r.handle(0, STORY)?;
    g.waehlen(i).map_err(|m| r.fehler(&m))
}

fn command(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Geschichte = r.handle(0, STORY)?;
    r.gib_text(if g.art == Ereignis::Befehl { &g.args[0] } else { "" });
    Ok(())
}

fn command_args(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Geschichte = r.handle(0, STORY)?;
    let a: &[String] = if g.art == Ereignis::Befehl { &g.args[1..] } else { &[] };
    texte(r, a)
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

fn name_pruefen(r: &Ruf, n: &str) -> Result<(), Fehler> {
    if ausdruck::ist_name(n) { Ok(()) } else { Err(r.fehler(&format!("'{}' ist kein Name einer Variable", n))) }
}

fn set(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?.to_string();
    name_pruefen(r, &name)?;
    let w = wert_lesen(r, 2)?;
    let g: &mut Geschichte = r.handle(0, STORY)?;
    g.setzen(&name, w).map_err(|m| r.fehler(&m))
}

fn get(r: &mut Ruf) -> Result<(), Fehler> {
    let name = r.text(1)?.to_string();
    let g: &mut Geschichte = r.handle(0, STORY)?;
    match g.lesen(&name) {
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
    let g: &mut Geschichte = r.handle(0, STORY)?;
    r.gib_bool(g.lesen(&name).is_some());
    Ok(())
}

fn variables(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Geschichte = r.handle(0, STORY)?;
    let v = g.variablen();
    texte(r, &v)
}

fn nodes(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Geschichte = r.handle(0, STORY)?;
    let k: Vec<String> = g.prog.knoten.iter().map(|k| k.name.clone()).collect();
    texte(r, &k)
}

fn node(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Geschichte = r.handle(0, STORY)?;
    r.gib_text(&g.knoten_jetzt());
    Ok(())
}

fn visits(r: &mut Ruf) -> Result<(), Fehler> {
    let k = r.text(1)?.to_string();
    let g: &mut Geschichte = r.handle(0, STORY)?;
    let n = g.besuche_von(&k).map_err(|m| r.fehler(&m))?;
    r.gib_ganz(n);
    Ok(())
}

fn line(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Geschichte = r.handle(0, STORY)?;
    r.gib_ganz(g.zeile_jetzt() as i64);
    Ok(())
}

fn save(r: &mut Ruf) -> Result<(), Fehler> {
    let g: &mut Geschichte = r.handle(0, STORY)?;
    r.gib_text(&g.sichern());
    Ok(())
}

fn restore(r: &mut Ruf) -> Result<(), Fehler> {
    let t = r.text(1)?.to_string();
    let g: &mut Geschichte = r.handle(0, STORY)?;
    g.laden(&t).map_err(|m| r.fehler(&m))
}

fn set_seed(r: &mut Ruf) -> Result<(), Fehler> {
    let k = r.ganz(1)?;
    let g: &mut Geschichte = r.handle(0, STORY)?;
    g.keim(k as u64);
    Ok(())
}

modul!("story",
    befehle: [
        befehl!("STORY_LOAD", "STORY_LOAD(path: STRING) AS STORY", load),
        befehl!("STORY_NEW", "STORY_NEW(source: STRING, name: STRING = \"story\") AS STORY", new),
        befehl!("STORY_FREE", "STORY_FREE(story: STORY)", free),
        befehl!("STORY_START", "STORY_START(story: STORY, node: STRING = \"start\")", start),
        befehl!("STORY_NEXT", "STORY_NEXT(story: STORY) AS STRING", next),
        befehl!("STORY_SPEAKER$", "STORY_SPEAKER$(story: STORY) AS STRING", speaker),
        befehl!("STORY_TEXT$", "STORY_TEXT$(story: STORY) AS STRING", text),
        befehl!("STORY_TAGS", "STORY_TAGS(story: STORY) AS ARRAY OF STRING", tags),
        befehl!("STORY_HAS_TAG", "STORY_HAS_TAG(story: STORY, tag: STRING) AS BOOLEAN", has_tag),
        befehl!("STORY_CHOICES", "STORY_CHOICES(story: STORY) AS ARRAY OF STRING", choices),
        befehl!("STORY_CHOICE_COUNT", "STORY_CHOICE_COUNT(story: STORY) AS INTEGER", choice_count),
        befehl!("STORY_CHOICE_TAGS", "STORY_CHOICE_TAGS(story: STORY, index: INTEGER) AS ARRAY OF STRING", choice_tags),
        befehl!("STORY_CHOOSE", "STORY_CHOOSE(story: STORY, index: INTEGER)", choose),
        befehl!("STORY_COMMAND$", "STORY_COMMAND$(story: STORY) AS STRING", command),
        befehl!("STORY_COMMAND_ARGS", "STORY_COMMAND_ARGS(story: STORY) AS ARRAY OF STRING", command_args),
        befehl!("STORY_SET", "STORY_SET(story: STORY, name: STRING, value)", set),
        befehl!("STORY_GET", "STORY_GET(story: STORY, name: STRING)", get),
        befehl!("STORY_HAS", "STORY_HAS(story: STORY, name: STRING) AS BOOLEAN", has),
        befehl!("STORY_VARIABLES", "STORY_VARIABLES(story: STORY) AS ARRAY OF STRING", variables),
        befehl!("STORY_NODES", "STORY_NODES(story: STORY) AS ARRAY OF STRING", nodes),
        befehl!("STORY_NODE$", "STORY_NODE$(story: STORY) AS STRING", node),
        befehl!("STORY_VISITS", "STORY_VISITS(story: STORY, node: STRING) AS INTEGER", visits),
        befehl!("STORY_LINE", "STORY_LINE(story: STORY) AS INTEGER", line),
        befehl!("STORY_SAVE$", "STORY_SAVE$(story: STORY) AS STRING", save),
        befehl!("STORY_RESTORE", "STORY_RESTORE(story: STORY, state: STRING)", restore),
        befehl!("STORY_SET_SEED", "STORY_SET_SEED(story: STORY, seed: INTEGER)", set_seed),
    ],
    arten: [art!("STORY", "STORY_FREE", Geschichte)],
    abi: 2);

doku!(
    befehle: [
        ("STORY_LOAD", "liest eine Geschichte aus einer Datei (UTF-8); Fehler nennen Datei und Zeile",
                       "reads a story from a file (UTF-8); errors name file and line"),
        ("STORY_NEW", "liest eine Geschichte aus einem Text; name steht in Fehlern statt der Datei",
                      "reads a story from a text; name stands in errors instead of the file"),
        ("STORY_FREE", "gibt die Geschichte frei", "frees the story"),
        ("STORY_START", "beginnt beim Knoten node; Variablen und Besuche bleiben", "starts at node; variables and visits stay"),
        ("STORY_NEXT", "rechnet bis zum naechsten Ereignis: line, choices, command oder end",
                       "computes up to the next event: line, choices, command or end"),
        ("STORY_SPEAKER$", "wer die Zeile spricht, \"\" = Erzaehler", "who speaks the line, \"\" = narrator"),
        ("STORY_TEXT$", "der Text der Zeile (beim Befehl: der ganze Befehl)", "the text of the line (for a command: the whole command)"),
        ("STORY_TAGS", "die Marken (#wort) der Zeile", "the tags (#word) of the line"),
        ("STORY_HAS_TAG", "hat die Zeile die Marke tag?", "does the line have the tag?"),
        ("STORY_CHOICES", "die angebotenen Antworten", "the offered answers"),
        ("STORY_CHOICE_COUNT", "wie viele Antworten angeboten werden", "how many answers are offered"),
        ("STORY_CHOICE_TAGS", "die Marken der Antwort index (ab 0)", "the tags of answer index (from 0)"),
        ("STORY_CHOOSE", "nimmt die Antwort index (ab 0)", "takes answer index (from 0)"),
        ("STORY_COMMAND$", "der Name des eigenen Befehls (<<name ...>>)", "the name of the own command (<<name ...>>)"),
        ("STORY_COMMAND_ARGS", "die Argumente des eigenen Befehls", "the arguments of the own command"),
        ("STORY_SET", "setzt eine Variable (BOOLEAN, INTEGER, FLOAT oder STRING)", "sets a variable (BOOLEAN, INTEGER, FLOAT or STRING)"),
        ("STORY_GET", "der Wert einer Variable", "the value of a variable"),
        ("STORY_HAS", "gibt es die Variable?", "does the variable exist?"),
        ("STORY_VARIABLES", "die Namen aller Variablen", "the names of all variables"),
        ("STORY_NODES", "die Namen aller Knoten", "the names of all nodes"),
        ("STORY_NODE$", "der Knoten des aktuellen Ereignisses", "the node of the current event"),
        ("STORY_VISITS", "wie oft der Knoten betreten wurde", "how often the node was entered"),
        ("STORY_LINE", "die Zeile der Quelle zum aktuellen Ereignis, 0 ohne", "the source line of the current event, 0 without"),
        ("STORY_SAVE$", "der Spielstand als Text: Variablen, Besuche, gewaehlte <<once>>, Stelle",
                        "the state as text: variables, visits, chosen <<once>>, position"),
        ("STORY_RESTORE", "liest einen Spielstand von STORY_SAVE$", "reads a state from STORY_SAVE$"),
        ("STORY_SET_SEED", "Keim fuer dice()", "seed for dice()"),
    ],
    meldungen: [
        // Laden und Anbindung
        ("{} ist groesser als 4 MB", "{} is larger than 4 MB"),
        ("kann {} nicht lesen: {}", "cannot read {}: {}"),
        ("{} ist kein UTF-8", "{} is not UTF-8"),
        ("es wartet keine Auswahl", "no choice is waiting"),
        ("Antwort {} gibt es nicht (0 bis {})", "there is no answer {} (0 to {})"),
        ("value muss BOOLEAN, INTEGER, FLOAT oder STRING sein (Arg {})", "value must be BOOLEAN, INTEGER, FLOAT or STRING (arg {})"),
        ("'{}' ist kein Name einer Variable", "'{}' is not the name of a variable"),
        ("die Variable {} gibt es nicht", "there is no variable {}"),
        // Lesen der Geschichte
        ("ein Knoten braucht einen Namen aus Buchstaben, Ziffern und _: '{}'", "a node needs a name of letters, digits and _: '{}'"),
        ("{ ohne }", "{ without }"),
        ("} ohne {", "} without {"),
        ("zweimal <<if>> an einer Zeile", "<<if>> twice on one line"),
        ("am Ende einer Antwort geht nur <<if ...>> oder <<once>>, nicht <<{}>>", "at the end of an answer only <<if ...>> or <<once>> go, not <<{}>>"),
        ("am Ende einer Zeile geht nur <<if ...>>, nicht <<{}>>", "at the end of a line only <<if ...>> goes, not <<{}>>"),
        ("<<...>> steht in einer Zeile nur am Ende (if, once) -- \\<< fuer << im Text", "<<...>> stands in a line only at the end (if, once) -- \\<< for << in the text"),
        ("<<{}>> braucht den Namen eines Knotens, nicht '{}'", "<<{}>> needs the name of a node, not '{}'"),
        ("<<{}>> ohne <<if>>", "<<{}>> without <<if>>"),
        ("<<declare>> steht vor dem ersten Knoten", "<<declare>> stands before the first node"),
        ("<<{}>> nimmt nichts dazu", "<<{}>> takes nothing more"),
        ("<<once>> gehoert ans Ende einer Antwort (-> Text <<once>>)", "<<once>> belongs at the end of an answer (-> text <<once>>)"),
        ("<<>> ist leer", "<<>> is empty"),
        ("zu diesem <<if>> fehlt <<endif>>", "this <<if>> lacks <<endif>>"),
        ("<<else>> nimmt nichts dazu -- <<elseif ...>>?", "<<else>> takes nothing more -- <<elseif ...>>?"),
        ("<<{}>> nach <<else>>", "<<{}>> after <<else>>"),
        ("eine Antwort ohne Text", "an answer without text"),
        ("<<{} name = wert>> -- es fehlt =", "<<{} name = value>> -- = is missing"),
        ("<<{}>>: '{}' ist kein Name", "<<{}>>: '{}' is not a name"),
        ("die Variable {} ist schon deklariert", "the variable {} is already declared"),
        ("vor dem ersten Knoten (=== name) steht nur <<declare ...>>", "before the first node (=== name) only <<declare ...>> stands"),
        ("den Knoten {} gibt es schon (Zeile {})", "the node {} already exists (line {})"),
        ("die Geschichte hat keinen Knoten (=== name)", "the story has no node (=== name)"),
        ("den Knoten {} gibt es nicht", "there is no node {}"),
        // Ausdruecke
        ("visited und visits brauchen den Namen eines Knotens, nicht {}", "visited and visits need the name of a node, not {}"),
        ("dice braucht mindestens 1, nicht {}", "dice needs at least 1, not {}"),
        ("dice braucht INTEGER, nicht {}", "dice needs INTEGER, not {}"),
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
        ("{} steht an der falschen Stelle", "{} stands in the wrong place"),
        ("die Funktion {} gibt es nicht -- es gibt visited, visits und dice", "there is no function {} -- there are visited, visits and dice"),
        ("{} braucht 1 Argument, nicht {}", "{} needs 1 argument, not {}"),
        ("hier fehlt ein Ausdruck", "an expression is missing here"),
        ("nach dem Ausdruck steht noch {}", "after the expression there is still {}"),
        // Ablauf
        ("erst STORY_START", "first STORY_START"),
        ("die Auswahl wartet -- erst STORY_CHOOSE", "the choice is waiting -- first STORY_CHOOSE"),
        ("mehr als 100 <<detour>> ineinander", "more than 100 <<detour>> inside each other"),
        ("mehr als 1000000 Schritte ohne Zeile, Auswahl oder Befehl -- eine Schleife aus <<jump>>?", "more than 1000000 steps without line, choice or command -- a loop of <<jump>>?"),
        ("eine Bedingung braucht BOOLEAN, nicht {}", "a condition needs BOOLEAN, not {}"),
        ("ein Sprungziel ist der Name eines Knotens (STRING), nicht {}", "a jump target is the name of a node (STRING), not {}"),
        ("{} ist {}, nicht {}", "{} is {}, not {}"),
        // Spielstand
        ("Zeile {} des Spielstands ist kaputt: {}", "line {} of the state is broken: {}"),
        ("den Knoten {} gibt es in dieser Geschichte nicht", "there is no node {} in this story"),
        ("der Spielstand passt nicht zum Knoten {} (geaendert?)", "the state does not fit the node {} (changed?)"),
        ("Spielstand Fassung {} kenne ich nicht", "state version {} is unknown"),
        ("das ist kein Spielstand von STORY_SAVE$", "this is not a state from STORY_SAVE$"),
    ]);
