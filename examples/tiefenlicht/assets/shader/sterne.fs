// Durch die Oberflaeche: der Wal springt aus dem Meer und faellt nicht
// zurueck -- er schwimmt weiter, hinauf in den Himmel. Erst ein weiter Bogen
// ueber dem spiegelnden Wasser, dann (ab der Haelfte) neben ihm durch den
// Sternennebel.
const vec3 MOND = vec3(-0.34, 0.26, 0.90);

// Nebel aus Gas: Wolken in zwei Farben, dunkle Staubbahnen
vec3 nebel(vec3 d, float stark) {
    vec3 q = d * 2.1 + vec3(0.0, 0.0, time * 0.010);
    float w = fbm3(q + 1.5 * vec3(fbm3(q * 1.3 + 5.0), fbm3(q * 1.2 + 11.0), 0.0));
    float a = smoothstep(0.42, 0.86, w);
    float b = smoothstep(0.46, 0.80, fbm3(q * 1.7 + 20.0));
    float staub = smoothstep(0.46, 0.70, fbm3(q * 2.9 + 40.0));
    vec3 c = mix(vec3(0.10, 0.16, 0.52), farbe, 0.45) * a * 1.0;
    c += mix(vec3(0.85, 0.20, 0.55), farbe.brg, 0.25) * b * a * 1.15;
    c += vec3(1.0, 0.75, 0.6) * pow(a * b, 3.0) * 1.8;
    c *= 1.0 - 0.62 * staub;
    return c * stark;
}
vec3 polarlicht(vec3 d) {
    if (d.y < 0.03) return vec3(0.0);
    vec3 s = vec3(0.0);
    for (int i = 0; i < 12; i++) {
        float fi = float(i);
        vec2 p = d.xz / (d.y + 0.06) * (1.0 + fi * 0.055);
        float x = p.x * 0.8 + 0.9 * sin(p.y * 0.55 + time * 0.07) + 0.4 * sin(p.y * 1.7 - time * 0.11);
        float v = exp(-abs(x - 0.6) * 5.0) + exp(-abs(x + 1.5) * 7.0) * 0.7;
        v *= 0.4 + 0.9 * rausch(vec2(p.y * 4.0 + time * 0.3, x * 2.0));
        s += v * mix(vec3(0.1, 1.0, 0.65), vec3(0.65, 0.25, 1.0), fi / 12.0) * exp(-fi * 0.16);
    }
    return s * 0.085 * smoothstep(0.03, 0.25, d.y) * exp(-d.y * 1.2);
}
// im Spiegelbild zoegen sich Sterne am Horizont zu Strichen
float sternStark = 1.0;
vec3 himmel(vec3 d, float oben) {
    vec3 c = vec3(0.004, 0.008, 0.028) + vec3(0.02, 0.05, 0.12) * exp(-abs(d.y) * 5.0) * (1.0 - oben);
    c += nebel(d, 0.42 + 0.85 * oben + 0.15 * ton);
    c += sterne(d) * (0.75 + 0.5 * ton) * sternStark * mix(smoothstep(0.0, 0.10, d.y), 1.0, oben);
    c += polarlicht(d) * (1.0 - oben) * (1.0 + 0.7 * kick);
    vec3 mo = normalize(MOND);
    float w = acos(clamp(dot(d, mo), -1.0, 1.0));
    float gr = mix(0.155, 0.19, oben);
    float sch = smoothstep(gr + 0.003, gr, w);
    vec2 mp = vec2(dot(d, normalize(cross(vec3(0, 1, 0), mo))), dot(d, cross(mo, normalize(cross(vec3(0, 1, 0), mo))))) / gr;
    float fl = 0.70 + 0.5 * fbm(mp * 2.3 + 4.0) - 0.42 * smoothstep(0.45, 0.62, fbm(mp * 1.3 + 9.0));
    c = mix(c, vec3(1.0, 0.95, 0.86) * fl * 1.35 * (0.40 + 0.60 * sqrt(max(1.0 - dot(mp, mp), 0.0))), sch);
    c += vec3(0.4, 0.55, 0.9) * (0.30 * exp(-(w - gr) * 8.0) + 0.10 * exp(-(w - gr) * 2.4)) * (1.0 - sch);
    return c;
}

