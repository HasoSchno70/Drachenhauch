// Die Quallen: leuchtende Schirme steigen aus dem Dunkel. Jeder zweite
// Schlag zieht sie zusammen, der Bass laeuft als Licht die Faeden hinab.
// Jede Qualle ist durchsichtig -- ihr Licht wird entlang des Strahls
// aufsummiert, die Raender leuchten darum von selbst heller.

// Dichte am Punkt p; Schirm mit Radius 1, Scheitel oben. Rueckgabe: xyz
// Anteile Schirm / Faeden / Kern, w ungefaehrer Abstand
vec4 qualle(vec3 p, float ph, float keim) {
    float zus = exp(-fract(ph) * 3.2) * smoothstep(0.0, 0.07, fract(ph));
    float weit = 1.0 - 0.24 * zus, hoch = 0.86 + 0.20 * zus;
    float w = atan(p.z, p.x);
    float r = length(p.xz);
    // Schirm: Halbellipsoid, unten nach innen gezogen
    vec3 q = vec3(p.x / weit, (p.y + 0.12) / hoch, p.z / weit);
    float rand = 0.035 * sin(w * 16.0) * smoothstep(0.35, -0.15, p.y);
    float huelle = abs(length(q) - 1.0 - rand) * 0.8;
    float unten = smoothstep(-0.34, -0.14, p.y);
    float schirm = exp(-huelle * 34.0) * unten * (0.50 + 0.5 * pow(0.5 + 0.5 * cos(w * 16.0), 2.0) * smoothstep(0.1, 0.8, r));
    // innere Glocke
    float innen = abs(length(q * vec3(1.35, 1.5, 1.35) - vec3(0.0, 0.1, 0.0)) - 1.0) * 0.6;
    schirm += 0.35 * exp(-innen * 22.0) * unten;
    // vier Ringe im Kern
    float w4 = mod(w + 0.785, 1.5708) - 0.785;
    // (sie folgen der Woelbung des Schirms, sonst steht ein Balken darin)
    vec3 k = vec3(r * cos(w4) - 0.36, p.y - 0.46 + 0.75 * r * r, r * sin(w4));
    float kr = length(k.xz) - 0.17;
    float kern = exp(-kr * kr * 150.0 - k.y * k.y * 130.0) * 1.1;
    // Faeden am Rand
    float faeden = 0.0, df = 9.0;
    if (p.y < 0.0) {
        float tie = -p.y;
        float seg = 6.28318 / 14.0;
        float id = floor(w / seg);
        float laenge = 2.6 + 1.6 * hash1(id + keim);
        float welle = 0.16 * sin(tie * 2.3 - time * 1.7 + id * 1.3 + keim) * min(tie, 1.6);
        float wf = (fract(w / seg) - 0.5) * seg * r;
        float rz = (0.92 * weit) * exp(-tie * 0.16) + welle;
        df = length(vec2(r - rz, wf + 0.10 * sin(tie * 3.1 + time * 1.2 + id * 2.1) * min(tie, 1.0)));
        float lauf = exp(-pow(fract(tie * 0.42 - takt * 2.0 + hash1(id + 3.0) * 0.4) - 0.5, 2.0) * 40.0);
        faeden = exp(-df * 46.0) * smoothstep(laenge, laenge * 0.45, tie) * smoothstep(0.0, 0.35, tie) * (0.5 + 1.6 * lauf);
        // nicht ueber die Grenze zum Nachbarfaden hinwegspringen
        df = min(df, (0.5 - abs(fract(w / seg) - 0.5)) * seg * r + 0.13);
        // vier krause Arme in der Mitte
        float a4 = mod(w + tie * 0.8 + 0.785, 1.5708) - 0.785;
        float arm = length(vec2(r - 0.17 - 0.07 * sin(tie * 4.0 - time * 2.0), a4 * r)) - 0.05 - 0.035 * sin(tie * 17.0 + w * 7.0);
        arm = max(arm, 0.0);
        // und ein Schein in ihrer Mitte: dort klafft sonst ein dunkler Spalt
        faeden += (0.50 * exp(-arm * 21.0) + 0.42 * exp(-r * r * 55.0)) * smoothstep(2.4, 0.4, tie) * smoothstep(0.0, 0.40, tie);
        df = min(df, min(arm, max(r - 0.1, 0.0) + 0.03));
    }
    float d = min(p.y > -0.4 ? huelle : 9.0, df);
    d = min(d, max(innen, 0.02));
    return vec4(schirm, faeden, kern, d);
}

vec3 farbeVon(float k) {
    vec3 a = mix(vec3(0.15, 0.75, 1.0), vec3(1.0, 0.30, 0.75), smoothstep(0.2, 0.55, k));
    a = mix(a, vec3(0.55, 0.35, 1.0), smoothstep(0.55, 0.9, k));
    return mix(a, farbe, 0.25);
}

