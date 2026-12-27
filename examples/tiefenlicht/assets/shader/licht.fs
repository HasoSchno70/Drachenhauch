// Das Licht: drei Wale ziehen ueber einem Meer aus Wolken der aufgehenden
// Sonne entgegen. Alles, was vorher blau war, wird golden und rosa.
const vec3 SONNE = vec3(0.10, 0.075, 1.0);
float scheibe = 1.0;     // 0 = ohne die Sonne selbst (Dunst vor den Walen)
vec3 himmel(vec3 d) {
    float h = d.y;
    vec3 s = normalize(SONNE);
    float w = max(dot(d, s), 0.0);
    vec3 c = mix(vec3(1.0, 0.50, 0.28), vec3(0.72, 0.28, 0.46), smoothstep(-0.02, 0.16, h));
    c = mix(c, vec3(0.20, 0.17, 0.44), smoothstep(0.08, 0.42, h));
    c = mix(c, vec3(0.03, 0.05, 0.17), smoothstep(0.3, 0.9, h));
    c = mix(c, c * (0.6 + farbe * 0.8), 0.35);
    c += vec3(1.0, 0.72, 0.42) * (pow(w, 14.0) * 0.45 + pow(w, 90.0) * 0.7);
    c += vec3(1.0, 0.93, 0.78) * smoothstep(0.99885, 0.99915, w) * 2.4 * scheibe;
    // Schleierwolken
    if (h > 0.02) {
        vec2 q = d.xz / (h + 0.18);
        float z = fbm(q * vec2(0.5, 2.2) + vec2(time * 0.01, 0.0));
        c += vec3(1.0, 0.55, 0.45) * smoothstep(0.48, 0.9, z) * 0.35 * smoothstep(0.02, 0.2, h) * (0.4 + w);
    }
    c += sterne(d) * smoothstep(0.35, 0.8, h) * 0.7;
    return c;
}
float wolkenH(vec2 p) {
    float h = fbm(p * 0.085 + vec2(0.0, time * 0.012));
    h += 0.42 * fbm(p * 0.27 + 7.0);
    return (h - 0.72) * 5.6;
}
// Strahlen aus der Sonne, vom Rauschen unterbrochen
float strahlen(vec2 uv, vec2 so) {
    vec2 g = uv - so;
    float w = atan(g.y, g.x);
    float r = length(g);
    // im Kreis gelesen, sonst klafft links von der Sonne eine Naht
    vec2 k = vec2(cos(w), sin(w));
    float s = rausch3(vec3(k * 4.2, time * 0.18)) * rausch3(vec3(k * 10.0 + 3.0, time * 0.13));
    return s * exp(-r * 1.5);
}
void main() {
    vec2 uv = bildpunkt() * (1.0 - 0.010 * kick);
    float t = time * 1.05;
    vec3 ro = vec3(0.0, 4.2 + 2.0 * fort, time * 3.0);
    float gier = mix(-0.20, 0.14, fort);
    vec3 ta = ro + vec3(sin(gier), -0.05 + 0.02 * sin(time * 0.2), cos(gier));
    mat3 m = blick(ro, ta, 0.05 * sin(time * 0.17));
    vec3 rd = m * normalize(vec3(uv, 1.15));
    vec3 sonne = normalize(SONNE);
    vec3 c = himmel(rd);
    float weit = 300.0, l = -1.0;
    bool tier = false;
    // Wolkenmeer
    if (rd.y < 0.06) {
        float s = max((ro.y - 2.6) / max(-rd.y, 0.02) * step(rd.y, 0.0), 0.5);
        float vor = s;
        int n = int(110.0 * G());
        for (int i = 0; i < n; i++) {
            vec3 p = ro + rd * s;
            float h = p.y - wolkenH(p.xz);
            if (h < 0.0) {
                // zwischen dem letzten und diesem Schritt eingrenzen
                float u = vor;
                for (int k = NULL(); k < 7; k++) {
                    float mi = 0.5 * (u + s);
                    vec3 q = ro + rd * mi;
                    if (q.y < wolkenH(q.xz)) s = mi; else u = mi;
                }
                l = s;
                break;
            }
            vor = s;
            s += max(h * 0.45, 0.012 * s);
            if (s > weit) break;
        }
    }
    if (l > 0.0) {
        vec3 p = ro + rd * l;
        float e = 0.25 + l * 0.01;
        float h0 = wolkenH(p.xz);
        vec3 n = normalize(vec3(h0 - wolkenH(p.xz + vec2(e, 0)), e, h0 - wolkenH(p.xz + vec2(0, e))));
        float li = max(dot(n, normalize(sonne + vec3(0.0, 0.22, 0.0))), 0.0);
        float hd = smoothstep(-1.6, 1.7, h0);
        vec3 w = mix(vec3(0.24, 0.16, 0.40), vec3(0.78, 0.42, 0.50), hd);
        w += vec3(1.0, 0.62, 0.36) * li * (0.45 + 0.6 * hd);
        // gegen das Licht leuchten die Raender durch
        w += vec3(1.0, 0.75, 0.5) * pow(max(dot(rd, sonne), 0.0), 10.0) * hd * 0.6;
        w *= 0.88 + 0.22 * fbm(p.xz * 0.9 + time * 0.05);
        w = mix(w, w * (0.55 + farbe), 0.22);
        c = mix(w, himmel(normalize(vec3(rd.x, 0.005, rd.z))), 1.0 - exp(-l * 0.011));
    }
    // die Familie
    for (int i = NULL(); i < 3; i++) {
        float fi = float(i);
        float gr = i == 0 ? 1.0 : (i == 1 ? 0.82 : 0.42);
        vec3 wo = i == 0 ? vec3(mix(6.5, -3.5, fort), 4.0 + 0.8 * sin(time * 0.33), mix(17.0, 13.5, fort))
                : (i == 1 ? vec3(mix(-13.0, 8.5, fort), 9.6 + 0.8 * sin(time * 0.29 + 2.0), 29.0)
                          : vec3(mix(10.5, 0.8, fort), 0.9 + 0.5 * sin(time * 0.47 + 1.0), mix(13.5, 10.5, fort)));
        wo.z += ro.z; wo.y += 0.8 * fort;
        float ni = 0.17 * cos(time * (i == 0 ? 0.33 : (i == 1 ? 0.29 : 0.47)) + (i == 0 ? 0.0 : (i == 1 ? 2.0 : 1.0)));
        float gi = i == 1 ? -1.62 + 0.25 * fort : 1.95 - 0.30 * fort;
        vec3 o = (ro - wo) / gr, d = rd;
        o.xz = dreh(gi) * o.xz; d.xz = dreh(gi) * d.xz;
        o.yz = dreh(ni) * o.yz; d.yz = dreh(ni) * d.yz;
        float tt = t * (i == 2 ? 1.6 : 1.0) + fi * 2.3;
        float nah;
        float w = walTreffer(o, d, tt, nah);
        if (w > 0.0 && (l < 0.0 || w * gr < l)) {
            vec3 p = o + d * w, n = walNormal(p, tt), q = p; q.y -= walBiegung(q.z, tt);
            vec3 ob = vec3(0, 1, 0); ob.yz = dreh(ni) * ob.yz;
            vec3 k = walFarbe(p, q, n, d, ob, wal(p, tt).y, tt, 0.35, 0.3);
            // gegen die Sonne: dunkles Blauviolett mit goldenem Rand
            k = k * vec3(0.42, 0.42, 0.85) + vec3(0.016, 0.010, 0.050);
            vec3 sl = sonne; sl.xz = dreh(gi) * sl.xz; sl.yz = dreh(ni) * sl.yz;
            float fr = pow(1.0 - max(dot(n, -d), 0.0), 2.2);
            k += vec3(1.0, 0.56, 0.28) * (pow(max(dot(n, sl), 0.0), 1.3) * 0.40 + fr * 0.30);
            k += vec3(0.22, 0.09, 0.16) * (0.5 - 0.5 * dot(n, ob)) * 0.45;
            scheibe = 0.0;
            c = mix(k, himmel(rd), 1.0 - exp(-w * gr * 0.011));
            scheibe = 1.0;
            l = w * gr; tier = true;
        }
        c += vec3(1.0, 0.75, 0.5) * nah * (0.05 + 0.25 * ton);
    }
    // Sonnenstrahlen
    vec3 vs = transpose(m) * sonne;
    vec2 so = vs.xy / vs.z * 1.15;
    c += vec3(1.0, 0.68, 0.40) * strahlen(uv, so) * (tier ? 0.22 : 0.8) * (0.85 + 0.35 * kick + 0.5 * ton);
    c += vec3(1.0, 0.8, 0.55) * 0.10 * exp(-length(uv - so) * 3.0) * (1.0 + kick);
    // Goldstaub
    c += vec3(1.0, 0.85, 0.6) * schweben(uv, vec2(0.04 * time, -0.05 * time), 0.4) * (0.25 + 0.5 * ton);
    ausgeben(c * 0.92, uv);
}