// Der Sprung, in Sekunden ab dem Schnitt. Er schiesst heraus, wird oben
// langsam, sackt ein wenig -- und statt zu fallen, schwimmt er weiter.
vec3 bahn(float s) {
    float raus = 1.0 - exp(-max(s, 0.0) / 2.6);
    float y = -9.5 + 18.2 * raus - 1.5 * glocke((s - 9.5) / 2.6) + 1.6 * smoothstep(10.0, 26.0, s);
    return vec3(8.5 - 5.5 * raus - 12.0 * s / 29.5, y, 20.0 + 0.22 * s);
}
// Ort, Neigung (plus = Nase hoch), Richtung und Drehung um die eigene Achse;
// dazu Ruecken und Flossen (`bogen`, `fluegel`)
void lage(float s, out vec3 wo, out float ni, out float gier, out float rolle) {
    wo = bahn(s);
    // die Nase zeigt dorthin, wohin er fliegt
    vec3 v = (bahn(s + 0.25) - bahn(s - 0.25)) * 2.0;
    ni = atan(v.y, length(v.xz) + 0.9) + 0.05 * sin(time * 0.5) * smoothstep(8.0, 14.0, s);
    gier = mix(0.92, 1.42, smoothstep(0.5, 10.0, s));
    // eine halbe Schraube, wie Buckelwale sie springen, dann wieder gerade
    rolle = 0.80 * smoothstep(0.6, 3.6, s) * (1.0 - smoothstep(5.0, 11.0, s));
}
void haltung(float s) {
    // erst den Kopf in den Nacken, dann ueber den Scheitel gebogen
    bogen = 0.020 * glocke((s - 1.7) / 1.2) - 0.040 * glocke((s - 5.6) / 2.4) + 0.010 * glocke((s - 11.5) / 2.0);
    fluegel = 1.05 * smoothstep(1.0, 3.2, s) * (1.0 - smoothstep(5.0, 9.5, s));
}
// vom Blick in der Welt zum Wal
vec3 zumWal(vec3 d, float ni, float gier, float rolle) {
    d.xz = dreh(-gier) * d.xz;
    d.yz = dreh(ni) * d.yz;
    d.xy = dreh(rolle) * d.xy;
    return d;
}
// Wie dicht Spritzwasser auf dem Strahl liegt: der Durchbruch und die Fluke,
// die das Wasser zuletzt verlaesst. Zwei Ebenen, quer zum Blick.
float spritzer(vec3 ro, vec3 rd, float s) {
    if (s > 12.0 || rd.z < 0.05) return 0.0;
    float t1 = (18.6 - ro.z) / rd.z, t2 = (20.6 - ro.z) / rd.z;
    vec3 a = ro + rd * t1, b = ro + rd * t2;
    return gischt(a.xy - vec2(4.9, 0.0), s - 0.75, 2.6, 7.4, 3.6)
         + 0.8 * gischt(vec2(3.6 - b.x, b.y), s - 1.15, 3.0, 6.0, 4.6);
}

