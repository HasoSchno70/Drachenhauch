//! AST-Knoten fuer Drachenhauch.
//!
//! `to_json()` legt einen Knoten als `{"_": Knotenname, feld: ...}` ab. Das
//! ist zweierlei: die Ausgabe von `dhrt --ast` (Fehlersuche am Parser) und
//! ein Durchgang ueber ALLE Kinder eines Knotens, ohne fuer jede Knotenart
//! eine Liste der Kinder pflegen zu muessen -- die Lambda-Analyse, der
//! Aufrufgraph und `erwaehnt` im Compiler laufen darueber, und ein neues
//! Feld ist dort sofort mit dabei. Die Zeile (`line`) gehoert nicht dazu.

use serde_json::{json, Map, Value};

#[derive(Clone, Debug)]
pub enum NumV {
    Int(i64),
    Float(f64),
}

impl NumV {
    fn to_json(&self) -> Value {
        match self {
            NumV::Int(i) => Value::from(*i),
            NumV::Float(f) => Value::from(*f),
        }
    }
}

/// Ein Parameter (Python-Dataclass `Param`).
#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub type_name: String,
    pub default: Option<Node>,
    pub by_ref: bool,
    pub is_variadic: bool,
}

impl Param {
    fn to_json(&self) -> Value {
        json!({
            "_": "Param",
            "name": self.name,
            "type_name": self.type_name,
            "default": opt(&self.default),
            "by_ref": self.by_ref,
            "is_variadic": self.is_variadic,
        })
    }
}

/// Element von `CaseMatch.values`: bei `CASE IS <op>` ist das erste Element ein
/// roher Operator-String (kein Knoten!), sonst ein Ausdruck -- wie in Python.
#[derive(Clone, Debug)]
pub enum CaseVal {
    Op(String),
    Expr(Node),
}

/// Ein Match innerhalb eines CASE (Python-Dataclass `CaseMatch`).
#[derive(Clone, Debug)]
pub struct CaseMatch {
    pub kind: String,        // "value" | "range" | "is"
    pub values: Vec<CaseVal>,
}

impl CaseMatch {
    fn to_json(&self) -> Value {
        let vals: Vec<Value> = self.values.iter().map(|v| match v {
            CaseVal::Op(s) => json!(s),
            CaseVal::Expr(n) => n.to_json(),
        }).collect();
        json!({ "_": "CaseMatch", "kind": self.kind, "values": Value::Array(vals) })
    }
}

#[derive(Clone, Debug)]
pub enum Node {
    // Statement-Wrapper mit Quell-Zeile (Stufe B): der Parser umhuellt JEDES
    // Statement damit, der Compiler liest die Zeile fuer `lines[]` (Profiler/
    // Debugger/Laufzeitfehler). In `to_json` TRANSPARENT (delegiert an `body`),
    // damit die Parser-Parity gegen Python (ohne Zeilen-Feld) erhalten bleibt.
    Stmt { line: u32, body: Box<Node> },
    // --- Ausdruecke ---
    NumberLit(NumV),
    StringLit(String),
    BoolLit(bool),
    NilLit,
    Identifier(String),
    BinaryOp { op: String, left: Box<Node>, right: Box<Node> },
    UnaryOp { op: String, operand: Box<Node> },
    TernaryExpr { cond: Box<Node>, then_expr: Box<Node>, else_expr: Box<Node> },
    Yield(Option<Box<Node>>),
    Call { callee: Box<Node>, args: Vec<Node> },
    ListComp { var: String, iterable: Box<Node>, filter: Option<Box<Node>>, transform: Box<Node> },
    DictComp { var: String, iterable: Box<Node>, filter: Option<Box<Node>>, key: Box<Node>, value: Box<Node> },
    SetComp { var: String, iterable: Box<Node>, filter: Option<Box<Node>>, transform: Box<Node> },
    ArrayLit(Vec<Node>),
    /// MAP-Literal `{"a": 1, "b": 2}` -- das Gegenstueck zu `ArrayLit`.
    /// Schluessel muessen zur Laufzeit STRING sein (MAP-Konvention).
    MapLit { paare: Vec<(Node, Node)> },
    TupleLit { elements: Vec<Node> },
    NamedArg { name: String, value: Box<Node> },
    New { class_name: String, args: Option<Vec<Node>> },
    MemberAccess { target: Box<Node>, name: String },
    IndexAccess { target: Box<Node>, indices: Vec<Node> },
    SliceAccess { target: Box<Node>, lo: Option<Box<Node>>, hi: Option<Box<Node>> },
    /// `wert IS Typname` -- Laufzeit-Typtest, liefert BOOLEAN.
    ///
    /// Der Typname ist ein eigenes Feld und KEIN Ausdruck: er benennt eine
    /// Klasse oder einen Werttyp, keine Variable. Das ist zugleich der Grund
    /// fuer den eigenen Knoten -- so kann `namensraum.rs` ihn wie jeden
    /// anderen Typnamen umschreiben (`x IS mathe.Punkt`).
    IsTyp { wert: Box<Node>, typ: String },
    /// `von TO bis` in den eckigen Klammern eines DIM -- eine Dimension mit
    /// eigener Untergrenze (`DIM tage[1 TO 31]`). Steht sonst nirgends.
    Bereich { von: Box<Node>, bis: Box<Node> },