void main() {
    vec2 uv = bildpunkt();
    float t = time;
    vec3 ro = vec3(0.6 * sin(t * 0.10), 0.0, -6.0);
    vec3 rd = normalize(vec3(uv, 1.25));
    rd.yz = dreh(-0.10 - 0.06 * sin(t * 0.13)) * rd.yz;
    rd.xz = dreh(0.10 * sin(t * 0.09)) * rd.xz;
    rd.xy = dreh(0.05 * sin(t * 0.11)) * rd.xy;
    // Tiefsee mit letztem Licht von oben
    float h = rd.y * 0.5 + 0.5;
    vec3 c = mix(vec3(0.002, 0.005, 0.020), vec3(0.010, 0.040, 0.095) + farbe * 0.03, smoothstep(0.15, 0.85, h));
    c += vec3(0.10, 0.30, 0.45) * schaefte(rd, t) * 0.28;
    c += vec3(0.45, 0.85, 1.0) * schweben(uv * 1.1, vec2(t * 0.02, -t * 0.13), 0.5) * 0.42;

    // fuenfzehn Quallen, von hinten nach vorn unwichtig: ihr Licht addiert sich
    for (int i = 0; i < 15; i++) {
        float fi = float(i);
        float h1 = hash1(fi + 1.7), h2 = hash1(fi * 3.1 + 0.4), h3 = hash1(fi * 5.7 + 2.0);
        float gr = i == 0 ? 1.5 : 0.65 + 0.75 * h3;
        float z = i == 0 ? mix(7.0, 0.2, smoothstep(0.0, 0.95, fort)) : 2.0 + 20.0 * h2;
        float spann = 7.0 + z * 0.85;
        float ph = takt * 2.0 + h1 * (i == 0 ? 0.0 : 0.35);
        // sie steigen, nach jedem Zug ein kleiner Satz
        float steig = t * (0.16 + 0.14 * h3) + 0.30 * gr * (floor(ph) + smoothstep(0.0, 0.8, fract(ph))) * 0.35;
        float y = i == 0 ? mix(-1.5, 0.75, smoothstep(0.0, 0.5, fort)) + 0.25 * smoothstep(0.0, 0.8, fract(ph)) * (1.0 - fract(ph)) : mod(h1 * spann * 2.0 + steig, spann * 2.0) - spann;
        float x = i == 0 ? -0.2 + 0.7 * sin(t * 0.12) : (h3 - 0.5) * (6.0 + z * 1.5) + 0.8 * sin(t * 0.13 + fi * 2.0);
        vec3 mi = vec3(x, y, z);
        // Huellkugel: Schirm und Faeden
        vec3 o = (ro - mi) / gr;
        vec3 zent = vec3(0.0, -1.5, 0.0);
        float b = dot(o - zent, rd), cc = dot(o - zent, o - zent) - 8.4;
        float dis = b * b - cc;
        if (dis < 0.0) continue;
        dis = sqrt(dis);
        float s = max(-b - dis, 0.0), ende = -b + dis;
        if (ende < 0.0) continue;
        // jede neigt sich etwas
        mat2 ne = dreh(0.28 * sin(t * 0.23 + fi * 1.9));
        vec3 sum = vec3(0.0);
        // (zu wenige Schritte, und der Strahl bleibt in den Armen stecken: ein
        // schwarzer Schlitz mitten durch den Schirm)
        int n = int((i == 0 ? 130.0 : 90.0) * G());
        s += 0.05 * hash(uv * 731.0 + fi);
        for (int k = 0; k < n; k++) {
            vec3 p = o + rd * s;
            p.xy = ne * p.xy;
            vec4 q = qualle(p, ph, fi * 7.0);
            float dt = clamp(q.w * 0.55, 0.028, 0.24);
            sum += q.xyz * dt;
            s += dt;
            if (s > ende) break;
        }
        vec3 f = farbeVon(fract(h1 + 0.17 * fi));
        vec3 li = f * sum.x * 2.3 + mix(f, vec3(1.0), 0.25) * sum.y * (2.6 + 2.0 * puls) + mix(f.brg, vec3(1.0, 0.75, 0.6), 0.4) * sum.z * (3.0 + 5.0 * kick + 3.0 * ton);
        li *= 1.0 + 0.5 * kick;
        if (i == 0) li *= 0.62;
        // satt statt weiss: wo es hell wird, bleibt die Farbe stehen
        li = li / (1.0 + 0.35 * dot(li, vec3(0.333))) * mix(vec3(1.0), f * 1.5, 0.45);
        c += li * exp(-max(z + 3.0, 0.0) * 0.085);
    }
    ausgeben(c * 1.12, uv);
}
