// Die schwingende Platte: `sand` ist die Dichte der sechzigtausend Koerner, die
// main.dh huepfen laesst. Hier wird daraus ein Relief mit Licht und Schatten.
uniform sampler2D sand;
const float SEITE = 3.4;          // halbe Kantenlaenge
float dichteRoh(vec2 q) { return texture(sand, q).r; }
float dichte(vec2 p) {
    vec2 q = p / (2.0 * SEITE) + 0.5;
    if (min(q.x, q.y) < 0.0 || max(q.x, q.y) > 1.0) return 0.0;
    // zwei Ringe um den Punkt: Koerner rollen an steilen Haengen herunter
    float s = dichteRoh(q) * 1.4;
    for (int i = 0; i < 6; i++) {
        float w = float(i) * 1.0471976;
        vec2 e = vec2(cos(w), sin(w)) / 512.0;
        s += dichteRoh(q + e * 1.8) + 0.7 * dichteRoh(q + e.yx * 3.6);
    }
    return s / 11.6;
}
float hoch(vec2 p) { return 0.26 * (1.0 - exp(-dichte(p) * 3.6)); }
vec3 raum(vec3 r) {
    vec3 c = mix(vec3(0.030, 0.022, 0.035), vec3(0.10, 0.065, 0.09), smoothstep(-0.1, 0.9, r.y));
    // ein grosses, weiches Fensterlicht
    c += vec3(1.5, 1.05, 0.72) * smoothstep(0.55, 0.0, length(r.xz - vec2(-0.45, 0.55)) ) * step(0.0, r.y);
    return c;
}
void main() {
    vec2 uv = bildpunkt();
    float f = takt - 48.0;
    float w = 0.35 + time * 0.045;
    // Die Lichter kreisen vor dem Hoerer (Mitte z = 6,2 m) -- dort liegt die Platte
    float steil = 0.60 + 0.22 * sin(f * 0.39);
    float ab = 6.2;
    vec3 ro = ab * vec3(cos(w) * cos(steil), sin(steil), sin(w) * cos(steil));
    mat3 m = blick(ro, vec3(0.0, 0.10, 0.0), 0.0);
    vec3 rd = m * normalize(vec3(uv, 1.12));
    lichterStellen(ro, m, 1.0);
    // sie schweben dicht ueber der Platte statt schraeg durch sie hindurch
    for (int i = 0; i < 3; i++) L[i].y = 0.75 + 0.35 * L[i].y * 0.2 + 0.25 * float(i);
    vec3 c = raum(rd) * 0.75;
    float tb = 60.0;
    // Boden tief unten, dunkel spiegelnd
    float tp = (0.32 - ro.y) / rd.y;
    float tu = -ro.y / rd.y;
    vec3 a = ro + rd * tp;
    bool da = false;
    vec3 p = a;
    float t = tp;
    if (rd.y < 0.0) {
        // durch die duenne Schicht ueber der Platte
        int n = int(54.0 * G());
        float dt = (tu - tp) / float(n), vor = 1.0;
        for (int i = 0; i <= n; i++) {
            p = ro + rd * t;
            float d = p.y - hoch(p.xz);
            if (d < 0.0) { t -= dt * clamp(d / (d - vor), 0.0, 1.0); p = ro + rd * t; da = true; break; }
            vor = d;
            t += dt;
        }
        if (!da) { t = tu; p = ro + rd * tu; }
        float rand = max(abs(p.x), abs(p.z)) - SEITE;
        if (rand < 0.0) {
            tb = t;
            float e = 0.016;
            float h0 = hoch(p.xz);
            vec3 no = normalize(vec3(hoch(p.xz - vec2(e, 0)) - hoch(p.xz + vec2(e, 0)), 2.0 * e, hoch(p.xz - vec2(0, e)) - hoch(p.xz + vec2(0, e))));
            float sa = smoothstep(0.012, 0.07, h0);
            // Metall: gebuerstet, dunkelblau angelassen
            vec3 re = reflect(rd, vec3(0, 1, 0));
            float bu = rausch(vec2(p.x * 3.0, p.z * 220.0)) - 0.5;
            float fr = 0.25 + 0.75 * pow(1.0 - max(-rd.y, 0.0), 3.0);
            vec3 me = vec3(0.012, 0.015, 0.026) + raum(normalize(re + vec3(0, 0, bu * 0.10))) * fr * 0.22;
            me += lichterSpiegel(p, normalize(re + vec3(0, 0, bu * 0.05)), 260.0) * 1.1 + lichterSpiegel(p, re, 24.0) * 0.12;
            me += lichterAuf(p, vec3(0, 1, 0), 1.2) * vec3(0.030, 0.034, 0.045);
            // die Schwingung selbst, als leiser Schimmer
            // Sand
            vec3 son = normalize(vec3(-0.75, 0.46, 0.45));
            float sch = 1.0;
            for (int i = 1; i <= 10; i++) {
                float s = float(i) * 0.050;
                sch = min(sch, 1.0 - smoothstep(0.0, 0.10, hoch(p.xz + son.xz * s) - h0 - son.y * s));
            }
            float korn = hash(floor(p.xz * 105.0));
            vec3 go = mix(vec3(0.80, 0.46, 0.17), vec3(1.0, 0.74, 0.38), korn);
            vec3 sc = go * (vec3(1.7, 1.25, 0.85) * max(dot(no, son), 0.0) * sch + vec3(0.13, 0.10, 0.15));
            sc += go * lichterAuf(p, no, 1.25) * 0.85;
            sc += vec3(1.0, 0.8, 0.5) * pow(korn, 22.0) * 1.6 * (0.3 + sch);
            c = mix(me * (0.55 + 0.45 * sch), sc, sa);
            // Kante der Platte
            c += vec3(0.9, 0.6, 0.35) * smoothstep(-0.03, 0.0, rand) * 0.5;
        } else {
            float tief = (-1.6 - ro.y) / rd.y;
            vec3 q = ro + rd * tief;
            float sd = length(max(abs(q.xz) - SEITE * 0.75, 0.0));
            c = vec3(0.045, 0.030, 0.035) * (0.25 + 0.75 * smoothstep(0.0, 4.0, sd));
            c += lichterAuf(q, vec3(0, 1, 0), 2.4) * vec3(0.05, 0.035, 0.035);
            c = mix(c, raum(vec3(rd.x, 0.02, rd.z)) * 0.75, 1.0 - exp(-max(tief - 7.0, 0.0) * 0.06));
        }
    }
    c += lichterSehen(ro, rd, tb, 0.13);
    c += vec3(1.0, 0.75, 0.45) * 0.22 * staub(uv, vec2(time * 0.03, -time * 0.05), 0.4);
    ausgeben(c, uv);
}
