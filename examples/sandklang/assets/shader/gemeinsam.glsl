#version 330
// Was alle Szenen teilen: Angaben vom Programm, Rauschen, die drei Lichter und
// der Uebergang durch Licht. main.dh setzt diesen Text vor jede Szene.
in vec2 fragTexCoord;
uniform sampler2D texture0;
uniform vec2 resolution;
uniform float time;      // Sekunden Musik
uniform float takt;      // Takte, mit Nachkommastellen
uniform float fort;      // 0..1 durch die Szene
uniform vec3 k0;         // wo die drei Stimmen sind, vom Hoerer aus gesehen:
uniform vec3 k1;         // x rechts, y oben, z vorn. Genau dort hoert man sie.
uniform vec3 k2;
uniform vec3 glanz;      // wie hell jede gerade klingt
uniform float hell;      // Ein- und Ausblenden
uniform float licht;     // Blende durch Licht, 0..1
uniform vec3 lichtFarbe;
uniform float guete;     // 1 = volle Schrittzahl
out vec4 finalColor;

float G() { return guete > 0.0 ? guete : 1.0; }
mat2 dreh(float a) { float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }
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
    for (int i = 0; i < 5; i++) { s += a * rausch(p); p = mat2(1.6, 1.2, -1.2, 1.6) * p + 3.7; a *= 0.5; }
    return s;
}
float fbm3(vec3 p) {
    float s = 0.0, a = 0.5;
    for (int i = 0; i < 4; i++) { s += a * rausch3(p); p = p * 2.07 + vec3(1.7, 9.2, 3.3); a *= 0.5; }
    return s;
}
float smin(float a, float b, float k) { float h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0); return mix(b, a, h) - k * h * (1.0 - h); }

// --- Die drei Lichter --------------------------------------------------------
// lichterStellen setzt sie in die Welt: ro Auge, m Blick, s Massstab der Szene
vec3 L[3];
vec3 LF[3];
float LG[3];
void lichterStellen(vec3 ro, mat3 m, float s) {
    L[0] = ro + m * (k0 * s); L[1] = ro + m * (k1 * s); L[2] = ro + m * (k2 * s);
    LF[0] = vec3(1.0, 0.58, 0.16); LF[1] = vec3(0.10, 0.92, 0.80); LF[2] = vec3(1.0, 0.22, 0.50);
    LG[0] = 0.35 + glanz.x; LG[1] = 0.35 + glanz.y; LG[2] = 0.35 + glanz.z;
}
// Ihr Licht auf einer Flaeche am Punkt p; reich = wie weit es traegt
vec3 lichterAuf(vec3 p, vec3 n, float reich) {
    vec3 c = vec3(0.0);
    for (int i = 0; i < 3; i++) {
        vec3 d = L[i] - p;
        float q = dot(d, d) / (reich * reich);
        c += LF[i] * LG[i] * max(dot(n, normalize(d)) * 0.8 + 0.2, 0.0) / (0.15 + q * 3.0);
    }
    return c;
}
// Ihr Spiegelbild in Richtung r
vec3 lichterSpiegel(vec3 p, vec3 r, float haerte) {
    vec3 c = vec3(0.0);
    for (int i = 0; i < 3; i++) c += LF[i] * LG[i] * pow(max(dot(r, normalize(L[i] - p)), 0.0), haerte);
    return c;
}
// Die Lichter selbst auf dem Strahl bis tmax: ein Kern und ein Hof
vec3 lichterSehen(vec3 ro, vec3 rd, float tmax, float gr) {
    vec3 c = vec3(0.0);
    for (int i = 0; i < 3; i++) {
        vec3 d = L[i] - ro;
        float b = dot(d, rd);
        float q = length(d - rd * max(b, 0.0)) / gr;
        // was dahinter liegt, verdeckt den Kern weich und den Hof halb
        float vorn = smoothstep(-0.10, 0.35, b / length(d));
        float frei = smoothstep(-gr, gr, tmax - b) * vorn;
        vec3 kern = LF[i] * 1.7 * smoothstep(1.0, 0.70, q) + vec3(2.2) * smoothstep(0.75, 0.0, q);
        c += (kern + LF[i] * (0.95 / (1.0 + q * q * 0.9) + 0.16 / (1.0 + q * 0.6)) * (0.3 + LG[i])) * frei;
        c += LF[i] * LG[i] * 0.035 / (1.0 + q * 0.35) * (vorn - frei);
    }
    return c;
}

// Schwebender Staub: drei Ebenen kleiner Lichtpunkte, die vorbeiziehen
float staub(vec2 uv, vec2 zug, float dichte) {
    float s = 0.0;
    for (int k = 0; k < 3; k++) {
        float fk = float(k);
        vec2 p = uv * (4.0 + fk * 5.0) + zug * (2.4 - fk * 0.7) + fk * 17.3;
        vec2 z = floor(p);
        vec2 h = hash2(z);
        vec2 f = fract(p) - 0.5 - (h - 0.5) * 0.75;
        float gr = 0.010 + 0.022 * h.x * h.x;
        s += step(1.0 - dichte, hash(z + 7.7)) * smoothstep(gr * 2.2, 0.0, length(f)) * (0.5 + 0.5 * sin(time * (0.6 + h.y) + h.x * 40.0)) * (1.0 - fk * 0.22);
    }
    return s;
}

// Zum Schluss jeder Szene: Vignette, Filmkorn, Tonwert, Blende, Schrift
void ausgeben(vec3 c, vec2 uv) {
    c *= 1.0 - 0.30 * dot(uv, uv);
    c = max(c, 0.0);
    c = c * (2.51 * c + 0.03) / (c * (2.43 * c + 0.59) + 0.14);
    c = pow(c, vec3(1.0 / 1.18));
    float r = length(uv);
    // die Blende legt Licht dazu (nie Grau) und ist erst am Ende ganz Licht
    vec3 bl = mix(lichtFarbe, vec3(1.0), exp(-r * 1.8));
    float bk = licht * licht * (1.0 - 0.35 * (1.0 - licht) * r);
    c = mix(1.0 - (1.0 - min(c, 1.0)) * (1.0 - bl * bk), bl, bk * bk * bk);
    c += (hash(fragTexCoord * resolution + fract(time) * 91.0) - 0.5) * 0.016;
    // Alle Angaben kommen in jeder Szene an, auch wenn sie eine nicht braucht --
    // sonst streicht der Grafiktreiber sie, und main.dh muesste es wissen.
    c += 1e-7 * (takt + fort + guete + k0 + k1 + k2 + glanz);
    vec4 o = texture(texture0, fragTexCoord);
    // hinter der Schrift wird es dunkler, sonst ginge sie auf Hellem unter
    float sch = 0.0;
    for (int i = 0; i < 16; i++) {
        float w = float(i) * 2.399963, a = 0.0011 * float(i + 1);
        sch += texture(texture0, fragTexCoord + vec2(cos(w) * resolution.y / resolution.x, sin(w)) * a).r;
    }
    c *= 1.0 - 0.62 * min(sch * 0.16, 1.0);
    finalColor = vec4(c * hell + o.rgb, 1.0);
}
vec2 bildpunkt() { return (fragTexCoord * resolution - 0.5 * resolution) / resolution.y; }
mat3 blick(vec3 ro, vec3 ta, float roll) {
    vec3 v = normalize(ta - ro);
    vec3 r = normalize(cross(vec3(sin(roll), cos(roll), 0.0), v));
    return mat3(r, cross(v, r), v);
}
