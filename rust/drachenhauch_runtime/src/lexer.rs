//! Lexer/Tokenizer fuer Drachenhauch -- entstanden als Rust-Port des
//! Python-Lexers (`lexer.py` + `tokens.py`, 2026-09-21 geloescht); der erste
//! Schritt der Front-End-Portierung (Lexer -> Parser -> Compiler).
//!
//! Verifiziert gegen den Python-Lexer ueber `dhrt --tokens` (kanonischer
//! JSON-Dump `[TYP, wert, zeile]` pro Token) vs. Python -- siehe
//! `tests/test_rust_lexer_parity.py`. Case-insensitive (Keywords + Idents
//! lowercase), `'`/`REM` Kommentare, signifikante Newlines, implizite
//! Zeilenfortsetzung in Klammern, f-Strings, `&H`/`&B`-Literale.

use serde_json::Value as J;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tt {
    Number, Str, Ident,
    Dim, As, Integer, Float, StringType, Boolean, Print, Input, If, Then, Else,
    Elseif, End, While, Wend, For, To, Step, Next, Sub, Function, Return, Class,
    New, Extends, True, False, Nil, And, Or, Not, Mod, Const, Break, Continue,
    Array, Of, Struct, Map, Try, Catch, Throw, Import, Select, Case,
    Is, Repeat, Until, Data, Read, Restore, Byref, Private, Enum, Band, Bor, Bxor, Bnot,
    Shl, Shr, Tuple, With, Static, Funcref, In, Ellipsis, Where, Property,
    Operator, Yield, Coroutine, Finally,
    Plus, Minus, StarT, Slash, Intdiv, Caret, Eq, Neq, Lt, Gt, Leq, Geq,
    Lparen, Rparen, Lbracket, Rbracket, Lbrace, Rbrace, Comma, Dot, Semicolon,
    Colon, PlusEq, MinusEq, StarEq, SlashEq, Newline, Eof,
}

impl Tt {
    /// Exakt die Namen aus `tokens.py` (`TokenType.<NAME>.name`).
    pub fn name(&self) -> &'static str {
        use Tt::*;
        match self {
            Number => "NUMBER", Str => "STRING", Ident => "IDENT",
            Dim => "DIM", As => "AS", Integer => "INTEGER", Float => "FLOAT",
            StringType => "STRING_TYPE", Boolean => "BOOLEAN", Print => "PRINT",
            Input => "INPUT", If => "IF", Then => "THEN", Else => "ELSE",
            Elseif => "ELSEIF", End => "END", While => "WHILE", Wend => "WEND",
            For => "FOR", To => "TO", Step => "STEP", Next => "NEXT", Sub => "SUB",
            Function => "FUNCTION", Return => "RETURN", Class => "CLASS",
            New => "NEW", Extends => "EXTENDS", True => "TRUE", False => "FALSE",
            Nil => "NIL",
            And => "AND", Or => "OR", Not => "NOT", Mod => "MOD", Const => "CONST",
            Break => "BREAK", Continue => "CONTINUE",
            Array => "ARRAY", Of => "OF", Struct => "STRUCT",
            Map => "MAP", Try => "TRY", Catch => "CATCH",
            Throw => "THROW", Finally => "FINALLY", Import => "IMPORT", Select => "SELECT",
            Case => "CASE", Is => "IS", Repeat => "REPEAT", Until => "UNTIL",
            Data => "DATA", Read => "READ", Restore => "RESTORE", Byref => "BYREF",
            Private => "PRIVATE",
            Enum => "ENUM", Band => "BAND", Bor => "BOR", Bxor => "BXOR",
            Bnot => "BNOT", Shl => "SHL", Shr => "SHR", Tuple => "TUPLE",
            With => "WITH", Static => "STATIC", Funcref => "FUNCREF", In => "IN",
            Ellipsis => "ELLIPSIS", Where => "WHERE", Property => "PROPERTY",
            Operator => "OPERATOR", Yield => "YIELD", Coroutine => "COROUTINE",
            Plus => "PLUS", Minus => "MINUS", StarT => "STAR", Slash => "SLASH",
            Intdiv => "INTDIV", Caret => "CARET", Eq => "EQ", Neq => "NEQ",
            Lt => "LT", Gt => "GT", Leq => "LEQ", Geq => "GEQ", Lparen => "LPAREN",
            Rparen => "RPAREN", Lbracket => "LBRACKET", Rbracket => "RBRACKET",
            Lbrace => "LBRACE", Rbrace => "RBRACE", Comma => "COMMA", Dot => "DOT",
            Semicolon => "SEMICOLON", Colon => "COLON", PlusEq => "PLUS_EQ",
            MinusEq => "MINUS_EQ", StarEq => "STAR_EQ", SlashEq => "SLASH_EQ",
            Newline => "NEWLINE", Eof => "EOF",
        }
    }
}

