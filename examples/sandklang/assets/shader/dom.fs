// Der Dom: ein Fraktal (Kugelspiegelungen in einem gefalteten Kasten), das von
// allein Pfeiler, Boegen und Kuppeln baut. Gold im Licht, blau im Schatten.
float falle;
float map(vec3 p) {
    const vec3 C = vec3(0.92436, 0.90756, 0.92436);
    float s = 1.0;
    falle = 1e3;
    vec3 q = p.xzy;
    for (int i = 0; i < 9; i++) {
        q = 2.0 * clamp(q, -C, C) - q;
        float r2 = dot(q, q);
        falle = min(falle, r2);
        float k = max(0.70968 / r2, 1.0);
        q *= k; s *= k;
    }
    float r = length(q.xy);
    return 0.72 * max(r - 0.92784, abs(r * q.z) / length(q)) / s;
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
    float f = takt - 80.0;
    float z = f * 0.155;
    vec3 ro = vec3(0.12 * sin(time * 0.13), 0.15 + 0.05 * sin(time * 0.11), z);
    vec3 ta = ro + vec3(0.35 * sin(time * 0.10), 0.12 * sin(time * 0.17), 1.0);
    mat3 m = blick(ro, ta, 0.35 * sin(time * 0.075));
    vec3 rd = m * normalize(vec3(uv, 0.95));
    lichterStellen(ro, m, 0.085);
    float t = 0.01;
    int n = int(140.0 * G());
    float nah = 0.0;
    for (int i = 0; i < n; i++) {
        float d = map(ro + rd * t);
        if (d < 0.00075 * t || t > 9.0) break;
        t += d;
        nah += 1.0;
    }
    vec3 p = ro + rd * t;
    float e = 0.0009 * t + 0.0002;
    vec3 no = nor(p, e);
    map(p); float fa = falle;
    float ao = 0.0, g = 0.6;
    for (int i = 1; i <= 5; i++) { float h = 0.012 * float(i) * float(i); ao += g * clamp(map(p + no * h) / h, 0.0, 1.0); g *= 0.62; }
    ao = clamp(ao * 0.75, 0.0, 1.0);
    vec3 son = normalize(vec3(0.45, 0.80, 0.55));
    float sch = 1.0, s = 0.01;
    for (int i = 0; i < int(30.0 * G()); i++) {
        float d = map(p + no * 0.002 + son * s);
        sch = min(sch, 14.0 * d / s);
        if (sch < 0.01 || s > 1.6) break;
        s += clamp(d, 0.008, 0.2);
    }
    sch = clamp(sch, 0.0, 1.0);
    vec3 st = mix(vec3(0.95, 0.60, 0.26), vec3(0.88, 0.80, 0.68), smoothstep(0.15, 0.75, sqrt(fa)));
    st = mix(st, vec3(0.55, 0.16, 0.10), smoothstep(0.30, 0.05, fa) * 0.7);
    vec3 c = st * (vec3(1.30, 0.86, 0.46) * max(dot(no, son), 0.0) * sch + vec3(0.10, 0.13, 0.27) * ao * (0.7 + 0.3 * no.y) + vec3(0.40, 0.20, 0.09) * ao * max(-no.y * 0.5 + 0.5, 0.0) * 0.6);
    vec3 r = reflect(rd, no);
    c += st * vec3(1.6, 1.2, 0.75) * pow(max(dot(r, son), 0.0), 24.0) * sch;
    c += st * lichterAuf(p, no, 0.42) * 0.95 * ao;
    c += lichterSpiegel(p, r, 40.0) * 0.35 * ao;
    vec3 dun = mix(vec3(0.075, 0.040, 0.130), vec3(1.10, 0.48, 0.20), pow(max(dot(rd, son), 0.0), 3.0) * 0.8 + 0.12 * max(rd.z, 0.0));
    c = mix(c, dun, 1.0 - exp(-t * t * 0.055));
    c += vec3(1.0, 0.6, 0.25) * nah / float(n) * 0.10;
    c += lichterSehen(ro, rd, t, 0.0165);
    c += vec3(1.0, 0.8, 0.5) * 0.35 * staub(uv, vec2(time * 0.03, -time * 0.05), 0.5);
    ausgeben(c, uv);
}