void main() {
    vec2 uv = bildpunkt();
    float t = time * 1.15;
    float zwei = step(0.5, fort);
    vec3 c;
    float sek = (takt - 72.0) * 1.846;
    vec3 wo; float ni, gier, rolle;
    lage(sek, wo, ni, gier, rolle);
    // im Sprung schlaegt der Schwanz schneller
    if (zwei < 0.5) { t += 4.2 * (1.0 - exp(-max(sek, 0.0) / 2.4)); haltung(sek); }
    // das Bild bebt ganz leicht mit der Bassdrum
    uv *= 1.0 - 0.012 * kick;
    if (zwei < 0.5) {
        vec3 ro = vec3(0.0, 1.5 + 1.0 * fort, 0.0);
        vec3 ta = vec3(wo.x * 0.28 - 2.2, mix(2.6, 6.2, smoothstep(0.8, 9.0, sek)), 20.0);
        mat3 m = blick(ro, ta, 0.03 * sin(time * 0.3));
        vec3 rd = m * normalize(vec3(uv, 1.5));
        bool wasser = rd.y < 0.0;
        // steht er selbst vor dem Wasser? (sonst endete er am Horizont)
        if (wasser) {
            vec3 o = zumWal(ro - wo, ni, gier, rolle), d = zumWal(rd, ni, gier, rolle);
            float nn;
            float l = walTreffer(o, d, t, nn);
            vec3 pw = ro + rd * l;
            if (l > 0.0 && pw.y > 0.03 * sin(pw.x * 1.3 + time * 2.0) - 0.03) wasser = false;
        }
        float lw = 0.0, fr = 1.0;
        vec3 ro2 = ro, rd2 = rd;
        if (wasser) {
            lw = -ro.y / rd.y;
            vec3 p = ro + rd * lw;
            // ruhiges Wasser; vom Absprung und von der Bassdrum laufen Ringe
            float e = exp(-lw * 0.016);
            vec2 g = vec2(fbm(p.xz * vec2(0.9, 1.6) + time * 0.35), fbm(p.xz * vec2(0.9, 1.6) - time * 0.3 + 9.0)) - 0.47;
            vec2 zu = p.xz - vec2(4.6, 19.4);
            float rr = length(zu);
            float ring = sin(rr * 1.5 - time * 5.0) * exp(-rr * 0.07) * (0.10 + 0.12 * kick);
            // die Wellen des Durchbruchs laufen erst jetzt hinaus
            ring *= smoothstep(0.7, 1.4, sek) * smoothstep(0.0, 3.0, (sek - 0.7) * 4.5 - rr) * (1.0 + 3.2 * exp(-max(sek - 1.0, 0.0) * 0.22));
            vec3 n = normalize(vec3(g.x * 0.16 * e + zu.x / rr * ring * 0.55, 1.0, g.y * 0.16 * e + zu.y / rr * ring * 0.55));
            fr = 0.10 + 0.90 * pow(1.0 - max(dot(n, -rd), 0.0), 4.0);
            rd2 = reflect(rd, n); rd2.y = abs(rd2.y);
            ro2 = p;
            sternStark = 0.12;
        }
        c = himmel(rd2, 0.0);
        // der Wal (und sein Spiegelbild)
        vec3 o = zumWal(ro2 - wo, ni, gier, rolle), d = zumWal(rd2, ni, gier, rolle);
        float nah;
        float l = walTreffer(o, d, t, nah);
        bool da = l > 0.0 && (ro2 + rd2 * l).y > -0.02;
        if (da) {
            vec3 p = o + d * l, n = walNormal(p, t), q = p; q.y -= walBiegung(q.z, t);
            vec3 ob = zumWal(vec3(0, 1, 0), ni, gier, rolle);
            vec3 k = walFarbe(p, q, n, d, ob, wal(p, t).y, t, 1.0, 0.35);
            // Mondlicht als Kante
            vec3 ml = zumWal(normalize(MOND), ni, gier, rolle);
            k += vec3(0.8, 0.88, 1.0) * max(dot(n, ml), 0.0) * pow(1.0 - max(dot(n, -d), 0.0), 1.5) * 0.9;
            c = k;
        }
        c += (farbe * 0.7 + vec3(0.1, 0.4, 0.5)) * nah * (0.10 + 0.22 * ton + 0.12 * kick);
        // Wasser, das von ihm ablaeuft: erst in Stroemen, spaeter einzelne
        // Tropfen wie Sterne, die er hinter sich herzieht
        float nass = exp(-max(sek - 3.0, 0.0) * 0.20) * smoothstep(1.0, 2.0, sek);
        for (int i = 0; i < 90; i++) {
            float fi = float(i);
            float h1 = hash1(fi + 0.3), h2 = hash1(fi * 1.7 + 4.0), h3 = hash1(fi * 2.9 + 8.0);
            float zyk = fract(h1 + time * 0.42);
            float alt = zyk * 2.4;
            vec3 o0; float n0, g0, r0;
            lage(max(sek - alt, 0.0), o0, n0, g0, r0);
            // irgendwo am Koerper losgelassen, meist hinten; dann faellt er
            float ort = mix(-3.5, 6.0, sqrt(h2));
            vec3 los = vec3(sin(g0) * cos(n0), -sin(n0), cos(g0) * cos(n0)) * ort;
            vec3 pp = o0 + los + vec3(0.0, -0.5 - 0.5 * FALL * 0.55 * alt * alt, 1.6 * (h3 - 0.5));
            if (pp.y < 0.0) continue;
            vec3 v = pp - ro;
            float tl = max(dot(v, rd), 0.0);
            vec3 q = v - rd * tl;
            q.y /= 1.0 + 2.2 * alt * nass;
            float ab = length(q);
            if (da && !wasser && tl > l) continue;
            float hl = (1.0 - zyk) * smoothstep(0.0, 0.05, zyk) * mix(0.5 + 0.5 * sin(time * 9.0 * h2 + fi), 1.0, nass);
            c += mix(mix(vec3(0.6, 0.95, 1.0), farbe * 1.4, h3), gischtFarbe(), nass) * (0.0022 / (ab * ab + 0.0016)) * hl * (0.40 + 0.55 * nass);
        }
        if (wasser) {
            // im Spiegelbild steht das Spritzwasser auf dem Kopf
            c = mix(c, gischtFarbe(), 1.0 - exp(-1.1 * spritzer(ro2, rd2, sek)));
            vec3 tf = vec3(0.004, 0.02, 0.04) + farbe * 0.012;
            c = mix(tf, c, fr);
            // Schaum, wo er durchgebrochen ist; er treibt auseinander
            vec3 ps = ro + rd * lw;
            vec2 zs = (ps.xz - vec2(4.6, 19.4)) * vec2(1.0, 0.75);
            float gross = 1.5 + 1.3 * sqrt(max(sek - 0.7, 0.0));
            float netz = smoothstep(0.42, 0.66, fbm(ps.xz * 1.6 + 1.2 * fbm(ps.xz * 0.9 + time * 0.12)));
            c += gischtFarbe() * netz * exp(-hoch4(length(zs) / gross)) * 0.55 * smoothstep(0.7, 1.5, sek) * exp(-max(sek - 3.0, 0.0) * 0.20);
            sternStark = 0.0;
            c = mix(c, himmel(normalize(vec3(rd.x, 0.01, rd.z)), 0.0) * 0.8, 1.0 - exp(-lw * 0.008));
        }
        // davor steht das Spritzwasser selbst
        float dicht = spritzer(ro, rd, sek);
        c = mix(c, gischtFarbe() * (0.85 + 0.3 * ton), 1.0 - exp(-dicht * (da && !wasser ? 0.75 : 1.1)));
    } else {
        // neben ihm durch den Nebel
        float f = (fort - 0.5) * 2.0;
        // (nie auf die Spitze der Brustflosse geschaut: die waere nur eine Scheibe)
        float w = mix(-1.55, -0.72, smoothstep(0.0, 1.0, f)) + 0.06 * sin(time * 0.2);
        float ho = mix(0.12, 0.36, smoothstep(0.0, 0.9, f));
        float ab = mix(10.0, 12.5, f) + 0.8 * sin(time * 0.17);
        vec3 ro = vec3(sin(w) * cos(ho), sin(ho), -cos(w) * cos(ho)) * ab;
        mat3 m = blick(ro, vec3(0.0, 0.2, -0.3), 0.16 * sin(time * 0.21));
        vec3 rd = m * normalize(vec3(uv, 1.1));
        vec3 wd = rd;
        wd.xz = dreh(0.9 + f * 0.5) * wd.xz;
        c = himmel(wd, 1.0);
        // Sternenstaub zieht vorbei, der Bewegung entgegen
        for (int k = 0; k < 3; k++) {
            float fk = float(k);
            vec3 d = rd / max(length(rd.xy), 0.12);
            float wi = atan(rd.x, rd.y) * (9.0 + 5.0 * fk);
            float zz = rd.z / max(length(rd.xy), 0.12) * 1.1 - time * (0.45 + 0.25 * fk) - fk * 7.0;
            vec2 z = floor(vec2(wi, zz));
            vec2 h = hash2(z + fk * 13.0);
            vec2 q = fract(vec2(wi, zz)) - 0.5 - (h - 0.5) * 0.6;
            float an = step(0.74, hash(z + 2.0 + fk));
            c += mix(vec3(0.7, 0.9, 1.0), farbe * 1.3, h.x) * an * exp(-q.x * q.x * 420.0 - q.y * q.y * 60.0) * 0.50 * smoothstep(0.1, 0.5, length(rd.xy)) * (0.5 + 0.8 * puls);
        }
        float nah;
        float l = walTreffer(ro, rd, t, nah);
        if (l > 0.0) {
            vec3 p = ro + rd * l, n = walNormal(p, t), q = p; q.y -= walBiegung(q.z, t);
            vec3 k = walFarbe(p, q, n, rd, vec3(0, 1, 0), wal(p, t).y, t, 0.9, 0.35);
            vec3 ml = normalize(MOND); ml.xz = dreh(-0.9 - f * 0.5) * ml.xz;
            // im All ist er dunkler: die Zeichnung traegt, nicht die Haut
            k *= vec3(0.50, 0.58, 0.85);
            k += vec3(0.55, 0.65, 1.0) * max(dot(n, ml), 0.0) * 0.10;
            // der Nebel spiegelt sich auf der nassen Haut
            vec3 r = reflect(rd, n);
            k += nebel(normalize(r), 0.5) * (0.06 + 0.5 * pow(1.0 - max(dot(n, -rd), 0.0), 3.0));
            c = k;
        }
        c += (farbe * 0.8 + vec3(0.1, 0.35, 0.5)) * nah * (0.12 + 0.28 * ton + 0.16 * kick);
        // auf jeden Schlag laeuft ein Ring von ihm weg
        float rr = length(uv);
        float rp = fract(takt * 4.0);
        c += (farbe * 0.6 + 0.2) * glocke((rr - 0.15 - rp * 1.1) * 14.0) * (1.0 - rp) * 0.14 * (l > 0.0 ? 0.0 : 1.0);
    }
    ausgeben(c * 1.15, uv);
}
