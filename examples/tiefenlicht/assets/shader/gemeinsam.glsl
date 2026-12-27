#version 330
// Was alle Szenen teilen: Angaben vom Programm, Rauschen, Nebel, der Wal und
// der Uebergang durch Licht. main.dh setzt diesen Text vor jede Szene.
in vec2 fragTexCoord;
uniform sampler2D texture0;
uniform vec2 resolution;
uniform float time;      // Sekunden Musik
uniform float takt;      // Takte, mit Nachkommastellen
uniform float fort;      // 0..1 durch die Szene
uniform float kick;      // Huellkurve der Bassdrum
uniform float puls;      // Huellkurve des Basses
uniform float ton;       // Thema: 1 auf dem Anschlag, klingt ab
uniform float hoehe;     // wie hoch der Ton liegt, 0..1
uniform float ruf;       // der Wal singt, 0..1
uniform vec3 farbe;      // Farbe des Akkords
uniform float hell;      // Ein- und Ausblenden
uniform float licht;     // Blende durch Licht, 0..1
uniform vec3 lichtFarbe;
uniform float guete;     // 1 = volle Schrittzahl
out vec4 finalColor;

// Immer 0, nur weiss der Uebersetzer das nicht: eine Schleife ab NULL rollt er
// nicht ab. Sonst setzt der im Browser (Direct3D) alles, was darin gerufen
// wird, je Runde einmal ein, und der Sprung brauchte 20 Sekunden zum Laden.
int NULL() { return min(int(time), 0); }
float G() { return guete > 0.0 ? guete : 1.0; }
mat2 dreh(float a) { float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }
// Glocke um 0. (pow mit negativer Basis ist nicht erlaubt: manche Treiber
// machen daraus Schwarz.)
float glocke(float x) { return exp(-x * x); }
float hoch4(float x) { return x * x * x * x; }
float hash1(float x) { return fract(sin(x * 91.3458) * 47453.5453); }
float hash(vec2 p) { vec3 q = fract(vec3(p.xyx) * 0.1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
vec2 hash2(vec2 p) { vec3 q = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973)); q += dot(q, q.yzx + 33.33); return fract((q.xx + q.yz) * q.zy); }
float hash3(vec3 p) { p = fract(p * 0.1031); p += dot(p, p.zyx + 31.32); return fract((p.x + p.y) * p.z); }
float rausch(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), u.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), u.x), u.y);
}
float rausch3(vec3 p) {
    vec3 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = mix(hash3(i), hash3(i + vec3(1, 0, 0)), f.x);
    float b = mix(hash3(i + vec3(0, 1, 0)), hash3(i + vec3(1, 1, 0)), f.x);
    float c = mix(hash3(i + vec3(0, 0, 1)), hash3(i + vec3(1, 0, 1)), f.x);
    float d = mix(hash3(i + vec3(0, 1, 1)), hash3(i + vec3(1, 1, 1)), f.x);
    return mix(mix(a, b, f.y), mix(c, d, f.y), f.z);
}
float fbm(vec2 p) {
    float s = 0.0, a = 0.5;
    for (int i = NULL(); i < 5; i++) { s += a * rausch(p); p = mat2(1.6, 1.2, -1.2, 1.6) * p + 3.7; a *= 0.5; }
    return s;
}
float fbm3(vec3 p) {
    float s = 0.0, a = 0.5;
    for (int i = NULL(); i < 4; i++) { s += a * rausch3(p); p = p * 2.07 + vec3(1.7, 9.2, 3.3); a *= 0.5; }
    return s;
}
float smin(float a, float b, float k) { float h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0); return mix(b, a, h) - k * h * (1.0 - h); }

// Lichtnetz wie am Grund eines Schwimmbeckens
float kaustik(vec2 uv, float t) {
    vec2 p = mod(uv * 2.0944, 6.28318) - 250.0;
    vec2 i = p;
    float c = 1.0;
    for (int n = NULL(); n < 4; n++) {
        float w = t * (1.0 - 3.5 / float(n + 1));
        i = p + vec2(cos(w - i.x) + sin(w + i.y), sin(w - i.y) + cos(w + i.x));
        c += 1.0 / length(vec2(p.x / (sin(i.x + w) / 0.005), p.y / (cos(i.y + w) / 0.005)));
    }
    c = 1.17 - pow(c / 4.0, 1.4);
    return min(pow(abs(c), 8.0), 2.0);
}

