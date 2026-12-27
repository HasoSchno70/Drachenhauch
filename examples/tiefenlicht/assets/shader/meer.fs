// Das Meer bei Mondlicht: Anfang und Ende der Reise. `ende` = 0 am Anfang
// (die Kamera sinkt am Schluss der Szene ins Wasser), 1 im Ausklang -- dann
// taucht am Horizont der Wal auf und zeigt die Fluke.
uniform float ende;
const vec3 MOND = vec3(0.10, 0.235, 0.967);

float wogen(vec2 p, int n) {
    float h = 0.0, a = 0.42, f = 0.22;
    vec2 q = p;
    for (int i = 0; i < n; i++) {
        float w = float(i) * 2.4 + 0.4 + 0.9 * sin(float(i) * 1.7);
        vec2 r = vec2(cos(w), sin(w));
        // oben spitz, unten flach, aber nirgends geknickt: ein Knick im Kamm
        // zoege gerade Kanten durchs Bild
        float ph = dot(q, r) * f + time * sqrt(f) * 1.5 + 0.6 * sin(dot(q, r.yx) * f * 0.43 + w);
        float s = exp(1.4 * (sin(ph) - 1.0));
        h += a * (s * 1.15 - 0.45);
        q += r * a * 0.55 * s * cos(ph) / f * 0.4;
        a *= 0.58; f *= 1.68;
    }
    return h;
}
// Weit draussen liegt das Wasser flach: Kaemme, die der Strahl nur streift,
// zerfielen dort in Punktreihen. Ihr Glitzern kommt aus der Neigung allein.
float flut(vec2 p, vec2 auge, int n) {
    return wogen(p, n) * (1.0 - 0.9 * smoothstep(8.0, 34.0, length(p - auge)));
}
// `matt` > 0 ist das Spiegelbild: der Mond mit weichem Rand (je weiter, desto
// weicher, sonst flimmert die Mondbahn) und ohne einzelne Sterne
vec3 himmel(vec3 d, float matt) {
    float h = max(d.y, 0.0);
    vec3 c = mix(vec3(0.035, 0.085, 0.16), vec3(0.004, 0.010, 0.032), pow(h, 0.45));
    c += farbe * 0.035 * exp(-h * 7.0);
    // die Milchstrasse als blasser Bogen
    float band = dot(d, normalize(vec3(-0.75, 0.5, 0.25)));
    float m = exp(-band * band * 16.0) * smoothstep(0.02, 0.35, h);
    c += m * (0.35 + 0.9 * fbm(d.xy * 5.0 + d.z * 3.0)) * vec3(0.05, 0.065, 0.11);
    c += sterne(d) * smoothstep(0.015, 0.2, h) * (0.65 + 0.9 * m + 0.35 * ton) * step(matt, 0.0);
    // Mond mit Meeren und Hof
    vec3 mo = normalize(MOND);
    float w = acos(clamp(dot(d, mo), -1.0, 1.0));
    vec2 mp = vec2(dot(d, normalize(cross(vec3(0, 1, 0), mo))), d.y - mo.y) / 0.085;
    float sch = smoothstep(0.088 + matt, 0.085 - matt, w);
    float fl = 0.72 + 0.5 * fbm(mp * 1.9 + 4.0) - 0.46 * smoothstep(0.44, 0.62, fbm(mp * 1.1 + 9.0));
    c = mix(c, vec3(1.0, 0.96, 0.87) * fl * 1.15 * (0.75 + 0.25 * sqrt(max(1.0 - dot(mp, mp), 0.0))), sch);
    c += vec3(0.45, 0.6, 0.85) * (0.28 * exp(-w * 9.0) + 0.10 * exp(-w * 2.6)) * (1.0 - sch);
    // duenne Wolken, vom Mond angeleuchtet
    if (d.y > 0.0) {
        vec2 q = d.xz / (d.y + 0.12);
        float wo = smoothstep(0.48, 0.95, fbm(q * vec2(0.55, 1.6) + vec2(time * 0.012, 0.0)));
        c = mix(c, vec3(0.05, 0.075, 0.12) + vec3(0.55, 0.62, 0.75) * exp(-w * 3.5) * 0.75, wo * 0.62 * smoothstep(0.02, matt > 0.0 ? 0.7 : 0.16, d.y) * (1.0 - sch * 0.55));
    }
    return c;
}

