// Der Schwarm: fuenftausend Lichter, jedes ein kleiner Fisch. Sie selbst
// zeichnet main.dh in 3D (texture0); dieser Shader legt das Wasser dahinter,
// laesst sie gluehen und schickt auf jeden Schlag einen Lichtring hindurch.
uniform vec3 kamera;

vec3 wasser(vec3 d) {
    float h = d.y * 0.5 + 0.5;
    vec3 c = mix(vec3(0.001, 0.006, 0.022), farbe * 0.07 + vec3(0.003, 0.045, 0.10), smoothstep(0.1, 0.65, h));
    c = mix(c, vec3(0.04, 0.30, 0.42), smoothstep(0.55, 1.0, h) * 0.75);
    c += vec3(0.4, 0.8, 1.0) * pow(max(d.y, 0.0), 14.0) * 0.55;
    return c;
}
void main() {
    vec2 uv = bildpunkt();
    // dieselbe Kamera wie CAMERA3D in main.dh (Oeffnung 50 Grad); dort
    // zeigt rechts in die andere Richtung, darum die gespiegelte Waagerechte
    mat3 m = blick(kamera, vec3(0.0), 0.0);
    vec3 rd = m * normalize(vec3(-uv.x, uv.y, 1.0723));
    vec3 c = wasser(rd);
    c += vec3(0.20, 0.55, 0.80) * schaefte(rd, time) * 0.62;
    // ein weiches Licht in der Mitte des Schwarms
    float r = length(uv);
    c += (farbe * 0.7 + vec3(0.0, 0.15, 0.2)) * exp(-r * r * 5.0) * (0.07 + 0.10 * kick + 0.08 * ton);
    // der Ring auf jeden Schlag
    float rp = fract(takt * 4.0);
    c += (farbe * 0.6 + 0.15) * exp(-pow((r - 0.06 - rp * 1.15) * 11.0, 2.0)) * (1.0 - rp) * (1.0 - rp) * 0.22 * step(0.001, kick);
    // Gluehen: Abtastungen auf einer Spirale um den Bildpunkt
    vec3 g = vec3(0.0);
    float su = 0.0;
    int n = int(56.0 * G());
    for (int i = 0; i < n; i++) {
        float fi = float(i) + 0.5;
        float ra = sqrt(fi / float(n));
        float w = fi * 2.39996 + hash(fragTexCoord * 911.0) * 0.5;
        float ge = exp(-ra * ra * 2.4);
        vec3 s = texture(texture0, fragTexCoord + vec2(cos(w), sin(w) * resolution.x / resolution.y) * ra * 0.030).rgb;
        g += s * s * ge; su += ge;
    }
    c += g / su * (1.0 + 0.9 * kick + 0.5 * ton);
    c += mix(farbe, vec3(0.6, 1.0, 1.0), 0.6) * schweben(uv, vec2(0.06 * time, -0.03 * time), 0.45) * 0.4;
    glaetten = 1.0;
    ausgeben(c, uv);
}