/// Alle Schluesselwoerter (klein) -- fuer Vervollstaendigung, Grammatik und
/// Symbolfilter des Sprachservers. Muss zu `keyword()` passen; der Test unten
/// haelt beide zusammen.
pub(crate) const KEYWORDS: &[&str] = &[
    "dim", "as", "integer", "float", "string", "boolean", "print", "input", "if", "then",
    "else", "elseif", "elif", "end", "while", "wend", "for", "to", "step", "next", "sub",
    "function", "return", "class", "new", "extends", "true", "false", "nil", "and", "or",
    "not", "mod", "const", "break", "continue", "array", "of", "struct",
    "map", "try", "catch", "throw", "finally", "import", "select", "case", "is",
    "repeat", "until", "data", "read", "restore", "byref", "enum", "private", "band", "bor",
    "bxor", "bnot", "shl", "shr", "tuple", "with", "static", "funcref", "in", "where",
    "property", "operator", "yield", "coroutine",
];

#[cfg(test)]
mod keyword_tests {
    #[test]
    fn liste_und_lookup_passen_zusammen() {
        for k in super::KEYWORDS { assert!(super::keyword(k).is_some(), "{} fehlt im Lookup", k); }
        // Jedes Wort des Lookups steht in der Liste: alle Buchstabenfolgen bis
        // Laenge 9 durchzuprobieren waere zu viel -- stattdessen die Liste
        // gegen die Anzahl der Zweige halten, die `keyword()` kennt.
        assert_eq!(super::KEYWORDS.len(), 72);
    }
}

/// Das Wort zu einem Schluesselwort-Token (`Tt::Integer` -> "integer"); `None`
/// fuer alles andere. Fuer benannte Argumente, deren Name ein
/// Schluesselwort ist.
pub(crate) fn keyword_text(t: Tt) -> Option<&'static str> {
    KEYWORDS.iter().copied().find(|k| keyword(k) == Some(t))
}

/// Keyword-Lookup (lowercase) -> Tt; muss zu `KEYWORDS` oben passen (Test).
pub(crate) fn keyword(text: &str) -> Option<Tt> {
    use Tt::*;
    Some(match text {
        "dim" => Dim, "as" => As, "integer" => Integer, "float" => Float,
        "string" => StringType, "boolean" => Boolean, "print" => Print,
        "input" => Input, "if" => If, "then" => Then, "else" => Else,
        "elseif" => Elseif, "elif" => Elseif, "end" => End, "while" => While,
        "wend" => Wend, "for" => For, "to" => To, "step" => Step, "next" => Next,
        "sub" => Sub, "function" => Function, "return" => Return, "class" => Class,
        "new" => New, "extends" => Extends, "true" => True, "false" => False,
        "nil" => Nil,
        "and" => And, "or" => Or, "not" => Not, "mod" => Mod, "const" => Const,
        // IMAGE, SOUND und FILE sind Typnamen, keine Schluesselwoerter
        // mehr (Bericht C4.4): ein Parameter `file` oder eine Variable
        // `sound` ging bis 2026.53 nicht ("Erwartet Parametername").
        "break" => Break, "continue" => Continue,
        "array" => Array, "of" => Of, "struct" => Struct,
        "map" => Map, "try" => Try, "catch" => Catch,
        "throw" => Throw, "finally" => Finally, "import" => Import,
        "select" => Select, "case" => Case,
        "is" => Is, "repeat" => Repeat, "until" => Until, "data" => Data,
        "read" => Read, "restore" => Restore, "byref" => Byref, "enum" => Enum,
        "private" => Private,
        "band" => Band, "bor" => Bor, "bxor" => Bxor, "bnot" => Bnot,
        "shl" => Shl, "shr" => Shr, "tuple" => Tuple, "with" => With,
        "static" => Static, "funcref" => Funcref, "in" => In, "where" => Where,
        "property" => Property, "operator" => Operator, "yield" => Yield,
        "coroutine" => Coroutine,
        _ => return None,
    })
}

/// Token-Wert -- entspricht `Token.value` in Python.
#[derive(Clone, Debug)]
pub enum Val {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tt: Tt,
    pub val: Val,
    pub line: usize,
    pub col: usize,
    /// Die Schreibweise im Quelltext, wenn sie von der kleingeschriebenen
    /// abweicht -- nur fuer Bezeichner. Gebraucht von `DECLARE ... LIB`:
    /// in einer Bibliothek zaehlt Gross/klein (`GetTickCount64`).
    pub orig: Option<Box<str>>,
}

pub struct LexError {
    pub msg: String,
    pub line: usize,
    pub col: usize,
}