void main() {
    vec2 uv = bildpunkt();
    float sink = ende > 0.5 ? 0.0 : smoothstep(0.80, 1.0, fort);
    float hoch = mix(mix(2.6, 1.7, smoothstep(0.0, 0.8, fort)), 0.15, sink);
    if (ende > 0.5) hoch = mix(1.6, 3.4, smoothstep(0.3, 1.0, fort));
    vec3 ro = vec3(0.0, hoch + wogen(vec2(0.0, time * 1.2), 3) * 0.7, time * 1.2);
    float roll = 0.018 * sin(time * 0.55) + 0.012 * sin(time * 0.9);
    vec3 ta = ro + vec3(0.05 * sin(time * 0.11), 0.055 + 0.012 * sin(time * 0.6) - 0.15 * sink + (ende > 0.5 ? 0.10 * smoothstep(0.55, 1.0, fort) : 0.0), 1.0);
    mat3 m = blick(ro, ta, roll);
    vec3 rd = m * normalize(vec3(uv, 1.35));
    vec3 c = himmel(rd, 0.0);
    float weit = 400.0;
    // Wellen
    float l = -1.0;
    if (rd.y < 0.02) {
        float s = max((ro.y - 1.1) / max(-rd.y, 1e-3) * step(rd.y, -1e-3), 0.0);
        float v = s;
        int n = int(170.0 * G());
        for (int i = 0; i < n; i++) {
            vec3 p = ro + rd * s;
            float h = p.y - flut(p.xz, ro.xz, 4);
            if (h < 0.0) {
                // genau eingrenzen, sonst zeichnen die Schritte Hoehenlinien
                float u = v;
                for (int k = NULL(); k < 8; k++) {
                    float mi = 0.5 * (u + s);
                    vec3 q = ro + rd * mi;
                    if (q.y < flut(q.xz, ro.xz, 4)) s = mi; else u = mi;
                }
                l = s;
                break;
            }
            v = s;
            s += max(h * 0.50, 0.012 + 0.005 * s);
            if (s > weit) break;
        }
        if (l < 0.0 && rd.y < -0.004) l = min(s, weit);
    }
    float dunst = 1.0;
    if (l > 0.0) {
        vec3 p = ro + rd * l;
        // so weit auseinander gemessen, wie ein Bildpunkt dort Wasser deckt
        float e = 0.012 + l * 0.0035 + min(l * l * 0.00022, 1.2);
        int no = l < 60.0 ? 8 : 5;
        float h0 = wogen(p.xz, no);
        vec3 n = normalize(vec3(h0 - wogen(p.xz + vec2(e, 0), no), e, h0 - wogen(p.xz + vec2(0, e), no)));
        n = normalize(mix(n, vec3(0, 1, 0), smoothstep(20.0, 260.0, l) * 0.78));
        // feine Kraeusel
        vec2 k = vec2(fbm(p.xz * 2.6 + time * 0.7), fbm(p.xz * 2.6 - time * 0.8 + 40.0)) - 0.48;
        n = normalize(n + vec3(k.x, 0.0, k.y) * 0.34 * exp(-l * 0.012));
        // die feinen Kraeusel duerfen sich nicht vom Auge wegdrehen
        n = normalize(n - rd * max(dot(n, rd) + 0.08, 0.0));
        float fr = 0.02 + 0.98 * pow(1.0 - max(dot(n, -rd), 0.0), 5.0);
        vec3 r = reflect(rd, n); // nach unten Gespiegeltes bleibt beim Licht des Horizonts
        r.y = 0.5 * (r.y + sqrt(r.y * r.y + 0.010));
        vec3 hr = himmel(normalize(r), min(0.010 + l * 0.0016, 0.055));
        vec3 tief = vec3(0.003, 0.022, 0.042) + vec3(0.01, 0.09, 0.11) * max(h0 + 0.25, 0.0) * 0.7;
        c = mix(tief, min(hr, vec3(0.9)), fr);
        // die Mondbahn: Funken, die mit der Melodie aufblitzen
        float g = max(dot(normalize(r), normalize(MOND)), 0.0);
        c += vec3(0.9, 0.93, 1.0) * (pow(g, 260.0) * 2.4 + pow(g, 30.0) * 0.10) * (0.8 + 0.8 * ton);
        // Meeresleuchten in den Kaemmen, tuerkis, mit dem Bass
        float kamm = smoothstep(0.22, 0.75, h0) * smoothstep(0.35, 0.8, fbm(p.xz * 0.7 + time * 0.1));
        c += (vec3(0.05, 0.75, 0.8) + farbe * 0.25) * kamm * exp(-l * 0.035) * (0.10 + 0.22 * ton + 0.55 * sink);
        dunst = exp(-l * 0.0065);
        vec3 fern = himmel(normalize(vec3(rd.x, 0.012, rd.z)), 0.0);
        c = mix(fern * 0.85, c, dunst);
    }
    // Ausklang: weit draussen hebt der Wal den Ruecken und blaest, dann kommt
    // die Fluke hoch, tropft ab und schlaegt aufs Wasser
    if (ende > 0.5) {
        float s = (takt - 136.0) * 1.846;
        const float BLAS = 7.4, SCHLAG = 15.0;
        float f = clamp((s - 2.6) / 16.0, 0.0, 1.0);
        float hau = smoothstep(SCHLAG - 0.9, SCHLAG + 0.15, s);
        vec3 wo = vec3(11.6 - 9.0 * f, mix(-3.4, 0.2, smoothstep(0.0, 0.42, f)) - 2.0 * hau - 6.5 * smoothstep(SCHLAG, SCHLAG + 3.4, s), ro.z + 33.0);
        float ni = mix(-0.30, 1.12, smoothstep(0.30, 0.66, f)) - 0.62 * hau;
        // beim Abtauchen macht er den Ruecken rund, zum Schlag holt er aus
        bogen = -0.018 * smoothstep(0.28, 0.45, f) * (1.0 - smoothstep(0.52, 0.68, f)) + 0.014 * smoothstep(SCHLAG - 2.6, SCHLAG - 0.9, s) - 0.030 * hau;
        float gier = mix(1.25, 0.42, smoothstep(0.35, 0.70, f));
        vec3 o = ro - wo, d = rd;
        o.xz = dreh(gier) * o.xz; d.xz = dreh(gier) * d.xz;
        o.yz = dreh(-ni) * o.yz; d.yz = dreh(-ni) * d.yz;
        float nah;
        float w = walTreffer(o, d, time * 0.9, nah);
        // wo er aus dem Wasser ragt, sagt die Hoehe der Wellen an seiner Haut --
        // nicht die Wasserstelle des Strahls: die ist so flach ueber dem Meer
        // auf Meter ungenau und riss die Fluke in Stuecke
        vec3 pw = ro + rd * w;
        if (w > 0.0 && pw.y > flut(pw.xz, ro.xz, 3) && (l < 0.0 || w < l + 12.0)) {
            vec3 p = o + d * w;
            vec3 n = walNormal(p, time * 0.9);
            vec3 q = p; q.y -= walBiegung(q.z, time * 0.9);
            vec3 ob = vec3(0, 1, 0); ob.yz = dreh(-ni) * ob.yz;
            vec3 k = walFarbe(p, q, n, d, ob, wal(p, time * 0.9).y, time * 0.9, 0.9, 0.3);
            c = mix(c, k * 0.9, 0.93);
        }
        // Alles Wasser auf einer Ebene durch den Wal, quer zum Blick
        if (rd.z > 0.05) {
            float te = 33.0 / rd.z;
            vec2 g = (ro + rd * te).xy;
            // wo der Koerper und wo die Fluke im Wasser steht
            vec2 hin = vec2(sin(gier) * cos(ni), sin(ni));
            float flx = wo.x - hin.x * 5.6;
            float dicht = 0.0;
            // der Blas: ein Atemstoss, der verweht
            float b = s - BLAS;
            if (b > 0.0 && b < 4.5) {
                vec2 q = g - vec2(11.6 - 9.0 * (BLAS - 2.6) / 16.0 + 3.0, 0.9);
                q.x += 0.25 * b * max(q.y, 0.0) * 0.6;
                float ho = 4.2 * (1.0 - exp(-b * 2.2));
                float breit = 0.16 + 0.26 * max(q.y, 0.0) * (0.5 + 0.35 * b);
                float fetzen = fbm(vec2(q.x * 2.2, q.y * 1.4 - b * 2.0) + 3.0);
                dicht += 1.5 * exp(-q.x * q.x / (breit * breit)) * smoothstep(ho, ho * 0.45, q.y) * smoothstep(-0.3, 0.2, q.y) * (0.35 + 1.1 * fetzen) * exp(-b * 0.75);
            }
            // es stroemt von der gehobenen Fluke
            float tr = smoothstep(9.6, 11.0, s) * (1.0 - smoothstep(SCHLAG - 1.0, SCHLAG, s));
            if (tr > 0.0) {
                float flh = max(wo.y + sin(ni) * 6.0, 0.0);
                float x = (g.x - flx) / 2.3;
                float vor = smoothstep(0.52, 0.82, rausch(vec2(g.x * 6.5, g.y * 0.9 + s * 3.4)));
                dicht += tr * vor * exp(-hoch4(x)) * smoothstep(flh, flh * 0.55, g.y) * smoothstep(-0.2, 0.2, g.y) * 0.55 * exp(-max(s - 11.0, 0.0) * 0.28);
            }
            // der Schlag
            float hieb = 1.5 * gischt(g - vec2(3.7, 0.0), s - SCHLAG + 0.10, 0.9, 7.8, 3.2)
                       + 1.3 * gischt(vec2(3.4 - g.x, g.y), s - SCHLAG - 0.10, 1.3, 5.6, 4.2);
            // Schaum bleibt auf dem Wasser zurueck
            c = mix(c, gischtFarbe() * 0.92, 1.0 - exp(-dicht));
            // vor der Mondbahn steht es im Gegenlicht: unten im Schatten, der
            // Kamm hell, sonst ginge es im Glanz unter
            vec3 gf = mix(vec3(0.16, 0.27, 0.40), vec3(0.95, 1.0, 1.05), clamp(0.18 + 0.11 * g.y + 0.38 * hieb, 0.0, 1.0));
            c = mix(c, gf, 1.0 - exp(-1.5 * hieb));
            if (l > 0.0) {
                vec3 p = ro + rd * l;
                vec2 zs = (p.xz - vec2(3.6, ro.z + 32.0)) * vec2(1.0, 0.30);
                float gross = 2.4 + 0.9 * max(s - SCHLAG, 0.0);
                float netz = smoothstep(0.40, 0.68, fbm(p.xz * vec2(1.3, 0.8) + time * 0.1));
                c += gischtFarbe() * netz * exp(-hoch4(length(zs) / gross)) * 0.5 * smoothstep(0.0, 0.5, s - SCHLAG) * exp(-max(s - SCHLAG - 1.0, 0.0) * 0.35);
            }
        }
    }
    // ins Wasser: alles wird tuerkis
    c = mix(c, vec3(0.02, 0.16, 0.2), sink * sink * smoothstep(0.15, -0.5, uv.y) * 0.8);
    ausgeben(c * 1.25, uv);
}
