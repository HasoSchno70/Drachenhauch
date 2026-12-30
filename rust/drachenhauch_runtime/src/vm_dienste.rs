//! Befehle der Daten- und Netzdienste: db (samt DB_QUERY_* im Hintergrund), net, geld, smtp, xlsx, pdf, httpd, mqtt, html (HTTP), cloud, websocket, osc, mdns.
//!
//! Teil von `vm.rs`: dort stehen die Typen, hier die Methoden dieses Themas.

use super::*;

impl<'p> Vm<'p> {
    // ===================================================================
    // Modul db (SQLite, Feature `db`)
    // ===================================================================
    pub(super) fn try_db(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        if !(name.starts_with("db_")) { return Ok(None); }
        #[cfg(feature = "db")]
        { return self.try_db_impl(name, a); }
        #[allow(unreachable_code)]
        { let _ = (name, a); Ok(None) }
    }

    #[cfg(feature = "db")]
    pub(super) fn db_conn(&mut self, idx: i64, fn_: &str) -> R<&mut crate::db::Verbindung> {
        Self::handle_get_mut(&mut self.db_conns, idx, &fn_.to_uppercase(), "DB_CONN", "DB_CLOSE")
    }
    #[cfg(feature = "db")]
    pub(super) fn db_res(&self, idx: i64, fn_: &str) -> R<&crate::db::DbResult> {
        let r = self.db_results.get(idx as usize)
            .ok_or_else(|| crate::handle::ungueltig(&fn_.to_uppercase(), "DB_RESULT", idx))?;
        if r.closed { return Err(crate::handle::frei_meldung(&fn_.to_uppercase(), "DB_RESULT", idx, r.zu_durch)); }
        Ok(r)
    }
    #[cfg(feature = "db")]
    pub(super) fn db_res_mut(&mut self, idx: i64, fn_: &str) -> R<&mut crate::db::DbResult> {
        let r = self.db_results.get_mut(idx as usize)
            .ok_or_else(|| crate::handle::ungueltig(&fn_.to_uppercase(), "DB_RESULT", idx))?;
        if r.closed { return Err(crate::handle::frei_meldung(&fn_.to_uppercase(), "DB_RESULT", idx, r.zu_durch)); }
        Ok(r)
    }

