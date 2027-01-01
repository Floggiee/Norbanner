// What goes after each living frame: the looks for each pixel. Where the first
// one passes far from everything, the others only look at the lights.
float4 ps(float4 at : SV_Position) : SV_Target {
    PX = 2.0 * RANGO / SIDE;
    prepara();
    float4 all = 0.0;
#ifdef PASA_DE_LARGO
    CERCA = 0.0;
    TAPA = 0.0;
#endif
    bool far = false;
    [loop] for (int i = ZERO; i < LOOKS * LOOKS; i++) {
        float2 q = at.xy - CORNER - 0.5 + (float2(i % LOOKS, i / LOOKS) + 0.5) / LOOKS;
        float2 p = (q / SIDE * 2.0 - 1.0) * float2(RANGO, -RANGO);
#ifdef PASA_DE_LARGO
        float4 c;
        [branch] if (far) {
            c = luces(p, -9.0);
            c.a = max(TAPA, saturate(c.a));
        } else {
            c = rayo(p);
            far = CERCA > 3.0 * PX;
        }
#else
        float4 c = rayo(p);
#endif
        c.rgb = c.rgb * (1.0 + c.rgb * 0.10) / (1.0 + c.rgb * 0.55);
        c.rgb = pow(max(c.rgb, 0.0), 0.4545);
        all += float4(min(c.rgb, 1.0), c.a);
    }
    all /= LOOKS * LOOKS;
    all.a = min(max(all.a, max(all.r, max(all.g, all.b))), 1.0);
    return all * SOLID;
}