// Lichtschaefte von oben: Streifen nach der Himmelsrichtung, die in der
// Senkrechten zusammenlaufen. d ist der Blick in der Welt.
float schaefte(vec3 d, float t) {
    vec2 r = normalize(d.xz + vec2(0.13 * d.y, 1e-4));
    float a = rausch(r * 7.0 + vec2(t * 0.10, -t * 0.07));
    float b = rausch(r * 19.0 - vec2(t * 0.13, t * 0.09));
    float c = rausch(r * 43.0 + vec2(-t * 0.11, t * 0.16));
    float s = pow(a, 1.5) * (0.35 + 0.9 * b) * (0.55 + 0.7 * c);
    return s * smoothstep(-0.65, 0.8, d.y);
}

// Schwebeteilchen: drei Ebenen kleiner Lichtpunkte, die am Blick vorbeiziehen
float schweben(vec2 uv, vec2 zug, float dichte) {
    float s = 0.0;
    for (int k = NULL(); k < 3; k++) {
        float fk = float(k);
        vec2 p = uv * (5.0 + fk * 5.0) + zug * (2.4 - fk * 0.7) + fk * 17.3;
        vec2 z = floor(p);
        vec2 h = hash2(z);
        vec2 f = fract(p) - 0.5 - (h - 0.5) * 0.75;
        float an = step(1.0 - dichte, hash(z + 7.7));
        float gr = 0.012 + 0.03 * h.x * h.x;
        s += an * smoothstep(gr * 2.2, 0.0, length(f)) * (0.35 + 0.65 * sin(time * (0.6 + h.y) + h.x * 40.0) * 0.5 + 0.3) * (1.0 - fk * 0.22);
    }
    return s;
}

// Sterne in einer Richtung (drei Groessen), ruhig funkelnd
vec3 sterne(vec3 d) {
    vec3 s = vec3(0.0);
    vec3 a = abs(d);
    vec2 q = a.x > a.y && a.x > a.z ? d.yz / d.x : (a.y > a.z ? d.xz / d.y : d.xy / d.z);
    float seite = a.x > a.y && a.x > a.z ? sign(d.x) : (a.y > a.z ? 2.0 * sign(d.y) : 4.0 * sign(d.z));
    for (int k = NULL(); k < 3; k++) {
        float fk = float(k);
        vec2 p = q * (38.0 + 46.0 * fk) + seite * 31.7 + fk * 11.0;
        vec2 z = floor(p);
        vec2 h = hash2(z);
        float an = step(0.84, hash(z + 3.1));
        float gr = 0.035 + 0.085 * h.y * h.y * h.y * (1.0 - 0.25 * fk);
        vec2 ze = fract(p), ra = min(ze, 1.0 - ze);
        float l = length(ze - 0.5 - (h - 0.5) * 0.6);
        float f = an * (smoothstep(gr, 0.0, l) + 0.16 * pow(max(1.0 - l / (gr * 4.0), 0.0), 2.0) * h.y * smoothstep(0.0, 0.16, min(ra.x, ra.y))) * (0.7 + 0.3 * sin(time * (1.0 + 2.0 * h.x) + h.y * 50.0));
        s += f * mix(vec3(0.7, 0.82, 1.0), vec3(1.0, 0.86, 0.7), h.x * h.x) * (1.0 - 0.28 * fk);
    }
    return s;
}