    #[cfg(feature = "db")]
    pub(super) fn try_db_impl(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        use crate::db;
        let v = match name {
            "db_open" => {
                // Eine SQLite-Datei findet sich wie jede andere (`../daten/x.db`
                // im exportierten Buendel); Server-Adressen bleiben, wie sie sind.
                let ziel = a_text(a, 0, "DB_OPEN")?;
                let ziel = if db::art_von(ziel) == "sqlite" && ziel != ":memory:" {
                    crate::builtins::resolve_asset_path(ziel)
                } else { ziel.to_string() };
                let conn = db::open(&ziel)?;
                self.db_conns.push(Some(conn));
                Value::Int((self.db_conns.len() - 1) as i64)
            }
            "db_close" => {
                // Der Besitzer nimmt mit wie gui und ATLAS: offene Ergebnisse
                // dieser Verbindung sind danach Grabsteine, die DB_CLOSE nennen
                // -- bis 2026.54 liessen sie sich weiter lesen (Bericht 3, D8).
                let k = a_int(a, 0, "DB_CLOSE")?;
                if crate::handle::freigeben(&mut self.db_conns, k, "DB_CLOSE", "DB_CONN")?.is_some() {
                    for r in self.db_results.iter_mut().filter(|r| r.von == Some(k) && !r.closed) {
                        r.closed = true;
                        r.rows = Vec::new();
                        r.zu_durch = "DB_CLOSE";
                    }
                }
                Value::Nil
            }
            "db_last_rowid" => Value::Int(self.db_conn(a_int(a, 0, "DB_LAST_ROWID")?, name)?.letzte_id()?),
            "db_kind$" => Value::str_rc(self.db_conn(a_int(a, 0, "DB_KIND$")?, name)?.art()),
            "db_ping" => Value::Bool(crate::handle::zustand_mut(&mut self.db_conns, a_int(a, 0, "DB_PING")?, "DB_PING", "DB_CONN")?.is_some_and(|d| d.lebt())),
            "db_exec" => {
                let params = db_params(a.get(2..).unwrap_or(&[]), "DB_EXEC")?;
                let sql = a_text(a, 1, "DB_EXEC")?.to_string();
                Value::Int(self.db_conn(a_int(a, 0, "DB_EXEC")?, name)?.exec(&sql, &params, "DB_EXEC")?)
            }
            "db_query" => {
                let params = db_params(a.get(2..).unwrap_or(&[]), "DB_QUERY")?;
                let sql = a_text(a, 1, "DB_QUERY")?.to_string();
                let k = a_int(a, 0, "DB_QUERY")?;
                let mut res = self.db_conn(k, name)?.query(&sql, &params, "DB_QUERY")?;
                res.von = Some(k);
                self.db_results.push(res);
                Value::Int((self.db_results.len() - 1) as i64)
            }
            "db_next" => {
                let r = self.db_res_mut(a_int(a, 0, "DB_NEXT")?, name)?;
                r.pos += 1;
                Value::Bool((r.pos as usize) < r.rows.len())
            }
            "db_col_count" => Value::Int(self.db_res(a_int(a, 0, "DB_COL_COUNT")?, name)?.columns.len() as i64),
            "db_col_name" => { let i1 = a_int(a, 1, "DB_COL_NAME")?; Value::str_rc(&self.db_res(a_int(a, 0, "DB_COL_NAME")?, name)?.col_name(i1)?) }
            "db_close_result" => {
                let k = a_int(a, 0, "DB_CLOSE_RESULT")?;
                // Doppelt schliessen ist still (bis 2026.53 ein Fehler).
                if k >= 0 && self.db_results.get(k as usize).is_some_and(|r| r.closed) { return Ok(Some(Value::Nil)); }
                let r = self.db_res_mut(k, name)?;
                r.closed = true;
                // rows leert sich NICHT von selbst durch das closed-Flag -- ohne
                // das hier bleiben eager geladene Zeilen bis Programmende im
                // Speicher, auch wenn artig geschlossen wird.
                r.rows = Vec::new();
                Value::Nil
            }
            "db_is_null" => { let i1 = a_int(a, 1, "DB_IS_NULL")?; Value::Bool(self.db_res(a_int(a, 0, "DB_IS_NULL")?, name)?.is_null(i1)?) }
            "db_get_buffer" => { let i1 = a_int(a, 1, "DB_GET_BUFFER")?; Value::Buffer(Rc::new(RefCell::new(self.db_res(a_int(a, 0, "DB_GET_BUFFER")?, name)?.get_buffer(i1)?))) }
            "db_get_string" => { let i1 = a_int(a, 1, "DB_GET_STRING")?; Value::str_rc(&self.db_res(a_int(a, 0, "DB_GET_STRING")?, name)?.get_string(i1)?) }
            "db_get_int" => { let i1 = a_int(a, 1, "DB_GET_INT")?; Value::Int(self.db_res(a_int(a, 0, "DB_GET_INT")?, name)?.get_int(i1)?) }
            "db_get_float" => { let i1 = a_int(a, 1, "DB_GET_FLOAT")?; Value::Float(self.db_res(a_int(a, 0, "DB_GET_FLOAT")?, name)?.get_float(i1)?) }
            "db_get_bool" => { let i1 = a_int(a, 1, "DB_GET_BOOL")?; Value::Bool(self.db_res(a_int(a, 0, "DB_GET_BOOL")?, name)?.get_bool(i1)?) }
            "db_begin" => { self.db_conn(a_int(a, 0, "DB_BEGIN")?, name)?.befehl("BEGIN", "DB_BEGIN")?; Value::Nil }
            "db_commit" => { self.db_conn(a_int(a, 0, "DB_COMMIT")?, name)?.befehl("COMMIT", "DB_COMMIT")?; Value::Nil }
            "db_rollback" => { self.db_conn(a_int(a, 0, "DB_ROLLBACK")?, name)?.befehl("ROLLBACK", "DB_ROLLBACK")?; Value::Nil }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    // ===================================================================
    // Modul net (std::net, Feature `net`)
    // ===================================================================
    pub(super) fn try_net(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        if !(name.starts_with("net_")) { return Ok(None); }
        #[cfg(feature = "net")]
        { return self.try_net_impl(name, a); }
        #[allow(unreachable_code)]
        { let _ = (name, a); Ok(None) }
    }

    #[cfg(feature = "net")]
    pub(super) fn net_listener(&self, idx: i64, fn_: &str) -> R<&(std::net::TcpListener, i64)> {
        Self::handle_get(&self.tcp_listeners, idx, &fn_.to_uppercase(), "NET_LISTENER", "NET_CLOSE_LISTENER")
    }
    #[cfg(feature = "net")]
    pub(super) fn net_sock(&self, idx: i64, fn_: &str) -> R<&crate::net::NetSock> {
        Self::handle_get(&self.tcp_socks, idx, &fn_.to_uppercase(), "NET_SOCKET", "NET_CLOSE")
    }
    #[cfg(feature = "net")]
    pub(super) fn net_sock_mut(&mut self, idx: i64, fn_: &str) -> R<&mut crate::net::NetSock> {
        Self::handle_get_mut(&mut self.tcp_socks, idx, &fn_.to_uppercase(), "NET_SOCKET", "NET_CLOSE")
    }
    #[cfg(feature = "net")]
    pub(super) fn net_udp(&self, idx: i64, fn_: &str) -> R<&crate::net::UdpSock> {
        Self::handle_get(&self.udp_socks, idx, &fn_.to_uppercase(), "NET_UDP", "NET_UDP_CLOSE")
    }
    #[cfg(feature = "net")]
    pub(super) fn net_udp_mut(&mut self, idx: i64, fn_: &str) -> R<&mut crate::net::UdpSock> {
        Self::handle_get_mut(&mut self.udp_socks, idx, &fn_.to_uppercase(), "NET_UDP", "NET_UDP_CLOSE")
    }

    #[cfg(feature = "net")]
    pub(super) fn try_net_impl(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        use crate::net;
        let v = match name {
            "net_tcp_listen" => {
                let bind_addr = match a.get(1) { Some(Value::Str(s)) => s.as_ref(), _ => "" };
                let (l, port) = net::listen(a_int(a, 0, "NET_TCP_LISTEN")?, bind_addr)?;
                self.tcp_listeners.push(Some((l, port)));
                Value::Int((self.tcp_listeners.len() - 1) as i64)
            }
            "net_listener_port" => Value::Int(self.net_listener(a_int(a, 0, "NET_LISTENER_PORT")?, name)?.1),
            "net_tcp_accept" => {
                let i = a_int(a, 0, "NET_TCP_ACCEPT")?;
                let res = { let l = &self.net_listener(i, name)?.0; net::accept(l)? };
                match res {
                    Some(sock) => { self.tcp_socks.push(Some(sock)); Value::Int((self.tcp_socks.len() - 1) as i64) }
                    None => Value::Nil,
                }
            }
            "net_tcp_connect" => {
                let host = a_text(a, 0, "NET_TCP_CONNECT")?.to_string();
                let s = net::connect(&host, a_int(a, 1, "NET_TCP_CONNECT")?)?;
                self.tcp_socks.push(Some(s));
                Value::Int((self.tcp_socks.len() - 1) as i64)
            }
            "net_send" => {
                let i = a_int(a, 0, "NET_SEND")?;
                // Text oder ein BUFFER -- Bytes, die kein UTF-8 sind, liessen sich
                // sonst gar nicht verschicken.
                match a.get(1) {
                    Some(Value::Buffer(b)) => { let bytes = b.borrow().clone(); Value::Int(net::send_bytes(self.net_sock_mut(i, name)?, &bytes)?) }
                    _ => { let t = a_text(a, 1, "NET_SEND")?.to_string(); Value::Int(net::send(self.net_sock_mut(i, name)?, &t)?) }
                }
            }
            "net_recv_bytes" => {
                let i = a_int(a, 0, "NET_RECV_BYTES")?;
                let n = a_int(a, 1, "NET_RECV_BYTES")?;
                let bytes = net::recv_bytes(self.net_sock_mut(i, name)?, n)?;
                Value::Buffer(std::rc::Rc::new(std::cell::RefCell::new(bytes)))
            }
            "net_recv" => { let i = a_int(a, 0, "NET_RECV")?; let n = a_int(a, 1, "NET_RECV")?; Value::str_rc(net::recv(self.net_sock_mut(i, name)?, n)?) }
            "net_peer_addr" => Value::str_rc(&self.net_sock(a_int(a, 0, "NET_PEER_ADDR")?, name)?.peer_host),
            "net_peer_port" => Value::Int(self.net_sock(a_int(a, 0, "NET_PEER_PORT")?, name)?.peer_port),
            "net_is_connected" => Value::Bool(crate::handle::zustand(&self.tcp_socks, a_int(a, 0, "NET_IS_CONNECTED")?, "NET_IS_CONNECTED", "NET_SOCKET")?.is_some_and(net::is_connected)),
            "net_close" => { crate::handle::freigeben(&mut self.tcp_socks, a_int(a, 0, "NET_CLOSE")?, "NET_CLOSE", "NET_SOCKET")?; Value::Nil }
            "net_close_listener" => { crate::handle::freigeben(&mut self.tcp_listeners, a_int(a, 0, "NET_CLOSE_LISTENER")?, "NET_CLOSE_LISTENER", "NET_LISTENER")?; Value::Nil }
            "net_set_timeout" => { let i = a_int(a, 0, "NET_SET_TIMEOUT")?; let ms = crate::argument::a_frist_i64(a, 1, "NET_SET_TIMEOUT")?; net::set_timeout_tcp(&self.net_sock(i, name)?.stream, ms); Value::Nil }
            "net_udp_bind" => {
                let bind_addr = match a.get(1) { Some(Value::Str(s)) => s.as_ref(), _ => "" };
                let s = net::udp_bind(a_int(a, 0, "NET_UDP_BIND")?, bind_addr)?;
                self.udp_socks.push(Some(s));
                Value::Int((self.udp_socks.len() - 1) as i64)
            }
            "net_local_ip$" => {
                if !a.is_empty() { return Err(crate::vm::falsche_argumente("NET_LOCAL_IP$", a.len())); }
                Value::str_rc(net::eigene_adresse())
            }
            "net_local_ips" => {
                if !a.is_empty() { return Err(crate::vm::falsche_argumente("NET_LOCAL_IPS", a.len())); }
                crate::builtins::new_str_array(net::eigene_adressen())
            }
            "net_udp_open" => { let s = net::udp_open()?; self.udp_socks.push(Some(s)); Value::Int((self.udp_socks.len() - 1) as i64) }
            "net_udp_port" => Value::Int(self.net_udp(a_int(a, 0, "NET_UDP_PORT")?, name)?.bound_port),
            "net_udp_send" => {
                let i = a_int(a, 0, "NET_UDP_SEND")?;
                let h = a_text(a, 1, "NET_UDP_SEND")?.to_string();
                let p = a_int(a, 2, "NET_UDP_SEND")?;
                // Text oder ein BUFFER -- ein Spielstand mit Kommazahlen ist kein UTF-8.
                match a.get(3) {
                    Some(Value::Buffer(b)) => { let bytes = b.borrow().clone(); Value::Int(net::udp_send_bytes(self.net_udp(i, name)?, &h, p, &bytes)?) }
                    _ => { let t = a_text(a, 3, "NET_UDP_SEND")?.to_string(); Value::Int(net::udp_send(self.net_udp(i, name)?, &h, p, &t)?) }
                }
            }
            "net_udp_recv_bytes" => {
                let i = a_int(a, 0, "NET_UDP_RECV_BYTES")?;
                let n = a_int(a, 1, "NET_UDP_RECV_BYTES")?;
                let bytes = net::udp_recv_bytes(self.net_udp_mut(i, name)?, n, "NET_UDP_RECV_BYTES")?;
                Value::Buffer(std::rc::Rc::new(std::cell::RefCell::new(bytes)))
            }
            // Absender getrennt: "::1:5000" laesst sich nur zerlegen, wenn man
            // weiss, dass am LETZTEN Doppelpunkt geschnitten werden muss.
            "net_udp_last_host$" => Value::str_rc(&self.net_udp(a_int(a, 0, "NET_UDP_LAST_HOST$")?, name)?.last_from.0),
            "net_udp_last_port" => Value::Int(self.net_udp(a_int(a, 0, "NET_UDP_LAST_PORT")?, name)?.last_from.1),
            "net_udp_recv" => { let i = a_int(a, 0, "NET_UDP_RECV")?; let n = a_int(a, 1, "NET_UDP_RECV")?; Value::str_rc(net::udp_recv(self.net_udp_mut(i, name)?, n)?) }
            "net_udp_last_from" => {
                let s = self.net_udp(a_int(a, 0, "NET_UDP_LAST_FROM")?, name)?;
                if s.last_from.0.is_empty() { Value::str_rc("") } else { Value::str_rc(format!("{}:{}", s.last_from.0, s.last_from.1)) }
            }
            "net_udp_set_timeout" => { let i = a_int(a, 0, "NET_UDP_SET_TIMEOUT")?; let ms = crate::argument::a_frist_i64(a, 1, "NET_UDP_SET_TIMEOUT")?; net::set_timeout_udp(&self.net_udp(i, name)?.sock, ms); Value::Nil }
            "net_udp_close" => { crate::handle::freigeben(&mut self.udp_socks, a_int(a, 0, "NET_UDP_CLOSE")?, "NET_UDP_CLOSE", "NET_UDP")?; Value::Nil }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    /// Modul `geld` -- ein Betrag als eigener Wert (Weg C des Entwurfs).
    pub(super) fn try_geld(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        if !name.starts_with("geld_") { return Ok(None); }
        use crate::geld;
        // Der Betrag an Stelle i. Fehlt er, ist das ein Fehler -- bis 2026.53
        // griff `&a[0]` ins Leere, und GELD_CENT() beendete die Laufzeit
        // mit einer Panik, die kein TRY fing.
        let wert = |i: usize, fn_: &str| -> R<i64> {
            match a.get(i) {
                Some(Value::Geld(w)) => Ok(*w),
                Some(other) => Err(format!("{}: erwartet GELD, erhalten {} -- mit MONEY_NEW() \
                                      einen Betrag daraus machen", fn_, other.type_name())),
                None => Err(crate::argument::fehlt(fn_, i + 1)),
            }
        };
        let v = match name {
            "geld_neu" => {
                if a.len() != 1 { return Err(crate::vm::falsche_argumente("GELD_NEU", a.len())); }
                let w = match &a[0] {
                    Value::Str(s) => geld::aus_text(s).map_err(|e| format!("GELD_NEU: {}", e))?,
                    Value::Geld(w) => *w,
                    v if is_num(v) => geld::aus_zahl(as_f64(v)).map_err(|e| format!("GELD_NEU: {}", e))?,
                    v => return Err(format!("GELD_NEU: erwartet Text oder Zahl, erhalten {}", v.type_name())),
                };
                Value::Geld(w)
            }
            "geld_aus_cent" => { Value::Geld(a_int(a, 0, "GELD_AUS_CENT")?
                .checked_mul(100).ok_or_else(|| "GELD_AUS_CENT: Betrag zu gross".to_string())?) }
            "geld_cent" => Value::Int(geld::runden(wert(0, "GELD_CENT")?, 2) / 100),
            "geld_zahl" => Value::Float(wert(0, "GELD_ZAHL")? as f64 / geld::SKALA as f64),
            "geld_runden" => {
                let w = wert(0, "GELD_RUNDEN")?;
                let stellen = match a.get(1) {
                    None => 2,
                    Some(v) => {
                        let _ = v;
                        // Mehr als 4 Stellen haelt ein Betrag nicht.
                        crate::argument::stellen(a_int(a, 1, "GELD_RUNDEN")?, 4, "GELD_RUNDEN", "digits")? as u32
                    }
                };
                Value::Geld(geld::runden(w, stellen))
            }
            "geld_text$" => {
                let w = wert(0, "GELD_TEXT$")?;
                let symbol = match a.get(1) {
                    Some(Value::Str(s)) => s.to_string(),
                    None => "\u{20ac}".to_string(),
                    Some(v) => return Err(format!("GELD_TEXT$: das Symbol muss ein STRING sein, \
                                                   erhalten {}", v.type_name())),
                };
                Value::str_rc(geld::text(w, &symbol, 2))
            }
            "geld_teilen" => {
                let w = wert(0, "GELD_TEILEN")?;
                let n = a_int(a, 1, "GELD_TEILEN")?;
                let teile = geld::teilen(w, n)?;
                crate::builtins::new_geld_array(teile)
            }
            "geld_abs" => Value::Geld(wert(0, "GELD_ABS")?.abs()),
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    /// Modul `smtp` -- E-Mail verschicken.
    pub(super) fn try_smtp(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        if !name.starts_with("smtp_") { return Ok(None); }
        #[cfg(feature = "smtp")]
        { return self.try_smtp_impl(name, a); }
        // Ohne das Feature: kein Befehl antwortet, unknown_builtin_msg sagt es.
        #[allow(unreachable_code)]
        { let _ = a; Ok(None) }
    }

    #[cfg(feature = "smtp")]
    pub(super) fn smtp_m(&mut self, idx: i64, fn_: &str) -> R<&mut crate::smtp::Mail> {
        Self::handle_get_mut(&mut self.smtp_mail, idx, &fn_.to_uppercase(),
                             "SMTP", "SMTP_CLOSE")
    }

    /// Adresse plus optionaler Anzeigename -- dieselbe Form bei FROM/TO/CC.
    #[cfg(feature = "smtp")]
    pub(super) fn smtp_wer(a: &[Value], fn_: &str) -> R<(String, String)> {
        let adresse = a_text(a, 1, fn_)?.trim().to_string();
        crate::smtp::pruefe_adresse(&adresse, fn_).map_err(|e| format!("{}: {}", fn_, e))?;
        let name = match a.get(2) {
            Some(Value::Str(s)) => s.to_string(),
            None => String::new(),
            Some(_) => return Err(format!("{}: der Anzeigename muss ein STRING sein", fn_)),
        };
        crate::smtp::pruefe_kopfwert(&name, &format!("{}: der Anzeigename", fn_))?;
        Ok((adresse, name))
    }

    #[cfg(feature = "smtp")]
    pub(super) fn try_smtp_impl(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        use crate::smtp::{self, Sicherheit};
        let v = match name {
            "smtp_new" => {
                self.smtp_mail.push(Some(smtp::Mail::neu()));
                Value::Int((self.smtp_mail.len() - 1) as i64)
            }
            "smtp_server" => {
                let i = a_int(a, 0, "SMTP_SERVER")?;
                let host = a_text(a, 1, "SMTP_SERVER")?.trim().to_string();
                let port = a_int(a, 2, "SMTP_SERVER")?;
                crate::argument::port(port, "SMTP_SERVER", false)?;
                let sicher = match a.get(3) {
                    Some(Value::Str(s)) => Sicherheit::aus_name(s)
                        .map_err(|e| format!("SMTP_SERVER: {}", e))?,
                    None => Sicherheit::aus_port(port as u16),
                    Some(_) => return Err("SMTP_SERVER: die Sicherheit muss ein STRING sein \
                                           (\"starttls\", \"tls\", \"keine\")".into()),
                };
                let m = self.smtp_m(i, name)?;
                m.host = host;
                m.port = port as u16;
                m.sicherheit = sicher;
                Value::Nil
            }
            "smtp_login" => {
                let i = a_int(a, 0, "SMTP_LOGIN")?;
                let b = a_text(a, 1, "SMTP_LOGIN")?.to_string();
                let k = a_text(a, 2, "SMTP_LOGIN")?.to_string();
                let m = self.smtp_m(i, name)?;
                m.benutzer = b;
                m.kennwort = k;
                Value::Nil
            }
            "smtp_from" => {
                let i = a_int(a, 0, "SMTP_FROM")?;
                let wer = Self::smtp_wer(a, "SMTP_FROM")?;
                self.smtp_m(i, name)?.von = wer;
                Value::Nil
            }
            "smtp_to" => {
                let i = a_int(a, 0, "SMTP_TO")?;
                let wer = Self::smtp_wer(a, "SMTP_TO")?;
                self.smtp_m(i, name)?.an.push(wer);
                Value::Nil
            }
            "smtp_cc" => {
                let i = a_int(a, 0, "SMTP_CC")?;
                let wer = Self::smtp_wer(a, "SMTP_CC")?;
                self.smtp_m(i, name)?.cc.push(wer);
                Value::Nil
            }
            "smtp_bcc" => {
                let i = a_int(a, 0, "SMTP_BCC")?;
                let adresse = a_text(a, 1, "SMTP_BCC")?.trim().to_string();
                smtp::pruefe_adresse(&adresse, "SMTP_BCC").map_err(|e| format!("SMTP_BCC: {}", e))?;
                self.smtp_m(i, name)?.bcc.push(adresse);
                Value::Nil
            }
            "smtp_subject" => {
                let i = a_int(a, 0, "SMTP_SUBJECT")?;
                let s = a_text(a, 1, "SMTP_SUBJECT")?.to_string();
                smtp::pruefe_kopfwert(&s, "SMTP_SUBJECT: der Betreff")?;
                self.smtp_m(i, name)?.betreff = s;
                Value::Nil
            }
            "smtp_text" => {
                let i = a_int(a, 0, "SMTP_TEXT")?;
                let s = a_text(a, 1, "SMTP_TEXT")?.to_string();
                self.smtp_m(i, name)?.text = s;
                Value::Nil
            }
            "smtp_html" => {
                let i = a_int(a, 0, "SMTP_HTML")?;
                let s = a_text(a, 1, "SMTP_HTML")?.to_string();
                self.smtp_m(i, name)?.html = s;
                Value::Nil
            }
            "smtp_attach" => {
                let i = a_int(a, 0, "SMTP_ATTACH")?;
                let pfad = a_text(a, 1, "SMTP_ATTACH")?.to_string();
                let daten = crate::builtins::datei_lesen(&pfad, "SMTP_ATTACH")?;
                let anzeige = match a.get(2) {
                    Some(Value::Str(s)) => s.to_string(),
                    None => std::path::Path::new(&pfad).file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| pfad.clone()),
                    Some(_) => return Err("SMTP_ATTACH: der Anzeigename muss ein STRING sein".into()),
                };
                smtp::pruefe_kopfwert(&anzeige, "SMTP_ATTACH: der Dateiname")?;
                if anzeige.contains('"') {
                    return Err("SMTP_ATTACH: ein Anfuehrungszeichen im Dateinamen wuerde \
                                die Kopfzeile zerreissen".into());
                }
                // Die Art wird an der Endung erkannt -- dieselbe Tabelle, die
                // auch der Webserver benutzt, damit es nur EINE gibt.
                let typ = crate::httpd::typ_aus_endung(&pfad).to_string();
                self.smtp_m(i, name)?.anhaenge.push(smtp::Anhang { name: anzeige, typ, daten });
                Value::Nil
            }
            "smtp_timeout" => {
                let i = a_int(a, 0, "SMTP_TIMEOUT")?;
                let ms = crate::argument::a_frist(a, 1, "SMTP_TIMEOUT", false)?;
                self.smtp_m(i, name)?.frist_ms = ms;
                Value::Nil
            }
            "smtp_message$" => {
                let i = a_int(a, 0, "SMTP_MESSAGE$")?;
                let (datum, zufall) = (smtp::rfc_datum(smtp::jetzt_utc()), smtp::zufallszahl());
                let m = self.smtp_m(i, name)?;
                let n = smtp::nachricht(m, &datum, zufall)
                    .map_err(|e| format!("SMTP_MESSAGE$: {}", e))?;
                Value::str_rc(&n)
            }
            "smtp_send" => {
                let i = a_int(a, 0, "SMTP_SEND")?;
                let (datum, zufall) = (smtp::rfc_datum(smtp::jetzt_utc()), smtp::zufallszahl());
                let m = self.smtp_m(i, name)?;
                let n = smtp::nachricht(m, &datum, zufall)
                    .map_err(|e| format!("SMTP_SEND: {}", e))?;
                smtp::senden(m, &n)?;
                Value::Nil
            }
            "smtp_close" => {
                crate::handle::freigeben(&mut self.smtp_mail, a_int(a, 0, "SMTP_CLOSE")?, "SMTP_CLOSE", "SMTP")?;
                Value::Nil
            }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    /// Modul `xlsx` -- Auswertungen als Excel-Mappe.
    pub(super) fn try_xlsx(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        if !name.starts_with("xlsx_") { return Ok(None); }
        use crate::xlsx::{self, Wert};
        let v = match name {
            "xlsx_new" => {
                let blatt = match a.first() { Some(Value::Str(s)) => s.to_string(), _ => "Tabelle1".to_string() };
                let m = xlsx::Mappe::neu(&blatt).map_err(|e| format!("XLSX_NEW: {}", e))?;
                self.xlsx_mappe.push(Some(m));
                Value::Int((self.xlsx_mappe.len() - 1) as i64)
            }
            "xlsx_sheet" => {
                let i = a_int(a, 0, "XLSX_SHEET")?;
                let n = a_text(a, 1, "XLSX_SHEET")?.to_string();
                self.xlsx_m(i, name)?.blatt_dazu(&n).map_err(|e| format!("XLSX_SHEET: {}", e))?;
                Value::Nil
            }
            "xlsx_sheet_count" => { let i = a_int(a, 0, "XLSX_SHEET_COUNT")?; Value::Int(self.xlsx_m(i, name)?.blaetter.len() as i64) }
            "xlsx_set" => {
                let (i, z, s) = Self::xlsx_zelle(a, "XLSX_SET")?;
                let t = a_text(a, 3, "XLSX_SET")?.to_string();
                self.xlsx_m(i, name)?.setze(z, s, Wert::Text(t));
                Value::Nil
            }
            "xlsx_set_num" => {
                let (i, z, s) = Self::xlsx_zelle(a, "XLSX_SET_NUM")?;
                let n = a_num(a, 3, "XLSX_SET_NUM")?;
                self.xlsx_m(i, name)?.setze(z, s, Wert::Zahl(n));
                Value::Nil
            }
            "xlsx_set_date" => {
                let (i, z, s) = Self::xlsx_zelle(a, "XLSX_SET_DATE")?;
                // Sekunden wie im Modul `zeit` -- so passt FILETIME und
                // ZEIT_JETZT ohne Umrechnung hinein.
                let sek = a_int(a, 3, "XLSX_SET_DATE")?;
                let muster = match a.get(4) { Some(Value::Str(s)) => s.to_string(),
                                              _ => "DD.MM.YYYY".to_string() };
                let m = self.xlsx_m(i, name)?;
                m.setze(z, s, Wert::Zahl(xlsx::zeit_zu_excel(sek)));
                // Ohne Format staende in der Zelle die nackte Tageszahl --
                // ein Datum ist in Excel eine Zahl MIT Formatierung.
                m.setze_format(z, s, &muster);
                Value::Nil
            }
            "xlsx_bold" => {
                let (i, z, s) = Self::xlsx_zelle(a, "XLSX_BOLD")?;
                let an = crate::argument::a_schalter_oder(a, 3, true, "XLSX_BOLD")?;
                self.xlsx_m(i, name)?.setze_fett(z, s, an);
                Value::Nil
            }
            "xlsx_bold_row" => {
                let i = a_int(a, 0, "XLSX_BOLD_ROW")?;
                let z = Self::xlsx_index(a, 1, "XLSX_BOLD_ROW", "Zeile")?;
                let an = crate::argument::a_schalter_oder(a, 2, true, "XLSX_BOLD_ROW")?;
                self.xlsx_m(i, name)?.setze_zeile_fett(z, an);
                Value::Nil
            }
            "xlsx_format" => {
                let (i, z, s) = Self::xlsx_zelle(a, "XLSX_FORMAT")?;
                let f = a_text(a, 3, "XLSX_FORMAT")?.to_string();
                self.xlsx_m(i, name)?.setze_format(z, s, &f);
                Value::Nil
            }
            "xlsx_col_width" => {
                let i = a_int(a, 0, "XLSX_COL_WIDTH")?;
                let s = Self::xlsx_index(a, 1, "XLSX_COL_WIDTH", "Spalte")?;
                let w = a_num(a, 2, "XLSX_COL_WIDTH")?;
                self.xlsx_m(i, name)?.setze_breite(s, w.max(0.0));
                Value::Nil
            }
            "xlsx_save" => {
                let i = a_int(a, 0, "XLSX_SAVE")?;
                let pfad = a_text(a, 1, "XLSX_SAVE")?.to_string();
                let teile = crate::xlsx::teile(self.xlsx_m(i, name)?);
                crate::zipdatei::packe_daten(std::path::Path::new(&pfad), &teile)
                    .map_err(|e| format!("XLSX_SAVE: {}", e))?;
                Value::Nil
            }
            "xlsx_close" => {
                crate::handle::freigeben(&mut self.xlsx_mappe, a_int(a, 0, "XLSX_CLOSE")?, "XLSX_CLOSE", "XLSX")?;
                Value::Nil
            }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    pub(super) fn xlsx_m(&mut self, idx: i64, fn_: &str) -> R<&mut crate::xlsx::Mappe> {
        Self::handle_get_mut(&mut self.xlsx_mappe, idx, &fn_.to_uppercase(), "XLSX", "XLSX_CLOSE")
    }

    /// Zeile und Spalte einer Zelle -- beide 0-basiert wie ueberall in der
    /// Sprache, auch wenn Excel selbst bei 1 (und bei "A") anfaengt.
    pub(super) fn xlsx_zelle(a: &[Value], fn_: &str) -> R<(i64, u32, u32)> {
        Ok((a_int(a, 0, fn_)?,
            Self::xlsx_index(a, 1, fn_, "Zeile")?,
            Self::xlsx_index(a, 2, fn_, "Spalte")?))
    }

    pub(super) fn xlsx_index(a: &[Value], i: usize, fn_: &str, was: &str) -> R<u32> {
        let n = a_int(a, i, fn_)?;
        if n < 0 { return Err(format!("{}: {} {} ist negativ", fn_, was, n)); }
        // Excels eigene Grenzen: 1 048 576 Zeilen, 16 384 Spalten.
        let grenze = if was == "Zeile" { 1_048_575 } else { 16_383 };
        if n > grenze {
            return Err(format!("{}: {} {} liegt jenseits dessen, was Excel kann (bis {})",
                               fn_, was, n, grenze));
        }
        Ok(n as u32)
    }

    /// Modul `pdf` -- druckfertige Seiten schreiben.
    ///
    /// In vm.rs, weil ein offenes Dokument VM-Zustand ist (wie die
    /// Webserver daneben).
    pub(super) fn try_pdf(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        if !name.starts_with("pdf_") { return Ok(None); }
        #[cfg(feature = "pdf")]
        { return self.try_pdf_impl(name, a); }
        // Ohne das Feature: kein Befehl antwortet, unknown_builtin_msg sagt es.
        #[allow(unreachable_code)]
        { let _ = a; Ok(None) }
    }

    #[cfg(feature = "pdf")]
    pub(super) fn try_pdf_impl(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        use crate::pdf;
        let v = match name {
            "pdf_new" => {
                let art = match a.first() { Some(Value::Str(s)) => s.to_string(), _ => "a4".to_string() };
                let quer = match a.get(1) {
                    None => false,
                    // argument::FORMATE: Leerraum und Gross/klein zaehlen
                    // nicht, die Meldung nennt beide Sprachen (Bericht 3, E3).
                    Some(Value::Str(s)) => crate::argument::optionswort("PDF_NEW", "Format", s, crate::argument::FORMATE)? == "landscape",
                    Some(_) => return Err("PDF_NEW: 2. Argument ist \"hoch\" oder \"quer\"".to_string()),
                };
                let art = art.trim().to_lowercase();
                let (b, h) = pdf::seitenmass(&art, quer).ok_or_else(|| format!(
                    "PDF_NEW: Seitengroesse '{}' kenne ich nicht -- a0 bis a6, letter, legal oder ein Mass in mm wie 125x190", art))?;
                if !pdf::SEITE_MM.contains(&b) || !pdf::SEITE_MM.contains(&h) {
                    return Err(format!("PDF_NEW: Seitengroesse '{}' geht nicht -- Breite und Hoehe duerfen 1 bis 5080 mm sein", art));
                }
                self.pdf_dok.push(Some(pdf::Dokument::neu(b, h)));
                Value::Int((self.pdf_dok.len() - 1) as i64)
            }
            "pdf_page" => { let i = a_int(a, 0, "PDF_PAGE")?; self.pdf_d(i, name)?.seite_beginnen(); Value::Nil }
            "pdf_page_count" => { let i = a_int(a, 0, "PDF_PAGE_COUNT")?; Value::Int(self.pdf_d(i, name)?.seiten.len() as i64) }
            "pdf_page_width" => { let i = a_int(a, 0, "PDF_PAGE_WIDTH")?; Value::Float(self.pdf_d(i, name)?.breite_mm) }
            "pdf_page_height" => { let i = a_int(a, 0, "PDF_PAGE_HEIGHT")?; Value::Float(self.pdf_d(i, name)?.hoehe_mm) }
            "pdf_title" => {
                let i = a_int(a, 0, "PDF_TITLE")?;
                let t = a_text(a, 1, "PDF_TITLE")?.to_string();
                self.pdf_d(i, name)?.titel = t; Value::Nil
            }
            "pdf_font" => {
                let i = a_int(a, 0, "PDF_FONT")?;
                let name = a_text(a, 1, "PDF_FONT")?.to_string();
                let gr = a_num(a, 2, "PDF_FONT")?;
                let d = self.pdf_d(i, "pdf_font")?;
                let idx = d.schrift_suchen(&name).map_err(|e| format!("PDF_FONT: {}", e))?;
                if gr <= 0.0 { return Err(format!("PDF_FONT: Schriftgroesse {} ist nicht positiv", gr)); }
                d.setze_schrift(idx, gr);
                Value::Nil
            }
            // PDF_FONT_LOAD(p, pfad$, name$): eine eigene TrueType-/OpenType-
            // Schrift, danach unter `name` fuer PDF_FONT da.
            "pdf_font_load" => {
                let i = a_int(a, 0, "PDF_FONT_LOAD")?;
                let pfad = a_text(a, 1, "PDF_FONT_LOAD")?.to_string();
                let name = a_text(a, 2, "PDF_FONT_LOAD")?.to_string();
                let daten = crate::builtins::datei_lesen(&pfad, "PDF_FONT_LOAD")?;
                self.pdf_d(i, "pdf_font_load")?.schrift_laden(&name, daten)
                    .map_err(|e| format!("PDF_FONT_LOAD: {}", e))?;
                Value::Nil
            }
            "pdf_color" => {
                let i = a_int(a, 0, "PDF_COLOR")?;
                let c = a_int(a, 1, "PDF_COLOR")?;
                // Wie ueberall in Drachenhauch: 0xRRGGBB. Eine Farbe mit
                // Deckkraft ist ein Fehler -- bis 2026.54 fiel sie still weg
                // (Bericht 2, B6); die Deckkraft setzt PDF_OPACITY.
                let al = (c >> 24) & 0xFF;
                if !(0..=0xFFFF_FFFF).contains(&c) || (al != 0 && al != 0xFF) {
                    return Err(format!("PDF_COLOR: erwartet eine Farbe ohne Deckkraft (0..&HFFFFFF), erhalten &H{:X} -- die Deckkraft setzt PDF_OPACITY", c));
                }
                let (r, g, b) = (((c >> 16) & 255) as f64 / 255.0,
                                 ((c >> 8) & 255) as f64 / 255.0,
                                 (c & 255) as f64 / 255.0);
                self.pdf_d(i, name)?.setze_farbe(r, g, b);
                Value::Nil
            }
            "pdf_line_width" => {
                let i = a_int(a, 0, "PDF_LINE_WIDTH")?;
                let mm = a_num(a, 1, "PDF_LINE_WIDTH")?;
                self.pdf_d(i, name)?.setze_strich(mm.max(0.0));
                Value::Nil
            }
            // PDF_TEXT(p, x, y, text$ [, winkel]) -- der Winkel in Grad gegen
            // den Uhrzeigersinn, gedreht um (x, y). Fuer Wasserzeichen und
            // senkrechte Achsenbeschriftungen (Glutfaden, 2026-10-16).
            "pdf_text" => {
                if a.len() != 4 && a.len() != 5 {
                    return Err(format!("PDF_TEXT: erwartet 4 bis 5 Argumente, erhalten {}", a.len()));
                }
                let i = a_int(a, 0, "PDF_TEXT")?;
                let (x, y) = (a_num(a, 1, "PDF_TEXT")?, a_num(a, 2, "PDF_TEXT")?);
                let t = a_text(a, 3, "PDF_TEXT")?.to_string();
                let w = if a.len() > 4 { a_num(a, 4, "PDF_TEXT")? } else { 0.0 };
                self.pdf_d(i, name)?.text(x, y, &t, w).map_err(|e| format!("PDF_TEXT: {}", e))?;
                Value::Nil
            }
            // PDF_OPACITY(p, deckkraft) -- 0..1 fuer alles, was danach kommt;
            // PDF_GET_OPACITY liest sie zurueck.
            "pdf_opacity" => {
                let i = a_int(a, 0, "PDF_OPACITY")?;
                let d = a_num(a, 1, "PDF_OPACITY")?;
                self.pdf_d(i, name)?.setze_deckkraft(d).map_err(|e| format!("PDF_OPACITY: {}", e))?;
                Value::Nil
            }
            "pdf_get_opacity" => { let i = a_int(a, 0, "PDF_GET_OPACITY")?; Value::Float(self.pdf_d(i, name)?.deckkraft()) }
            // PDF_DASH(p, strich_mm [, luecke_mm]) -- gestrichelt fuer alle
            // folgenden Linien und Umrisse; ohne Luecke so lang wie der
            // Strich, PDF_DASH(p, 0) zieht wieder durch (Glutfaden Stufe 7:
            // die Spruenge im Stickpfad).
            "pdf_dash" => {
                if a.len() != 2 && a.len() != 3 {
                    return Err(format!("PDF_DASH: erwartet 2 bis 3 Argumente, erhalten {}", a.len()));
                }
                let i = a_int(a, 0, "PDF_DASH")?;
                let an = a_num(a, 1, "PDF_DASH")?;
                let aus = if a.len() > 2 { a_num(a, 2, "PDF_DASH")? } else { an };
                self.pdf_d(i, name)?.setze_strichel(an, aus).map_err(|e| format!("PDF_DASH: {}", e))?;
                Value::Nil
            }
            "pdf_circle" | "pdf_circle_fill" => {
                let fn_ = if name == "pdf_circle" { "PDF_CIRCLE" } else { "PDF_CIRCLE_FILL" };
                let i = a_int(a, 0, fn_)?;
                let (x, y, r) = (a_num(a, 1, fn_)?, a_num(a, 2, fn_)?, a_num(a, 3, fn_)?);
                self.pdf_d(i, name)?.kreis(x, y, r, name == "pdf_circle_fill").map_err(|e| format!("{}: {}", fn_, e))?;
                Value::Nil
            }
            // PDF_POLYGON(p, xs, ys) -- ein geschlossener Zug; die Felder
            // muessen gleich lang sein.
            "pdf_polygon" | "pdf_polygon_fill" => {
                let fn_ = if name == "pdf_polygon" { "PDF_POLYGON" } else { "PDF_POLYGON_FILL" };
                let i = a_int(a, 0, fn_)?;
                let xs = gfloats(a, 1, fn_)?;
                let ys = gfloats(a, 2, fn_)?;
                if xs.len() != ys.len() {
                    return Err(format!("{}: xs und ys muessen gleich lang sein ({} gegen {})", fn_, xs.len(), ys.len()));
                }
                let pkt: Vec<(f64, f64)> = xs.into_iter().zip(ys).collect();
                self.pdf_d(i, name)?.vieleck(pkt, name == "pdf_polygon_fill").map_err(|e| format!("{}: {}", fn_, e))?;
                Value::Nil
            }
            "pdf_text_width" => {
                let i = a_int(a, 0, "PDF_TEXT_WIDTH")?;
                let t = a_text(a, 1, "PDF_TEXT_WIDTH")?.to_string();
                Value::Float(self.pdf_d(i, name)?.textbreite(&t).map_err(|e| format!("PDF_TEXT_WIDTH: {}", e))?)
            }
            "pdf_line" => {
                let i = a_int(a, 0, "PDF_LINE")?;
                let (x1, y1) = (a_num(a, 1, "PDF_LINE")?, a_num(a, 2, "PDF_LINE")?);
                let (x2, y2) = (a_num(a, 3, "PDF_LINE")?, a_num(a, 4, "PDF_LINE")?);
                self.pdf_d(i, name)?.linie(x1, y1, x2, y2);
                Value::Nil
            }
            "pdf_rect" | "pdf_rect_fill" => {
                let fn_ = if name == "pdf_rect" { "PDF_RECT" } else { "PDF_RECT_FILL" };
                let i = a_int(a, 0, fn_)?;
                let (x, y) = (a_num(a, 1, fn_)?, a_num(a, 2, fn_)?);
                let (b, h) = (a_num(a, 3, fn_)?, a_num(a, 4, fn_)?);
                self.pdf_d(i, name)?.rechteck(x, y, b, h, name == "pdf_rect_fill");
                Value::Nil
            }
            // PDF_IMAGE(pdf, bild, x, y, b [, h]) -- ein IMAGE (LOADIMAGE,
            // RENDERTARGET_IMAGE, IMAGE_NEW ...) in die Seite setzen. Bis 2026.30
            // kannte das pdf-Modul nur Text, Linien und Rechtecke; ein Bericht
            // musste seine Diagramme Strich fuer Strich nachmalen
            // (Messdaten-Runde, 2026-10-13).
            "pdf_image" => {
                if a.len() != 5 && a.len() != 6 {
                    return Err(format!("PDF_IMAGE: erwartet 5 bis 6 Argumente, erhalten {}", a.len()));
                }
                let i = a_int(a, 0, "PDF_IMAGE")?;
                let bild = a_int(a, 1, "PDF_IMAGE")?;
                let (x, y, b) = (a_num(a, 2, "PDF_IMAGE")?, a_num(a, 3, "PDF_IMAGE")?, a_num(a, 4, "PDF_IMAGE")?);
                let h = if a.len() > 5 { a_num(a, 5, "PDF_IMAGE")? } else { 0.0 };
                #[cfg(feature = "graphics")]
                {
                    // Ohne OpenGL liegen die Bilder im Bildlager (bildlager.rs).
                    let (px, pw, ph) = match (self.gfx.as_ref(), self.bilder_ohne_gl.as_mut()) {
                        (Some(g), _) => g.image_rgba(bild, "PDF_IMAGE")?,
                        (None, Some(l)) => crate::graphics::bild_rgba(l.kopie(bild, "PDF_IMAGE")?, "PDF_IMAGE")?,
                        (None, None) => return Err("PDF_IMAGE: kein Bild geladen -- ein Bild kommt aus LOADIMAGE, IMAGE_NEW oder RENDERTARGET_IMAGE".into()),
                    };
                    self.pdf_d(i, name)?.bild(x, y, b, h, px, pw, ph).map_err(|e| format!("PDF_IMAGE: {}", e))?;
                    Value::Nil
                }
                #[cfg(not(feature = "graphics"))]
                { let _ = (i, bild, x, y, b, h); return Err(crate::bau::fehlt_meldung("pdf_image", "graphics")); }
            }
            "pdf_save" => {
                let i = a_int(a, 0, "PDF_SAVE")?;
                let pfad = a_text(a, 1, "PDF_SAVE")?.to_string();
                let bytes = self.pdf_d(i, name)?.bauen().map_err(|e| format!("PDF_SAVE: {}", e))?;
                std::fs::write(&pfad, &bytes)
                    .map_err(|e| format!("PDF_SAVE: {}: {}", pfad, e))?;
                Value::Nil
            }
            // Drucken (docs/intern/entwurf-drucken.md, Weg C): dieselbe Seite auf den
            // Drucker -- GDI unter Windows, lp unter Unix. `zieldatei` fuer
            // Drucker, die in eine Datei schreiben (Microsoft Print to PDF).
            "pdf_print" => {
                let i = a_int(a, 0, "PDF_PRINT")?;
                let drucker = if a.len() > 1 { a_text(a, 1, "PDF_PRINT")?.to_string() } else { String::new() };
                let kopien = if a.len() > 2 { a_int(a, 2, "PDF_PRINT")? } else { 1 };
                let ziel = if a.len() > 3 { a_text(a, 3, "PDF_PRINT")?.to_string() } else { String::new() };
                if a.len() > 4 { return Err(format!("PDF_PRINT: erwartet 1 bis 4 Argumente, erhalten {}", a.len())); }
                let doc = self.pdf_d(i, name)?;
                crate::drucken::drucken(doc, &drucker, kopien, &ziel)?;
                Value::Nil
            }
            // PDF_PREVIEW(p, seite[, breite_px]) -> IMAGE: die Seite als Bild.
            "pdf_preview" => {
                let i = a_int(a, 0, "PDF_PREVIEW")?;
                let seite = a_int(a, 1, "PDF_PREVIEW")?;
                let breite = if a.len() > 2 { a_int(a, 2, "PDF_PREVIEW")? as i32 } else { 600 };
                let (ops, b_mm, h_mm, schriften) = {
                    let doc = self.pdf_d(i, name)?;
                    let n = doc.seiten.len() as i64;
                    if seite < 1 || seite > n {
                        return Err(format!("PDF_PREVIEW: Seite {} gibt es nicht (1..{})", seite, n));
                    }
                    let sz = &doc.seiten[(seite - 1) as usize];
                    // Die Schriften, die auf der Seite vorkommen -- je Nummer.
                    let mut schriften: Vec<Option<(String, crate::pdf::SchriftDaten)>> = Vec::new();
                    for op in &sz.ops {
                        if let crate::pdf::Op::Text { schrift, .. } = op {
                            while schriften.len() <= *schrift { schriften.push(None); }
                            if schriften[*schrift].is_none() { schriften[*schrift] = doc.schrift_quelle(*schrift); }
                        }
                    }
                    (sz.ops.clone(), sz.breite_mm, sz.hoehe_mm, schriften)
                };
                #[cfg(feature = "graphics")]
                {
                    // Ohne SCREEN ein verstecktes Fenster, wie bei LOADIMAGE:
                    // ein Programm mit einer anderen Oberflaeche (gtk) hat keins.
                    // Geht auch das nicht (kein OpenGL), rechnet das Bildlager
                    // die Seite ohne Grafik.
                    if let Some(lager) = self.bilder_wecken("PDF_PREVIEW") {
                        Value::Int(lager.pdf_vorschau(&ops, b_mm, h_mm, breite, &schriften))
                    } else {
                        let g = self.gfx.as_mut().expect("bilder_wecken legt es an");
                        Value::Int(g.pdf_vorschau(&ops, b_mm, h_mm, breite, &schriften)?)
                    }
                }
                #[cfg(not(feature = "graphics"))]
                { let _ = (ops, b_mm, h_mm, breite, schriften); return Err(crate::bau::fehlt_meldung("pdf_preview", "graphics")); }
            }
            "pdf_close" => {
                crate::handle::freigeben(&mut self.pdf_dok, a_int(a, 0, "PDF_CLOSE")?, "PDF_CLOSE", "PDF")?;
                Value::Nil
            }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    #[cfg(feature = "pdf")]
    pub(super) fn pdf_d(&mut self, idx: i64, fn_: &str) -> R<&mut crate::pdf::Dokument> {
        Self::handle_get_mut(&mut self.pdf_dok, idx, &fn_.to_uppercase(), "PDF", "PDF_CLOSE")
    }

    /// Modul `httpd` -- ein kleiner Webserver im Takt der Hauptschleife.
    ///
    /// Steht in vm.rs und nicht in builtins.rs, weil die laufenden Server
    /// VM-Zustand sind (wie die MQTT-Verbindungen daneben).
    pub(super) fn try_httpd(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        if !name.starts_with("httpd_") { return Ok(None); }
        #[cfg(feature = "net")]
        { return self.try_httpd_impl(name, a); }
        // Ohne das Feature: kein Befehl antwortet, unknown_builtin_msg sagt es.
        // (Bis 2026.53 ein eigener Satz, den `dhrt --fehlende` nicht kannte --
        // der schlanke Export gab ein httpd-Programm in die Mini-Laufzeit.)
        #[allow(unreachable_code)]
        { let _ = (name, a); Ok(None) }
    }

    #[cfg(feature = "net")]
    pub(super) fn httpd_srv(&mut self, idx: i64, fn_: &str) -> R<&mut crate::httpd::Server> {
        Self::handle_get_mut(&mut self.httpd_server, idx, &fn_.to_uppercase(),
                             "HTTPD", "HTTPD_STOP")
    }

    #[cfg(feature = "net")]
    pub(super) fn try_httpd_impl(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        use crate::httpd;
        let v = match name {
            "httpd_start" => {
                let port = a_int(a, 0, "HTTPD_START")?;
                let bind = match a.get(1) { Some(Value::Str(s)) => s.to_string(), _ => String::new() };
                let s = httpd::starten(port, &bind)?;
                self.httpd_server.push(Some(s));
                Value::Int((self.httpd_server.len() - 1) as i64)
            }
            "httpd_stop" => {
                crate::handle::freigeben(&mut self.httpd_server, a_int(a, 0, "HTTPD_STOP")?, "HTTPD_STOP", "HTTPD")?;
                Value::Nil
            }
            "httpd_port" => { let i = a_int(a, 0, "HTTPD_PORT")?; Value::Int(self.httpd_srv(i, name)?.port) }
            "httpd_set_header" => {
                let i = a_int(a, 0, "HTTPD_SET_HEADER")?;
                let n = a_text(a, 1, "HTTPD_SET_HEADER")?.to_string();
                let w = a_text(a, 2, "HTTPD_SET_HEADER")?.to_string();
                httpd::kopfzeile_setzen(self.httpd_srv(i, name)?, &n, &w)?;
                Value::Nil
            }
            "httpd_accept" => {
                let i = a_int(a, 0, "HTTPD_ACCEPT")?;
                Value::Bool(httpd::annehmen(self.httpd_srv(i, name)?)?)
            }
            "httpd_method$" => {
                let i = a_int(a, 0, "HTTPD_METHOD$")?;
                Value::str_rc(&Self::httpd_anfrage(self.httpd_srv(i, name)?, "HTTPD_METHOD$")?.methode.clone())
            }
            "httpd_path$" => {
                let i = a_int(a, 0, "HTTPD_PATH$")?;
                Value::str_rc(&Self::httpd_anfrage(self.httpd_srv(i, name)?, "HTTPD_PATH$")?.pfad.clone())
            }
            // Der Rumpf, wie er kam (HTTPD_BODY$ dekodiert UTF-8 und ersetzt
            // Unlesbares).
            "httpd_body_bytes" => {
                let i = a_int(a, 0, "HTTPD_BODY_BYTES")?;
                let r = Self::httpd_anfrage(self.httpd_srv(i, name)?, "HTTPD_BODY_BYTES")?;
                crate::argument::buffer_wert(r.rumpf.clone())
            }
            "httpd_body$" => {
                let i = a_int(a, 0, "HTTPD_BODY$")?;
                let r = Self::httpd_anfrage(self.httpd_srv(i, name)?, "HTTPD_BODY$")?;
                Value::str_rc(String::from_utf8_lossy(&r.rumpf).into_owned())
            }
            "httpd_query$" => {
                let i = a_int(a, 0, "HTTPD_QUERY$")?;
                let k = a_text(a, 1, "HTTPD_QUERY$")?.to_lowercase();
                let r = Self::httpd_anfrage(self.httpd_srv(i, name)?, "HTTPD_QUERY$")?;
                // Nicht vorhanden -> Leerstring, kein Fehler: was in einer
                // Adresse steht, ist Benutzereingabe (wie ARG$).
                Value::str_rc(r.abfrage.iter().find(|(n, _)| n.to_lowercase() == k)
                               .map(|(_, v)| v.as_str()).unwrap_or(""))
            }
            "httpd_header$" => {
                let i = a_int(a, 0, "HTTPD_HEADER$")?;
                let k = a_text(a, 1, "HTTPD_HEADER$")?.to_lowercase();
                let r = Self::httpd_anfrage(self.httpd_srv(i, name)?, "HTTPD_HEADER$")?;
                Value::str_rc(r.kopfzeilen.iter().find(|(n, _)| *n == k)
                               .map(|(_, v)| v.as_str()).unwrap_or(""))
            }
            "httpd_send" => {
                let i = a_int(a, 0, "HTTPD_SEND")?;
                let code = a_int(a, 1, "HTTPD_SEND")?;
                let typ = a_text(a, 2, "HTTPD_SEND")?.to_string();
                // Der Rumpf als Text oder BUFFER (Bilder, Downloads; bis 2026.53
                // nur Text).
                let inhalt: Vec<u8> = match a.get(3) {
                    Some(Value::Buffer(b)) => b.borrow().clone(),
                    _ => a_text(a, 3, "HTTPD_SEND")?.as_bytes().to_vec(),
                };
                httpd::antworten(self.httpd_srv(i, name)?, code, &typ, &inhalt)?;
                Value::Nil
            }
            "httpd_send_file" => {
                let i = a_int(a, 0, "HTTPD_SEND_FILE")?;
                let code = a_int(a, 1, "HTTPD_SEND_FILE")?;
                let pfad = a_text(a, 2, "HTTPD_SEND_FILE")?.to_string();
                let inhalt = crate::builtins::datei_lesen(&pfad, "HTTPD_SEND_FILE")?;
                let typ = httpd::typ_aus_endung(&pfad);
                httpd::antworten(self.httpd_srv(i, name)?, code, typ, &inhalt)?;
                Value::Nil
            }
            "httpd_send_dir" => {
                // Der SICHERE Weg, Dateien auszuliefern: der angefragte Pfad
                // wird selbst im Ordner aufgeloest, samt Pruefung gegen
                // `..`. Die naheliegende Handarbeit
                // (`HTTPD_SEND_FILE(s, 200, "web" + HTTPD_PATH$(s))`) laesst
                // sich mit `/../../geheim` aus dem Ordner herausfuehren --
                // dieselbe Lehre wie bei der Zip-Slip-Pruefung.
                let i = a_int(a, 0, "HTTPD_SEND_DIR")?;
                let ordner = a_text(a, 1, "HTTPD_SEND_DIR")?.to_string();
                let start = match a.get(2) { Some(Value::Str(s)) => s.to_string(), _ => "index.html".to_string() };
                let pfad = Self::httpd_anfrage(self.httpd_srv(i, name)?, "HTTPD_SEND_DIR")?.pfad.clone();
                let wurzel = std::path::Path::new(&ordner);
                let ziel = match httpd::sicher_verbinden(wurzel, &pfad) {
                    Some(z) => if z.is_dir() { z.join(&start) } else { z },
                    None => {
                        httpd::antworten(self.httpd_srv(i, name)?, 403, "text/plain; charset=utf-8",
                                         b"403 -- Pfad nicht erlaubt")?;
                        return Ok(Some(Value::Bool(false)));
                    }
                };
                match std::fs::read(&ziel) {
                    Ok(inhalt) => {
                        let typ = httpd::typ_aus_endung(&ziel.to_string_lossy());
                        httpd::antworten(self.httpd_srv(i, name)?, 200, typ, &inhalt)?;
                        Value::Bool(true)
                    }
                    Err(_) => {
                        // Kein Fehler, sondern ein 404 -- eine fehlende Datei
                        // ist der Alltag eines Servers und darf das Programm
                        // nicht anhalten. Der Rueckgabewert sagt es trotzdem.
                        httpd::antworten(self.httpd_srv(i, name)?, 404, "text/plain; charset=utf-8",
                                         b"404 -- nicht gefunden")?;
                        Value::Bool(false)
                    }
                }
            }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    /// Die gerade offene Anfrage -- oder ein Hinweis, dass keine anliegt.
    #[cfg(feature = "net")]
    pub(super) fn httpd_anfrage<'x>(s: &'x crate::httpd::Server, fn_: &str) -> R<&'x crate::httpd::Anfrage> {
        s.offen.as_ref().map(|(_, a)| a)
            .ok_or_else(|| format!("{}: es liegt keine Anfrage an -- erst HTTPD_ACCEPT abfragen", fn_))
    }

    // ===================================================================
    // Modul mqtt (baut auf std::net auf, Feature `net`)
    // ===================================================================
    pub(super) fn try_mqtt(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        if !(name.starts_with("mqtt_")) { return Ok(None); }
        #[cfg(feature = "net")]
        { return self.try_mqtt_impl(name, a); }
        #[allow(unreachable_code)]
        { let _ = (name, a); Ok(None) }
    }
    #[cfg(feature = "net")]
    pub(super) fn mqtt_client(&mut self, idx: i64, fn_: &str) -> R<&mut crate::mqtt::Client> {
        Self::handle_get_mut(&mut self.mqtt_clients, idx, &fn_.to_uppercase(), "MQTT_HANDLE", "MQTT_CLOSE")
    }
    #[cfg(feature = "net")]
    pub(super) fn try_mqtt_impl(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        use crate::mqtt;
        let v = match name {
            "mqtt_connect" => {
                let host = a_text(a, 0, "MQTT_CONNECT")?.to_string();
                let port = a_int(a, 1, "MQTT_CONNECT")?;
                let client_id = a_text(a, 2, "MQTT_CONNECT")?.to_string();
                let keepalive = if a.len() >= 4 { a_int(a, 3, "MQTT_CONNECT")? } else { 60 };
                let username = match a.get(4) { Some(Value::Str(s)) => Some(s.to_string()), _ => None };
                let password = match a.get(5) { Some(Value::Str(s)) => Some(s.to_string()), _ => None };
                // Der Wille gilt fuer genau diese Verbindung -- auch wenn sie
                // scheitert, wer neu verbindet, setzt ihn neu.
                let wille = self.mqtt_wille.take();
                let c = mqtt::connect(&host, port, &client_id, keepalive, username.as_deref(), password.as_deref(), wille.as_ref(), self.tls_ca.as_deref())?;
                self.mqtt_clients.push(Some(c));
                Value::Int((self.mqtt_clients.len() - 1) as i64)
            }
            // MQTT_WILL(topic$, inhalt$[, retain]) -- vor MQTT_CONNECT
            "mqtt_will" => {
                let topic = a_text(a, 0, "MQTT_WILL")?.to_string();
                if topic.is_empty() || topic.contains('#') || topic.contains('+') {
                    return Err("MQTT_WILL: das Topic darf nicht leer sein und keine Platzhalter (# +) enthalten".into());
                }
                let inhalt = a_text(a, 1, "MQTT_WILL")?.as_bytes().to_vec();
                let retain = crate::argument::a_schalter_oder(a, 2, false, "MQTT_WILL")?;
                self.mqtt_wille = Some(mqtt::Wille { topic, inhalt, retain });
                Value::Nil
            }
            // NET_SET_TLS_CA(pfad$) (alt MQTT_TLS_CA) -- fuer MQTT, WS und HTTP;
            // "" = wieder die Wurzeln von webpki-roots
            "mqtt_tls_ca" => {
                let pfad = a_text(a, 0, "MQTT_TLS_CA")?.to_string();
                if pfad.is_empty() {
                    self.tls_ca = None;
                } else {
                    if !std::path::Path::new(&pfad).is_file() {
                        return Err(format!("MQTT_TLS_CA: die Datei {} gibt es nicht", pfad));
                    }
                    self.tls_ca = Some(pfad);
                }
                Value::Nil
            }
            "mqtt_disconnect" => {
                if let Some(mut c) = crate::handle::freigeben(&mut self.mqtt_clients,
                        a_int(a, 0, "MQTT_DISCONNECT")?, "MQTT_DISCONNECT", "MQTT_HANDLE")? {
                    mqtt::disconnect(&mut c);
                }
                Value::Nil
            }
            // Geschlossen heisst nicht verbunden (FALSE); eine Nummer, die es
            // nie gab, ist ein Fehler (Handle-Regel; bis 2026.53 FALSE).
            "mqtt_is_connected" => {
                let i = a_int(a, 0, "MQTT_IS_CONNECTED")?;
                Value::Bool(crate::handle::zustand(&self.mqtt_clients, i, "MQTT_IS_CONNECTED", "MQTT_HANDLE")?.is_some_and(mqtt::is_connected))
            }
            "mqtt_publish" => {
                // Die Nutzlast als Text (UTF-8) oder als BUFFER, wie sie ist
                // (Bericht A13; bis 2026.53 nur Text).
                let i = a_int(a, 0, "MQTT_PUBLISH")?; let topic = a_text(a, 1, "MQTT_PUBLISH")?.to_string();
                let payload: Vec<u8> = match a.get(2) {
                    Some(Value::Buffer(b)) => b.borrow().clone(),
                    _ => a_text(a, 2, "MQTT_PUBLISH")?.as_bytes().to_vec(),
                };
                let retain = if a.len() >= 4 { a_schalter(a, 3, "MQTT_PUBLISH")? } else { false };
                let qos = mqtt::qos_pruefen("MQTT_PUBLISH", if a.len() >= 5 { a_int(a, 4, "MQTT_PUBLISH")? } else { 0 })?;
                Value::Bool(mqtt::publish(self.mqtt_client(i, name)?, &topic, &payload, retain, qos))
            }
            "mqtt_subscribe" => {
                let i = a_int(a, 0, "MQTT_SUBSCRIBE")?; let topic = a_text(a, 1, "MQTT_SUBSCRIBE")?.to_string();
                let qos = mqtt::qos_pruefen("MQTT_SUBSCRIBE", if a.len() >= 3 { a_int(a, 2, "MQTT_SUBSCRIBE")? } else { 0 })?;
                Value::Bool(mqtt::subscribe(self.mqtt_client(i, name)?, &topic, qos))
            }
            "mqtt_unsubscribe" => {
                let i = a_int(a, 0, "MQTT_UNSUBSCRIBE")?; let topic = a_text(a, 1, "MQTT_UNSUBSCRIBE")?.to_string();
                Value::Bool(mqtt::unsubscribe(self.mqtt_client(i, name)?, &topic))
            }
            "mqtt_pending" => { let i = a_int(a, 0, "MQTT_PENDING")?; Value::Int(mqtt::pending(self.mqtt_client(i, name)?) as i64) }
            "mqtt_flush" => {
                let i = a_int(a, 0, "MQTT_FLUSH")?;
                let ms = if a.len() >= 2 { crate::argument::a_frist_i64(a, 1, "MQTT_FLUSH")? } else { 2000 };
                Value::Bool(mqtt::flush(self.mqtt_client(i, name)?, ms)?)
            }
            "mqtt_update" => { let i = a_int(a, 0, "MQTT_UPDATE")?; mqtt::update(self.mqtt_client(i, name)?)?; Value::Nil }
            "mqtt_next_message" => { let i = a_int(a, 0, "MQTT_NEXT_MESSAGE")?; Value::Bool(mqtt::next_message(self.mqtt_client(i, name)?)) }
            "mqtt_message_topic" => { let i = a_int(a, 0, "MQTT_MESSAGE_TOPIC")?; Value::str_rc(mqtt::message_topic(self.mqtt_client(i, name)?)) }
            "mqtt_message_payload" => { let i = a_int(a, 0, "MQTT_MESSAGE_PAYLOAD")?; Value::str_rc(mqtt::message_payload(self.mqtt_client(i, name)?)) }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    // ===================================================================
    // Modul html (HTTP/HTML/URL, Feature `http`)
    // ===================================================================
    pub(super) fn try_html(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        if !(name.starts_with("http_") || name.starts_with("html_") || name.starts_with("url_")) { return Ok(None); }
        #[cfg(feature = "http")]
        { return self.try_html_impl(name, a); }
        #[allow(unreachable_code)]
        { let _ = (name, a); Ok(None) }
    }

    /// Eine HTTP-Antwort in den VM-Zustand uebernehmen und als STRING liefern.
    ///
    /// Frueher stand dieser Block viermal wortgleich in `try_html_impl`. Mit
    /// `HTTP_BYTES` (WP C) kam eine fuenfte Sache dazu, die JEDER Pfad tun
    /// muss -- und genau so vergisst man sie in einem davon.
    /// Eine Anfrage im Hintergrund starten (`HTTP_*_START`), Nummer zurueck.
    #[cfg(feature = "http")]
    pub(super) fn http_abruf_starten(&mut self, mut anfrage: crate::html::Anfrage, ziel: Option<String>) -> i64 {
        use crate::html;
        let url = anfrage.url.clone();
        let lauf = std::sync::Arc::new(html::Lauf::default());
        anfrage.lauf = Some(lauf.clone());
        let id = self.http_abrufe.start(&url, move || match ziel {
            None => html::http_request(&anfrage),
            Some(z) => html::http_download(&anfrage, &z)
                .map(|r| html::HttpResult { status: r.status, headers: r.headers, body: Vec::new(), datei: Some(z) }),
        });
        self.http_laeufe.merken(id, lauf);
        id
    }

    /// Der Stand eines Abrufs fuer HTTP_RECEIVED/HTTP_TOTAL. Eine Nummer, die
    /// es nicht (mehr) gibt, ist ein Fehler wie bei HTTP_READY.
    #[cfg(feature = "http")]
    fn http_lauf(&mut self, a: &[Value], fn_: &str) -> R<std::sync::Arc<crate::html::Lauf>> {
        let id = a_int(a, 0, fn_)?;
        self.http_abrufe.fertig(id, fn_)?;
        Ok(self.http_laeufe.holen(id).cloned().unwrap_or_default())
    }

    #[cfg(feature = "http")]
    pub(super) fn http_antwort(&mut self, fn_: &str, r: Result<crate::html::HttpResult, crate::html::HttpErr>) -> R<Value> {
        match r {
            Ok(r) => {
                self.http_status = r.status;
                self.http_headers = r.headers;
                let text = match r.datei {
                    Some(pfad) => pfad,
                    None => String::from_utf8_lossy(&r.body).into_owned(),
                };
                self.http_body = r.body;      // roh, fuer HTTP_BYTES()
                Ok(Value::str_rc(&text))
            }
            Err(e) => {
                // Ohne Antwort (kein Netz, Zeitgrenze) ist der Status 0 und es
                // gibt keine Kopfzeilen -- vorher blieben die der VORIGEN
                // Antwort stehen, und ein Programm meldete "Fehler 200"
                // (Kuehlschrank-App, Rezeptsuche).
                self.http_status = e.status;
                self.http_headers = e.headers;
                // Sonst gehoerte der Rumpf der VORIGEN Antwort und HTTP_BYTES
                // lieferte nach einem Fehlschlag alte Daten als neue aus.
                self.http_body.clear();
                Err(crate::html::meldung(fn_, e.msg))
            }
        }
    }

    /// Baut aus `(methode, url [, rumpf [, kopfzeilen]])` eine Anfrage.
    /// Gemeinsam fuer HTTP_REQUEST und HTTP_REQUEST_START.
    #[cfg(feature = "http")]
    pub(super) fn http_anfrage(&self, fn_: &str, a: &[Value]) -> R<crate::html::Anfrage> {
        if a.len() < 2 || a.len() > 4 {
            return Err(format!(
                "{}: erwartet 2 bis 4 Argumente, erhalten {}",
                fn_, a.len()));
        }
        let mut anfrage = crate::html::Anfrage::neu(a_text(a, 0, fn_)?, a_text(a, 1, fn_)?); anfrage.ca = self.tls_ca.clone();
        anfrage.timeout = self.http_timeout;
        // Rumpf: Text ODER Bytes. NIL/weggelassen = kein Rumpf.
        anfrage.body = match a.get(2) {
            None | Some(Value::Nil) => Vec::new(),
            Some(Value::Str(s)) => s.as_bytes().to_vec(),
            Some(Value::Buffer(b)) => b.borrow().clone(),
            Some(v) => return Err(format!(
                "{}: Rumpf erwartet STRING oder BUFFER, erhalten {}", fn_, v.type_name())),
        };
        // Erst die dauerhaften Kopfzeilen, dann die des Aufrufs -- gleiche
        // Namen ueberschreiben, der Aufruf gewinnt also gegen HTTP_SET_HEADER.
        anfrage.header = self.http_default_header.clone();
        match a.get(3) {
            None | Some(Value::Nil) => {}
            Some(Value::Map(m)) => {
                for (k, v) in m.borrow().entries().iter() {
                    match v {
                        Value::Str(s) => anfrage.header.push((k.clone(), s.to_string())),
                        andere => return Err(format!(
                            "{}: Kopfzeile '{}' erwartet STRING, erhalten {}",
                            fn_, k, andere.type_name())),
                    }
                }
            }
            Some(v) => return Err(format!(
                "{}: Kopfzeilen erwarten MAP OF STRING, erhalten {}", fn_, v.type_name())),
        }
        Ok(anfrage)
    }

    #[cfg(feature = "http")]
    pub(super) fn try_html_impl(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        use crate::html;
        let v = match name {
            "http_get" => {
                let mut anfrage = html::Anfrage::neu("GET", a_text(a, 0, "HTTP_GET")?); anfrage.ca = self.tls_ca.clone();
                anfrage.timeout = self.http_timeout;
                anfrage.header = self.http_default_header.clone();
                let r = html::http_request(&anfrage);
                self.http_antwort("HTTP_GET", r)?
            }
            "http_post" => {
                let mut anfrage = html::Anfrage::neu("POST", a_text(a, 0, "HTTP_POST")?); anfrage.ca = self.tls_ca.clone();
                anfrage.timeout = self.http_timeout;
                anfrage.body = a_text(a, 1, "HTTP_POST")?.as_bytes().to_vec();
                anfrage.header = self.http_default_header.clone();
                anfrage.header.push(("Content-Type".to_string(),
                                     "application/x-www-form-urlencoded; charset=utf-8".to_string()));
                let r = html::http_request(&anfrage);
                self.http_antwort("HTTP_POST", r)?
            }
            // --- WP C: eine Anfrage, wie sie eine echte API braucht ---
            "http_request" => {
                let anfrage = self.http_anfrage("HTTP_REQUEST", a)?;
                let r = html::http_request(&anfrage);
                self.http_antwort("HTTP_REQUEST", r)?
            }
            "http_request_start" => {
                let anfrage = self.http_anfrage("HTTP_REQUEST_START", a)?;
                Value::Int(self.http_abruf_starten(anfrage, None))
            }
            "http_bytes" => {
                if !a.is_empty() { return Err(crate::vm::falsche_argumente("HTTP_BYTES", a.len())); }
                Value::Buffer(Rc::new(RefCell::new(self.http_body.clone())))
            }
            "http_timeout" => {
                let s = a_int(a, 0, "HTTP_TIMEOUT")?;
                // Obergrenze, damit ein vertipptes HTTP_TIMEOUT(600000) das
                // Programm nicht faktisch fuer immer haengen laesst.
                if !(1..=600).contains(&s) {
                    return Err(format!("HTTP_TIMEOUT: {} Sekunden liegen ausserhalb 1..600", s));
                }
                self.http_timeout = s as u64 * 1000;
                Value::Nil
            }
            // HTTP_SET_TIMEOUT(ms): dieselbe Frist in Millisekunden -- wie jede
            // Frist in Drachenhauch (Leitlinie in docs/builtins-namen.md).
            // HTTP_TIMEOUT zaehlt Sekunden und bleibt dabei.
            "http_set_timeout" => {
                self.http_timeout = crate::argument::a_frist(a, 0, "HTTP_SET_TIMEOUT", false)?;
                Value::Nil
            }
            "http_set_header" => {
                let k = a_text(a, 0, "HTTP_SET_HEADER")?.to_string();
                let v = a_text(a, 1, "HTTP_SET_HEADER")?.to_string();
                // Sofort pruefen statt erst beim naechsten Aufruf: der Fehler
                // gehoert an die Zeile, in der die Kopfzeile gesetzt wird.
                html::pruefe_header(&k, &v)?;
                // Gleicher Name ersetzt -- zweimal denselben Namen zu schicken
                // waere sonst das Ergebnis, und welcher gilt, entschiede der
                // Server.
                if let Some(e) = self.http_default_header.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(&k)) {
                    e.1 = v;
                } else {
                    self.http_default_header.push((k, v));
                }
                Value::Nil
            }
            "http_clear_headers" => { self.http_default_header.clear(); Value::Nil }
            "http_download" => {
                let mut anfrage = html::Anfrage::neu("GET", a_text(a, 0, "HTTP_DOWNLOAD")?); anfrage.ca = self.tls_ca.clone();
                anfrage.timeout = self.http_timeout;
                anfrage.header = self.http_default_header.clone();
                let path = a_text(a, 1, "HTTP_DOWNLOAD")?.to_string();
                // Der Rumpf liegt in der Datei, nicht im Speicher: HTTP_BYTES
                // ist danach leer statt der Rumpf der VORIGEN Anfrage.
                self.http_body.clear();
                match html::http_download(&anfrage, &path) {
                    Ok(r) => { self.http_status = r.status; self.http_headers = r.headers; Value::Int(r.bytes) }
                    // Ohne Antwort Status 0 (siehe http_antwort).
                    Err(e) => { self.http_status = e.status; self.http_headers = e.headers; return Err(html::meldung("HTTP_DOWNLOAD", e.msg)); }
                }
            }
            // --- Abrufe im Hintergrund: starten, nachsehen, abholen ---
            "http_get_start" => {
                let mut anfrage = html::Anfrage::neu("GET", a_text(a, 0, "HTTP_GET_START")?); anfrage.ca = self.tls_ca.clone();
                anfrage.timeout = self.http_timeout;
                anfrage.header = self.http_default_header.clone();
                Value::Int(self.http_abruf_starten(anfrage, None))
            }
            "http_download_start" => {
                if a.len() != 2 { return Err(crate::vm::falsche_argumente("HTTP_DOWNLOAD_START", a.len())); }
                let mut anfrage = html::Anfrage::neu("GET", a_text(a, 0, "HTTP_DOWNLOAD_START")?); anfrage.ca = self.tls_ca.clone();
                anfrage.timeout = self.http_timeout;
                anfrage.frist_je_lesen = true;
                // Gepackt geschickt stimmte die Laenge des Servers nicht mit dem
                // ueberein, was ankommt (HTTP_TOTAL). Eine eigene Kopfzeile gewinnt.
                anfrage.header = vec![("Accept-Encoding".to_string(), "identity".to_string())];
                anfrage.header.extend(self.http_default_header.iter().cloned());
                // Der Ort steht beim Starten fest, nicht erst, wenn der Faden
                // schreibt: ein CHDIR dazwischen verschoebe die Datei.
                let ziel = a_text(a, 1, "HTTP_DOWNLOAD_START")?;
                let voll = std::path::absolute(ziel)
                    .map_err(|e| format!("HTTP_DOWNLOAD_START: Datei '{}' nicht schreibbar: {}", ziel, e))?;
                Value::Int(self.http_abruf_starten(anfrage, Some(voll.to_string_lossy().into_owned())))
            }
            "http_received" => Value::Int(self.http_lauf(a, "HTTP_RECEIVED")?.geladen()),
            "http_total" => Value::Int(self.http_lauf(a, "HTTP_TOTAL")?.gesamt()),
            "http_ready" => Value::Bool(self.http_abrufe.fertig(a_int(a, 0, "HTTP_READY")?, "HTTP_READY")?),
            "http_result" => {
                let id = a_int(a, 0, "HTTP_RESULT")?;
                match self.http_abrufe.abholen(id, "HTTP_RESULT")? {
                    Some(r) => { self.http_laeufe.vergessen(id); self.http_antwort("HTTP_RESULT", r)? }
                    // Abholen ohne vorheriges HTTP_READY ist der haeufigste
                    // Anfaengerfehler -- deshalb sagt die Meldung, was fehlt.
                    None => return Err(format!(
                        "HTTP_RESULT: Abruf {} ist noch nicht fertig -- erst HTTP_READY({}) abfragen", id, id)),
                }
            }
            "http_cancel" => {
                let id = a_int(a, 0, "HTTP_CANCEL")?;
                self.http_abrufe.abbrechen(id, "HTTP_CANCEL")?;
                self.http_laeufe.abbrechen(id);
                Value::Nil
            }
            "http_pending" => Value::Int(self.http_abrufe.offen()),
            "http_url$" => Value::str_rc(&self.http_abrufe.was(a_int(a, 0, "HTTP_URL$")?, "HTTP_URL$")?),

            "http_status" => Value::Int(self.http_status),
            "http_header" => {
                let n = a_text(a, 0, "HTTP_HEADER")?.to_lowercase();
                Value::str_rc(self.http_headers.iter().find(|(k, _)| *k == n).map(|(_, v)| v.as_str()).unwrap_or(""))
            }
            "url_encode" => Value::str_rc(html::url_encode(a_text(a, 0, "URL_ENCODE")?)),
            "url_decode" => Value::str_rc(&crate::kodierung::prozent_streng(a_text(a, 0, "URL_DECODE")?, "URL_DECODE")?),
            "html_text" => Value::str_rc(html::html_text(a_text(a, 0, "HTML_TEXT")?)),
            "html_get_attr" => Value::str_rc(html::html_get_attr(a_text(a, 0, "HTML_GET_ATTR")?, a_text(a, 1, "HTML_GET_ATTR")?)),
            "html_find_all" => {
                let items = html::html_find_all(a_text(a, 0, "HTML_FIND_ALL")?, a_text(a, 1, "HTML_FIND_ALL")?);
                let n = items.len() as i64;
                let mut arr = DhArray::new("string".to_string(), vec![n], || Value::str_rc(""));
                for (i, s) in items.into_iter().enumerate() { arr.cells.set(i, Value::str_rc(&s)); }
                Value::Array(Rc::new(RefCell::new(arr)))
            }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    // ===================================================================
    // Modul cloud (Cloud-Save + Leaderboard gegen cloudserver/server.dh, Feature `http`)
    // ===================================================================
    pub(super) fn try_cloud(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        if !(name.starts_with("cloud_") || name.starts_with("leaderboard_")) { return Ok(None); }
        #[cfg(feature = "http")]
        { return self.try_cloud_impl(name, a); }
        #[allow(unreachable_code)]
        { let _ = (name, a); Ok(None) }
    }

    #[cfg(feature = "http")]
    pub(super) fn cloud_require_configured(&self, ctx: &str) -> R<()> {
        if self.cloud_base_url.is_empty() {
            return Err(format!("{}: CLOUD_CONFIGURE(base_url, api_key) muss zuerst aufgerufen werden", ctx));
        }
        Ok(())
    }

    #[cfg(feature = "http")]
    pub(super) fn try_cloud_impl(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        use crate::cloud;
        let v = match name {
            "cloud_configure" => {
                self.cloud_base_url = a_text(a, 0, "CLOUD_CONFIGURE")?.to_string();
                self.cloud_api_key = a_text(a, 1, "CLOUD_CONFIGURE")?.to_string();
                Value::Nil
            }
            "cloud_save" => {
                self.cloud_require_configured("CLOUD_SAVE")?;
                let player_id = a_text(a, 0, "CLOUD_SAVE")?.to_string();
                let data = a_text(a, 1, "CLOUD_SAVE")?.to_string();
                self.cloud_last_error.clear();
                match cloud::save_upload(&self.cloud_base_url, &self.cloud_api_key, &player_id, &data) {
                    Ok(()) => Value::Bool(true),
                    Err(e) => { self.cloud_last_error = e.msg; Value::Bool(false) }
                }
            }
            "cloud_load" => {
                self.cloud_require_configured("CLOUD_LOAD")?;
                let player_id = a_text(a, 0, "CLOUD_LOAD")?.to_string();
                self.cloud_last_error.clear();
                match cloud::save_download(&self.cloud_base_url, &self.cloud_api_key, &player_id) {
                    Ok(Some(data)) => Value::str_rc(&data),
                    Ok(None) => Value::str_rc(""),
                    Err(e) => { self.cloud_last_error = e.msg; Value::str_rc("") }
                }
            }
            "cloud_last_error$" => Value::str_rc(&self.cloud_last_error),
            "leaderboard_submit" => {
                self.cloud_require_configured("LEADERBOARD_SUBMIT")?;
                let board = a_text(a, 0, "LEADERBOARD_SUBMIT")?.to_string();
                let pname = a_text(a, 1, "LEADERBOARD_SUBMIT")?.to_string();
                let score = a_num(a, 2, "LEADERBOARD_SUBMIT")?;
                let best_low = if a.len() >= 4 { a_schalter(a, 3, "LEADERBOARD_SUBMIT")? } else { false };
                self.cloud_last_error.clear();
                match cloud::leaderboard_submit(&self.cloud_base_url, &self.cloud_api_key, &board, &pname, score, best_low) {
                    Ok(updated) => Value::Bool(updated),
                    Err(e) => { self.cloud_last_error = e.msg; Value::Bool(false) }
                }
            }
            "leaderboard_fetch" => {
                self.cloud_require_configured("LEADERBOARD_FETCH")?;
                let board = a_text(a, 0, "LEADERBOARD_FETCH")?.to_string();
                let n = a_int(a, 1, "LEADERBOARD_FETCH")?;
                let ascending = if a.len() >= 3 { a_schalter(a, 2, "LEADERBOARD_FETCH")? } else { false };
                self.cloud_last_error.clear();
                let entries = match cloud::leaderboard_fetch(&self.cloud_base_url, &self.cloud_api_key, &board, n, ascending) {
                    Ok(e) => e,
                    Err(e) => { self.cloud_last_error = e.msg; Vec::new() }
                };
                let items: Vec<Value> = entries.into_iter()
                    .map(|e| Value::Tuple(Rc::new(vec![Value::str_rc(&e.name), Value::Float(e.score)])))
                    .collect();
                let cnt = items.len() as i64;
                let mut arr = DhArray::new("tuple".to_string(), vec![cnt], || Value::Tuple(Rc::new(vec![])));
                for (i, v) in items.into_iter().enumerate() { arr.cells.set(i, v); }
                Value::Array(Rc::new(RefCell::new(arr)))
            }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    // ===================================================================
    // WebSocket (WS_*), OSC (OSC_*), mDNS (MDNS_*): src/websocket.rs,
    // src/osc.rs, src/mdns.rs
    // ===================================================================
    pub(super) fn try_netzdienste(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        if name.starts_with("ws_") {
            #[cfg(feature = "net")]
            { return self.try_websocket(name, a); }
            #[allow(unreachable_code)]
            { return Ok(None); }
        }
        if name.starts_with("osc_") { return self.try_osc(name, a); }
        if name.starts_with("mdns_") { return self.try_mdns(name, a); }
        Ok(None)
    }

    #[cfg(feature = "net")]
    pub(super) fn try_websocket(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        use crate::websocket as ws;
        fn puffer(v: Vec<u8>) -> Value { Value::Buffer(Rc::new(RefCell::new(v))) }
        macro_rules! vb { ($f:expr) => {
            Self::handle_get_mut(&mut self.ws_verbindungen, a_int(a, 0, $f)?, $f, "WEBSOCKET", "WS_CLOSE")?
        }; }
        macro_rules! srv { ($f:expr) => {
            Self::handle_get_mut(&mut self.ws_server, a_int(a, 0, $f)?, $f, "WS_SERVER", "WS_STOP")?
        }; }
        let v = match name {
            "ws_connect" => {
                let url = a_text(a, 0, "WS_CONNECT")?.to_string();
                self.ws_verbindungen.push(Some(ws::verbinden(&url, self.tls_ca.as_deref())?));
                Value::Int((self.ws_verbindungen.len() - 1) as i64)
            }
            "ws_listen" => {
                let port = a_int(a, 0, "WS_LISTEN")?;
                let bind = if a.len() >= 2 { a_text(a, 1, "WS_LISTEN")?.to_string() } else { "0.0.0.0".to_string() };
                self.ws_server.push(Some(ws::lauschen(port, &bind)?));
                Value::Int((self.ws_server.len() - 1) as i64)
            }
            "ws_port" => Value::Int(srv!("WS_PORT").port as i64),
            "ws_accept" => {
                match srv!("WS_ACCEPT").annehmen() {
                    Some(v) => { self.ws_verbindungen.push(Some(v)); Value::Int((self.ws_verbindungen.len() - 1) as i64) }
                    None => Value::Int(-1),
                }
            }
            "ws_stop" => { crate::handle::freigeben(&mut self.ws_server, a_int(a, 0, "WS_STOP")?, "WS_STOP", "WS_SERVER")?; Value::Nil }
            "ws_send" => {
                const F: &str = "WS_SEND";
                let (daten, binaer) = match a.get(1) {
                    Some(Value::Str(t)) => (t.as_bytes().to_vec(), false),
                    Some(Value::Buffer(b)) => (b.borrow().clone(), true),
                    Some(v) => return Err(format!("{}: erwartet einen Text oder einen BUFFER, nicht {}", F, v.type_name())),
                    None => return Err(format!("{}: fehlendes Argument 2", F)),
                };
                if daten.len() > ws::MAX_NACHRICHT { return Err(format!("{}: hoechstens {} Bytes je Nachricht", F, ws::MAX_NACHRICHT)); }
                Value::Bool(vb!(F).senden(&daten, binaer)?)
            }
            "ws_next" => Value::Bool(vb!("WS_NEXT").naechste()),
            "ws_message$" => {
                let n = vb!("WS_MESSAGE$").aktuell().map(|n| String::from_utf8_lossy(&n.daten).into_owned()).unwrap_or_default();
                Value::str_rc(n)
            }
            "ws_message_bytes" => puffer(vb!("WS_MESSAGE_BYTES").aktuell().map(|n| n.daten.clone()).unwrap_or_default()),
            "ws_is_binary" => Value::Bool(vb!("WS_IS_BINARY").aktuell().map_or(false, |n| n.binaer)),
            "ws_pending" => Value::Int(vb!("WS_PENDING").wartend() as i64),
            "ws_connected" => Value::Bool(crate::handle::zustand_mut(&mut self.ws_verbindungen, a_int(a, 0, "WS_CONNECTED")?, "WS_CONNECTED", "WEBSOCKET")?.is_some_and(|v| v.offen())),
            "ws_ping" => Value::Bool(vb!("WS_PING").ping()),
            "ws_path$" => Value::str_rc(vb!("WS_PATH$").pfad.clone()),
            "ws_peer$" => Value::str_rc(vb!("WS_PEER$").gegenstelle.clone()),
            "ws_close_code" => Value::Int(vb!("WS_CLOSE_CODE").schliess_code),
            "ws_close_reason$" => Value::str_rc(vb!("WS_CLOSE_REASON$").schliess_grund.clone()),
            "ws_close" => {
                const F: &str = "WS_CLOSE";
                let code = if a.len() >= 2 { a_int(a, 1, F)? } else { 1000 };
                if !(1000..=4999).contains(&code) || matches!(code, 1004..=1006 | 1015) {
                    return Err(format!("{}: Code {} ist nicht erlaubt (1000 normal, 1001 weg, 4000..4999 eigene)", F, code));
                }
                let grund = if a.len() >= 3 { a_text(a, 2, F)?.to_string() } else { String::new() };
                let i = a_int(a, 0, F)?;
                // Wie NET_CLOSE und MQTT_CLOSE: schliessen UND den Platz
                // freigeben -- doppelt still, danach meldet sich das Handle.
                // Bis 2026.54 blieb die Verbindung samt Socket bis zum
                // Programmende im Vorrat, und WS_SEND lieferte danach still
                // FALSE (Bericht 3, D4).
                if i >= 0 && matches!(self.ws_verbindungen.get(i as usize), Some(None)) { return Ok(Some(Value::Nil)); }
                vb!(F).schliessen(code as u16, &grund);
                crate::handle::freigeben(&mut self.ws_verbindungen, i, F, "WEBSOCKET")?;
                Value::Nil
            }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    pub(super) fn try_osc(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        use crate::osc;
        macro_rules! anschluss { ($f:expr) => {
            Self::handle_get_mut(&mut self.osc_anschluesse, a_int(a, 0, $f)?, $f, "OSC", "OSC_CLOSE")?
        }; }
        let v = match name {
            "osc_open" => {
                let port = if a.is_empty() { 0 } else { a_int(a, 0, "OSC_OPEN")? };
                let bind = if a.len() >= 2 { a_text(a, 1, "OSC_OPEN")?.to_string() } else { "0.0.0.0".to_string() };
                self.osc_anschluesse.push(Some(osc::oeffnen(port, &bind)?));
                Value::Int((self.osc_anschluesse.len() - 1) as i64)
            }
            "osc_close" => { crate::handle::freigeben(&mut self.osc_anschluesse, a_int(a, 0, "OSC_CLOSE")?, "OSC_CLOSE", "OSC")?; Value::Nil }
            "osc_port" => Value::Int(anschluss!("OSC_PORT").port as i64),
            "osc_send" => {
                const F: &str = "OSC_SEND";
                if a.len() < 4 { return Err(crate::vm::falsche_argumente(F, a.len())); }
                let host = a_text(a, 1, F)?.to_string();
                let port = a_int(a, 2, F)?;
                crate::argument::port(port, F, false)?;
                let adresse = a_text(a, 3, F)?.to_string();
                if !adresse.starts_with('/') { return Err(format!("{}: eine OSC-Adresse beginnt mit /, nicht {:?}", F, adresse)); }
                let mut werte = Vec::new();
                for (k, w) in a[4..].iter().enumerate() {
                    werte.push(match w {
                        Value::Int(n) => if let Ok(x) = i32::try_from(*n) { osc::Wert::Int(x) } else { osc::Wert::Long(*n) },
                        Value::Float(f) => osc::Wert::Float(*f as f32),
                        Value::Str(t) => osc::Wert::Text(t.to_string()),
                        Value::Bool(b) => if *b { osc::Wert::Wahr } else { osc::Wert::Falsch },
                        Value::Buffer(b) => osc::Wert::Blob(b.borrow().clone()),
                        Value::Nil => osc::Wert::Nichts,
                        v => return Err(format!("{}: Wert {} ist {} -- OSC kennt Zahlen, Texte, Wahrheitswerte und BUFFER", F, k + 1, v.type_name())),
                    });
                }
                let n = osc::Nachricht { adresse, werte };
                anschluss!(F).senden(&host, port as u16, &n)?;
                Value::Nil
            }
            "osc_next" => Value::Bool(anschluss!("OSC_NEXT").naechste()),
            "osc_address$" => Value::str_rc(anschluss!("OSC_ADDRESS$").aktuell().map(|(n, _)| n.adresse.clone()).unwrap_or_default()),
            "osc_types$" => Value::str_rc(anschluss!("OSC_TYPES$").aktuell().map(|(n, _)| n.werte.iter().map(|w| w.kennung()).collect::<String>()).unwrap_or_default()),
            "osc_count" => Value::Int(anschluss!("OSC_COUNT").aktuell().map_or(0, |(n, _)| n.werte.len() as i64)),
            "osc_arg" => {
                const F: &str = "OSC_ARG";
                let i = a_int(a, 1, F)?;
                let werte = anschluss!(F).aktuell().map(|(n, _)| n.werte.clone()).unwrap_or_default();
                let w = usize::try_from(i).ok().and_then(|i| werte.get(i))
                    .ok_or_else(|| format!("{}: Wert {} gibt es nicht -- die Nachricht hat {} (gezaehlt ab 0)", F, i, werte.len()))?;
                match w {
                    osc::Wert::Int(x) => Value::Int(*x as i64),
                    osc::Wert::Long(x) => Value::Int(*x),
                    osc::Wert::Float(x) => Value::Float(*x as f64),
                    osc::Wert::Double(x) => Value::Float(*x),
                    osc::Wert::Text(t) => Value::str_rc(t.clone()),
                    osc::Wert::Blob(d) => Value::Buffer(Rc::new(RefCell::new(d.clone()))),
                    osc::Wert::Wahr => Value::Bool(true),
                    osc::Wert::Falsch => Value::Bool(false),
                    osc::Wert::Nichts => Value::Nil,
                    osc::Wert::Unendlich => Value::Float(f64::INFINITY),
                    osc::Wert::Zeit(t) => Value::Int(*t as i64),
                    osc::Wert::Zeichen(c) => Value::str_rc(c.to_string()),
                    osc::Wert::Farbe(c) => Value::Int(*c as i64),
                    osc::Wert::Midi(m) => Value::Int(u32::from_be_bytes(*m) as i64),
                }
            }
            "osc_sender$" => Value::str_rc(anschluss!("OSC_SENDER$").aktuell().map(|(_, s)| s.ip().to_string()).unwrap_or_default()),
            "osc_sender_port" => Value::Int(anschluss!("OSC_SENDER_PORT").aktuell().map_or(0, |(_, s)| s.port() as i64)),
            "osc_match" => {
                let m = a_text(a, 0, "OSC_MATCH")?.to_string();
                let ad = a_text(a, 1, "OSC_MATCH")?.to_string();
                Value::Bool(osc::passt(&m, &ad))
            }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    pub(super) fn try_mdns(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        use crate::mdns;
        fn frist(a: &[Value], i: usize, f: &str, vorgabe: i64) -> R<u64> {
            let ms = if a.len() > i { a_int(a, i, f)? } else { vorgabe };
            if !(50..=30000).contains(&ms) { return Err(format!("{}: Wartezeit {} ms ausserhalb 50..30000", f, ms)); }
            Ok(ms as u64)
        }
        macro_rules! dienst { ($f:expr) => {{
            let i = a_int(a, 0, $f)?;
            let n = self.mdns_dienste.len();
            usize::try_from(i).ok().and_then(|i| self.mdns_dienste.get(i))
                .ok_or_else(|| format!("{}: Dienst {} gibt es nicht -- die letzte Suche fand {} (gezaehlt ab 0)", $f, i, n))?
        }}; }
        let v = match name {
            "mdns_resolve$" => {
                let n = a_text(a, 0, "MDNS_RESOLVE$")?.to_string();
                let ms = frist(a, 1, "MDNS_RESOLVE$", 1500)?;
                Value::str_rc(mdns::aufloesen(&n, ms)?)
            }
            "mdns_browse" => {
                let d = a_text(a, 0, "MDNS_BROWSE")?.to_string();
                if !d.starts_with('_') { return Err(format!("MDNS_BROWSE: ein Diensttyp sieht aus wie \"_http._tcp\", nicht {:?}", d)); }
                let ms = frist(a, 1, "MDNS_BROWSE", 2000)?;
                self.mdns_typ = mdns::lokal(&d);
                self.mdns_dienste = mdns::suchen(&d, ms)?;
                Value::Int(self.mdns_dienste.len() as i64)
            }
            "mdns_service_name$" => { let t = self.mdns_typ.clone(); let d = dienst!("MDNS_SERVICE_NAME$"); Value::str_rc(mdns::kurzname(&d.name, &t)) }
            "mdns_service_host$" => Value::str_rc(dienst!("MDNS_SERVICE_HOST$").host.clone()),
            "mdns_service_address$" => Value::str_rc(dienst!("MDNS_SERVICE_ADDRESS$").adresse.clone()),
            "mdns_service_port" => Value::Int(dienst!("MDNS_SERVICE_PORT").port as i64),
            "mdns_service_txt$" => {
                let k = a_text(a, 1, "MDNS_SERVICE_TXT$")?.to_string();
                let d = dienst!("MDNS_SERVICE_TXT$");
                Value::str_rc(d.txt.iter().find(|(n, _)| n.eq_ignore_ascii_case(&k)).map(|(_, w)| w.clone()).unwrap_or_default())
            }
            "mdns_announce" => {
                const F: &str = "MDNS_ANNOUNCE";
                let n = a_text(a, 0, F)?.to_string();
                let d = a_text(a, 1, F)?.to_string();
                let port = a_int(a, 2, F)?;
                crate::argument::port(port, F, false)?;
                if n.is_empty() || n.contains('.') { return Err(format!("{}: der Name darf nicht leer sein und keinen Punkt enthalten, nicht {:?}", F, n)); }
                if !d.starts_with('_') { return Err(format!("{}: ein Diensttyp sieht aus wie \"_http._tcp\", nicht {:?}", F, d)); }
                let txt = if a.len() >= 4 { mdns::txt_aus_text(a_text(a, 3, F)?) } else { Vec::new() };
                let host: String = n.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c.to_ascii_lowercase() } else { '-' }).collect();
                let ank = mdns::Ankuendigung { name: n, dienst: mdns::lokal(&d), host: mdns::lokal(&host), port: port as u16, txt };
                if self.mdns_antworter.is_none() { self.mdns_antworter = Some(mdns::antworter_starten()?); }
                let liste = self.mdns_antworter.as_ref().unwrap().liste.clone();
                {
                    let mut l = liste.lock().unwrap_or_else(|e| e.into_inner());
                    l.retain(|x| x.instanz() != ank.instanz());
                    l.push(ank.clone());
                }
                mdns::melden(&ank);
                Value::str_rc(ank.host)
            }
            "mdns_stop" => { self.mdns_antworter = None; Value::Nil }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }

    #[cfg(not(feature = "db"))]
    pub(super) fn try_hintergrund_db(&mut self, _name: &str, _a: &[Value]) -> R<Option<Value>> { Ok(None) }

    /// Abfragen im Hintergrund (WP H).
    ///
    /// Der Auftrag oeffnet eine EIGENE Verbindung zur Datei, statt die des
    /// Programms mitzunehmen: eine `rusqlite::Connection` ist `Send`, aber
    /// nicht `Sync` -- sie mitzugeben hiesse, sie dem Hauptthread wegzunehmen,
    /// und der soll ja weiterarbeiten koennen. Preis dafuer: der Auftrag sieht
    /// nur, was schon festgeschrieben ist, nicht die offene Transaktion des
    /// Programms. Steht so in der Doku.
    #[cfg(feature = "db")]
    pub(super) fn try_hintergrund_db(&mut self, name: &str, a: &[Value]) -> R<Option<Value>> {
        let v = match name {
            "db_query_start" => {
                let datei = a_text(a, 0, "DB_QUERY_START")?.to_string();
                let sql = a_text(a, 1, "DB_QUERY_START")?.to_string();
                let params = db_params(a.get(2..).unwrap_or(&[]), "DB_QUERY_START")?;
                let kurz = sql.chars().take(40).collect::<String>();
                Value::Int(self.db_auftraege.start(&kurz, move || {
                    // Eine eigene Verbindung -- zur Datei oder zum Server.
                    let mut conn = crate::db::open(&datei)
                        .map_err(|e| e.replacen("DB_OPEN", "DB_QUERY_START", 1))?;
                    conn.query(&sql, &params, "DB_QUERY_START")
                }))
            }
            "db_query_ready" => Value::Bool(self.db_auftraege.fertig(a_int(a, 0, "DB_QUERY_READY")?, "DB_QUERY_READY")?),
            "db_query_result" => {
                let id = a_int(a, 0, "DB_QUERY_RESULT")?;
                match self.db_auftraege.abholen(id, "DB_QUERY_RESULT")? {
                    Some(Ok(res)) => {
                        self.db_results.push(res);
                        Value::Int((self.db_results.len() - 1) as i64)
                    }
                    Some(Err(msg)) => return Err(msg),
                    None => return Err(format!(
                        "DB_QUERY_RESULT: Auftrag {} ist noch nicht fertig -- erst DB_QUERY_READY({}) abfragen", id, id)),
                }
            }
            "db_query_cancel" => { self.db_auftraege.abbrechen(a_int(a, 0, "DB_QUERY_CANCEL")?, "DB_QUERY_CANCEL")?; Value::Nil }
            "db_query_pending" => Value::Int(self.db_auftraege.offen()),
            _ => return Ok(None),
        };
        Ok(Some(v))
    }
}
