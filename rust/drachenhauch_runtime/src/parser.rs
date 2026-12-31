//! Recursive-Descent-Parser fuer Drachenhauch -- Rust-Port von
//! `drachenhauch/parser.py`. Stufe 2 der Front-End-Portierung. Verifiziert gegen
//! Python via `dhrt --ast` (AST als kanonisches JSON) -- siehe
//! `tests/test_rust_parser_parity.rs`/`.py`.

use std::collections::HashSet;

use crate::ast::{CaseMatch, CaseVal, Node, NumV, Param};
use crate::lexer::{Token, Tt, Val};

pub struct ParseError {
    pub msg: String,
    pub line: usize,
    pub col: usize,
}
type R<T> = Result<T, ParseError>;

fn compound_op(tt: Tt) -> Option<&'static str> {
    match tt {
        Tt::PlusEq => Some("+"),
        Tt::MinusEq => Some("-"),
        Tt::StarEq => Some("*"),
        Tt::SlashEq => Some("/"),
        _ => None,
    }
}
fn is_assign_op(tt: Tt) -> bool {
    matches!(tt, Tt::Eq | Tt::PlusEq | Tt::MinusEq | Tt::StarEq | Tt::SlashEq)
}
fn type_token(tt: Tt) -> Option<&'static str> {
    Some(match tt {
        Tt::Integer => "integer", Tt::Float => "float", Tt::StringType => "string",
        Tt::Boolean => "boolean", Tt::Tuple => "tuple", Tt::Funcref => "funcref",
        Tt::Coroutine => "coroutine",
        _ => return None,
    })
}
fn operator_name(tt: Tt) -> Option<&'static str> {
    Some(match tt {
        Tt::Plus => "__op_add__", Tt::Minus => "__op_sub__", Tt::StarT => "__op_mul__",
        Tt::Slash => "__op_div__", Tt::Mod => "__op_mod__", Tt::Eq => "__op_eq__",
        Tt::Neq => "__op_ne__", Tt::Lt => "__op_lt__", Tt::Gt => "__op_gt__",
        Tt::Leq => "__op_le__", Tt::Geq => "__op_ge__",
        _ => return None,
    })
}

/// String-Wert eines Tokens (IDENT/Keyword/Operator), sonst leer.
fn sval(t: &Token) -> String {
    match &t.val { Val::Str(s) => s.clone(), _ => String::new() }
}

pub struct Parser {
    toks: Vec<Token>,
    pos: usize,
    enum_names: HashSet<String>,
    with_counter: usize,
    with_stack: Vec<String>,
    /// WP I.1: Namen, die mit `PRIVATE` deklariert wurden (Zeile, lowercase).
    /// Steht neben dem Baum statt darin -- siehe `private_decl`.
    privat: Vec<(u32, String)>,
    /// Offene Schleifen und Unterprogramme, innerstes zuletzt -- fuer
    /// `EXIT FOR/DO/WHILE/SUB` (Umstieg aus anderen BASICs). Ein EXIT, das
    /// nicht zur INNERSTEN Schleife passt, ist ein Fehler statt still das
    /// Falsche zu verlassen.
    bloecke: Vec<&'static str>,
    /// Warnungen, die nur der Parser sehen kann, weil der Baum keine Klammern
    /// mehr kennt (`a BAND b + c`, siehe `vorrang_pruefen`). Zeile, Text.
    warnungen: Vec<(u32, String)>,
    /// Wie tief der Ausdruck gerade verschachtelt ist (`tiefer`).
    ausdruck_tiefe: u32,
}

/// So tief darf ein Ausdruck verschachtelt sein. Eine Ebene kostet einige KB
/// Stapel; gemessen am kleinsten, auf dem gelesen wird (8 MB unter Linux).
const AUSDRUCK_TIEFE_MAX: u32 = 500;

impl Parser {
    pub fn new(toks: Vec<Token>) -> Self {
        Parser { toks, pos: 0, enum_names: HashSet::new(),
                 with_counter: 0, with_stack: Vec::new(), privat: Vec::new(),
                 bloecke: Vec::new(), warnungen: Vec::new(), ausdruck_tiefe: 0 }
    }

    /// Die Warnungen dieses Laufs (Zeile, Text). Erst nach `parse()` gefuellt.
    pub fn warnungen(&self) -> &[(u32, String)] { &self.warnungen }

    /// Die `PRIVATE`-Namen dieses Laufs. Erst nach `parse()` gefuellt.
    pub fn private_namen(&self) -> &[(u32, String)] { &self.privat }

    fn peek(&self, off: usize) -> &Token {
        let i = self.pos + off;
        if i >= self.toks.len() { self.toks.last().unwrap() } else { &self.toks[i] }
    }
    fn tt(&self, off: usize) -> Tt { self.peek(off).tt }
    fn at_end(&self) -> bool { self.tt(0) == Tt::Eof }
    fn check(&self, t: Tt) -> bool { self.tt(0) == t }
    fn checks(&self, ts: &[Tt]) -> bool { ts.contains(&self.tt(0)) }

    /// Konsumiert und liefert das Token, wenn der Typ passt.
    fn eat(&mut self, t: Tt) -> Option<Token> {
        if self.tt(0) == t { let tok = self.peek(0).clone(); self.pos += 1; Some(tok) }
        else { None }
    }
    fn matches(&mut self, t: Tt) -> bool { self.eat(t).is_some() }

    fn expect(&mut self, t: Tt, msg: &str) -> R<Token> {
        if self.tt(0) == t { let tok = self.peek(0).clone(); self.pos += 1; Ok(tok) }
        else {
            let a = self.peek(0);
            // Leere `msg` (viele Call-Sites geben "" bei bereits per match/check
            // abgesicherten Erwartungen) faellt auf eine generische, aber nie
            // ganz leere Meldung zurueck -- verhindert stumme "zeile:spalte: "
            // Fehler an tatsaechlich erreichbaren Stellen (z.B. fehlende ')'/'=').
            let text = if msg.is_empty() { format!("Erwartet {:?}", t) } else { msg.to_string() };
            Err(ParseError { msg: text, line: a.line, col: a.col })
        }
    }

    /// Das Wort hinter END, das einen Block schliesst (`END IF`, `END SUB` ...).
    /// Steht dort ein anderes, ist das eigene noch offen -- und so sagt es die
    /// Meldung. Frueher hiess es "Erwartet IF nach END", was sich las, als
    /// fehle ein IF, waehrend in Wahrheit das END IF fehlte.
    fn end_wort(&mut self, t: Tt, wort: &str) -> R<Token> {
        if self.tt(0) == t { let tok = self.peek(0).clone(); self.pos += 1; return Ok(tok); }
        let a = self.peek(0);
        let anders = a.tt.name();
        let msg = if anders.chars().all(|c| c.is_ascii_uppercase()) && !matches!(a.tt, Tt::Newline | Tt::Eof) {
            format!("END {} fehlt -- hier steht END {}, aber das {} davor ist noch offen", wort, anders, wort)
        } else {
            format!("Erwartet END {}", wort)
        };
        Err(ParseError { msg, line: a.line, col: a.col })
    }

    fn err<T>(&self, msg: &str) -> R<T> {
        let a = self.peek(0);
        Err(ParseError { msg: msg.to_string(), line: a.line, col: a.col })
    }

    fn skip_newlines(&mut self) {
        while self.matches(Tt::Newline) || self.matches(Tt::Colon) {}
    }

    fn consume_terminator(&mut self) -> R<()> {
        if self.check(Tt::Newline) || self.check(Tt::Colon) {
            while self.matches(Tt::Newline) || self.matches(Tt::Colon) {}
            return Ok(());
        }
        if self.at_end() { return Ok(()); }
        self.err("Erwartet Zeilenende")
    }

    // ------------------------------------------------------ Eintritt
    pub fn parse(&mut self) -> R<Node> {
        self.skip_newlines();
        let mut stmts = Vec::new();
        while !self.at_end() {
            stmts.push(self.statement()?);
            self.skip_newlines();
        }
        Ok(Node::Program { statements: stmts })
    }

    fn statement(&mut self) -> R<Node> {
        // Quell-Zeile des ersten Tokens merken und das Statement damit umhuellen
        // (Stufe B: fuer lines[] -> Profiler/Debugger/Laufzeitfehler-Zeilen).
        let line = self.peek(0).line as u32;
        let start = self.pos;
        let body = match self.statement_inner() {
            Ok(b) => b,
            Err(e) => {
                // Nur wenn der Fehler in DERSELBEN Zeile sitzt -- sonst kam er
                // aus einem inneren Block und hat dort schon seinen Hinweis.
                let zeile = self.toks[start.min(self.toks.len() - 1)].line;
                if e.line == zeile {
                    // Die Anweisung selbst, dann jede hinter THEN/ELSE/`:` in
                    // derselben Zeile (`IF i < 3 THEN GOTO oben`).
                    let mut stellen = vec![start];
                    let mut k = start;
                    while k < self.toks.len() && self.toks[k].line == zeile && k <= self.pos {
                        if matches!(self.toks[k].tt, Tt::Then | Tt::Else | Tt::Colon) { stellen.push(k + 1); }
                        k += 1;
                    }
                    for s in stellen {
                        if let Some(h) = self.umsteiger_hinweis(s, &e.msg) {
                            return Err(ParseError { msg: h, line: e.line, col: e.col });
                        }
                    }
                }
                return Err(e);
            }
        };
        Ok(Node::Stmt { line, body: Box::new(body) })
    }

    /// Ein Satz fuer Anweisungen, die man aus QBasic, VB oder Blitz kennt und
    /// die es in Drachenhauch nicht (so) gibt. Ohne ihn bleibt es bei
    /// "Erwartet Zeilenende" -- was genau NICHTS darueber sagt, was zu tun ist.
    fn umsteiger_hinweis(&self, start: usize, meldung: &str) -> Option<String> {
        let tok = |i: usize| self.toks.get(start + i);
        let tt = |i: usize| tok(i).map(|t| t.tt).unwrap_or(Tt::Eof);
        let wort = |i: usize| tok(i).map(|t| if t.tt == Tt::Ident { sval(t) } else { String::new() })
            .unwrap_or_default();
        let w0 = wort(0);
        let h: &str = match w0.as_str() {
            "goto" | "gosub" =>
                "GOTO und GOSUB gibt es in Drachenhauch nicht. Wiederholen: WHILE, DO ... LOOP oder FOR; \
                 ein benanntes Stueck Code: SUB name() ... END SUB, aufgerufen mit name()",
            "redim" =>
                "REDIM gibt es nicht. Ein Feld ohne feste Groesse (DIM a AS ARRAY OF INTEGER) waechst mit \
                 ARRAY_PUSH(a, wert); fuer eine neue Groesse: DIM a[n] AS INTEGER noch einmal",
            "type" if tt(1) == Tt::Ident =>
                "TYPE ... END TYPE heisst in Drachenhauch STRUCT ... END STRUCT, die Felder mit DIM: \
                 STRUCT Punkt / DIM x AS INTEGER / END STRUCT",
            "def" =>
                "DEF FN gibt es nicht -- FUNCTION name(x AS INTEGER) AS INTEGER ... RETURN wert ... END FUNCTION",
            "on" =>
                "ON ERROR / ON ... GOTO gibt es nicht. Fehler faengt TRY ... CATCH meldung ... END TRY, \
                 Verzweigen nach einer Zahl SELECT CASE",
            "line" if tt(1) == Tt::Input =>
                "LINE INPUT gibt es nicht -- INPUT liest schon die ganze Zeile, wenn die Variable ein STRING ist",
            "open" if tt(1) == Tt::Str =>
                "OPEN ... AS #1 gibt es nicht. Dateien: f = FILE_OPEN(\"name.txt\", \"w\") (r/w/a), \
                 FILE_WRITE_LINE(f, text), FILE_READ_LINE$(f), FILE_CLOSE(f) -- oder alles auf einmal mit FILE_WRITE/FILE_READ_LINES",
            "endif" => "END IF schreibt man in zwei Woertern",
            "screen" if tt(1) == Tt::Number =>
                "Bildschirmmodi wie SCREEN 12 gibt es nicht -- ein Fenster oeffnet SCREEN(breite, hoehe, \"Titel\")",
            "line" if tt(1) == Tt::Lparen && meldung == "Erwartet Zeilenende" =>
                "LINE (x1, y1)-(x2, y2) heisst hier LINE(x1, y1, x2, y2, farbe); ein Rechteck: RECT(...) bzw. gefuellt BOX(...)",
            "circle" | "pset" | "paint" if tt(1) == Tt::Lparen && meldung == "Erwartet Zeilenende" =>
                "Die Koordinaten stehen mit in der Klammer: CIRCLE(x, y, radius, farbe), PLOT(x, y, farbe)",
            "endwhile" => "END WHILE (oder WEND) schreibt man in zwei Woertern",
            "endsub" => "END SUB schreibt man in zwei Woertern",
            "endfunction" => "END FUNCTION schreibt man in zwei Woertern",
            "endselect" => "END SELECT schreibt man in zwei Woertern",
            "mid$" if meldung.starts_with("'='") =>
                "MID$ kann nichts ersetzen, nur lesen. Stattdessen den Text neu zusammensetzen: \
                 s = LEFT$(s, i) + neu + MID$(s, i + LEN(neu)) (MID$ zaehlt ab 0)",
            _ => "",
        };
        if !h.is_empty() { return Some(h.to_string()); }
        // XOR/EQV/IMP irgendwo in der Zeile.
        let mut k = start;
        while let Some(t) = self.toks.get(k) {
            if t.tt == Tt::Newline || t.tt == Tt::Eof { break; }
            if t.tt == Tt::Ident && matches!(sval(t).as_str(), "xor" | "eqv" | "imp") {
                return Some(format!("{} gibt es nicht -- fuer Bits BXOR, fuer Wahrheitswerte a <> b (entweder-oder)",
                                    sval(t).to_uppercase()));
            }
            k += 1;
        }
        // `"{\"a\": 1}"` -- in einer normalen Zeichenkette bleibt der
        // Rueckstrich woertlich, die Zeichenkette endet also am `"` dahinter.
        // Typisch bei JSON von Hand.
        let mut k = start;
        while let Some(t) = self.toks.get(k) {
            if t.tt == Tt::Newline || t.tt == Tt::Eof { break; }
            if t.tt == Tt::Str && sval(t).ends_with('\\') {
                return Some("Ein Anfuehrungszeichen IN einer Zeichenkette braucht ein ! davor: !\"{\\\"a\\\": 1}\" -- \
                             sonst endet die Zeichenkette am \\\" (der Rueckstrich bleibt woertlich)".to_string());
            }
            k += 1;
        }
        if tt(0) == Tt::Number && meldung == "Erwartet Zeilenende" {
            return Some("Zeilennummern gibt es in Drachenhauch nicht -- die Zeile beginnt direkt mit dem Befehl".into());
        }
        if tt(0) == Tt::Print && wort(1) == "using" {
            return Some("PRINT USING gibt es nicht -- PRINT FORMAT$(wert, \"%6.2f\") oder f\"{wert:.2f}\"".into());
        }
        // `LOCATE 1, 1`, `COLOR 14`, `SLEEP 100`, `meineSub 5`: ein Name,
        // dahinter gleich ein Wert. In Drachenhauch stehen Argumente IMMER in
        // Klammern.
        if tt(0) == Tt::Ident && meldung == "Erwartet Zeilenende"
            && matches!(tt(1), Tt::Number | Tt::Str | Tt::Ident | Tt::Minus | Tt::True | Tt::False) {
            return Some(format!(
                "Befehle und SUBs bekommen ihre Werte in Klammern: {}(...) -- ohne Klammern ist '{}' nur ein Name",
                w0.to_uppercase(), w0));
        }
        None
    }

    /// `PRIVATE` VOR einer Deklaration: der Name wird nur im Namensraum
    /// versteckt, sonst aendert sich nichts.
    ///
    /// Bewusst KEIN AST-Feld. Der Rust- und der Python-Parser werden Feld fuer
    /// Feld gegeneinander geprueft (`test_rust_parser_parity.py`); ein neues
    /// Feld an vier Knotenarten waere in beiden Baeumen nachzuziehen. Der Name
    /// wandert stattdessen in eine Liste neben dem Baum -- die einzige Stelle,
    /// die ihn braucht, ist `namensraum.rs`.
    fn private_decl(&mut self) -> R<Node> {
        let zeile = self.peek(0).line as u32;
        self.expect(Tt::Private, "PRIVATE")?;
        let knoten = self.statement_inner()?;
        let name = match &knoten {
            Node::FunctionDecl { name, .. } | Node::SubDecl { name, .. }
            | Node::Dim { name, .. } | Node::Const { name, .. } => Some(name.clone()),
            Node::MultiDim { dims } => {
                for d in dims {
                    if let Node::Dim { name, .. } = d {
                        self.privat.push((zeile, name.to_lowercase()));
                    }
                }
                None
            }
            _ => return self.err("PRIVATE steht vor SUB, FUNCTION, DIM oder CONST"),
        };
        if let Some(n) = name {
            self.privat.push((zeile, n.to_lowercase()));
        }
        Ok(knoten)
    }

    /// Steht hier ein `END` allein auf seiner Zeile?
    fn ist_programm_ende(&self) -> bool {
        self.tt(0) == Tt::End && matches!(self.tt(1), Tt::Newline | Tt::Colon | Tt::Eof)
    }

    /// `EXIT FOR` / `EXIT DO` / `EXIT WHILE` / `EXIT SUB` -- aus anderen
    /// BASICs gewohnt. Wird zu BREAK bzw. RETURN, aber nur, wenn die Art zur
    /// INNERSTEN Schleife passt: `EXIT FOR` in einer WHILE innerhalb einer
    /// FOR verliesse sonst still die falsche. Ohne Zeilenabschluss (den
    /// verbraucht der Aufrufer, wie bei den anderen Einzeiler-Kernen).
    fn ist_exit(&self) -> bool {
        self.check(Tt::Ident) && sval(self.peek(0)) == "exit"
            && (matches!(self.tt(1), Tt::For | Tt::While | Tt::Repeat | Tt::Sub | Tt::Function)
                || (self.tt(1) == Tt::Ident && sval(self.peek(1)) == "do"))
    }