// --- Der Wal ---------------------------------------------------------------
// Laenge rund 12, Kopf bei z = -5.4, Fluke bei z = +6.4. Er schwimmt mit einer
// Welle, die zum Schwanz hin groesser wird. Was er sonst tut, sagt die Szene:
// `bogen` kruemmt den Ruecken (minus = Kopf und Schwanz nach unten), `fluegel`
// hebt die Brustflossen.
float bogen = 0.0;
float fluegel = 0.0;
float walBiegung(float z, float t) {
    float w = smoothstep(-4.0, 7.0, z);
    return sin(z * 0.42 - t * 1.15) * (0.10 + 0.85 * w * w) + bogen * (z + 1.0) * (z + 1.0);
}
float walRadius(float z) {
    float u = clamp((z + 5.4) / 11.2, 0.0, 1.0);
    return 3.12 * pow(u, 0.5) * pow(1.0 - u, 1.18) + 0.14 * smoothstep(0.0, 0.14, u);
}
float walQuadrat(float z) {
    float u = (z + 5.4) / 11.2, r = walRadius(z);
    return u > 0.0 ? r * r : 9.73 * u;
}
// liefert Abstand; `art` 0 Koerper, 1 Flosse
vec2 wal(vec3 p, float t) {
    float huel = length(p * vec3(0.75, 0.9, 0.72)) - 6.0;
    if (huel > 2.0) return vec2(huel, 0.0);
    vec3 q = p;
    q.y -= walBiegung(q.z, t);
    // Koerper: hinten seitlich zusammengedrueckt, vorn etwas flacher
    float zc = clamp(q.z, -5.39, 5.8);
    float r = walRadius(zc);
    float flach = mix(1.06, 0.72, smoothstep(1.0, 5.0, q.z));
    vec2 s = vec2(q.x / flach, q.y * mix(1.08, 0.82, smoothstep(0.0, 5.0, q.z)) + 0.10 * r);
    float k = length(vec3(s, q.z - zc)) - r;
    // an der Schnauze faellt der Radius steil ab; dort rechnet der Abstand mit
    // den Quadraten, die laufen glatt ueber die Nasenspitze hinaus
    if (q.z < -2.2) {
        float g = walQuadrat(q.z + 0.03), v = walQuadrat(q.z - 0.03);
        float ss = dot(s, s), st = (g - v) / 0.06;
        k = mix((ss - 0.5 * (g + v)) / sqrt(4.0 * ss + st * st + 1e-4), k, smoothstep(-3.4, -2.2, q.z));
    }
    // der Unterkiefer woelbt sich vor
    float kiefer = length((q - vec3(0.0, -0.42, -2.75)) * vec3(1.05, 1.25, 0.42)) - 0.86;
    k = smin(k, kiefer, 0.6);
    k *= 0.72;
    // Rueckenfinne
    vec3 f = q - vec3(0.0, 0.62, 2.35);
    f.z -= f.y * f.y * 0.9;
    // im Schnitt eine Linse, nach oben schmaler
    float finne = (length(vec2(f.x * 3.0, f.z)) - 0.44 + f.y * 0.82) * 0.32;
    finne = max(finne, -f.y - 0.5);
    k = smin(k, finne, 0.16);
    // Brustflossen, lang wie beim Buckelwal, schlagen langsam
    vec3 b = q;
    b.x = abs(b.x);
    b -= vec3(0.95, -0.55, -2.0);
    float schlag = 0.42 + 0.28 * sin(t * 0.62 + 0.6) - fluegel;
    b.xy = dreh(-schlag) * b.xy;
    b.xz = dreh(0.55) * b.xz;
    float bx = clamp(b.x / 3.4, 0.0, 1.0);
    b.z -= 0.35 * bx * bx;
    float brett = length(vec3(b.x - clamp(b.x, 0.0, 3.3), b.y * 3.2, b.z)) - (0.52 * (1.0 - bx * bx * 0.82) + 0.018 * sin(b.x * 9.0) * bx);
    brett *= 0.34;
    // Fluke: zwei Sicheln, quer zur Schwimmrichtung
    vec3 u = q - vec3(0.0, 0.0, 5.5);
    u.yz = dreh(0.45 * cos(6.2 * 0.42 - t * 1.15) + bogen * 9.0) * u.yz;
    float ux = abs(u.x);
    float ub = clamp(ux / 2.5, 0.0, 1.0);
    float vorn = 0.15 + 1.05 * ub * ub + 0.25 * ub;
    float tiefe = 0.62 * sqrt(max(1.0 - ub, 0.0)) * (1.0 - 0.35 * smoothstep(0.25, 0.0, ux));
    float fluke = length(vec3(max(ux - 2.45, 0.0), u.y * (3.0 + 2.5 * ub), max(abs(u.z - vorn - tiefe * 0.5) - tiefe * 0.5, 0.0))) - 0.11;
    // so flach, dass der Strahl sonst durch die Spitzen hindurchspringt
    fluke /= 3.3 + 2.5 * ub;
    float fl = min(brett, fluke);
    // ein krummer Ruecken steht schraeg zum Mass: kleinere Schritte
    float d = smin(k, fl, 0.22) / (1.0 + 9.0 * abs(bogen));
    return vec2(d, smoothstep(0.1, -0.1, fl - k));
}
vec3 walNormal(vec3 p, float t) {
    vec3 n = vec3(0.0);
    for (int i = NULL(); i < 4; i++) {
        vec3 e = 2.0 * vec3(float(((i + 3) >> 1) & 1), float((i >> 1) & 1), float(i & 1)) - 1.0;
        n += e * wal(p + e * 0.009, t).x;
    }
    return normalize(n);
}
// Der Strahl gegen den Wal: Entfernung oder -1; `nah` sammelt den Schimmer
float walTreffer(vec3 ro, vec3 rd, float t, out float nah) {
    nah = 0.0;
    // erst die Huellkugel
    float b = dot(ro, rd), c = dot(ro, ro) - 85.0;
    float h = b * b - c;
    if (h < 0.0) return -1.0;
    h = sqrt(h);
    float l = max(-b - h, 0.0), ende = -b + h;
    if (ende < 0.0) return -1.0;
    int n = int(130.0 * G());
    for (int i = 0; i < n; i++) {
        float d = wal(ro + rd * l, t).x;
        nah += 0.016 / (1.0 + d * d * 26.0);
        if (d < 0.0005 * l + 0.002) return l;
        l += d * 0.92;
        if (l > ende) break;
    }
    return -1.0;
}
// Die leuchtende Zeichnung: Punktreihen und Linien entlang des Koerpers, wie
// Sternbilder auf der Haut. Eine Welle aus Licht laeuft vom Kopf zum Schwanz.
float walZeichnung(vec3 p, float t, float flosse) {
    vec3 q = p;
    q.y -= walBiegung(q.z, t);
    float w = atan(q.x, q.y + 0.1);
    float s = 0.0;
    // Reihen von Punkten
    vec2 g = flosse > 0.5 ? vec2(q.z * 3.0, q.x * 3.0) : vec2(q.z * 2.3, w * 4.6);
    vec2 z = floor(g);
    vec2 h = hash2(z);
    float l = length((fract(g) - 0.5 - (h - 0.5) * 0.55) * vec2(1.0, 1.0));
    s += step(0.42, hash(z + 1.3)) * smoothstep(0.13 + 0.12 * h.x, 0.0, l);
    g = g * 2.3 + 4.0; z = floor(g); h = hash2(z);
    l = length(fract(g) - 0.5 - (h - 0.5) * 0.5);
    s += 0.45 * step(0.6, hash(z + 9.3)) * smoothstep(0.2, 0.0, l);
    if (flosse < 0.5) {
        // zwei geschwungene Seitenlinien
        float li = abs(abs(w) - 1.45 - 0.22 * sin(q.z * 0.75 + 0.8));
        s += 0.9 * smoothstep(0.045, 0.0, li) * smoothstep(5.6, 3.0, q.z) * smoothstep(-5.0, -3.6, q.z);
        li = abs(abs(w) - 0.75 - 0.15 * sin(q.z * 1.1 + 2.0));
        s += 0.5 * smoothstep(0.035, 0.0, li) * smoothstep(4.5, 2.0, q.z) * smoothstep(-4.2, -2.0, q.z);
    }
    if (flosse < 0.5) s *= 1.0 - smoothstep(walRadius(q.z) + 0.02, walRadius(q.z) + 0.14, q.y);
    return s;
}

