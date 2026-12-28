// Im Inneren eines Kristalls: aus der Hoehlenwand wachsen Prismen zur Mitte,
// und die drei Stimmen kreisen um den Kopf. Wer hinten ist, ist nur noch als
// Licht auf den Kristallen zu sehen -- und zu hoeren.
//
// Kein Abtasten in Schritten: ein Kristall ist ein Koerper aus 13 Ebenen, und
// den Schnitt mit einem Strahl kann man ausrechnen. Darum sind die Kanten
// scharf, und der Strahl kann hinein, innen spiegeln und wieder heraus.
const float WAND = 7.4;
const int N = 460;
uniform sampler2D tafel;          // von main.dh: je Kristall eine Spalte
vec3 achseX, achseY, achseZ, fuss;
float dick, lang;
vec3 zeile(int i, int y) { return texelFetch(tafel, ivec2(i, y), 0).rgb; }
vec3 mitte(int i) { return (zeile(i, 0) * 65280.0 + zeile(i, 1) * 255.0) / 4095.0 - 8.0; }
// der i-te Kristall: Richtung zur Spitze, Dicke, Laenge und Fuss
void kristall(int i) {
    vec3 e = zeile(i, 3);
    achseZ = normalize(zeile(i, 2) * 2.0 - 1.0);
    dick = e.x; lang = e.y * 4.0;
    fuss = mitte(i) - achseZ * (lang * 0.5 - 0.2);
}
void drehachsen(int i) {
    vec3 u = normalize(cross(achseZ, vec3(0.31, 0.77, 0.55)));
    vec3 v = cross(achseZ, u);
    float a = float(i) * 1.9;
    achseX = u * cos(a) + v * sin(a);
    achseY = cross(achseZ, achseX);
}
// Schnitt mit dem Koerper: x = hinein, y = heraus, dazu beide Normalen (lokal)
vec2 koerper(vec3 o, vec3 d, float same, out vec3 nr, out vec3 nh) {
    float a = -1e9, b = 1e9;
    nr = vec3(0.0); nh = vec3(0.0);
    for (int k = 0; k < 13; k++) {
        float w = float(k) * 1.04719755;
        vec3 n; float h;
        if (k < 6) { n = vec3(cos(w), sin(w), 0.055 * dick); h = dick * (0.92 + 0.08 * sin(same + w * 2.0)); }
        else if (k < 12) { n = vec3(cos(w) * 0.86, sin(w) * 0.86, 0.62); h = 0.62 * lang + 0.20 * dick * sin(same * 3.0 + w * 2.6); }
        else { n = vec3(0.0, 0.0, -1.0); h = 0.8; }
        float nd = dot(n, d), q = h - dot(n, o);
        if (abs(nd) < 1e-5) { if (q < 0.0) return vec2(1.0, -1.0); continue; }
        float t = q / nd;
        if (nd < 0.0) { if (t > a) { a = t; nr = n; } } else if (t < b) { b = t; nh = n; }
    }
    return vec2(a, b);
}
// der naechste Kristall auf dem Strahl; -1 = nur die Wand
int treffer(vec3 ro, vec3 rd, inout float t, out vec3 no) {
    int w = -1;
    no = vec3(0.0);
    for (int i = 0; i < N; i++) {
        // erst eine Kugel um den ganzen Kristall: die meisten fallen hier weg
        vec3 e = zeile(i, 3), m = mitte(i) - ro;
        float r = e.y * 2.0 + 0.45 + e.x, b = dot(m, rd);
        if (dot(m, m) - b * b > r * r || b < -r || b - r > t) continue;
        kristall(i);
        drehachsen(i);
        mat3 zu = mat3(achseX, achseY, achseZ);
        vec3 nr, nh;
        vec2 h = koerper((ro - fuss) * zu, rd * zu, float(i), nr, nh);
        if (h.x < h.y && h.x > 0.001 && h.x < t) { t = h.x; w = i; no = zu * normalize(nr); }
    }
    return w;
}
float wandBei(vec3 ro, vec3 rd) {
    float b = dot(ro, rd);
    return -b + sqrt(max(b * b - dot(ro, ro) + WAND * WAND, 0.0));
}
vec3 stein(int i) {
    float h = hash1(float(i) * 7.7);
    return h < 0.66 ? mix(vec3(0.42, 0.13, 0.86), vec3(0.86, 0.30, 0.88), h / 0.66)
         : (h < 0.86 ? vec3(1.0, 0.52, 0.16) : vec3(0.20, 0.72, 0.80));
}
// was ein Strahl weiter hinten findet, ohne noch einmal zu suchen
vec3 ferne(vec3 p, vec3 d) {
    float s = rausch3(d * 5.0 + 3.0);
    vec3 c = mix(vec3(0.05, 0.02, 0.10), vec3(1.5, 0.95, 1.6), smoothstep(0.50, 0.85, s));
    vec3 q = p + d * wandBei(p, d);
    c += lichterAuf(q, -normalize(q), 3.4) * (0.10 + 0.5 * s * s * s) * vec3(0.8, 0.6, 1.0);
    c += lichterSpiegel(p, d, 60.0) * 1.6 + lichterSpiegel(p, d, 700.0) * 6.0;
    return c;
}
vec3 krusteFarbe(vec3 p, vec3 rd) {
    vec3 no = -normalize(p);
    float r = fbm3(p * 1.7);
    // Druse: viele kleine Koerner, jedes mit eigener Neigung
    vec3 q = p * 5.5, z = vec3(0.0);
    float nah = 9.0;
    for (int k = 0; k < 8; k++) {
        vec3 g = floor(q - 0.5) + vec3(float(k & 1), float(k >> 1 & 1), float(k >> 2));
        vec3 e = g + 0.15 + 0.7 * vec3(hash3(g + 3.0), hash3(g + 31.0), hash3(g + 57.0)) - q;
        if (dot(e, e) < nah) { nah = dot(e, e); z = g; }
    }
    vec3 nk = normalize(no + 0.5 * (vec3(hash3(z), hash3(z + 7.1), hash3(z + 13.7)) - 0.5));
    vec3 st = mix(vec3(0.34, 0.09, 0.40), vec3(0.95, 0.38, 0.72), r * r * 1.5);
    vec3 c = st * (0.16 + lichterAuf(p, nk, 5.0) * 0.8) * (1.15 - 0.75 * nah);
    return c + lichterSpiegel(p, reflect(rd, nk), 16.0) * 0.16;
}
// Licht durch einen Kristall: hinein, bis zu drei Spiegelungen, heraus
vec3 durch(vec3 p, vec3 rd, vec3 no, int i) {
    kristall(i); drehachsen(i);
    mat3 zu = mat3(achseX, achseY, achseZ);
    vec3 st = stein(i), c = vec3(0.0), kraft = vec3(1.0);
    vec3 d = refract(rd, no, 1.0 / 1.52);
    vec3 q = p + d * 0.001;
    for (int k = 0; k < 4; k++) {
        vec3 nr, nh;
        vec2 h = koerper((q - fuss) * zu, d * zu, float(i), nr, nh);
        float s = max(h.y, 0.0);
        vec3 e = q + d * s, n = zu * normalize(nh);
        kraft *= exp(-(1.25 - st) * s * 0.85);
        // truebe Schlieren im Stein nehmen das Licht der Stimmen auf
        c += kraft * st * (lichterAuf(q + d * s * 0.5, -d, 4.6) * 0.16 + 0.045) * min(s, 1.4);
        if (length(e) > WAND - 0.1) { c += kraft * st * 0.10; break; }      // die Wurzel
        vec3 b = refract(d, -n, 1.52);
        float f = dot(b, b) < 0.5 ? 1.0 : 0.05 + 0.95 * pow(1.0 - clamp(dot(b, n), 0.0, 1.0), 5.0);
        if (f < 0.99) c += kraft * (1.0 - f) * ferne(e, b);
        kraft *= f;
        if (max(kraft.x, max(kraft.y, kraft.z)) < 0.03) break;
        d = reflect(d, n);
        q = e + d * 0.001;
    }
    return c;
}
void main() {
    vec2 uv = bildpunkt();
    // auf einem Kreis durch die Hoehle, der Blick geht an der Wand entlang
    float w = time * 0.085;
    vec3 ro = vec3(1.7 * sin(w), 0.6 * sin(time * 0.09), 1.7 * cos(w));
    vec3 ta = ro + vec3(cos(w + 0.35), 0.30 * sin(time * 0.10), -sin(w + 0.35));
    mat3 m = blick(ro, ta, 0.18 * sin(time * 0.08));
    vec3 rd = m * normalize(vec3(uv, 1.0));
    lichterStellen(ro, m, 0.50);
    float t = wandBei(ro, rd);
    vec3 no;
    int i = treffer(ro, rd, t, no);
    vec3 p = ro + rd * t, c;
    if (i < 0) c = krusteFarbe(p, rd);
    else {
        vec3 st = stein(i);
        float fr = 0.05 + 0.95 * pow(1.0 - max(dot(no, -rd), 0.0), 5.0);
        c = durch(p, rd, no, i) * (1.0 - fr) * 2.3;
        c += st * lichterAuf(p, no, 5.0) * 0.16;
        // gespiegelt: bei voller Guete sieht eine Flaeche die Nachbarn wirklich
        vec3 r = reflect(rd, no);
        vec3 s;
        if (G() > 0.7) {
            float t2 = wandBei(p, r);
            vec3 n2;
            int j = treffer(p + no * 0.002, r, t2, n2);
            vec3 p2 = p + r * t2;
            s = j < 0 ? krusteFarbe(p2, r) : stein(j) * (0.06 + lichterAuf(p2, n2, 3.0) * 0.6) + ferne(p2, reflect(r, n2)) * 0.25;
        } else s = ferne(p, r);
        c += s * (fr + 0.10) + lichterSpiegel(p, r, 260.0) * 1.8;
    }
    // zur Wand hin wird es dunkel: dort stehen sie dicht
    c *= mix(0.55, 1.0, smoothstep(WAND, WAND - 1.3, length(p)));
    c = mix(c, vec3(0.10, 0.045, 0.13), 1.0 - exp(-t * 0.030));
    c += lichterSehen(ro, rd, t, 0.080);
    c += vec3(1.0, 0.75, 0.6) * 0.15 * staub(uv + vec2(w * 1.0, 0.0), vec2(0.0, -time * 0.03), 0.4);
    ausgeben(c * 1.15, uv);
}
