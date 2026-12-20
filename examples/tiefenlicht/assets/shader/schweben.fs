// Schwerelos: ein Feld aus leuchtenden Halmen bis zum Horizont. Wellen aus
// Licht laufen hindurch, mit dem Bass, auf jeden Schlag eine; darueber ein
// Himmel voller Nebel, und weit hinten zieht der Wal.
vec3 himmel(vec3 d) {
    float h = max(d.y, 0.0);
    vec3 c = mix(farbe * 0.16 + vec3(0.02, 0.03, 0.10), vec3(0.004, 0.006, 0.024), pow(h, 0.4));
    c += vec3(0.9, 0.35, 0.65) * 0.12 * exp(-h * 13.0);
    vec3 q = d * 2.4 + vec3(time * 0.008, 0.0, 0.0);
    float n = fbm3(q + fbm3(q * 1.6 + 3.0));
    c += mix(vec3(0.15, 0.25, 0.8), farbe, 0.5) * pow(smoothstep(0.38, 0.9, n), 1.5) * 0.85 * smoothstep(0.0, 0.3, h);
    c += sterne(d) * smoothstep(0.02, 0.3, h) * 0.9;
    return c;
}
float huegel(vec2 p) { return 0.95 * sin(p.x * 0.085 + 0.7) * cos(p.y * 0.07) + 0.30 * sin(p.x * 0.19 + p.y * 0.15); }