pub struct Lexer {
    src: Vec<char>,
    pos: usize,
    line: usize,
    col: usize,
    toks: Vec<Token>,
    paren_depth: i32,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        Lexer { src: source.chars().collect(), pos: 0, line: 1, col: 1,
                toks: Vec::new(), paren_depth: 0 }
    }

    pub fn tokenize(mut self) -> Result<Vec<Token>, LexError> {
        while self.pos < self.src.len() {
            self.scan_token()?;
        }
        if self.toks.last().map(|t| t.tt) != Some(Tt::Newline)
            && !self.toks.is_empty()
        {
            self.push(Tt::Newline, Val::Nil, self.line, self.col);
        }
        self.push(Tt::Eof, Val::Nil, self.line, self.col);
        Ok(self.toks)
    }

    fn peek(&self, off: usize) -> char {
        self.src.get(self.pos + off).copied().unwrap_or('\0')
    }

    fn advance(&mut self) -> char {
        let ch = self.src[self.pos];
        self.pos += 1;
        if ch == '\n' { self.line += 1; self.col = 1; } else { self.col += 1; }
        ch
    }

    fn push(&mut self, tt: Tt, val: Val, line: usize, col: usize) {
        self.toks.push(Token { tt, val, line, col, orig: None });
    }

    fn err(&self, msg: &str, line: usize, col: usize) -> LexError {
        LexError { msg: msg.to_string(), line, col }
    }

    /// Hex-/Binaer-Literal -> i64, ueber die VOLLE 64-Bit-Breite.
    ///
    /// Frueher stand an den vier Aufrufstellen `i64::from_str_radix(..)
    /// .unwrap_or(0)`: `&HFFFFFFFFFFFFFFFF` -- die klassische
    /// "alle Bits gesetzt"-Maske -- wurde damit still zu `0`, ohne
    /// Warnung, genau in dem Code, der ueberhaupt zu Hex greift
    /// (Bitmasken mit BAND/BNOT). Der Dezimal-Pfad direkt daneben war
    /// bereits bewusst gegen genau dieses stille Verschlucken gehaertet;
    /// die Radix-Pfade waren dabei uebersehen worden.
    ///
    /// Bewusst NICHT einfach "zu gross"-Fehler wie im Dezimal-Pfad:
    /// Hex-Masken adressieren Bitmuster, nicht Zahlengroessen. Wir parsen
    /// als u64 und deuten das Bitmuster als i64 (Zweierkomplement -- wie
    /// C, Rust und die BASIC-Tradition mit `&HFFFF` = -1). Damit ergibt
    /// `&HFFFFFFFFFFFFFFFF` korrekt -1, und `&H8000000000000000` ist der
    /// einzige Weg, i64::MIN ueberhaupt als Literal zu schreiben (der
    /// Dezimal-Pfad lext erst den positiven Betrag, der dann ueberlaeuft).
    /// Erst jenseits von 64 Bit ist es ein echter Fehler.
    fn radix_i64(&self, s: &str, radix: u32, what: &str, line: usize, col: usize)
        -> Result<i64, LexError>
    {
        match u64::from_str_radix(s, radix) {
            Ok(v) => Ok(v as i64),
            Err(_) => Err(self.err(
                &format!("{}-Literal zu gross (INTEGER ist 64-bit)", what), line, col)),
        }
    }

    fn scan_token(&mut self) -> Result<(), LexError> {
        let ch = self.peek(0);
        let (line, col) = (self.line, self.col);

        if ch == ' ' || ch == '\t' || ch == '\r' { self.advance(); return Ok(()); }

        if ch == '\n' {
            self.advance();
            if self.paren_depth > 0 { return Ok(()); }
            if self.toks.last().map(|t| t.tt) != Some(Tt::Newline) {
                self.push(Tt::Newline, Val::Nil, line, col);
            }
            return Ok(());
        }

        // Zeilenfortsetzung: `_` direkt vor Newline.
        if ch == '_' && (self.peek(1) == '\n' || self.peek(1) == '\r') {
            self.advance();
            if self.peek(0) == '\r' { self.advance(); }
            if self.peek(0) == '\n' { self.advance(); }
            return Ok(());
        }

        if ch == '\'' {
            while self.peek(0) != '\0' && self.peek(0) != '\n' { self.advance(); }
            return Ok(());
        }

        if ch == '"' { return self.scan_string(line, col, false); }
        // `!"..."`: Zeichenkette MIT Escape-Folgen (\n, \t, \", \\, \uXXXX ...).
        // Opt-in wie in FreeBASIC, weil `\` in normalen Zeichenketten woertlich
        // bleibt -- Regex-Muster ("\d+") und Windows-Pfade ("assets\tiles.png")
        // haengen daran.
        if ch == '!' && self.peek(1) == '"' {
            self.advance();
            return self.scan_string(line, col, true);
        }
        if ch.is_ascii_digit() || self.punkt_zahl() { return self.scan_number(line, col); }

        if ch == '&' {
            let nxt = self.peek(1);
            if matches!(nxt, 'H' | 'h' | 'B' | 'b' | 'O' | 'o') {
                return self.scan_hex_or_binary(line, col);
            }
            if matches!(nxt, ' ' | '\t' | '"') {
                return Err(self.err(
                    "'&' verbindet hier keine Texte -- das macht +: \"a\" + \"b\" (&H/&O/&B leiten Hex-/Oktal-/Binaerzahlen ein)",
                    line, col));
            }
            return Err(self.err(
                "Erwartet H, O oder B nach '&' (Hex-/Oktal-/Binaer-Literal)", line, col));
        }

        if (ch == 'f' || ch == 'F') && self.peek(1) == '"' {
            return self.scan_fstring(line, col, false);
        }
        if (ch == 'f' || ch == 'F') && self.peek(1) == '!' && self.peek(2) == '"' {
            return self.scan_fstring(line, col, true);
        }

        if ch.is_alphabetic() || ch == '_' {
            return self.scan_ident(line, col);
        }

        self.scan_operator(line, col)
    }

    /// Eine Escape-Folge hinter `\` in einer `!"..."`-Zeichenkette lesen (der
    /// `\` steht noch an). Erlaubt: \n \t \r \\ \" \0 \e \uXXXX. Alles andere
    /// ist ein Fehler -- wer `!` schreibt, will Escapes, und ein stilles
    /// `\q` -> `q` versteckte einen Tippfehler.
    fn scan_escape(&mut self, line: usize, col: usize) -> Result<char, LexError> {
        self.advance();    // der Backslash
        let c = self.peek(0);
        if c == '\0' || c == '\n' {
            return Err(self.err("Zeichenkette endet mitten in einer Escape-Folge", line, col));
        }
        self.advance();
        Ok(match c {
            'n' => '\n', 't' => '\t', 'r' => '\r', '\\' => '\\', '"' => '"',
            '0' => '\0', 'e' => '\u{1b}',
            'u' => {
                let mut hex = String::new();
                for _ in 0..4 {
                    let h = self.peek(0);
                    if !h.is_ascii_hexdigit() {
                        return Err(self.err("\\u braucht genau vier Hexziffern (z. B. \\u00E4)", line, col));
                    }
                    hex.push(self.advance());
                }
                char::from_u32(u32::from_str_radix(&hex, 16).unwrap())
                    .ok_or_else(|| self.err(&format!("\\u{} ist kein gueltiges Zeichen", hex), line, col))?
            }
            andere => return Err(self.err(&format!(
                "Unbekannte Escape-Folge '\\{}' in !\"...\" (erlaubt: \\n \\t \\r \\\\ \\\" \\0 \\e \\uXXXX)", andere), line, col)),
        })
    }

    fn scan_string(&mut self, line: usize, col: usize, escapes: bool) -> Result<(), LexError> {
        self.advance();
        let mut chars = String::new();
        loop {
            let c = self.peek(0);
            if c == '\0' { return Err(self.err("Unterminierter String", line, col)); }
            if c == '\n' {
                return Err(self.err("Zeilenumbruch im String nicht erlaubt -- das Anfuehrungszeichen am Ende fehlt; mehrere Zeilen: !\"a\\nb\" oder \"a\" + CHR$(10) + \"b\"", line, col));
            }
            if c == '"' {
                if self.peek(1) == '"' {
                    self.advance(); self.advance(); chars.push('"'); continue;
                }
                self.advance();
                break;
            }
            if escapes && c == '\\' {
                chars.push(self.scan_escape(line, col)?);
                continue;
            }
            chars.push(self.advance());
        }
        self.push(Tt::Str, Val::Str(chars), line, col);
        Ok(())
    }

    /// Beginnt hier eine Zahl ohne fuehrende Null (`.5`)? Klebt der Punkt an
    /// einem Namen, einer Zahl oder einer Klammer, ist er ein Zugriff -- dann
    /// bleibt es bei der Meldung dort (`feld.5`, `1.5.3`).
    fn punkt_zahl(&self) -> bool {
        if self.peek(0) != '.' || !self.peek(1).is_ascii_digit() { return false; }
        let vor = if self.pos > 0 { self.src[self.pos - 1] } else { '\n' };
        !(vor.is_alphanumeric() || matches!(vor, '_' | '$' | '.' | ')' | ']' | '}' | '"'))
    }

    fn scan_number(&mut self, line: usize, col: usize) -> Result<(), LexError> {
        // C-Stil Hex-/Binaer-Literale: 0xFF, 0b1010 (zusaetzlich zu &H/&B).
        // Nur wenn nach dem Praefix eine gueltige Ziffer folgt - sonst normal
        // als Dezimalzahl weiterlexen (0, 0.5 bleiben unveraendert).
        if self.peek(0) == '0' {
            let p1 = self.peek(1);
            if p1 == 'x' || p1 == 'X' {
                let p2 = self.peek(2);
                if p2 != '\0'
                    && (p2.is_ascii_digit() || matches!(p2.to_ascii_lowercase(), 'a'..='f'))
                {
                    self.advance(); self.advance();   // 0x
                    let mut s = String::new();
                    loop {
                        let c = self.peek(0);
                        if c != '\0'
                            && (c.is_ascii_digit() || matches!(c.to_ascii_lowercase(), 'a'..='f'))
                        {
                            s.push(self.advance());
                        } else { break; }
                    }
                    let value = self.radix_i64(&s, 16, "Hex", line, col)?;
                    self.push(Tt::Number, Val::Int(value), line, col);
                    return Ok(());
                }
            } else if (p1 == 'b' || p1 == 'B') && matches!(self.peek(2), '0' | '1') {
                self.advance(); self.advance();       // 0b
                let mut s = String::new();
                while matches!(self.peek(0), '0' | '1') { s.push(self.advance()); }
                let value = self.radix_i64(&s, 2, "Binaer", line, col)?;
                self.push(Tt::Number, Val::Int(value), line, col);
                return Ok(());
            }
        }
        let mut s = String::new();
        while self.peek(0).is_ascii_digit() { s.push(self.advance()); }
        let mut is_float = false;
        if self.peek(0) == '.' && self.peek(1).is_ascii_digit() {
            is_float = true;
            s.push(self.advance());
            while self.peek(0).is_ascii_digit() { s.push(self.advance()); }
        }
        // Exponent: `1e9`, `2.5E-3` -- immer eine Kommazahl, wie VAL("1e3").
        // Nur wenn danach eine Ziffer kommt (ggf. nach dem Vorzeichen); sonst
        // bleibt `e` ein eigener Name, wie bisher.
        if matches!(self.peek(0), 'e' | 'E') {
            let vz = matches!(self.peek(1), '+' | '-');
            let ziffer = if vz { self.peek(2) } else { self.peek(1) };
            if ziffer.is_ascii_digit() {
                is_float = true;
                s.push(self.advance());
                if vz { s.push(self.advance()); }
                while self.peek(0).is_ascii_digit() { s.push(self.advance()); }
            }
        }
        let val = if is_float {
            match s.parse::<f64>() {
                Ok(f) if f.is_finite() => Val::Float(f),
                _ => return Err(self.err(
                    "Kommazahl-Literal zu gross (FLOAT reicht bis etwa 1.8e308)", line, col)),
            }
        } else {
            // Zu grosse Ganzzahl-Literale NICHT still zu 0 machen, sondern als
            // Fehler melden (INTEGER ist 64-bit).
            match s.parse::<i64>() {
                Ok(n) => Val::Int(n),
                Err(_) => return Err(self.err(
                    "Ganzzahl-Literal zu gross (INTEGER ist 64-bit)", line, col)),
            }
        };
        self.push(Tt::Number, val, line, col);
        Ok(())
    }

    fn scan_hex_or_binary(&mut self, line: usize, col: usize) -> Result<(), LexError> {
        self.advance();                  // &
        let marker = self.advance();     // H/B
        let mut s = String::new();
        let value: i64;
        if marker == 'H' || marker == 'h' {
            loop {
                let c = self.peek(0);
                if c != '\0' && (c.is_ascii_digit()
                    || matches!(c.to_ascii_lowercase(), 'a'..='f')) {
                    s.push(self.advance());
                } else { break; }
            }
            if s.is_empty() {
                return Err(self.err("Hex-Literal &H ohne Ziffern", line, col));
            }
            value = self.radix_i64(&s, 16, "Hex", line, col)?;
        } else if marker == 'O' || marker == 'o' {
            // &O wie VAL und ISNUMERIC (bis 2026.54 nur dort, Bericht 3, C3).
            while matches!(self.peek(0), '0'..='7') { s.push(self.advance()); }
            if s.is_empty() {
                return Err(self.err("Oktal-Literal &O ohne Ziffern", line, col));
            }
            value = self.radix_i64(&s, 8, "Oktal", line, col)?;
        } else {
            while matches!(self.peek(0), '0' | '1') { s.push(self.advance()); }
            if s.is_empty() {
                return Err(self.err("Binaer-Literal &B ohne Ziffern", line, col));
            }
            value = self.radix_i64(&s, 2, "Binaer", line, col)?;
        }
        self.push(Tt::Number, Val::Int(value), line, col);
        Ok(())
    }

    fn scan_ident(&mut self, line: usize, col: usize) -> Result<(), LexError> {
        let mut s = String::new();
        while self.peek(0).is_alphanumeric() || self.peek(0) == '_' {
            s.push(self.advance());
        }
        if self.peek(0) == '$' { s.push(self.advance()); }
        let text = s.to_lowercase();

        if text == "rem" {
            while self.peek(0) != '\0' && self.peek(0) != '\n' { self.advance(); }
            return Ok(());
        }

        match keyword(&text) {
            Some(Tt::True) => self.push(Tt::True, Val::Bool(true), line, col),
            Some(Tt::False) => self.push(Tt::False, Val::Bool(false), line, col),
            Some(tt) => self.push(tt, Val::Str(text), line, col),
            None => {
                let anders = s != text;
                self.push(Tt::Ident, Val::Str(text), line, col);
                if anders { if let Some(t) = self.toks.last_mut() { t.orig = Some(s.into_boxed_str()); } }
            }
        }
        Ok(())
    }

    fn scan_fstring(&mut self, line: usize, col: usize, escapes: bool) -> Result<(), LexError> {
        self.advance();    // f
        if escapes { self.advance(); }    // !
        self.advance();    // "
        // parts: (true=text|false=expr, content)
        let mut parts: Vec<(bool, String)> = Vec::new();
        let mut cur = String::new();
        loop {
            let c = self.peek(0);
            if c == '\0' { return Err(self.err("Unterminierter f-String", line, col)); }
            if c == '\n' {
                return Err(self.err("Zeilenumbruch im f-String nicht erlaubt", line, col));
            }
            if c == '"' {
                if self.peek(1) == '"' {
                    cur.push('"'); self.advance(); self.advance(); continue;
                }
                self.advance();
                if !cur.is_empty() { parts.push((true, std::mem::take(&mut cur))); }
                break;
            }
            if escapes && c == '\\' {
                cur.push(self.scan_escape(line, col)?);
                continue;
            }
            if c == '{' {
                if self.peek(1) == '{' {
                    cur.push('{'); self.advance(); self.advance(); continue;
                }
                if !cur.is_empty() { parts.push((true, std::mem::take(&mut cur))); }
                self.advance();    // {
                let mut expr = String::new();
                let mut depth = 1;
                loop {
                    let cc = self.peek(0);
                    if cc == '\0' {
                        return Err(self.err("Unterminierter Ausdruck im f-String", line, col));
                    }
                    if cc == '\n' {
                        return Err(self.err("Zeilenumbruch im f-String-Ausdruck nicht erlaubt", line, col));
                    }
                    if cc == '{' { depth += 1; }
                    else if cc == '}' {
                        depth -= 1;
                        if depth == 0 { self.advance(); break; }
                    }
                    expr.push(self.advance());
                }
                if expr.is_empty() {
                    return Err(self.err("Leerer f-String-Ausdruck {}", line, col));
                }
                parts.push((false, expr));
                continue;
            }
            if c == '}' {
                if self.peek(1) == '}' {
                    cur.push('}'); self.advance(); self.advance(); continue;
                }
                return Err(self.err("Einzelnes '}' im f-String (verwende '}}')", line, col));
            }
            cur.push(self.advance());
        }

        if parts.is_empty() {
            self.push(Tt::Str, Val::Str(String::new()), line, col);
            return Ok(());
        }

        self.push(Tt::Lparen, Val::Str("(".into()), line, col);
        let mut first = true;
        for (is_text, text) in parts {
            if !first { self.push(Tt::Plus, Val::Str("+".into()), line, col); }
            first = false;
            if is_text {
                self.push(Tt::Str, Val::Str(text), line, col);
            } else {
                let (expr_src, spec) = split_fstring_spec(&text);
                let (fn_name, suffix): (&str, Option<String>) = if let Some(sp) = spec {
                    ("format$", Some(sp))
                } else {
                    ("str$", None)
                };
                let expr_to_lex = if suffix.is_some() { expr_src } else { text.clone() };
                self.push(Tt::Ident, Val::Str(fn_name.into()), line, col);
                self.push(Tt::Lparen, Val::Str("(".into()), line, col);
                // Sub-Lexer fuer den Ausdruck; trailing NEWLINE/EOF weg, line/col
                // auf den f-String-Ort ueberschreiben.
                let inner = Lexer::new(&expr_to_lex).tokenize()?;
                for mut tok in inner {
                    if matches!(tok.tt, Tt::Newline | Tt::Eof) { continue; }
                    tok.line = line;
                    tok.col = col;
                    self.toks.push(tok);
                }
                if let Some(sp) = suffix {
                    self.push(Tt::Comma, Val::Str(",".into()), line, col);
                    self.push(Tt::Str, Val::Str(format!("%{}", sp)), line, col);
                }
                self.push(Tt::Rparen, Val::Str(")".into()), line, col);
            }
        }
        self.push(Tt::Rparen, Val::Str(")".into()), line, col);
        Ok(())
    }

    fn scan_operator(&mut self, line: usize, col: usize) -> Result<(), LexError> {
        let ch = self.advance();
        macro_rules! one { ($tt:expr, $s:expr) => { self.push($tt, Val::Str($s.into()), line, col) } }
        match ch {
            '+' => if self.peek(0) == '=' { self.advance(); one!(Tt::PlusEq, "+="); } else { one!(Tt::Plus, "+"); },
            '-' => if self.peek(0) == '=' { self.advance(); one!(Tt::MinusEq, "-="); } else { one!(Tt::Minus, "-"); },
            '*' => if self.peek(0) == '=' { self.advance(); one!(Tt::StarEq, "*="); } else { one!(Tt::StarT, "*"); },
            '/' => if self.peek(0) == '=' { self.advance(); one!(Tt::SlashEq, "/="); }
                   else if self.peek(0) == '/' {
                       return Err(self.err("Kommentare beginnen in Drachenhauch mit ' (Hochkomma) oder REM, nicht mit //", line, col));
                   } else { one!(Tt::Slash, "/"); },
            '\\' => one!(Tt::Intdiv, "\\"),
            '^' => one!(Tt::Caret, "^"),
            '(' => { self.paren_depth += 1; one!(Tt::Lparen, "("); },
            ')' => { if self.paren_depth > 0 { self.paren_depth -= 1; } one!(Tt::Rparen, ")"); },
            '[' => { self.paren_depth += 1; one!(Tt::Lbracket, "["); },
            ']' => { if self.paren_depth > 0 { self.paren_depth -= 1; } one!(Tt::Rbracket, "]"); },
            '{' => { self.paren_depth += 1; one!(Tt::Lbrace, "{"); },
            '}' => { if self.paren_depth > 0 { self.paren_depth -= 1; } one!(Tt::Rbrace, "}"); },
            ',' => one!(Tt::Comma, ","),
            '.' => if self.peek(0) == '.' && self.peek(1) == '.' {
                self.advance(); self.advance(); one!(Tt::Ellipsis, "...");
            } else { one!(Tt::Dot, "."); },
            ';' => one!(Tt::Semicolon, ";"),
            ':' => one!(Tt::Colon, ":"),
            '=' => if self.peek(0) == '=' {
                       return Err(self.err("Verglichen wird mit EINEM =: IF a = b THEN (== gibt es nicht)", line, col));
                   } else { one!(Tt::Eq, "="); },
            // `? "x"` -- die alte Kurzform fuer PRINT.
            '?' => one!(Tt::Print, "print"),
            '<' => if self.peek(0) == '=' { self.advance(); one!(Tt::Leq, "<="); }
                   else if self.peek(0) == '>' { self.advance(); one!(Tt::Neq, "<>"); }
                   else { one!(Tt::Lt, "<"); },
            '>' => if self.peek(0) == '=' { self.advance(); one!(Tt::Geq, ">="); }
                   else { one!(Tt::Gt, ">"); },
            '!' if self.peek(0) == '=' => return Err(self.err(
                "Ungleich schreibt man in Drachenhauch <> -- IF a <> b THEN", line, col)),
            // Direkt hinter einem Namen (`x%`, `wert!`, `d#`): QBasic-Typzeichen.
            '%' | '!' | '#' if self.pos >= 2 && {
                    let vor = self.src[self.pos - 2];
                    vor.is_alphanumeric() || vor == '_'
                } => return Err(self.err(&format!(
                "Typ-Zeichen wie {:?} hinter einem Namen gibt es nicht -- den Typ sagt DIM: DIM x AS INTEGER (oder FLOAT, STRING)",
                ch), line, col)),
            '%' => return Err(self.err(
                "Den Rest einer Division liefert MOD: 7 MOD 3 (ein %-Zeichen gibt es nicht)", line, col)),
            '#' => return Err(self.err(
                "'#' kommt in Drachenhauch nicht vor -- Kommentare beginnen mit ' (Hochkomma), und Dateien haben keine Nummern (f = FILE_OPEN(\"name.txt\", \"w\"))",
                line, col)),
            _ => return Err(self.err(&format!("Unbekanntes Zeichen: {:?}", ch), line, col)),
        }
        Ok(())
    }
}