// Haut, Licht und Zeichnung des Wals am Punkt p (q ohne Schwimmwelle). `netz`
// ist das Lichtnetz auf dem Ruecken (ueber Wasser 0.4 einsetzen).
vec3 walFarbe(vec3 p, vec3 q, vec3 n, vec3 rd, vec3 oben, float flosse, float t, float lichtStark, float netz) {
    // dunkles Blau, der Bauch heller mit Laengsfurchen
    float bauch = smoothstep(0.15, -0.75, n.y) * smoothstep(2.5, -0.5, q.z) * (1.0 - flosse);
    float furche = 0.5 + 0.5 * cos(atan(q.x, -q.y - 0.15) * 34.0);
    vec3 haut = mix(vec3(0.030, 0.062, 0.095), vec3(0.20, 0.27, 0.31) * (0.45 + 0.55 * furche), bauch);
    haut *= 0.75 + 0.5 * fbm(vec2(q.z * 1.7, atan(q.x, q.y) * 3.0));
    // Licht von oben, Streulicht, Kante
    float o = max(dot(n, oben), 0.0);
    vec3 l1 = vec3(0.45, 0.8, 0.95) * o * (0.8 + 1.7 * netz) * lichtStark;
    float fr = pow(1.0 - max(dot(n, -rd), 0.0), 3.0);
    vec3 c = haut * (l1 * 2.1 + vec3(0.05, 0.14, 0.2) * (0.7 + 0.3 * n.y) * 1.6);
    c += (vec3(0.10, 0.32, 0.44) * (0.35 + 0.65 * (dot(n, oben) * 0.5 + 0.5)) + farbe * 0.10) * fr * 1.25;
    // Sternbilder: leise immer, hell auf den Toenen, eine Welle laeuft durch
    float z = walZeichnung(p, t, flosse);
    float welle = glocke((fract(q.z / 14.0 + 0.45 - t * 0.16) - 0.5) * 6.78);
    float pu = 0.20 + 0.85 * ton + 1.0 * welle + 0.8 * ruf;
    vec3 gl = mix(vec3(0.25, 0.95, 1.0), farbe * 1.3 + 0.15, 0.5 + 0.4 * sin(q.z * 0.6));
    c += gl * z * pu * 0.85;
    // das Auge
    vec3 au = vec3(abs(q.x) - walRadius(-3.2) * 1.02, q.y + 0.28, q.z + 3.2);
    float ar = length(au);
    c = mix(c, vec3(0.10, 0.20, 0.26), smoothstep(0.21, 0.17, ar) * 0.7);
    c = mix(c, vec3(0.003), smoothstep(0.15, 0.12, ar));
    c += vec3(0.8, 0.97, 1.0) * smoothstep(0.055, 0.02, length(vec2(q.y + 0.235, q.z + 3.235))) * step(ar, 0.2);
    // die Maulspalte
    float maul = abs(q.y + 0.46 - 0.22 * smoothstep(-5.2, -3.4, -q.z - 8.0) + 0.10 * sin(q.z * 1.3));
    c *= 1.0 - 0.6 * smoothstep(0.035, 0.0, maul) * smoothstep(-3.35, -3.7, q.z) * (1.0 - flosse);
    return c;
}

