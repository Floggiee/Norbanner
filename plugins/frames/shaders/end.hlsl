// Bright colours to the screen's.
float3 tm(float3 x) {
    float m=max(x.r,max(x.g,x.b));
    float k=m>.8?(.8+1.1*(1.-exp(-(m-.8)*.55)))/m:1.;
    x=lerp(x*k,x,.12);
    x=(x*(2.51*x+.03))/(x*(2.43*x+.59)+.14);
    return pow(sat(x),1./2.2);
}

float4 vs(uint n : SV_VertexID) : SV_Position {
    return float4(float2(n % 2, n / 2) * 4.0 - 1.0, 0.0, 1.0);
}

// Four looks for each pixel.
float4 ps(float4 at : SV_Position) : SV_Target {
    float4 all = 0.0;
    PX = 1.5 / SIDE;
    [loop] for (int k = 0; k < 4; k++) {
        float2 q = at.xy + float2(k % 2, k / 2) * 0.5 - 0.25;
        float2 p = ((q - CORNER) / SIDE - 0.5) * float2(3.0, -3.0);
        r = length(p);
        u = p / max(r, 1e-4);
        a = atan2(p.y, p.x);
        C = 0.0;
        A = 0.0;
        // The picture's edge, a little in the shade.
        over(0.0, 0.42 * ss(0.86, 1.0, r) * step(r, 1.004));
        frame(p);
        float whole = sat(A) * ss(1.48, 1.36, r);
        all += float4(tm(C / max(A, 1e-3)) * whole, whole);
    }
    return all * 0.25 * SOLID;
}