    fn exit_kern(&mut self) -> R<Node> {
        self.pos += 1;   // 'exit'
        let art: &'static str = match self.tt(0) {
            Tt::For => "for", Tt::While => "while", Tt::Repeat => "repeat",
            Tt::Sub => "sub", Tt::Function => "function",
            _ => "do",
        };
        let wort = art.to_uppercase();
        let ist_schleife = |b: &str| matches!(b, "for" | "while" | "repeat" | "do");
        if art == "sub" || art == "function" {
            let innen = self.bloecke.iter().rev().find(|b| !ist_schleife(b)).copied();
            return match innen {
                None => self.err(&format!("EXIT {} steht in keinem Unterprogramm", wort)),
                Some("sub") if art == "sub" => { self.pos += 1; Ok(Node::Return(None)) }
                Some("function") if art == "function" => self.err(
                    "EXIT FUNCTION gibt es in Drachenhauch nicht -- eine FUNCTION liefert ihren Wert mit RETURN wert"),
                Some(b) => self.err(&format!("EXIT {} steht in einer {} -- das passt nicht zusammen",
                                             wort, b.to_uppercase())),
            };
        }
        match self.bloecke.last().copied() {
            Some(b) if b == art => { self.pos += 1; Ok(Node::Break) }
            Some(b) if ist_schleife(b) => self.err(&format!(
                "EXIT {} -- die innerste Schleife ist aber eine {}-Schleife. BREAK verlaesst immer die innerste",
                wort, b.to_uppercase())),
            _ => self.err(&format!("EXIT {} steht in keiner {}-Schleife", wort, wort)),
        }
    }

    /// `CONTINUE`, auch `CONTINUE FOR` / `WHILE` / `DO` / `REPEAT` wie in
    /// FreeBASIC und VB. Die Art ist nur eine Zusage: sie muss zur INNERSTEN
    /// Schleife passen (wie bei `exit_kern`), denn CONTINUE meint immer die.
    /// Ohne Zeilenabschluss, den verbraucht der Aufrufer.
    fn continue_kern(&mut self) -> R<Node> {
        self.expect(Tt::Continue, "")?;
        let art: &'static str = match self.tt(0) {
            Tt::For => "for", Tt::While => "while", Tt::Repeat => "repeat",
            Tt::Ident if sval(self.peek(0)) == "do" => "do",
            _ => return Ok(Node::Continue),
        };
        let wort = art.to_uppercase();
        match self.bloecke.last().copied() {
            Some(b) if b == art => { self.pos += 1; Ok(Node::Continue) }
            Some(b) if matches!(b, "for" | "while" | "repeat" | "do") => self.err(&format!(
                "CONTINUE {} -- die innerste Schleife ist aber eine {}-Schleife. CONTINUE setzt immer die innerste fort",
                wort, b.to_uppercase())),
            _ => self.err(&format!("CONTINUE {} steht in keiner {}-Schleife", wort, wort)),
        }
    }

    /// `SWAP a, b` -> `(a, b) = (b, a)`. `swap` bleibt ein gewoehnlicher
    /// Bezeichner; als Anweisung zaehlt es nur, wenn danach ein Name steht,
    /// der kein Aufruf und keine Zuweisung ist.
    fn ist_swap(&self) -> bool {
        self.check(Tt::Ident) && sval(self.peek(0)) == "swap" && self.tt(1) == Tt::Ident
    }

    fn swap_kern(&mut self) -> R<Node> {
        self.pos += 1;   // 'swap'
        let a = self.tuple_assign_target()?;
        self.expect(Tt::Comma, "SWAP a, b: erwartet ',' zwischen den beiden Variablen")?;
        let b = self.tuple_assign_target()?;
        let wert = Node::TupleLit { elements: vec![b.clone(), a.clone()] };
        Ok(Node::TupleAssign { targets: vec![a, b], value: Box::new(wert) })
    }

    /// `LET x = 5` -- das LET ist in Drachenhauch ueberfluessig und wird
    /// uebergangen. Nur vor einer Zuweisung; `let` bleibt sonst ein Name.
    fn ist_let(&self) -> bool {
        if !(self.check(Tt::Ident) && sval(self.peek(0)) == "let" && self.tt(1) == Tt::Ident) {
            return false;
        }
        matches!(self.tt(2), Tt::Eq | Tt::PlusEq | Tt::MinusEq | Tt::StarEq | Tt::SlashEq
                             | Tt::Dot | Tt::Lbracket)
    }

    /// `CALL name(...)` -- das CALL ist ueberfluessig und wird uebergangen.
    fn ist_call(&self) -> bool {
        self.check(Tt::Ident) && sval(self.peek(0)) == "call" && self.tt(1) == Tt::Ident
            && matches!(self.tt(2), Tt::Lparen | Tt::Newline | Tt::Colon | Tt::Eof | Tt::Dot)
    }

    /// `END` allein -> das Programm endet (wie `EXIT(0)`).
    fn programm_ende(&mut self) -> Node {
        self.pos += 1;
        Node::ExprStmt { expr: Box::new(Node::Call {
            callee: Box::new(Node::Identifier("exit".into())),
            args: vec![Node::NumberLit(NumV::Int(0))] }) }
    }

    fn statement_inner(&mut self) -> R<Node> {
        if self.ist_programm_ende() {
            let n = self.programm_ende();
            self.consume_terminator()?;
            return Ok(n);
        }
        if self.ist_exit() {
            let n = self.exit_kern()?;
            self.consume_terminator()?;
            return Ok(n);
        }
        if self.ist_swap() {
            let n = self.swap_kern()?;
            self.consume_terminator()?;
            return Ok(n);
        }
        if self.ist_let() || self.ist_call() {
            self.pos += 1;
            return self.statement_inner();
        }
        match self.tt(0) {
            Tt::Import => {
                let w = sval(self.peek(1));
                self.err(&format!("IMPORT braucht Anfuehrungszeichen: IMPORT \"{}\" (eigene Datei mit Endung: IMPORT \"{}.dh\")",
                                  if w.is_empty() { "modul".to_string() } else { w.clone() },
                                  if w.is_empty() { "datei".to_string() } else { w }))
            }
            Tt::Private => self.private_decl(),
            Tt::Dim => self.dim(),
            Tt::Print => self.print_stmt(),
            Tt::Input => self.input_stmt(),
            Tt::If => self.if_stmt(),
            Tt::Select => self.select(),
            Tt::While => self.while_stmt(),
            Tt::Repeat => self.repeat(),
            Tt::For => self.for_stmt(),
            Tt::Data => self.data(),
            Tt::Read => self.read(),
            Tt::Restore => self.restore(),
            Tt::Sub => self.sub_decl(),
            Tt::Function => self.function_decl(),
            Tt::Return => self.return_stmt(),
            Tt::Class => self.class_decl(),
            Tt::Struct => self.struct_decl(),
            Tt::Const => self.const_stmt(),
            Tt::Enum => self.enum_decl(),
            Tt::Break => { self.expect(Tt::Break, "")?; self.consume_terminator()?; Ok(Node::Break) }
            Tt::Continue => { let n = self.continue_kern()?; self.consume_terminator()?; Ok(n) }
            Tt::Try => self.try_stmt(),
            Tt::Throw => self.throw_stmt(),
            Tt::With => self.with_stmt(),
            Tt::Dot if !self.with_stack.is_empty() => self.dot_assign_in_with(),
            Tt::Ident if sval(self.peek(0)) == "declare" && matches!(self.tt(1), Tt::Sub | Tt::Function)
                => self.declare_lib(),
            Tt::Ident if self.ist_interface_kopf() => self.interface_decl(),
            Tt::Ident if self.ist_do_schleife() => self.do_loop(),
            Tt::Ident if self.is_assignment_lookahead() => self.assign(),
            Tt::Lparen if self.is_tuple_assign_lookahead() => self.tuple_assign(),
            Tt::Ident if matches!(sval(self.peek(0)).as_str(),
                    "endif" | "endwhile" | "endsub" | "endfunction" | "endselect")
                && matches!(self.tt(1), Tt::Newline | Tt::Colon | Tt::Eof) => {
                let w = sval(self.peek(0));
                let rest = w.trim_start_matches("end").to_uppercase();
                self.err(&format!("END {} schreibt man in zwei Woertern", rest))
            }
            _ => {
                let (z0, s0) = (self.peek(0).line, self.peek(0).col);
                let expr = self.expression()?;
                self.consume_terminator()?;
                // Review-Fund (Sicherheitsnetz, siehe inline_statement): kein
                // gueltiges DH-Programm berechnet einen Top-Level-Vergleich
                // und verwirft ihn -- jede Lvalue-Form, die trotz der obigen
                // Zweige noch durchrutscht, bricht hier klar statt lautlos.
                // Die Stelle der ANWEISUNG, nicht die hinter dem Zeilenende --
                // sonst zeigte die Meldung auf die naechste Zeile.
                if let Node::BinaryOp { op, .. } = &expr {
                    if op.as_str() == "=" {
                        return Err(ParseError { line: z0, col: s0,
                            msg: "'=' als Anweisung -- meintest du eine Zuweisung?".into() });
                    }
                }
                Ok(Node::ExprStmt { expr: Box::new(expr) })
            }
        }
    }

    // ------------------------------------------------------ Lookaheads
    fn is_tuple_assign_lookahead(&self) -> bool {
        let mut i = 1;
        let mut depth = 1;
        let mut saw_top_comma = false;
        loop {
            let tt = self.tt(i);
            if tt == Tt::Eof || tt == Tt::Newline { return false; }
            if tt == Tt::Lparen || tt == Tt::Lbracket { depth += 1; }
            else if tt == Tt::Rparen || tt == Tt::Rbracket {
                depth -= 1;
                if depth == 0 { break; }
            } else if tt == Tt::Comma && depth == 1 { saw_top_comma = true; }
            i += 1;
        }
        saw_top_comma && self.tt(i + 1) == Tt::Eq
    }

    fn is_assignment_lookahead(&self) -> bool {
        let mut i = 1;
        // Zuletzt ein Aufruf (`f(1)`)? Dann ist es kein Ziel einer Zuweisung.
        let mut aufruf_zuletzt = false;
        loop {
            let t = self.tt(i);
            // `f(n)[0].x = ...`, `obj.teil(2).hp = ...`: das Ergebnis eines
            // Aufrufs ist ein Verweis (Feld, Struct, Objekt) -- hineinschreiben
            // aendert das Original.
            if t == Tt::Lparen {
                let mut depth = 1;
                i += 1;
                while depth > 0 {
                    let tt = self.tt(i);
                    if tt == Tt::Eof || tt == Tt::Newline { return false; }
                    if tt == Tt::Lparen { depth += 1; }
                    else if tt == Tt::Rparen { depth -= 1; }
                    i += 1;
                }
                aufruf_zuletzt = true;
                continue;
            }
            if t == Tt::Dot || t == Tt::Lbracket { aufruf_zuletzt = false; }
            // Review-Fund: verlangte bisher striktes Tt::Ident nach dem Punkt
            // -- ein Membername, der zufaellig wie ein Keyword lexed (z.B.
            // `.image`, `.sound`, `.data`), liess die Lookahead-Erkennung
            // fehlschlagen, und `spr.image = x` wurde dann als normale
            // Ausdrucks-Anweisung geparst (`=` als Vergleichsoperator -> die
            // Zuweisung ging lautlos verloren). Gleiche Toleranz wie
            // postfix()/member_name_after_dot(): jedes Token mit einem
            // nicht-leeren String-Wert ist ein gueltiger Membername.
            if t == Tt::Dot && matches!(&self.peek(i + 1).val, Val::Str(s) if !s.is_empty()) {
                i += 2; continue;
            }
            if t == Tt::Lbracket {
                let mut depth = 1;
                i += 1;
                while depth > 0 {
                    let tt = self.tt(i);
                    if tt == Tt::Eof { return false; }
                    if tt == Tt::Lbracket { depth += 1; }
                    else if tt == Tt::Rbracket { depth -= 1; }
                    i += 1;
                }
                continue;
            }
            break;
        }
        !aufruf_zuletzt && (is_assign_op(self.tt(i)) || self.ist_schritt_op(i))
    }

    /// Steht an Position `i` ein `++` bzw. `--`, das eine Anweisung
    /// abschliesst?
    ///
    /// BEWUSST kein Lexer-Token: `a + +b` und `a - -b` sind gueltige
    /// Ausdruecke, und ein `++`-Token wuerde sie umdeuten. Hier wird nur die
    /// ANWEISUNGS-Position betrachtet, und dort muss direkt danach das
    /// Zeilenende kommen -- `i++` also, nicht `x = a ++ b`.
    fn ist_schritt_op(&self, i: usize) -> bool {
        let doppelt = (self.tt(i) == Tt::Plus && self.tt(i + 1) == Tt::Plus)
            || (self.tt(i) == Tt::Minus && self.tt(i + 1) == Tt::Minus);
        doppelt && matches!(self.tt(i + 2), Tt::Newline | Tt::Colon | Tt::Eof)
    }

    /// `(a, b) = f()` als ANWEISUNG -- mit Zeilenabschluss.
    fn tuple_assign(&mut self) -> R<Node> {
        let n = self.tuple_assign_kern()?;
        self.consume_terminator()?;
        Ok(n)
    }

    /// Derselbe Kern OHNE Zeilenabschluss. Im einzeiligen IF gehoert der dem
    /// IF; verbraucht ihn die Zuweisung, meldet das IF an der Folgezeile
    /// "Erwartet Zeilenende".
    fn tuple_assign_kern(&mut self) -> R<Node> {
        self.expect(Tt::Lparen, "")?;
        let mut targets = vec![self.tuple_assign_target()?];
        while self.matches(Tt::Comma) { targets.push(self.tuple_assign_target()?); }
        if targets.len() < 2 {
            return self.err("Tupel entpacken braucht links mindestens 2 Namen");
        }
        self.expect(Tt::Rparen, "")?;
        self.expect(Tt::Eq, "Erwartet '=' nach Tupel-Zielen")?;
        let value = self.expression()?;
        Ok(Node::TupleAssign { targets, value: Box::new(value) })
    }

    fn tuple_assign_target(&mut self) -> R<Node> {
        let name = sval(&self.expect(Tt::Ident, "Erwartet Variablenname als Tupel-Ziel")?);
        let mut target = Node::Identifier(name);
        loop {
            if self.matches(Tt::Dot) {
                let m = self.member_name_after_dot()?;
                target = Node::MemberAccess { target: Box::new(target), name: m };
            } else if self.matches(Tt::Lbracket) {
                let mut idxs = vec![self.expression()?];
                while self.matches(Tt::Comma) { idxs.push(self.expression()?); }
                self.expect(Tt::Rbracket, "Erwartet ']'")?;
                target = Node::IndexAccess { target: Box::new(target), indices: idxs };
            } else { break; }
        }
        Ok(target)
    }

    // ------------------------------------------------------ DIM/CONST/ENUM
    fn dim(&mut self) -> R<Node> {
        self.expect(Tt::Dim, "")?;
        // Eine DIM-Zeile besteht aus GRUPPEN, getrennt durch Kommas:
        //   DIM a, i, z AS INTEGER            -- ein Typ fuer alle Namen davor
        //   DIM a AS INTEGER, s AS STRING     -- je Gruppe ein eigener Typ
        //   DIM x, y AS FLOAT, n AS STRING = "Ada"
        // Anders als in VB6 (dort waeren a und i ein Variant) gilt der Typ fuer
        // ALLE Namen seiner Gruppe -- eine Variable ohne Typ gibt es hier nicht.
        let mut knoten: Vec<Node> = Vec::new();
        loop {
            let (decls, type_name, startwert) = self.dim_gruppe()?;
            if startwert.is_some() && decls.len() > 1 {
                return self.err("Ein Startwert gilt fuer genau eine Variable -- DIM a AS INTEGER = 1, b AS INTEGER = 2");
            }
            for (name, d) in decls {
                knoten.push(Node::Dim { name: name.clone(), type_name: type_name.clone(), array_dims: d });
                if let Some(v) = &startwert {
                    knoten.push(Node::Assign { name, value: Box::new(v.clone()) });
                }
            }
            if !self.matches(Tt::Comma) { break; }
        }
        self.consume_terminator()?;
        if knoten.len() == 1 { Ok(knoten.pop().unwrap()) } else { Ok(Node::MultiDim { dims: knoten }) }
    }

    /// Eine Dimension in den eckigen Klammern eines DIM: die Groesse
    /// (`[10]`, Index 0 bis 9) oder ein Bereich mit eigener Untergrenze
    /// (`[1 TO 31]`). `TO` steht in diesen Klammern sonst nirgends.
    fn dim_grenze(&mut self) -> R<Node> {
        let e = self.expression()?;
        if self.matches(Tt::To) {
            let bis = self.expression()?;
            return Ok(Node::Bereich { von: Box::new(e), bis: Box::new(bis) });
        }
        Ok(e)
    }

    /// Eine Gruppe einer DIM-Zeile: `name[, name ...] AS Typ [= Startwert]`.
    fn dim_gruppe(&mut self) -> R<(Vec<(String, Option<Vec<Node>>)>, String, Option<Node>)> {
        let mut decls: Vec<(String, Option<Vec<Node>>)> = Vec::new();
        loop {
            // Hilfreichere Meldung, wenn ein reserviertes Wort als Name kommt
            // (z.B. DIM band -> band ist der BAND-Operator).
            let reserved = {
                let t = self.peek(0);
                if t.tt != Tt::Ident && t.tt != Tt::Str {
                    match &t.val {
                        Val::Str(s) if crate::lexer::keyword(s).is_some() => Some(s.to_uppercase()),
                        _ => None,
                    }
                } else { None }
            };
            if let Some(kw) = reserved {
                return self.err(&format!(
                    "'{}' ist ein reserviertes Wort und kann kein Variablenname sein - waehle einen anderen Namen", kw));
            }
            if self.check(Tt::Ident) && sval(self.peek(0)) == "shared" && self.tt(1) == Tt::Ident {
                return self.err("DIM SHARED gibt es in Drachenhauch nicht -- was oben im Programm mit DIM angelegt ist, sehen alle SUBs und FUNCTIONs ohnehin");
            }
            let name = sval(&self.expect(Tt::Ident, "Erwartet Variablenname nach DIM")?);
            if self.check(Tt::Lparen) {
                return self.err(&format!(
                    "Felder werden mit eckigen Klammern angelegt: DIM {}[10] AS INTEGER (Index 0 bis 9), mit eigener Untergrenze DIM {}[1 TO 10]",
                    name, name));
            }
            let mut array_dims = None;
            if self.matches(Tt::Lbracket) {
                let mut dims = vec![self.dim_grenze()?];
                while self.matches(Tt::Comma) { dims.push(self.dim_grenze()?); }
                self.expect(Tt::Rbracket, "Erwartet ']'")?;
                array_dims = Some(dims);
            }
            decls.push((name, array_dims));
            if !self.matches(Tt::Comma) { break; }
        }
        if !self.check(Tt::As) {
            let name = &decls.last().unwrap().0;
            let (typ, sonst) = if name.ends_with('$') { ("STRING", "") } else { ("INTEGER", " (oder FLOAT, STRING, BOOLEAN)") };
            return self.err(&format!(
                "Erwartet AS nach Variablenname -- jede Variable braucht einen Typ: DIM {} AS {}{}",
                name, typ, sonst));
        }
        self.expect(Tt::As, "Erwartet AS nach Variablenname")?;
        let type_name = self.parse_type()?;
        if type_name == "string" && self.check(Tt::StarT) {
            return self.err("Texte haben in Drachenhauch keine feste Laenge -- DIM s AS STRING; auf eine Breite bringen mit LEFT$(s, n) oder PADR$(s, n)");
        }
        // `DIM x AS INTEGER = 5` -- Anlegen und erster Wert in einer Zeile.
        // Wird zu DIM + Zuweisung; der Wert laeuft also durch dieselbe
        // Typpruefung wie jede andere Zuweisung.
        let startwert = if self.matches(Tt::Eq) { Some(self.expression()?) } else { None };
        Ok((decls, type_name, startwert))
    }

    /// DIM als FELD einer CLASS/STRUCT: dort gibt es keinen Startwert (der
    /// gehoert in `SUB Init()`), sonst sagte die Zeile etwas, das beim
    /// Anlegen jeder Instanz nicht passiert. Die Zeile reist mit (`Stmt`):
    /// eine Groesse, die nicht feststeht, meldet erst der Compiler.
    ///
    /// Eine Zeile mit mehreren Namen (`DIM x, y AS FLOAT`) wird zu einem
    /// Feld je Name, jedes mit der Zeile. Bis 2026-12-20 kam sie als
    /// `MultiDim` in die Felder, und `register_class` uebersprang sie still:
    /// die Klasse hatte die Felder nicht, erst der Zugriff brach ab.
    fn feld_dim(&mut self) -> R<Vec<Node>> {
        let (zeile, spalte) = (self.peek(0).line, self.peek(0).col);
        let startwert = |zeile, spalte| ParseError { line: zeile, col: spalte, msg:
            "Ein Feld bekommt keinen Startwert in der DIM-Zeile -- setze ihn in SUB Init(), z.B. Self.hp = 100".into() };
        // `DIM a, b AS INTEGER = 1` meldet `dim` als "ein Startwert gilt fuer
        // genau eine Variable" -- fuer ein Feld gilt er fuer gar keine.
        let n = match self.dim() {
            Err(e) if e.msg.starts_with("Ein Startwert gilt fuer genau eine Variable") => return Err(startwert(zeile, spalte)),
            r => r?,
        };
        let dims = match n {
            Node::MultiDim { dims } => dims,
            n => vec![n],
        };
        if dims.iter().any(|d| matches!(d, Node::Assign { .. })) {
            return Err(startwert(zeile, spalte));
        }
        Ok(dims.into_iter().map(|d| Node::Stmt { line: zeile as u32, body: Box::new(d) }).collect())
    }

    fn const_stmt(&mut self) -> R<Node> {
        self.expect(Tt::Const, "")?;
        let name = sval(&self.expect(Tt::Ident, "Erwartet Konstantenname nach CONST")?);
        let mut type_name = None;
        if self.matches(Tt::As) { type_name = Some(self.parse_type()?); }
        self.expect(Tt::Eq, "Erwartet '=' nach CONST-Name")?;
        let value = self.expression()?;
        self.consume_terminator()?;
        Ok(Node::Const { name, type_name, value: Box::new(value) })
    }

    fn consume_member_name(&mut self) -> R<String> {
        let tok = self.peek(0);
        if let Val::Str(s) = &tok.val {
            if !s.is_empty() { let r = s.clone(); self.pos += 1; return Ok(r); }
        }
        self.err("Erwartet Member-Name in ENUM")
    }

    /// `.member` nach einem bereits konsumierten `.` -- akzeptiert JEDES
    /// Token mit einem String-Wert (nicht nur Tt::Ident), damit Member-Namen,
    /// die zufaellig wie ein Keyword lexen (`.image`, `.sound`, `.data`,
    /// `.next`, ...), funktionieren. Gleiche Toleranz wie `postfix()`s
    /// inline-Variante -- Review-Fund: `dot_assign_in_with`/
    /// `tuple_assign_target` nutzten stattdessen `expect(Tt::Ident, ...)` und
    /// scheiterten (oder liesen die Zuweisung im schlimmeren Fall gar nicht
    /// erst als Zuweisung erkennen) bei genau solchen Namen.
    fn member_name_after_dot(&mut self) -> R<String> {
        let tok = self.peek(0).clone();
        if let Val::Str(s) = &tok.val {
            if !s.is_empty() { self.pos += 1; return Ok(s.clone()); }
        }
        self.err("Erwartet Membername nach '.'")
    }

    fn enum_decl(&mut self) -> R<Node> {
        self.expect(Tt::Enum, "")?;
        let name = sval(&self.expect(Tt::Ident, "Erwartet ENUM-Name")?);
        let mut members: Vec<(String, Option<Node>)> = Vec::new();
        if self.matches(Tt::Eq) {
            loop {
                let m = self.consume_member_name()?;
                let ve = if self.matches(Tt::Eq) { Some(self.expression()?) } else { None };
                members.push((m, ve));
                if !self.matches(Tt::Comma) { break; }
            }
            self.consume_terminator()?;
        } else {
            self.consume_terminator()?;
            loop {
                self.skip_newlines();
                if self.check(Tt::End) { break; }
                if self.at_end() { return self.err("END ENUM erwartet"); }
                let m = self.consume_member_name()?;
                let ve = if self.matches(Tt::Eq) { Some(self.expression()?) } else { None };
                members.push((m, ve));
                if !self.matches(Tt::Comma) { self.consume_terminator()?; }
            }
            self.expect(Tt::End, "")?;
            self.end_wort(Tt::Enum, "ENUM")?;
            self.consume_terminator()?;
        }
        if members.is_empty() { return self.err("ENUM: mindestens ein Member erforderlich"); }
        let mut seen = HashSet::new();
        for (mn, _) in &members {
            if !seen.insert(mn.to_lowercase()) {
                return self.err("ENUM: Member doppelt deklariert");
            }
        }
        self.enum_names.insert(name.to_lowercase());
        Ok(Node::EnumDecl { name, members })
    }

    // ------------------------------------------------------ Call-Args
    fn call_args(&mut self) -> R<Vec<Node>> {
        let mut args = Vec::new();
        if self.check(Tt::Rparen) { return Ok(args); }
        args.push(self.call_arg()?);
        while self.matches(Tt::Comma) { args.push(self.call_arg()?); }
        Ok(args)
    }

    fn call_arg(&mut self) -> R<Node> {
        // `name: wert`. Der Name darf auch ein Schluesselwort sein
        // (`DRAWIMAGE(image: held, …)`, `FILE_COPY(…, to: ziel)`): in einer
        // Klammer kann vor einem `:` sonst nichts stehen.
        let name = if self.tt(1) != Tt::Colon { None }
            else if self.tt(0) == Tt::Ident { Some(sval(self.peek(0))) }
            else { crate::lexer::keyword_text(self.tt(0)).map(str::to_string) };
        if let Some(name) = name {
            self.pos += 2;
            let value = self.expression()?;
            return Ok(Node::NamedArg { name, value: Box::new(value) });
        }
        self.expression()
    }

    // ------------------------------------------------------ WITH
    fn with_stmt(&mut self) -> R<Node> {
        self.expect(Tt::With, "")?;
        let target = self.expression()?;
        self.consume_terminator()?;
        let var_name = format!("__with_{}", self.with_counter);
        self.with_counter += 1;
        self.with_stack.push(var_name.clone());
        let body = self.block_until(&[Tt::End], "END WITH erwartet, Programmende erreicht");
        self.with_stack.pop();   // in jedem Fall abbauen (Erfolg UND Fehlerpfad)
        let body = body?;
        self.expect(Tt::End, "")?;
        self.end_wort(Tt::With, "WITH")?;
        self.consume_terminator()?;
        Ok(Node::With { var_name, target: Box::new(target), body })
    }

    /// `.feld = wert` im WITH-Block als ANWEISUNG -- mit Zeilenabschluss.
    fn dot_assign_in_with(&mut self) -> R<Node> {
        let n = self.dot_assign_in_with_kern()?;
        self.consume_terminator()?;
        Ok(n)
    }

    /// Derselbe Kern OHNE Zeilenabschluss (siehe `tuple_assign_kern`).
    fn dot_assign_in_with_kern(&mut self) -> R<Node> {
        // Review-Fund: Position merken -- ein `.Method(...)`-STATEMENT (kein
        // `=`/Compound-Op danach, z.B. `.Draw()`) muss zurueckspulen und
        // generisch als Expression-Statement geparst werden (das der
        // Expressions-Parser primary()/postfix() ueber den with_stack schon
        // korrekt aufloest) -- vorher endete jede Methoden-Aufruf-Anweisung
        // in einem WITH-Block hart mit "Erwartet '=' oder Compound-Operator".
        let start = self.pos;
        let mut target = Node::Identifier(self.with_stack.last().unwrap().clone());
        loop {
            if self.matches(Tt::Dot) {
                let m = self.member_name_after_dot()?;
                target = Node::MemberAccess { target: Box::new(target), name: m };
            } else if self.matches(Tt::Lbracket) {
                let mut idxs = vec![self.expression()?];
                while self.matches(Tt::Comma) { idxs.push(self.expression()?); }
                self.expect(Tt::Rbracket, "Erwartet ']'")?;
                target = Node::IndexAccess { target: Box::new(target), indices: idxs };
            } else { break; }
        }
        let op_tt = self.tt(0);
        if !is_assign_op(op_tt) {
            self.pos = start;
            let expr = self.expression()?;
            return Ok(Node::ExprStmt { expr: Box::new(expr) });
        }
        self.pos += 1;
        let cop = compound_op(op_tt);
        let mut rhs = self.expression()?;
        if let Some(op) = cop {
            rhs = Node::BinaryOp { op: op.into(), left: Box::new(target.clone()), right: Box::new(rhs) };
        }
        match target {
            Node::MemberAccess { target, name } =>
                Ok(Node::MemberAssign { target, name, value: Box::new(rhs) }),
            Node::IndexAccess { target, indices } =>
                Ok(Node::IndexAssign { target, indices, value: Box::new(rhs) }),
            _ => self.err("Leeres `.` in WITH-Block (erwartet `.member`)"),
        }
    }

    // ------------------------------------------------------ TRY/THROW
    fn try_stmt(&mut self) -> R<Node> {
        self.expect(Tt::Try, "")?;
        self.consume_terminator()?;
        let body = self.block_until(&[Tt::Catch, Tt::Finally, Tt::End],
                                    "CATCH, FINALLY oder END TRY erwartet")?;
        let mut catch_var = String::new();
        let mut catch_block = Vec::new();
        let has_catch = self.matches(Tt::Catch);
        if has_catch {
            if self.check(Tt::Ident) { catch_var = sval(self.peek(0)); self.pos += 1; }
            if self.check(Tt::As) {
                return self.err("CATCH meldung -- ohne AS: die Meldung ist immer ein STRING, und es gibt nur EIN CATCH je TRY");
            }
            self.consume_terminator()?;
            catch_block = self.block_until(&[Tt::Finally, Tt::End],
                                           "FINALLY oder END TRY erwartet")?;
        }
        let mut finally_block = Vec::new();
        if self.matches(Tt::Finally) {
            self.consume_terminator()?;
            finally_block = self.block_until(&[Tt::End], "END TRY erwartet")?;
        }
        self.expect(Tt::End, "")?;
        self.end_wort(Tt::Try, "TRY")?;
        self.consume_terminator()?;
        Ok(Node::Try { body, catch_var, catch_block, has_catch, finally_block })
    }

    fn throw_stmt(&mut self) -> R<Node> {
        self.expect(Tt::Throw, "")?;
        let erst = self.expression()?;
        // `THROW meldung` oder `THROW code, meldung`. Bei zwei Werten ist der
        // ERSTE der Code -- so steht die Einordnung vorn, wie bei einer
        // Fehlernummer ueblich.
        if self.matches(Tt::Comma) {
            let meldung = self.expression()?;
            self.consume_terminator()?;
            return Ok(Node::Throw { value: Box::new(meldung), code: Some(Box::new(erst)) });
        }
        self.consume_terminator()?;
        Ok(Node::Throw { value: Box::new(erst), code: None })
    }

    // ------------------------------------------------------ Typen
    fn parse_type(&mut self) -> R<String> {
        let t = self.tt(0);
        if t == Tt::Array {
            self.pos += 1;
            self.expect(Tt::Of, "Erwartet OF nach ARRAY")?;
            let elem = self.parse_type()?;
            return Ok(format!("array:{}", elem));
        }
        if t == Tt::Map {
            self.pos += 1;
            self.expect(Tt::Of, "Erwartet OF nach MAP")?;
            let first = self.parse_type()?;
            if self.matches(Tt::To) {
                if first != "string" {
                    return self.err("MAP-Schluessel muessen STRING sein (Phase 5a)");
                }
                let vt = self.parse_type()?;
                return Ok(format!("map:{}", vt));
            }
            return Ok(format!("map:{}", first));
        }
        if let Some(name) = type_token(t) { self.pos += 1; return Ok(name.to_string()); }
        if t == Tt::Ident {
            let v = sval(self.peek(0));
            self.pos += 1;
            // WP I.2: qualifizierter Typname `DIM p AS mathe.Punkt`. Der Parser
            // weiss nichts von Namensraeumen -- er reicht den Punkt-Namen
            // unveraendert weiter, `namensraum.rs` bildet ihn ab. Passt kein
            // Alias, meldet der Compiler wie gehabt einen unbekannten Typ.
            if self.tt(0) == Tt::Dot && self.tt(1) == Tt::Ident {
                self.pos += 1;
                let teil = sval(self.peek(0));
                self.pos += 1;
                return Ok(format!("{}.{}", v, teil));
            }
            if self.enum_names.contains(&v.to_lowercase()) { return Ok("integer".into()); }
            // Die Typnamen aus der pygame-Zeit, heute gewoehnliche Namen.
            let klein = v.to_lowercase();
            if matches!(klein.as_str(), "image" | "sound" | "file") { return Ok(klein); }
            if let Some(t) = crate::namen::typ(&v) { return Ok(t.to_string()); }
            return Ok(v);
        }
        self.err("Erwartet Typ")
    }

    // ------------------------------------------------------ Assign
    fn assign(&mut self) -> R<Node> {
        let stmt = self.assign_from_lvalue()?;
        self.consume_terminator()?;
        Ok(stmt)
    }

    fn assign_from_lvalue(&mut self) -> R<Node> {
        let name = sval(&self.expect(Tt::Ident, "")?);
        let mut target = Node::Identifier(name);
        loop {
            if self.matches(Tt::Dot) {
                // Review-Fund: `expect(Tt::Ident, ...)` lehnte jeden Membernamen
                // ab, der zufaellig wie ein Keyword lexed (`.image`, `.sound`,
                // `.data`, `.next`, ...) -- kombiniert mit der (ebenfalls
                // gefixten) is_assignment_lookahead() fuehrte das dazu, dass
                // `spr.image = LoadImage(...)` entweder lautlos zu einem
                // verworfenen Vergleich wurde oder hier hart fehlschlug.
                let m = self.member_name_after_dot()?;
                target = Node::MemberAccess { target: Box::new(target), name: m };
            } else if self.matches(Tt::Lbracket) {
                const SLICE_ASSIGN_MSG: &str =
                    "Slice-Zuweisung (`x[a:b] = ...`) ist nicht unterstuetzt -- nutze eine Schleife.";
                if self.check(Tt::Colon) {
                    return self.err(SLICE_ASSIGN_MSG);
                }
                let mut indices = vec![self.expression()?];
                if self.check(Tt::Colon) {
                    return self.err(SLICE_ASSIGN_MSG);
                }
                // Review-Fund: die Slice-Pruefung galt bisher nur fuer den
                // ERSTEN Index -- `x[1, 2:3] = 5` ueberspringt sie und
                // scheitert stattdessen mit der generischen "Erwartet ']'"-
                // Meldung. Jetzt bei jedem weiteren Komma-Index ebenfalls
                // geprueft.
                while self.matches(Tt::Comma) {
                    indices.push(self.expression()?);
                    if self.check(Tt::Colon) {
                        return self.err(SLICE_ASSIGN_MSG);
                    }
                }
                self.expect(Tt::Rbracket, "Erwartet ']'")?;
                target = Node::IndexAccess { target: Box::new(target), indices };
            } else if self.matches(Tt::Lparen) {
                let args = self.call_args()?;
                self.expect(Tt::Rparen, "")?;
                target = Node::Call { callee: Box::new(target), args };
            } else { break; }
        }
        // `f()[0] += 1` laese und schriebe ueber zwei Aufrufe -- liefe der
        // Aufruf zweimal, haette er zwei Wirkungen; einmal geht nur mit einer
        // Variable dazwischen.
        let mehrfach = self.ist_schritt_op(0) || compound_op(self.tt(0)).is_some();
        if mehrfach && ziel_ist_aufruf(&target) {
            return self.err("+=, -=, ++ ... auf dem Ergebnis eines Aufrufs liefe den Aufruf zweimal -- erst einer Variable zuweisen und dort aendern: r = f(...) : r[0] += 1");
        }
        // `i++` / `i--` -- eine Anweisung, kein Ausdruck. Der Unterschied
        // zwischen Prae- und Postfix ist die haeufigste Fehlerquelle an
        // diesem Operator; wer keinen Wert liefert, hat sie nicht.
        if self.ist_schritt_op(0) {
            let op = if self.tt(0) == Tt::Plus { "+" } else { "-" };
            self.pos += 2;
            // Das Zeilenende NICHT hier verbrauchen -- `assign()` tut das,
            // und `inline_statement` (IF ... THEN i++) braucht es noch.
            let eins = Node::NumberLit(crate::ast::NumV::Int(1));
            let rhs = Node::BinaryOp { op: op.into(), left: Box::new(target.clone()),
                                      right: Box::new(eins) };
            return match target {
                Node::Identifier(name) => Ok(Node::Assign { name, value: Box::new(rhs) }),
                Node::MemberAccess { target, name } =>
                    Ok(Node::MemberAssign { target, name, value: Box::new(rhs) }),
                Node::IndexAccess { target, indices } =>
                    Ok(Node::IndexAssign { target, indices, value: Box::new(rhs) }),
                _ => self.err("Ungueltige Linksseite fuer ++/--"),
            };
        }
        let op_tt = self.tt(0);
        if !is_assign_op(op_tt) {
            return self.err("Erwartet '=' oder Compound-Operator");
        }
        self.pos += 1;
        let cop = compound_op(op_tt);
        let mut rhs = self.expression()?;
        if let Some(op) = cop {
            rhs = Node::BinaryOp { op: op.into(), left: Box::new(target.clone()), right: Box::new(rhs) };
        }
        match target {
            Node::Identifier(name) => Ok(Node::Assign { name, value: Box::new(rhs) }),
            Node::MemberAccess { target, name } =>
                Ok(Node::MemberAssign { target, name, value: Box::new(rhs) }),
            Node::IndexAccess { target, indices } =>
                Ok(Node::IndexAssign { target, indices, value: Box::new(rhs) }),
            _ => self.err("Ungueltige Zuweisungs-Linksseite"),
        }
    }

    // ------------------------------------------------------ PRINT/INPUT
    fn print_stmt(&mut self) -> R<Node> {
        self.expect(Tt::Print, "")?;
        // Review-Fund: fehlte Tt::Colon -- `PRINT : PRINT "x"` (klassisches
        // BASIC-Idiom fuer eine Leerzeile) warf "Unerwartetes Token COLON",
        // weil das leere `:` in print_items()->expression() lief.
        // print_items() selbst behandelt ':' als Trenner bereits korrekt
        // (Zeile weiter unten) -- nur dieser Leer-PRINT-Fall fehlte.
        if self.check(Tt::Newline) || self.check(Tt::Colon) || self.at_end() {
            self.consume_terminator()?;
            return Ok(Node::Print { items: vec![], seps: vec![], newline: true });
        }
        let (items, seps, newline) = self.print_items()?;
        self.consume_terminator()?;
        Ok(Node::Print { items, seps, newline })
    }

    /// PRINT-Liste: Ausdruecke getrennt durch ',' (Leerzeichen) oder ';' (kein
    /// Leerzeichen). Ein trailing ',' / ';' unterdrueckt den Zeilenumbruch.
    fn print_items(&mut self) -> R<(Vec<Node>, Vec<String>, bool)> {
        let mut items = vec![self.expression()?];
        let mut seps: Vec<String> = Vec::new();
        let mut newline = true;
        while self.checks(&[Tt::Comma, Tt::Semicolon]) {
            let sep = if self.matches(Tt::Comma) { "," } else { self.matches(Tt::Semicolon); ";" };
            if self.checks(&[Tt::Newline, Tt::Colon, Tt::Else]) || self.at_end() {
                newline = false;           // trailing Trenner -> kein Newline
                break;
            }
            seps.push(sep.to_string());
            items.push(self.expression()?);
        }
        Ok((items, seps, newline))
    }

    fn input_stmt(&mut self) -> R<Node> {
        self.expect(Tt::Input, "")?;
        let mut prompt = None;
        if self.check(Tt::Str) {
            let mut text = sval(self.peek(0));
            self.pos += 1;
            // `INPUT "Name"; n` haengt wie in QBasic ein "? " an, `,` nicht.
            if self.matches(Tt::Semicolon) {
                text.push_str("? ");
            } else {
                self.expect(Tt::Comma, "Nach Prompt-String erwartet ',' (oder ';') und Variable")?;
            }
            prompt = Some(Box::new(Node::StringLit(text)));
        }
        let name = sval(&self.expect(Tt::Ident, "Erwartet Variable nach INPUT")?);
        self.consume_terminator()?;
        Ok(Node::Input { prompt, target: name })
    }

    // ------------------------------------------------------ IF
    fn if_stmt(&mut self) -> R<Node> {
        self.expect(Tt::If, "")?;
        let cond = self.expression()?;
        self.expect(Tt::Then, "Erwartet THEN nach Bedingung")?;
        if !self.check(Tt::Newline) {
            // Single-Line: alle ':'-getrennten Statements nach THEN gehoeren zum
            // THEN-Zweig (klassisches BASIC, konsistent mit dem Block-IF) -- der
            // ELSE-Zweig analog. Schluss jeweils bei NEWLINE / ELSE / EOF.
            let mut then_block = vec![self.inline_statement()?];
            while self.matches(Tt::Colon) {
                if self.checks(&[Tt::Newline, Tt::Else]) || self.at_end() { break; }
                then_block.push(self.inline_statement()?);
            }
            if self.check(Tt::Elseif) {
                return self.err("ELSEIF geht nur im mehrzeiligen IF -- IF ... THEN, dann jeder Zweig auf eigenen Zeilen, am Ende END IF");
            }
            let mut else_block = Vec::new();
            if self.matches(Tt::Else) {
                else_block.push(self.inline_statement()?);
                while self.matches(Tt::Colon) {
                    if self.check(Tt::Newline) || self.at_end() { break; }
                    else_block.push(self.inline_statement()?);
                }
            }
            self.consume_terminator()?;
            return Ok(Node::If { condition: Box::new(cond), then_block,
                                 elseif_branches: vec![], else_block });
        }
        self.consume_terminator()?;
        let then_terms = [Tt::Elseif, Tt::Else, Tt::End];
        let then_block = self.block_until(&then_terms, "END IF erwartet, Programmende erreicht")?;
        let mut elseif_branches = Vec::new();
        while self.matches(Tt::Elseif) {
            let ec = self.expression()?;
            self.expect(Tt::Then, "")?;
            self.consume_terminator()?;
            let block = self.block_until(&then_terms, "END IF erwartet, Programmende erreicht")?;
            elseif_branches.push((ec, block));
        }
        let mut else_block = Vec::new();
        if self.matches(Tt::Else) {
            if self.check(Tt::If) {
                return self.err("ELSE IF: in Drachenhauch in EINEM Wort -- ELSEIF bedingung THEN");
            }
            self.consume_terminator()?;
            else_block = self.block_until(&[Tt::End], "END IF erwartet, Programmende erreicht")?;
        }
        self.expect(Tt::End, "Erwartet END IF")?;
        self.end_wort(Tt::If, "IF")?;
        self.consume_terminator()?;
        Ok(Node::If { condition: Box::new(cond), then_block, elseif_branches, else_block })
    }

    // ------------------------------------------------------ SELECT
    fn select(&mut self) -> R<Node> {
        self.expect(Tt::Select, "")?;
        self.expect(Tt::Case, "Erwartet CASE nach SELECT")?;
        let subject = self.expression()?;
        self.consume_terminator()?;
        let mut cases: Vec<(Vec<CaseMatch>, Option<Node>, Vec<Node>)> = Vec::new();
        let mut else_block = Vec::new();
        while !self.check(Tt::End) {
            if self.at_end() { return self.err("END SELECT erwartet"); }
            self.expect(Tt::Case, "Erwartet CASE oder END SELECT")?;
            if self.matches(Tt::Else) {
                // Ein zweites CASE ELSE ist unerreichbar: der "CASE nach
                // CASE ELSE"-Check unten erzwingt ELSE als letzten Fall.
                self.consume_terminator()?;
                // Ueber `block_until` wie jeder andere Zweig: ein `END` allein
                // auf der Zeile beendet das Programm, nicht den Block.
                else_block = self.block_until(&[Tt::Case, Tt::End], "END SELECT erwartet")?;
                if self.check(Tt::Case) {
                    return self.err("CASE nach CASE ELSE - ELSE muss letzter Fall sein");
                }
                break;
            }
            let mut matches = vec![self.case_match()?];
            while self.matches(Tt::Comma) { matches.push(self.case_match()?); }
            let guard = if self.matches(Tt::Where) { Some(self.expression()?) } else { None };
            self.consume_terminator()?;
            let block = self.block_until(&[Tt::Case, Tt::End], "END SELECT erwartet")?;
            cases.push((matches, guard, block));
        }
        self.expect(Tt::End, "Erwartet END SELECT")?;
        self.end_wort(Tt::Select, "SELECT")?;
        self.consume_terminator()?;
        Ok(Node::Select { subject: Box::new(subject), cases, else_block })
    }

    fn case_match(&mut self) -> R<CaseMatch> {
        if self.matches(Tt::Is) {
            let op = match self.tt(0) {
                Tt::Eq => "=", Tt::Neq => "<>", Tt::Lt => "<", Tt::Gt => ">",
                Tt::Leq => "<=", Tt::Geq => ">=",
                _ => return self.err("CASE IS: Erwartet Vergleichsoperator (=, <>, <, >, <=, >=)"),
            };
            self.pos += 1;
            let expr = self.expression()?;
            return Ok(CaseMatch { kind: "is".into(),
                                  values: vec![CaseVal::Op(op.into()), CaseVal::Expr(expr)] });
        }
        let first = self.expression()?;
        if self.matches(Tt::To) {
            let second = self.expression()?;
            return Ok(CaseMatch { kind: "range".into(),
                                  values: vec![CaseVal::Expr(first), CaseVal::Expr(second)] });
        }
        Ok(CaseMatch { kind: "value".into(), values: vec![CaseVal::Expr(first)] })
    }

    /// Einzeiler-Anweisung nach THEN/ELSE -- mit denselben Umsteiger-Hinweisen
    /// wie eine ganze Zeile (`IF x THEN GOTO 10`).
    fn inline_statement(&mut self) -> R<Node> {
        let start = self.pos;
        self.inline_statement_kern().map_err(|e| {
            match self.umsteiger_hinweis(start, &e.msg) {
                Some(h) => ParseError { msg: h, line: e.line, col: e.col },
                None => e,
            }
        })
    }

    fn inline_statement_kern(&mut self) -> R<Node> {
        // Die Einzeiler-Formen der Umsteiger-Anweisungen (`IF x THEN EXIT FOR`).
        if self.ist_programm_ende() { return Ok(self.programm_ende()); }
        if self.tt(0) == Tt::End && self.tt(1) == Tt::Else { return Ok(self.programm_ende()); }
        if self.ist_exit() { return self.exit_kern(); }
        if self.ist_swap() { return self.swap_kern(); }
        if self.ist_let() || self.ist_call() { self.pos += 1; return self.inline_statement_kern(); }
        // Anweisungen, die es im Einzeiler nicht gibt (2026-10-14,
        // Texteditor-Runde): vorher hiess es nur "Unerwartetes Token DIM".
        match self.tt(0) {
            Tt::Dim | Tt::Const => {
                let w = if self.tt(0) == Tt::Dim { "DIM" } else { "CONST" };
                return self.err(&format!("{} geht nicht hinter THEN/ELSE -- die Variable vor dem IF \
                                          anlegen und im IF nur zuweisen (oder das IF mehrzeilig \
                                          schreiben, mit END IF)", w));
            }
            Tt::For | Tt::While | Tt::Repeat | Tt::Select | Tt::Try | Tt::With => {
                let w = self.tt(0).name();
                return self.err(&format!("{} geht nicht im einzeiligen IF -- IF ... THEN, dann {} auf \
                                          eigener Zeile, am Ende END IF", w, w));
            }
            _ => {}
        }
        match self.tt(0) {
            Tt::Print => {
                self.pos += 1;
                // Review-Fund: fehlte Tt::Colon in dieser Leer-PRINT-Erkennung
                // (print_items() selbst behandelt ':' als Trenner korrekt) --
                // `PRINT : PRINT "x"` (klassisches BASIC fuer eine Leerzeile)
                // schickte das ':' in print_items()->expression() und warf
                // "Unerwartetes Token COLON".
                if self.checks(&[Tt::Newline, Tt::Else, Tt::Colon]) || self.at_end() {
                    return Ok(Node::Print { items: vec![], seps: vec![], newline: true });
                }
                let (items, seps, newline) = self.print_items()?;
                Ok(Node::Print { items, seps, newline })
            }
            Tt::Ident if self.is_assignment_lookahead() => self.assign_from_lvalue(),
            // Review-Fund: `Dot`/`Lparen`-Tupel-Ziele fehlten hier komplett
            // (im Gegensatz zu statement_inner) -- `IF ok THEN .hp = 0` in
            // einem WITH-Block bzw. `IF ok THEN (a, b) = f()` fielen auf den
            // generischen `_`-Zweig durch: `=` ist dort eine Vergleichs-
            // Operation in expression(), die Zuweisung ging also lautlos als
            // verworfener Vergleichswert verloren.
            // Die KERN-Fassungen: den Zeilenabschluss verbraucht `if_stmt`.
            Tt::Dot if !self.with_stack.is_empty() => self.dot_assign_in_with_kern(),
            Tt::Lparen if self.is_tuple_assign_lookahead() => self.tuple_assign_kern(),
            Tt::Return => {
                self.pos += 1;
                // Review-Fund: fehlte ebenfalls Tt::Colon -- `IF done THEN
                // RETURN : PRINT "x"` warf "Unerwartetes Token COLON", weil
                // RETURN ohne Operand hier nur vor Newline/Else/EOF erkannt
                // wurde (BREAK/CONTINUE direkt darunter brauchen das nicht,
                // die haben nie einen Operanden).
                let value = if !(self.checks(&[Tt::Newline, Tt::Else, Tt::Colon]) || self.at_end()) {
                    Some(Box::new(self.expression()?))
                } else { None };
                Ok(Node::Return(value))
            }
            Tt::Break => { self.pos += 1; Ok(Node::Break) }
            Tt::Continue => self.continue_kern(),
            // Einzeiler-Form (`IF ... THEN THROW ...`) -- nimmt den Code
            // genauso wie die Block-Form, sonst gaebe es zwei Wahrheiten.
            Tt::Throw => {
                self.pos += 1;
                let erst = self.expression()?;
                if self.matches(Tt::Comma) {
                    let meldung = self.expression()?;
                    return Ok(Node::Throw { value: Box::new(meldung), code: Some(Box::new(erst)) });
                }
                Ok(Node::Throw { value: Box::new(erst), code: None })
            }
            _ => {
                let e = self.expression()?;
                // Review-Fund (Sicherheitsnetz): jede Lvalue-Form, die trotz
                // der obigen Zweige noch durchrutscht (z.B. ein Membername,
                // der wie ein Keyword lexed, als Ziel EINER einzelnen
                // Zuweisung ohne with_stack), soll nicht lautlos als
                // verworfener Vergleichswert enden -- kein gueltiges
                // DH-Programm berechnet einen Top-Level-Vergleich und
                // verwirft ihn.
                if let Node::BinaryOp { op, .. } = &e {
                    if op.as_str() == "=" {
                        return self.err("'=' als Anweisung -- meintest du eine Zuweisung?");
                    }
                }
                Ok(Node::ExprStmt { expr: Box::new(e) })
            }
        }
    }

    // ------------------------------------------------------ Loops
    fn while_stmt(&mut self) -> R<Node> {
        self.expect(Tt::While, "")?;
        let cond = self.expression()?;
        self.consume_terminator()?;
        // `END WHILE` (VB) schliesst genauso wie WEND. Ein anderes END auf
        // dieser Ebene (END SUB, END IF ...) ist ein Fehler an der Stelle --
        // `block_until` haelt an jedem END, das nicht selbst beendet.
        let body = self.block_in("while", &[Tt::Wend, Tt::End], "WEND erwartet, Programmende erreicht")?;
        if self.matches(Tt::End) {
            if !self.matches(Tt::While) {
                return self.err("WEND (oder END WHILE) erwartet -- hier endet noch die WHILE-Schleife");
            }
        } else {
            self.expect(Tt::Wend, "")?;
        }
        self.consume_terminator()?;
        Ok(Node::While { condition: Box::new(cond), body })
    }

    fn repeat(&mut self) -> R<Node> {
        self.expect(Tt::Repeat, "")?;
        self.consume_terminator()?;
        let body = self.block_in("repeat", &[Tt::Until], "UNTIL erwartet, Programmende erreicht")?;
        self.expect(Tt::Until, "")?;
        let cond = self.expression()?;
        self.consume_terminator()?;
        Ok(Node::Repeat { body, condition: Box::new(cond) })
    }

    /// Faengt `DO` als Schleifen-Anfang -- KONTEXTUELL, kein Schluesselwort.
    ///
    /// `do` und `loop` bleiben gewoehnliche Bezeichner (genau wie `each`),
    /// sonst waere `DIM dO AS INTEGER` in bestehendem Code ploetzlich ein
    /// Fehler -- `examples/127_filedialog.dh` macht das. Als Schleife zaehlt
    /// `DO` nur, wenn danach WHILE, UNTIL oder das Zeilenende steht; eine
    /// Zuweisung (`dO = 0`) oder ein Aufruf hat dort etwas anderes.
    fn ist_do_schleife(&self) -> bool {
        if sval(self.peek(0)) != "do" { return false; }
        matches!(self.tt(1), Tt::While | Tt::Until | Tt::Newline | Tt::Colon)
    }

    /// Ist das aktuelle Token das abschliessende `LOOP`?
    fn ist_loop(&self) -> bool {
        self.check(Tt::Ident) && sval(self.peek(0)) == "loop"
    }

    /// `DO ... LOOP` in allen fuenf Formen.
    ///
    /// Erzeugt KEINEN eigenen Knoten: Kopf-Pruefung wird zu `While`,
    /// Fuss-Pruefung zu `Repeat`. Damit erben beide Formen ohne weiteres
    /// Zutun BREAK, CONTINUE und die Sprungmarken-Verwaltung des Compilers.
    fn do_loop(&mut self) -> R<Node> {
        self.pos += 1;   // 'do'
        let kopf = match self.tt(0) {
            Tt::While => { self.pos += 1; Some((false, self.expression()?)) }
            Tt::Until => { self.pos += 1; Some((true, self.expression()?)) }
            _ => None,
        };
        self.consume_terminator()?;
        let mut body = Vec::new();
        self.bloecke.push("do");
        while !self.ist_loop() {
            if self.at_end() { return self.err("LOOP erwartet, Programmende erreicht"); }
            body.push(self.statement()?);
        }
        self.bloecke.pop();
        self.pos += 1;   // 'loop'
        let fuss = match self.tt(0) {
            Tt::While => { self.pos += 1; Some((false, self.expression()?)) }
            Tt::Until => { self.pos += 1; Some((true, self.expression()?)) }
            _ => None,
        };
        self.consume_terminator()?;
        if kopf.is_some() && fuss.is_some() {
            return self.err("DO: die Bedingung gehoert entweder nach oben (DO WHILE/UNTIL) oder nach unten (LOOP WHILE/UNTIL), nicht an beide Stellen");
        }
        // `NOT c` fuer die UNTIL-Formen; `While` laeuft solange wahr,
        // `Repeat` laeuft BIS wahr -- daher die vertauschte Verneinung.
        fn verneine(n: Node) -> Node {
            Node::UnaryOp { op: "not".into(), operand: Box::new(n) }
        }
        Ok(match (kopf, fuss) {
            (Some((false, c)), _) => Node::While { condition: Box::new(c), body },
            (Some((true, c)), _) => Node::While { condition: Box::new(verneine(c)), body },
            (None, Some((false, c))) => Node::Repeat { body, condition: Box::new(verneine(c)) },
            (None, Some((true, c))) => Node::Repeat { body, condition: Box::new(c) },
            // `DO ... LOOP` ohne Bedingung: laeuft, bis BREAK oder RETURN.
            (None, None) => Node::While { condition: Box::new(Node::BoolLit(true)), body },
        })
    }

    fn data(&mut self) -> R<Node> {
        self.expect(Tt::Data, "")?;
        let mut values = vec![self.data_literal()?];
        while self.matches(Tt::Comma) { values.push(self.data_literal()?); }
        self.consume_terminator()?;
        Ok(Node::Data { values })
    }

    fn data_literal(&mut self) -> R<Node> {
        let tok = self.peek(0).clone();
        match tok.tt {
            Tt::Number => { self.pos += 1; Ok(Node::NumberLit(num_of(&tok))) }
            Tt::Str => { self.pos += 1; Ok(Node::StringLit(sval(&tok))) }
            Tt::True => { self.pos += 1; Ok(Node::BoolLit(true)) }
            Tt::False => { self.pos += 1; Ok(Node::BoolLit(false)) }
            Tt::Minus => {
                self.pos += 1;
                let inner = self.peek(0).clone();
                if inner.tt != Tt::Number { return self.err("DATA: nach Minus erwartet eine Zahl"); }
                self.pos += 1;
                Ok(Node::UnaryOp { op: "-".into(), operand: Box::new(Node::NumberLit(num_of(&inner))) })
            }
            _ => self.err("DATA: Erwartet Literal (Zahl, String, TRUE, FALSE)"),
        }
    }

    fn read(&mut self) -> R<Node> {
        self.expect(Tt::Read, "")?;
        let mut targets = vec![self.read_target()?];
        while self.matches(Tt::Comma) { targets.push(self.read_target()?); }
        self.consume_terminator()?;
        Ok(Node::Read { targets })
    }

    fn read_target(&mut self) -> R<Node> {
        if self.tt(0) != Tt::Ident { return self.err("READ: Erwartet Variable als Ziel"); }
        self.postfix()
    }

    fn restore(&mut self) -> R<Node> {
        self.expect(Tt::Restore, "")?;
        self.consume_terminator()?;
        Ok(Node::Restore)
    }

    fn for_stmt(&mut self) -> R<Node> {
        self.expect(Tt::For, "")?;
        if self.check(Tt::Ident) && sval(self.peek(0)) == "each" && self.tt(1) == Tt::Ident {
            self.pos += 1; // 'each'
            let var = sval(&self.expect(Tt::Ident, "Erwartet Iterationsvariable nach FOR EACH")?);
            // `FOR EACH k, v IN m` -- die Paar-Form. Bei einer MAP laeuft sie
            // ueber Schluessel UND Wert statt nur ueber die Schluessel.
            let var2 = if self.matches(Tt::Comma) {
                Some(sval(&self.expect(Tt::Ident, "Erwartet zweite Iterationsvariable nach dem Komma")?))
            } else { None };
            self.expect(Tt::In, "Erwartet IN nach FOR EACH <var>")?;
            let iterable = self.expression()?;
            self.consume_terminator()?;
            let body = self.block_in("for", &[Tt::Next], "NEXT erwartet, Programmende erreicht")?;
            self.expect(Tt::Next, "")?;
            if self.check(Tt::Ident) { self.pos += 1; }
            self.consume_terminator()?;
            return Ok(Node::ForEach { var, var2, iterable: Box::new(iterable), body });
        }
        let var = sval(&self.expect(Tt::Ident, "Erwartet Schleifenvariable")?);
        self.expect(Tt::Eq, "")?;
        let start = self.expression()?;
        self.expect(Tt::To, "Erwartet TO")?;
        let end = self.expression()?;
        let step = if self.matches(Tt::Step) { Some(Box::new(self.expression()?)) } else { None };
        self.consume_terminator()?;
        let body = self.block_in("for", &[Tt::Next], "NEXT erwartet, Programmende erreicht")?;
        self.expect(Tt::Next, "")?;
        if self.check(Tt::Ident) { self.pos += 1; }
        self.consume_terminator()?;
        Ok(Node::For { var, start: Box::new(start), end: Box::new(end), step, body })
    }

    // ------------------------------------------------------ Params
    fn params(&mut self) -> R<Vec<Param>> {
        self.expect(Tt::Lparen, "")?;
        let mut params = Vec::new();
        if !self.check(Tt::Rparen) {
            let p = self.param()?;
            let mut seen_variadic = p.is_variadic;
            let mut seen_default = p.default.is_some();
            params.push(p);
            while self.matches(Tt::Comma) {
                if seen_variadic {
                    return self.err("Variadic-Parameter (`...args`) muss der letzte Parameter sein");
                }
                let p = self.param()?;
                if seen_default && p.default.is_none() && !p.is_variadic {
                    return self.err("Parameter ohne Default folgt auf einen Parameter mit Default");
                }
                if p.default.is_some() { seen_default = true; }
                if p.is_variadic { seen_variadic = true; }
                params.push(p);
            }
        }
        self.expect(Tt::Rparen, "")?;
        Ok(params)
    }

    fn param(&mut self) -> R<Param> {
        if self.matches(Tt::Ellipsis) {
            let name = sval(&self.expect(Tt::Ident, "Erwartet Variadic-Parametername nach '...'")?);
            return Ok(Param { name, type_name: "tuple".into(), default: None,
                              by_ref: false, is_variadic: true });
        }
        let by_ref = self.matches(Tt::Byref);
        // `BYVAL` ist hier die Vorgabe -- das Wort wird uebergangen.
        if !by_ref && self.check(Tt::Ident) && sval(self.peek(0)) == "byval" && self.tt(1) == Tt::Ident {
            self.pos += 1;
        }
        if self.check(Tt::Ident) && sval(self.peek(0)) == "optional" && self.tt(1) == Tt::Ident {
            return self.err("OPTIONAL gibt es nicht -- ein Parameter mit Vorgabewert ist optional: x AS INTEGER = 0");
        }
        let name = sval(&self.expect(Tt::Ident, "Erwartet Parametername")?);
        self.expect(Tt::As, "Erwartet AS nach Parametername")?;
        let type_name = self.parse_type()?;
        let mut default = None;
        if self.matches(Tt::Eq) {
            if by_ref { return self.err("BYREF-Parameter koennen keinen Default-Wert haben"); }
            default = Some(self.expression()?);
        }
        Ok(Param { name, type_name, default, by_ref, is_variadic: false })
    }

    /// Sammelt Statements, bis eines der `terminators`-Tokens erreicht ist
    /// (oder EOF -> Fehler `what`). Ersetzt die frueher ~13x fast identisch
    /// duplizierte "while !check(...) { if at_end() {err} push(statement()) }"
    /// Schleife (WITH/TRY/IF/SELECT-CASE/WHILE/REPEAT/FOR/FOR EACH/SUB/
    /// FUNCTION/OPERATOR/PROPERTY). Konsumiert den Terminator NICHT selbst --
    /// der Aufrufer prueft/erwartet ihn danach.
    fn block_until(&mut self, terminators: &[Tt], what: &str) -> R<Vec<Node>> {
        let mut body = Vec::new();
        // Ein `END` allein auf der Zeile beendet das Programm (klassisches
        // BASIC) und schliesst keinen Block -- sonst haelt jeder Block daran.
        while !self.checks(terminators) || self.ist_programm_ende() {
            if self.at_end() { return self.err(what); }
            body.push(self.statement()?);
        }
        Ok(body)
    }

    /// `block_until`, waehrend `art` als offener Block gilt (fuer EXIT).
    fn block_in(&mut self, art: &'static str, terminators: &[Tt], what: &str) -> R<Vec<Node>> {
        self.bloecke.push(art);
        let r = self.block_until(terminators, what);
        self.bloecke.pop();
        r
    }

    /// `FUNCTION(a, b AS INTEGER) ausdruck` bzw. `SUB(x) anweisung`. Ein
    /// Parameter ohne AS nimmt jeden Wert. Kein Vorgabewert, kein BYREF,
    /// kein `...` -- wer das braucht, schreibt eine benannte FUNCTION.
    fn lambda(&mut self) -> R<Node> {
        let ist_sub = self.tt(0) == Tt::Sub;
        self.pos += 1;
        self.expect(Tt::Lparen, "")?;
        let mut params = Vec::new();
        if !self.check(Tt::Rparen) {
            loop {
                if self.check(Tt::Byref) || self.check(Tt::Ellipsis) {
                    return self.err("Ein Lambda nimmt nur einfache Parameter (kein BYREF, kein ...) -- dafuer eine benannte FUNCTION schreiben");
                }
                let name = sval(&self.expect(Tt::Ident, "Erwartet Parametername")?);
                let type_name = if self.matches(Tt::As) { self.parse_type()? } else { "any".to_string() };
                if self.check(Tt::Eq) {
                    return self.err("Ein Lambda hat keine Vorgabewerte -- dafuer eine benannte FUNCTION schreiben");
                }
                params.push(Param { name, type_name, default: None, by_ref: false, is_variadic: false });
                if !self.matches(Tt::Comma) { break; }
            }
        }
        self.expect(Tt::Rparen, "Erwartet ')' am Ende der Lambda-Parameter")?;
        if self.checks(&[Tt::Newline, Tt::Colon]) || self.at_end() {
            return self.err(if ist_sub {
                "Ein Lambda ist EINE Anweisung in derselben Zeile: SUB() zaehler += 1 -- fuer mehr eine benannte SUB schreiben"
            } else {
                "Ein Lambda ist EIN Ausdruck in derselben Zeile: FUNCTION(x) x * 2 -- fuer mehr eine benannte FUNCTION schreiben"
            });
        }
        let body = if ist_sub { self.inline_statement()? } else { self.expression()? };
        Ok(Node::Lambda { params, body: Box::new(body), ist_sub })
    }

    fn sub_decl(&mut self) -> R<Node> {
        self.expect(Tt::Sub, "")?;
        if self.check(Tt::New) {
            return self.err("SUB New gibt es nicht -- der Konstruktor einer Klasse heisst SUB Init(...), NEW Klasse(...) ruft ihn");
        }
        let name = sval(&self.expect(Tt::Ident, "Erwartet SUB-Name")?);
        let params = self.params()?;
        self.consume_terminator()?;
        let body = self.block_in("sub", &[Tt::End], "END SUB erwartet, Programmende erreicht")?;
        self.expect(Tt::End, "")?;
        self.end_wort(Tt::Sub, "SUB")?;
        self.consume_terminator()?;
        Ok(Node::SubDecl { name, params, body })
    }

    /// `DECLARE SUB|FUNCTION name LIB "bib" [ALIAS "c_name"] (...) [AS typ]`
    /// -- eine Funktion aus einer fremden Bibliothek (docs/intern/entwurf-ffi.md).
    /// `DECLARE`, `LIB` und `ALIAS` sind keine Schluesselwoerter: sie zaehlen
    /// nur hier. Die Typwoerter (`LONG`, `ZEIGER`, `TEXT` ...) gibt es nur in
    /// dieser Zeile, `ffi::typ_zeichen` prueft sie.
    fn declare_lib(&mut self) -> R<Node> {
        self.pos += 1;                                  // DECLARE
        let ist_sub = self.check(Tt::Sub);
        self.pos += 1;                                  // SUB | FUNCTION
        let tok = self.expect(Tt::Ident, "Erwartet den Namen nach DECLARE SUB/FUNCTION")?;
        let name = sval(&tok);
        // Ohne ALIAS ist der Name zugleich der in der Bibliothek -- dort mit
        // der Schreibweise aus dem Quelltext.
        let c_name = tok.orig.as_deref().map(str::to_string).unwrap_or_else(|| name.clone());
        if !(self.check(Tt::Ident) && sval(self.peek(0)) == "lib") {
            return self.err(&format!(
                "DECLARE braucht man in Drachenhauch nur fuer fremde Bibliotheken: DECLARE {} {} LIB \"bibliothek\" (...) -- eine eigene SUB/FUNCTION darf vor oder nach ihrem Aufruf stehen, ohne DECLARE",
                if ist_sub { "SUB" } else { "FUNCTION" }, name));
        }
        self.pos += 1;                                  // LIB
        // Der Name als Text oder als CONST mit festem Text (`LIB GTK`) --
        // eine CONST traegt die Namen aller Systeme einmal statt je Zeile.
        // Der Compiler setzt sie ein; hier steht sie mit einem Vorsatz.
        let lib = if self.check(Tt::Str) {
            sval(self.peek(0))
        } else if self.check(Tt::Ident) {
            format!("{}{}", crate::ffi::LIB_CONST, sval(self.peek(0)))
        } else {
            return self.err("Erwartet den Namen der Bibliothek in Anfuehrungszeichen nach LIB, z.B. LIB \"user32\" -- oder eine CONST mit dem Namen");
        };
        self.pos += 1;
        if lib.trim().is_empty() { return self.err("Der Name der Bibliothek ist leer"); }
        let anzeige = c_name.clone();
        // Der Name in der Bibliothek steht IMMER fest -- ein Namensraum
        // (`IMPORT "x.dh" AS m`) benennt `name` spaeter um, der C-Name bleibt.
        let mut alias = Some(c_name);
        if self.check(Tt::Ident) && sval(self.peek(0)) == "alias" {
            self.pos += 1;
            if !self.check(Tt::Str) {
                return self.err("Erwartet den Namen in der Bibliothek in Anfuehrungszeichen nach ALIAS");
            }
            alias = Some(sval(self.peek(0)));
            self.pos += 1;
        }
        let mut params = Vec::new();
        if self.matches(Tt::Lparen) {
            if !self.check(Tt::Rparen) {
                loop {
                    // `...` am Ende: beliebig viele weitere Argumente (printf).
                    if self.matches(Tt::Ellipsis) {
                        if self.check(Tt::Ident) { self.pos += 1; }     // `...rest` -- der Name zaehlt nicht
                        if !self.check(Tt::Rparen) {
                            return self.err("... steht am Ende der Parameter -- danach kommt nichts mehr");
                        }
                        if params.is_empty() {
                            return self.err("Vor ... braucht es mindestens einen festen Parameter (in C wie printf(format, ...))");
                        }
                        params.push(("...".to_string(), "*".to_string(), false));
                        break;
                    }
                    let by_ref = self.matches(Tt::Byref);
                    // BYVAL ist fuer Zahlen die Vorgabe; vor einem Struct heisst es:
                    // als Wert, nicht als Zeiger auf seine Bytes.
                    let mut by_val = false;
                    if !by_ref && self.check(Tt::Ident) && sval(self.peek(0)) == "byval" && self.tt(1) == Tt::Ident {
                        self.pos += 1;
                        by_val = true;
                    }
                    let pname = sval(&self.expect(Tt::Ident, "Erwartet Parametername")?);
                    self.expect(Tt::As, "Erwartet AS nach Parametername")?;
                    let wort = if self.check(Tt::Function) || self.check(Tt::Sub) {
                        if by_ref {
                            return self.err("BYREF geht nicht bei einem Rueckruf -- die Bibliothek bekommt ohnehin einen Zeiger auf die Funktion");
                        }
                        self.ffi_rueckruf()?
                    } else if self.check(Tt::Ident) && !sval(self.peek(0)).is_empty()
                        && crate::ffi::typ_zeichen(&sval(self.peek(0))).is_none()
                        && crate::ffi::typ_vorschlag(&sval(self.peek(0))).is_none() {
                        // Ein STRUCT ... LAYOUT C -- ob es ihn gibt, weiss erst
                        // der Compiler (er darf weiter unten stehen).
                        if by_ref {
                            return self.err("BYREF braucht ein Struct nicht -- die Bibliothek bekommt ohnehin einen Zeiger auf seine Bytes");
                        }
                        let w = format!("{}{}", if by_val { '~' } else { '#' }, sval(self.peek(0)).to_lowercase());
                        self.pos += 1;
                        w
                    } else {
                        self.ffi_typwort()?
                    };
                    if by_ref && matches!(wort.as_str(), "valist" | "va_list") {
                        self.pos -= 1;
                        return self.err("BYREF geht nicht bei VALIST -- die Bibliothek bekommt ohnehin einen Zeiger auf die Werte");
                    }
                    if by_ref && matches!(wort.as_str(), "text" | "cstr" | "wtext" | "wstr" | "buffer") {
                        self.pos -= 1;
                        return self.err(&format!(
                            "BYREF geht nur bei Zahlen und ZEIGER -- {} ist schon ein Zeiger; Text, den die Bibliothek schreibt, kommt ueber einen BUFFER",
                            wort.to_uppercase()));
                    }
                    params.push((pname, wort, by_ref));
                    if !self.matches(Tt::Comma) { break; }
                }
            }
            self.expect(Tt::Rparen, "Erwartet ')'")?;
        }
        let ret = if ist_sub {
            if self.check(Tt::As) {
                return self.err("Eine SUB gibt nichts zurueck -- mit Rueckgabe heisst es DECLARE FUNCTION");
            }
            None
        } else {
            self.expect(Tt::As, "Erwartet AS <Rueckgabetyp> -- ohne Rueckgabe heisst es DECLARE SUB")?;
            // Ein STRUCT ... LAYOUT C kommt als Wert zurueck (liefert die
            // Bibliothek einen Zeiger auf einen, ist die Rueckgabe ZEIGER).
            if self.check(Tt::Ident) && crate::ffi::typ_zeichen(&sval(self.peek(0))).is_none()
                && crate::ffi::typ_vorschlag(&sval(self.peek(0))).is_none() {
                let w = format!("~{}", sval(self.peek(0)).to_lowercase());
                self.pos += 1;
                self.consume_terminator()?;
                return Ok(Node::DeclareLib { name, anzeige, lib, alias, params, ret: Some(w) });
            }
            let wort = self.ffi_typwort()?;
            if wort == "buffer" {
                self.pos -= 1;
                return self.err("BUFFER geht nur als Parameter -- liefert die Bibliothek Speicher, ist die Rueckgabe ein ZEIGER");
            }
            if matches!(wort.as_str(), "valist" | "va_list") {
                self.pos -= 1;
                return self.err("VALIST geht nur als Parameter -- eine Liste von Werten fuer vprintf und Co.");
            }
            Some(wort)
        };
        self.consume_terminator()?;
        Ok(Node::DeclareLib { name, anzeige, lib, alias, params, ret })
    }

    /// Ein Rueckruf als Typ eines Parameters: `FUNCTION(a AS typ, ...) AS typ`
    /// oder `SUB(...)` -- die Schreibweise von FreeBASIC. Ergebnis fuer den
    /// Compiler: "@" + Rueckgabe-Zeichen + Parameter-Zeichen (`@lzz`); ein
    /// Struct als Wert (`BYVAL p AS Punkt`, Rueckgabe `AS Punkt`) steht als
    /// `{punkt}` darin, der Compiler setzt seine Lage ein.
    fn ffi_rueckruf(&mut self) -> R<String> {
        let ist_sub = self.check(Tt::Sub);
        self.pos += 1;                                  // FUNCTION | SUB
        self.expect(Tt::Lparen,
            "Erwartet '(' -- ein Rueckruf nennt seine Parameter: FUNCTION(a AS ZEIGER, b AS ZEIGER) AS LONG")?;
        let mut zeichen = String::new();
        if !self.check(Tt::Rparen) {
            loop {
                if self.check(Tt::Byref) {
                    return self.err("BYREF gibt es in einem Rueckruf nicht -- was die Bibliothek als Zeiger uebergibt, kommt als ZEIGER an");
                }
                // BYVAL vor einem Struct: er kommt als Wert (`BYVAL p AS Punkt`).
                let mut by_val = false;
                if self.check(Tt::Ident) && sval(self.peek(0)) == "byval" && self.tt(1) == Tt::Ident {
                    self.pos += 1;
                    by_val = true;
                }
                // Der Name ist freiwillig: `a AS ZEIGER` oder nur `ZEIGER`.
                if self.check(Tt::Ident) && self.tt(1) == Tt::As { self.pos += 2; }
                if self.check(Tt::Ident) && crate::ffi::typ_zeichen(&sval(self.peek(0))).is_none()
                    && crate::ffi::typ_vorschlag(&sval(self.peek(0))).is_none() {
                    // Ein STRUCT ... LAYOUT C -- ob es ihn gibt, weiss erst der Compiler.
                    if !by_val {
                        return self.err(&format!(
                            "Ein Struct im Rueckruf: mit BYVAL kommt er als Wert (BYVAL p AS {}) -- uebergibt die Bibliothek einen Zeiger darauf, heisst der Parameter ZEIGER, BUFFER_AUS_ZEIGER liest ihn",
                            sval(self.peek(0)).to_uppercase()));
                    }
                    zeichen.push_str(&format!("{{{}}}", sval(self.peek(0)).to_lowercase()));
                    self.pos += 1;
                    if !self.matches(Tt::Comma) { break; }
                    continue;
                }
                if by_val {
                    return self.err("BYVAL steht im Rueckruf nur vor einem Struct -- Zahlen kommen ohnehin als Wert");
                }
                let w = self.ffi_typwort()?;
                if w == "buffer" {
                    self.pos -= 1;
                    return self.err("Ein Rueckruf bekommt keinen BUFFER -- Speicher der Bibliothek kommt als ZEIGER an, BUFFER_AUS_ZEIGER liest ihn");
                }
                if matches!(w.as_str(), "valist" | "va_list") {
                    self.pos -= 1;
                    return self.err("Ein Rueckruf bekommt (noch) keinen VALIST -- eine Liste der Bibliothek kommt als ZEIGER an");
                }
                zeichen.push(crate::ffi::typ_zeichen(&w).unwrap_or('q'));
                if !self.matches(Tt::Comma) { break; }
            }
        }
        self.expect(Tt::Rparen, "Erwartet ')' am Ende der Parameter des Rueckrufs")?;
        let rueck = if ist_sub {
            if self.check(Tt::As) {
                return self.err("Ein Rueckruf mit SUB gibt nichts zurueck -- mit Rueckgabe heisst es FUNCTION(...) AS typ");
            }
            'v'
        } else {
            self.expect(Tt::As, "Erwartet AS <Rueckgabetyp> nach FUNCTION(...) -- ohne Rueckgabe heisst es SUB(...)")?;
            // Ein Struct als Wert zurueck.
            if self.check(Tt::Ident) && crate::ffi::typ_zeichen(&sval(self.peek(0))).is_none()
                && crate::ffi::typ_vorschlag(&sval(self.peek(0))).is_none() {
                let w = format!("{{{}}}", sval(self.peek(0)).to_lowercase());
                self.pos += 1;
                return Ok(format!("@{}{}", w, zeichen));
            }
            let w = self.ffi_typwort()?;
            if matches!(w.as_str(), "text" | "cstr" | "wtext" | "wstr" | "buffer" | "valist" | "va_list") {
                self.pos -= 1;
                return self.err("Ein Rueckruf liefert eine Zahl, einen ZEIGER oder BOOLEAN -- keinen Text und keinen BUFFER (wem gehoerte der Speicher danach?)");
            }
            crate::ffi::typ_zeichen(&w).unwrap_or('q')
        };
        Ok(format!("@{}{}", rueck, zeichen))
    }

    /// Ein Typwort der DECLARE-Zeile (klein); sonst ein Fehler mit Vorschlag.
    fn ffi_typwort(&mut self) -> R<String> {
        let w = sval(self.peek(0)).to_lowercase();
        if w.is_empty() || crate::ffi::typ_zeichen(&w).is_none() {
            if w.is_empty() { return self.err("Erwartet einen Typ (LONG, ZEIGER, TEXT ...)"); }
            return self.err(&crate::ffi::typ_hinweis(&w));
        }
        self.pos += 1;
        Ok(w)
    }

    fn function_decl(&mut self) -> R<Node> {
        self.expect(Tt::Function, "")?;
        let name = sval(&self.expect(Tt::Ident, "Erwartet FUNCTION-Name")?);
        let params = self.params()?;
        self.expect(Tt::As, "Erwartet AS <Rueckgabetyp> nach Parameterliste")?;
        let return_type = self.parse_type()?;
        self.consume_terminator()?;
        let body = self.block_in("function", &[Tt::End], "END FUNCTION erwartet, Programmende erreicht")?;
        self.expect(Tt::End, "")?;
        self.end_wort(Tt::Function, "FUNCTION")?;
        self.consume_terminator()?;
        Ok(Node::FunctionDecl { name, params, return_type, body })
    }

    fn operator_decl(&mut self) -> R<Node> {
        self.expect(Tt::Operator, "")?;
        let op_name = match operator_name(self.tt(0)) {
            Some(n) => n,
            None => return self.err("OPERATOR: erwartet einen der Operatoren + - * / MOD = <> < > <= >="),
        };
        self.pos += 1;
        let params = self.params()?;
        if params.len() != 1 { return self.err("OPERATOR: erwartet genau 1 Parameter (other)"); }
        if params[0].by_ref { return self.err("OPERATOR: Parameter darf nicht BYREF sein"); }
        if params[0].is_variadic { return self.err("OPERATOR: Parameter darf nicht variadic sein"); }
        self.expect(Tt::As, "Erwartet AS <Rueckgabetyp> nach OPERATOR-Parameter")?;
        let return_type = self.parse_type()?;
        self.consume_terminator()?;
        let body = self.block_in("function", &[Tt::End], "END OPERATOR erwartet, Programmende erreicht")?;
        self.expect(Tt::End, "")?;
        self.end_wort(Tt::Operator, "OPERATOR")?;
        self.consume_terminator()?;
        Ok(Node::FunctionDecl { name: op_name.into(), params, return_type, body })
    }

    fn return_stmt(&mut self) -> R<Node> {
        self.expect(Tt::Return, "")?;
        // Review-Fund: fehlte Tt::Colon -- `x = 1 : RETURN : y = 2` warf
        // "Unerwartetes Token COLON", weil das ':' als Start eines
        // (nicht-existenten) Rueckgabewert-Ausdrucks interpretiert wurde.
        // BREAK/CONTINUE brauchen diese Pruefung nicht (nie ein Operand).
        let value = if !self.check(Tt::Newline) && !self.check(Tt::Colon) && !self.at_end() {
            Some(Box::new(self.expression()?))
        } else { None };
        self.consume_terminator()?;
        Ok(Node::Return(value))
    }

    // ------------------------------------------------------ CLASS
    fn property_decl(&mut self) -> R<(Node, Node)> {
        self.expect(Tt::Property, "")?;
        let kind_tok = self.peek(0).clone();
        let kind = sval(&kind_tok);
        if kind_tok.tt != Tt::Ident || (kind != "get" && kind != "set") {
            return self.err("Erwartet GET oder SET nach PROPERTY");
        }
        self.pos += 1;
        let prop_name = sval(&self.expect(Tt::Ident, "Erwartet Property-Name")?);
        let internal = format!("__{}_{}", kind, prop_name.to_lowercase());
        let params = self.params()?;
        let func = if kind == "get" {
            self.expect(Tt::As, "Erwartet AS <Rueckgabetyp> nach PROPERTY GET-Parametern")?;
            let return_type = self.parse_type()?;
            self.consume_terminator()?;
            let body = self.block_in("function", &[Tt::End], "END PROPERTY erwartet, Programmende erreicht")?;
            self.expect(Tt::End, "")?;
            self.end_wort(Tt::Property, "PROPERTY")?;
            self.consume_terminator()?;
            if !params.is_empty() { return self.err("PROPERTY GET nimmt keine Parameter"); }
            Node::FunctionDecl { name: internal, params, return_type, body }
        } else {
            self.consume_terminator()?;
            let body = self.block_in("sub", &[Tt::End], "END PROPERTY erwartet, Programmende erreicht")?;
            self.expect(Tt::End, "")?;
            self.end_wort(Tt::Property, "PROPERTY")?;
            self.consume_terminator()?;
            if params.len() != 1 {
                return self.err("PROPERTY SET muss genau einen Parameter haben (den neuen Wert)");
            }
            Node::SubDecl { name: internal, params, body }
        };
        let pd = Node::PropertyDecl { name: prop_name, kind, func: Box::new(func.clone()) };
        Ok((pd, func))
    }

    fn class_decl(&mut self) -> R<Node> {
        self.expect(Tt::Class, "")?;
        let name = sval(&self.expect(Tt::Ident, "Erwartet Klassenname nach CLASS")?);
        let mut parent = None;
        if self.matches(Tt::Extends) {
            parent = Some(sval(&self.expect(Tt::Ident, "Erwartet Elternklassen-Name nach EXTENDS")?));
        }
        // IMPLEMENTS ist wie ABSTRACT kein Schluesselwort: nur hier im Kopf
        // einer Klasse hat es Bedeutung, eine Variable `implements` bleibt.
        let mut interfaces = Vec::new();
        if self.check(Tt::Ident) && sval(self.peek(0)) == "implements" {
            self.pos += 1;
            interfaces = self.namensliste("IMPLEMENTS")?;
            if self.check(Tt::Extends) {
                return self.err("Erst EXTENDS, dann IMPLEMENTS: CLASS Kreis EXTENDS Form IMPLEMENTS Zeichenbar");
            }
        }
        if (self.check(Tt::Ident) && sval(self.peek(0)) == "inherits")
            || self.check(Tt::Colon) && self.tt(1) == Tt::Ident && self.tt(2) == Tt::Newline {
            return self.err("Eine Klasse erbt mit EXTENDS: CLASS Hund EXTENDS Tier");
        }
        if self.check(Tt::Comma) && parent.is_some() {
            return self.err("Eine Klasse hat nur eine Elternklasse. Mehrere Vertraege sagt sie mit IMPLEMENTS zu: CLASS Kreis EXTENDS Form IMPLEMENTS Zeichenbar, Speicherbar");
        }
        self.consume_terminator()?;
        let mut fields = Vec::new();
        let mut methods = Vec::new();
        let mut statics = Vec::new();
        let mut properties = Vec::new();
        let mut abstracts: Vec<String> = Vec::new();
        while !self.check(Tt::End) {
            if self.at_end() { return self.err("END CLASS erwartet, Programmende erreicht"); }
            if self.check(Tt::Newline) { self.pos += 1; continue; }
            let (kopf, spalte, vorher) = (self.peek(0).line, self.peek(0).col, methods.len());
            // ABSTRACT ist bewusst KEIN Schluesselwort, sondern ein Identifier
            // mit Vorausschau -- ein neues reserviertes Wort wuerde `DIM
            // abstract AS ...` in bestehendem Code zum Fehler machen.
            if self.check(Tt::Ident) && sval(self.peek(0)) == "abstract"
                && matches!(self.tt(1), Tt::Sub | Tt::Function) {
                self.pos += 1;
                let (decl, name) = self.abstract_decl()?;
                abstracts.push(name);
                methods.push(decl);
            } else if self.check(Tt::Static) {
                self.pos += 1;
                if !self.check(Tt::Const) { return self.err("Erwartet CONST nach STATIC im CLASS-Body"); }
                statics.push(self.const_stmt()?);
            } else if self.check(Tt::Property) {
                let (pd, internal) = self.property_decl()?;
                properties.push(pd);
                methods.push(internal);
            } else if self.check(Tt::Dim) {
                fields.extend(self.feld_dim()?);
            } else if self.check(Tt::Sub) {
                methods.push(self.sub_decl()?);
            } else if self.check(Tt::Function) {
                methods.push(self.function_decl()?);
            } else if self.check(Tt::Operator) {
                methods.push(self.operator_decl()?);
            } else {
                let w = sval(self.peek(0));
                if self.check(Tt::Ident) && matches!(w.as_str(), "public" | "protected" | "friend") {
                    return self.err(&format!("{} gibt es nicht -- alle Felder und Methoden einer Klasse sind von aussen erreichbar; das Wort einfach weglassen",
                                             w.to_uppercase()));
                }
                if self.check(Tt::Private) {
                    return self.err("PRIVATE gibt es in einer Klasse nicht -- nur vor SUB/FUNCTION/DIM/CONST auf oberster Ebene einer Datei");
                }
                if self.check(Tt::Ident) && self.tt(1) == Tt::As {
                    return self.err(&format!("Felder werden mit DIM angelegt: DIM {} AS ...", w));
                }
                return self.err("Unerwartet im CLASS-Body (erlaubt: DIM, SUB, FUNCTION, OPERATOR, STATIC CONST, PROPERTY)");
            }
            // Eine Methode zweimal: hier, wo die Zeile der zweiten bekannt
            // ist. `register_class` prueft es auch, kennt aber nur die Zeile
            // des Klassenkopfs (Methoden tragen keine).
            if methods.len() > vorher {
                if let Some(m) = methoden_doppelt(&methods) {
                    return Err(ParseError { line: kopf, col: spalte, msg: format!(
                        "Klasse '{}': Methode/Property '{}' ist mehrfach deklariert", name, m) });
                }
            }
        }
        self.expect(Tt::End, "")?;
        self.end_wort(Tt::Class, "CLASS")?;
        self.consume_terminator()?;
        Ok(Node::ClassDecl { name, parent, fields, methods, is_struct: false, statics,
                             properties, abstracts, interfaces, is_interface: false })
    }

    /// `Name, Name, alias.Name` hinter IMPLEMENTS bzw. EXTENDS einer
    /// Schnittstelle. Ein Punkt-Name geht unveraendert weiter, wie bei
    /// `parse_type` -- `namensraum.rs` bildet ihn ab.
    fn namensliste(&mut self, nach: &str) -> R<Vec<String>> {
        let mut namen = Vec::new();
        loop {
            let tok = self.expect(Tt::Ident, &format!("Erwartet den Namen einer Schnittstelle nach {}", nach))?;
            let mut n = sval(&tok);
            if self.tt(0) == Tt::Dot && self.tt(1) == Tt::Ident {
                n = format!("{}.{}", n, sval(self.peek(1)));
                self.pos += 2;
            }
            namen.push(n);
            if !self.matches(Tt::Comma) { return Ok(namen); }
        }
    }

    /// Steht hier `INTERFACE Name` (am Anfang einer Anweisung)? INTERFACE ist
    /// kein Schluesselwort -- `DIM interface AS INTEGER` und
    /// `interface = 3` bleiben erlaubt.
    fn ist_interface_kopf(&self) -> bool {
        self.check(Tt::Ident) && sval(self.peek(0)) == "interface" && self.tt(1) == Tt::Ident
            && (matches!(self.tt(2), Tt::Newline | Tt::Colon | Tt::Eof | Tt::Extends)
                // `INTERFACE I IMPLEMENTS J` -- erkannt, damit die Meldung
                // auf EXTENDS zeigt statt auf fehlende Klammern.
                || self.tt(2) == Tt::Ident && sval(self.peek(2)) == "implements")
    }

    /// `INTERFACE Name [EXTENDS A, B]` ... `END INTERFACE`: ein Vertrag aus
    /// Koepfen (SUB, FUNCTION, PROPERTY GET/SET), ohne Rumpf und ohne END
    /// der einzelnen Koepfe.
    fn interface_decl(&mut self) -> R<Node> {
        self.pos += 1;
        let name = sval(&self.expect(Tt::Ident, "Erwartet den Namen der Schnittstelle nach INTERFACE")?);
        let interfaces = if self.matches(Tt::Extends) { self.namensliste("EXTENDS")? } else { Vec::new() };
        if self.check(Tt::Ident) && sval(self.peek(0)) == "implements" {
            return self.err("Eine Schnittstelle erbt mit EXTENDS: INTERFACE Element EXTENDS Zeichenbar, Speicherbar");
        }
        self.consume_terminator()?;
        let mut methods = Vec::new();
        let mut properties = Vec::new();
        let mut abstracts = Vec::new();
        let ohne_end = |wort: &str| format!(
            "In einer Schnittstelle steht nur der Kopf -- END {} entfaellt (der Rumpf kommt in die Klasse, die sie zusagt)", wort);
        loop {
            if self.at_end() { return self.err("END INTERFACE erwartet, Programmende erreicht"); }
            if self.check(Tt::Newline) || self.check(Tt::Colon) { self.pos += 1; continue; }
            if self.check(Tt::End) {
                match self.tt(1) {
                    Tt::Sub => return self.err(&ohne_end("SUB")),
                    Tt::Function => return self.err(&ohne_end("FUNCTION")),
                    Tt::Property => return self.err(&ohne_end("PROPERTY")),
                    _ => {}
                }
                if self.tt(1) == Tt::Ident && sval(self.peek(1)) == "interface" {
                    self.pos += 2;
                    break;
                }
                let a = self.peek(1);
                let anders = a.tt.name();
                return Err(ParseError {
                    // Derselbe Wortlaut wie `end_wort` -- eine Vorlage im Englischen.
                    msg: if anders.chars().all(|c| c.is_ascii_uppercase()) && !matches!(a.tt, Tt::Newline | Tt::Eof) {
                        format!("END {} fehlt -- hier steht END {}, aber das {} davor ist noch offen", "INTERFACE", anders, "INTERFACE")
                    } else { format!("Erwartet END {}", "INTERFACE") },
                    line: a.line, col: a.col });
            }
            if self.check(Tt::Sub) || self.check(Tt::Function) {
                let (z, sp) = (self.peek(0).line, self.peek(0).col);
                let (decl, mname) = self.abstract_decl()?;
                if mname == "init" {
                    return Err(ParseError { msg: "Init gehoert nicht in eine Schnittstelle -- wie ein Objekt entsteht, bestimmt die Klasse".into(),
                                            line: z, col: sp });
                }
                abstracts.push(mname);
                methods.push(decl);
            } else if self.check(Tt::Property) {
                self.pos += 1;
                let kind_tok = self.peek(0).clone();
                let kind = sval(&kind_tok);
                if kind_tok.tt != Tt::Ident || (kind != "get" && kind != "set") {
                    return self.err("Erwartet GET oder SET nach PROPERTY");
                }
                self.pos += 1;
                let prop_name = sval(&self.expect(Tt::Ident, "Erwartet Property-Name")?);
                let internal = format!("__{}_{}", kind, prop_name.to_lowercase());
                let params = self.params()?;
                let func = if kind == "get" {
                    if !params.is_empty() { return self.err("PROPERTY GET nimmt keine Parameter"); }
                    self.expect(Tt::As, "Erwartet AS <Rueckgabetyp> nach PROPERTY GET-Parametern")?;
                    let return_type = self.parse_type()?;
                    Node::FunctionDecl { name: internal.clone(), params, return_type, body: vec![] }
                } else {
                    if params.len() != 1 {
                        return self.err("PROPERTY SET muss genau einen Parameter haben (den neuen Wert)");
                    }
                    Node::SubDecl { name: internal.clone(), params, body: vec![] }
                };
                self.consume_terminator()?;
                properties.push(Node::PropertyDecl { name: prop_name, kind, func: Box::new(func.clone()) });
                abstracts.push(internal);
                methods.push(func);
            } else {
                match self.tt(0) {
                    Tt::Dim => return self.err(
                        "Felder (DIM) gibt es in einer Schnittstelle nicht -- dort stehen nur Koepfe von SUB, FUNCTION und PROPERTY"),
                    Tt::Const | Tt::Static => return self.err(
                        "Konstanten gibt es in einer Schnittstelle nicht -- dort stehen nur Koepfe von SUB, FUNCTION und PROPERTY"),
                    Tt::Operator => return self.err(
                        "Operatoren gibt es in einer Schnittstelle nicht -- dort stehen nur Koepfe von SUB, FUNCTION und PROPERTY"),
                    _ => {}
                }
                if self.check(Tt::Ident) && sval(self.peek(0)) == "abstract" {
                    return self.err("ABSTRACT entfaellt in einer Schnittstelle -- jeder Kopf dort ist schon nur angekuendigt");
                }
                return self.err("Unerwartet in INTERFACE (erlaubt: Koepfe von SUB, FUNCTION, PROPERTY GET/SET, ohne Rumpf)");
            }
        }
        self.consume_terminator()?;
        Ok(Node::ClassDecl { name, parent: None, fields: vec![], methods, is_struct: false, statics: vec![],
                             properties, abstracts, interfaces, is_interface: true })
    }

    /// `ABSTRACT SUB Name(...)` / `ABSTRACT FUNCTION Name(...) AS Typ` --
    /// nur der Kopf, kein Rumpf und kein END.
    ///
    /// Erzeugt trotzdem eine (leere) Methode: so loest ein Aufruf auf und die
    /// Signatur steht fuer Named-Args bereit. Dass die Klasse so nicht
    /// benutzbar ist, faengt der Compiler bei NEW ab -- schon beim Uebersetzen,
    /// nicht erst zur Laufzeit.
    fn abstract_decl(&mut self) -> R<(Node, String)> {
        if self.matches(Tt::Sub) {
            let name = sval(&self.expect(Tt::Ident, "Erwartet SUB-Name nach ABSTRACT")?);
            let params = self.params()?;
            self.consume_terminator()?;
            return Ok((Node::SubDecl { name: name.clone(), params, body: vec![] }, name));
        }
        self.expect(Tt::Function, "")?;
        let name = sval(&self.expect(Tt::Ident, "Erwartet FUNCTION-Name nach ABSTRACT")?);
        let params = self.params()?;
        self.expect(Tt::As, "Erwartet AS <Rueckgabetyp> nach Parameterliste")?;
        let return_type = self.parse_type()?;
        self.consume_terminator()?;
        Ok((Node::FunctionDecl { name: name.clone(), params, return_type, body: vec![] }, name))
    }

    fn struct_decl(&mut self) -> R<Node> {
        self.expect(Tt::Struct, "")?;
        let tok = self.expect(Tt::Ident, "Erwartet Name nach STRUCT")?;
        let name = sval(&tok);
        if self.check(Tt::Ident) && sval(self.peek(0)) == "layout" {
            // Fuer Meldungen die Schreibweise des Quelltexts (`SYSTEMTIME`).
            return self.struct_layout(tok.orig.as_deref().map(str::to_string).unwrap_or(name));
        }
        self.consume_terminator()?;
        let mut fields = Vec::new();
        while !self.check(Tt::End) {
            if self.at_end() { return self.err("END STRUCT erwartet, Programmende erreicht"); }
            if self.check(Tt::Newline) { self.pos += 1; continue; }
            if self.check(Tt::Dim) { fields.extend(self.feld_dim()?); }
            else { return self.err("Im STRUCT-Body sind nur DIM-Felder erlaubt"); }
        }
        self.expect(Tt::End, "")?;
        self.end_wort(Tt::Struct, "STRUCT")?;
        self.consume_terminator()?;
        Ok(Node::ClassDecl { name, parent: None, fields, methods: vec![],
                             is_struct: true, statics: vec![], properties: vec![],
                             abstracts: vec![], interfaces: vec![], is_interface: false })
    }

    /// `STRUCT name LAYOUT C [PACK n]`: Felder `name[ [n] ] AS typ`, mit oder
    /// ohne DIM davor. Typen sind die der DECLARE-Zeile (ohne BUFFER), dazu
    /// `TEXT * n`/`WTEXT * n` und ein anderer solcher Struct.
    fn struct_layout(&mut self, name: String) -> R<Node> {
        self.pos += 1;                                  // LAYOUT
        if !(self.check(Tt::Ident) && sval(self.peek(0)) == "c") {
            return self.err("Erwartet C nach LAYOUT -- STRUCT name LAYOUT C legt die Felder wie ein C-Compiler");
        }
        self.pos += 1;
        let mut pack = None;
        if self.check(Tt::Ident) && sval(self.peek(0)) == "pack" {
            self.pos += 1;
            let n = match &self.peek(0).val { Val::Int(n) if self.check(Tt::Number) => *n, _ => 0 };
            if !matches!(n, 1 | 2 | 4 | 8 | 16) {
                return self.err("Erwartet 1, 2, 4, 8 oder 16 nach PACK");
            }
            self.pos += 1;
            pack = Some(n as u32);
        }
        self.consume_terminator()?;
        let mut felder = Vec::new();
        while !self.check(Tt::End) {
            if self.at_end() { return self.err("END STRUCT erwartet, Programmende erreicht"); }
            if self.check(Tt::Newline) { self.pos += 1; continue; }
            self.matches(Tt::Dim);
            // Ohne Namen (`AS LONG : 3`, `AS LONG : 0`) wie in C: Fuellbits
            // oder das Ende einer Einheit.
            let ohne_namen = self.check(Tt::As);
            let fname = if ohne_namen { String::new() } else {
                let ftok = self.expect(Tt::Ident, "Erwartet ein Feld: name AS typ")?;
                ftok.orig.as_deref().map(str::to_string).unwrap_or_else(|| sval(&ftok))
            };
            let mut anzahl = 0u32;
            if !ohne_namen && self.matches(Tt::Lbracket) {
                let n = match &self.peek(0).val { Val::Int(n) if self.check(Tt::Number) => *n, _ => 0 };
                if n < 1 { return self.err("Erwartet die Zahl der Elemente als feste Zahl ab 1, etwa werte[4] AS LONG"); }
                self.pos += 1;
                self.expect(Tt::Rbracket, "Erwartet ']'")?;
                anzahl = n as u32;
            }
            // Ein Bitfeld: `a AS LONG : 3` oder wie in FreeBASIC `a : 3 AS LONG`.
            let mut bits = self.bitbreite()?;
            self.expect(Tt::As, "Erwartet AS nach dem Feldnamen")?;
            let w = sval(self.peek(0)).to_lowercase();
            if w.is_empty() {
                return self.err("Erwartet einen Typ (LONG, ZEIGER, TEXT * 32, ein anderer STRUCT ... LAYOUT C)");
            }
            self.pos += 1;
            let typ = if matches!(w.as_str(), "text" | "cstr" | "wtext" | "wstr") {
                if !self.matches(Tt::StarT) {
                    self.pos -= 1;
                    return self.err("Ein Text im Struct hat eine feste Laenge: TEXT * 32 (Zeichen) -- ein Zeiger auf Text ist ZEIGER");
                }
                let n = match &self.peek(0).val { Val::Int(n) if self.check(Tt::Number) => *n, _ => 0 };
                if n < 1 { return self.err("Erwartet die Zahl der Zeichen nach TEXT *"); }
                self.pos += 1;
                format!("{}*{}", if w.starts_with('w') { "wtext" } else { "text" }, n)
            } else if w == "buffer" {
                self.pos -= 1;
                return self.err("Ein BUFFER kann kein Feld sein -- ein Zeiger darauf ist ZEIGER (BUFFER_ZEIGER), ein Struct darin ist ein anderer STRUCT ... LAYOUT C");
            } else if crate::ffi::typ_zeichen(&w).is_some() {
                if bits.is_none() { bits = self.bitbreite()?; }
                match bits { Some(b) => format!("{}:{}", w, b), None => w }
            } else if crate::ffi::typ_vorschlag(&w).is_some() {
                self.pos -= 1;
                return self.err(&crate::ffi::typ_hinweis(&w));
            } else {
                format!("#{}", w)
            };
            if bits.is_some() && !typ.contains(':') {
                return self.err("Ein Bitfeld braucht eine ganze Zahl als Typ (LONG, ULONG, BYTE ...) -- etwa flags AS ULONG : 3");
            }
            if ohne_namen && bits.is_none() {
                return self.err("Ein Feld ohne Namen gibt es nur als Bitfeld -- AS LONG : 3 (Fuellbits) oder AS LONG : 0 (beendet die Einheit)");
            }
            if bits == Some(0) && !ohne_namen {
                return self.err("Ein Bitfeld mit 0 Bits hat keinen Namen -- wie in C: AS LONG : 0 (es beendet die Einheit, Werte hat es keine)");
            }
            felder.push((fname, typ, anzahl));
            self.consume_terminator()?;
        }
        self.expect(Tt::End, "")?;
        self.end_wort(Tt::Struct, "STRUCT")?;
        self.consume_terminator()?;
        if felder.is_empty() { return self.err("Ein STRUCT ... LAYOUT C braucht mindestens ein Feld"); }
        Ok(Node::StructLayout { name, pack, felder })
    }

    /// `: n` hinter einem Feld eines STRUCT ... LAYOUT C: die Breite eines
    /// Bitfelds (`None` = keins, `Some(0)` = eines mit 0 Bits). Ein
    /// Doppelpunkt ohne Zahl dahinter trennt Anweisungen wie ueberall.
    fn bitbreite(&mut self) -> R<Option<u32>> {
        if !(self.check(Tt::Colon) && self.tt(1) == Tt::Number) { return Ok(None); }
        self.pos += 1;
        let n = match &self.peek(0).val { Val::Int(n) => *n, _ => -1 };
        if !(0..=64).contains(&n) {
            return self.err("Ein Bitfeld hat 0 bis 64 Bits -- etwa flags AS ULONG : 3 (0 Bits nur ohne Namen: AS ULONG : 0)");
        }
        self.pos += 1;
        Ok(Some(n as u32))
    }

    fn new_expr(&mut self) -> R<Node> {
        self.expect(Tt::New, "")?;
        let mut name = sval(&self.expect(Tt::Ident, "Erwartet Klassenname nach NEW")?);
        // WP I.2: `NEW mathe.Punkt()` -- wie bei `parse_type` bleibt der
        // Punkt-Name stehen, `namensraum.rs` bildet ihn ab.
        if self.tt(0) == Tt::Dot && self.tt(1) == Tt::Ident {
            self.pos += 1;
            name = format!("{}.{}", name, sval(self.peek(0)));
            self.pos += 1;
        }
        let mut args = None;
        if self.matches(Tt::Lparen) {
            args = Some(self.call_args()?);
            self.expect(Tt::Rparen, "")?;
        }
        Ok(Node::New { class_name: name, args })
    }

    // ------------------------------------------------------ Ausdruecke
    fn expression(&mut self) -> R<Node> {
        if self.check(Tt::Yield) { return self.yield_expr(); }
        self.tiefer(Self::or_expr)
    }

    /// Eine Ebene tiefer lesen. Jede Ebene ist ein Aufruf mehr, hier wie im
    /// Compiler: ohne Grenze sprengt ein (erzeugter) Quelltext mit
    /// zigtausend Klammern oder Minuszeichen den Stapel.
    fn tiefer(&mut self, lesen: fn(&mut Self) -> R<Node>) -> R<Node> {
        if self.ausdruck_tiefe >= AUSDRUCK_TIEFE_MAX {
            return self.err(&format!("Ausdruck zu tief verschachtelt (mehr als {} Ebenen)", AUSDRUCK_TIEFE_MAX));
        }
        self.ausdruck_tiefe += 1;
        let r = lesen(self);
        self.ausdruck_tiefe -= 1;
        r
    }

    fn yield_expr(&mut self) -> R<Node> {
        self.expect(Tt::Yield, "")?;
        if self.at_end() || self.checks(&[Tt::Newline, Tt::Eof, Tt::Colon, Tt::Rparen,
                                          Tt::Rbracket, Tt::Rbrace, Tt::Comma, Tt::Else]) {
            return Ok(Node::Yield(None));
        }
        Ok(Node::Yield(Some(Box::new(self.expression()?))))
    }

    fn or_expr(&mut self) -> R<Node> {
        let mut left = self.and_expr()?;
        while self.matches(Tt::Or) {
            let right = self.and_expr()?;
            left = Node::BinaryOp { op: "or".into(), left: Box::new(left), right: Box::new(right) };
        }
        Ok(left)
    }

    fn and_expr(&mut self) -> R<Node> {
        let mut left = self.not_expr()?;
        while self.matches(Tt::And) {
            let right = self.not_expr()?;
            left = Node::BinaryOp { op: "and".into(), left: Box::new(left), right: Box::new(right) };
        }
        Ok(left)
    }

    fn not_expr(&mut self) -> R<Node> {
        if self.matches(Tt::Not) {
            return Ok(Node::UnaryOp { op: "not".into(), operand: Box::new(self.tiefer(Self::not_expr)?) });
        }
        self.comparison()
    }

    /// Rechte Seite eines `IS`: ein TYPNAME, kein Ausdruck.
    ///
    /// Bewusst nicht `parse_type()` -- das wuerde `x IS ARRAY OF INTEGER`
    /// zulassen, und ein Elementtyp laesst sich zur Laufzeit nicht sinnvoll
    /// pruefen (ein leeres Array passt zu jedem). `ARRAY`/`MAP` ohne `OF`
    /// sind erlaubt und fragen nur die Art.
    fn is_typname(&mut self) -> R<String> {
        let t = self.tt(0);
        if let Some(name) = type_token(t) { self.pos += 1; return Ok(name.to_string()); }
        match t {
            Tt::Nil => { self.pos += 1; Ok("nil".into()) }
            Tt::Array => { self.pos += 1; Ok("array".into()) }
            Tt::Map => { self.pos += 1; Ok("map".into()) }
            Tt::Ident => {
                let v = sval(self.peek(0));
                self.pos += 1;
                // Qualifiziert wie bei DIM (`x IS mathe.Punkt`).
                if self.tt(0) == Tt::Dot && self.tt(1) == Tt::Ident {
                    self.pos += 1;
                    let teil = sval(self.peek(0));
                    self.pos += 1;
                    return Ok(format!("{}.{}", v, teil));
                }
                Ok(v)
            }
            _ => self.err("IS: Erwartet einen Typnamen, z.B. `x IS Gegner` oder `x IS NIL`"),
        }
    }

    fn comparison(&mut self) -> R<Node> {
        let mut left = self.bitwise()?;
        // `IS` steht auf der Vergleichsebene. Im SELECT verschluckt
        // `case_match` sein eigenes fuehrendes IS vorher, `CASE IS > 5`
        // bleibt also unberuehrt.
        while self.checks(&[Tt::Eq, Tt::Neq, Tt::Lt, Tt::Gt, Tt::Leq, Tt::Geq, Tt::In, Tt::Is]) {
            if self.tt(0) == Tt::Is {
                self.pos += 1;
                // `x IS NOT Gegner` -- die gelaeufige BASIC-Schreibweise;
                // gleichwertig zu `NOT (x IS Gegner)`.
                let verneint = self.matches(Tt::Not);
                let typ = self.is_typname()?;
                left = Node::IsTyp { wert: Box::new(left), typ };
                if verneint {
                    left = Node::UnaryOp { op: "not".into(), operand: Box::new(left) };
                }
                continue;
            }
            let op = match self.tt(0) {
                Tt::Eq => "=", Tt::Neq => "<>", Tt::Lt => "<", Tt::Gt => ">",
                Tt::Leq => "<=", Tt::Geq => ">=", Tt::In => "in", _ => unreachable!(),
            };
            self.pos += 1;
            let right = self.bitwise()?;
            left = Node::BinaryOp { op: op.into(), left: Box::new(left), right: Box::new(right) };
        }
        Ok(left)
    }

    fn bitwise(&mut self) -> R<Node> {
        let start = self.pos;
        let mut left = self.addition()?;
        let mut links = Some((start, self.pos));
        while self.checks(&[Tt::Band, Tt::Bor, Tt::Bxor, Tt::Shl, Tt::Shr]) {
            let op = match self.tt(0) {
                Tt::Band => "band", Tt::Bor => "bor", Tt::Bxor => "bxor",
                Tt::Shl => "shl", Tt::Shr => "shr", _ => unreachable!(),
            };
            let zeile = self.peek(0).line as u32;
            self.pos += 1;
            let r_start = self.pos;
            let right = self.addition()?;
            if let Some((a, b)) = links.take() { self.vorrang_pruefen(op, a, b, true, zeile); }
            self.vorrang_pruefen(op, r_start, self.pos, false, zeile);
            left = Node::BinaryOp { op: op.into(), left: Box::new(left), right: Box::new(right) };
        }
        Ok(left)
    }

    /// `a BAND b + c` rechnet `a BAND (b + c)` -- BAND, BOR, BXOR, SHL und
    /// SHR binden schwaecher als + und - (wie in C). Wer `(a BAND b) + c`
    /// meint, bekommt still eine andere Zahl; im Buch "Kleine Wunder" lieferte
    /// `farbe BAND 255 + 20` so 0 statt des Blauanteils plus 20. Steht in
    /// einem Operanden (Tokens `von..bis`) ein + oder - ohne eigene Klammern,
    /// gibt es eine Warnung (wie GCCs "suggest parentheses"). Der Baum kennt
    /// keine Klammern mehr, darum sieht nur der Parser das.
    fn vorrang_pruefen(&mut self, op: &str, von: usize, bis: usize, links: bool, zeile: u32) {
        let mut tiefe = 0i32;
        let mut zeichen = None;
        for i in von..bis.min(self.toks.len()) {
            match self.toks[i].tt {
                Tt::Lparen | Tt::Lbracket | Tt::Lbrace => tiefe += 1,
                Tt::Rparen | Tt::Rbracket | Tt::Rbrace => tiefe -= 1,
                Tt::Plus | Tt::Minus if tiefe == 0 && i > von => {
                    // Nur das zweistellige: davor steht das Ende eines Werts
                    // (sonst ist es ein Vorzeichen wie in `a * -b`).
                    let davor = self.toks[i - 1].tt;
                    if matches!(davor, Tt::Number | Tt::Str | Tt::Ident | Tt::Rparen
                                     | Tt::Rbracket | Tt::Rbrace | Tt::True | Tt::False | Tt::Nil) {
                        zeichen = Some(if self.toks[i].tt == Tt::Plus { "+" } else { "-" });
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(z) = zeichen else { return };
        let o = op.to_uppercase();
        let (gerechnet, sonst) = if links {
            (format!("(a {} b) {} c", z, o), format!("a {} (b {} c)", z, o))
        } else {
            (format!("a {} (b {} c)", o, z), format!("(a {} b) {} c", o, z))
        };
        self.warnungen.push((zeile, format!(
            "{} bindet schwaecher als {}: gerechnet wird {}. Ist das gemeint, die Klammern hinschreiben; sonst {}",
            o, z, gerechnet, sonst)));
    }

    fn addition(&mut self) -> R<Node> {
        let mut left = self.multiplication()?;
        while self.checks(&[Tt::Plus, Tt::Minus]) {
            let op = if self.tt(0) == Tt::Plus { "+" } else { "-" };
            self.pos += 1;
            let right = self.multiplication()?;
            left = Node::BinaryOp { op: op.into(), left: Box::new(left), right: Box::new(right) };
        }
        Ok(left)
    }

    fn multiplication(&mut self) -> R<Node> {
        let mut left = self.unary()?;
        while self.checks(&[Tt::StarT, Tt::Slash, Tt::Mod, Tt::Intdiv]) {
            let op = match self.tt(0) {
                Tt::StarT => "*", Tt::Slash => "/", Tt::Mod => "mod", Tt::Intdiv => "\\",
                _ => unreachable!(),
            };
            self.pos += 1;
            let right = self.unary()?;
            left = Node::BinaryOp { op: op.into(), left: Box::new(left), right: Box::new(right) };
        }
        Ok(left)
    }

    fn unary(&mut self) -> R<Node> {
        if self.matches(Tt::Minus) {
            return Ok(Node::UnaryOp { op: "-".into(), operand: Box::new(self.tiefer(Self::unary)?) });
        }
        if self.matches(Tt::Plus) { return self.tiefer(Self::unary); }
        if self.matches(Tt::Bnot) {
            return Ok(Node::UnaryOp { op: "bnot".into(), operand: Box::new(self.tiefer(Self::unary)?) });
        }
        self.power()
    }

    fn power(&mut self) -> R<Node> {
        let left = self.postfix()?;
        if self.matches(Tt::Caret) {
            let right = self.unary()?;
            return Ok(Node::BinaryOp { op: "^".into(), left: Box::new(left), right: Box::new(right) });
        }
        Ok(left)
    }

    fn postfix(&mut self) -> R<Node> {
        let mut expr = self.primary()?;
        loop {
            if self.matches(Tt::Lparen) {
                let args = self.call_args()?;
                self.expect(Tt::Rparen, "")?;
                expr = Node::Call { callee: Box::new(expr), args };
            } else if self.matches(Tt::Dot) {
                let m = self.peek(0).clone();
                if let Val::Str(s) = &m.val {
                    if !s.is_empty() {
                        self.pos += 1;
                        expr = Node::MemberAccess { target: Box::new(expr), name: s.clone() };
                        continue;
                    }
                }
                return self.err("Erwartet Membername nach '.'");
            } else if self.matches(Tt::Lbracket) {
                expr = self.index_or_slice(expr)?;
            } else { break; }
        }
        Ok(expr)
    }

    fn index_or_slice(&mut self, target: Node) -> R<Node> {
        if self.check(Tt::Colon) {
            self.pos += 1;
            let hi = if !self.check(Tt::Rbracket) { Some(Box::new(self.expression()?)) } else { None };
            self.expect(Tt::Rbracket, "Erwartet ']'")?;
            return Ok(Node::SliceAccess { target: Box::new(target), lo: None, hi });
        }
        let first = self.expression()?;
        if self.matches(Tt::Colon) {
            let hi = if !self.check(Tt::Rbracket) { Some(Box::new(self.expression()?)) } else { None };
            self.expect(Tt::Rbracket, "Erwartet ']'")?;
            return Ok(Node::SliceAccess { target: Box::new(target),
                                          lo: Some(Box::new(first)), hi });
        }
        let mut indices = vec![first];
        while self.matches(Tt::Comma) { indices.push(self.expression()?); }
        self.expect(Tt::Rbracket, "Erwartet ']'")?;
        Ok(Node::IndexAccess { target: Box::new(target), indices })
    }

    fn primary(&mut self) -> R<Node> {
        let tok = self.peek(0).clone();
        let t = tok.tt;
        if t == Tt::Dot && !self.with_stack.is_empty() {
            self.pos += 1;
            let m = self.peek(0).clone();
            match &m.val {
                Val::Str(s) if !s.is_empty() => {
                    self.pos += 1;
                    return Ok(Node::MemberAccess {
                        target: Box::new(Node::Identifier(self.with_stack.last().unwrap().clone())),
                        name: s.clone() });
                }
                _ => return self.err("Erwartet Membername nach '.' im WITH-Block"),
            }
        }
        // SIZEOF(INTEGER) / SIZEOF(FLOAT) / SIZEOF(BOOLEAN): das Typwort ist
        // hier ein Schluesselwort und kein Ausdruck -- als Name weitergeben.
        if t == Tt::Ident && sval(&tok) == "sizeof" && self.tt(1) == Tt::Lparen
            && matches!(self.tt(2), Tt::Integer | Tt::Float | Tt::Boolean) && self.tt(3) == Tt::Rparen {
            let wort = sval(self.peek(2)).to_lowercase();
            self.pos += 4;
            return Ok(Node::Call { callee: Box::new(Node::Identifier("sizeof".into())),
                                   args: vec![Node::Identifier(wort)] });
        }
        match t {
            Tt::Number => { self.pos += 1; Ok(Node::NumberLit(num_of(&tok))) }
            Tt::Str => { self.pos += 1; Ok(Node::StringLit(sval(&tok))) }
            Tt::True => { self.pos += 1; Ok(Node::BoolLit(true)) }
            Tt::False => { self.pos += 1; Ok(Node::BoolLit(false)) }
            Tt::Nil => { self.pos += 1; Ok(Node::NilLit) }
            Tt::Ident => {
                if sval(&tok) == "iif" && self.tt(1) == Tt::Lparen {
                    self.pos += 2;
                    let cond = self.expression()?;
                    self.expect(Tt::Comma, "Erwartet ',' nach IIF-Bedingung")?;
                    let then_e = self.expression()?;
                    self.expect(Tt::Comma, "Erwartet ',' nach IIF-Then-Wert")?;
                    let else_e = self.expression()?;
                    self.expect(Tt::Rparen, "Erwartet ')' am Ende von IIF")?;
                    return Ok(Node::TernaryExpr { cond: Box::new(cond),
                        then_expr: Box::new(then_e), else_expr: Box::new(else_e) });
                }
                // `ARRAY_OF_TYPE(feld, Typ)`: das zweite Argument ist ein
                // TYPNAME wie rechts von IS, kein Ausdruck. Es reist als
                // `IsTyp` mit -- so schreibt namensraum.rs einen qualifizierten
                // Namen (`kern.Bauteil`) um wie bei jedem IS.
                if sval(&tok) == "array_of_type" && self.tt(1) == Tt::Lparen {
                    self.pos += 2;
                    let feld = self.expression()?;
                    self.expect(Tt::Comma, "ARRAY_OF_TYPE: Erwartet ',' -- Aufruf: ARRAY_OF_TYPE(feld, Typ)")?;
                    let typ = self.is_typname()?;
                    self.expect(Tt::Rparen, "ARRAY_OF_TYPE: Erwartet ')' -- Aufruf: ARRAY_OF_TYPE(feld, Typ)")?;
                    return Ok(Node::Call { callee: Box::new(Node::Identifier("array_of_type".into())),
                        args: vec![feld, Node::IsTyp { wert: Box::new(Node::NilLit), typ }] });
                }
                self.pos += 1;
                Ok(Node::Identifier(sval(&tok)))
            }
            Tt::New => self.new_expr(),
            // Lambda wie in VB.NET: `FUNCTION(x) x * 2`, `SUB() zaehler += 1`.
            Tt::Function | Tt::Sub if self.tt(1) == Tt::Lparen => self.lambda(),
            Tt::Lbracket => {
                self.pos += 1;
                // Leeres Array-Literal `[]`: erlaubt. Den Elementtyp gibt der
                // Ort vor, an dem es landet -- eine typisierte Variable, ein
                // Parameter, ein Rueckgabewert. Ohne solchen Ort bleibt es
                // ARRAY OF ANY und nimmt beim ersten ARRAY_PUSH Gestalt an.
                if self.tt(0) == Tt::Rbracket {
                    self.pos += 1;
                    return Ok(Node::ArrayLit(Vec::new()));
                }
                let first = self.expression()?;
                // Disambiguierung: `[expr FOR ...]` = List-Comprehension,
                // sonst `[a, b, c]` = Array-Literal.
                if self.matches(Tt::For) {
                    let var = sval(&self.expect(Tt::Ident, "Erwartet Iter-Variablenname nach FOR")?);
                    self.expect(Tt::In, "Erwartet IN nach Iter-Variable")?;
                    let iterable = self.expression()?;
                    let filter = if self.matches(Tt::Where) { Some(Box::new(self.expression()?)) } else { None };
                    self.expect(Tt::Rbracket, "Erwartet ']' am Ende der Comprehension")?;
                    return Ok(Node::ListComp { var, iterable: Box::new(iterable), filter,
                                               transform: Box::new(first) });
                }
                let mut elements = vec![first];
                while self.matches(Tt::Comma) {
                    if self.tt(0) == Tt::Rbracket { break; }   // optionales Trailing-Komma
                    elements.push(self.expression()?);
                }
                self.expect(Tt::Rbracket, "Erwartet ']' am Ende des Array-Literals")?;
                Ok(Node::ArrayLit(elements))
            }
            Tt::Lbrace => {
                self.pos += 1;
                // `{}` ist die leere MAP -- ohne diesen Fall liefe die
                // Ausdrucks-Zerlegung unten gegen die schliessende Klammer.
                if self.matches(Tt::Rbrace) {
                    return Ok(Node::MapLit { paare: Vec::new() });
                }
                let first = self.expression()?;
                if self.matches(Tt::Colon) {
                    let value = self.expression()?;
                    // Hier trennen sich MAP-Literal und Dict-Comprehension:
                    // `{k: v FOR ...}` ist die Comprehension, alles andere
                    // (Komma oder schliessende Klammer) das Literal.
                    if !self.check(Tt::For) {
                        let mut paare = vec![(first, value)];
                        while self.matches(Tt::Comma) {
                            // Nachgestelltes Komma vor `}` erlauben.
                            if self.check(Tt::Rbrace) { break; }
                            let k = self.expression()?;
                            self.expect(Tt::Colon, "Erwartet ':' zwischen Schluessel und Wert")?;
                            let v = self.expression()?;
                            paare.push((k, v));
                        }
                        self.expect(Tt::Rbrace, "Erwartet '}' am Ende des MAP-Literals")?;
                        return Ok(Node::MapLit { paare });
                    }
                    self.pos += 1;   // FOR
                    let var = sval(&self.expect(Tt::Ident, "Erwartet Iter-Variablenname nach FOR")?);
                    self.expect(Tt::In, "Erwartet IN nach Iter-Variable")?;
                    let iterable = self.expression()?;
                    let filter = if self.matches(Tt::Where) { Some(Box::new(self.expression()?)) } else { None };
                    self.expect(Tt::Rbrace, "Erwartet '}' am Ende der Dict-Comprehension")?;
                    return Ok(Node::DictComp { var, iterable: Box::new(iterable), filter,
                        key: Box::new(first), value: Box::new(value) });
                }
                if !self.matches(Tt::For) {
                    return self.err("Erwartet ':' (Dict-Comp) oder FOR (Set-Comp) im `{...}`-Block");
                }
                let var = sval(&self.expect(Tt::Ident, "Erwartet Iter-Variablenname nach FOR")?);
                self.expect(Tt::In, "Erwartet IN nach Iter-Variable")?;
                let iterable = self.expression()?;
                let filter = if self.matches(Tt::Where) { Some(Box::new(self.expression()?)) } else { None };
                self.expect(Tt::Rbrace, "Erwartet '}' am Ende der Set-Comprehension")?;
                Ok(Node::SetComp { var, iterable: Box::new(iterable), filter,
                                   transform: Box::new(first) })
            }
            Tt::Lparen => {
                self.pos += 1;
                let e = self.expression()?;
                if self.check(Tt::Comma) {
                    let mut elements = vec![e];
                    while self.matches(Tt::Comma) { elements.push(self.expression()?); }
                    self.expect(Tt::Rparen, "")?;
                    return Ok(Node::TupleLit { elements });
                }
                self.expect(Tt::Rparen, "")?;
                Ok(e)
            }
            Tt::Newline => {
                // `j = i++`: `++`/`--` gibt es nur als eigene Anweisung.
                let davor = |k: usize| if self.pos >= k { self.toks[self.pos - k].tt } else { Tt::Eof };
                if (davor(1) == Tt::Plus && davor(2) == Tt::Plus) || (davor(1) == Tt::Minus && davor(2) == Tt::Minus) {
                    return self.err("Unerwartetes Token NEWLINE -- i++ und i-- gehen nur als eigene Anweisung, nicht in einem Ausdruck: erst i++, dann j = i");
                }
                self.err("Der Ausdruck endet mitten drin -- geht er in der naechsten Zeile weiter, die Zeile mit _ beenden")
            }
            _ => self.err(&format!("Unerwartetes Token {}", t.name())),
        }
    }
}

/// NumberLit-Wert aus einem NUMBER-Token.
fn num_of(t: &Token) -> NumV {
    match &t.val {
        Val::Int(i) => NumV::Int(*i),
        Val::Float(f) => NumV::Float(*f),
        _ => NumV::Int(0),
    }
}

/// AST als kanonisches JSON (`dhrt --ast`). Lext + parst die Quelle.
/// Parst einen einzelnen Ausdruck (fuer Debugger-Bedingungen + `eval`, Stufe B).
/// Lext die Quelle und parst genau eine Expression.
pub fn parse_expression(source: &str) -> Result<Node, String> {
    let toks = match crate::lexer::Lexer::new(source).tokenize() {
        Ok(t) => t,
        Err(e) => return Err(format!("Lexer {}:{}: {}", e.line, e.col, e.msg)),
    };
    let mut p = Parser::new(toks);
    p.expression().map_err(|e| format!("{}:{}: {}", e.line, e.col, e.msg))
}

pub fn dump_ast_json(source: &str) -> Result<String, String> {
    let toks = match crate::lexer::Lexer::new(source).tokenize() {
        Ok(t) => t,
        Err(e) => return Err(format!("Lexer {}:{}: {}", e.line, e.col, e.msg)),
    };
    let mut p = Parser::new(toks);
    match p.parse() {
        Ok(ast) => Ok(serde_json::to_string(&ast.to_json()).unwrap()),
        Err(e) => Err(format!("Parse {}:{}: {}", e.line, e.col, e.msg)),
    }
}

/// `f()[0].x`, `teile(s)[2]`: die Kette aus Index und Feld beginnt bei einem
/// Aufruf. Als Ziel einer Zuweisung schriebe sie in eine Kopie.
fn ziel_ist_aufruf(n: &Node) -> bool {
    match n {
        Node::IndexAccess { target, .. } | Node::MemberAccess { target, .. } => {
            matches!(**target, Node::Call { .. }) || ziel_ist_aufruf(target)
        }
        _ => false,
    }
}

/// Der Name der zuletzt angehaengten Methode, wenn er schon vorher in der
/// Klasse steht -- fuer die Meldung so, wie er im Quelltext steht
/// (`PROPERTY GET x` statt des inneren `__get_x`).
fn methoden_doppelt(methods: &[Node]) -> Option<String> {
    fn name(n: &Node) -> Option<&str> {
        match n {
            Node::SubDecl { name, .. } | Node::FunctionDecl { name, .. } => Some(name),
            _ => None,
        }
    }
    let (letzte, davor) = methods.split_last()?;
    let n = name(letzte)?;
    if !davor.iter().any(|m| name(m) == Some(n)) { return None; }
    Some(if let Some(p) = n.strip_prefix("__get_") { format!("PROPERTY GET {}", p) }
         else if let Some(p) = n.strip_prefix("__set_") { format!("PROPERTY SET {}", p) }
         else { n.to_string() })
}
