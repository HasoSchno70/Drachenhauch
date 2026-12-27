// Duenen in der Abendsonne, am Ende (ende = 1) im Morgenlicht. Unter jeder
// Stimme laufen Ringe durch den Sand.
uniform float ende;

// Kaemme mit scharfer Kante: flach hinauf, steil hinunter
float kamm(float x) { x = fract(x); return x < 0.68 ? smoothstep(0.0, 1.0, x / 0.68) : 1.0 - smoothstep(0.0, 1.0, (x - 0.68) / 0.32) ; }
float grob(vec2 p) {
    vec2 q = p + 9.0 * vec2(rausch(p * 0.035), rausch(p * 0.03 + 40.0));
    float h = 5.2 * kamm(q.x * 0.028 + 0.22 * sin(q.y * 0.035)) * (0.45 + 0.75 * rausch(p * 0.02 + 9.0));
    q = dreh(0.5) * p + 5.0 * rausch(p * 0.06 + 3.0);
    h += 1.3 * kamm(q.x * 0.075 + 0.25 * sin(q.y * 0.06)) * rausch(p * 0.05 + 20.0);
    // ein Tal, durch das die Reise geht
    float tal = exp(-pow((p.x - 6.0 * sin(p.y * 0.022)) * 0.085, 2.0));
    return h * (1.0 - 0.75 * tal);
}
float ringe(vec2 p) {
    float h = 0.0;
    for (int i = 0; i < 3; i++) {
        float r = length(p - L[i].xz);
        h += sin(r * 3.6 - time * 5.0 + float(i) * 2.0) * exp(-r * 0.42) * LG[i] * 0.085 * smoothstep(0.0, 1.2, r + 0.4);
    }
    return h;
}
float hoehe(vec2 p) { return grob(p) + ringe(p); }
float rippel(vec2 p) {
    vec2 q = p + 0.7 * vec2(rausch(p * 0.55), rausch(p * 0.5 + 7.0));
    float s = sin(q.x * 13.0 + 1.6 * sin(q.y * 0.9) + 2.0 * rausch(q * 0.7));
    return s * 0.5 + 0.5;
}
void main() {
    vec2 uv = bildpunkt();
    float weg = time * 1.5 + ende * 400.0;
    vec3 ro = vec3(6.0 * sin(weg * 0.022), 0.0, weg);
    ro.y = 2.3 + 0.55 * (grob(ro.xz + vec2(0, 1)) + grob(ro.xz + vec2(0, 4)) + grob(ro.xz + vec2(0, -3))) / 3.0 * 1.4 + 2.2 * ende * fort;
    vec3 ta = ro + vec3(3.0 * cos(weg * 0.022) * 0.35 + 0.8 * sin(time * 0.09), -0.55 + 0.35 * ende * fort, 8.0);
    mat3 m = blick(ro, ta, 0.02 * sin(time * 0.2));
    vec3 rd = m * normalize(vec3(uv, 1.35));
    lichterStellen(ro, m, 1.0);
    vec3 son = normalize(mix(vec3(-0.52, 0.17 - 0.05 * fort, 1.0), vec3(0.25, 0.10 + 0.22 * fort, 1.0), ende));
    vec3 sonF = mix(vec3(1.0, 0.50, 0.20), vec3(1.0, 0.74, 0.48), ende) * 2.6;
    // Himmel
    float sd = max(dot(rd, son), 0.0);
    float hy = max(rd.y, 0.0);
    vec3 him = mix(mix(vec3(1.0, 0.42, 0.20), vec3(1.0, 0.56, 0.36), ende), mix(vec3(0.20, 0.10, 0.28), vec3(0.20, 0.36, 0.58), ende), pow(1.0 - exp(-hy * 4.2), 0.8));
    him = mix(him, mix(vec3(0.05, 0.03, 0.12), vec3(0.05, 0.14, 0.36), ende), smoothstep(0.15, 0.75, hy));
    him += sonF * (mix(0.16, 0.22, ende) * pow(sd, mix(6.0, 9.0, ende)) + 0.45 * pow(sd, 60.0) + 3.0 * smoothstep(0.99955, 0.99985, sd));
    float wo = fbm(vec2(rd.x / (rd.y + 0.16) * 0.9, 2.4 / (rd.y + 0.16)) + vec2(time * 0.012, 0.0));
    him += (sonF * mix(0.30, 0.09, ende) * (0.25 + pow(sd, 3.0))) * smoothstep(0.48, 0.78, wo) * smoothstep(0.02, 0.2, rd.y);
    // Strahl gegen den Sand
    float t = 0.4, h = 0.0;
    int n = int(150.0 * G());
    bool da = false;
    for (int i = 0; i < n; i++) {
        vec3 p = ro + rd * t;
        h = p.y - hoehe(p.xz);
        if (h < 0.0012 * t) { da = true; break; }
        if (t > 190.0 || (p.y > 11.0 && rd.y > 0.0)) break;
        t += h * 0.52 + 0.002 * t;
    }
    // streift der Strahl nur, gehen die Schritte aus: auch das ist Sand
    if (!da && t < 190.0 && h < 0.02 * t) da = true;
    vec3 c = him;
    float ende1 = 200.0;
    if (da) {
        ende1 = t;
        vec3 p = ro + rd * t;
        float e = 0.012 + 0.0016 * t;
        vec3 ng = normalize(vec3(hoehe(p.xz - vec2(e, 0)) - hoehe(p.xz + vec2(e, 0)), 2.0 * e, hoehe(p.xz - vec2(0, e)) - hoehe(p.xz + vec2(0, e))));
        // Rippeln, in der Ferne verschwinden sie
        float ra = exp(-t * 0.045) * 0.11 * smoothstep(0.55, 0.95, ng.y);
        float e2 = 0.02 + 0.001 * t;
        float r0 = rippel(p.xz);
        vec3 no = normalize(ng + vec3(r0 - rippel(p.xz + vec2(e2, 0)), 0.0, r0 - rippel(p.xz + vec2(0, e2))) * ra * 1.6 / e2 * 0.12);
        // Schatten der Kaemme
        float sch = 1.0, s = 0.25;
        for (int i = 0; i < int(26.0 * G()); i++) {
            vec3 q = p + son * s;
            float d = q.y - grob(q.xz);
            sch = min(sch, 0.5 + 9.0 * d / s);
            if (sch < 0.0 || q.y > 10.0) break;
            s += max(d * 0.9, 0.22 + s * 0.06);
        }
        sch = smoothstep(0.0, 1.0, clamp(sch, 0.0, 1.0));
        vec3 sand = mix(vec3(0.62, 0.33, 0.15), vec3(0.78, 0.50, 0.27), rausch(p.xz * 0.3)) * (0.86 + 0.14 * r0);
        sand *= 0.92 + 0.16 * hash(floor(p.xz * 60.0)) * exp(-t * 0.10);
        c = sand * sonF * max(dot(no, son), 0.0) * 1.25 * sch;
        c += sand * mix(vec3(0.34, 0.17, 0.34), vec3(0.42, 0.50, 0.68), ende) * (0.40 + 0.35 * no.y);
        c += sand * vec3(1.0, 0.45, 0.2) * 0.13 * max(dot(no, normalize(vec3(-son.x, 0.3, -son.z))), 0.0);
        c += sand * lichterAuf(p, no, 3.0) * 1.1;
        // einzelne Koerner blitzen
        vec2 z = floor(p.xz * 110.0);
        vec3 gn = normalize(no + 0.9 * (vec3(hash(z), hash(z + 3.3), hash(z + 7.1)) - 0.5));
        float bl = pow(max(dot(reflect(rd, gn), son), 0.0), 26.0) * sch;
        c += (sonF * bl * 1.2 + lichterSpiegel(p, reflect(rd, gn), 60.0) * 1.3) * exp(-t * 0.10);
        // Dunst
        float du = 1.0 - exp(-pow(t * 0.0088, 1.6));
        vec3 dun = mix(mix(vec3(0.62, 0.26, 0.18), vec3(0.70, 0.40, 0.32), ende), sonF * 0.5, 0.75 * pow(sd, 5.0));
        c = mix(c, dun, du);
    }
    c += lichterSehen(ro, rd, ende1, 0.17);
    // Sand treibt im Wind
    c += sonF * 0.10 * staub(uv, vec2(-time * 0.35, time * 0.03), 0.4) * (0.4 + pow(sd, 2.0));
    ausgeben(c, uv);
}