void main() {
    vec2 uv = bildpunkt();
    float zug = time * 2.6;
    vec3 ro = vec3(2.2 * sin(time * 0.08), 0.0, zug);
    ro.y = huegel(ro.xz) + 2.5 + 1.2 * fort + 0.25 * sin(time * 0.3);
    vec3 ta = ro + vec3(0.35 * sin(time * 0.09), -0.22 + 0.14 * fort, 1.0);
    mat3 m = blick(ro, ta, 0.10 * sin(time * 0.15));
    vec3 rd = m * normalize(vec3(uv, 1.05));
    vec3 c = himmel(rd);
    // der Wal, klein, ueber dem Horizont
    {
        float f = fort;
        vec3 wo = ro + vec3(mix(17.0, -15.0, f), 6.5 + 2.5 * f + 0.5 * sin(time * 0.4), 34.0 - 8.0 * f);
        vec3 o = ro - wo, d = rd;
        o.xz = dreh(-1.35) * o.xz; d.xz = dreh(-1.35) * d.xz;
        float nah;
        float l = walTreffer(o, d, time, nah);
        if (l > 0.0) {
            vec3 p = o + d * l, n = walNormal(p, time), q = p; q.y -= walBiegung(q.z, time);
            c = mix(walFarbe(p, q, n, d, vec3(0, 1, 0), wal(p, time).y, time, 0.8, 0.35), c, 0.22);
        }
        c += (farbe * 0.7 + 0.2) * nah * (0.08 + 0.4 * ruf + 0.15 * ton);
    }
    // Boden unter den Halmen
    float lb = -1.0, s = 0.5;
    if (rd.y < 0.12) {
        for (int i = 0; i < 130; i++) {
            vec3 p = ro + rd * s;
            float h = p.y - huegel(p.xz);
            if (h < 0.01) { lb = s; break; }
            s += max(h * 0.8, 0.03 + 0.012 * s);
            if (s > 260.0) break;
        }
        // flach ueber den Kuppen findet der Strahl nichts: dort ist Boden im Dunst
        if (lb < 0.0 && rd.y < 0.0) lb = s;
    }
    if (lb > 0.0) {
        vec3 p = ro + rd * lb;
        float r = length(p.xz - vec2(0.0, zug + 16.0));
        float w = exp(-pow(fract(r * 0.045 - takt * 2.0) - 0.5, 2.0) * 30.0);
        vec3 g = mix(vec3(0.0, 0.10, 0.16), farbe * 0.22, 0.5) * (0.35 + 1.3 * w * (0.4 + puls));
        g *= 0.5 + 0.8 * fbm(p.xz * 1.4);
        c = mix(g, c * mix(0.85, 1.0, smoothstep(12.0, 70.0, lb)), 1.0 - exp(-max(lb - 6.0, 0.0) * 0.022));
    }
    // Halme: der Strahl laeuft Zelle um Zelle durchs Feld, in jeder steht
    // einer; der Abstand des Strahls zum (gebogenen) Halm gibt das Leuchten
    vec2 zelle = vec2(0.9);
    vec2 rp = ro.xz / zelle, rr = rd.xz / zelle;
    vec2 id = floor(rp);
    vec2 sg = sign(rr);
    vec2 dl = abs(1.0 / (rr + 1e-5 * step(abs(rr), vec2(1e-5))));
    vec2 sd = (sg * (id + 0.5 - rp) + 0.5) * dl;
    vec3 summe = vec3(0.0);
    float ende = lb > 0.0 ? lb + 0.6 : 60.0;
    int nz = int(110.0 * G());
    for (int i = 0; i < nz; i++) {
        vec2 ha = hash2(id);
        // Halm, Wind und Schein bleiben in der Zelle: was hinausragt, waere an
        // ihrem Rand abgeschnitten
        vec2 fu = (id + 0.36 + 0.28 * ha) * zelle;
        float bo = huegel(fu);
        float r = length(fu - vec2(0.0, zug + 16.0));
        float we = exp(-pow(fract(r * 0.045 - takt * 2.0) - 0.5, 2.0) * 30.0);
        float ho = (0.75 + 1.15 * ha.x) * (1.0 + 0.35 * we);
        vec2 wind = vec2(sin(time * 0.9 + fu.x * 0.35 + fu.y * 0.2), cos(time * 0.7 + fu.y * 0.3)) * 0.11 + normalize(fu - vec2(0.0, zug + 16.0)) * we * 0.12;
        // naechste Stelle auf dem Strahl, dann Hoehe am Halm
        float tl = dot(fu + wind * 0.4 - ro.xz, rd.xz) / dot(rd.xz, rd.xz);
        if (tl > 0.2 && tl < ende) {
            vec3 p = ro + rd * tl;
            float y = clamp((p.y - bo) / ho, 0.0, 1.0);
            vec3 hp = vec3(fu.x + wind.x * y * y, bo + ho * y, fu.y + wind.y * y * y);
            float ab = length(p - hp);
            float br = 0.010 + 0.0016 * tl;
            vec3 f = mix(vec3(0.05, 0.65, 0.85), farbe * 1.2, ha.y);
            f = mix(f, vec3(1.0, 0.45, 0.75), smoothstep(0.75, 1.0, ha.y) * 0.8);
            float nebel = exp(-tl * 0.075) * 1.25 * smoothstep(1.6, 5.0, tl);
            summe += f * max(br * br / (ab * ab + br * br) - br * br / (0.05 + br * br), 0.0) * (0.12 + 0.5 * y * y + 1.1 * we * (0.35 + 0.9 * puls)) * nebel * 0.55;
            // die Knospe an der Spitze, sie blitzt mit der Saeure
            vec3 sp = vec3(fu.x + wind.x, bo + ho, fu.y + wind.y);
            float ts = max(dot(sp - ro, rd), 0.0);
            float as = length(ro + rd * ts - sp);
            float an = step(0.62, hash(id + floor(takt * 16.0) * 0.37));
            float kr = 0.035 + 0.0022 * ts;
            summe += mix(f, vec3(1.0), 0.45) * max(kr * kr / (as * as * 1.5 + kr * kr * 0.35) - kr * kr / (0.06 + kr * kr * 0.35), 0.0) * (0.16 + 0.55 * an * puls + 1.0 * we) * exp(-ts * 0.065) * 1.2 * smoothstep(1.6, 5.0, ts) * 0.36;
        }
        if (min(sd.x, sd.y) > ende) break;
        if (sd.x < sd.y) { sd.x += dl.x; id.x += sg.x; } else { sd.y += dl.y; id.y += sg.y; }
    }
    c += summe;
    // Sporen steigen auf
    c += mix(farbe, vec3(0.6, 1.0, 1.0), 0.5) * schweben(uv, vec2(-0.02 * time, -0.10 * time), 0.5) * (0.35 + 0.5 * puls);
    ausgeben(c * 1.1, uv);
}
