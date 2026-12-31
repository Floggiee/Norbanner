void frame(float2 p) {
    float R=1.10;
    over(float3(.010,.009,.016),ed(R,.055)*.92);
    float ch=ss(.012,.024,PX);
    if(ch<.9) {
        hilo(1.158,.007,float3(.35,.34,.42));
        hilo(1.042,.007,float3(.35,.34,.42));
    }
    float3 c=lerp(float3(.62,.05,1.7),float3(.02,.75,1.7),.5+.5*sin(a+T*.5));
    float s=mod(a+T*1.1,TAU)/TAU;
    float b=.72+.9*pow(s,7.);
    float d=abs(r-R);
    glow(c*b*(.0065/(d+.012)*ss(.26,.0,d)));
    over(c*(.6+.5*ch)+((float3)(1.25))*b*(1.-.88*ch),sat((fi(.013)-d)/PX+.5));
}