    // --- Anweisungen ---
    Dim { name: String, type_name: String, array_dims: Option<Vec<Node>> },
    MultiDim { dims: Vec<Node> },
    Const { name: String, type_name: Option<String>, value: Box<Node> },
    Break,
    Continue,
    Restore,
    IndexAssign { target: Box<Node>, indices: Vec<Node>, value: Box<Node> },
    TupleAssign { targets: Vec<Node>, value: Box<Node> },
    /// `has_catch` unterscheidet `CATCH` ohne Variable von "gar kein CATCH" --
    /// beides liesse sonst `catch_var` leer, und die beiden Faelle verhalten
    /// sich bei einem Fehler entgegengesetzt (fangen vs. durchreichen).
    Try { body: Vec<Node>, catch_var: String, catch_block: Vec<Node>,
          has_catch: bool, finally_block: Vec<Node> },
    /// `THROW meldung` oder `THROW code, meldung` -- der Code laesst ein CATCH
    /// entscheiden, ohne Meldungstexte vergleichen zu muessen.
    Throw { value: Box<Node>, code: Option<Box<Node>> },
    Assign { name: String, value: Box<Node> },
    Print { items: Vec<Node>, seps: Vec<String>, newline: bool },
    Input { prompt: Option<Box<Node>>, target: String },
    If { condition: Box<Node>, then_block: Vec<Node>,
         elseif_branches: Vec<(Node, Vec<Node>)>, else_block: Vec<Node> },
    Select { subject: Box<Node>, cases: Vec<(Vec<CaseMatch>, Option<Node>, Vec<Node>)>,
             else_block: Vec<Node> },
    While { condition: Box<Node>, body: Vec<Node> },
    For { var: String, start: Box<Node>, end: Box<Node>, step: Option<Box<Node>>, body: Vec<Node> },
    /// `FOR EACH v IN x` -- mit `var2` die Paar-Form `FOR EACH k, v IN m`.
    ForEach { var: String, var2: Option<String>, iterable: Box<Node>, body: Vec<Node> },
    Repeat { body: Vec<Node>, condition: Box<Node> },
    Data { values: Vec<Node> },
    Read { targets: Vec<Node> },
    EnumDecl { name: String, members: Vec<(String, Option<Node>)> },
    /// `DECLARE FUNCTION name LIB "bib" [ALIAS "c_name"] (p AS LONG, ...) AS typ`
    /// -- eine Funktion aus einer fremden Bibliothek (docs/intern/entwurf-ffi.md).
    /// `params` = (Name, Typwort klein, BYREF); `ret` = None bei SUB.
    /// `anzeige` = der Name in der Schreibweise des Quelltexts (fuer Meldungen).
    DeclareLib { name: String, anzeige: String, lib: String, alias: Option<String>,
                 params: Vec<(String, String, bool)>, ret: Option<String> },
    /// `STRUCT name LAYOUT C [PACK n]` -- ein C-Struct ueber BUFFER
    /// (cstruct.rs). `felder` = (Name, Typ, Anzahl): Typ ist ein Typwort
    /// (klein), `text*n`/`wtext*n` oder `#name` (ein anderer solcher Struct);
    /// Anzahl 0 = einzeln.
    StructLayout { name: String, pack: Option<u32>, felder: Vec<(String, String, u32)> },
    ExprStmt { expr: Box<Node> },
    SubDecl { name: String, params: Vec<Param>, body: Vec<Node> },
    FunctionDecl { name: String, params: Vec<Param>, return_type: String, body: Vec<Node> },
    Return(Option<Box<Node>>),
    PropertyDecl { name: String, kind: String, func: Box<Node> },
    /// `abstracts` = Namen der Methoden, die diese Klasse nur ANKUENDIGT.
    /// Sie stehen zusaetzlich als leere Methode in `methods`, damit ein Aufruf
    /// aufloest; wer die Klasse instanziieren will, muss sie ausfuellen.
    ClassDecl { name: String, parent: Option<String>, fields: Vec<Node>, methods: Vec<Node>,
                is_struct: bool, statics: Vec<Node>, properties: Vec<Node>,
                abstracts: Vec<String>,
                /// Bei einer Klasse die Schnittstellen hinter IMPLEMENTS, bei
                /// einer Schnittstelle (`is_interface`) die hinter EXTENDS.
                interfaces: Vec<String>,
                /// `INTERFACE Name ... END INTERFACE`: nur Koepfe, alle in
                /// `abstracts`, keine Felder.
                is_interface: bool },
    MemberAssign { target: Box<Node>, name: String, value: Box<Node> },
    With { var_name: String, target: Box<Node>, body: Vec<Node> },
    Program { statements: Vec<Node> },
    /// Ein Lambda: `FUNCTION(x) x * 2` (Ausdruck) bzw. `SUB() zaehler += 1`
    /// (eine Anweisung). Der Compiler macht daraus eine eigene Funktion und
    /// an der Stelle einen FUNCREF (mit kopierten Locals: eine Closure).
    Lambda { params: Vec<Param>, body: Box<Node>, ist_sub: bool },
}

