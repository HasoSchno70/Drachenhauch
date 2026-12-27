// Im Inneren einer Uhr: Raeder aus Messing greifen ineinander, davor schwingt
// das Pendel. Ganz links und ganz rechts steht es auf dem Tick und dem Tack.
float zahnrad(vec2 p, float R, float N, float w, float art) {
    float r = length(p), a = atan(p.y, p.x) + w;
    float za = abs(fract(a * N / 6.28318) - 0.5) * 2.0;      // 1 Zahnmitte
    float d = r - R - 0.062 * R * (smoothstep(0.30, 0.62, za) * 2.0 - 1.0) * 1.0;
    d *= 0.75;
    // Speichen
    float sp = art < 0.5 ? 5.0 : (art < 1.5 ? 6.0 : 3.0);
    float b = (fract(a * sp / 6.28318) - 0.5) * 6.28318 / sp;
    float speiche = abs(sin(b) * r) - (0.050 + 0.035 * r / R) * R;
    if (cos(b) < 0.0) speiche = 1.0;
    float loch = max(r - 0.74 * R, 0.24 * R - r);
    loch = max(loch, -speiche);
    if (art > 1.5) {
        // Scheibe mit runden Loechern
        float c = (fract(a * 6.0 / 6.28318) - 0.5) * 6.28318 / 6.0;
        loch = length(vec2(cos(c), sin(c)) * r - vec2(0.52 * R, 0.0)) - 0.17 * R;
    }
    d = max(d, -loch);
    return max(d, 0.07 * R - r);
}
float RW;                 // Drehung der Raeder in diesem Bild
float matId;
float stoff;              // Zufallszahl des getroffenen Rades
float LS;
// Eine Lage Raeder im Gitter mit Weite w: Nachbarn drehen gegeneinander
float lage(vec3 p, float w, float dick, float keim) {
    vec2 g = p.xy / w;
    vec2 z = floor(g);
    float d = 1e5;
    for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
        vec2 c = z + vec2(i, j);
        vec2 q = p.xy - (c + 0.5) * w;
        if (dot(q, q) > w * w * 0.62) continue;
        float sg = mod(c.x + c.y, 2.0) < 0.5 ? 1.0 : -1.0;
        float N = 24.0;
        float dr = sg * RW / w + (sg < 0.0 ? 3.14159 / N : 0.0);
        float art = floor(hash(c + keim) * 2.99);
        float f = zahnrad(q, w * 0.5, N, dr, art);
        float dk = dick * (0.8 + 0.4 * hash(c + keim + 5.0));
        vec2 e = vec2(f, abs(p.z) - dk);
        float k = min(max(e.x, e.y), 0.0) + length(max(e, 0.0)) - 0.012;
        // Achse
        k = min(k, max(length(q) - 0.075 * w, abs(p.z) - dk * 3.4));
        if (k < d) { d = k; LS = hash(c + keim + 9.0); }
    }
    return d;
}
vec3 PE;                  // Pendel: Lage der Linse
vec2 PR;                  // und die Richtung seiner Stange
float map(vec3 p) {
    float d = lage(p, 2.4, 0.13, 1.0);
    stoff = LS;
    float e = lage(p - vec3(0.9, 0.7, 1.15), 3.9, 0.17, 7.0);
    if (e < d) { d = e; stoff = LS; }
    e = lage(p - vec3(-1.1, 0.4, -1.0), 5.6, 0.10, 13.0);
    if (e < d) { d = e; stoff = LS; }
    d = min(d, 2.9 - p.z);
    matId = 0.0;
    vec3 q = p - PE;
    float li = max(length(q.xy) - 0.62, abs(q.z) - 0.10 * sqrt(max(1.0 - dot(q.xy, q.xy) / 0.45, 0.05))) * 0.8;
    vec2 ha = vec2(p.x - PE.x, p.y - PE.y);
    vec2 ri = PR;
    float a = clamp(dot(ha, ri), 0.0, 12.0);
    li = min(li, length(vec3(ha - ri * a, q.z)) - 0.035);
    if (li < d) { d = li; matId = 1.0; }
    return d;
}
vec3 nor(vec3 p) {
    vec3 n = vec3(0.0);
    for (int i = 0; i < 4; i++) {
        vec3 s = 0.5773 * (2.0 * vec3(float((i + 3) >> 1 & 1), float(i >> 1 & 1), float(i & 1)) - 1.0);
        n += s * map(p + s * 0.003);
    }
    return normalize(n);
}
// Was das Metall spiegelt: eine dunkle Halle mit warmen Fenstern
vec3 halle(vec3 r) {
    vec3 c = mix(vec3(0.05, 0.035, 0.04), vec3(0.17, 0.09, 0.06), r.y * 0.5 + 0.5);
    float f = smoothstep(0.25, 0.75, sin(r.x * 5.0 + 1.0)) * smoothstep(0.05, 0.55, r.y) ;
    c += vec3(2.2, 1.35, 0.66) * f;
    c += vec3(0.18, 0.40, 0.46) * smoothstep(0.1, 0.9, -r.x) * smoothstep(0.5, -0.4, r.y);
    return c;
}
void main() {
    vec2 uv = bildpunkt();
    RW = time * 0.55;
    // das Pendel: eine Schwingung je Takt, links auf der Eins, rechts auf der Drei
    float ph = -cos(takt * 6.28318);
    float f = takt - 32.0;
    vec3 ro = vec3(f * 0.52 - 4.0 + 0.8 * sin(time * 0.11), 1.2 + 1.1 * sin(time * 0.13), -7.6 + 1.8 * sin(time * 0.10 + 1.0) - 1.5 * (1.0 - smoothstep(0.0, 3.0, f)));
    vec3 ta = vec3(ro.x + 0.9 * sin(time * 0.16), 0.5 + 0.5 * sin(time * 0.09), 0.4);
    mat3 m = blick(ro, ta, 0.09 * sin(time * 0.12));
    vec3 rd = m * normalize(vec3(uv, 1.25));
    PE = vec3(ro.x + 0.2 + 1.9 * ph, -0.75 + 0.26 * ph * ph, -1.75);
    PR = normalize(vec2(-1.9 * ph, 9.0));
    lichterStellen(ro, m, 0.80);
    float t = 1.0;
    int n = int(120.0 * G());
    for (int i = 0; i < n; i++) {
        float d = map(ro + rd * t);
        if (d < 0.0012 * t || t > 30.0) break;
        t += d * 0.85;
    }
    vec3 p = ro + rd * t;
    map(p); float id = matId, sf = stoff;
    vec3 no = nor(p);
    vec3 ref = reflect(rd, no);
    bool wandda = p.z > 2.85;
    // Messing: gebuerstet, an den Kanten blank
    vec3 mes = sf < 0.45 ? vec3(0.90, 0.58, 0.22) : (sf < 0.75 ? vec3(0.82, 0.36, 0.20) : vec3(0.42, 0.42, 0.47));
    if (id > 0.5) {
        // die Linse des Pendels: gedreht, mit Rillen
        mes = vec3(0.95, 0.70, 0.36);
        vec2 q = p.xy - PE.xy;
        no = normalize(no + vec3(q * 0.9 + normalize(q + 1e-4) * 0.10 * sin(length(q) * 95.0), 0.0) * step(length(q), 0.6));
        ref = reflect(rd, no);
    }
    float rau = rausch(p.xy * 6.0) * 0.6 + 0.4 * rausch(p.xy * 40.0);
    mes *= 0.72 + 0.4 * rau;
    float ao = clamp(map(p + no * 0.35) / 0.35, 0.0, 1.0) * 0.5 + 0.5 * clamp(map(p + no * 1.0) / 1.0, 0.0, 1.0);
    vec3 son = normalize(vec3(-0.55, 0.75, -0.65));
    float sch = 1.0, s = 0.06;
    for (int i = 0; i < int(28.0 * G()); i++) {
        float d = map(p + no * 0.01 + son * s);
        sch = min(sch, 9.0 * d / s);
        if (sch < 0.01 || s > 5.0) break;
        s += clamp(d, 0.03, 0.4);
    }
    sch = clamp(sch, 0.0, 1.0);
    vec3 c;
    if (wandda) {
        // die Rueckwand: dunkles Holz mit Einlagen
        float ring = 0.5 + 0.5 * sin(length(p.xy - vec2(0.0, 0.5)) * 9.0);
        c = vec3(0.075, 0.040, 0.030) * (0.7 + 0.6 * fbm(p.xy * vec2(1.0, 6.0)));
        c += vec3(0.20, 0.11, 0.045) * smoothstep(0.93, 1.0, ring) * 0.5;
        c *= 0.25 + 1.5 * sch * max(dot(no, son), 0.0) + 0.4 * ao;
    } else {
        float fr = pow(1.0 - max(dot(no, -rd), 0.0), 4.0);
        float dif = max(dot(no, son), 0.0) * sch;
        // Drehspuren: der Glanz zieht sich zu Strahlen
        c = mes * (dif * vec3(1.5, 1.15, 0.8) * 0.75 + 0.10 * ao);
        c += mix(mes, vec3(1.0), fr) * halle(normalize(ref + (rau - 0.5) * 0.16)) * (0.25 + 0.75 * ao) * 0.85;
        c += mes * vec3(1.7, 1.25, 0.8) * pow(max(dot(ref, son), 0.0), 34.0) * sch * 1.8;
        c += mes * lichterSpiegel(p, ref, 22.0) * 1.7 * ao;
    }
    c += (wandda ? vec3(0.22, 0.13, 0.09) : mes) * lichterAuf(p, no, 1.35) * 0.55 * (0.3 + 0.7 * ao);
    c = mix(c, vec3(0.060, 0.034, 0.030), 1.0 - exp(-max(t - 6.0, 0.0) * 0.09));
    // Licht faellt schraeg durch die Raeder
    float bahn = 0.0, l = 1.2 + 0.3 * hash(fragTexCoord * resolution);
    int nb = int(16.0 * G());
    float st = max(min(t, 11.0) - 1.2, 0.0) / float(nb);
    for (int i = 0; i < nb; i++) {
        vec3 q = ro + rd * l;
        vec2 k = q.xy + q.z * vec2(0.85, -1.15);
        bahn += smoothstep(0.50, 0.95, rausch(k * 0.9 + 3.0)) * st;
        l += st;
    }
    c += vec3(1.0, 0.68, 0.36) * bahn * 0.034;
    c += lichterSehen(ro, rd, t, 0.13);
    c += vec3(1.0, 0.8, 0.5) * 0.34 * staub(uv + ro.xy * 0.12, vec2(time * 0.03, -time * 0.05), 0.45);
    ausgeben(c, uv);
}
