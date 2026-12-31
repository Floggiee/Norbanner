void frame(float2 p) {
    float l=.92+((n3(float3(r*420.,a*.6,1.))-.5)*.35+(n3(float3(r*170.,a*.3,4.))-.5)*.25)*ss(.016,.006,PX);
    float3 c=float3(.66,.64,.62)*abanico(T*.45)*l*1.15;
    over(c,ed(1.105,.068));
    hilo(1.036,.013,float3(.92,.92,.95));
    hilo(1.176,.013,float3(.92,.92,.95));
}