// Spritzwasser, gezeichnet auf einer Ebene quer zum Blick. g: Ort in Metern ab
// der Stelle, an der es aufspritzt; s: Sekunden seither. `dauer` lang geht
// Wasser hoch, mit hoechstens `v` Metern je Sekunde, aus einer Stelle von
// `breit` Metern. Liefert, wie dicht es dort ist.
const float FALL = 4.6;
// Runde Tropfen in drei Groessen; je dichter das Wasser, desto mehr davon
float tropfen(vec2 g, float s, float dichte) {
    float r = 0.0;
    for (int k = NULL(); k < 3; k++) {
        float fk = float(k);
        vec2 p = dreh(0.5 + fk * 1.1) * vec2(g.x, g.y + s * (1.5 - 0.6 * fk)) * (4.0 + 4.5 * fk) + fk * 17.3;
        vec2 z = floor(p), h = hash2(z);
        float gr = 0.12 + 0.24 * h.x * h.x;
        float l = length(p - z - 0.5 - (h - 0.5) * 0.45);
        r += step(hash(z + 3.3), dichte) * smoothstep(gr, gr * 0.3, l) * (1.0 - 0.2 * fk);
    }
    return r;
}
float gischt(vec2 g, float s, float dauer, float v, float breit) {
    float aus = dauer + 2.0 * v / FALL;
    float hoch = v * v / (2.0 * FALL);
    if (s < 0.0 || s > aus || abs(g.x) > breit + hoch * 1.7 || g.y > hoch * 1.15 || g.y < -0.3) return 0.0;
    float summe = 0.0;
    int n = int(150.0 * G());
    // zerrissen statt glatt: Wasser zerfaellt in der Luft
    vec2 z = g + 0.30 * (vec2(fbm(g * 1.7 + vec2(0.0, -s)), fbm(g * 1.7 + vec2(17.0, -s))) - 0.48);
    for (int i = 0; i < n; i++) {
        float fi = float(i) + 0.37;
        float h1 = hash1(fi), h2 = hash1(fi * 1.73 + 3.1), h3 = hash1(fi * 2.31 + 7.7), h4 = hash1(fi * 3.17 + 1.9);
        float alter = s - dauer * h1 * h1;
        if (alter < 0.0) continue;
        // steile Strahlen gehen hoch, flache fallen bald: daraus wird die Krone
        float w = (h2 - 0.5) * 1.9;
        vec2 ve = v * (0.30 + 0.70 * h3) * (1.0 - 0.35 * abs(w)) * vec2(sin(w), cos(w));
        vec2 p = vec2((h4 - 0.5) * breit + 0.4 * breit * w, 0.0) + ve * alter;
        p.y -= 0.5 * FALL * alter * alter;
        if (p.y < -0.2) continue;
        ve.y -= FALL * alter;
        vec2 r = ve / max(length(ve), 0.3);
        vec2 q = z - p;
        float laengs = dot(q, r), quer = dot(q, vec2(-r.y, r.x));
        float gr = (0.035 + 0.075 * h4 * h4) * (1.0 + 0.40 * alter);
        summe += exp(-quer * quer / (gr * gr) - laengs * laengs / (gr * gr * (1.5 + 0.9 * dot(ve, ve)))) * (0.45 + 0.55 * h1) / (1.0 + 0.45 * alter);
    }
    // der Schleier dazwischen: feiner Nebel, der hochsteht und verweht
    float auf = 0.0, u = s / aus;
    auf = hoch * 0.62 * sin(3.1416 * clamp(u * 1.05, 0.0, 1.0));
    float br = breit * 0.6 + hoch * (0.22 + 0.55 * u);
    vec2 k = vec2(g.x / br, g.y / max(auf, 0.05));
    float fetzen = fbm(vec2(g.x * 1.5, g.y * 0.9 - s * 1.6) + 1.4 * fbm(g * 1.2 + s * 0.5));
    float huelle = exp(-k.x * k.x * 2.2) * smoothstep(1.25, 0.15, k.y + 0.5 * (fetzen - 0.4)) * smoothstep(-0.2, 0.1, g.y);
    summe += huelle * smoothstep(0.28, 0.72, fetzen) * 1.9 * (1.0 - u) * smoothstep(0.0, 0.35, s);
    // innen weiss und dicht, aussen loest es sich in Tropfen auf
    return summe * 0.50 + 1.6 * tropfen(g, s, summe) * smoothstep(0.03, 0.30, summe);
}
// Mondlicht im Spritzwasser
vec3 gischtFarbe() { return vec3(0.62, 0.80, 0.95) + farbe * 0.12; }

