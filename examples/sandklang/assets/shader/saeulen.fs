// Ein Feld aus sechseckigen Saeulen, weiss wie Porzellan. Lange Wellen gehen
// hindurch, und wo eine Stimme fliegt, neigt sich das Feld vor ihr.
const vec2 HE = vec2(1.0, 1.7320508);
const float WE = 0.62;            // Weite einer Zelle
vec4 zelle(vec2 p) {              // xy: Lage in der Zelle, zw: Mitte
    p /= WE;
    vec2 a = mod(p, HE) - HE * 0.5, b = mod(p - HE * 0.5, HE) - HE * 0.5;
    vec2 g = dot(a, a) < dot(b, b) ? a : b;
    // die Mitte ganzzahlig: der Zufall je Saeule (hash) kippte sonst schon bei
    // einem Rechenfehler in der letzten Stelle, und ganze Saeulen flimmerten
    vec2 mi = round((p - g) / (HE * 0.5)) * HE * 0.5;
    return vec4(p - mi, mi) * WE;
}
float los(vec2 c) { return hash(round(c / (WE * HE * 0.5)) + 0.5); }
float hoch(vec2 c) {
    float h = 0.95 * sin(c.x * 0.21 + time * 0.42 + 1.4 * sin(c.y * 0.11 - time * 0.13));
    h += 0.75 * sin(c.y * 0.27 - time * 0.55 + 1.1 * sin(c.x * 0.16));
    h += 0.28 * sin(length(c - vec2(0.0, 40.0)) * 0.9 - time * 1.1);
    h += 0.22 * los(c);
    for (int i = 0; i < 3; i++) {
        vec2 d = c - L[i].xz;
        float q = dot(d, d);
        // eine Mulde unter der Stimme und ein Ring darum
        h += (-1.5 * exp(-q * 0.42) + 0.55 * exp(-pow(sqrt(q) - 2.7, 2.0) * 0.9)) * (0.45 + 0.55 * LG[i]);
    }
    return h;
}
float sechs(vec2 q) { q = abs(q); return max(q.x, q.x * 0.5 + q.y * 0.8660254); }
void main() {
    vec2 uv = bildpunkt();
    float f = takt - 104.0;
    float zz = time * 2.4;
    vec3 ro = vec3(3.0 * sin(time * 0.10), 3.6 + 0.8 * sin(time * 0.13), zz);
    vec3 ta = ro + vec3(1.6 * sin(time * 0.12 + 0.5), -1.75 - 0.5 * sin(time * 0.13), 5.2);
    mat3 m = blick(ro, ta, 0.10 * sin(time * 0.09));
    vec3 rd = m * normalize(vec3(uv, 1.12));
    // die Lichter bleiben, wo man sie hoert, schweben aber ueber dem Feld
    lichterStellen(ro, m, 1.0);
    for (int i = 0; i < 3; i++) L[i].y = max(L[i].y, 1.9 + 0.3 * float(i));
    // von Zelle zu Zelle: jede Saeule wird genau getroffen
    vec3 no = vec3(0, 1, 0);
    float t = rd.y < 0.0 ? max((3.6 - ro.y) / rd.y, 0.0) : 0.0;
    bool da = false;
    vec4 ze = vec4(0.0);
    float h = 0.0;
    vec3 sn = vec3(0.0);
    int n = int(110.0 * G());
    for (int i = 0; i < n; i++) {
        vec3 p = ro + rd * t;
        if (t > 60.0 || (p.y > 3.7 && rd.y >= 0.0)) break;
        ze = zelle(p.xz);
        h = hoch(ze.zw);
        if (p.y < h && i > 0) { da = true; no = sn; break; }
        // Austritt aus der Zelle: drei Kantenpaare
        float ta2 = 1e5;
        for (int k = 0; k < 3; k++) {
            vec2 e = k == 0 ? vec2(1.0, 0.0) : (k == 1 ? vec2(0.5, 0.8660254) : vec2(-0.5, 0.8660254));
            float v = dot(rd.xz, e), a = dot(ze.xy, e);
            if (abs(v) < 0.004) continue;
            // ein Hauch ueber die Kante hinaus, senkrecht zu ihr gemessen
            float s = max((0.5 * WE + 0.0009 - a * sign(v)) / abs(v), 0.0005);
            if (s < ta2) { ta2 = s; sn = -vec3(e.x, 0.0, e.y) * sign(v); }
        }
        // vorher schon auf dem Deckel?
        float td = (h - p.y) / rd.y;
        if (rd.y < 0.0 && td < ta2) { t += td; no = vec3(0, 1, 0); da = true; break; }
        t += ta2;
    }
    vec3 himl = mix(vec3(1.00, 0.55, 0.42), vec3(0.20, 0.30, 0.62), smoothstep(-0.02, 0.38, rd.y));
    vec3 c = himl;
    float tb = 60.0;
    if (da) {
        tb = t;
        vec3 p = ro + rd * t;
        ze = zelle(p.xz);
        if (no.y < 0.5) ze = zelle(p.xz - no.xz * 0.02);
        h = hoch(ze.zw);
        float ra = 0.5 * WE - sechs(ze.xy);
        // Fase am Rand des Deckels
        if (no.y > 0.5) {
            vec2 q = ze.xy, gr = vec2(sechs(q + vec2(0.01, 0)) - sechs(q - vec2(0.01, 0)), sechs(q + vec2(0, 0.01)) - sechs(q - vec2(0, 0.01)));
            no = normalize(vec3(gr.x * 50.0 * smoothstep(0.045, 0.0, ra) * 1.1, 1.0, gr.y * 50.0 * smoothstep(0.045, 0.0, ra) * 1.1));
        }
        // Verdeckung: wie weit die Nachbarn ueberragen
        float ao = 1.0;
        for (int k = 0; k < 6; k++) {
            float w = float(k) * 1.0471976;
            vec2 e = vec2(cos(w), sin(w));
            float dh = hoch(ze.zw + e * WE) - p.y;
            float d = 0.5 * WE - dot(ze.xy, e) + 0.04;
            ao -= 0.24 * clamp(dh / (d + 0.35), 0.0, 1.0) * (dot(no.xz, e) > -0.5 ? 1.0 : 0.2);
        }
        ao = clamp(ao, 0.12, 1.0);
        if (no.y < 0.5) ao *= 0.40 + 0.60 * smoothstep(-1.3, 0.1, p.y - h);
        vec3 son = normalize(vec3(-0.75, 0.42, 0.62));
        float sch = 1.0;
        for (int k = 1; k <= int(12.0 * G()); k++) {
            vec3 q = p + son * float(k) * 0.34 + no * 0.03;
            sch = min(sch, 1.0 - smoothstep(-0.02, 0.10, hoch(zelle(q.xz).zw) - q.y));
        }
        vec3 po = vec3(0.90, 0.87, 0.85) * (0.93 + 0.10 * los(ze.zw));
        // jede dreissigste ist vergoldet
        float gold = step(0.967, los(ze.zw + 60.0 * WE * HE));
        po = mix(po, vec3(1.0, 0.64, 0.26), gold);
        c = po * (vec3(1.75, 1.10, 0.68) * max(dot(no, son), 0.0) * sch + vec3(0.15, 0.20, 0.42) * ao * (0.55 + 0.45 * no.y));
        vec3 r = reflect(rd, no);
        float fr = 0.05 + 0.9 * pow(1.0 - max(dot(no, -rd), 0.0), 5.0);
        c += mix(vec3(fr), po * 0.8, gold) * mix(vec3(0.95, 0.72, 0.66), vec3(0.65, 0.75, 0.95), clamp(r.y, 0.0, 1.0)) * ao * 0.7;
        c += pow(max(dot(r, son), 0.0), 90.0) * sch * vec3(1.6, 1.3, 1.0);
        c += po * lichterAuf(p, no, 2.0) * 0.95 * (0.25 + 0.75 * ao);
        c += lichterSpiegel(p, r, 70.0) * (0.55 + gold);
        c = mix(c, vec3(0.96, 0.54, 0.43), 1.0 - exp(-pow(t * 0.030, 2.2)));
    }
    c += lichterSehen(ro, rd, tb, 0.17) * vec3(1.0);
    ausgeben(c * 0.86, uv);
}
