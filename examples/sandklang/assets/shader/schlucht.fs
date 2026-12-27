// Eine enge Schlucht aus geschwungenem Sandstein, das Licht faellt von oben
// durch den Spalt.
vec2 pfad(float z) { return vec2(2.6 * sin(z * 0.13) + 1.3 * sin(z * 0.29 + 1.0), 0.0); }
// Der Fels ist in Wellen ausgewaschen, jede Hoehe ein wenig anders
float wand(vec3 p) {
    float x = p.x - pfad(p.z).x;
    float w = 0.0;
    vec3 q = vec3(x * 0.25, p.y * 0.42, p.z * 0.30);
    w += 0.95 * sin(q.y * 2.2 + 1.7 * sin(q.z * 1.6 + q.y * 0.8) + sign(x) * 0.7);
    w += 0.50 * sin(q.z * 3.1 + 2.0 * sin(q.y * 1.7) + sign(x) * 1.9);
    w += 0.20 * sin(q.y * 7.0 + 3.0 * sin(q.z * 2.3 + sign(x)) );
    float br = 2.15 + 0.10 * p.y + 0.5 * sin(p.z * 0.11);
    return br + w * 0.62 - abs(x);
}
float map(vec3 p) {
    float b = p.y + 1.9 - 0.16 * sin(p.x * 1.3 + p.z * 0.7) - 0.10 * sin(p.z * 1.9);
    return smin(wand(p), b, 0.9);
}
vec3 nor(vec3 p, float e) {
    vec3 n = vec3(0.0);
    for (int i = 0; i < 4; i++) {
        vec3 s = 0.5773 * (2.0 * vec3(float((i + 3) >> 1 & 1), float(i >> 1 & 1), float(i & 1)) - 1.0);
        n += s * map(p + s * e);
    }
    return normalize(n);
}
void main() {
    vec2 uv = bildpunkt();
    float z = time * 2.1;
    vec3 ro = vec3(pfad(z).x, 0.35 + 0.35 * sin(time * 0.17), z);
    vec3 ta = vec3(mix(pfad(z + 5.0).x, pfad(z).x, 0.25), 0.9 + 0.7 * sin(time * 0.11), z + 5.0);
    mat3 m = blick(ro, ta, 0.10 * sin(time * 0.13) + 0.05 * (pfad(z + 4.0).x - pfad(z).x));
    vec3 rd = m * normalize(vec3(uv, 1.15));
    lichterStellen(ro, m, 0.62);
    float t = 0.05;
    int n = int(130.0 * G());
    for (int i = 0; i < n; i++) {
        float d = map(ro + rd * t);
        if (d < 0.0012 * t || t > 60.0) break;
        t += d * 0.62;
    }
    vec3 p = ro + rd * t;
    vec3 no = nor(p, 0.004 + 0.0012 * t);
    // Schichten: Baender im Gestein, von feinen Linien durchzogen
    float s = p.y * 1.15 + 0.55 * sin(p.z * 0.35 + 0.6 * p.x) + 0.35 * rausch(p.xz * 0.6);
    float ban = 0.5 + 0.5 * sin(s * 5.0 + 1.5 * sin(s * 1.7));
    float fein = 0.5 + 0.5 * sin(s * 42.0 + 4.0 * rausch(p.yz * 1.4));
    fein = mix(0.5, fein, exp(-t * 0.08));
    vec3 fels = mix(vec3(0.62, 0.20, 0.09), vec3(0.95, 0.50, 0.24), ban);
    fels = mix(fels, vec3(0.55, 0.20, 0.32), 0.45 * smoothstep(0.55, 0.95, rausch(vec2(s * 0.8, p.z * 0.10))));
    fels *= 0.80 + 0.28 * fein;
    fels *= 0.85 + 0.3 * fbm3(p * vec3(3.0, 9.0, 3.0));
    // Licht: oben hell, nach unten immer waermer und dunkler
    float oben = smoothstep(-2.0, 7.5, p.y);
    float ao = clamp(map(p + no * 0.55) / 0.55, 0.0, 1.0) * 0.6 + 0.4 * clamp(map(p + no * 1.6) / 1.6, 0.0, 1.0);
    vec3 c = fels * mix(vec3(0.30, 0.10, 0.12), vec3(2.3, 1.45, 0.85), oben * oben) * (0.35 + 0.65 * max(no.y * 0.6 + 0.4, 0.0)) * (0.25 + 0.75 * ao);
    // zurueckgeworfenes Gluehen
    c += fels * vec3(1.0, 0.34, 0.12) * 0.42 * ao * (0.5 + 0.5 * sin(p.z * 0.24 + 1.0));
    c += fels * lichterAuf(p, no, 2.1) * 0.95 * (0.3 + 0.7 * ao);
    float fr = pow(1.0 - max(dot(no, -rd), 0.0), 3.0);
    c += vec3(1.0, 0.55, 0.3) * fr * 0.22 * oben;
    // Himmel im Spalt
    vec3 him = vec3(1.0, 0.86, 0.66) * 2.2;
    c = mix(c, him, smoothstep(9.0, 15.0, p.y));
    c = mix(c, vec3(0.95, 0.42, 0.20) * (0.55 + 0.9 * oben), 1.0 - exp(-t * t * 0.0012));
    // Lichtbahnen: senkrechte Vorhaenge aus Staub, wo der Spalt offen ist
    float bahn = 0.0;
    int nb = int(22.0 * G());
    float st = min(t, 26.0) / float(nb);
    float l = st * hash(fragTexCoord * resolution);
    for (int i = 0; i < nb; i++) {
        vec3 q = ro + rd * l;
        float zz = q.z + q.y * 0.35;
        float a = smoothstep(0.62, 0.95, 0.5 + 0.5 * sin(zz * 0.55 + sin(zz * 0.21) * 2.0));
        float quer = q.x - pfad(q.z).x - 0.45 * sin(zz * 0.4);
        bahn += a * exp(-quer * quer * 2.6) * (0.55 + 0.9 * rausch3(q * vec3(1.3, 0.6, 1.3) - vec3(0.0, time * 0.15, 0.0))) * st;
        l += st;
    }
    c += vec3(1.0, 0.66, 0.36) * bahn * 0.13;
    c += lichterSehen(ro, rd, t, 0.10);
    c += vec3(1.0, 0.75, 0.5) * 0.30 * staub(uv + vec2(ro.x * 0.1, 0.0), vec2(time * 0.05, -time * 0.06), 0.45) * (0.2 + bahn * 0.5);
    ausgeben(c, uv);
}