fn opt(o: &Option<Node>) -> Value {
    match o { Some(n) => n.to_json(), None => Value::Null }
}
fn bopt(o: &Option<Box<Node>>) -> Value {
    match o { Some(n) => n.to_json(), None => Value::Null }
}
fn vecj(v: &[Node]) -> Value {
    Value::Array(v.iter().map(|n| n.to_json()).collect())
}

/// Baut ein Knoten-Objekt `{"_": tag, ...felder}` aus (Schluessel, Wert)-Paaren.
fn obj(tag: &str, fields: Vec<(&str, Value)>) -> Value {
    let mut m = Map::new();
    m.insert("_".into(), Value::String(tag.into()));
    for (k, v) in fields {
        m.insert(k.into(), v);
    }
    Value::Object(m)
}

impl Node {
    pub fn to_json(&self) -> Value {
        use Node::*;
        match self {
            // Transparent: Zeilen-Wrapper verschwindet im JSON (Parity zu Python).
            Stmt { body, .. } => body.to_json(),
            NumberLit(v) => obj("NumberLit", vec![("value", v.to_json())]),
            StringLit(s) => obj("StringLit", vec![("value", json!(s))]),
            BoolLit(b) => obj("BoolLit", vec![("value", json!(b))]),
            NilLit => obj("NilLit", vec![]),
            Identifier(n) => obj("Identifier", vec![("name", json!(n))]),
            BinaryOp { op, left, right } => obj("BinaryOp", vec![
                ("op", json!(op)), ("left", left.to_json()), ("right", right.to_json())]),
            UnaryOp { op, operand } => obj("UnaryOp", vec![
                ("op", json!(op)), ("operand", operand.to_json())]),
            TernaryExpr { cond, then_expr, else_expr } => obj("TernaryExpr", vec![
                ("cond", cond.to_json()), ("then_expr", then_expr.to_json()),
                ("else_expr", else_expr.to_json())]),
            Yield(v) => obj("Yield", vec![("value", bopt(v))]),
            Call { callee, args } => obj("Call", vec![
                ("callee", callee.to_json()), ("args", vecj(args))]),
            ListComp { var, iterable, filter, transform } => obj("ListComp", vec![
                ("var", json!(var)), ("iterable", iterable.to_json()),
                ("filter", bopt(filter)), ("transform", transform.to_json())]),
            DictComp { var, iterable, filter, key, value } => obj("DictComp", vec![
                ("var", json!(var)), ("iterable", iterable.to_json()),
                ("filter", bopt(filter)), ("key", key.to_json()), ("value", value.to_json())]),
            SetComp { var, iterable, filter, transform } => obj("SetComp", vec![
                ("var", json!(var)), ("iterable", iterable.to_json()),
                ("filter", bopt(filter)), ("transform", transform.to_json())]),
            TupleLit { elements } => obj("TupleLit", vec![("elements", vecj(elements))]),
            ArrayLit(elements) => obj("ArrayLit", vec![("elements", vecj(elements))]),
            MapLit { paare } => obj("MapLit", vec![("paare", Value::Array(
                paare.iter().map(|(k, v)| Value::Array(vec![k.to_json(), v.to_json()])).collect()))]),
            NamedArg { name, value } => obj("NamedArg", vec![
                ("name", json!(name)), ("value", value.to_json())]),
            New { class_name, args } => obj("New", vec![
                ("class_name", json!(class_name)),
                ("args", match args { Some(a) => vecj(a), None => Value::Null })]),
            MemberAccess { target, name } => obj("MemberAccess", vec![
                ("target", target.to_json()), ("name", json!(name))]),
            IndexAccess { target, indices } => obj("IndexAccess", vec![
                ("target", target.to_json()), ("indices", vecj(indices))]),
            SliceAccess { target, lo, hi } => obj("SliceAccess", vec![
                ("target", target.to_json()), ("lo", bopt(lo)), ("hi", bopt(hi))]),
            IsTyp { wert, typ } => obj("IsTyp", vec![
                ("wert", wert.to_json()), ("typ", json!(typ))]),
            Bereich { von, bis } => obj("Bereich", vec![
                ("von", von.to_json()), ("bis", bis.to_json())]),

            Dim { name, type_name, array_dims } => obj("Dim", vec![
                ("name", json!(name)), ("type_name", json!(type_name)),
                ("array_dims", match array_dims { Some(d) => vecj(d), None => Value::Null })]),
            MultiDim { dims } => obj("MultiDim", vec![("dims", vecj(dims))]),
            Const { name, type_name, value } => obj("Const", vec![
                ("name", json!(name)),
                ("type_name", match type_name { Some(t) => json!(t), None => Value::Null }),
                ("value", value.to_json())]),
            Break => obj("Break", vec![]),
            Continue => obj("Continue", vec![]),
            Restore => obj("Restore", vec![]),
            IndexAssign { target, indices, value } => obj("IndexAssign", vec![
                ("target", target.to_json()), ("indices", vecj(indices)),
                ("value", value.to_json())]),
            TupleAssign { targets, value } => obj("TupleAssign", vec![
                ("targets", vecj(targets)), ("value", value.to_json())]),
            Try { body, catch_var, catch_block, has_catch, finally_block } => obj("Try", vec![
                ("body", vecj(body)), ("catch_var", json!(catch_var)),
                ("catch_block", vecj(catch_block)),
                ("has_catch", json!(has_catch)),
                ("finally_block", vecj(finally_block))]),
            Throw { value, code } => obj("Throw", vec![
                ("value", value.to_json()),
                ("code", match code { Some(c) => c.to_json(), None => json!(null) })]),
            Assign { name, value } => obj("Assign", vec![
                ("name", json!(name)), ("value", value.to_json())]),
            Print { items, seps, newline } => obj("Print", vec![
                ("items", vecj(items)), ("seps", json!(seps)), ("newline", json!(newline))]),
            Input { prompt, target } => obj("Input", vec![
                ("prompt", bopt(prompt)), ("target", json!(target))]),
            If { condition, then_block, elseif_branches, else_block } => {
                let eifs: Vec<Value> = elseif_branches.iter()
                    .map(|(c, b)| Value::Array(vec![c.to_json(), vecj(b)]))
                    .collect();
                obj("If", vec![
                    ("condition", condition.to_json()), ("then_block", vecj(then_block)),
                    ("elseif_branches", Value::Array(eifs)), ("else_block", vecj(else_block))])
            }
            Select { subject, cases, else_block } => {
                let cs: Vec<Value> = cases.iter().map(|(matches, guard, block)| {
                    let m: Vec<Value> = matches.iter().map(|cm| cm.to_json()).collect();
                    Value::Array(vec![Value::Array(m),
                                      match guard { Some(g) => g.to_json(), None => Value::Null },
                                      vecj(block)])
                }).collect();
                obj("Select", vec![
                    ("subject", subject.to_json()), ("cases", Value::Array(cs)),
                    ("else_block", vecj(else_block))])
            }
            While { condition, body } => obj("While", vec![
                ("condition", condition.to_json()), ("body", vecj(body))]),
            For { var, start, end, step, body } => obj("For", vec![
                ("var", json!(var)), ("start", start.to_json()), ("end", end.to_json()),
                ("step", bopt(step)), ("body", vecj(body))]),
            ForEach { var, var2, iterable, body } => obj("ForEach", vec![
                ("var", json!(var)),
                ("var2", match var2 { Some(v) => json!(v), None => Value::Null }),
                ("iterable", iterable.to_json()), ("body", vecj(body))]),
            Repeat { body, condition } => obj("Repeat", vec![
                ("body", vecj(body)), ("condition", condition.to_json())]),
            Data { values } => obj("Data", vec![("values", vecj(values))]),
            Read { targets } => obj("Read", vec![("targets", vecj(targets))]),
            EnumDecl { name, members } => {
                let ms: Vec<Value> = members.iter()
                    .map(|(n, e)| Value::Array(vec![json!(n), opt(e)]))
                    .collect();
                obj("EnumDecl", vec![("name", json!(name)), ("members", Value::Array(ms))])
            }
            StructLayout { name, pack, felder } => obj("StructLayout", vec![
                ("name", Value::String(name.clone())),
                ("pack", pack.map(|p| Value::from(p)).unwrap_or(Value::Null)),
                ("felder", Value::Array(felder.iter().map(|(n, t, a)| Value::Array(vec![
                    Value::String(n.clone()), Value::String(t.clone()), Value::from(*a)])).collect())),
            ]),
            DeclareLib { name, lib, alias, params, ret, .. } => obj("DeclareLib", vec![
                ("name", json!(name)), ("lib", json!(lib)), ("alias", json!(alias)),
                ("params", Value::Array(params.iter()
                    .map(|(n, t, b)| json!({"name": n, "type": t, "by_ref": b})).collect())),
                ("ret", json!(ret))]),
            ExprStmt { expr } => obj("ExprStmt", vec![("expr", expr.to_json())]),
            SubDecl { name, params, body } => obj("SubDecl", vec![
                ("name", json!(name)),
                ("params", Value::Array(params.iter().map(|p| p.to_json()).collect())),
                ("body", vecj(body))]),
            FunctionDecl { name, params, return_type, body } => obj("FunctionDecl", vec![
                ("name", json!(name)),
                ("params", Value::Array(params.iter().map(|p| p.to_json()).collect())),
                ("return_type", json!(return_type)), ("body", vecj(body))]),
            Return(v) => obj("Return", vec![("value", bopt(v))]),
            PropertyDecl { name, kind, func } => obj("PropertyDecl", vec![
                ("name", json!(name)), ("kind", json!(kind)), ("func", func.to_json())]),
            ClassDecl { name, parent, fields, methods, is_struct, statics, properties, abstracts,
                        interfaces, is_interface } =>
                obj("ClassDecl", vec![
                    ("name", json!(name)),
                    ("parent", match parent { Some(p) => json!(p), None => Value::Null }),
                    ("fields", vecj(fields)), ("methods", vecj(methods)),
                    ("is_struct", json!(is_struct)), ("statics", vecj(statics)),
                    ("properties", vecj(properties)), ("abstracts", json!(abstracts)),
                    ("interfaces", json!(interfaces)), ("is_interface", json!(is_interface))]),
            MemberAssign { target, name, value } => obj("MemberAssign", vec![
                ("target", target.to_json()), ("name", json!(name)), ("value", value.to_json())]),
            With { var_name, target, body } => obj("With", vec![
                ("var_name", json!(var_name)), ("target", target.to_json()), ("body", vecj(body))]),
            Program { statements } => obj("Program", vec![("statements", vecj(statements))]),
            Lambda { params, body, ist_sub } => obj("Lambda", vec![
                ("params", Value::Array(params.iter().map(|p| p.to_json()).collect())),
                ("body", body.to_json()), ("ist_sub", json!(ist_sub))]),
        }
    }
}
