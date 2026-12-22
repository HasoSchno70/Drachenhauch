// Die grosse Ruhe: ein Wal kommt aus dem Dunkel, zieht an uns vorbei und
// singt; auf seiner Haut leuchten Sternbilder im Takt des Klaviers. Am Ende
// steigt er der Oberflaeche entgegen, es wird heller und heller.

// Wasser in Blickrichtung d: oben das Licht des Mondes, unten Schwarz
vec3 wasser(vec3 d, float auf) {
    float h = d.y * 0.5 + 0.5;
    vec3 tief = vec3(0.002, 0.010, 0.030);
    vec3 mitte = mix(vec3(0.006, 0.055, 0.115), farbe * 0.12 + vec3(0.0, 0.04, 0.08), 0.45);
    vec3 oben = mix(vec3(0.03, 0.22, 0.34), vec3(0.25, 0.7, 0.85), auf);
    vec3 c = mix(tief, mitte, smoothstep(0.1, 0.62, h));
    c = mix(c, oben, smoothstep(0.55, 1.0, h) * (0.55 + 0.6 * auf));
    // der Mond durch die Wellen: ein zittriger Fleck genau oben
    float m = max(d.y, 0.0);
    c += vec3(0.5, 0.85, 1.0) * (pow(m, 26.0) * (0.5 + 1.8 * auf) + pow(m, 7.0) * 0.12 * (1.0 + 2.0 * auf));
    return c;
}

void main() {
    vec2 uv = bildpunkt();
    float t = time;
    // Drei Einstellungen, weich ineinander (24 Takte)
    float a = smoothstep(0.0, 0.42, fort);
    float b = smoothstep(0.36, 0.68, fort);
    float c3 = smoothstep(0.64, 0.86, fort);
    float auf = smoothstep(0.70, 1.0, fort);
    // Kamera um den Wal: Winkel, Hoehe, Abstand
    float w = mix(mix(-2.75, -1.75, a), -1.15, b);
    w = mix(w, -0.35, c3);
    float ho = mix(mix(-0.05, 0.02, a), 0.16, b);
    ho = mix(ho, -0.62, c3);
    float ab = mix(mix(34.0, 12.5, sqrt(a)), 8.6, b);
    ab = mix(ab, 13.5, c3);
    vec3 ro = vec3(sin(w) * cos(ho), sin(ho), -cos(w) * cos(ho)) * ab;
    vec3 ta = vec3(0.0, 0.1, mix(mix(0.0, -0.6, a), -1.6, b) * (1.0 - c3));
    ro.y += 0.25 * sin(t * 0.21); ro.x += 0.3 * sin(t * 0.17);
    mat3 m = blick(ro, ta, 0.05 * sin(t * 0.13) + 0.12 * c3);
    vec3 rd = m * normalize(vec3(uv, 1.25));
    // die Welt steht schraeg zum Wal, wenn er steigt
    float neig = -0.75 * c3;
    vec3 wd = rd; wd.yz = dreh(-neig) * wd.yz;
    vec3 oben = vec3(0.0, 1.0, 0.0); oben.yz = dreh(neig) * oben.yz;

    vec3 hg = wasser(wd, auf);
    // Lichtschaefte: sie wandern langsam
    float sch = schaefte(wd, t);
    hg += vec3(0.25, 0.65, 0.85) * sch * (0.75 + 1.1 * auf);

    float nah;
    float l = walTreffer(ro, rd, t, nah);
    vec3 c = hg;
    if (l > 0.0) {
        vec3 p = ro + rd * l;
        vec2 wa = wal(p, t);
        vec3 n = walNormal(p, t);
        vec3 q = p; q.y -= walBiegung(q.z, t);
        c = walFarbe(p, q, n, rd, oben, wa.y, t, 0.9 + 1.2 * auf, kaustik(p.xz * 0.9 + vec2(0.0, t * 0.35), t * 0.9));
        // Wasser zwischen uns
        float ne = 1.0 - exp(-max(l - 4.0, 0.0) * mix(0.062, 0.026, c3));
        c = mix(c, hg, ne);
    }
    // Schimmer um den Koerper, wenn er singt
    c += (farbe * 0.6 + vec3(0.1, 0.35, 0.45)) * nah * (0.05 + 0.10 * ton + 0.35 * ruf);
    // Schallwellen: Ringe, die der Gesang durchs Wasser schickt
    vec2 kopf = (transpose(m) * (vec3(0.0, 0.0, -5.0) - ro)).xy / max((transpose(m) * (vec3(0.0, 0.0, -5.0) - ro)).z, 0.5) * 1.25;
    float rr = length(uv - kopf);
    c += (farbe * 0.5 + vec3(0.1, 0.3, 0.4)) * pow(0.5 + 0.5 * cos(rr * 34.0 - t * 7.0), 10.0) * exp(-rr * 2.2) * ruf * 0.22;
    // Plankton
    c += vec3(0.5, 0.9, 1.0) * schweben(uv * mat2(1, 0.1, -0.1, 1), vec2(sin(w) * t * 0.16 + w * 1.5, t * 0.02 - 0.10 * t * c3), 0.42) * (0.35 + 0.35 * ton);
    // zum Schluss durchs helle Wasser nach oben
    c += vec3(0.5, 0.85, 1.0) * pow(auf, 4.0) * 0.5 * (0.6 + 0.4 * wd.y);
    ausgeben(c, uv);
}
