// Hinab: der Blick geht erst hinauf zur Unterseite des Meeres, wo der Mond in
// den Wellen zerfliesst, dann langsam nach vorn ins Dunkel. Weit oben zieht
// ein Schatten vorueber.
float wellen(vec2 p) {
    float h = 0.0, a = 0.5;
    for (int i = NULL(); i < 4; i++) {
        h += a * sin(p.x * 1.1 + sin(p.y * 0.9 + time * 0.8 + float(i)) * 1.1 + time * (0.6 + 0.2 * float(i)));
        p = mat2(1.5, 1.1, -1.1, 1.5) * p; a *= 0.5;
    }
    return h;
}
void main() {
    vec2 uv = bildpunkt();
    float f = fort;
    float tief = 3.0 + 24.0 * smoothstep(0.0, 1.0, f);
    float neig = mix(1.15, 0.18, smoothstep(0.10, 0.92, f));
    vec3 rd = normalize(vec3(uv, 1.1));
    rd.xy = dreh(0.06 * sin(time * 0.3)) * rd.xy;
    rd.yz = dreh(neig) * rd.yz;
    float dunkel = exp(-tief * 0.055);
    // Wasserfarbe nach Blickrichtung
    float h = rd.y * 0.5 + 0.5;
    vec3 c = mix(vec3(0.001, 0.008, 0.022), vec3(0.008, 0.075, 0.13) + farbe * 0.035, smoothstep(0.1, 0.7, h));
    c = mix(c, vec3(0.05, 0.30, 0.42), smoothstep(0.55, 1.0, h) * dunkel);
    if (rd.y > 0.03) {
        float l = tief / rd.y;
        vec2 p = rd.xz * l;
        float e = 0.08;
        float w0 = wellen(p * 0.55);
        vec2 gr = vec2(wellen((p + vec2(e, 0)) * 0.55) - w0, wellen((p + vec2(0, e)) * 0.55) - w0) / e;
        // das Fenster: nur steil hinauf sieht man hinaus, der Rand spiegelt
        vec3 n = normalize(vec3(-gr.x * 0.30, -1.0, -gr.y * 0.30));
        float cw = max(dot(-rd, n), 0.0);
        float fen = smoothstep(0.62, 0.76, cw);
        vec3 a = refract(rd, n, 1.33);
        float mo = length(a) > 0.1 ? max(dot(normalize(a), normalize(vec3(0.10, 0.94, 0.30))), 0.0) : 0.0;
        vec3 ob = mix(vec3(0.015, 0.11, 0.17), vec3(0.10, 0.34, 0.46), fen);
        ob += vec3(0.8, 0.95, 1.0) * (pow(mo, 60.0) * 2.8 + pow(mo, 9.0) * 0.55) * fen;
        ob += vec3(0.3, 0.7, 0.8) * kaustik(p * 0.22, time * 0.8) * 0.22;
        c = mix(c, ob, exp(-l * 0.042) * smoothstep(0.03, 0.25, rd.y));
    }
    // Lichtschaefte
    c += vec3(0.22, 0.62, 0.8) * schaefte(rd, time) * (0.25 + 0.65 * dunkel);
    // der Schatten: ein Wal zieht oben vorbei
    float zug = (takt - 11.0) / 4.5;
    if (zug > -0.3 && zug < 1.4) {
        vec3 wo = vec3(mix(-26.0, 22.0, zug), 10.0 - 2.0 * zug, 17.0 + 4.0 * zug);
        vec3 o = -wo, d = rd;
        o.xz = dreh(-1.45) * o.xz; d.xz = dreh(-1.45) * d.xz;
        float nah;
        float w = walTreffer(o, d, time, nah);
        if (w > 0.0) {
            vec3 p = o + d * w;
            vec3 n = walNormal(p, time);
            vec3 k = vec3(0.004, 0.03, 0.05) + vec3(0.1, 0.45, 0.55) * pow(1.0 - max(dot(n, -d), 0.0), 3.0) * 0.5;
            k += vec3(0.2, 0.9, 1.0) * walZeichnung(p, time, 0.0) * (0.12 + 0.6 * ruf);
            c = mix(k, c, 1.0 - exp(-w * 0.018));
        }
    }
    // Blasen vom Eintauchen: steigen an uns vorbei
    float bl = exp(-f * 7.0);
    for (int k = NULL(); k < 3; k++) {
        float fk = float(k);
        vec2 p = uv * (4.0 + 3.0 * fk) + vec2(sin(time * 2.0 + uv.y * 6.0 + fk) * 0.12, -time * (2.6 + fk));
        vec2 z = floor(p); vec2 hh = hash2(z + fk * 9.0);
        float r = 0.07 + 0.22 * hh.x * hh.x;
        float q = length(fract(p) - 0.5 - (hh - 0.5) * 0.4);
        float an = step(0.45, hash(z + 5.0 + fk));
        c += vec3(0.45, 0.8, 0.9) * an * bl * (smoothstep(0.03, 0.0, abs(q - r)) * 0.8 + 0.12 * smoothstep(r, 0.0, q) + smoothstep(0.05, 0.0, length(fract(p) - 0.5 - (hh - 0.5) * 0.4 - vec2(-r, r) * 0.45)));
    }
    c += vec3(0.4, 0.9, 1.0) * schweben(uv, vec2(0.02 * time, -time * 0.32), 0.45) * (0.25 + 0.5 * ton + 0.6 * smoothstep(0.5, 1.0, f));
    // der dumpfe Herzschlag der Bassdrum
    c *= 1.0 + 0.18 * kick;
    ausgeben(c * 1.15, uv);
}