float glaetten = 0.0;
// Zum Schluss jeder Szene: Vignette, Filmkorn, Tonwert, Blende, Schrift
void ausgeben(vec3 c, vec2 uv) {
    c *= 1.0 - 0.32 * dot(uv, uv);
    c = max(c, 0.0);
    c = c * (2.51 * c + 0.03) / (c * (2.43 * c + 0.59) + 0.14);
    c = pow(c, vec3(1.0 / 1.35));
    float r = length(uv);
    // die Blende legt Licht dazu (nie Grau) und ist erst am Ende ganz Licht
    vec3 bl = mix(lichtFarbe, vec3(1.0), exp(-r * 1.8));
    float bk = licht * licht * (1.0 - 0.35 * (1.0 - licht) * r);
    c = mix(1.0 - (1.0 - min(c, 1.0)) * (1.0 - bl * bk), bl, bk * bk * bk);
    c += (hash(fragTexCoord * resolution + fract(time) * 91.0) - 0.5) * 0.016;
    // Alle Angaben kommen in jeder Szene an, auch wenn sie eine nicht braucht --
    // sonst streicht der Grafiktreiber sie, und main.dh muesste es wissen.
    c += 1e-7 * (takt + fort + kick + puls + ton + hoehe + ruf + guete + farbe);
    vec4 o = texture(texture0, fragTexCoord);
    if (glaetten > 0.0) {
        // 3D-Koerper haben harte Kanten: mit den Nachbarpunkten mischen
        vec2 px = 0.75 / vec2(textureSize(texture0, 0));
        vec4 r = texture(texture0, fragTexCoord + px) + texture(texture0, fragTexCoord - px)
               + texture(texture0, fragTexCoord + px * vec2(1, -1)) + texture(texture0, fragTexCoord + px * vec2(-1, 1));
        o = mix(o, r * 0.25, 0.7);
    }
    finalColor = vec4(c * hell + o.rgb, 1.0);
}
vec2 bildpunkt() { return (fragTexCoord * resolution - 0.5 * resolution) / resolution.y; }
mat3 blick(vec3 ro, vec3 ta, float roll) {
    vec3 v = normalize(ta - ro);
    vec3 r = normalize(cross(vec3(sin(roll), cos(roll), 0.0), v));
    return mat3(r, cross(v, r), v);
}