/// Wie `_split_fstring_spec` in lexer.py: trennt am ersten Top-Level-`:`.
fn split_fstring_spec(s: &str) -> (String, Option<String>) {
    let chars: Vec<char> = s.chars().collect();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if in_str {
            if ch == '"' {
                if i + 1 < chars.len() && chars[i + 1] == '"' { i += 2; continue; }
                in_str = false;
            }
        } else {
            match ch {
                '"' => in_str = true,
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                ':' if depth == 0 => {
                    let a: String = chars[..i].iter().collect();
                    let b: String = chars[i + 1..].iter().collect();
                    return (a.trim().to_string(), Some(b.trim().to_string()));
                }
                _ => {}
            }
        }
        i += 1;
    }
    (s.to_string(), None)
}

/// Kanonischer JSON-Dump `[TYP, wert, zeile]` pro Token (eine Zeile je Token).
/// Identisches Format auf der Python-Seite -> Parity-Vergleich.
pub fn dump_tokens_json(source: &str) -> Result<String, LexError> {
    let toks = Lexer::new(source).tokenize()?;
    let mut out = String::new();
    for t in &toks {
        let v: J = match &t.val {
            Val::Nil => J::Null,
            Val::Bool(b) => J::Bool(*b),
            Val::Int(i) => J::from(*i),
            Val::Float(f) => J::from(*f),
            Val::Str(s) => J::String(s.clone()),
        };
        let arr = J::Array(vec![J::String(t.tt.name().to_string()), v,
                                J::from(t.line as i64)]);
        out.push_str(&serde_json::to_string(&arr).unwrap());
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod escape_tests {
    use super::*;

    fn strs(src: &str) -> Vec<String> {
        Lexer::new(src).tokenize().unwrap_or_else(|e| panic!("{}", e.msg)).into_iter()
            .filter(|t| t.tt == Tt::Str)
            .map(|t| if let Val::Str(s) = t.val { s } else { unreachable!() })
            .collect()
    }

    #[test]
    fn ausrufezeichen_schaltet_escapes_ein() {
        assert_eq!(strs(r#"PRINT !"a\nb\t""c""\"d\\eä\0\e""#), vec!["a\nb\t\"c\"\"d\\e\u{e4}\0\u{1b}".to_string()]);
        // ohne `!` bleibt der Backslash woertlich -- Regex und Pfade
        assert_eq!(strs(r#"PRINT "\d+" + "assets\tiles.png""#), vec![r"\d+".to_string(), r"assets\tiles.png".to_string()]);
        // im f-String gelten sie in den Textteilen
        assert_eq!(strs(r#"PRINT f!"x={x}\n""#), vec!["x=".to_string(), "\n".to_string()]);
        assert_eq!(strs(r#"PRINT f"x={x}\n""#), vec!["x=".to_string(), r"\n".to_string()]);
    }

    #[test]
    fn unbekannte_escape_folge_ist_ein_fehler() {
        let e = Lexer::new(r#"PRINT !"\q""#).tokenize().unwrap_err();
        assert!(e.msg.contains("Unbekannte Escape-Folge '\\q'"), "{}", e.msg);
        assert!(Lexer::new(r#"PRINT !"\u12""#).tokenize().unwrap_err().msg.contains("vier Hexziffern"));
        assert!(Lexer::new("PRINT !\"abc\\").tokenize().is_err());
    }
}

#[cfg(test)]
mod radix_tests {
    use super::*;

    /// Erstes NUMBER-Token als i64.
    fn first_int(src: &str) -> i64 {
        let toks = match Lexer::new(src).tokenize() {
            Ok(t) => t,
            Err(e) => panic!("lex fehlgeschlagen: {}", e.msg),
        };
        for t in toks {
            if t.tt == Tt::Number {
                if let Val::Int(n) = t.val { return n; }
                panic!("NUMBER war kein Int");
            }
        }
        panic!("kein NUMBER-Token");
    }

    fn lex_err(src: &str) -> String {
        match Lexer::new(src).tokenize() {
            Err(e) => e.msg,
            Ok(_) => panic!("sollte scheitern: {}", src),
        }
    }

    #[test]
    fn small_hex_and_binary_unchanged() {
        assert_eq!(first_int("PRINT &HFF"), 255);
        assert_eq!(first_int("PRINT 0xFF"), 255);
        assert_eq!(first_int("PRINT &B1010"), 10);
        assert_eq!(first_int("PRINT 0b1010"), 10);
    }

    #[test]
    fn all_bits_mask_is_minus_one_not_zero() {
        // Der eigentliche Fehler: `unwrap_or(0)` machte aus der klassischen
        // "alle Bits gesetzt"-Maske still eine 0 -- ohne jede Warnung, genau
        // im Bitmasken-Code, der als einziger ueberhaupt zu Hex greift.
        assert_eq!(first_int("PRINT &HFFFFFFFFFFFFFFFF"), -1);
        assert_eq!(first_int("PRINT 0xFFFFFFFFFFFFFFFF"), -1);
        assert_eq!(first_int(&format!("PRINT &B{}", "1".repeat(64))), -1);
    }

    #[test]
    fn hex_is_the_only_way_to_write_i64_min() {
        // Der Dezimal-Pfad lext erst den positiven Betrag, der dann
        // ueberlaeuft -- i64::MIN war als Literal darum gar nicht schreibbar.
        assert_eq!(first_int("PRINT &H8000000000000000"), i64::MIN);
    }

    #[test]
    fn beyond_64_bits_is_a_clean_error() {
        assert!(lex_err("PRINT &H1FFFFFFFFFFFFFFFFF").contains("zu gross"));
        assert!(lex_err(&format!("PRINT &B{}", "1".repeat(65))).contains("zu gross"));
    }

    #[test]
    fn decimal_path_still_rejects_oversized() {
        // Regression: der bereits gehaertete Dezimal-Pfad bleibt unveraendert.
        assert!(lex_err("PRINT 99999999999999999999").contains("zu gross"));
    }
}
