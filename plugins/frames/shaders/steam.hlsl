// A frame that is a picture, or several one after another: nothing of its own
// is drawn. It has no `frame(p)`, and `end.hlsl` does not go after it.
Texture2DArray FILM : register(t1);
SamplerState CLEAN : register(s1);

float4 ps(float4 at : SV_Position) : SV_Target {
    float2 uv = (at.xy - CORNER) / SIDE;
    float4 c = FILM.SampleBias(CLEAN, float3(uv, SLICE), -0.4);
    return any(uv < 0.0) || any(uv > 1.0) ? 0.0 : c * SOLID;
}
